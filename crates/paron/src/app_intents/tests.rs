use std::collections::BTreeMap;
use std::fs;

use serde_json::{Value, json};

use super::{Description, Modules, NameRule, Target, describe, read_old_schemas, version};
use crate::test_fixtures::fixture;

/// A record of `scripts/record-app-intents.sh`.
fn record(name: &str) -> Value {
    let folder = fixture("AppIntents");
    let mut record = serde_json::from_slice(&fs::read(folder.join(name)).unwrap()).unwrap();
    read_old_schemas(&mut record, |code| {
        fs::read_to_string(folder.join(code)).ok()
    });
    record
}

fn target(minimum_os: &str) -> Target<'_> {
    Target {
        minimum_os,
        xcode: "27B52",
        has_translated_phrases: false,
        app_name: NameRule::Needed,
    }
}

/// The description of a file in `fixtures/AppIntents`, with the other files of the same app.
fn description_of(source: &str, minimum_os: &str) -> Description {
    let files = fs::read_dir(fixture("AppIntents")).unwrap();
    let names = files.map(|it| it.unwrap().file_name().into_string().unwrap());
    let names = names.filter(|name| {
        let source_of = name.strip_suffix(".swiftconstvalues");
        source_of.is_some_and(|it| it.split('+').next() == Some(source))
    });
    describe(
        &names.map(|it| record(&it)).collect::<Vec<_>>(),
        &Modules::default(),
        target(minimum_os),
    )
}

/// Give the lists that have no order the same one.
fn sorted(mut value: Value) -> Value {
    match &mut value {
        Value::Object(object) => {
            for (key, value) in object {
                let mut child = sorted(value.take());
                if let Some(list) = child.as_array_mut() {
                    // Keys and values follow each other in some.
                    let size = match key.as_str() {
                        "resolvableInputTypes" | "systemProtocols" => 1,
                        "systemProtocolMetadata"
                        | "systemProtocolMetadataV2"
                        | "typeSpecificMetadata" => 2,
                        _ => 0,
                    };
                    if size > 0 {
                        let mut parts: Vec<_> = list.chunks(size).map(<[_]>::to_vec).collect();
                        parts.sort_by_cached_key(|it| Value::from(it.clone()).to_string());
                        *list = parts.concat();
                    }
                }
                *value = child;
            }
        }
        Value::Array(list) => {
            for value in list {
                *value = sorted(value.take());
            }
        }
        // `1e30` and `1E+30`, or `1` and `1.0`.
        Value::Number(number) if !number.is_i64() => value = Value::from(number.as_f64()),
        _ => {}
    }
    value
}

/// Compare each part on its own, for a short message.
fn assert_same(ours: &Value, apples: &Value, place: &str) {
    match (ours, apples) {
        (Value::Object(ours), Value::Object(apples)) => {
            let names =
                |it: &serde_json::Map<String, Value>| it.keys().cloned().collect::<Vec<_>>();
            assert_eq!(names(ours), names(apples), "{place}");
            for (key, value) in ours {
                assert_same(value, &apples[key], &format!("{place}/{key}"));
            }
        }
        (Value::Array(ours), Value::Array(apples)) if ours.len() == apples.len() => {
            for (index, (ours, apples)) in ours.iter().zip(apples).enumerate() {
                assert_same(ours, apples, &format!("{place}/{index}"));
            }
        }
        _ => assert_eq!(ours, apples, "{place}"),
    }
}

#[test]
fn a_description_has_the_content_that_apples_tool_writes() {
    let mut count = 0;
    for entry in fs::read_dir(fixture("AppIntents")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        let Some(name) = name.strip_suffix(".actionsdata") else {
            continue;
        };
        let (source, minimum_os) = name.split_once('.').unwrap();
        if source.starts_with("Unsupported") {
            continue;
        }
        let ours = description_of(source, minimum_os);
        assert_eq!((ours.warnings, ours.errors), (vec![], vec![]), "{name}");
        let apples = record(&format!("{name}.actionsdata"));
        assert_same(&sorted(ours.actions.unwrap()), &sorted(apples), name);
        count += 1;
    }
    assert!(count > 10);
}

