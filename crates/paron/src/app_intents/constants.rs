//! What the Swift compiler writes into a `.swiftconstvalues` file: types, their properties, and the
//! values that it knows without running the code.

use serde_json::{Map, Value, json};

use super::{Problem, not_constant, unsupported, wrong};

fn text<'a>(object: &'a Value, key: &str) -> &'a str {
    object[key].as_str().unwrap_or_default()
}

fn list<'a>(object: &'a Value, key: &str) -> &'a [Value] {
    object[key].as_array().map_or(&[], Vec::as_slice)
}

fn place(object: &Value) -> String {
    format!("{}:{}", text(object, "file"), object["line"])
}

/// A type that conforms to a protocol the compiler was asked about.
#[derive(Debug, Clone, Copy)]
pub(super) struct Type<'a>(pub(super) &'a Value);

impl<'a> Type<'a> {
    /// The full name, such as `App.OpenIntent`.
    pub(super) fn name(self) -> &'a str {
        text(self.0, "typeName")
    }

    pub(super) fn mangled_name(self) -> &'a str {
        text(self.0, "mangledTypeName")
    }

    /// The place in the code, for a message.
    pub(super) fn place(self) -> String {
        place(self.0)
    }

    /// The protocols of the App Intents framework, without its name.
    pub(super) fn protocols(self) -> impl Iterator<Item = &'a str> {
        let all = list(self.0, "conformances").iter();
        all.filter_map(|it| it.as_str()?.strip_prefix("AppIntents."))
    }

    pub(super) fn conforms_to(self, protocol: &str) -> bool {
        self.protocols().any(|it| it == protocol)
    }

    pub(super) fn is_for_app_intents(self) -> bool {
        self.protocols().next().is_some()
    }

    /// The type that the code gives an associated type of a protocol.
    pub(super) fn associated(self, name: &str) -> Option<Associated<'a>> {
        let mut all = list(self.0, "associatedTypeAliases").iter();
        all.find(|it| text(it, "typeAliasName") == name)
            .map(Associated)
    }

    pub(super) fn availability(self) -> &'a [Value] {
        list(self.0, "availabilityAttributes")
    }

    pub(super) fn properties(self) -> impl Iterator<Item = Property<'a>> {
        list(self.0, "properties").iter().map(Property)
    }

    /// A `static` property.
    pub(super) fn property(self, name: &str) -> Option<Property<'a>> {
        self.properties()
            .find(|it| it.name() == name && text(it.0, "isStatic") == "true")
    }
}

/// A type such as `some IntentResult & ReturnsValue<Int>`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Associated<'a>(&'a Value);

impl<'a> Associated<'a> {
    pub(super) fn name(self) -> &'a str {
        text(self.0, "substitutedTypeName")
    }

    /// The protocols after `some`.
    pub(super) fn protocols(self) -> impl Iterator<Item = &'a str> {
        let all = list(self.0, "opaqueTypeProtocolRequirements").iter();
        all.filter_map(Value::as_str)
    }

    /// The type in the angle brackets of one of the protocols.
    pub(super) fn argument(self, name: &str) -> Option<&'a str> {
        let mut all = list(self.0, "opaqueTypeSameTypeRequirements").iter();
        all.find(|it| text(it, "typeAliasName") == name)
            .map(|it| text(it, "substitutedTypeName"))
    }
}

/// The arguments of a call that the code gives a value.
fn arguments(call: &Value) -> impl Iterator<Item = (&str, Constant<'_>)> {
    let all = list(call, "arguments").iter();
    all.filter_map(|it| Some((text(it, "label"), Constant(it).given()?)))
}

/// The attribute of a property, such as `@Parameter(title: "Name")`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Wrapper<'a>(&'a Value);

impl<'a> Wrapper<'a> {
    pub(super) fn name(self) -> &'a str {
        let name = text(self.0, "type");
        name.strip_prefix("AppIntents.").unwrap_or(name)
    }

    pub(super) fn arguments(self) -> impl Iterator<Item = (&'a str, Constant<'a>)> {
        arguments(self.0)
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Property<'a>(&'a Value);

impl<'a> Property<'a> {
    pub(super) fn name(self) -> &'a str {
        text(self.0, "label")
    }

    /// The property wrapper of the App Intents framework, such as `IntentParameter`, which is
    /// `@Parameter` in the code.
    pub(super) fn wrapper(self) -> Option<Wrapper<'a>> {
        let mut all = list(self.0, "propertyWrappers").iter();
        all.find(|it| text(it, "type").starts_with("AppIntents."))
            .map(Wrapper)
    }

    /// The type in the code, such as `Swift.Optional<Swift.Int>`.
    pub(super) fn type_name(self) -> &'a str {
        text(self.0, "type")
    }

    pub(super) fn value(self) -> Constant<'a> {
        Constant(self.0)
    }

    /// Make something of the value. A problem gets the line of the property.
    pub(super) fn read<T>(
        self,
        make: impl FnOnce(Constant<'a>) -> Result<T, Problem>,
    ) -> Result<T, Problem> {
        make(self.value()).map_err(|problem| Problem {
            place: Some(place(self.0)),
            ..problem
        })
    }
}

