//! The description of a query, which finds the entities of one type.

use serde_json::{Value, json};

use super::availability::availability;
use super::constants::{Constant, Type};
use super::display::description;
use super::known::{Entity, Known};
use super::{Problem, Target, not_generic, unsupported, wrong};

/// The protocols that add nothing to the description.
const PLAIN_PROTOCOLS: [&str; 5] = [
    "DynamicOptionsProvider",
    "EntityQuery",
    "PersistentlyIdentifiable",
    "UniqueAppEntityQuery",
    "_SupportsAppDependencies",
];

/// What a query can do more, with its bit in the description.
const CAPABILITIES: [(&str, u16); 4] = [
    ("EnumerableEntityQuery", 1),
    ("EntityStringQuery", 4),
    ("EntityPropertyQuery", 8),
    ("IndexedEntityQuery", 256),
];

/// Whether the query with this description, of another module, searches for a text.
pub(super) fn can_search(description: &Value) -> bool {
    let bits = description["capabilities"].as_u64().unwrap_or_default();
    let mut all = CAPABILITIES.iter();
    all.any(|(name, bit)| *name == "EntityStringQuery" && bits & u64::from(*bit) != 0)
}

/// The bits that each query has.
const ANY_QUERY: u16 = 2 + 64;

/// The comparisons of a property, each at the place of its number.
const COMPARATORS: [&str; 10] = [
    "EqualTo",
    "NotEqualTo",
    "GreaterThan",
    "GreaterThanOrEqualTo",
    "LessThan",
    "LessThanOrEqualTo",
    "Contains",
    "HasPrefix",
    "HasSuffix",
    "IsBetween",
];

/// What the system reads about a query.
pub(super) fn describe(
    it: Type<'_>,
    target: Target<'_>,
    known: &Known<'_>,
) -> Result<Value, Problem> {
    not_generic(it)?;
    let is_known =
        |name: &str| PLAIN_PROTOCOLS.contains(&name) || CAPABILITIES.iter().any(|it| it.0 == name);
    if let Some(other) = it.protocols().find(|it| !is_known(it)) {
        return unsupported(format!("the protocol {other} is not supported"));
    }
    let Some(entity) = it.associated("Entity") else {
        return unsupported("the compiler does not say what it finds");
    };
    let Some(entity) = known.entity(entity.name()) else {
        return unsupported(format!("the type {} is not supported", entity.name()));
    };
    let entity_type = entity.identifier()?;
    let capabilities = CAPABILITIES.iter().filter(|(name, _)| it.conforms_to(name));
    let is_default = entity.default_query() == Some(it.name());
    let identifier = it.identifier()?;
    let mut out = json!({
        "availabilityAnnotations": availability(it, target.minimum_os).0,
        "capabilities": capabilities.fold(ANY_QUERY, |all, (_, bit)| all | bit),
        "defaultQueryForEntity": is_default,
        "effectiveBundleIdentifiers": [],
        "entityType": entity_type,
        "fullyQualifiedIdentifier": it.name(),
        "identifier": identifier,
        "mangledTypeName": it.mangled_name(),
        "mangledTypeNameByBundleIdentifier": {},
        "parameters": [],
        "queryType": identifier,
        "resultValueType": { "entity": { "wrapper": { "typeName": entity_type } } },
        "sortingOptions": [],
        "visibilityMetadata": { "assistantOnly": false, "isDiscoverable": true },
    });
    if let Some(text) = description(it, "findIntentDescription")? {
        out["descriptionMetadata"] = text;
    }
    if it.conforms_to("EntityPropertyQuery") {
        if let Some(property) = it.property("properties") {
            out["parameters"] = property.read(|value| parameters(value, entity, known))?;
        }
        if let Some(property) = it.property("sortingOptions") {
            out["sortingOptions"] =
                property.read(|value| sorting(value, entity, entity_type, known))?;
        }
    }
    Ok(out)
}

/// What is in the braces of a call such as `QueryProperties { … }`. The compiler writes nothing for
/// empty ones.
fn in_braces(value: Constant<'_>) -> Result<Vec<Constant<'_>>, Problem> {
    let mut arguments = value.arguments();
    let members = arguments.find_map(|(_, it)| it.members());
    members.into_iter().flatten().collect()
}

/// The name of the property in `\.$text`.
fn property_name(value: Constant<'_>) -> Result<&str, Problem> {
    let mut arguments = value.arguments();
    match arguments.find_map(|(_, it)| it.path_to("EntityProperty")) {
        Some((name, _)) => Ok(name),
        None => unsupported("a property of another entity in it is not supported"),
    }
}

/// `QueryProperties { Property(\.$text) { EqualToComparator { … } } }`.
fn parameters(
    value: Constant<'_>,
    entity: Entity<'_>,
    known: &Known<'_>,
) -> Result<Value, Problem> {
    let mut out = Vec::new();
    let all = in_braces(value)?;
    if all.is_empty() {
        return wrong("Invalid builder syntax for query properties definition");
    }
    for one in all {
        let name = property_name(one)?;
        let comparators = in_braces(one)?;
        if comparators.is_empty() {
            return wrong("Expected nested comparators with 'Property' declaration");
        }
        if !entity.has_property(name) {
            return wrong(format!(
                "Entity '{}' does not contain a property named '{name}', ensure that the property \
                 has an `@Property` property wrapper",
                entity.identifier()?
            ));
        }
        // The warning of the entity names a property that is not in the description.
        let Some(property) = entity.property(name, known) else {
            continue;
        };
        let Some(title) = property.get("title") else {
            return wrong(format!(
                "Property at KeyPath '${name}' has no extractable localized title"
            ));
        };
        let comparators = comparators.into_iter().map(|it| {
            let made = it.made_type().unwrap_or_default();
            let name = made.split('<').next().unwrap_or_default();
            let name = name.strip_prefix("AppIntents.");
            let name = name.and_then(|it| it.strip_suffix("Comparator"));
            let Some(number) = COMPARATORS.iter().position(|it| Some(*it) == name) else {
                return unsupported("a comparator in it is not supported");
            };
            Ok(json!({
                "comparatorTypeValue": number,
                "resolvableInputTypes": [],
                "valueType": property["valueType"],
            }))
        });
        out.push(json!({
            "comparators": comparators.collect::<Result<Vec<_>, _>>()?,
            "localizedTitle": title,
            "propertyIdentifier": name,
        }));
    }
    Ok(json!(out))
}

/// `SortingOptions { SortableBy(\.$text) }`.
fn sorting(
    value: Constant<'_>,
    entity: Entity<'_>,
    entity_type: &str,
    known: &Known<'_>,
) -> Result<Value, Problem> {
    if value.made_type().is_none() {
        return wrong("Invalid builder syntax for query 'sortingOptions' definition");
    }
    let names = in_braces(value)?.into_iter().map(property_name);
    let names = names.collect::<Result<Vec<_>, _>>()?;
    let names = names
        .into_iter()
        .filter(|name| entity.property(name, known).is_some());
    Ok(names
        .map(|name| {
            json!({
                "entityType": entity_type,
                "propertyIdentifier": name,
                "title": { "alternatives": [], "key": "" },
            })
        })
        .collect())
}