/// The other modules that a module in `fixtures/AppIntents/Modules` uses.
fn modules_of(name: &str) -> Modules {
    let record = |name: &str| vec![record(&format!("Modules/{name}.17.0.actionsdata"))];
    Modules {
        libraries: if name == "Library" {
            vec![]
        } else {
            record("Library")
        },
        frameworks: if name == "App" {
            record("Framework")
        } else {
            vec![]
        },
    }
}

#[test]
fn a_target_can_use_the_intents_of_other_modules() {
    for name in ["Library", "Framework", "App"] {
        let values = [record(&format!("Modules/{name}.swiftconstvalues"))];
        let ours = describe(&values, &modules_of(name), target("17.0"));
        assert_eq!((ours.warnings, ours.errors), (vec![], vec![]), "{name}");
        let apples = record(&format!("Modules/{name}.17.0.actionsdata"));
        assert_same(&sorted(ours.actions.unwrap()), &sorted(apples), name);
        let package = record(&format!("Modules/{name}.packagedata"));
        assert_eq!(ours.package, Some(package), "{name}");
    }
}

#[test]
fn one_of_two_libraries_with_one_identifier_counts() {
    let library = |name: &str| {
        json!({
            "actions": { "Find": { "identifier": "Find", "title": name } },
            "entities": { "Film": { "typeName": "Film", "title": name } },
            "enums": [{ "identifier": "Kind", "title": name }],
            "queries": { "Films": { "identifier": "Films", "title": name } },
        })
    };
    let modules = Modules {
        libraries: ["First", "Middle", "Last"].map(library).into(),
        frameworks: vec![],
    };
    let ours = describe(&[], &modules, target("17.0")).actions.unwrap();
    let titles = [
        &ours["actions"]["Find"],
        &ours["queries"]["Films"],
        &ours["entities"]["Film"],
        &ours["enums"][0],
    ];
    let titles = titles.map(|it| it["title"].as_str().unwrap());
    // Apple's tool gave the same answer for real libraries.
    assert_eq!(titles, ["First", "First", "Last", "Last"]);
}

#[test]
fn what_is_not_supported_is_left_out_with_a_warning() {
    let ours = description_of("Unsupported", "27.0");
    let actions = sorted(ours.actions.unwrap());
    let apples = sorted(record("Unsupported.27.0.actionsdata"));
    let names: Vec<_> = actions["actions"].as_object().unwrap().keys().collect();
    assert_eq!(names, ["Known", "WithSummary"]);
    assert_same(
        &actions["actions"]["Known"],
        &apples["actions"]["Known"],
        "Known",
    );
    // The other property, and the query, are there without the one that is left out.
    let mut trip = apples["entities"]["Trip"].clone();
    trip["properties"].as_array_mut().unwrap().pop();
    let mut shared = apples["entities"]["Shared"].clone();
    let shared = shared.as_object_mut().unwrap();
    shared.remove("transferableContentTypes").unwrap();
    let entities = json!({ "Shared": shared, "Trip": trip });
    assert_same(&actions["entities"], &entities, "entities");
    let mut trips = apples["queries"]["Trips"].clone();
    trips["parameters"].as_array_mut().unwrap().pop();
    trips["sortingOptions"].as_array_mut().unwrap().pop();
    let queries = json!({ "AllShared": apples["queries"]["AllShared"], "Trips": trips });
    assert_same(&actions["queries"], &queries, "queries");
    let shortcuts = &apples["autoShortcuts"].as_array().unwrap()[..1];
    assert_same(&actions["autoShortcuts"], &shortcuts.into(), "shortcuts");
    let warnings: BTreeMap<_, _> = ours
        .warnings
        .iter()
        .map(|it| it.split_once(": warning: ").unwrap())
        .collect();
    let left_out = |name: &str, what: &str| {
        format!(
            "'m.{name}' is not in the description of App Intents, so the system does not find it: \
             {what}"
        )
    };
    let summary = "the parameterSummary of 'm.WithSummary' is left out, so Shortcuts shows the \
                   parameters in a list: a comparison without a family of iOS is not \
                   supported";
    let property = "this property of 'm.Trip' is left out, so Shortcuts does not show it or search \
                    by it: the type m.Document is not supported";
    let transfer = "the transferRepresentation of 'm.Shared' is left out, so Shortcuts cannot give \
                    it to other apps as a text or a file: Transferable is not supported";
    let shortcut = "an App Shortcut of 'm.SomeShortcuts' is left out, so Siri and Spotlight do not \
                    have it: the intent m.WithSize is not in a description of App Intents";
    let expected = [
        ("Unsupported.swift:29", property.to_string()),
        ("Unsupported.swift:57", summary.to_string()),
        (
            "Unsupported.swift:12",
            left_out("Document", "the protocol SyncableEntity is not supported"),
        ),
        (
            "Unsupported.swift:20",
            left_out("Documents", "the type m.Document is not supported"),
        ),
        (
            "Unsupported.swift:50",
            left_out("WithEntity", "the type m.Document is not supported"),
        ),
        (
            "Unsupported.swift:67",
            left_out(
                "WithSize",
                "the type AppIntents.IntentWidgetFamily is not supported",
            ),
        ),
        (
            "Unsupported.swift:74",
            left_out("Generic<T>", "a generic type is not supported"),
        ),
        ("Unsupported.swift:79", transfer.to_string()),
        (
            "Unsupported.swift:93",
            left_out("SomeShared<T>", "a generic type is not supported"),
        ),
        ("Unsupported.swift:98", shortcut.to_string()),
    ];
    let expected: BTreeMap<_, _> = expected.iter().map(|it| (it.0, it.1.as_str())).collect();
    assert_eq!(warnings, expected);
    assert_eq!(ours.errors, [""; 0]);
}

