//! `.xcstrings`: the string catalogue Xcode 15 and later compile to `.strings`.
//!
//! A catalogue is JSON: a source language, and for each key the localisations it
//! has, each holding either a string unit or a set of variations (plurals and
//! device variants). What the system reads is the `.strings` file per language
//! that `xcstrings` compiles it into — and plurals, which need more than
//! key/value pairs, become `.stringsdict`.
//!
//! Only what can be compiled faithfully is compiled: a catalogue using something
//! this does not handle is refused rather than shipped half-translated.

mod plural;
mod specifiers;
pub mod symbols;

use std::collections::BTreeMap;

use crate::formats::json::Json;
use crate::formats::plist::{Plist, PlistDict};
use crate::formats::xmlplist::to_xml;

/// A key's text per language: `(key, text)` pairs, grouped by language.
type Entries = BTreeMap<String, Vec<(String, String)>>;

/// The entries of the `.stringsdict` files, grouped by language.
type PluralEntries = BTreeMap<String, Vec<(String, Plist)>>;

/// One compiled file: where it goes inside the bundle and its contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledStrings {
    /// `<language>.lproj/<table>.strings`, relative to the bundle.
    pub path: String,
    pub contents: String,
}

/// The files of a catalogue, and what the person must know about them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Compiled {
    pub files: Vec<CompiledStrings>,
    pub warnings: Vec<String>,
}

/// Compile a string catalogue.
///
/// `table` is the catalogue's name without the extension — `Localizable` for
/// `Localizable.xcstrings` — which is the name iOS looks the strings up by.
/// `languages` are the ones to compile, or all when there are none.
pub fn compile(text: &str, table: &str, languages: &[&str]) -> Result<Compiled, String> {
    let catalogue = crate::formats::json::parse(text)?;
    let Some(Json::Object(strings)) = catalogue.get("strings") else {
        return Err("the catalogue has no strings".to_string());
    };
    let source_language = catalogue
        .get("sourceLanguage")
        .and_then(|value| value.as_str())
        .unwrap_or("en")
        .to_string();
    // A catalogue compiled by Xcode records no source string for a key whose
    // localisation is itself: the key is the text.
    let _ = source_language;

    let mut plain: Entries = BTreeMap::new();
    let mut plurals: PluralEntries = BTreeMap::new();
    let mut warnings = Vec::new();

    for (key, entry) in strings {
        let wrong = |place: &str| format!("the '{key}' entry is damaged: {place} is no object");
        let Json::Object(_) = entry else {
            return Err(wrong("it"));
        };
        let localizations = match entry.get("localizations") {
            None => continue,
            Some(Json::Object(localizations)) => localizations,
            Some(_) => return Err(wrong("`localizations`")),
        };
        for (language, localization) in localizations {
            if !languages.is_empty() && !languages.contains(&language.as_str()) {
                continue;
            }
            // It is the name of a folder.
            if language.contains('/') {
                return Err(format!("the '{key}' entry has the language {language}"));
            }
            if localization.get("substitutions").is_some() {
                return Err(format!(
                    "the '{key}' entry in {language} has substitutions, which this cannot compile"
                ));
            }
            if let Some(variations) = localization.get("variations") {
                let cases = plural_cases(variations)
                    .map_err(|error| format!("the '{key}' entry in {language} {error}"))?;
                if cases.is_empty() {
                    continue;
                }
                let place = format!("({language}: {key})");
                let (entry, warning) =
                    plural::entry(&cases).map_err(|error| format!("{error} {place}"))?;
                warnings.extend(warning.map(|it| format!("{it} {place}")));
                let entries = plurals.entry(language.clone()).or_default();
                entries.push((key.clone(), entry));
                continue;
            }
            if let Some(unit) = string_unit(localization) {
                plain
                    .entry(language.clone())
                    .or_default()
                    .push((key.clone(), unit));
                continue;
            }
            return Err(format!(
                "the '{key}' entry in {language} is not a string or a plural this can compile"
            ));
        }
    }

    let mut files = Vec::new();
    for (language, entries) in plain {
        let mut text = String::new();
        text.push_str(&format!("/* Compiled from {table}.xcstrings */\n"));
        for (key, value) in &entries {
            text.push_str(&format!("{} = {};\n", quote(key), quote(value)));
        }
        files.push(CompiledStrings {
            path: format!("{language}.lproj/{table}.strings"),
            contents: text,
        });
    }
    for (language, entries) in plurals {
        files.push(CompiledStrings {
            path: format!("{language}.lproj/{table}.stringsdict"),
            contents: to_xml(&Plist::Dict(PlistDict::from_entries(entries))),
        });
    }
    Ok(Compiled { files, warnings })
}

