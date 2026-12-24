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
    // As `paron` itself looks for it: this program is in another folder.
    let paron = Path::new(env!("CARGO_BIN_EXE_paron")).parent().unwrap();
    let chosen = std::env::var_os("PARON_SWIFT_BUILD").filter(|it| !it.is_empty());
    let folder = chosen.map_or_else(|| paron.join("../lib/paron/swift-build"), PathBuf::from);
    let ready =
        folder.join("swbuild").is_file() && paron::ios::IosSdk::discover_simulator(None).is_some();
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

fn files_of(app: &Path) -> BTreeSet<PathBuf> {
    let mut all = BTreeSet::new();
    files(app, app, &mut all);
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

fn copy_example(name: &str, project: &Path) {
    let original = fixtures().join(name);
    let mut all = BTreeSet::new();
    files(&original, &original, &mut all);
    for file in all.iter().filter(|it| !it.starts_with(".build")) {
        let copy = project.join(file);
        std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
        std::fs::copy(original.join(file), copy).unwrap();
    }
}

#[test]
fn an_error_looks_like_the_one_of_xcodebuild() {
    if !is_ready() {
        return;
    }
    let out = std::env::temp_dir().join("paron_engine_error");
    let _ = std::fs::remove_dir_all(&out);
    let project = out.join("HelloIOSObjC");
    copy_example("HelloIOSObjC", &project);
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

/// Nothing names the engine here.
#[test]
fn a_workspace_builds_the_projects_of_its_scheme() {
    if !is_ready() {
        return;
    }
    let folder = std::env::temp_dir().join("paron_engine_workspace");
    let _ = std::fs::remove_dir_all(&folder);
    copy_example("SwiftBuild/TwoProjects", &folder);
    let run = |arguments: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_paron"))
            .args(["xcodebuild", "-sdk", "iphonesimulator"])
            .args(["-scheme", "TwoProjects", "-workspace"])
            .arg(folder.join("TwoProjects.xcworkspace"))
            .args(arguments)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    run(&["build", "-quiet"]);
    let products = folder.join(".build/Build/Products/Debug-iphonesimulator");
    let app = products.join("TwoProjects.app");
    assert!(app.join("Frameworks/Words.framework/Words").is_file());
    let settings = run(&["-showBuildSettings"]);
    let line = format!("        TARGET_BUILD_DIR = {}\n", products.display());
    assert!(settings.contains(&line), "{settings}");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// The way to build an app with a screen that paron does not compile.
#[test]
fn a_storyboard_that_a_mac_compiled_is_in_the_app() {
    if !is_ready() {
        return;
    }
    let folder = std::env::temp_dir().join("paron_engine_compiled");
    let _ = std::fs::remove_dir_all(&folder);
    let project = folder.join("HelloStoryboard");
    copy_example("HelloStoryboard", &project);
    let screens = project.join("App/Base.lproj");
    let source = std::fs::read_to_string(screens.join("Main.storyboard")).unwrap();
    let source = source.replace("<objects>", "<objects><unknownView id=\"no-pa-ro\"/>");
    std::fs::write(screens.join("Main.storyboard"), source).unwrap();
    let refused = folder.join("refused");
    let refused = build(&project, "HelloStoryboard", "swift-build", &refused);
    assert_eq!(refused.status.code(), Some(65));

    std::fs::create_dir(screens.join("Main.storyboardc")).unwrap();
    std::fs::write(screens.join("Main.storyboardc/Info.plist"), "from a Mac").unwrap();
    let made = folder.join("made");
    let output = build(&project, "HelloStoryboard", "swift-build", &made);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{errors}");
    let line = "warning: support for storyboards and xibs is experimental";
    assert_eq!(errors.matches(line).count(), 1, "{errors}");
    let app = made.join("Build/Products/Debug-iphonesimulator/HelloStoryboard.app");
    let shipped = app.join("Base.lproj/Main.storyboardc/Info.plist");
    assert_eq!(std::fs::read_to_string(shipped).unwrap(), "from a Mac");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// In about one of 300 builds on Linux, Swift Build crashes while it waits for a tool.
#[cfg(unix)]
#[test]
fn a_crash_of_swift_build_starts_it_once_more() {
    use std::os::unix::fs::PermissionsExt;

    if !is_ready() {
        return;
    }
    let folder = std::env::temp_dir().join("paron_engine_crash");
    let _ = std::fs::remove_dir_all(&folder);
    let engine = folder.join("engine");
    std::fs::create_dir_all(&engine).unwrap();
    let script = r#"#!/bin/sh
echo "error: failed to close session: The Xcode build system has crashed. Build again to continue."
echo run >> "$(dirname "$0")/runs"
exit 1
"#;
    let program = engine.join("swbuild");
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, PermissionsExt::from_mode(0o755)).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_paron"))
        .args(["xcodebuild", "build", "-sdk", "iphonesimulator"])
        .arg("-project")
        .arg(fixtures().join("HelloiOS/HelloiOS.xcodeproj"))
        .args(["-target", "HelloiOS", "-derivedDataPath"])
        .arg(folder.join("made"))
        .env("PARON_SWIFT_BUILD", &engine)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(65));
    let errors = String::from_utf8(output.stderr).unwrap();
    assert!(errors.contains("paron starts it once more"), "{errors}");
    assert!(
        errors.contains("error: Swift Build crashed again\n"),
        "{errors}"
    );
    let runs = std::fs::read_to_string(engine.join("runs")).unwrap();
    assert_eq!(runs.lines().count(), 2);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_missing_compiler_has_a_name() {
    if !is_ready() {
        return;
    }
    let out = std::env::temp_dir().join("paron_engine_missing");
    let _ = std::fs::remove_dir_all(&out);
    let project = out.join("HelloSwiftUI");
    copy_example("HelloSwiftUI", &project);
    std::fs::write(project.join("HelloSwiftUI/Sleep.mlmodel"), "").unwrap();
    let output = build(&project, "HelloSwiftUI", "swift-build", &out.join("made"));
    assert_eq!(output.status.code(), Some(65));
    let errors = String::from_utf8(output.stderr).unwrap();
    let line =
        "Sleep.mlmodel needs `coremlc`, which produces a .mlmodelc (in target 'HelloSwiftUI')";
    assert!(errors.contains(line), "{errors}");
    std::fs::remove_dir_all(&out).unwrap();
}

fn openssl(folder: &Path, args: &[&str]) {
    let output = Command::new("openssl")
        .args(args)
        .current_dir(folder)
        .output()
        .unwrap();
    assert!(output.status.success(), "{args:?}: {output:?}");
}

/// Make a certificate and a profile that only this test trusts, and return their options, for a
/// command that starts in `folder`.
fn identity(folder: &Path) -> [&'static str; 4] {
    std::fs::create_dir_all(folder).unwrap();
    let subject = "/CN=Apple Development: Test Person (ABC)/OU=TEAM123456/O=Test";
    openssl(
        folder,
        &[
            &[
                "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "9",
            ][..],
            &["-keyout", "key.pem", "-out", "cert.pem", "-subj", subject],
        ]
        .concat(),
    );
    let pair = ["-inkey", "key.pem"];
    openssl(
        folder,
        &[
            &["pkcs12", "-export", "-in", "cert.pem", "-out", "me.p12"][..],
            &["-passout", "pass:the password"],
            &pair,
        ]
        .concat(),
    );
    let profile = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>Name</key><string>Test</string>
<key>ExpirationDate</key><date>2099-01-01T00:00:00Z</date>
<key>Entitlements</key><dict>
<key>application-identifier</key><string>TEAM123456.*</string>
<key>com.apple.developer.team-identifier</key><string>TEAM123456</string>
<key>get-task-allow</key><true/>
<key>keychain-access-groups</key><array><string>TEAM123456.*</string></array>
</dict></dict></plist>"#;
    std::fs::write(folder.join("profile.plist"), profile).unwrap();
    openssl(
        folder,
        &[
            &["cms", "-sign", "-in", "profile.plist", "-binary"][..],
            &["-signer", "cert.pem", "-nodetach", "-outform", "DER"],
            &["-out", "me.mobileprovision"],
            &pair,
        ]
        .concat(),
    );
    [
        "--identity",
        "me.p12:the password",
        "--profile",
        "me.mobileprovision",
    ]
}

/// The entitlements in the signature of a program, as lines of keys and values.
fn entitlements(program: &Path) -> String {
    let xml = paron::sign::entitlements_of(&std::fs::read(program).unwrap()).unwrap();
    let mut all = parse_any(&xml).unwrap();
    sort(&mut all);
    let Plist::Dict(all) = all else {
        panic!("no dictionary");
    };
    let line = |(key, value): &(String, Plist)| match value {
        Plist::Array(items) => {
            let items = items.iter().map(|it| it.as_str_value().unwrap());
            format!("{key} = [{}]\n", items.collect::<Vec<_>>().join(", "))
        }
        Plist::Bool(value) => format!("{key} = {value}\n"),
        other => format!("{key} = {}\n", other.as_str_value().unwrap()),
    };
    all.entries().iter().map(line).collect()
}

#[test]
fn an_archive_has_an_extension_with_its_own_entitlements() {
    if !is_ready() || paron::ios::IosSdk::discover(None).is_none() {
        return;
    }
    let out = std::env::temp_dir().join("paron_engine_archive");
    let _ = std::fs::remove_dir_all(&out);
    let folder = out.join("identity");
    let options = identity(&folder);
    let output = Command::new(env!("CARGO_BIN_EXE_paron"))
        .args(["xcodebuild", "archive", "--engine", "swift-build"])
        .args(["-scheme", "HelloExtension", "-project"])
        .arg(fixtures().join("HelloExtension/HelloExtension.xcodeproj"))
        .args(["-destination", "generic/platform=iOS"])
        .args(options)
        .arg("-derivedDataPath")
        .arg(out.join("made"))
        .arg("-archivePath")
        .arg(out.join("App.xcarchive"))
        .arg("--ipa")
        .arg(out.join("App.ipa"))
        .current_dir(&folder)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let errors = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(output.status.success(), "{text}\n{errors}");
    // The profile does not have the group that the extension shares.
    let warning = "does not have the entitlement com.apple.security.application-groups";
    assert!(text.contains(warning) || errors.contains(warning), "{text}");

    let app = out.join("App.xcarchive/Products/Applications/HelloExtension.app");
    let Plist::Dict(info) = info(&app) else {
        panic!("no dictionary");
    };
    let team = info.get("Team").and_then(Plist::as_str_value);
    assert_eq!(team, Some("TEAM123456."));
    let identifier = "TEAM123456.com.example.hello-extension";
    assert_eq!(
        entitlements(&app.join("HelloExtension")),
        format!(
            "application-identifier = {identifier}\n\
             com.apple.developer.team-identifier = TEAM123456\n\
             get-task-allow = true\n\
             keychain-access-groups = [TEAM123456.com.example.shared]\n"
        )
    );
    assert_eq!(
        entitlements(&app.join("PlugIns/Share.appex/Share")),
        format!(
            "application-identifier = {identifier}.share\n\
             com.apple.developer.team-identifier = TEAM123456\n\
             com.apple.security.application-groups = [group.com.example.hello-extension]\n\
             get-task-allow = true\n\
             keychain-access-groups = [{identifier}.share]\n"
        )
    );
    for symbols in ["HelloExtension.app.dSYM", "Share.appex.dSYM"] {
        assert!(out.join("App.xcarchive/dSYMs").join(symbols).is_dir());
    }
    assert!(out.join("App.ipa").is_file());

    // No file of the build has the password, and it is not in the messages.
    assert!(!text.contains("the password") && !errors.contains("the password"));
    let mut made = BTreeSet::new();
    files(&out.join("made"), &out.join("made"), &mut made);
    for file in made {
        let data = std::fs::read(out.join("made").join(&file)).unwrap_or_default();
        let found = data.windows(12).any(|it| it == b"the password");
        assert!(!found, "{}", file.display());
    }
    std::fs::remove_dir_all(&out).unwrap();
}

#[test]
fn a_test_bundle_is_built_on_linux_and_runs_on_a_mac() {
    let sdk = paron::ios::IosSdk::discover_simulator(None);
    let libraries = sdk.map(|it| it.root.join("../../Library/Frameworks/XCTest.framework"));
    if !is_ready() || !libraries.is_some_and(|it| it.is_dir()) {
        eprintln!("skipping: no XCTest beside the SDK");
        return;
    }
    let project = std::env::temp_dir().join("paron_engine_tests");
    let _ = std::fs::remove_dir_all(&project);
    copy_example("HelloTests", &project);
    // The bundle has the name of the product, and not of the target.
    let file = project.join("HelloTests.xcodeproj/project.pbxproj");
    let text = std::fs::read_to_string(&file).unwrap();
    let text = text.replace(
        "PRODUCT_NAME = HelloTests;",
        "PRODUCT_NAME = Other; \"PRODUCT_NAME[sdk=iphonesimulator*]\" = Specs;",
    );
    std::fs::write(&file, text).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_paron"))
        .args(["test", "--target", "HelloTests"])
        .arg("--project")
        .arg(project.join("HelloTests.xcodeproj"))
        .output()
        .unwrap();
    let products = project.join(".build/Build/Products/Debug-iphonesimulator");
    assert!(products.join("Specs.xctest/Specs").is_file(), "{output:?}");
    // One of the tests fails, to show that a failure is reported.
    assert_eq!(output.status.code(), Some(1));
    let (text, errors) = (&output.stdout, &output.stderr);
    let (text, errors) = (
        String::from_utf8_lossy(text),
        String::from_utf8_lossy(errors),
    );
    if cfg!(target_os = "macos") {
        assert!(text.contains("3 test(s) executed, 1 failed."), "{output:?}");
    } else {
        assert!(errors.contains("which needs a Mac"), "{output:?}");
    }
    std::fs::remove_dir_all(&project).unwrap();
}

/// The simulator reads the entitlements from a section of the program, and not from the signature.
#[test]
fn the_simulator_gets_the_entitlements_in_the_program() {
    if !is_ready() {
        return;
    }
    let out = std::env::temp_dir().join("paron_engine_simulated");
    let _ = std::fs::remove_dir_all(&out);
    let output = Command::new(env!("CARGO_BIN_EXE_paron"))
        .args(["xcodebuild", "build", "--engine", "swift-build"])
        .args(["-scheme", "HelloExtension", "-project"])
        .arg(fixtures().join("HelloExtension/HelloExtension.xcodeproj"))
        .args(["-destination", "generic/platform=iOS Simulator"])
        .args(["--team", "TEAM123456", "-derivedDataPath"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let app = out.join("Build/Products/Debug-iphonesimulator/HelloExtension.app");
    for (program, group) in [
        ("HelloExtension", "com.example.shared"),
        (
            "PlugIns/Share.appex/Share",
            "com.example.hello-extension.share",
        ),
    ] {
        // Also the extension, which was signed before the app took a copy of it.
        assert_eq!(entitlements(&app.join(program)), "");
        let program = std::fs::read(app.join(program)).unwrap();
        let program = String::from_utf8_lossy(&program);
        assert!(program.contains(&format!("<string>TEAM123456.{group}</string>")));
    }
    std::fs::remove_dir_all(&out).unwrap();
}
