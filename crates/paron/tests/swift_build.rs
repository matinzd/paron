//! Build the example apps with both engines, and compare the apps.
//!
//! This needs Swift Build and the SDK of the simulator, which is not free to share. Without them
//! the tests say so and pass. `docs/SWIFT_BUILD.md` says how to run them.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use paron::formats::plist::{Plist, parse_any};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn is_ready() -> bool {
    let ready = paron::swift_build::find().is_ok()
        && paron::ios::IosSdk::discover_simulator(None).is_some();
    if !ready {
        eprintln!("skipping: no Swift Build, or no SDK of the simulator");
    }
    ready
}

fn build(project: &Path, name: &str, engine: &str, out: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_paron"))
        .args(["xcodebuild", "build", "-quiet", "-sdk", "iphonesimulator"])
        .args(["-configuration", "Debug", "-target", name])
        .args(["--engine", engine, "-project"])
        .arg(project.join(format!("{name}.xcodeproj")))
        .arg("-derivedDataPath")
        .arg(out)
        .output()
        .unwrap()
}

fn files(folder: &Path, start: &Path, all: &mut BTreeSet<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, start, all);
        } else {
            all.insert(path.strip_prefix(start).unwrap().to_path_buf());
        }
    }
}

/// The files of the app. Only the engine of `paron` signs, so far.
fn files_of(app: &Path) -> BTreeSet<PathBuf> {
    let mut all = BTreeSet::new();
    files(app, app, &mut all);
    all.retain(|file| !file.ends_with("_CodeSignature/CodeResources"));
    all
}

/// The order of the keys has no meaning.
fn sort(value: &mut Plist) {
    match value {
        Plist::Dict(dict) => {
            dict.entries_mut().sort_by(|one, two| one.0.cmp(&two.0));
            dict.entries_mut().iter_mut().for_each(|(_, it)| sort(it));
        }
        Plist::Array(all) => all.iter_mut().for_each(sort),
        _ => {}
    }
}

fn info(app: &Path) -> Plist {
    let data = std::fs::read(app.join("Info.plist")).unwrap();
    let mut info = parse_any(&data).unwrap();
    sort(&mut info);
    let Plist::Dict(dict) = &mut info else {
        panic!("no dictionary");
    };
    // Xcode does the same as Swift Build here. The engine of `paron` also names the icons of an
    // iPad for an app that is not for it, and an empty launch screen in place of a missing one.
    let other = [
        "CFBundleIcons~ipad",
        "UILaunchScreen",
        "UILaunchStoryboardName",
    ];
    dict.entries_mut()
        .retain(|(key, _)| !other.contains(&key.as_str()));
    info
}

#[test]
fn both_engines_make_the_same_app() {
    if !is_ready() {
        return;
    }
    let out = std::env::temp_dir().join("paron_both_engines");
    for name in [
        "HelloAssets",
        "HelloFrameworks",
        "HelloIOSObjC",
        "HelloRealistic",
        "HelloStoryboard",
        "HelloSwiftUI",
        "HelloiOS",
    ] {
        let _ = std::fs::remove_dir_all(&out);
        for engine in ["paron", "swift-build"] {
            let output = build(&fixtures().join(name), name, engine, &out.join(engine));
            assert!(output.status.success(), "{name}, {engine}: {output:?}");
        }
        let app = format!("{name}.app");
        let own = out.join("paron").join(name).join(&app);
        let new = out
            .join("swift-build/Build/Products/Debug-iphonesimulator")
            .join(&app);
        assert_eq!(files_of(&own), files_of(&new), "{name}");
        assert_eq!(info(&own), info(&new), "{name}");
    }
    std::fs::remove_dir_all(&out).unwrap();
}

#[test]
fn an_error_looks_like_the_one_of_xcodebuild() {
    if !is_ready() {
        return;
    }
    let out = std::env::temp_dir().join("paron_engine_error");
    let _ = std::fs::remove_dir_all(&out);
    let project = out.join("HelloIOSObjC");
    let original = fixtures().join("HelloIOSObjC");
    let mut all = BTreeSet::new();
    files(&original, &original, &mut all);
    for file in all.iter().filter(|it| !it.starts_with(".build")) {
        let copy = project.join(file);
        std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
        std::fs::copy(original.join(file), copy).unwrap();
    }
    let source = project.join("Sources/main.m");
    let mut code = std::fs::read_to_string(&source).unwrap();
    let line = code.lines().count() + 1;
    code += "int broken(void) { return missing; }\n";
    std::fs::write(&source, code).unwrap();

    let output = build(&project, "HelloIOSObjC", "swift-build", &out.join("made"));
    assert_eq!(output.status.code(), Some(65));
    let text = String::from_utf8(output.stdout).unwrap();
    let source = source.display();
    let expected = format!("{source}:{line}:27: error: use of undeclared identifier 'missing'\n");
    assert!(text.contains(&expected), "{text}");
    let errors = String::from_utf8(output.stderr).unwrap();
    assert_eq!(errors, "** BUILD FAILED **\n\n");
    std::fs::remove_dir_all(&out).unwrap();
}
