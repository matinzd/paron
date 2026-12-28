//! The types of a target that the description of another type names.

use std::collections::BTreeMap;

use super::constants::Type;
use super::enums::Enums;

#[derive(Debug, Default)]
pub(super) struct Known<'a> {
    pub(super) enums: Enums<'a>,
    /// The entities and their queries, with their full names.
    pub(super) types: BTreeMap<&'a str, Type<'a>>,
    /// The intents, with their full names.
    pub(super) intents: BTreeMap<&'a str, Type<'a>>,
}

/// The app gives the values that the user can choose.
pub(super) const OPTIONS: u8 = 1;
/// It also searches them for a text.
const SEARCH: u8 = 2;

impl<'a> Known<'a> {
    pub(super) fn entity(&self, name: &str) -> Option<Type<'a>> {
        self.types.get(name).copied().filter(|it| is_entity(*it))
    }

    /// Whether the description has this query, or the system has it.
    pub(super) fn has_query(&self, name: &str) -> bool {
        name.starts_with("AppIntents.") || self.types.get(name).is_some_and(|it| is_query(*it))
    }

    /// How a query finds the values of a parameter. The one of the system finds none.
    pub(super) fn options(&self, query: &str) -> u8 {
        match self.types.get(query) {
            Some(it) if it.conforms_to("EntityStringQuery") => SEARCH,
            Some(_) => OPTIONS,
            None => 0,
        }
    }
}

pub(super) fn is_entity(it: Type<'_>) -> bool {
    it.conforms_to("AppEntity") || it.conforms_to("TransientAppEntity")
}

pub(super) fn is_query(it: Type<'_>) -> bool {
    it.conforms_to("EntityQuery")
}
