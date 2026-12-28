//! The tools of App Intents: `appintentsmetadataprocessor`, which describes them for the system, and
//! `appshortcutstringsprocessor`, which checks the translations of the phrases of App Shortcuts.

use std::collections::BTreeMap;
use std::fs;
use std::io::Result;
use std::path::Path;

use serde_json::{Value, json};

use super::binaries::value;
use super::refused;
use crate::app_intents::{self, Modules, NameRule, Target, Translation};
use crate::formats::json::Json;
use crate::formats::plist::parse_strings;
use crate::settings::split_words;
use crate::xcstrings;

/// What `paron check` says about an app with App Intents. Only a build knows them.
pub(crate) const APP_INTENTS: &str = "Paron describes only a part of App Intents for Siri, Shortcuts \
     and Spotlight. The build names what it leaves out";

/// `appintentsmetadataprocessor --output <resources of the app> --swift-const-vals-list <file> …`:
/// describe the App Intents for the system, in `Metadata.appintents`.
pub(super) fn describe(args: &[String]) -> Result<i32> {
    let (mut output, mut minimum_os, mut xcode, mut values) = (None, None, None, None);
    let mut modules = Modules::default();
    let mut is_off = false;
    let mut has_translated_phrases = true;
    let mut app_name = NameRule::Needed;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--output" => output = Some(value(arg, &mut args)?),
            "--deployment-target" => minimum_os = Some(value(arg, &mut args)?),
            "--xcode-version" => xcode = Some(value(arg, &mut args)?),
            // There is one for each architecture, with the same files in it.
            "--swift-const-vals-list" => values = Some(value(arg, &mut args)?),
            "--static-metadata-file-list" => modules.libraries = listed(value(arg, &mut args)?)?,
            "--metadata-file-list" => modules.frameworks = listed(value(arg, &mut args)?)?,
            "-d" => is_off = true,
            "--app-shortcuts-app-name-override" => app_name = NameRule::Optional,
            "--no-app-shortcuts-localization" => has_translated_phrases = false,
            "--binary-file"
            | "--bundle-identifier"
            | "--dependency-file"
            | "--module-name"
            | "--platform-family"
            | "--sdk-root"
            | "--source-file-list"
            | "--stringsdata-file"
            | "--target-triple"
            | "--toolchain-dir" => {
                value(arg, &mut args)?;
            }
            "--compile-time-extraction"
            | "--deployment-aware-processing"
            | "--force"
            | "--force-metadata-output"
            | "--quiet-warnings" => {}
            _ => return Err(refused(format!("the option {arg} is not supported"))),
        }
    }
    let missing = |option: &str| refused(format!("there is no {option}"));
    let folder = Path::new(output.ok_or_else(|| missing("--output"))?).join("Metadata.appintents");
    // From a build before this one.
    if folder.exists() {
        fs::remove_dir_all(&folder)?;
    }
    if is_off {
        return Ok(0);
    }
    let target = Target {
        minimum_os: minimum_os.ok_or_else(|| missing("--deployment-target"))?,
        xcode: xcode.ok_or_else(|| missing("--xcode-version"))?,
        has_translated_phrases,
        app_name,
    };
    let list = fs::read_to_string(values.ok_or_else(|| missing("--swift-const-vals-list"))?)?;
    // A path in the list can have quotes and backslashes, as in a shell.
    let files = split_words(&list).into_iter();
    let files = files.map(|file| {
        let mut types = serde_json::from_slice(&fs::read(file)?)?;
        app_intents::read_old_schemas(&mut types, |code| fs::read_to_string(code).ok());
        Ok(types)
    });
    let files = files.collect::<Result<Vec<_>>>()?;
    let description = app_intents::describe(&files, &modules, target);
    for message in description.warnings.iter().chain(&description.errors) {
        println!("{message}");
    }
    if !description.errors.is_empty() {
        return Ok(1);
    }
    if let Some(actions) = description.actions {
        fs::create_dir_all(&folder)?;
        fs::write(folder.join("extract.actionsdata"), actions.to_string())?;
        fs::write(folder.join("version.json"), app_intents::version(target))?;
        if let Some(package) = description.package {
            fs::write(folder.join("extract.packagedata"), package.to_string())?;
        }
    }
    Ok(0)
}

