//! The models of `fixtures/CoreData` against what the `momc` of Xcode 27.2 makes of them, which is in
//! `fixtures/CoreData/xcode`. The comments in the code leave out who made it and when.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::{Quiet, check, compile, generate};
use crate::formats::keyed_archive;
use crate::formats::plist::{Plist, parse_any};
use crate::test_fixtures::fixture;

const MODELS: [&str; 5] = ["Values", "Entities", "Swift", "ObjectiveC", "Rare"];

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
        let ours = generate(&source, "App").unwrap();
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
            r#"<attribute name="y" attributeType="String" optional="maybe"/>"#,
            "A.y: optional is not YES or NO: maybe",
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
    let code = generate(source, "App").unwrap();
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
    // Without one that is there, it is the last one, and a warning says so.
    let warnings = warnings_with("C.xcdatamodel");
    assert!(warnings[0].contains("there is no version C.xcdatamodel"));
    assert_eq!(current(&source), "B");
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
