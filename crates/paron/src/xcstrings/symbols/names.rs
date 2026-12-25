//! The name in code of a text or an argument.

use unicode_segmentation::UnicodeSegmentation;

use super::arguments::without_specifiers;

/// The words that `xcstringstool` puts in backticks.
const KEYWORDS: &[&str] = &[
    "as",
    "associatedtype",
    "await",
    "borrowing",
    "break",
    "case",
    "catch",
    "class",
    "consuming",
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
    "nonisolated",
    "open",
    "operator",
    "precedencegroup",
    "private",
    "protocol",
    "public",
    "repeat",
    "rethrows",
    "return",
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
    "_",
];

/// Why there is no name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Problem {
    /// Nothing in it can be a part of a name.
    Empty,
    /// Swift does not allow it, also not in backticks.
    Reserved,
}

/// The name of the text with a key, or the message of Xcode.
pub(super) fn of_text(key: &str) -> Result<String, String> {
    name(key, &without_specifiers(key), property_part).map_err(|problem| {
        let message = match problem {
            Problem::Empty if key.is_empty() => "Unable to derive a symbol name from this key.",
            Problem::Empty => {
                "Unable to derive a symbol name from this key. It only contains characters that \
                 are invalid in Swift."
            }
            Problem::Reserved => {
                "This key is too close to a reserved keyword in Swift. Please rename the key."
            }
        };
        message.to_string()
    })
}

/// The label of an argument.
pub(super) fn of_argument(label: &str) -> Result<String, Problem> {
    name(label, label, property_part)
}

/// The name of the type that has the texts of a table, or the message of Xcode. The texts of
/// `Localizable` are in none.
pub(super) fn of_table(table: &str) -> Result<String, String> {
    if KEYWORDS.contains(&table) {
        return Ok(format!("`{table}`"));
    }
    name(table, table, |_, part| capitalized(part)).map_err(|problem| match problem {
        Problem::Empty => {
            format!(
                "Unable to create symbols for the table name “{table}”. Please rename the file."
            )
        }
        Problem::Reserved => "This table name is too close to a reserved keyword in Swift. Please \
                              rename the file."
            .to_string(),
    })
}

/// The name for `text`, whose parts `write` changes, with whether it is the first one. The words that are types in Swift count only when they are all of
/// `original`.
fn name(original: &str, text: &str, write: fn(bool, &str) -> String) -> Result<String, Problem> {
    match original {
        "Any" | "Self" => return Ok(format!("`{original}`")),
        "Type" | "Protocol" => return Err(Problem::Reserved),
        _ => {}
    }
    let parts = parts(text);
    let first = text.chars().find(|it| *it == '_' || is_kept(*it));
    let mut name = String::new();
    if first == Some('_') {
        name.push('_');
    }
    for part in &parts {
        name += &write(name.is_empty(), part);
    }
    match name.chars().next() {
        None => return Err(Problem::Empty),
        Some(first) if first != '_' && !is_start(first) => name.insert(0, '_'),
        _ => {}
    }
    if name == "self" {
        return Err(Problem::Reserved);
    }
    if KEYWORDS.contains(&name.as_str()) {
        name = format!("`{name}`");
    }
    Ok(name)
}

/// The parts that start with a capital in the name.
fn parts(text: &str) -> Vec<String> {
    let characters: Vec<char> = text.chars().collect();
    let starts = starts(text);
    let mut parts: Vec<String> = Vec::new();
    let (mut is_in_word, mut is_left_out) = (false, false);
    // Whether a letter after this one, which has no capitals, starts a part.
    let mut has_no_case = false;
    for (at, character) in characters.iter().copied().enumerate() {
        if matches!(character, '\'' | '’') {
            // The one in `it's` is just left out.
            let is_letter = |it: &char| it.is_alphabetic();
            let before = (0..at).rev().find(|at| starts[*at]);
            if before.is_some_and(|at| is_letter(&characters[at]))
                && characters.get(at + 1).is_some_and(is_letter)
            {
                continue;
            }
        }
        if !is_kept(character) {
            is_in_word = false;
            is_left_out = true;
            continue;
        }
        // A mark goes with the letter before it.
        is_left_out &= !starts[at];
        if is_left_out {
            continue;
        }
        let has_case = has_case(character);
        match parts.last_mut() {
            Some(part) if is_in_word && !(has_case && has_no_case) => part.push(character),
            _ => parts.push(character.to_string()),
        }
        is_in_word = true;
        if starts[at] {
            has_no_case = !has_case;
        }
    }
    parts
}

/// For each `char`, whether a character starts there: a mark belongs to the letter before it.
fn starts(text: &str) -> Vec<bool> {
    text.graphemes(true)
        .flat_map(|it| (0..it.chars().count()).map(|at| at == 0))
        .collect()
}

fn property_part(is_first: bool, part: &str) -> String {
    if is_first {
        first_part(part)
    } else {
        next_part(part)
    }
}

/// The first part of a name, without the capitals that it starts with: `HTMLView` is
/// `htmlview`.
fn first_part(part: &str) -> String {
    let (capitals, rest) = part.split_at(capitals(part));
    // Not of all of them at once, which changes a sigma at the end.
    let capitals: String = capitals.chars().flat_map(char::to_lowercase).collect();
    capitals + rest
}