/// `appshortcutstringsprocessor --source-file <file> --input-data-path <Metadata.appintents> …`:
/// check the translations of the phrases of App Shortcuts. Swift Build reads the answer as JSON.
pub(super) fn check_phrases(args: &[String]) -> Result<i32> {
    let (mut source, mut metadata) = (None, None);
    let mut frameworks = Vec::new();
    let mut is_off = false;
    let mut app_name = NameRule::Needed;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--source-file" => source = Some(value(arg, &mut args)?),
            "--input-data-path" => metadata = Some(value(arg, &mut args)?),
            "--disable" => is_off = true,
            "--app-name-override" => app_name = NameRule::Optional,
            "--metadata-file-list" => frameworks = listed(value(arg, &mut args)?)?,
            "--deployment-target" | "--platform-family" => {
                value(arg, &mut args)?;
            }
            _ => return Err(refused(format!("the option {arg} is not supported"))),
        }
    }
    let missing = |option: &str| refused(format!("there is no {option}"));
    let source = source.ok_or_else(|| missing("--source-file"))?;
    let metadata = metadata.ok_or_else(|| missing("--input-data-path"))?;
    let answer = if is_off {
        vec![]
    } else {
        let description = description_in(Path::new(metadata))?;
        check_file(
            Path::new(source),
            description.as_ref(),
            &frameworks,
            app_name,
        )?
    };
    println!("{}", serde_json::to_string_pretty(&answer)?);
    let has_errors = answer.iter().any(|it| it["status"] == "error");
    Ok(i32::from(has_errors))
}

/// What there is to say about the translations in a file.
fn check_file(
    source: &Path,
    description: Option<&Value>,
    frameworks: &[Value],
    rule: NameRule,
) -> Result<Vec<Value>> {
    let text = fs::read(source)?;
    let text = String::from_utf8(text).ok();
    let translations = text.as_deref().and_then(|text| {
        if source.extension().is_some_and(|it| it == "xcstrings") {
            translations_of_catalogue(text)
        } else {
            translations_of_strings(text)
        }
    });
    let (Some(text), Some(translations)) = (&text, translations) else {
        let message = "Malformed AppShortcuts.strings file";
        return Ok(vec![
            json!({ "message": message, "path": source, "status": "error" }),
        ]);
    };
    let Some(description) = description else {
        let message = "Unable to read App Intents metadata, so the phrases are not checked";
        return Ok(vec![
            json!({ "message": message, "path": source, "status": "warning" }),
        ]);
    };
    let mut answer = app_intents::check_translations(&translations, description, frameworks, rule);
    // Apple's tool finds the line by the key, and says nothing about a key that is not in the file as
    // it is, such as one with a `\"`.
    answer.retain_mut(|one| {
        let key = one["key"].as_str().unwrap_or_default();
        let line = |text_of_key: &str| text.lines().position(|it| it.contains(text_of_key));
        let line = line(&format!("\"{key}\"")).or_else(|| line(key));
        one["path"] = json!(source);
        one["line"] = json!(line.map(|it| it + 1));
        line.is_some()
    });
    Ok(answer)
}

fn translations_of_strings(text: &str) -> Option<Vec<Translation>> {
    if text.is_empty() {
        return None;
    }
    // Of two texts with the same key, the last one counts.
    let pairs: BTreeMap<_, _> = parse_strings(text).ok()?.into_iter().collect();
    let all = pairs.into_iter().map(|(key, text)| Translation {
        key,
        texts: vec![(None, text)],
    });
    Some(all.collect())
}

fn translations_of_catalogue(text: &str) -> Option<Vec<Translation>> {
    let catalogue = crate::formats::json::parse(text).ok()?;
    let source_language = catalogue.get("sourceLanguage")?.as_str()?;
    let Some(Json::Object(strings)) = catalogue.get("strings") else {
        return None;
    };
    let mut out = Vec::new();
    for (key, entry) in strings {
        let mut all = Vec::new();
        if let Some(Json::Object(localizations)) = entry.get("localizations") {
            for (language, it) in localizations {
                let texts = xcstrings::texts(it).ok()?;
                // The phrases in the code count, and not their copy here.
                if !language.eq_ignore_ascii_case(source_language) {
                    let texts = texts.into_iter();
                    all.extend(texts.map(|it| (Some(language.clone()), it)));
                }
            }
        }
        out.push(Translation {
            key: key.clone(),
            texts: all,
        });
    }
    Some(out)
}

/// `appintentsnltrainingprocessor --extracted-metadata-path <Metadata.appintents> …` makes a model
/// for phrases that are nearly the same as the ones in the code. Without it, Siri only knows those.
pub(super) fn train(args: &[String]) -> Result<i32> {
    let mut args = args
        .iter()
        .skip_while(|it| *it != "--extracted-metadata-path");
    let Some(metadata) = args.nth(1) else {
        return Err(refused("there is no --extracted-metadata-path".into()));
    };
    if has_shortcuts(Path::new(metadata))? {
        println!(
            "warning: Siri only knows the exact phrases of the App Shortcuts, because the model for \
             phrases that are nearly the same is not supported. Set \
             APP_SHORTCUTS_ENABLE_FLEXIBLE_MATCHING to NO to build without it"
        );
    }
    Ok(0)
}