/// The simple localisation, when the entry has one.
fn string_unit(localization: &Json) -> Option<String> {
    let unit = localization.get("stringUnit")?;
    unit.get("value")
        .and_then(|value| value.as_str())
        .map(specifiers::without_names)
}

/// The text for each case of a plural, such as `one` and `other`.
///
/// Xcode reads no other text of an entry that has variations.
fn plural_cases(variations: &Json) -> Result<Vec<(String, String)>, String> {
    let Json::Object(kinds) = variations else {
        return Err("has damaged variations".to_string());
    };
    let mut cases = Vec::new();
    for (kind, values) in kinds {
        let ("plural", Json::Object(values)) = (kind.as_str(), values) else {
            return Err(format!("varies by {kind}, which this cannot compile"));
        };
        for (case, value) in values {
            let text = value
                .get("stringUnit")
                .and_then(|unit| unit.get("value"))
                .and_then(Json::as_str)
                .ok_or_else(|| format!("has no text for the plural case {case}"))?;
            cases.push((case.clone(), text.to_string()));
        }
    }
    Ok(cases)
}

/// Quote a `.strings` key or value. `.strings` accepts quoted strings, which is
/// the only form that is always unambiguous.
fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::plist::parse_any;
    use crate::test_fixtures::fixture;

    const SAMPLE: &str = r#"{
      "sourceLanguage" : "en",
      "strings" : {
        "Hello" : {
          "localizations" : {
            "en" : { "stringUnit" : { "state" : "translated", "value" : "Hello" } },
            "fr" : { "stringUnit" : { "state" : "translated", "value" : "Bonjour" } }
          }
        },
        "Goodbye" : {
          "localizations" : {
            "en" : { "stringUnit" : { "state" : "translated", "value" : "Goodbye \"now\"" } }
          }
        }
      },
      "version" : "1.0"
    }"#;

    #[test]
    fn an_empty_catalogue_gives_no_files() {
        let text = r#"{"sourceLanguage":"en","strings":{},"version":"1.0"}"#;
        assert_eq!(compile(text, "Localizable", &[]), Ok(Compiled::default()));
    }

    #[test]
    fn a_damaged_entry_is_refused() {
        for entry in ["[]", r#"{"localizations":[]}"#] {
            let text = format!(r#"{{"strings":{{"Hello":{entry}}}}}"#);
            let error = compile(&text, "Localizable", &[]).expect_err("damaged");
            assert!(error.contains("'Hello' entry is damaged"), "{error}");
        }
    }

    #[test]
    fn only_the_languages_asked_for_are_compiled() {
        let text = r#"{"strings":{"a":{"localizations":{
            "de":{"stringUnit":{"state":"translated","value":"b"}},
            "fr":{"substitutions":{}},
            "../../up":{"stringUnit":{"state":"translated","value":"c"}}}}}}"#;
        let compiled = compile(text, "Localizable", &["de"])
            .expect("compiles")
            .files;
        assert_eq!(compiled.len(), 1);
        assert_eq!(compiled[0].path, "de.lproj/Localizable.strings");
        let error = compile(text, "Localizable", &["../../up"]).expect_err("leaves the folder");
        assert!(error.contains("../../up"), "{error}");
    }

    #[test]
    fn substitutions_are_refused() {
        let text = r#"{ "strings": { "%lld files": { "localizations": { "en": {
            "stringUnit": { "value": "%#@files@" },
            "substitutions": { "files": {} } } } } } }"#;
        let error = compile(text, "Localizable", &[]).expect_err("cannot compile");
        assert!(error.contains("substitutions"), "{error}");
    }

    #[test]
    fn a_catalogue_compiles_to_one_strings_file_per_language() {
        let compiled = compile(SAMPLE, "Localizable", &[]).expect("compiles").files;
        assert_eq!(compiled.len(), 2);
        let english = compiled
            .iter()
            .find(|file| file.path == "en.lproj/Localizable.strings")
            .expect("an English file");
        assert!(english.contents.contains("\"Hello\" = \"Hello\";"));
        // Quotes inside a value are escaped, not left to break the file.
        assert!(
            english
                .contents
                .contains(r#""Goodbye" = "Goodbye \"now\"";"#),
            "{}",
            english.contents
        );

        let french = compiled
            .iter()
            .find(|file| file.path == "fr.lproj/Localizable.strings")
            .expect("a French file");
        assert!(french.contents.contains("\"Hello\" = \"Bonjour\";"));
    }

    /// `Plurals.xcstrings` and the files of Xcode 27.2 for it.
    #[test]
    fn plurals_have_the_values_of_xcode() {
        let folder = fixture("Plurals");
        let read = |name: &str| std::fs::read(folder.join(name)).unwrap();
        let text = String::from_utf8(read("Plurals.xcstrings")).unwrap();
        let compiled = compile(&text, "Plurals", &[]).expect("compiles");
        let paths: Vec<_> = compiled.files.iter().map(|it| it.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "de.lproj/Plurals.strings",
                "de.lproj/Plurals.stringsdict",
                "en.lproj/Plurals.stringsdict"
            ]
        );
        for file in &compiled.files[1..] {
            let made = parse_any(file.contents.as_bytes()).unwrap();
            let expected = parse_any(&read(&file.path)).unwrap();
            let (Plist::Dict(made), Plist::Dict(expected)) = (made, expected) else {
                panic!("no dictionaries");
            };
            assert_eq!(made.keys(), expected.keys());
            for (key, value) in expected.entries() {
                assert_eq!(made.get(key), Some(value), "{key}");
            }
        }
        let warnings = String::from_utf8(read("warnings.txt")).unwrap();
        let mut made = compiled.warnings;
        made.sort();
        assert_eq!(made, warnings.lines().collect::<Vec<_>>());
    }

    #[test]
    fn a_plural_without_one_number_is_refused() {
        for (one, other, expected) in [
            ("One", "Many", "requires referencing the number"),
            ("%@", "%@", "requires referencing the number"),
            ("%lld %d", "%lld %d", "more than one numerical specifier"),
            ("%#@b@ %d", "%d", "Cannot reference substitution 'b'"),
        ] {
            let text = format!(
                r#"{{"strings":{{"k":{{"localizations":{{"en":{{"variations":{{"plural":{{
                "one":{{"stringUnit":{{"value":"{one}"}}}},
                "other":{{"stringUnit":{{"value":"{other}"}}}}}}}}}}}}}}}}}}"#
            );
            let error = compile(&text, "Localizable", &[]).expect_err("refused");
            assert!(error.contains(expected), "{error}");
            assert!(error.ends_with("(en: k)"), "{error}");
        }
    }

    #[test]
    fn variations_are_compiled_or_refused_but_never_left_out() {
        let compiled = |variations: &str| {
            let text = format!(
                r#"{{"strings":{{"k":{{"localizations":{{"en":{{
                "stringUnit":{{"value":"plain"}},"variations":{variations}}}}}}}}}}}"#
            );
            compile(&text, "Localizable", &[])
        };
        for (variations, expected) in [
            (
                r#"{"plural":{"other":{"stringUnit":{"value":"%d"}}},"device":{}}"#,
                "varies by device",
            ),
            (r#"{"width":{}}"#, "varies by width"),
            (
                r#"{"plural":{"one":{"variations":{}}}}"#,
                "no text for the plural case one",
            ),
        ] {
            let error = compiled(variations).expect_err("refused");
            assert!(error.contains(expected), "{error}");
        }
        assert_eq!(compiled("{}"), Ok(Compiled::default()));
    }

    #[test]
    fn the_table_name_comes_from_the_catalogue() {
        let compiled = compile(SAMPLE, "Errors", &[]).expect("compiles").files;
        assert!(
            compiled
                .iter()
                .all(|file| file.path.ends_with("Errors.strings"))
        );
    }

    #[test]
    fn an_entry_this_cannot_compile_is_refused() {
        let text = r#"{
          "strings" : {
            "Width" : {
              "localizations" : {
                "en" : { "variations" : { "device" : { "iphone" : { "stringUnit" : { "value" : "Narrow" } } } } }
              }
            }
          }
        }"#;
        let error =
            compile(text, "Localizable", &[]).expect_err("device variations are not compiled");
        assert!(error.contains("Width"), "unhelpful error: {error}");
    }
}
