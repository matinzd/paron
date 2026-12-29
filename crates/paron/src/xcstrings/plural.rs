//! The plurals of a text, such as `1 file` and `3 files`.
//!
//! A `.stringsdict` has them. Its text refers to the plural, and says which argument is the
//! number. The rules and the messages are those of `xcstringstool` of Xcode 27.2.

use std::collections::BTreeSet;

use super::specifiers::{Piece, SUBSTITUTION, Specifier, VALUE, pieces, without_names};
use crate::formats::plist::{Plist, PlistDict};

/// The name of the plural in its text. A catalogue has none for it.
const NAME: &str = "value";

/// The entry of a `.stringsdict`, with a warning when more than one argument can be the number.
///
/// `cases` has the text for each case, such as `one` and `other`. When they do not say for sure which
/// argument is the number, or its type, `source_texts` can: the ones at the same place in the source
/// language.
pub(super) fn entry(
    cases: &[(String, String)],
    source_texts: &[&str],
) -> Result<(Plist, Option<String>), String> {
    let cases: Vec<_> = cases
        .iter()
        .map(|(case, text)| (case, without_names(text)))
        .collect();
    for (_, text) in &cases {
        let mut specifiers = numbered(text).into_iter().map(|(_, it)| it);
        if let Some(specifier) = specifiers.find(|it| it.conversion == SUBSTITUTION) {
            let name = specifier.name.unwrap_or_default();
            return Err(format!(
                "Cannot reference substitution '{name}' from here because it is not a plain string"
            ));
        }
    }
    let own = Numbers::of(cases.iter().map(|(_, text)| text.as_str()));
    let source = Numbers::of(source_texts.iter().copied());
    let conversion = own.conversion(&source)?;
    let position = only(&own.positions).or(only(&source.positions));
    let is_unsure = position.is_none() && own.conversions.len() == 1;
    let warning = is_unsure.then(|| {
        format!(
            "Cannot reliably infer argument number for plural variation because %{conversion} is \
             used in multiple positions. Use an explicit substitution instead."
        )
    });
    let position = *position.or(own.positions.first()).unwrap_or(&1);

    // The number is the first argument when nothing says another one. Then each argument needs
    // its own position.
    let (number, rule) = if position == 1 {
        (String::new(), rule(conversion, cases))
    } else {
        let cases = cases.iter().map(|(case, it)| (*case, with_positions(it)));
        (format!("{position}$"), rule(conversion, cases))
    };
    let entry = vec![
        text("NSStringLocalizedFormatKey", &format!("%{number}#@{NAME}@")),
        (NAME.to_string(), rule),
    ];
    Ok((Plist::Dict(PlistDict::from_entries(entry)), warning))
}

/// The rule for a plural whose number has this type.
pub(super) fn rule<'a>(
    conversion: &str,
    cases: impl IntoIterator<Item = (&'a String, String)>,
) -> Plist {
    let mut rule = vec![
        text("NSStringFormatSpecTypeKey", "NSStringPluralRuleType"),
        text("NSStringFormatValueTypeKey", conversion),
    ];
    rule.extend(cases.into_iter().map(|(case, it)| text(case, &it)));
    Plist::Dict(PlistDict::from_entries(rule))
}

/// The type of the number in the texts of a plural.
pub(super) fn conversion<'a>(texts: impl Iterator<Item = &'a str>) -> Result<String, String> {
    let numbers = Numbers::of(texts);
    numbers.conversion(&numbers).cloned()
}

/// The numbers in some texts: their types, and the positions of their arguments.
struct Numbers {
    conversions: BTreeSet<String>,
    positions: BTreeSet<usize>,
}

impl Numbers {
    fn of<'a>(texts: impl Iterator<Item = &'a str>) -> Self {
        let numbers = texts.flat_map(numbered).filter(|(_, it)| is_number(it));
        let (positions, conversions) = numbers.map(|(at, it)| (at, it.conversion)).unzip();
        Self {
            conversions,
            positions,
        }
    }

    /// The type of the number, from the texts of the source language when these do not say it.
    fn conversion<'a>(&'a self, source: &'a Self) -> Result<&'a String, String> {
        let conversion = only(&self.conversions).or(only(&source.conversions));
        conversion.ok_or_else(|| {
            let message = match self.conversions.is_empty() {
                true => {
                    "Plural variation requires referencing the number in the string. To maintain \
                     grammatical correctness for strings that do not reference the number of \
                     items, use separate top-level strings for one and greater than one."
                }
                false => {
                    "Cannot infer format specifier for string group because more than one \
                     numerical specifier was found"
                }
            };
            message.to_string()
        })
    }
}

/// The value of a set that has no other one.
fn only<T: Ord>(set: &BTreeSet<T>) -> Option<&T> {
    set.first().filter(|_| set.len() == 1)
}

fn text(key: &str, value: &str) -> (String, Plist) {
    (key.to_string(), Plist::String(value.to_string()))
}

/// The specifiers of a text, each with the position of its argument.
fn numbered(text: &str) -> Vec<(usize, Specifier)> {
    let mut count = 0;
    let specifiers = pieces(text).into_iter().filter_map(|piece| match piece {
        Piece::Specifier(specifier) if specifier.conversion != VALUE => Some(specifier),
        _ => None,
    });
    specifiers
        .map(|specifier| {
            let position = specifier.position.unwrap_or_else(|| {
                count += 1;
                count
            });
            (position, specifier)
        })
        .collect()
}

fn is_number(specifier: &Specifier) -> bool {
    !specifier
        .conversion
        .ends_with(['@', 'c', 'C', 's', 'S', 'p', '#'])
}

/// `%@ has %d` as `%1$@ has %2$d`
fn with_positions(text: &str) -> String {
    let mut numbered = numbered(text).into_iter();
    pieces(text)
        .into_iter()
        .map(|piece| match piece {
            Piece::Text(text) => text.to_string(),
            Piece::Specifier(specifier) if specifier.conversion == VALUE => specifier.source(),
            Piece::Specifier(specifier) => {
                let position = numbered.next().map(|(position, _)| position);
                Specifier {
                    position,
                    ..specifier
                }
                .source()
            }
        })
        .collect()
}