#[test]
fn a_union_with_a_type_that_is_not_supported_is_left_out_of_an_intent() {
    let ours = description_of("UnsupportedUnions", "27.0");
    let actions = sorted(ours.actions.unwrap());
    let mut apples = sorted(record("UnsupportedUnions.27.0.actionsdata"));
    apples["actions"].as_object_mut().unwrap().remove("Attach");
    assert_same(&actions, &apples, "UnsupportedUnions");
    assert_eq!(
        ours.warnings,
        [
            "UnsupportedUnions.swift:7: warning: 'm.Attach' is not in the description of App \
             Intents, so the system does not find it: the union m.Attachment has a type that is not \
             supported"
        ]
    );
}

#[test]
fn a_mistake_has_the_message_of_apples_tool() {
    for (source, minimum_os) in [
        ("BuilderErrors", "18.0"),
        ("ColorErrors", "18.0"),
        ("CountErrors", "18.0"),
        ("EntityErrors", "17.0"),
        ("Errors", "17.0"),
        ("ModeErrors", "26.0"),
        ("OptionErrors", "18.0"),
        ("PhraseErrors", "18.0"),
        ("ProviderErrors", "18.0"),
        ("SchemaErrors", "17.0"),
        ("SchemaErrors", "18.0"),
        ("CameraErrors", "26.0"),
        ("CameraTypeErrors", "26.0"),
        ("SchemaPartErrors", "17.0"),
        ("SchemaPartErrors", "18.0"),
        ("SchemaRuleErrors", "17.0"),
        ("SchemaRuleErrors", "18.0"),
        ("SchemaTypeErrors", "27.0"),
        ("ShortcutErrors", "18.0"),
        ("SystemErrors", "18.0"),
        ("TargetErrors", "27.0"),
        ("UnionErrors", "27.0"),
        ("ValueErrors", "27.0"),
        ("Modules/NameErrors", "17.0"),
        ("Modules/PackageErrors", "17.0"),
        ("Modules/SharedSchemaErrors", "17.0"),
    ] {
        let ours = if source.starts_with("Modules/") {
            let values = [record(&format!("{source}.swiftconstvalues"))];
            describe(&values, &modules_of("App"), target(minimum_os))
        } else {
            description_of(source, minimum_os)
        };
        let messages = fixture("AppIntents").join(format!("{source}.{minimum_os}.messages"));
        let messages = fs::read_to_string(messages).unwrap();
        // The names of parts of Apple's tool follow in one message.
        let mut apples: Vec<_> = messages
            .lines()
            .map(|it| {
                let parts = [
                    ": functionCall",
                    ": initCall",
                    ": builder",
                    ": tuple",
                    ": enum(",
                ];
                let ends = parts.iter().filter_map(|part| it.find(part));
                &it[..ends.min().unwrap_or(it.len())]
            })
            // The line before says what is wrong with the values.
            .filter(|it| !it.contains("Unable to extract default enum case values"))
            .collect();
        // For a list with a wrong value, two more messages say less than the first one.
        let lists: Vec<_> = apples
            .iter()
            .filter_map(|it| it.split_once("Expected a literal value in list of literals"))
            .map(|(place, _)| place)
            .collect();
        apples.retain(|it| {
            let less = [
                "Expected a literal, but got unrecognized value instead",
                "Unable to extract string literal array",
            ];
            let mut others = less.iter().filter_map(|less| it.strip_suffix(less));
            !others.any(|place| lists.contains(&place))
        });
        // It says the same twice about some properties.
        apples.dedup();
        // Ours names the place of each mistake.
        let errors = ours.errors.into_iter().map(|it| {
            let without_place = it.split_once(": ").unwrap().1;
            let is_apples = apples.contains(&without_place);
            if is_apples { without_place.into() } else { it }
        });
        let mut errors: Vec<String> = errors.collect();
        errors.sort();
        assert_eq!(errors, apples);
        assert!(ours.actions.is_none());
    }
}

