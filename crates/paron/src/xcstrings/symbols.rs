//! The names that code uses for the texts of a catalogue, such as `Text(.welcome)`.
//!
//! `xcstringstool` writes them as Swift code, for the texts that a person added by hand. The
//! code and the messages are compared with those of Xcode 27.2.

mod arguments;
mod names;

use std::collections::BTreeMap;

use crate::formats::json::{self, Json};
use crate::formats::swift_text::escape_swift;
use arguments::Argument;

/// The Swift file, and what the tool says about the catalogue.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Generated {
    /// Empty when no text gets a name.
    pub code: String,
    /// The texts that can't have a name, each one line. The others are in the code.
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

/// A text with its name.
struct Symbol<'a> {
    key: &'a str,
    entry: &'a Json,
    name: String,
    arguments: Vec<Argument>,
}

/// Write the names of the texts in the catalogue `text`, which is called `table`.
pub fn generate(text: &str, table: &str) -> Result<Generated, String> {
    let catalogue = json::parse(text)?;
    let Some(Json::Object(entries)) = catalogue.get("strings") else {
        return Err("the catalogue has no strings".to_string());
    };
    let source = catalogue.get("sourceLanguage").and_then(Json::as_str);
    let mut generated = Generated::default();
    let mut symbols: Vec<Symbol> = Vec::new();
    for (key, entry) in entries {
        let is_manual = entry.get("extractionState").and_then(Json::as_str) == Some("manual");
        if !is_manual || entry.get("generatesSymbol") == Some(&Json::Bool(false)) {
            continue;
        }
        check(key, entry)?;
        let read = || {
            let name = names::of_text(key)?;
            let (arguments, warnings) = arguments::read(key, entry, source.unwrap_or("en"))?;
            Ok::<_, String>((name, arguments, warnings))
        };
        match read() {
            Ok((name, arguments, warnings)) => {
                generated.warnings.extend(warnings);
                symbols.push(Symbol {
                    key,
                    entry,
                    name,
                    arguments,
                });
            }
            Err(error) => generated.errors.push(in_all_languages(&error, key)),
        }
    }

    let mut same: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for symbol in &symbols {
        same.entry(symbol.declaration())
            .or_default()
            .push(symbol.key);
    }
    symbols.retain(|symbol| {
        let keys = &same[&symbol.declaration()];
        if keys.len() > 1 {
            let others = keys.iter().filter(|key| **key != symbol.key);
            let others: Vec<String> = others.map(|key| format!("“{key}”")).collect();
            let error = format!(
                "This string key would generate the same symbol as {}. Please change the key or \
                 disable symbol generation for this string.",
                listed(&others)
            );
            generated.errors.push(in_all_languages(&error, symbol.key));
        }
        keys.len() == 1
    });
    if !symbols.is_empty() {
        let namespace = match table {
            "Localizable" => None,
            _ => Some(names::of_table(table)?),
        };
        generated.code = code(&symbols, table, namespace.as_deref());
    }
    Ok(generated)
}

/// Stop at a text that is damaged.
fn check(key: &str, entry: &Json) -> Result<(), String> {
    let Some(Json::Object(localizations)) = entry.get("localizations") else {
        return Ok(());
    };
    for (language, localization) in localizations {
        let kinds = ["stringUnit", "stringSet", "variations"];
        let unit = localization.get("stringUnit");
        if kinds.iter().all(|kind| localization.get(kind).is_none())
            || unit.is_some_and(|unit| unit.get("value").is_none())
        {
            return Err(format!("the '{key}' entry in {language} has no text"));
        }
    }
    Ok(())
}

fn in_all_languages(message: &str, key: &str) -> String {
    format!("{message} (allLocales: {key})")
}

/// `“a”, “b”, and “c”`
fn listed(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [one, other] => format!("{one} and {other}"),
        [others @ .., last] => format!("{}, and {last}", others.join(", ")),
    }
}

impl Symbol<'_> {
    /// What must be different for two names, as the compiler sees them.
    fn declaration(&self) -> String {
        if self.arguments.is_empty() {
            return format!("var {}", self.name);
        }
        let arguments = self.arguments.iter().enumerate();
        let arguments = arguments.map(|(at, argument)| argument.parameter(at));
        format!(
            "func {}({})",
            self.name,
            arguments.collect::<Vec<_>>().join(", ")
        )
    }
}

