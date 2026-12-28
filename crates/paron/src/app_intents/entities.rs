//! The description of an entity: a thing in the app, such as a note, that an intent works with.

use serde_json::{Value, json};

use super::availability::availability;
use super::constants::{Associated, Constant, Property, Type};
use super::display::add_type_name;
use super::known::Known;
use super::types::ValueType;
use super::{Problem, Target, names, not_generic, unsupported, wrong};

/// The protocols that add nothing to the description.
const PLAIN_PROTOCOLS: [&str; 9] = [
    "AppEntity",
    "AppValue",
    "CustomURLRepresentationParameterConvertible",
    "DisplayRepresentable",
    "InstanceDisplayRepresentable",
    "PersistentlyIdentifiable",
    "TransientAppEntity",
    "TypeDisplayRepresentable",
    "_IntentValue",
];

/// The protocols that the description names, in its order.
const SYSTEM_PROTOCOLS: [(&str, &str); 3] = [
    ("UniqueAppEntity", "SingleEntity"),
    ("URLRepresentableEntity", "URLRepresentable"),
    ("IndexedEntity", "Indexed"),
];

/// What the system reads about an entity, and why a property is not in it.
pub(super) fn describe(
    it: Type<'_>,
    target: Target<'_>,
    known: &Known<'_>,
) -> Result<(Value, Vec<Problem>), Problem> {
    not_generic(it)?;
    let is_known = |name: &str| {
        PLAIN_PROTOCOLS.contains(&name) || SYSTEM_PROTOCOLS.iter().any(|it| it.0 == name)
    };
    if let Some(other) = it.protocols().find(|it| !is_known(it)) {
        return unsupported(format!("the protocol {other} is not supported"));
    }
    let Some(name) = it.property("typeDisplayRepresentation") else {
        return unsupported("the compiler does not say how it is displayed");
    };
    let mut described = Vec::new();
    let mut left_out = Vec::new();
    for property in properties(it) {
        match describe_property(property, known) {
            Ok(value) => described.push(value),
            Err(problem) if problem.is_error => return Err(problem),
            Err(problem) => left_out.push(problem),
        }
    }
    let system_protocols = SYSTEM_PROTOCOLS
        .iter()
        .filter(|(name, _)| it.conforms_to(name));
    let system_protocols: Value = system_protocols
        .flat_map(|(_, name)| {
            let name = format!("com.apple.appintents.entity.{name}");
            [json!(name), json!({ "empty": {} })]
        })
        .collect();
    let mut out = json!({
        "assistantDefinedSchemas": [],
        "availabilityAnnotations": availability(it, target.minimum_os).0,
        "effectiveBundleIdentifiers": [],
        "entitySyncMetadata": { "entitySyncType": 0 },
        "fullyQualifiedTypeName": it.name(),
        "mangledTypeName": it.mangled_name(),
        "mangledTypeNameByBundleIdentifier": {},
        "properties": described,
        "requiredCapabilities": [],
        "systemProtocolMetadata": system_protocols,
        "systemProtocolMetadataV2": system_protocols,
        "transient": it.conforms_to("TransientAppEntity"),
        "typeName": it.identifier()?,
        "typeSpecificMetadata": [],
        "visibilityMetadata": { "assistantOnly": false, "isDiscoverable": true },
    });
    name.read(|value| add_type_name(&mut out, value))?;
    if let Some(query) = default_query(it, known)? {
        out["defaultQueryIdentifier"] = json!(query);
    }
    Ok((out, left_out))
}

/// The full name of the query that finds an entity by its identifier.
fn default_query<'a>(it: Type<'a>, known: &Known<'_>) -> Result<Option<&'a str>, Problem> {
    if let Some(property) = it.property("defaultQuery") {
        property.read(query)?;
    }
    match it.default_query().map(Associated::name) {
        Some(query) if !known.has_query(query) => {
            unsupported(format!("the query {query} is not supported"))
        }
        query => Ok(query),
    }
}

/// The type of a query that the code makes.
pub(super) fn query(value: Constant<'_>) -> Result<&str, Problem> {
    value.made_type().map_or_else(
        || wrong("'query' must be initialized with a type conforming to 'AppQuery'"),
        Ok,
    )
}

/// The storage of each `@Property`, `@ComputedProperty` and `@DeferredProperty`. Only it has a value
/// for all of them.
fn properties(it: Type<'_>) -> impl Iterator<Item = Property<'_>> {
    it.properties().filter(|it| {
        it.name().starts_with('_') && it.type_name().starts_with("AppIntents.EntityProperty<")
    })
}

fn name_of(property: Property<'_>) -> &str {
    let name = property.name();
    name.strip_prefix('_').unwrap_or(name)
}

/// Whether the entity has a `@Property` with this name.
pub(super) fn has_property(it: Type<'_>, name: &str) -> bool {
    properties(it).any(|it| name_of(it) == name)
}

/// The description of the property with this name, if it is in the one of the entity.
pub(super) fn property(it: Type<'_>, name: &str, known: &Known<'_>) -> Option<Value> {
    let property = properties(it).find(|it| name_of(*it) == name)?;
    describe_property(property, known).ok()
}

fn describe_property(property: Property<'_>, known: &Known<'_>) -> Result<Value, Problem> {
    let name = name_of(property);
    let of = property.type_name();
    let of = of.strip_prefix("AppIntents.EntityProperty<");
    let of = of.and_then(|it| it.strip_suffix('>')).unwrap_or_default();
    property.read(|value| {
        let of = ValueType::of(of, known)?;
        let mut out = json!({
            "capabilities": if value.has_argument("asyncGetter") { 2 } else { 0 },
            "identifier": name,
            "isOptional": of.is_optional,
            "title": { "alternatives": [], "key": names::title(name) },
            "valueType": of.describe(),
        });
        for (label, value) in value.arguments() {
            match label {
                "title" => out["title"] = value.localized()?,
                "indexingKey" => out["spotlightAttributeKey"] = json!(value.path()),
                "customIndexingKey" => {
                    let name = value.arguments().find(|it| it.0 == "keyName");
                    let Some(name) = name.and_then(|it| it.1.literal()) else {
                        return unsupported("this customIndexingKey is not supported");
                    };
                    out["spotlightCustomAttributeKey"] = json!(name);
                }
                // The system uses the name of the property.
                "identifier" | "getter" => {}
                _ => return unsupported(format!("the argument '{label}' is not supported")),
            }
        }
        Ok(out)
    })
}
