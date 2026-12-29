//! `.xcstrings`: the string catalogue Xcode 15 and later compile to `.strings`.
//!
//! A catalogue is JSON: a source language, and for each key the localisations it
//! has, each holding either a string unit or a set of variations (plurals and
//! device variants). What the system reads is the `.strings` file per language
//! that `xcstrings` compiles it into — and variations, which need more than
//! key/value pairs, become `.stringsdict`.
//!
//! Only what can be compiled faithfully is compiled: a catalogue using something
//! this does not handle is refused rather than shipped half-translated.

mod plural;
mod specifiers;
mod substitutions;
pub mod symbols;
mod variations;

use std::collections::BTreeMap;

use crate::formats::json::Json;
use crate::formats::plist::{Plist, PlistDict};
use crate::formats::xmlplist::to_xml;
use specifiers::without_names;
use variations::{Text, Variations};

/// A key's text per language: `(key, text)` pairs, grouped by language.
type Entries = BTreeMap<String, Vec<(String, String)>>;

/// The entries of the `.stringsdict` files, grouped by language.
type VariedEntries = BTreeMap<String, Vec<(String, Plist)>>;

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
        .unwrap_or("en");

    let is_source = |language: &str| language.eq_ignore_ascii_case(source_language);
    let is_made_by_a_person = |entry: &Json| {
        matches!(entry.get("extractionState"),
            Some(Json::String(state)) if state == "manual" || state == "migrated")
    };
    // The app already has such a text: it is in the code. A key that a person made is not there.
    let is_in_code = |entry: &Json, language: &str, localization: &Json| {
        let state = localization
            .get("stringSet")
            .or(localization.get("stringUnit"))
            .and_then(|it| it.get("state"));
        is_source(language)
            && !is_made_by_a_person(entry)
            && localization.get("variations").is_none()
            && !substitutions::has_any(localization)
            && state.and_then(|it| it.as_str()) == Some("new")
    };

    let mut plain: Entries = BTreeMap::new();
    let mut varied: VariedEntries = BTreeMap::new();
    let mut warnings = Vec::new();

    for (key, entry) in strings {
        let wrong = |place: &str| format!("the '{key}' entry is damaged: {place} is no object");
        let Json::Object(_) = entry else {
            return Err(wrong("it"));
        };
        if !matches!(
            entry.get("extractionState"),
            None | Some(Json::Null | Json::String(_))
        ) {
            return Err(format!(
                "the '{key}' entry is damaged: `extractionState` is no text"
            ));
        }
        let localizations = match entry.get("localizations") {
            None => &BTreeMap::new(),
            Some(Json::Object(localizations)) => localizations,
            Some(_) => return Err(wrong("`localizations`")),
        };
        let texts = localizations
            .iter()
            .map(|(language, it)| (language.as_str(), Some(it)));
        // Without a text in the source language, a key that a person made is its own text.
        let is_own_text =
            is_made_by_a_person(entry) && !localizations.keys().any(|it| is_source(it));
        let own_text = is_own_text.then_some((source_language, None));
        let read = |language: &str, localization: &Json| {
            let text = Text::read(localization);
            text.map_err(|error| format!("the '{key}' entry in {language}: {error}"))
        };
        for (language, localization) in texts.chain(own_text) {
            if !languages.is_empty() && !languages.contains(&language) {
                continue;
            }
            // It is the name of a folder.
            if language.contains('/') {
                return Err(format!("the '{key}' entry has the language {language}"));
            }
            let Some(localization) = localization else {
                let entries = plain.entry(language.to_string()).or_default();
                entries.push((key.clone(), without_names(key)));
                continue;
            };
            let place = format!("{language}: {key}");
            if let Some((rule, new_warnings)) = substitutions::entry(localization, &place)? {
                warnings.extend(new_warnings);
                let entries = varied.entry(language.to_string()).or_default();
                entries.push((key.clone(), rule));
                continue;
            }
            let set = string_set(localization);
            if let Some(set) =
                set.map_err(|error| format!("the '{key}' entry in {language}: {error}"))?
            {
                if !set.is_empty() && !is_in_code(entry, language, localization) {
                    let texts = set.into_iter().enumerate();
                    let texts = texts.map(|(index, it)| (format!("#!SET#!_{key}[{index}]"), it));
                    let entries = plain.entry(language.to_string()).or_default();
                    entries.extend(texts);
                }
                continue;
            }
            let text = read(language, localization)?;
            if let Text::One(text) = text {
                if !is_in_code(entry, language, localization) {
                    let entries = plain.entry(language.to_string()).or_default();
                    entries.push((key.clone(), text));
                }
                continue;
            }
            // A set of texts has no number for a plural.
            let source = localizations
                .iter()
                .find(|(language, it)| is_source(language) && it.get("stringSet").is_none());
            let source = source
                .map(|(language, it)| read(language, it))
                .transpose()?;
            let earlier = varied.get(language).map_or(&[][..], Vec::as_slice);
            let is_taken = |name: &str| {
                let is_key = strings.get(name).is_some_and(|entry| {
                    let localizations = entry.get("localizations");
                    match localizations.and_then(|it| it.get(language)) {
                        Some(localization) => !is_in_code(entry, language, localization),
                        None => is_source(language) && is_made_by_a_person(entry),
                    }
                });
                is_key || earlier.iter().any(|(earlier, _)| earlier == name)
            };
            let Variations {
                entries: rules,
                fallback,
                warnings: new_warnings,
                ..
            } = Variations::compile(language, key, &text, source.as_ref(), &is_taken)?;
            warnings.extend(new_warnings);
            if let Some(text) = fallback {
                let entries = plain.entry(language.to_string()).or_default();
                entries.push((key.clone(), text));
            }
            if !rules.is_empty() {
                let entries = varied.entry(language.to_string()).or_default();
                entries.extend(rules);
            }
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
    for (language, entries) in varied {
        files.push(CompiledStrings {
            path: format!("{language}.lproj/{table}.stringsdict"),
            contents: to_xml(&Plist::Dict(PlistDict::from_entries(entries))),
        });
    }
    Ok(Compiled { files, warnings })
}

/// The texts of a key that has a list of them, such as the phrases of an App Shortcut. The system
/// finds each one by the key and its place in the list.
fn string_set(localization: &Json) -> Result<Option<Vec<String>>, String> {
    let Some(set) = localization.get("stringSet") else {
        return Ok(None);
    };
    let (Some(Json::String(_)), Some(Json::Array(values))) = (set.get("state"), set.get("values"))
    else {
        return Err("the set of texts has no state or no values".to_string());
    };
    let values = values.iter().map(|it| match it {
        Json::String(text) => Ok(text.clone()),
        _ => Err("the set of texts has a value that is no text".to_string()),
    });
    values.collect::<Result<_, _>>().map(Some)
}

/// The texts of a key in one language, without the ones that vary. It is an error when there is
/// nothing at all.
pub(crate) fn texts(localization: &Json) -> Result<Vec<String>, String> {
    if let Some(set) = string_set(localization)? {
        return Ok(set);
    }
    let Some(unit) = localization.get("stringUnit") else {
        let has_others = localization.get("variations").is_some();
        return has_others
            .then(Vec::new)
            .ok_or_else(|| "there is no text".into());
    };
    match unit.get("value") {
        Some(Json::String(text)) => Ok(vec![text.clone()]),
        _ => Err("the text has no value".into()),
    }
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
    fn substitutions_that_are_wrong_or_not_known_are_refused() {
        let unit = |text: &str| format!(r#""stringUnit":{{"state":"new","value":"{text}"}}"#);
        let plural = |text: &str| {
            let unit = unit(text);
            format!(r#""variations":{{"plural":{{"other":{{{unit}}}}}}}"#)
        };
        let number = r#""argNum":1,"formatSpecifier":"lld","#;
        let (text, x) = (unit("%#@x@"), plural("%arg x"));
        let device =
            r#""variations":{"device":{"other":{"stringUnit":{"state":"new","value":"x"}}}}"#;
        let width =
            r#""variations":{"width":{"10":{"stringUnit":{"state":"new","value":"%#@x@"}}}}"#;
        for (text, substitutions, expected) in [
            (&text, "[]".to_string(), "are damaged (en: k)"),
            (
                &text,
                format!(r#"{{"y":{{{number}{x}}}}}"#),
                "undefined substitution 'x' (en: k)",
            ),
            (
                &text,
                format!(r#"{{"x":{{{number}{}}}}}"#, plural("%#@y@")),
                "undefined substitution 'y' (en: k|==|substitutions.x.plural.other)",
            ),
            (
                &text,
                format!(r#"{{"x":{{{number}{}}}}}"#, plural("%#@x@")),
                "'x' references itself (en: k|==|substitutions.x.plural.other)",
            ),
            (
                &text,
                format!(r#"{{"x":{{{x}}}}}"#),
                "referencing the number",
            ),
            (
                &text,
                format!(r#"{{"x":{{"argNum":0,{x}}}}}"#),
                "`argNum` is no position",
            ),
            (
                &text,
                format!(r#"{{"x":{{"argNum":"1",{x}}}}}"#),
                "`argNum` is no position",
            ),
            (
                &text,
                format!(r#"{{"x":{{"formatSpecifier":"%d",{x}}}}}"#),
                "'%d' is no format specifier (en: k|==|substitutions.x)",
            ),
            (
                &text,
                format!(r#"{{"x y":{{{number}{x}}}}}"#),
                "A name with other signs",
            ),
            (
                &text,
                format!(r#"{{"x":{{{number}{device}}}}}"#),
                "that is no plural",
            ),
            (
                &text,
                format!(r#"{{"x":{{{number}{}}}}}"#, unit("%arg x")),
                "that is no plural",
            ),
            (
                &text,
                format!(r#"{{"x":{{{number}"variations":{{"plural":{{}}}}}}}}"#),
                "No variations specified",
            ),
            (
                &width.to_string(),
                format!(r#"{{"x":{{{number}{x}}}}}"#),
                "also varies itself",
            ),
        ] {
            let text = format!(
                r#"{{"strings":{{"k":{{"localizations":{{"en":{{{text},
                "substitutions":{substitutions}}}}}}}}}}}"#
            );
            let error = compile(&text, "Localizable", &[]).expect_err("refused");
            assert!(error.contains(expected), "{error}");
        }
    }

    #[test]
    fn a_damaged_set_of_texts_is_refused() {
        for set in [r#"{"values":["a"]}"#, r#"{"state":"new","values":[1]}"#] {
            let text = format!(
                r#"{{"strings":{{"Hello":{{"localizations":{{"de":{{"stringSet":{set}}}}}}}}}}}"#
            );
            let error = compile(&text, "AppShortcuts", &[]).expect_err("damaged");
            assert!(error.contains("'Hello' entry in de"), "{error}");
        }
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

    /// The catalogues and the files of Xcode 27.2 for them.
    #[test]
    fn variations_have_the_values_of_xcode() {
        for (table, expected_paths) in [
            (
                "AppShortcuts",
                vec![
                    "de.lproj/AppShortcuts.strings",
                    "en.lproj/AppShortcuts.strings",
                ],
            ),
            (
                "PluralNumbers",
                vec![
                    "de.lproj/PluralNumbers.strings",
                    "en.lproj/PluralNumbers.strings",
                    "de.lproj/PluralNumbers.stringsdict",
                    "en.lproj/PluralNumbers.stringsdict",
                    "ru.lproj/PluralNumbers.stringsdict",
                ],
            ),
            (
                "Plurals",
                vec![
                    "de.lproj/Plurals.strings",
                    "de.lproj/Plurals.stringsdict",
                    "en.lproj/Plurals.stringsdict",
                ],
            ),
            (
                "Substitutions",
                vec![
                    "de.lproj/Substitutions.strings",
                    "en.lproj/Substitutions.strings",
                    "de.lproj/Substitutions.stringsdict",
                    "en.lproj/Substitutions.stringsdict",
                    "fr.lproj/Substitutions.stringsdict",
                ],
            ),
            (
                "TextVariations",
                vec![
                    "de.lproj/TextVariations.strings",
                    "en.lproj/TextVariations.strings",
                    "fr.lproj/TextVariations.strings",
                    "de.lproj/TextVariations.stringsdict",
                    "en.lproj/TextVariations.stringsdict",
                ],
            ),
        ] {
            let folder = fixture(table);
            let read = |name: &str| std::fs::read(folder.join(name)).unwrap();
            let text = String::from_utf8(read(&format!("{table}.xcstrings"))).unwrap();
            let compiled = compile(&text, table, &[]).expect("compiles");
            let paths: Vec<_> = compiled.files.iter().map(|it| it.path.as_str()).collect();
            assert_eq!(paths, expected_paths);
            for file in &compiled.files {
                // Ours is a list of pairs, and the one of Xcode a property list.
                let made = match file.path.ends_with(".strings") {
                    true => format!("{{{}}}", file.contents),
                    false => file.contents.clone(),
                };
                let made = parse_any(made.as_bytes()).unwrap();
                let expected = parse_any(&read(&file.path)).unwrap();
                let (Plist::Dict(made), Plist::Dict(expected)) = (made, expected) else {
                    panic!("no dictionaries");
                };
                let sorted = |it: &PlistDict| {
                    let mut keys: Vec<_> =
                        it.entries().iter().map(|(key, _)| key.clone()).collect();
                    keys.sort();
                    keys
                };
                assert_eq!(sorted(&made), sorted(&expected), "{}", file.path);
                for (key, value) in expected.entries() {
                    assert_eq!(made.get(key), Some(value), "{key}");
                }
            }
            let warnings = String::from_utf8(read("warnings.txt")).unwrap();
            let mut made = compiled.warnings;
            made.sort();
            assert_eq!(made, warnings.lines().collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_plural_whose_source_has_no_number_is_refused() {
        for (source, expected) in [
            (
                r#""stringUnit":{"state":"new","value":"%@"}"#,
                "requires referencing the number",
            ),
            (
                r#""stringUnit":{"state":"new","value":"%d %lld"}"#,
                "requires referencing the number",
            ),
            (
                r#""stringSet":{"state":"new","values":["%d"]}"#,
                "requires referencing the number",
            ),
            (
                r#""stringUnit":{"state":"new"}"#,
                "the 'k' entry in en: the text has no value",
            ),
        ] {
            let text = format!(
                r#"{{"strings":{{"k":{{"localizations":{{"en":{{{source}}},"de":{{"variations":{{
                "plural":{{"other":{{"stringUnit":{{"state":"new","value":"x"}}}}}}}}}}}}}}}}}}"#
            );
            let error = compile(&text, "Localizable", &["de"]).expect_err("refused");
            assert!(error.contains(expected), "{error}");
        }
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
                "one":{{"stringUnit":{{"state":"new","value":"{one}"}}}},
                "other":{{"stringUnit":{{"state":"new","value":"{other}"}}}}}}}}}}}}}}}}}}"#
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
        let x = r#"{"stringUnit":{"state":"new","value":"%d x"}}"#;
        let plural = format!(r#"{{"variations":{{"plural":{{"other":{x}}}}}}}"#);
        let empty_width = r#"{"variations":{"width":{"20":{"variations":{}}}}}"#;
        let device = format!(r#"{{"variations":{{"device":{{"ipad":{x},"other":{x}}}}}}}"#);
        for (variations, expected) in [
            (
                format!(r#"{{"plural":{{"other":{x}}},"device":{{"other":{x}}}}}"#),
                "varies by device and by plural at once (en: k)",
            ),
            (
                format!(r#"{{"plural":{{"one":{{"variations":{{}}}},"other":{x}}}}}"#),
                "Plural case cannot be further varied (en: k|==|plural.one)",
            ),
            (
                format!(r#"{{"device":{{"iphone":{x},"other":{empty_width}}}}}"#),
                "Fallback value cannot be further varied (en: k|==|device.other)",
            ),
            (
                format!(r#"{{"device":{{"other":{plural}}}}}"#),
                "Fallback value cannot be further varied (en: k|==|device.other)",
            ),
            (
                format!(r#"{{"device":{{"iphone":{device}}}}}"#),
                "cannot be varied by device more than once (en: k)",
            ),
            (
                format!(r#"{{"width":{{"20":{device},"40":{device}}}}}"#),
                "multiple fallback values",
            ),
            (
                r#"{"device":{"iphone":{}}}"#.to_string(),
                "the 'k' entry in en: device.iphone: there is no text",
            ),
            (
                r##"{"device":{"iphone":{"stringUnit":{"state":"new","value":"%#@b@"}}}}"##
                    .to_string(),
                "undefined substitution 'b' (en: k|==|device.iphone)",
            ),
            (
                format!(r#"{{"width":{{"wide":{x}}}}}"#),
                "'wide' is no width",
            ),
            (
                format!(r#"{{"colour":{{"red":{x}}}}}"#),
                "cannot vary by colour",
            ),
            (
                format!(
                    r#"{{"device":{{"ipad":{{"variations":{{"plural":{{"one":{device}}}}}}}}}}}"#
                ),
                "Plural case cannot be further varied (en: k|==|device.ipad.plural.one)",
            ),
            (r#"{"device":[]}"#.to_string(), "damaged"),
            ("[]".to_string(), "damaged"),
        ] {
            let error = compiled(&variations).expect_err("refused");
            assert!(error.contains(expected), "{error}");
        }
        for nothing in [
            "{}",
            r#"{"width":{}}"#,
            r#"{"plural":{"one":{"variations":{}}}}"#,
            r#"{"device":{"iphone":{"variations":{}},"ipad":{"variations":{}}}}"#,
        ] {
            assert_eq!(compiled(nothing), Ok(Compiled::default()));
        }
    }

    /// The files and the warnings are the ones of Xcode 27.2.
    #[test]
    fn odd_names_and_empty_rules_are_the_ones_of_xcode() {
        let text =
            |text: &str| format!(r#"{{"stringUnit":{{"state":"translated","value":"{text}"}}}}"#);
        let by = |kind: &str, cases: &[(&str, &str)]| {
            let cases = cases.iter().map(|(case, it)| format!(r#""{case}":{it}"#));
            let cases = cases.collect::<Vec<_>>().join(",");
            format!(r#"{{"variations":{{"{kind}":{{{cases}}}}}}}"#)
        };
        let compiled = |keys: &[(&str, &str)]| {
            let keys = keys.iter().map(|(key, it)| {
                format!(
                    r#""{key}":{{"localizations":{{"fr":{},"en":{it}}}}}"#,
                    text("f")
                )
            });
            let keys = keys.collect::<Vec<_>>().join(",");
            let made = compile(&format!(r#"{{"strings":{{{keys}}}}}"#), "T", &["en"]).unwrap();
            let dict = made.files.iter().find(|it| it.path.ends_with("dict"));
            let dict = parse_any(dict.unwrap().contents.as_bytes()).unwrap();
            (format!("{dict:?}"), made.warnings)
        };
        let rule = by("width", &[("20", &by("device", &[("iphone", &text("a"))]))]);
        let taken = text("taken");
        let (dict, _) = compiled(&[
            ("k", &rule),
            ("k|==|width.20", &taken),
            ("k|==|width.20_2", &taken),
        ]);
        assert!(dict.contains(r#""k|==|width.20_3""#), "{dict}");
        assert!(!dict.contains(r#""k|==|width.20""#), "{dict}");

        // A new text of the source language is not in the files, so its name is free.
        let new = r#"{"stringUnit":{"state":"new","value":"n"}}"#;
        let (dict, _) = compiled(&[("k", &rule), ("k|==|width.20", new)]);
        assert!(!dict.contains("_2"), "{dict}");

        // The rules of two keys can have the same name.
        let plural = by("plural", &[("other", &text("%d"))]);
        let wide = by("width", &[("20", &plural)]);
        let (dict, _) = compiled(&[
            ("k", &by("device", &[("x|==|device.a", &wide)])),
            ("k|==|device.x", &by("device", &[("a", &wide)])),
        ]);
        for name in ["a.width.20", "a.width.20_2"] {
            let name = format!(r#"("k|==|device.x|==|device.{name}", "#);
            assert_eq!(dict.matches(&name).count(), 1, "{name} {dict}");
        }

        // A key that a person made has a text, also when the catalogue has none.
        let keys = format!(
            r#""k":{{"localizations":{{"en":{rule}}}}},
            "k|==|width.20":{{"extractionState":"manual"}}"#
        );
        let files = compile(&format!(r#"{{"strings":{{{keys}}}}}"#), "T", &[])
            .unwrap()
            .files;
        assert!(
            files[0]
                .contents
                .contains(r#""k|==|width.20" = "k|==|width.20";"#)
        );
        assert!(files[1].contents.contains("k|==|width.20_2"));

        let wide = by("width", &[("20", &text("a"))]);
        let (dict, _) = compiled(&[("k", &by("device", &[("width", &wide)]))]);
        assert!(dict.contains("NSStringVariableWidthRuleType"), "{dict}");

        let nothing = r#"{"variations":{}}"#;
        let empty = by("width", &[("20", nothing)]);
        let (dict, warnings) = compiled(&[(
            "k",
            &by("device", &[("iphone", &empty), ("other", &text("x"))]),
        )]);
        assert!(dict.contains("NSStringVariableWidthRuleType"), "{dict}");
        assert_eq!(
            warnings,
            ["No variations specified (en: k|==|device.iphone.width.20)"]
        );
    }

    /// The app has the text of its own code for such a key, as with Xcode 27.2.
    #[test]
    fn a_new_text_of_the_source_language_is_left_out() {
        let compiled = |source: &str, state: &str| {
            let text = format!(
                r#"{{"sourceLanguage":"{source}","strings":{{"a":{{"extractionState":{state},
                "localizations":{{
                "en":{{"stringUnit":{{"state":"new","value":"b"}}}},
                "fr":{{"stringUnit":{{"state":"new","value":"c"}}}}}}}}}}}}"#
            );
            compile(&text, "T", &[])
        };
        let paths = |source: &str, state: &str| {
            let files = compiled(source, state).unwrap().files;
            files.into_iter().map(|it| it.path).collect::<Vec<_>>()
        };
        for (source, state) in [("en", "null"), ("en", r#""stale""#), ("EN", "null")] {
            assert_eq!(
                paths(source, state),
                ["fr.lproj/T.strings"],
                "{source} {state}"
            );
        }
        // A person made these keys, so they are not in the code.
        for state in [r#""manual""#, r#""migrated""#] {
            let expected = ["en.lproj/T.strings", "fr.lproj/T.strings"];
            assert_eq!(paths("en", state), expected, "{state}");
        }
        let text = r#"{"strings":{"%(n)d a":{"extractionState":"migrated","localizations":{
            "fr":{"stringUnit":{"state":"new","value":"c"}}}},"b":{"extractionState":"stale"}}}"#;
        let files = compile(text, "T", &[]).unwrap().files;
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].path, "en.lproj/T.strings");
        assert!(files[0].contents.ends_with("*/\n\"%(n)d a\" = \"%d a\";\n"));
        assert_eq!(compile(text, "T", &["fr"]).unwrap().files.len(), 1);

        let error = compile(r#"{"strings":{"a":{"extractionState":5}}}"#, "T", &[]).unwrap_err();
        assert!(error.contains("`extractionState` is no text"), "{error}");
        let error = compiled("en", "5").unwrap_err();
        assert!(error.contains("`extractionState` is no text"), "{error}");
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
    fn a_text_without_its_state_is_refused() {
        for unit in [
            r#"{"value":"v"}"#,
            r#"{"state":"translated","value":5}"#,
            "[]",
        ] {
            let text = format!(
                r#"{{"strings":{{"k":{{"localizations":{{"en":{{"stringUnit":{unit}}}}}}}}}}}"#
            );
            let error = compile(&text, "Localizable", &[]).expect_err("damaged");
            assert!(
                error.contains("the 'k' entry in en: the text has no"),
                "{error}"
            );
        }
    }

    #[test]
    fn an_entry_without_a_text_is_refused() {
        let text = r#"{"strings":{"Empty":{"localizations":{"en":{}}}}}"#;
        let error = compile(text, "Localizable", &[]).expect_err("no text");
        assert!(
            error.contains("'Empty' entry in en: there is no text"),
            "{error}"
        );
    }
}