#[test]
fn two_intents_with_one_identifier_are_an_error() {
    let values = record("Modes.swiftconstvalues");
    let of_other_types = values.to_string().replace("\"m.", "\"m.Other.");
    let of_other_types = serde_json::from_str(&of_other_types).unwrap();
    let target = target("26.0");
    let ours = describe(&[values, of_other_types], &Modules::default(), target);
    assert!(ours.actions.is_none());
    assert_eq!(
        ours.errors[0],
        "Modes.swift:4: error: Duplicate AppIntent identifier 'Modes1' already exists in \
         'm.Modes1', add a unique persistentIdentifier to avoid this conflict"
    );
}

#[test]
fn an_intent_that_another_module_replaces_is_left_out() {
    let values = record("SystemErrors.swiftconstvalues").to_string();
    let values = values.replace("AppIntents.OpenURLIntent", "Other.OpenURLIntent");
    let target = target("18.0");
    let ours = describe(
        &[serde_json::from_str(&values).unwrap()],
        &Modules::default(),
        target,
    );
    let expected = "'m.ReplacedByOther' is not in the description of App Intents, so the system \
                    does not find it: the intent Other.OpenURLIntent is not in a description of App \
                    Intents";
    assert!(ours.warnings.iter().any(|it| it.contains(expected)));
    assert!(!ours.errors.iter().any(|it| it.contains("replacement type")));
}

#[test]
fn private_types_with_one_name_are_an_error() {
    let values = record("Modes.swiftconstvalues");
    let private = values.to_string().replace("Modes1V", "Modes1V_private");
    let private = private.replace("Modes.swift", "Other.swift");
    let target = target("26.0");
    let private = serde_json::from_str(&private).unwrap();
    let ours = describe(&[values, private], &Modules::default(), target);
    assert!(ours.actions.is_none());
    let expected = ["Modes.swift:4", "Other.swift:4"].map(|place| {
        format!(
            "{place}: error: More than one type has the name 'm.Modes1', and App \
             Intents cannot tell them apart. Give each type its own name"
        )
    });
    assert_eq!(ours.errors, expected);
}

#[test]
fn a_target_without_intents_has_no_description() {
    let target = target("17.0");
    let ours = describe(&[json!([])], &Modules::default(), target);
    assert!(ours.actions.is_none() && ours.warnings.is_empty() && ours.errors.is_empty());
    let expected = "{\n  \"toolsVersion\" : \"27B52\",\n  \"version\" : \"3.0\"\n}";
    assert_eq!(version(target), expected);
}