/// Another part, which has only the first of them.
fn next_part(part: &str) -> String {
    let length = part.graphemes(true).next().map_or(0, str::len);
    let (first, rest) = part.split_at(length);
    if first.starts_with(is_capital) {
        return first.to_string() + &first_part(rest);
    }
    capitalized(part)
}

fn capitalized(part: &str) -> String {
    let mut rest = part.chars();
    match rest.next() {
        Some(first) if first.is_lowercase() => {
            first.to_uppercase().collect::<String>() + rest.as_str()
        }
        _ => part.to_string(),
    }
}

/// The length of the capitals at the start.
fn capitals(part: &str) -> usize {
    let capitals = part.graphemes(true);
    let capitals = capitals.take_while(|it| it.starts_with(is_capital));
    capitals.map(str::len).sum()
}

fn has_case(character: char) -> bool {
    character.is_lowercase() || character.is_uppercase()
}

/// Whether the letter is a capital. As in Swift, a small one without a capital, such as `ʰ`,
/// counts as both.
fn is_capital(character: char) -> bool {
    character.is_uppercase()
        || (character.is_lowercase() && character.to_uppercase().eq([character]))
}

/// Whether a name can have the character. These are the ones of an identifier in Swift, and
/// `$`, without some that look like a dash or a space.
fn is_kept(character: char) -> bool {
    let is_separator = matches!(
        character,
        '\u{1806}' | '\u{200B}' | '\u{FE63}' | '\u{FF0D}' | '\u{FF3F}'
    );
    !is_separator
        && (is_start(character)
            || is_mark(character)
            || character.is_ascii_digit()
            || character == '$')
}

/// Whether an identifier can start with the character.
fn is_start(character: char) -> bool {
    let code = u32::from(character);
    matches!(
        character,
        'A'..='Z'
            | 'a'..='z' | '\u{A8}' | '\u{AA}' | '\u{AD}' | '\u{AF}' | '\u{B2}'..='\u{B5}' | '\u{B7}'..='\u{BA}' | '\u{BC}'..='\u{BE}' | '\u{C0}'..='\u{D6}' | '\u{D8}'..='\u{F6}' | '\u{F8}'..='\u{2FF}' | '\u{370}'..='\u{167F}' | '\u{1681}'..='\u{180D}' | '\u{180F}'..='\u{1DBF}' | '\u{1E00}'..='\u{1FFF}' | '\u{200B}'..='\u{200D}' | '\u{202A}'..='\u{202E}' | '\u{203F}'..='\u{2040}' | '\u{2054}' | '\u{2060}'..='\u{20CF}' | '\u{2100}'..='\u{218F}' | '\u{2460}'..='\u{24FF}' | '\u{2776}'..='\u{2793}' | '\u{2C00}'..='\u{2DFF}' | '\u{2E80}'..='\u{2FFF}' | '\u{3004}'..='\u{3007}' | '\u{3021}'..='\u{302F}' | '\u{3031}'..='\u{D7FF}' | '\u{F900}'..='\u{FD3D}' | '\u{FD40}'..='\u{FDCF}' | '\u{FDF0}'..='\u{FE1F}' | '\u{FE30}'..='\u{FE44}' | '\u{FE47}'..='\u{FFFD}'
    ) && !is_mark(character)
        || ((0x10000..0xF0000).contains(&code) && code & 0xFFFF < 0xFFFE)
}

/// The marks that an identifier can have, but not at its start.
fn is_mark(character: char) -> bool {
    matches!(
        character,
        '\u{300}'..='\u{36F}'
            | '\u{1DC0}'..='\u{1DFF}'
            | '\u{20D0}'..='\u{20FF}'
            | '\u{FE20}'..='\u{FE2F}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::json::{self, Json};
    use crate::test_fixtures::fixture;

    /// `text-names.json` has the names that Xcode 27.2 gives, or its message.
    #[test]
    fn texts_have_the_names_of_xcode() {
        let recorded = fixture("ResourceNames/text-names.json");
        let recorded = json::parse(&std::fs::read_to_string(recorded).unwrap()).unwrap();
        let Json::Object(recorded) = recorded else {
            panic!("not an object");
        };
        assert!(recorded.len() > 600);
        for (key, expected) in &recorded {
            let expected = match expected.get("error") {
                Some(error) => Err(error.as_str().unwrap().to_string()),
                None => Ok(expected.as_str().unwrap().to_string()),
            };
            assert_eq!(of_text(key), expected, "{key:?}");
        }
    }

    #[test]
    fn a_table_has_a_type() {
        for (table, expected) in [
            ("Errors", "Errors"),
            ("my-table", "MyTable"),
            ("HTMLView", "HTMLView"),
            ("1st", "_1St"),
            ("class", "`class`"),
        ] {
            assert_eq!(of_table(table).as_deref(), Ok(expected));
        }
        assert!(of_table("Type").unwrap_err().contains("reserved keyword"));
        assert!(of_table("!").unwrap_err().contains("table name “!”"));
    }
}
