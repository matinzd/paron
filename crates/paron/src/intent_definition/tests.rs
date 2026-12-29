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

#[test]
fn the_app_gets_the_definition_with_a_hash_for_each_intent() {
    let source = fixture("HelloIntentDefinition")
        .join("HelloIntentDefinition/Base.lproj/Drinks.intentdefinition");
    let folder = std::env::temp_dir().join(format!("paron-intents-{}", std::process::id()));
    let written = || {
        compile(&source, &folder).unwrap();
        read(&folder.join("Drinks.intentdefinition")).unwrap()
    };
    let (mut definition, second) = (written(), written());
    fs::remove_dir_all(&folder).unwrap();
    assert_eq!(definition, second);

    let intents = definition
        .entries_mut()
        .iter_mut()
        .find(|(key, _)| key == "INIntents");
    let Some((_, Plist::Array(intents))) = intents else {
        panic!("there are no intents");
    };
    let [Plist::Dict(intent)] = intents.as_mut_slice() else {
        panic!("{intents:?}");
    };
    let hash = model::text(intent, "INIntentHash").unwrap();
    assert_ne!(hash.parse::<u64>().unwrap(), 0);
    intent
        .entries_mut()
        .retain(|(key, _)| key != "INIntentHash");
    let mut expected = read(&fixture("IntentDefinitions/Drinks.plist")).unwrap();
    // Apple's tool writes its own version, and the one of the Mac.
    for one in [&mut definition, &mut expected] {
        one.entries_mut()
            .retain(|(key, _)| !key.ends_with("Version"));
    }
    assert_eq!(definition, expected);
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