fn code(symbols: &[Symbol<'_>], table: &str, namespace: Option<&str>) -> String {
    let mut out = format!(
        "// \n\
         // GeneratedStringSymbols_{table}.swift\n\
         // Auto-Generated symbols for localized strings defined in “{table}.xcstrings”.\n\
         // \n"
    );
    out += START;
    let pad = if namespace.is_some() {
        "        "
    } else {
        "    "
    };
    let members = symbols.iter().map(|symbol| member(symbol, table, pad));
    let members = members.collect::<Vec<_>>().join("\n");
    match namespace {
        Some(name) => {
            out += &format!(
                "    /// Namespace for strings in file “{}.xcstrings”.\n    enum {name} {{\n{members}    }}\n",
                inside(table)
            );
        }
        None => out += &members,
    }
    out.push('}');
    out
}

const START: &str = "
import Foundation

#if SWIFT_PACKAGE
private nonisolated let resourceBundle = Foundation.Bundle.module
@available(macOS 13, iOS 16, tvOS 16, watchOS 9, *)
private nonisolated let resourceBundleDescription = LocalizedStringResource.BundleDescription.atURL(resourceBundle.bundleURL)
#else

private class ResourceBundleClass {}
@available(macOS 13, iOS 16, tvOS 16, watchOS 9, *)
private nonisolated let resourceBundleDescription = LocalizedStringResource.BundleDescription.forClass(ResourceBundleClass.self)
#endif

@available(macOS 13, iOS 16, tvOS 16, watchOS 9, *)
nonisolated extension LocalizedStringResource {
";

fn member(symbol: &Symbol<'_>, table: &str, pad: &str) -> String {
    let comment = symbol.entry.get("comment").and_then(Json::as_str);
    let comment = comment.map_or(String::new(), |text| {
        format!("{pad} {}\n{pad} \n", inside(text))
    });
    let default = if symbol.arguments.is_empty() {
        String::new()
    } else {
        let arguments = symbol.arguments.iter().enumerate();
        let arguments = arguments.map(|(at, argument)| argument.interpolation(at));
        format!(" defaultValue: \"{}\",", arguments.collect::<String>())
    };
    let colon = if symbol.arguments.is_empty() {
        ":"
    } else {
        " ->"
    };
    format!(
        "{pad}/**
{comment}{pad} Localized string for key “{}” in table “{}.xcstrings”.
{pad} */
{pad}static {}{colon} LocalizedStringResource {{
{pad}    LocalizedStringResource(\"{}\",{default} table: \"{}\", bundle: resourceBundleDescription)
{pad}}}
",
        inside(symbol.key),
        inside(table),
        symbol.declaration(),
        literal(symbol.key),
        literal(table),
    )
}

/// The text as a part of a comment, which it must not end.
fn inside(comment: &str) -> String {
    comment.replace("*/", "* /").replace("/*", "/ *")
}

/// The text of a string. Only the names of assets have a backslash before `'`.
fn literal(text: &str) -> String {
    let parts: Vec<String> = text.split('\'').map(escape_swift).collect();
    parts.join("'")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fixtures::fixture;

    /// Hundreds of texts with all kinds of arguments, compared with Xcode 27.2.
    #[test]
    fn texts_have_the_code_of_xcode() {
        let read =
            |name: &str| std::fs::read_to_string(fixture(format!("ResourceNames/{name}"))).unwrap();
        for table in ["Texts", "Substitutions"] {
            let made = generate(&read(&format!("{table}.xcstrings")), table).unwrap();

            let expected = read(&format!("{table}.swift"));
            for (made, expected) in made.code.lines().zip(expected.lines()) {
                assert_eq!(made, expected);
            }
            assert_eq!(made.code, expected);
            let mut messages: Vec<String> = Vec::new();
            messages.extend(made.errors.iter().map(|it| format!("error: {it}")));
            messages.extend(made.warnings.iter().map(|it| format!("warning: {it}")));
            messages.sort();
            assert_eq!(
                messages.join("\n"),
                read(&format!("{table}.txt")).trim_end()
            );
        }
    }

    fn made(strings: &str) -> Result<Generated, String> {
        let text = format!(r#"{{"sourceLanguage":"en","version":"1.0","strings":{{{strings}}}}}"#);
        generate(&text, "Localizable")
    }

    #[test]
    fn only_texts_of_a_person_have_a_name() {
        let made = made(
            r#""a":{},"b":{"extractionState":"stale"},
               "c":{"extractionState":"manual","generatesSymbol":false}"#,
        );
        assert_eq!(made, Ok(Generated::default()));
    }

    #[test]
    fn an_argument_can_be_used_twice_with_its_name() {
        let made = |text: &str| {
            made(&format!(
                r#""k":{{"extractionState":"manual","localizations":{{"en":{{
                "stringUnit":{{"state":"translated","value":"{text}"}}}}}}}}"#
            ))
            .unwrap()
        };
        for (text, arguments) in [
            ("%1$(n)lld and %1$(n)lld", "k(n: Int)"),
            ("%(n)lld and %1$(n)lld", "k(n: Int)"),
            ("%1$(n)lld %2$@ %1$(n)lld", "k(n: Int, _ arg2: String)"),
        ] {
            let made = made(text);
            assert!(made.code.contains(arguments), "{text}: {made:?}");
        }
        for text in [
            "%1$(n)lld and %2$(n)lld",
            "%(n)lld and %(n)lld",
            "%(n)arg %(n)arg",
        ] {
            assert_eq!(made(text).errors.len(), 1, "{text}");
        }
    }

    #[test]
    fn two_texts_with_one_name_have_none() {
        let made = made(
            r#""a b":{"extractionState":"manual"},"a-b":{"extractionState":"manual"},
               "c":{"extractionState":"manual"}"#,
        )
        .unwrap();
        assert_eq!(made.errors.len(), 2);
        assert!(made.errors[0].contains("the same symbol as “a-b”"));
        assert!(made.code.contains("static var c:"));
        assert!(!made.code.contains("aB"));
    }

    #[test]
    fn a_damaged_text_stops_the_file() {
        let made = made(r#""a":{"extractionState":"manual","localizations":{"en":{}}}"#);
        assert!(made.unwrap_err().contains("'a' entry in en"));
    }
}
