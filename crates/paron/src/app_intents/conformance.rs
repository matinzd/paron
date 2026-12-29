//! The checks of the types with one of Apple's schemas. Siri cannot use a type that is not what its
//! schema needs, so Apple's tool stops then.

use std::collections::BTreeMap;

use super::constants::Type;
use super::schemas::{Kind, Schema};
use super::{entities, protocols};

/// The errors about types that miss a part, and about two types with one schema.
pub(super) fn check(types: &[Type<'_>]) -> Vec<String> {
    let mut errors = Vec::new();
    let mut complete = BTreeMap::new();
    for &it in types {
        for kind in [Kind::Intent, Kind::Entity, Kind::Enum] {
            // The description of the type says when there is a problem with its schema.
            let Ok(Some(schema)) = Schema::of(it, kind) else {
                continue;
            };
            let missing = missing(it, kind, schema);
            if missing.is_empty() {
                let same: &mut Vec<_> = complete.entry((kind, schema.system_name)).or_default();
                same.push(format!("'{}'", identifier(it, kind)));
            }
            let missing = missing.into_iter();
            errors.extend(missing.map(|what| format!("{}: error: {what}", it.place())));
        }
    }
    for ((_, name), mut types) in complete {
        if types.len() > 1 {
            types.sort_unstable();
            let types = protocols::in_words(&types);
            errors.push(format!(
                "error: Only 1 type per app is allowed to conform to Assistant schema identifier \
                 '{name}' with version '1.0.0', but found multiple: {types}"
            ));
        }
    }
    errors
}

/// The name of the type in a message.
fn identifier(it: Type<'_>, kind: Kind) -> &str {
    let identifier = if kind == Kind::Intent {
        it.identifier_of_intent()
    } else {
        it.identifier()
    };
    // The description of the type says when there is a problem with its identifier.
    identifier.unwrap_or(it.own_name())
}

/// A message for each parameter, property or case that the type does not have.
fn missing(it: Type<'_>, kind: Kind, schema: Schema) -> Vec<String> {
    let (schema, names, own) = (schema.name, schema.names(), identifier(it, kind));
    let message = |name: &str| {
        let (is_there, message) = match kind {
            Kind::Intent => (
                it.properties()
                    .any(|it| it.name() == name && it.wrapper().is_some()),
                format!("Missing required parameter '{name}' from AppSchemaIntent '{schema}'"),
            ),
            Kind::Entity => (
                entities::has_property(it, name),
                format!("Missing required property '{name}' from AppSchemaEntity '{schema}'"),
            ),
            // Apple's tool looks at the raw values.
            Kind::Enum => (
                it.cases().any(|(_, value)| value == name),
                format!(
                    "Type '{own}' is missing case '{name}' required by AppSchemaEnum '{schema}'"
                ),
            ),
        };
        (!is_there).then_some(message)
    };
    names.filter_map(message).collect()
}
