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
    /// The name of each case, and its value for a default. For an enum of this target, it is the
    /// `rawValue`.
    cases: Vec<(&'a str, &'a str)>,
    /// The enum is from the description of another module, which has the `rawValue` of each case and
    /// not its name.
    is_other: bool,
}

/// The enums in the description, with their full names.
pub(super) type Enums<'a> = BTreeMap<&'a str, Enum<'a>>;

impl<'a> Enum<'a> {
    /// An enum of another module, from its description. As in Apple's tool, the value of a case is
    /// its title when the `rawValue` is also the name, and else the name.
    pub(super) fn other(description: &'a Value) -> Self {
        let cases = description["cases"].as_array().into_iter().flatten();
        let cases = cases.filter_map(|it| {
            let title = &it["displayRepresentation"]["title"]["key"];
            Some((it["identifier"].as_str()?, title.as_str()?))
        });
        Self {
            identifier: description["identifier"].as_str().unwrap_or_default(),
            cases: cases.collect(),
            is_other: true,
        }
    }

    /// The name and the value of a case such as `.small`. Another static member has none.
    pub(super) fn case<'b>(&'b self, value: Constant<'b>) -> Option<(&'b str, &'b str)> {
        let name = value.member()?;
        let known = self.cases.iter().find(|it| it.0 == name).copied();
        known.or_else(|| self.is_other.then_some((name, name)))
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
    Ok((
        Enum {
            identifier,
            cases,
            is_other: false,
        },
        out,
    ))
}
