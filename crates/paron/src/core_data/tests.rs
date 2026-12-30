//! The models of `fixtures/CoreData` against what the `momc` of Xcode 27.2 makes of them, which is in
//! `fixtures/CoreData/xcode`. The comments in the code leave out who made it and when.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::embedded::Embedded;
use super::hash::has_no_order;
use super::{Quiet, as_in_finder, check, compile, generate, mapping};
use crate::formats::plist::{Plist, parse_any};
use crate::formats::xmlplist::decode_base64;
use crate::formats::{bplist, keyed_archive};
use crate::test_fixtures::fixture;

const MODELS: [&str; 6] = [
    "Values",
    "Entities",
    "Swift",
    "ObjectiveC",
    "Rare",
    "Hashes",
];

fn temporary(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("paron_core_data_{name}"));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn files(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let entries = fs::read_dir(folder).unwrap().map(|it| it.unwrap().path());
    let files = entries.map(|path| {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        (name, fs::read(path).unwrap())
    });
    files.collect()
}

fn objects(data: &[u8]) -> BTreeMap<String, String> {
    keyed_archive::values(&parse_any(data).unwrap()).unwrap()
}

/// The lines of a property list, whatever the order of its keys.
fn sorted(list: &Plist, way: &str, lines: &mut Vec<String>) {
    match list {
        Plist::Dict(entries) => {
            for (key, value) in entries.entries() {
                sorted(value, &format!("{way}/{key}"), lines);
            }
        }
        value => lines.push(format!("{way} = {value:?}")),
    }
    lines.sort();
}

fn lines(data: &[u8]) -> Vec<String> {
    let mut lines = Vec::new();
    sorted(&parse_any(data).unwrap(), "", &mut lines);
    lines
}

/// Compile a model with one or more versions, and compare each file with Xcode's. The `.omo` that
/// Xcode writes too is the same as the `.mom` beside it, in a form that loads faster.
fn assert_same(source: &Path, xcode: &Path, out: &Path) {
    compile(source, out, "App", Quiet::default()).unwrap();
    let ours = files(&out.join(xcode.file_name().unwrap()));
    let theirs = files(xcode);
    assert!(ours.keys().eq(theirs.keys()), "{:?}", ours.keys());
    for (name, theirs) in &theirs {
        let ours = &ours[name];
        if name.ends_with(".plist") {
            assert_eq!(lines(ours), lines(theirs), "{}", source.display());
            continue;
        }
        let (ours, theirs) = (objects(ours), objects(theirs));
        for way in ours.keys().chain(theirs.keys()) {
            assert_eq!(ours.get(way), theirs.get(way), "{name}: {way}");
        }
    }
}

#[test]
fn a_model_has_the_objects_and_hashes_that_xcode_writes() {
    let out = temporary("same");
    for name in MODELS {
        let source = fixture(format!("CoreData/{name}.xcdatamodeld"));
        assert_same(
            &source,
            &fixture(format!("CoreData/xcode/{name}.momd")),
            &out,
        );
    }
    let source = fixture("HelloCoreData/HelloCoreData/Journal.xcdatamodeld");
    assert_same(&source, &fixture("CoreData/xcode/Journal.momd"), &out);
    fs::remove_dir_all(out).unwrap();
}

#[test]
fn a_model_has_the_code_that_xcode_writes() {
    for name in MODELS {
        let source = fixture(format!("CoreData/{name}.xcdatamodeld"));
        let ours = generate(&source, "App", true).unwrap();
        let ours: BTreeMap<_, _> = ours.into_iter().collect();
        let folder = fixture(format!("CoreData/xcode/{name}"));
        if !folder.exists() {
            assert!(ours.is_empty(), "{name}: {:?}", ours.keys());
            continue;
        }
        let theirs = files(&folder);
        assert!(ours.keys().eq(theirs.keys()), "{name}: {:?}", ours.keys());
        for (file, theirs) in theirs {
            let theirs = String::from_utf8(theirs).unwrap();
            assert_eq!(ours[&file], theirs, "{file}");
        }
    }
}

/// A model with this text in its only entity `A`, whose attribute is `x`.
fn model(name: &str, contents: &str) -> PathBuf {
    let folder = temporary(name).join("Model.xcdatamodeld");
    let version = folder.join("Model.xcdatamodel");
    fs::create_dir_all(&version).unwrap();
    let text = format!(
        r#"<model type="com.apple.IDECoreDataModeler.DataModel" documentVersion="1.0">
             <entity name="A" representedClassName="A">
               <attribute name="x" attributeType="String"/>{contents}
             </entity>
           </model>"#
    );
    fs::write(version.join("contents"), text).unwrap();
    folder
}

