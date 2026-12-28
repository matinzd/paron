//! A `@UnionValue`: a value that has one of several types. The macro also makes an enum of its cases,
//! which is in the description like another enum.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::constants::{Constant, Type};
use super::known::Known;
use super::types::ValueType;

#[derive(Debug)]
pub(super) struct Union<'a> {
    /// The full name of the enum of its cases.
    pub(super) cases: &'a str,
    /// The type of a parameter with such a value.
    pub(super) value_type: Value,
}

/// The unions with their full names. One without a description has a type that is not supported.
pub(super) type Unions<'a> = BTreeMap<&'a str, Option<Union<'a>>>;

/// The enum of the cases of a union.
pub(super) fn cases(union: Type<'_>) -> Option<&str> {
    Some(union.associated("Cases")?.name())
}

/// Describe the unions. Apple's tool does it in the order of their names and leaves out a type that is
/// a later union, so that a union never has itself in it.
pub(super) fn describe<'a>(all: &[Type<'a>], known: &mut Known<'a>) {
    let mut all = all.to_vec();
    all.sort_by_cached_key(|it| sort_key(it.name()));
    known.unions = Unions::new();
    for (index, it) in all.iter().enumerate() {
        let described = union(*it, &all[index..], known);
        known.unions.insert(it.name(), described);
    }
}

fn union<'a>(it: Type<'a>, later: &[Type<'_>], known: &Known<'_>) -> Option<Union<'a>> {
    let cases = cases(it)?;
    let identifier = known.enums.get(cases)?.identifier;
    let types = it.property("allIntentValueTypes")?.value().elements()?;
    let types = types.map(Constant::type_name).filter(|name| {
        let member = ValueType::name_of_member(name);
        later.iter().all(|it| it.name() != member)
    });
    let types = types.map(|name| Some(ValueType::of(name, known).ok()?.describe()));
    let value_type = json!({ "alternative": { "wrapper": {
        "appEnumIdentifier": identifier,
        "memberValueTypes": types.collect::<Option<Vec<_>>>()?,
    } } });
    Some(Union { cases, value_type })
}

/// A part of a name, in the order of the Finder: signs, then numbers by their value, then letters.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Underscore,
    Dot,
    Number(usize, String),
    Letter(String),
}

/// What to sort a name by. Letters with an accent come last, which is not the order of the Finder.
fn sort_key(name: &str) -> (Vec<Part>, &str) {
    let mut parts = Vec::new();
    let mut rest = name;
    while let Some(first) = rest.chars().next() {
        let digits = rest.len()
            - rest
                .trim_start_matches(|it: char| it.is_ascii_digit())
                .len();
        parts.push(match first {
            '_' => Part::Underscore,
            '.' => Part::Dot,
            '0'..='9' => {
                let number = rest[..digits].trim_start_matches('0');
                Part::Number(number.len(), number.into())
            }
            _ => Part::Letter(first.to_lowercase().collect()),
        });
        rest = &rest[digits.max(first.len_utf8())..];
    }
    (parts, name)
}

#[test]
fn the_names_are_in_the_order_of_apples_tool() {
    // Each union had a list of each other one, and Apple's tool wrote the earlier ones.
    let names = [
        "m._A", "m.A", "m.A_b", "m.A2", "m.A10", "m.aB", "m.Abc", "m.E", "m.f", "m.K1", "m.Ou",
        "m.Out.b", "m.Out.Q", "m.OutA", "m.Z", "m.z9", "m.Z10",
    ];
    assert!(names.is_sorted_by_key(|it| sort_key(it)));
}
