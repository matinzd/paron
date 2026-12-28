//! Apple's schemas for what many apps do, such as `.photos.openAsset`. With one, Siri knows what an
//! intent, an entity or an enum of an app is.

use std::fmt::{self, Display, Formatter};

use serde_json::{Value, json};

use super::availability::is_at_least;
use super::constants::Type;
use super::{Problem, Target, unsupported};

/// All schemas. The macros of Swift read the same table.
pub(crate) const SCHEMAS: &str = include_str!("schemas.txt");

#[derive(Debug, Clone, Copy)]
pub(super) enum Kind {
    Intent,
    Entity,
    Enum,
}

impl Display for Kind {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

/// A line of the table.
#[derive(Debug, Clone, Copy)]
pub(super) struct Schema {
    /// Such as `photos.openAsset`.
    name: &'static str,
    /// Such as `OpenPhotoAssetIntent`.
    system_name: &'static str,
    /// The names of its parameters or properties, some with `=` and what the description says.
    properties: &'static str,
}

impl Schema {
    fn find(kind: Kind, name: &str) -> Option<Self> {
        let kind = kind.to_string().to_lowercase();
        SCHEMAS.lines().find_map(|line| {
            let mut words = line.strip_prefix(&kind)?.strip_prefix(' ')?.split(' ');
            let one = Self {
                name: words.next()?,
                system_name: words.next()?,
                properties: line.split_once(" : ").map_or("", |it| it.1),
            };
            (one.name == name).then_some(one)
        })
    }

    /// The schema of a type, from the constant that a macro gives it.
    pub(super) fn of(it: Type<'_>, kind: Kind) -> Result<Option<Self>, Problem> {
        if !it.conforms_to(&format!("AssistantSchema{kind}")) {
            return Ok(None);
        }
        let mut names = ["app", "assistant"].into_iter();
        let constant = names.find_map(|start| it.property(&format!("__{start}Schema{kind}")));
        let schema = constant.and_then(|it| Self::find(kind, it.value().literal()?));
        schema.map_or_else(
            || unsupported("the schema of the type is not in the code as a name"),
            |it| Ok(Some(it)),
        )
    }

    /// The value of `assistantDefinedSchemas`.
    pub(super) fn describe(self) -> Value {
        json!([{
            "domain": self.name.split('.').next(),
            "name": self.system_name,
            "publicIdentifier": self.name,
            "version": "1.0.0",
        }])
    }

    /// What the description says about a parameter or a property, which can be empty. `None` when it
    /// is not a part of the schema.
    fn property(self, name: &str) -> Option<&'static str> {
        let mut all = self.properties.split(' ');
        all.find_map(|it| {
            let (its_name, about) = it.split_once('=').unwrap_or((it, ""));
            (its_name == name).then_some(about)
        })
    }

    pub(super) fn has_property(self, name: &str) -> bool {
        self.property(name).is_some()
    }

    /// The attribute with which Spotlight finds a property.
    pub(super) fn spotlight_key(self, name: &str) -> Option<&'static str> {
        self.property(name).filter(|it| !it.is_empty())
    }

    /// Whether the intent has a value for the parameter when nobody chooses one.
    pub(super) fn has_default(self, name: &str) -> bool {
        self.property(name) == Some("default")
    }

    /// The name of what an intent does with the entity in its `target`.
    pub(super) fn trait_of_target(self) -> Option<&'static str> {
        self.property("target").filter(|it| !it.is_empty())
    }
}

/// Whether only Siri can use the type.
pub(super) fn is_assistant_only(it: Type<'_>) -> Result<bool, Problem> {
    let property = it.property("isAssistantOnly");
    property.map_or(Ok(false), |it| it.read(|value| value.boolean()))
}

/// Whether each iOS that the app runs on has names for the schemas.
pub(super) fn have_names(target: Target<'_>) -> bool {
    is_at_least(target.minimum_os, (18, 0))
}

/// The warning about a name in the code that the system does not use.
pub(super) fn unused_name(it: Type<'_>) -> Option<String> {
    let mut kinds = [Kind::Entity, Kind::Enum].into_iter();
    let kind = kinds.find(|kind| it.conforms_to(&format!("AssistantSchema{kind}")))?;
    let property = it.property("typeDisplayRepresentation")?;
    Some(format!(
        "{}: warning: The property 'typeDisplayRepresentation' should not be overridden in an \
         App{kind} that conforms to a schema",
        property.place()
    ))
}

