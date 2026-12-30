use std::collections::BTreeMap;

use super::*;
use crate::test_fixtures::fixture;

/// Without comments and empty lines, which the record does not have.
fn declarations(code: &str) -> Vec<String> {
    let lines = code.lines().filter(|it| {
        let line = it.trim_start();
        !line.is_empty() && !line.starts_with("//")
    });
    // What Xcode says about an old enum is a text of its own.
    let lines = lines.map(|it| match it.split_once("message: \"Give") {
        Some((start, _)) => start.to_string(),
        None => match it.split_once("message: \"") {
            Some((start, text)) if text.contains("is deprecated. Please use") => start.to_string(),
            _ => it.to_string(),
        },
    });
    lines.collect()
}

#[test]
fn the_code_is_that_of_xcode() {
    let internal = Options {
        class_prefix: "ZZ",
        is_internal: true,
    };
    for (definition, folder, options) in [
        ("Kinds", "Kinds", Options::default()),
        ("Names", "Names", Options::default()),
        ("Names", "Names.internal", internal),
    ] {
        let records = fixture("IntentDefinitions").join(folder);
        let source = fixture("IntentDefinitions").join(format!("{definition}.intentdefinition"));
        let files: BTreeMap<_, _> = generate(&source, options).unwrap().into_iter().collect();
        let mut names = Vec::new();
        for entry in fs::read_dir(&records).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|it| it == "swift") {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                let expected = fs::read_to_string(&path).unwrap();
                let code = files.get(&name).map(String::as_str).unwrap_or_default();
                let (code, expected) = (declarations(code), declarations(&expected));
                let place = code
                    .iter()
                    .zip(&expected)
                    .position(|(ours, its)| ours != its);
                let place = place.unwrap_or(code.len().min(expected.len()));
                let next = |lines: &[String]| lines[place..].iter().take(4).cloned().collect();
                let (ours, its): (Vec<_>, Vec<_>) = (next(&code), next(&expected));
                assert_eq!(ours, its, "{folder}/{name}, from line {}", place + 1);
                names.push(name);
            }
        }
        names.sort();
        assert_eq!(files.into_keys().collect::<Vec<_>>(), names, "{folder}");
    }
}

/// Take the number of each intent out of a definition.
fn take_hashes(definition: &mut PlistDict) -> Vec<String> {
    let mut hashes = Vec::new();
    for (key, value) in definition.entries_mut() {
        let Plist::Array(intents) = value else {
            continue;
        };
        for intent in intents.iter_mut().filter(|_| key == "INIntents") {
            let Plist::Dict(intent) = intent else {
                panic!("{intent:?}");
            };
            hashes.extend(model::text(intent, "INIntentHash").map(str::to_string));
            intent
                .entries_mut()
                .retain(|(key, _)| key != "INIntentHash");
        }
    }
    hashes
}

#[test]
fn the_app_gets_the_definition_of_xcode_with_a_hash_for_each_intent() {
    let drinks = "HelloIntentDefinition/HelloIntentDefinition/Base.lproj/Drinks.intentdefinition";
    let message = "IntentDefinitions/System/Message.intentdefinition";
    let folder = std::env::temp_dir().join(format!("paron-intents-{}", std::process::id()));
    let mut all = Vec::new();
    for (source, class_prefix, expected) in [
        (drinks, "", "Drinks.plist"),
        (drinks, "ZZ", "Drinks.ZZ.plist"),
        (message, "ZZ", "System/Message.plist"),
    ] {
        let source = fixture(source);
        let written = || {
            compile(&source, &folder, class_prefix).unwrap();
            read(&folder.join(source.file_name().unwrap())).unwrap()
        };
        let (mut definition, second) = (written(), written());
        assert_eq!(definition, second);
        let hashes = take_hashes(&mut definition);
        assert_eq!(hashes.len(), 1, "{expected}");
        all.extend(hashes);

        let mut expected = read(&fixture("IntentDefinitions").join(expected)).unwrap();
        // Apple's tool writes its own version, and the one of the Mac.
        for one in [&mut definition, &mut expected] {
            one.entries_mut()
                .retain(|(key, _)| !key.ends_with("Version"));
        }
        assert_eq!(definition, expected);
    }
    fs::remove_dir_all(&folder).unwrap();
    // As with Apple's tool, the prefix changes it too.
    let [drinks, with_prefix, message] = all.as_slice() else {
        panic!("{all:?}");
    };
    assert!(drinks != with_prefix && drinks != message);
}