fn has_shortcuts(metadata: &Path) -> Result<bool> {
    let description = description_in(metadata)?;
    let all = description.as_ref().map(|it| &it["autoShortcuts"]);
    let all = all.and_then(Value::as_array);
    Ok(all.is_some_and(|it| !it.is_empty()))
}

/// The description that an earlier tool made. There is none when the target has no intents.
fn description_in(metadata: &Path) -> Result<Option<Value>> {
    description(&metadata.join("extract.actionsdata"))
}

fn description(path: &Path) -> Result<Option<Value>> {
    let description = fs::read(path).ok();
    let description = description.map(|it| serde_json::from_slice(&it));
    Ok(description.transpose()?)
}

/// The descriptions of other modules. Each line of the list is a path, and Swift Build writes a space
/// in it as it is. The list also has the modules without intents.
fn listed(list: &str) -> Result<Vec<Value>> {
    let list = fs::read_to_string(list)?;
    let paths = list.lines().map(|it| it.replace("\\ ", " "));
    let all = paths.map(|it| description(Path::new(&it)));
    all.filter_map(Result::transpose).collect()
}

/// Whether a Swift file imports `AppIntents`. A build then describes the intents
/// for the system.
pub(crate) fn imports_app_intents(path: &Path) -> bool {
    path.extension().is_some_and(|it| it == "swift")
        && fs::read_to_string(path).is_ok_and(|text| {
            text.lines().any(|line| {
                let code = line.split("//").next().unwrap_or_default();
                let words = code.split([' ', '\t', ';', '.']);
                let mut words = words.filter(|word| !word.is_empty());
                // `import struct AppIntents.IntentParameter` is one too.
                words.any(|word| word == "import") && words.any(|word| word == "AppIntents")
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fixtures::fixture;

    /// A call as Swift Build makes it, for a file of `fixtures/AppIntents`. The answer is the exit
    /// status.
    fn describe_file(folder: &Path, source: &str) -> i32 {
        let values = fixture("AppIntents").join(format!("{source}.swiftconstvalues"));
        // The compiler writes it into a folder of the project, whose name can have a space.
        fs::copy(values, folder.join("values of it")).unwrap();
        let path = |name: &str| folder.join(name).to_str().unwrap().to_string();
        let list = path("values of it").replace(' ', "\\ ");
        fs::write(folder.join("list"), format!("{list}\n")).unwrap();
        let args = [
            "--toolchain-dir",
            "/toolchain",
            "--xcode-version",
            "27B52",
            "--deployment-target",
            "17.0",
            "--output",
            &path("App.app"),
            "--swift-const-vals-list",
            &path("list"),
            "--swift-const-vals-list",
            &path("list"),
            "--compile-time-extraction",
            "--no-app-shortcuts-localization",
        ];
        describe(&args.map(str::to_string)).unwrap()
    }

    #[test]
    fn the_description_is_in_the_app_until_there_are_no_intents() {
        let folder = std::env::temp_dir().join("paron_intents_description");
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let metadata = folder.join("App.app/Metadata.appintents");
        assert_eq!(describe_file(&folder, "Intents"), 0);
        let actions = fs::read(metadata.join("extract.actionsdata")).unwrap();
        let actions: serde_json::Value = serde_json::from_slice(&actions).unwrap();
        assert_eq!(actions["actions"]["Smallest"]["title"]["key"], "Smallest");
        assert!(metadata.join("version.json").exists());
        assert_eq!(describe_file(&folder, "Errors"), 1);
        assert!(!metadata.exists());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_lists_of_other_modules_are_read() {
        let folder = std::env::temp_dir().join("paron_intents_modules");
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let path = |name: &str| folder.join(name).to_str().unwrap().to_string();
        let modules = fixture("AppIntents/Modules");
        // Swift Build writes a space as it is, and Apple's tool also takes one with a backslash.
        for (name, space) in [("Library", " "), ("Framework", "\\ ")] {
            let description = format!("description of {name}");
            fs::copy(
                modules.join(format!("{name}.17.0.actionsdata")),
                path(&description),
            )
            .unwrap();
            let description = path(&description).replace(' ', space);
            // A module without intents has no description.
            fs::write(path(name), format!("/no/such/file\n{description}\n")).unwrap();
        }
        let values = modules.join("App.swiftconstvalues");
        fs::write(path("list"), format!("{}\n", values.display())).unwrap();
        let args = [
            "--xcode-version",
            "27B52",
            "--deployment-target",
            "17.0",
            "--output",
            &path("App.app"),
            "--swift-const-vals-list",
            &path("list"),
            "--static-metadata-file-list",
            &path("Library"),
            "--metadata-file-list",
            &path("Framework"),
        ];
        assert_eq!(describe(&args.map(str::to_string)).unwrap(), 0);
        let read =
            |path: &Path| -> Value { serde_json::from_slice(&fs::read(path).unwrap()).unwrap() };
        let metadata = folder.join("App.app/Metadata.appintents");
        let ours = read(&metadata.join("extract.actionsdata"));
        let apples = read(&modules.join("App.17.0.actionsdata"));
        let names = |it: &Value| {
            let names = it["actions"].as_object().unwrap().keys().cloned();
            names.collect::<std::collections::BTreeSet<_>>()
        };
        assert_eq!(names(&ours), names(&apples));
        let ours = read(&metadata.join("extract.packagedata"));
        assert_eq!(ours, read(&modules.join("App.packagedata")));
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn an_option_that_is_not_known_is_an_error() {
        for tool in [describe, check_phrases] {
            tool(&["--new-option".to_string()]).unwrap_err();
        }
    }

    #[test]
    fn translated_phrases_have_the_mistakes_that_apples_tool_finds() {
        let description = fixture("AppShortcuts").join("extract.actionsdata");
        let description = serde_json::from_slice(&fs::read(description).unwrap()).unwrap();
        for name in ["AppShortcuts.strings", "AppShortcuts.xcstrings"] {
            let source = fixture("AppShortcuts").join(name);
            let answer = fs::read(source.with_file_name(format!("{name}.json"))).unwrap();
            let mut apples: Vec<Value> = serde_json::from_slice(&answer).unwrap();
            // It says a mistake again for each line that has the key in it.
            let line = |it: &Value| (it["key"].to_string(), it["line"].as_u64());
            apples.sort_by_key(line);
            apples.dedup_by_key(|it| (it["key"].clone(), it["message"].clone()));
            let ours = check_file(&source, Some(&description), &[], NameRule::Needed).unwrap();
            let ours = ours.into_iter().map(|mut it| {
                it["path"] = json!(name);
                it
            });
            let mut ours: Vec<_> = ours.collect();
            ours.sort_by_key(line);
            assert_eq!(ours, apples);
        }
    }

    #[test]
    fn translations_that_cannot_be_checked_have_one_message() {
        let folder = std::env::temp_dir().join("paron_intents_phrases");
        fs::create_dir_all(&folder).unwrap();
        let check = |name: &str, text: &str, description: Option<&Value>| {
            let source = folder.join(name);
            fs::write(&source, text).unwrap();
            let answer = check_file(&source, description, &[], NameRule::Needed).unwrap();
            let status = answer.iter().map(|it| it["status"].as_str().unwrap());
            status.collect::<Vec<_>>().join(" ")
        };
        let description = json!({});
        for (name, text) in [
            ("a.strings", "\"a\" = \"b\""),
            ("a.strings", ""),
            ("a.xcstrings", "[]"),
            ("a.xcstrings", r#"{"strings":{}}"#),
            (
                "b.xcstrings",
                r#"{"strings":{"a":{"localizations":{"de":{"stringSet":1}}}}}"#,
            ),
        ] {
            assert_eq!(check(name, text, Some(&description)), "error", "{text}");
        }
        assert_eq!(check("a.strings", "\"a\" = \"b\";", None), "warning");
        assert_eq!(check("a.strings", "\n", Some(&description)), "");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_phrase_without_the_app_name_can_be_allowed() {
        let folder = std::env::temp_dir().join("paron_intents_app_name");
        fs::create_dir_all(&folder).unwrap();
        let description = fixture("AppIntents").join("Shortcuts.18.0.actionsdata");
        fs::copy(description, folder.join("extract.actionsdata")).unwrap();
        let source = folder.join("AppShortcuts.strings");
        fs::write(&source, r#""Open ${applicationName}" = "Lesen";"#).unwrap();
        let call = |option: &[&str]| {
            let (source, folder) = (source.to_str().unwrap(), folder.to_str().unwrap());
            let all = ["--source-file", source, "--input-data-path", folder];
            let all = all.iter().chain(option).map(|it| it.to_string());
            check_phrases(&all.collect::<Vec<_>>()).unwrap()
        };
        assert_eq!(call(&[]), 1);
        assert!(has_shortcuts(&folder).unwrap());
        assert!(!has_shortcuts(&folder.join("other")).unwrap());
        assert_eq!(call(&["--app-name-override"]), 0);
        assert_eq!(call(&["--disable"]), 0);
        fs::remove_dir_all(&folder).unwrap();
    }
}