/// Put the names of the schemas into the values of the compiler for the macros from before iOS 27,
/// such as `@AssistantIntent(schema: .photos.openAsset)`. The compiler does not know the value of
/// their constant, so the name is only in the code.
pub(crate) fn read_old_schemas(types: &mut Value, read: impl Fn(&str) -> Option<String>) {
    for it in types.as_array_mut().into_iter().flatten() {
        let code = |macro_name: &str| {
            let line = usize::try_from(it["line"].as_u64()?).ok()?;
            let name = it["typeName"].as_str()?.rsplit('.').next()?;
            schema_in_code(&read(it["file"].as_str()?)?, (line, name), macro_name)
        };
        let properties = it["properties"].as_array().into_iter().flatten();
        let found = properties.enumerate().find_map(|(index, property)| {
            let kind = property["label"]
                .as_str()?
                .strip_prefix("__assistantSchema")?;
            Some((index, code(&format!("@Assistant{kind}("))?))
        });
        if let Some((index, name)) = found {
            it["properties"][index]["valueKind"] = json!("RawLiteral");
            it["properties"][index]["value"] = json!(name);
        }
    }
}

/// The name of the schema in the attribute of a type, which has its name in this line.
fn schema_in_code(code: &str, (line, name): (usize, &str), macro_name: &str) -> Option<String> {
    let mut lines = code
        .lines()
        .map(|it| it.split("//").next().unwrap_or_default());
    let before: Vec<_> = lines.by_ref().take(line.checked_sub(1)?).collect();
    let last = lines.next()?;
    let mut keywords = ["struct", "enum", "class"].into_iter();
    let end = keywords.find_map(|it| last.find(&format!("{it} {name}")))?;
    let before = before.join("\n") + "\n" + &last[..end];
    let (_, after) = before.rsplit_once(macro_name)?;
    let (argument, after) = after.split_once(')')?;
    // With a brace, the attribute is the one of another type.
    if after.contains(['{', '}']) {
        return None;
    }
    let mut names = argument.rsplit('.').map(|it| it.trim().trim_matches('`'));
    let (member, domain) = (names.next()?, names.next()?);
    Some(format!("{domain}.{member}"))
}

#[test]
fn the_schema_of_an_old_macro_is_read_from_the_code() {
    let code = "\
@AssistantEnum(schema: .photos.filterType) enum First {}
// @AssistantIntent(schema: .photos.search)
@AssistantIntent(
    schema: .photos . `openAsset` // Not .photos.search
)
@available(iOS 18, *) // @AssistantIntent(schema: .photos.search)
struct Second: AppIntent { @AssistantIntent(schema: .mail.a) struct Third {} }
struct Fourth {}
";
    let read = |line, name, kind| schema_in_code(code, (line, name), &format!("@Assistant{kind}("));
    for (line, name, kind, schema) in [
        (1, "First", "Enum", Some("photos.filterType")),
        (1, "First", "Intent", None),
        (7, "Second", "Intent", Some("photos.openAsset")),
        (7, "Third", "Intent", Some("mail.a")),
        (8, "Fourth", "Intent", None),
        (9, "Fifth", "Intent", None),
    ] {
        assert_eq!(read(line, name, kind).as_deref(), schema, "{name}");
    }
}

#[test]
fn a_schema_has_what_the_table_says() {
    let it = Schema::find(Kind::Intent, "photos.updateAlbum").unwrap();
    assert_eq!(it.system_name, "UpdateMediaAlbumIntent");
    assert_eq!(it.trait_of_target(), Some("entityUpdating"));
    assert!(it.has_property("name") && !it.has_property("nam"));
    assert!(!it.has_default("name") && !it.has_default("target"));
    let it = Schema::find(Kind::Entity, "audio.song").unwrap();
    assert_eq!(it.spotlight_key("albumTitle"), Some("album"));
    assert_eq!(it.spotlight_key("artists"), None);
    assert!(Schema::find(Kind::Enum, "audio.song").is_none());
}
