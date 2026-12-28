//! The description of an enum that the user chooses a case of.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::availability::availability;
use super::constants::{Constant, Type};
use super::display::{add_type_name, representation};
use super::{Problem, Target, not_constant, unsupported, wrong};

/// The protocols that each `AppEnum` has.
const PLAIN_PROTOCOLS: [&str; 7] = [
    "AppEnum",
    "AppValue",
    "CaseDisplayRepresentable",
    "PersistentlyIdentifiable",
    "StaticDisplayRepresentable",
    "TypeDisplayRepresentable",
    "_IntentValue",
];

/// What the description of an intent needs to know about an enum.
#[derive(Debug)]
pub(super) struct Enum<'a> {
    pub(super) identifier: &'a str,
    /// The name of each case, and its `rawValue`.
    cases: Vec<(&'a str, &'a str)>,
}

/// The enums in the description, with their full names.
pub(super) type Enums<'a> = BTreeMap<&'a str, Enum<'a>>;

impl<'a> Enum<'a> {
    /// The name and the `rawValue` of a case such as `.small`. Another static member has none.
    pub(super) fn case(&self, value: Constant<'_>) -> Option<(&'a str, &'a str)> {
        let name = value.member()?;
        self.cases.iter().find(|it| it.0 == name).copied()
    }
}

/// What the system reads about an enum.
pub(super) fn describe<'a>(it: Type<'a>, target: Target<'_>) -> Result<(Enum<'a>, Value), Problem> {
    if let Some(other) = it.protocols().find(|it| !PLAIN_PROTOCOLS.contains(it)) {
        return unsupported(format!("the protocol {other} is not supported"));
    }
    let identifier = it.identifier()?;
    let (Some(name), Some(titles)) = (
        it.property("typeDisplayRepresentation"),
        it.property("caseDisplayRepresentations"),
    ) else {
        return unsupported("the compiler does not say how it is displayed");
    };
    let cases: Vec<_> = it.cases().collect();
    let titles = titles.read(|value| {
        let Some(entries) = value.entries() else {
            return not_constant(titles.name());
        };
        let titles: BTreeMap<_, _> = entries
            .filter_map(|(case, title)| Some((case.member()?, title)))
            .collect();
        let described = cases.iter().map(|(case, raw_value)| {
            let Some(title) = titles.get(case) else {
                return wrong(
                    "Protocol 'AppEnum' requires 'caseDisplayRepresentations' to be exhaustive",
                );
            };
            let title = representation(*title, case)?;
            Ok(json!({ "displayRepresentation": title, "identifier": raw_value }))
        });
        described.collect::<Result<Vec<_>, _>>()
    })?;
    let mut out = json!({
        "assistantDefinedSchemas": [],
        "availabilityAnnotations": availability(it, target.minimum_os).0,
        "cases": titles,
        "effectiveBundleIdentifiers": [],
        "fullyQualifiedTypeName": it.name(),
        "identifier": identifier,
        "isSystem": false,
        "mangledTypeName": it.mangled_name(),
        "mangledTypeNameByBundleIdentifier": {},
        "systemProtocolMetadata": [],
        "visibilityMetadata": { "assistantOnly": false, "isDiscoverable": true },
    });
    name.read(|value| add_type_name(&mut out, value))?;
    Ok((Enum { identifier, cases }, out))
}
