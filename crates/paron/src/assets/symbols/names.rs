//! The name in code of an asset or a namespace.

use unicode_segmentation::UnicodeSegmentation;

/// The words that `actool` puts in backticks as the name of an asset.
const KEYWORDS: &[&str] = &[
    "as",
    "associatedtype",
    "break",
    "case",
    "catch",
    "class",
    "continue",
    "default",
    "defer",
    "deinit",
    "do",
    "else",
    "enum",
    "extension",
    "fallthrough",
    "false",
    "fileprivate",
    "for",
    "func",
    "guard",
    "if",
    "import",
    "in",
    "init",
    "inout",
    "internal",
    "is",
    "let",
    "nil",
    "operator",
    "precedencegroup",
    "private",
    "protocol",
    "public",
    "repeat",
    "rethrows",
    "return",
    "self",
    "static",
    "struct",
    "subscript",
    "super",
    "switch",
    "throw",
    "throws",
    "true",
    "try",
    "typealias",
    "var",
    "where",
    "while",
];

/// The ones for the name of a namespace, which starts with a capital.
const TYPE_KEYWORDS: &[&str] = &["Any", "Protocol", "Self", "Type"];

/// The digit zero of each script. The other nine follow it.
const ZEROS: &[u32] = &[
    0x30, 0x660, 0x6F0, 0x7C0, 0x966, 0x9E6, 0xA66, 0xAE6, 0xB66, 0xBE6, 0xC66, 0xCE6, 0xD66,
    0xDE6, 0xE50, 0xED0, 0xF20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90,
    0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0, 0xFF10,
    0x104A0, 0x10D30, 0x10D40, 0x11066, 0x110F0, 0x11136, 0x111D0, 0x112F0, 0x11450, 0x114D0,
    0x11650, 0x116C0, 0x116D0, 0x116DA, 0x11730, 0x118E0, 0x11950, 0x11BF0, 0x11C50, 0x11D50,
    0x11DA0, 0x11DE0, 0x11F50, 0x16130, 0x16A60, 0x16AC0, 0x16B50, 0x16D70, 0x1CCF0, 0x1D7CE,
    0x1D7D8, 0x1D7E2, 0x1D7EC, 0x1D7F6, 0x1E140, 0x1E2F0, 0x1E4F0, 0x1E5F1, 0x1E950, 0x1FBF0,
];

/// The name of an asset as a static property in Swift, or nothing when the asset has no
/// letter or digit in its name.
pub(super) fn property(name: &str) -> Option<String> {
    let words = without_kind(words(name));
    let mut symbol = if is_capital(&words) {
        words.join("_")
    } else {
        let (first, others) = words.split_first()?;
        // Not of the whole word, which changes a sigma at its end.
        let first = first.chars().flat_map(char::to_lowercase).collect();
        others
            .iter()
            .fold(first, |name: String, word| name + &capitalized(word))
    };
    finish(&mut symbol, KEYWORDS)?;
    Some(symbol)
}

/// The name of a namespace as a type in Swift.
pub(super) fn type_name(name: &str) -> Option<String> {
    let words = without_kind(words(name));
    let mut symbol = if is_capital(&words) {
        words.join("_")
    } else {
        words.iter().map(|word| capitalized(word)).collect()
    };
    finish(&mut symbol, TYPE_KEYWORDS)?;
    Some(symbol)
}

/// The end of the name of a constant in Objective-C, which keeps every word, but only the
/// characters of ASCII. Capitals keep the others too.
pub(super) fn constant(name: &str) -> Option<String> {
    let words = words(name);
    let symbol = match words.as_slice() {
        [] => return None,
        [word] if is_capital(&words) => word.clone(),
        _ if is_capital(&words) => format!("_{}", words.join("_")),
        _ => {
            let words: String = words.iter().map(|word| capitalized(word)).collect();
            words.graphemes(true).filter(|it| it.is_ascii()).collect()
        }
    };
    (!symbol.is_empty()).then_some(symbol)
}