#[test]
fn the_hash_changes_with_the_types_of_the_intent() {
    let source = fixture("HelloIntentDefinition")
        .join("HelloIntentDefinition/Base.lproj/Drinks.intentdefinition");
    let hash_with = |list: &str, name: &str| {
        let mut definition = read(&source).unwrap();
        for (key, value) in definition.entries_mut() {
            if let (true, Plist::Array(items)) = (key == list, value) {
                let Plist::Dict(mut item) = items[0].clone() else {
                    panic!("{items:?}");
                };
                for (key, value) in item.entries_mut() {
                    if key.ends_with("DisplayName") {
                        *value = Plist::String("Other".to_string());
                    } else if ["INTypeName", "INEnumName"].contains(&key.as_str()) {
                        *value = Plist::String(name.to_string());
                    }
                }
                if name == "Unused" {
                    items.push(Plist::Dict(item));
                } else {
                    items[0] = Plist::Dict(item);
                }
            }
        }
        add_hashes(&mut definition).unwrap();
        take_hashes(&mut definition)
    };
    let same = hash_with("", "");
    // The number of an intent stays, whatever changes in Paron.
    assert_eq!(same, ["17006031788922717924"]);
    // Measured with Apple's tool.
    assert_eq!(hash_with("INTypes", "Unused"), same);
    assert_ne!(hash_with("INTypes", "Drink"), same);
    assert_ne!(hash_with("INEnums", "Size"), same);
}

/// The error for a definition with one intent, whose parameter has these keys.
fn error_for(intent: &str, parameter: &str) -> String {
    let text = format!(
        "{{INIntents = ({{INIntentName = \"{intent}\"; INIntentParameters = \
         ({{INIntentParameterName = when; {parameter}}}); }}); }}"
    );
    let source = std::env::temp_dir().join(format!(
        "paron-intents-{}-{}.intentdefinition",
        std::process::id(),
        crate::sign::sha256(text.as_bytes())[0]
    ));
    fs::write(&source, text).unwrap();
    let error = generate(&source, Options::default()).unwrap_err();
    fs::remove_file(&source).unwrap();
    let error = error.to_string();
    error.replace(&format!("{}: ", source.display()), "")
}

#[test]
fn what_has_no_code_is_an_error() {
    for (intent, parameter, expected) in [
        (
            "Order",
            "INIntentParameterType = Horoscope;",
            "OrderIntent: when: the type Horoscope is not supported",
        ),
        (
            "Order",
            "INIntentParameterType = Object; INIntentParameterObjectType = Drink;",
            "OrderIntent: when: there is no type Drink",
        ),
        (
            "Order",
            "INIntentParameterEnumType = Size;",
            "OrderIntent: when: there is no enum Size",
        ),
        (
            "Order",
            "INIntentParameterEnumType = CallCapability; INIntentParameterEnumTypeNamespace = System;",
            "OrderIntent: when: the enum CallCapability of the system is not supported",
        ),
        (
            "Order",
            "INIntentParameterType = Date; INIntentParameterSupportsResolution = YES;",
            "OrderIntent: the parameter when is a Date, which an app can't resolve",
        ),
        ("../Order", "", "\"../Order\" can't be a name in Swift"),
    ] {
        assert_eq!(error_for(intent, parameter), expected);
    }
}