#[test]
fn what_a_model_cannot_say_is_refused_by_name() {
    let refused = [
        (r#"<attribute name="y" attributeType="Vector"/>"#, "Vector"),
        (r#"<attribute name="x" attributeType="Date"/>"#, "x"),
        (
            r#"<relationship name="y" destinationEntity="B"/>"#,
            "A.y must have a destination",
        ),
        (r#"<fetchedProperty name="y"/>"#, "fetchedProperty"),
        (
            r#"<attribute name="y" attributeType="String" derived="YES" derivationExpression="x"/>"#,
            "deriv",
        ),
        (
            r#"<fetchIndex name="byY"><fetchIndexElement property="y" type="Binary"/></fetchIndex>"#,
            "there is no property y",
        ),
        (
            r#"<uniquenessConstraints><uniquenessConstraint><constraint value="y"/></uniquenessConstraint></uniquenessConstraints>"#,
            "y is not a valid property",
        ),
        (
            r#"<attribute name="y" attributeType="Integer 16" defaultValueString="many"/>"#,
            "many",
        ),
        (
            r#"</entity><entity name="B" parentEntity="A"><attribute name="x" attributeType="Date"/>"#,
            "B.x conflicts with a property inherited from A",
        ),
        (
            r#"</entity><entity name="B" parentEntity="A"><uniquenessConstraints><uniquenessConstraint><constraint value="x"/></uniquenessConstraint></uniquenessConstraints>"#,
            "for entity B, x is not a valid property",
        ),
        (
            r#"<attribute name="y" attributeType="Float"/><fetchIndex name="byY"><fetchIndexElement property="y" type="RTree"/><fetchIndexElement property="x" type="Binary"/></fetchIndex>"#,
            "A|byY: R-Tree elements only support",
        ),
        (r#"<userInfo><entry key="a"/></userInfo>"#, "has no value"),
        (
            r#"<relationship name="b" toMany="YES" destinationEntity="B" inverseName="a"/>
               <uniquenessConstraints><uniquenessConstraint><constraint value="x"/></uniquenessConstraint></uniquenessConstraints>
               </entity><entity name="B"><relationship name="a" destinationEntity="A" inverseName="b"/>"#,
            "Entity A cannot have uniqueness constraints and to-one mandatory inverse relationship B.a",
        ),
    ];
    for (index, (contents, message)) in refused.iter().enumerate() {
        let source = model(&format!("refused_{index}"), contents);
        let error = check(&source, "App", Quiet::default()).unwrap_err();
        let error = error.to_string();
        let (place, reason) = error.split_once(".xcdatamodel: ").unwrap();
        assert!(place.ends_with("Model.xcdatamodeld/Model"), "{error}");
        assert!(reason.contains(message), "{message}: {error}");
        fs::remove_dir_all(source.parent().unwrap()).unwrap();
    }
}

/// The rules and the messages are those of `momc`.
#[test]
fn a_model_for_cloud_kit_has_rules_of_its_own() {
    let relationship = |more: &str| {
        format!(
            r#"<relationship name="b" destinationEntity="B" {more}/></entity>
               <entity name="B"><relationship name="a" optional="YES" destinationEntity="A" inverseName="b"/>"#
        )
    };
    let inverse = r#"inverseName="a""#;
    for (index, (contents, members, message)) in [
        (String::new(), "AB", "A.x must have a default value"),
        (
            relationship(inverse),
            "B",
            "B.a destination entity A is missing from these configurations: Cloud",
        ),
        (relationship(inverse), "A", "A.b must be optional"),
        (
            relationship(r#"optional="YES""#),
            "A",
            "A.b must specify an inverse relationship",
        ),
        (
            relationship(&format!(r#"optional="YES" ordered="YES" {inverse}"#)),
            "A",
            "A.b must not be ordered",
        ),
        (
            relationship(&format!(r#"optional="YES" deletionRule="Deny" {inverse}"#)),
            "A",
            "A.b cannot specify the “Deny” delete rule",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let source = model(&format!("cloud_{index}"), &contents);
        let file = source.join("Model.xcdatamodel/contents");
        let mut text = fs::read_to_string(&file).unwrap();
        if index > 0 {
            text = text.replace(r#"name="x""#, r#"name="x" optional="YES""#);
        }
        // Without CloudKit it is a good model.
        fs::write(&file, &text).unwrap();
        check(&source, "App", Quiet::default()).unwrap();
        let members = members.chars().filter(|it| index > 0 || *it == 'A');
        let members = members.map(|it| format!(r#"<memberEntity name="{it}"/>"#));
        let configuration = format!(
            r#"<configuration name="Cloud" usedWithCloudKit="YES">{}</configuration></model>"#,
            members.collect::<String>()
        );
        fs::write(&file, text.replace("</model>", &configuration)).unwrap();
        let error = check(&source, "App", Quiet::default()).unwrap_err();
        assert!(error.to_string().contains(message), "{message}: {error}");
        if index == 0 {
            let all = text.replace("<model ", r#"<model usedWithCloudKit="YES" "#);
            fs::write(&file, all).unwrap();
            let error = check(&source, "App", Quiet::default()).unwrap_err();
            assert!(error.to_string().contains(message), "{error}");
        }
        fs::remove_dir_all(source.parent().unwrap()).unwrap();
    }
}

/// Each is what `momc` says about it.
#[test]
fn a_store_in_cloud_kit_needs_default_values() {
    let uuid = "E621E1F8-C36C-495A-93FC-0C247A3E6E5F";
    for (kind, more, is_enough) in [
        ("UUID", &*format!(r#"defaultValueString="{uuid}""#), true),
        ("UUID", r#"defaultValueString="E621E1F8""#, false),
        ("URI", r#"defaultValueString="a b""#, true),
        ("URI", r#"defaultValueString="""#, false),
        ("Date", r#"defaultDateTimeInterval="5""#, true),
        (
            "Date",
            r#"defaultDateTimeInterval="5" defaultValueString="2020""#,
            false,
        ),
        ("Double", r#"defaultValueString="0""#, true),
        ("Double", r#"defaultValueString="""#, false),
        ("String", r#"defaultValueString="""#, true),
        ("String", r#"defaultValueString=" ""#, false),
        ("String", r#"defaultValueString="&#10;""#, true),
        ("Binary", r#"defaultValueString="x""#, false),
        // Any of these texts is a yes.
        ("String", r#"optional="t""#, true),
        ("String", r#"optional="-02""#, true),
        ("String", r#"optional="maybe""#, false),
        ("String", r#"optional="0YES""#, false),
        ("String", r#"optional="&#10;YES""#, false),
    ] {
        let source = model("cloud_default", "");
        let file = source.join("Model.xcdatamodel/contents");
        let text = fs::read_to_string(&file).unwrap();
        let text = text
            .replace("<model ", r#"<model usedWithCloudKit="YES" "#)
            .replace(
                r#"attributeType="String""#,
                &format!(r#"attributeType="{kind}" {more}"#),
            );
        fs::write(&file, text).unwrap();
        let result = check(&source, "App", Quiet::default());
        assert_eq!(result.is_ok(), is_enough, "{kind} {more}: {result:?}");
        // Without a warning, also for a text that only CloudKit needs.
        assert!(result.unwrap_or_default().is_empty(), "{kind} {more}");
        fs::remove_dir_all(source.parent().unwrap()).unwrap();
    }
}

/// The text of a `UUID` is only for CloudKit, so it does nothing in another configuration.
#[test]
fn a_default_value_that_nothing_uses_gives_a_warning() {
    let attribute = r#"<attribute name="y" attributeType="UUID"
        defaultValueString="E621E1F8-C36C-495A-93FC-0C247A3E6E5F"/>"#;
    let others = format!(
        r#"{attribute}</entity><entity name="B">{attribute}</entity>
        <configuration name="Cloud" usedWithCloudKit="YES"><memberEntity name="B"/></configuration>
        <entity name="C">"#
    );
    let source = model("unused_default", &others);
    let warnings = check(&source, "App", Quiet::default()).unwrap();
    let [warning] = warnings.as_slice() else {
        panic!("{warnings:?}");
    };
    let message = "A.y: a default value is not used for this type";
    assert!(warning.contains(message), "{warning}");
    fs::remove_dir_all(source.parent().unwrap()).unwrap();
}

/// The numbers are the ones that `momc` of Xcode 27.2 writes.
#[test]
fn a_decimal_with_many_digits_is_cut() {
    let zeros = "0".repeat(130);
    let nines = "9".repeat(60);
    for (text, mantissa, exponent) in [
        (format!("1.{zeros}"), 1, 0),
        (format!("{nines}e100"), 10_u128.pow(38) - 1, 122),
        (
            format!("1.{}e-90", "1234567890".repeat(4)),
            112_345_678_901_234_567_890_123_456_789_012_345_678,
            -128,
        ),
        (format!("0.{}", &zeros[2..]), 0, -128),
        (format!("0.{}1e100", &zeros[3..]), 1, -28),
        (format!("0.{}1e254", &zeros[3..]), 1, 126),
        (
            format!("{}e-200", "1".repeat(166)),
            10_u128.pow(38) / 9 * 10 + 1,
            -73,
        ),
    ] {
        let number = super::model::Decimal::read(&text).unwrap();
        let read = (number.mantissa, number.exponent, number.is_negative);
        assert_eq!(read, (mantissa, exponent, false), "{text}");
    }
    for text in [
        format!("0.{zeros}"),
        format!("1{zeros}{zeros}"),
        "1.0e-128".to_string(),
        format!("0.{}1e100", &zeros[2..]),
        format!("0.{}1e255", &zeros[3..]),
        format!("{}e-255", "1".repeat(166)),
        format!("{}e-200", "1".repeat(167)),
        format!("{}e{}", "1".repeat(40), i128::MAX),
    ] {
        let number = super::model::Decimal::read(&text).unwrap();
        let read = (number.mantissa, number.exponent, number.is_negative);
        assert_eq!(read, (0, 0, true), "{text}");
    }
}

/// The order is the one of `localizedStandardCompare`, which `momc` uses.
#[test]
fn names_are_in_the_order_of_the_finder() {
    let names = "_x a__b a_1A a_01a a_1b a_2 a_b a_B a1 a2 a02 a002 A2 A02 a2a a2b A2b a3 a4 a04 a４ a10 A10 a① a½ a² \
                 a²a aa aA aå aÅ aae aæ aaf aaz ab aB ab_ ad ađ ae aE aé aeá aéa af afi aﬁ afj ai \
                 al ał am ao aø aoe aœ aoz ap ass aß ast az aþ aα aд a漢 ea éa eb foo fOo Foo FOO foó foò \
                 fooe fooE fooé fooÉ ha ħa hb x_";
    let names: Vec<&str> = names.split_whitespace().collect();
    let mut ours = names.clone();
    ours.reverse();
    ours.sort_by_cached_key(|it| as_in_finder(it));
    assert_eq!(ours, names);
}

/// The values are those of Xcode 27.2.
#[test]
fn rare_values_are_the_ones_of_xcode() {
    let contents = r#"
        <attribute name="half" attributeType="Integer 16" defaultValueString="-.5"/>
        <attribute name="day" attributeType="Date" defaultValueString="2020"
            defaultDateTimeInterval="600" minValueString="5" minDateTimeInterval="60"/>
        <attribute name="nothing" attributeType="String" defaultValueString="$null"/>
        <attribute name="passing" attributeType="String" transient="YES"
            spotlightIndexingEnabled="YES" storedInTruthFile="YES"/>
        <attribute name="none" attributeType="Decimal" defaultValueString="0.0e-9223372036854775808"/>
        <attribute name="large" attributeType="Decimal" defaultValueString="100e126"/>
        <attribute name="long" attributeType="Decimal"
            defaultValueString="340282366920938463463374607431768211459"/>
        <attribute name="empty" attributeType="Decimal" defaultValueString=""/>
        <attribute name="ß" attributeType="String" indexed="YES"/>
        <attribute name="st" attributeType="String" indexed="YES"/>
        <compoundIndexes><compoundIndex><index value="x"/><index value="st"/></compoundIndex></compoundIndexes>
        <userInfo><entry key="k" value="1"/><entry key="a" value="2"/><entry key="k" value="3"/></userInfo>"#;
    let source = model("rare", contents);
    let file = source.join("Model.xcdatamodel/contents");
    let text = fs::read_to_string(&file).unwrap();
    let identifier = r#"<model userDefinedModelVersionIdentifier="a&#10;b" "#;
    fs::write(&file, text.replace("<model ", identifier)).unwrap();
    let output = source.with_file_name("Model.momd");
    compile(&source, &output, "App", Quiet::default()).unwrap();
    let data = fs::read(output.join("Model.mom")).unwrap();
    assert!(bplist::is_binary(&data));
    let values = objects(&data);
    let entity = "/root/NSEntities/A";
    for (way, expected) in [
        ("NSProperties/half/NSDefaultValue", "0"),
        ("NSProperties/day/NSDefaultValue/NS.time", "0"),
        (
            "NSProperties/day/NSValidationPredicates/0/NSRightExpression/NSConstantValue",
            "0",
        ),
        // This is no number.
        ("NSProperties/none/NSDefaultValue/NS.negative", "true"),
        ("NSProperties/none/NSDefaultValue/NS.exponent", "0"),
        ("NSProperties/large/NSDefaultValue/NS.exponent", "127"),
        ("NSProperties/long/NSDefaultValue/NS.exponent", "1"),
        ("NSProperties/empty/NSDefaultValue/NS.negative", "true"),
        ("NSProperties/nothing/NSDefaultValue/NS.string", "\"$null\""),
        ("NSProperties/passing/_P", "249"),
        ("NSFetchIndexDescriptions/0/NSIndexName", "\"bySSIndex\""),
        ("NSFetchIndexDescriptions/1/NSIndexName", "\"byStIndex\""),
        (
            "NSFetchIndexDescriptions/2/NSIndexName",
            "\"compoundIndex\"",
        ),
        ("NSUserInfo/k", "\"3\""),
        ("NSUserInfo/a", "\"2\""),
    ] {
        let value = values.get(&format!("{entity}/{way}"));
        assert_eq!(value.map(String::as_str), Some(expected), "{way}");
    }
    assert!(!values.contains_key(&format!("{entity}/NSProperties/passing/NSIsStoredInTruth")));
    assert_eq!(values["/root/NSVersionIdentifiers"], "\"a b\"");
    fs::remove_dir_all(source.parent().unwrap()).unwrap();
}

#[test]
fn an_inverse_must_lead_back() {
    let contents = r#"
        <relationship name="r1" destinationEntity="B" inverseName="r2" deletionRule="Nullify"/>
        <relationship name="r3" destinationEntity="B" inverseName="r2" deletionRule="Nullify"/>
        </entity><entity name="B">
        <relationship name="r2" destinationEntity="A" inverseName="r3" deletionRule="Nullify"/>"#;
    let source = model("inverse", contents);
    let warnings = check(&source, "App", Quiet::default()).unwrap();
    let [warning] = &*warnings else {
        panic!("{warnings:?}");
    };
    assert!(
        warning.contains("for A.r1 does not reciprocate"),
        "{warning}"
    );
    fs::remove_dir_all(source.parent().unwrap()).unwrap();
}

/// Without an order are the pairs for which `compare:` of `NSString` gives another result when the two
/// names change places, or says that they are the same, and the ones with a rare order of accents.
#[test]
fn some_names_with_accents_have_no_order() {
    for (one, other, is_unclear) in [
        ("reçu", "référence", true),
        ("eé", "é", true),
        ("나이", "날짜", true),
        ("কোড", "কেনা", true),
        ("\u{e9}", "e\u{301}", true),
        ("a\u{33e}\u{316}", "a\u{33e}\u{301}", true),
        ("nom", "prénom", false),
        ("été", "etat", false),
        ("élan", "école", false),
        ("żółty", "zło", false),
        ("имя", "йод", false),
    ] {
        for (one, other) in [(one, other), (other, one)] {
            assert_eq!(has_no_order(one, other), is_unclear, "{one} {other}");
        }
    }
}

#[test]
fn names_without_an_order_give_a_warning() {
    let attribute = |name: &str, more: &str| {
        format!(r#"<attribute name="{name}" attributeType="String" optional="YES" {more}/>"#)
    };
    let (one, other) = (attribute("reçu", ""), attribute("référence", ""));
    let entity = |more: &str| format!(r#"</entity><entity name="B" {more}>"#);
    let unique = |name: &str| {
        format!(r#"<uniquenessConstraint><constraint value="{name}"/></uniquenessConstraint>"#)
    };
    for (contents, places) in [
        (format!("{one}{other}"), &["A"] as &[_]),
        // The hash of the child has both names, and the one of the parent has only the first.
        (
            format!("{other}{}{one}", entity(r#"parentEntity="A""#)),
            &["B"],
        ),
        // Of the properties and of the constraints.
        (
            format!(
                "{one}{other}<uniquenessConstraints>{}{}</uniquenessConstraints>",
                unique("reçu"),
                unique("référence")
            ),
            &["A", "A"],
        ),
        (
            r#"</entity><entity name="reçu"/><entity name="référence">"#.to_string(),
            &[""],
        ),
        // A transient one is not in the hash, but it can change the order of the others.
        (
            format!("{one}{}", attribute("référence", r#"transient="YES""#)),
            &["A"],
        ),
        // These two are never sorted together.
        (format!("{one}{}{other}", entity("")), &[]),
    ] {
        let source = model("order", &contents);
        let warnings = check(&source, "App", Quiet::default()).unwrap();
        let expected = places.iter().map(|place| {
            format!(
                "{}/Model.xcdatamodel:{place}: warning: Core Data has no fixed order for the names \
                 reçu and référence, so the version hash can differ from the one that Xcode writes",
                source.display()
            )
        });
        assert_eq!(warnings, expected.collect::<Vec<_>>(), "{contents}");
        fs::remove_dir_all(source.parent().unwrap()).unwrap();
    }
}

/// A model whose entity `A` has a parent and a relationship to a class in another module.
fn family(name: &str, language: &str) -> PathBuf {
    let contents = r#"
        <relationship name="b" toMany="YES" destinationEntity="B"/>
        <relationship name="p" destinationEntity="P"/>
        </entity>
        <entity name="B" representedClassName="Other.B" codeGenerationType="class"/>
        <entity name="P" representedClassName="P" codeGenerationType="category">
        <attribute name="own" attributeType="Transformable" customClassName="Deep.Sea.Thing"
            valueTransformerName="T"/>"#;
    let source = model(name, contents);
    let file = source.join("Model.xcdatamodel/contents");
    let text = fs::read_to_string(&file).unwrap();
    let text = text
        .replace(
            "<model ",
            &format!(r#"<model sourceLanguage="{language}" "#),
        )
        .replace(
            r#"name="A""#,
            r#"name="A" parentEntity="P" codeGenerationType="class""#,
        );
    fs::write(file, text).unwrap();
    source
}

#[test]
fn code_imports_what_it_names() {
    let swift = family("family_swift", "Swift");
    let code: BTreeMap<_, _> = generate(&swift, "App", true).unwrap().into_iter().collect();
    let own = &code["A+CoreDataProperties.swift"];
    assert!(own.contains("CoreData\nimport Other\n"), "{own}");
    let parent = &code["P+CoreDataProperties.swift"];
    assert!(parent.contains("CoreData\nimport Deep\n"), "{parent}");
    assert!(parent.contains("extension P : Identifiable {"), "{parent}");
    let old: BTreeMap<_, _> = generate(&swift, "App", false)
        .unwrap()
        .into_iter()
        .collect();
    assert!(!old["P+CoreDataProperties.swift"].contains("Identifiable"));
    fs::remove_dir_all(swift.parent().unwrap()).unwrap();

    let objective_c = family("family_objective_c", "Objective-C");
    let code = generate(&objective_c, "App", true).unwrap();
    let code: BTreeMap<_, _> = code.into_iter().collect();
    let header = &code["A+CoreDataClass.h"];
    // The class of the parent is in the project.
    assert!(header.contains("#import \"P.h\"\n"), "{header}");
    assert!(header.contains("@class B;\n"), "{header}");
    fs::remove_dir_all(objective_c.parent().unwrap()).unwrap();
}

#[test]
fn warnings_are_the_ones_that_the_build_asks_for() {
    let contents = r#"<relationship name="other" destinationEntity="A" deletionRule="No Action"/>"#;
    let source = model("warnings", contents);
    let warnings = |quiet| {
        let warnings = check(&source, "App", quiet).unwrap();
        let folder = format!("{}/Model.xcdatamodel:A.other: warning: ", source.display());
        let warnings = warnings.iter().map(|it| it.strip_prefix(&folder).unwrap());
        warnings.map(String::from).collect::<Vec<_>>()
    };
    let (inverse, rule) = (
        "A.other should have an inverse",
        "Setting the No Action Delete Rule on A.other may result in relationships to deleted objects",
    );
    assert_eq!(warnings(Quiet::default()), [rule, inverse]);
    let without_inverse = Quiet {
        inverse_relationships: true,
        ..Quiet::default()
    };
    assert_eq!(warnings(without_inverse), [rule]);
    let without_rules = Quiet {
        delete_rules: true,
        ..Quiet::default()
    };
    assert_eq!(warnings(without_rules), [inverse]);
    let none = Quiet {
        all: true,
        ..Quiet::default()
    };
    assert_eq!(warnings(none), [""; 0]);
    fs::remove_dir_all(source.parent().unwrap()).unwrap();
}

/// A model with these versions. The entity of each has an attribute with the name of the version.
fn versions(name: &str, versions: &[&str]) -> PathBuf {
    let source = model(name, "");
    let first = source.join("Model.xcdatamodel");
    let text = fs::read_to_string(first.join("contents")).unwrap();
    fs::remove_dir_all(first).unwrap();
    for version in versions {
        let folder = source.join(format!("{version}.xcdatamodel"));
        fs::create_dir_all(&folder).unwrap();
        let name = format!(r#"name="{version}""#);
        let text = text
            .replace(r#"name="x""#, &name)
            .replace("<entity ", r#"<entity codeGenerationType="class" "#);
        fs::write(folder.join("contents"), text).unwrap();
    }
    source
}

/// The version whose code the build gets.
fn current(source: &Path) -> String {
    let code = generate(source, "App", true).unwrap();
    let (_, code) = code.iter().find(|it| it.0.contains("Properties")).unwrap();
    let (_, name) = code.split_once("public var ").unwrap();
    name.split_once(':').unwrap().0.to_string()
}

#[test]
fn the_current_version_is_the_one_that_xcode_takes() {
    let source = versions("current", &["B", "a10", "a9"]);
    let list = source.join(".xccurrentversion");
    let warnings_with = |name: &str| {
        let text = format!("{{ _XCCurrentVersionName = \"{name}\"; }}");
        fs::write(&list, text).unwrap();
        check(&source, "App", Quiet::default()).unwrap()
    };
    assert_eq!(warnings_with("a9.xcdatamodel"), [""; 0]);
    assert_eq!(current(&source), "a9");
    // Files on a Mac are found by a name in other letters.
    assert_eq!(warnings_with("A9.XCDATAMODEL"), [""; 0]);
    assert_eq!(current(&source), "a9");
    // Without one that is there, it is the last one, and a warning says so.
    let warnings = warnings_with("C.xcdatamodel");
    assert!(warnings[0].contains("there is no version C.xcdatamodel"));
    assert_eq!(current(&source), "B");
    fs::remove_dir_all(source.parent().unwrap()).unwrap();

    // A sign and a space come before a dot, which is in the name of the folder.
    let source = versions("spaces", &["App", "App 2"]);
    assert_eq!(current(&source), "App");
    fs::remove_dir_all(source.parent().unwrap()).unwrap();

    let source = versions("unnamed", &["a10", "A9"]);
    let warnings = check(&source, "App", Quiet::default()).unwrap();
    assert!(warnings[0].ends_with("Missing current version declaration"));
    assert_eq!(current(&source), "a10");
    fs::remove_dir_all(source.parent().unwrap()).unwrap();
}

#[test]
fn a_model_needs_a_version() {
    let source = versions("empty", &[]);
    let error = check(&source, "App", Quiet::default()).unwrap_err();
    assert!(error.to_string().ends_with("the model has no version"));
    fs::remove_dir_all(source.parent().unwrap()).unwrap();
}

/// Core Data does not load a `.mom` whose name has an accent in the same character as its letter.
#[test]
fn accents_in_names_of_versions_are_characters_of_their_own() {
    let source = versions("accents", &["Mod\u{e8}le"]);
    let list = "{ _XCCurrentVersionName = \"Mode\u{300}le.xcdatamodel\"; }";
    fs::write(source.join(".xccurrentversion"), list).unwrap();
    assert_eq!(check(&source, "App", Quiet::default()).unwrap(), [""; 0]);
    let output = source.with_file_name("Model.momd");
    compile(&source, &output, "App", Quiet::default()).unwrap();
    let names: Vec<String> = files(&output).into_keys().collect();
    assert_eq!(names, ["Mode\u{300}le.mom", "VersionInfo.plist"]);
    fs::remove_dir_all(source.parent().unwrap()).unwrap();
}

/// A version that is not in the project any more must not stay in the app.
#[test]
fn an_older_result_goes_away() {
    let source = model("older", "");
    let output = source.with_file_name("Other.momd");
    fs::create_dir_all(&output).unwrap();
    fs::write(output.join("Gone.mom"), "").unwrap();
    compile(&source, &output, "App", Quiet::default()).unwrap();
    let names: Vec<String> = files(&output).into_keys().collect();
    assert_eq!(names, ["Model.mom", "VersionInfo.plist"]);
    fs::remove_dir_all(source.parent().unwrap()).unwrap();
}

fn shop() -> String {
    let file = fixture("CoreData/MappingModels/Shop.xcmappingmodel/xcmapping.xml");
    fs::read_to_string(file).unwrap()
}

/// `scripts/make-mapping-models.py` makes the mapping model and records what Xcode makes of it.
#[test]
fn a_mapping_model_has_the_objects_that_xcode_writes() {
    let ours = objects(&mapping::compile(&shop()).unwrap());
    let theirs = fixture("CoreData/MappingModels/Shop.cdm");
    let theirs = objects(&fs::read(theirs).unwrap());
    for way in ours.keys().chain(theirs.keys()) {
        assert_eq!(ours.get(way), theirs.get(way), "{way}");
    }
}

#[test]
fn what_a_mapping_model_cannot_say_is_refused_by_name() {
    let text = shop();
    let name = |name: &str| format!(r#"name="name" type="string">{name}<"#);
    let path = "$source.customer";
    for (from, to, message) in [
        (
            name("fullName"),
            name("nothing"),
            "People: nothing: the new entity has no such property",
        ),
        (
            name("coupons"),
            name("birthday"),
            "People: birthday: the property is of another kind in the new entity",
        ),
        (
            ">CustomerToAddress<".to_string(),
            ">Nowhere<".to_string(),
            "OrderToOrder: address: there is no mapping with the name Nowhere",
        ),
        (
            path.to_string(),
            format!("{path}.@count + 1"),
            "OrderToOrder: address: the path $source.customer.@count + 1 is not supported",
        ),
        (
            path.to_string(),
            "$source.first".to_string(),
            "OrderToOrder: address: the path $source.first is not supported",
        ),
        (
            r#""destinationname" type="string">Customer<"#.to_string(),
            r#""destinationname" type="string">Coupon<"#.to_string(),
            "People: birthday: the new entity has no such property",
        ),
        (
            r#""sourcename" type="string">Draft<"#.to_string(),
            r#""name" type="string">People<"#.to_string(),
            "two mappings have the name People",
        ),
        (
            "mappingtypename".to_string(),
            "new".to_string(),
            "the setting new of a XDDEVENTITYMAPPING is not supported",
        ),
        (
            "XDDEVATTRIBUTEMAPPING".to_string(),
            "NEW".to_string(),
            "an object of the type NEW is not supported",
        ),
        (
            "sourcemodeldata".to_string(),
            "sourcemodelpath".to_string(),
            "the document has no sourcemodeldata",
        ),
    ] {
        let changed = text.replace(&from, &to);
        assert_ne!(changed, text, "{from}");
        assert_eq!(mapping::compile(&changed).unwrap_err(), message);
    }
}

/// The mapping of the orders is the first one that looks for the products.
#[test]
fn a_relationship_needs_one_mapping_for_its_objects() {
    let text = shop();
    let field = |side: &str, name: &str| format!(r#""{side}name" type="string">{name}<"#);
    let error = |changes: &[(String, String)]| {
        let change = |text: String, (from, to): &(String, String)| text.replace(from, to);
        mapping::compile(&changes.iter().fold(text.clone(), change)).unwrap_err()
    };
    let to_product = (
        field("destination", "Setting"),
        field("destination", "Product"),
    );
    let from_shelf = (field("source", "Product"), field("source", "Shelf"));
    let to_setting = (
        field("destination", "Product"),
        field("destination", "Setting"),
    );
    assert_eq!(
        error(&[to_setting]),
        "OrderToOrder: products: no mapping makes a Product"
    );
    assert_eq!(
        error(&[to_product.clone(), from_shelf]),
        "OrderToOrder: products: several mappings make a Product, so choose one of them in Xcode"
    );
    // The one from the products is the right one.
    assert_eq!(
        error(&[to_product]),
        "SettingToProduct: key: the new entity has no such property"
    );
}

/// The two versions of the data model in a mapping model.
fn embedded(text: &str) -> [&str; 2] {
    ["source", "destination"].map(|side| {
        let start = format!(r#"<attribute name="{side}modeldata" type="binary">"#);
        let (_, rest) = text.split_once(&start).unwrap();
        rest.split_once('<').unwrap().0
    })
}

/// Xcode reads its own path as text, in which `first` is not a name.
#[test]
fn a_relationship_with_the_name_of_a_word_is_refused() {
    let shop = shop();
    let mut text = shop.replace(">notes<", ">first<");
    for model in embedded(&shop) {
        let mut data = decode_base64(model).unwrap();
        while let Some(at) = data.windows(5).position(|it| it == b"notes") {
            data[at..at + 5].copy_from_slice(b"first");
        }
        text = text.replace(model, &crate::sign::base64(&data));
    }
    assert_eq!(
        mapping::compile(&text).unwrap_err(),
        "LabelToLabel: first: the path $source.first is not supported"
    );
}

#[test]
fn an_embedded_entity_is_not_its_own_ancestor() {
    let shop = shop();
    let data = decode_base64(embedded(&shop)[0]).unwrap();
    let mut archive = parse_any(&data).unwrap();
    let Plist::Dict(fields) = &mut archive else {
        panic!("no archive");
    };
    let mut fields = fields.entries_mut().iter_mut();
    let objects = fields.find(|(key, _)| key == "$objects");
    let Some((_, Plist::Array(objects))) = objects else {
        panic!("no objects");
    };
    for object in objects {
        if let Plist::Dict(link) = object
            && let Some(child) = link.get("_specific").cloned()
        {
            link.insert("_general", child);
        }
    }
    let data = bplist::write(&archive).unwrap();
    let error = Embedded::read(&data).unwrap().model().err().unwrap();
    assert!(error.ends_with("is its own ancestor"), "{error}");
}