fn finish(symbol: &mut String, keywords: &[&str]) -> Option<()> {
    if symbol.chars().next()?.is_ascii_digit() {
        symbol.insert(0, '_');
    } else if keywords.contains(&symbol.as_str()) {
        *symbol = format!("`{symbol}`");
    }
    Some(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Upper,
    Digit,
    Other,
}

/// The words of a name. Only letters and numbers are in them, with the marks on them.
fn words(name: &str) -> Vec<String> {
    let mut words = Vec::new();
    for part in name
        .graphemes(true)
        .collect::<Vec<_>>()
        .split(|it| kind(it).is_none())
    {
        let kinds: Vec<Kind> = part.iter().filter_map(|it| kind(it)).collect();
        let mut start = 0;
        for at in 1..part.len() {
            let is_new = match (kinds[at - 1], kinds[at]) {
                (Kind::Upper, Kind::Upper) => {
                    // The last capital belongs to the small letters after it.
                    kinds.get(at + 1) == Some(&Kind::Other) && is_small(part[at + 1])
                }
                (Kind::Upper, Kind::Other) => false,
                (before, now) => before != now,
            };
            if is_new {
                words.push(part[start..at].concat());
                start = at;
            }
        }
        if start < part.len() {
            words.push(part[start..].concat());
        }
    }
    words
}

fn kind(character: &str) -> Option<Kind> {
    let first = character.chars().next()?;
    match first {
        _ if first.is_uppercase() => Some(Kind::Upper),
        _ if first.is_alphabetic() => Some(Kind::Other),
        _ if first.is_numeric() => Some(Kind::Digit),
        _ => None,
    }
}

fn is_small(character: &str) -> bool {
    character.starts_with(char::is_lowercase)
}

/// Drop what only says that the asset is an image or a colour.
fn without_kind(mut words: Vec<String>) -> Vec<String> {
    let is_kind = |word: &String| {
        ["image", "color"]
            .iter()
            .any(|it| word.eq_ignore_ascii_case(it))
    };
    while words.len() > 1 && words.last().is_some_and(is_kind) {
        words.pop();
    }
    words
}

/// Whether the words have only capitals and digits.
fn is_capital(words: &[String]) -> bool {
    words.iter().flat_map(|word| word.chars()).all(|it| {
        is_title(it)
            || is_capital_letter(it)
            || ZEROS
                .iter()
                .any(|zero| (*zero..zero + 10).contains(&u32::from(it)))
    })
}

/// Not a Roman number or a letter in a circle or a square.
fn is_capital_letter(character: char) -> bool {
    character.is_uppercase()
        && !matches!(
            character,
            '\u{2160}'..='\u{216F}'
                | '\u{24B6}'..='\u{24CF}'
                | '\u{1F130}'..='\u{1F149}'
                | '\u{1F150}'..='\u{1F169}'
                | '\u{1F170}'..='\u{1F189}'
        )
}

/// One character of two letters, of which the first is a capital: `ǅ`.
fn is_title(character: char) -> bool {
    matches!(character, '\u{1C5}' | '\u{1C8}' | '\u{1CB}' | '\u{1F2}' | '\u{1F88}'..='\u{1F8F}' | '\u{1F98}'..='\u{1F9F}' | '\u{1FA8}'..='\u{1FAF}' | '\u{1FBC}' | '\u{1FCC}' | '\u{1FFC}')
}

fn capitalized(word: &str) -> String {
    let mut characters = word.chars();
    let first = characters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(characters).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::json::{self, Json};
    use crate::test_fixtures::fixture;

    /// `asset-names.json` has the names that Xcode 27.2 gives, for Swift and Objective-C.
    #[test]
    fn assets_have_the_names_of_xcode() {
        let recorded = fixture("ResourceNames/asset-names.json");
        let recorded = json::parse(&std::fs::read_to_string(recorded).unwrap()).unwrap();
        let Json::Object(recorded) = recorded else {
            panic!("not an object");
        };
        assert!(recorded.len() > 400);
        for (name, expected) in &recorded {
            let Json::Array(expected) = expected else {
                panic!("{name:?} has no list");
            };
            let made = [property(name), constant(name)];
            let made: Vec<_> = made.iter().map(Option::as_deref).collect();
            let expected: Vec<_> = expected.iter().map(Json::as_str).collect();
            assert_eq!(made, expected, "{name:?}");
        }
    }
}