/// A value in the code.
#[derive(Debug, Clone, Copy)]
pub(super) struct Constant<'a>(&'a Value);

impl<'a> Constant<'a> {
    fn kind(self) -> &'a str {
        text(self.0, "valueKind")
    }

    /// The value, unless it is `nil` or an argument that the code leaves out.
    pub(super) fn given(self) -> Option<Self> {
        (!matches!(self.kind(), "NilLiteral" | "Runtime")).then_some(self)
    }

    pub(super) fn is_nil(self) -> bool {
        self.kind() == "NilLiteral"
    }

    /// Refuse the value of a property that the compiler does not know.
    pub(super) fn known(self, property: &str) -> Result<Self, Problem> {
        if self.kind() == "Runtime" {
            return not_constant(property);
        }
        Ok(self)
    }

    /// A literal, as text. A number has no `_` in it, and is decimal unless the code says otherwise.
    pub(super) fn literal(self) -> Option<&'a str> {
        (self.kind() == "RawLiteral").then(|| text(self.0, "value"))
    }

    pub(super) fn boolean(self) -> Result<bool, Problem> {
        match self.literal() {
            Some("true") => Ok(true),
            Some("false") => Ok(false),
            _ => wrong("Expected a boolean true/false literal value"),
        }
    }

    /// The elements of an array or a tuple.
    pub(super) fn elements(self) -> Option<impl Iterator<Item = Self>> {
        let is_list = matches!(self.kind(), "Array" | "Tuple");
        is_list.then(|| list(self.0, "value").iter().map(Constant))
    }

    /// The name after the dot in `.background`.
    pub(super) fn member(self) -> Option<&'a str> {
        let value = &self.0["value"];
        match self.kind() {
            "Enum" => Some(text(value, "name")),
            "MemberReference" | "StaticFunctionCall" => Some(text(value, "memberLabel")),
            _ => None,
        }
    }

    /// The type of the value that an initializer makes.
    pub(super) fn made_type(self) -> Option<&'a str> {
        (self.kind() == "InitCall").then(|| text(&self.0["value"], "type"))
    }

    /// Whether this is the name of a constant.
    pub(super) fn is_reference(self) -> bool {
        self.kind() == "MemberReference"
    }

    /// Whether the value comes from an initializer or from a method of another value.
    pub(super) fn is_made(self) -> bool {
        matches!(self.kind(), "InitCall" | "MemberFunctionCall")
    }

    /// The arguments of a call that the code gives a value.
    pub(super) fn arguments(self) -> impl Iterator<Item = (&'a str, Self)> {
        arguments(&self.0["value"])
    }

    /// Whether this is a text without a call around it.
    pub(super) fn is_text(self) -> bool {
        matches!(self.kind(), "RawLiteral" | "InterpolatedStringLiteral")
    }

    /// A text, which can have `\(…)` in it with a value that the compiler knows.
    fn words(self) -> Result<String, Problem> {
        if let Some(text) = self.literal() {
            return Ok(text.to_string());
        }
        if self.kind() != "InterpolatedStringLiteral" {
            return wrong(NOT_A_TEXT);
        }
        let segments = list(&self.0["value"], "segments").iter().map(Constant);
        let words = segments.map(|it| match it.literal() {
            Some(text) => Ok(text),
            None => wrong("Unsupported value for interpolated string segment"),
        });
        words.collect()
    }

    /// A `LocalizedStringResource`: the key of a text, and what the code says about it.
    pub(super) fn localized(self) -> Result<Value, Problem> {
        let mut out = Map::from_iter([("alternatives".to_string(), json!([]))]);
        if self.made_type() != Some("Foundation.LocalizedStringResource") {
            out.insert("key".to_string(), json!(self.words()?));
            return Ok(Value::Object(out));
        }
        for (label, value) in self.arguments() {
            let key = match label {
                "" | "stringLiteral" => "key",
                "defaultValue" | "table" => label,
                "bundle" => {
                    value.check_bundle()?;
                    continue;
                }
                // They are for the translators, and for the app itself.
                "comment" | "locale" => continue,
                _ => return unsupported(format!("a text with the argument '{label}'")),
            };
            out.insert(key.to_string(), json!(value.words()?));
        }
        if !out.contains_key("key") {
            return wrong(NOT_A_TEXT);
        }
        Ok(Value::Object(out))
    }

    /// Only `Bundle.main` needs nothing in the description.
    fn check_bundle(self) -> Result<(), Problem> {
        if self.made_type() == Some("Foundation.Bundle") {
            return unsupported("a text from the bundle of a framework");
        }
        if self.kind() == "MemberReference" && self.member() == Some("main") {
            return Ok(());
        }
        wrong(
            "AppIntents only supports 'bundle: .main' or 'bundle: Bundle(for: SomeClass.self)' \
             where 'SomeClass' is declared in the framework that owns the strings",
        )
    }
}

const NOT_A_TEXT: &str = "'LocalizedStringResource' must be initialized with a call to its \
                          initializer or a string literal";
