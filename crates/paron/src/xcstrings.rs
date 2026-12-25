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

mod specifiers;
pub mod symbols;

use std::collections::BTreeMap;

use crate::formats::json::Json;

/// A key's text per language: `(key, text)` pairs, grouped by language.
type Entries = BTreeMap<String, Vec<(String, String)>>;

/// A key's plural variations per language: each variation names what selects it
/// (`one`, `other`, …) and carries the text for that arm.
type PluralEntries = BTreeMap<String, Vec<(String, Vec<(String, String)>)>>;

/// One compiled file: where it goes inside the bundle and its contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledStrings {
    /// `<language>.lproj/<table>.strings`, relative to the bundle.
    pub path: String,
    pub contents: String,
}

/// Compile a string catalogue.
///
/// `table` is the catalogue's name without the extension — `Localizable` for
/// `Localizable.xcstrings` — which is the name iOS looks the strings up by.
/// `languages` are the ones to compile, or all when there are none.
pub fn compile(
    text: &str,
    table: &str,
    languages: &[&str],
) -> Result<Vec<CompiledStrings>, String> {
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
            if let Some(unit) = string_unit(localization) {
                plain
                    .entry(language.clone())
                    .or_default()
                    .push((key.clone(), unit));
                continue;
            }
            if let Some(variations) = plural_variations(localization) {
                plurals
                    .entry(language.clone())
                    .or_default()
                    .push((key.clone(), variations));
                continue;
            }
            return Err(format!(
                "the '{key}' entry in {language} is not a string or a plural this can compile"
            ));
        }
    }

    let mut out = Vec::new();
    for (language, entries) in plain {
        let mut text = String::new();
        text.push_str(&format!("/* Compiled from {table}.xcstrings */\n"));
        for (key, value) in &entries {
            text.push_str(&format!("{} = {};\n", quote(key), quote(value)));
        }
        out.push(CompiledStrings {
            path: format!("{language}.lproj/{table}.strings"),
            contents: text,
        });
    }
    for (language, entries) in plurals {
        let mut dict = String::new();
        dict.push_str(&format!("/* Compiled from {table}.xcstrings */\n"));
        for (key, variations) in &entries {
            let format_key = variations
                .iter()
                .find(|(category, _)| category == "other")
                .map(|(_, value)| value.clone())
                .unwrap_or_default();
            dict.push_str(&format!("\t<key>{}</key>\n\t<dict>\n", escape_xml(key)));
            dict.push_str(&format!(
                "\t\t<key>NSStringLocalizedFormatKey</key>\n\t\t<string>{}</string>\n",
                escape_xml(&format_key)
            ));
            dict.push_str("\t\t<key>plural</key>\n\t\t<dict>\n");
            dict.push_str("\t\t\t<key>NSStringFormatSpecTypeKey</key>\n\t\t\t<string>NSStringPluralRuleType</string>\n");
            dict.push_str(
                "\t\t\t<key>NSStringFormatValueTypeKey</key>\n\t\t\t<string>lu</string>\n",
            );
            for (category, value) in variations {
                dict.push_str(&format!(
                    "\t\t\t<key>{}</key>\n\t\t\t<string>{}</string>\n",
                    escape_xml(category),
                    escape_xml(value)
                ));
            }
            dict.push_str("\t\t</dict>\n\t</dict>\n");
        }
        out.push(CompiledStrings {
            path: format!("{language}.lproj/{table}.stringsdict"),
            contents: format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
                 <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
                 \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
                 <plist version=\"1.0\">\n<dict>\n{dict}</dict>\n</plist>\n"
            ),
        });
    }
    Ok(out)
}

/// The simple localisation, when the entry has one.
fn string_unit(localization: &Json) -> Option<String> {
    let unit = localization.get("stringUnit")?;
    unit.get("value")
        .and_then(|value| value.as_str())
        .map(specifiers::without_names)
}

/// The plural categories the entry defines, if it defines any.
fn plural_variations(localization: &Json) -> Option<Vec<(String, String)>> {
    let variations = localization.get("variations")?;
    let plural = variations.get("plural")?;
    let Json::Object(categories) = plural else {
        return None;
    };
    let mut out = Vec::new();
    for (category, entry) in categories {
        let value = entry
            .get("stringUnit")
            .and_then(|unit| unit.get("value"))
            .and_then(|value| value.as_str())?;
        out.push((category.clone(), specifiers::without_names(value)));
    }
    Some(out)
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

fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(compile(text, "Localizable", &[]), Ok(Vec::new()));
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
        let compiled = compile(text, "Localizable", &["de"]).expect("compiles");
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
        let compiled = compile(SAMPLE, "Localizable", &[]).expect("compiles");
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

    #[test]
    fn plurals_compile_to_a_stringsdict() {
        let text = r#"{
          "sourceLanguage" : "en",
          "strings" : {
            "%lld items" : {
              "localizations" : {
                "en" : {
                  "variations" : {
                    "plural" : {
                      "one" : { "stringUnit" : { "state" : "translated", "value" : "%lld item" } },
                      "other" : { "stringUnit" : { "state" : "translated", "value" : "%lld items" } }
                    }
                  }
                }
              }
            }
          }
        }"#;
        let compiled = compile(text, "Localizable", &[]).expect("compiles");
        assert_eq!(compiled.len(), 1);
        let dict = &compiled[0];
        assert_eq!(dict.path, "en.lproj/Localizable.stringsdict");
        assert!(dict.contents.contains("NSStringPluralRuleType"));
        assert!(dict.contents.contains("<key>one</key>"));
        assert!(dict.contents.contains("%lld item"));
    }

    #[test]
    fn the_table_name_comes_from_the_catalogue() {
        let compiled = compile(SAMPLE, "Errors", &[]).expect("compiles");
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
