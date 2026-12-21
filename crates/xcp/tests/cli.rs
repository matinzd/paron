//! The binary end to end: what a user types and what comes back.
//!
//! `main.rs` holds the argument parsing, and nothing else exercises it — a flag
//! that is silently ignored, or a subcommand that exits 0 after doing nothing,
//! would only be noticed by hand.

use std::path::{Path, PathBuf};
use std::process::Command;

fn binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_xcp"))
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

#[test]
fn help_lists_the_commands_and_succeeds() {
    let output = Command::new(binary()).arg("--help").output().expect("runs");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    for expected in ["--project", "--target", "--sdk", "--compile-db"] {
        assert!(text.contains(expected), "help omits {expected}: {text}");
    }
}

/// Run the binary, and return its exit code, standard output and standard error.
fn xcp(arguments: &[&str]) -> (Option<i32>, String, String) {
    let output = Command::new(binary())
        .args(arguments)
        .output()
        .expect("runs");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn an_argument_that_means_nothing_is_named_and_refused() {
    let project = fixtures().join("HelloCLI/HelloCLI.xcodeproj/project.pbxproj");
    let project = project.to_str().unwrap();
    for arguments in [
        vec!["--definitely-not-a-flag"],
        // After a project, where it used to replace the project's path.
        vec![project, "--definitely-not-a-flag"],
        // Before one, where it used to be forgotten.
        vec!["--definitely-not-a-flag", project],
        vec!["--dump", project, "second.xcodeproj"],
    ] {
        let (code, _, error) = xcp(&arguments);
        assert_eq!(code, Some(2), "{arguments:?}: {error}");
        assert!(error.contains("unexpected argument"), "got {error}");
    }
}

#[test]
fn a_flag_without_its_value_is_refused() {
    let project = fixtures().join("HelloCLI/HelloCLI.xcodeproj/project.pbxproj");
    let project = project.to_str().unwrap();
    for flag in [
        "--project",
        "--target",
        "--config",
        "--compile-db",
        "--triple",
        "--sdk",
        "--build-dir",
        "--swiftc",
        "--clang",
        "--objc-runtime",
        "--link-arg",
    ] {
        let (code, _, error) = xcp(&[project, flag]);
        assert_eq!(code, Some(2), "{flag}: {error}");
        assert!(
            error.contains(&format!("{flag} needs a value")),
            "got {error}"
        );
    }
    for arguments in [
        ["resources", "--target"],
        ["test", "--device"],
        ["test", "--sdk"],
    ] {
        let (code, _, error) = xcp(&arguments);
        assert_eq!(code, Some(2), "{arguments:?}: {error}");
        assert!(error.contains("needs a value"), "got {error}");
    }
}

#[test]
fn a_project_can_be_named_by_its_directory_or_its_document() {
    let directory = fixtures().join("HelloCLI/HelloCLI.xcodeproj");
    let document = directory.join("project.pbxproj");
    let (directory, document) = (directory.to_str().unwrap(), document.to_str().unwrap());
    let (code, expected, error) = xcp(&[document]);
    assert_eq!(code, Some(0), "{error}");
    assert!(expected.contains("target: HelloCLI"), "got {expected}");
    for arguments in [
        vec![directory],
        vec!["--project", directory],
        vec!["--project", document],
    ] {
        let (code, text, error) = xcp(&arguments);
        assert_eq!(code, Some(0), "{arguments:?}: {error}");
        assert_eq!(text, expected, "{arguments:?}");
    }
}

#[test]
fn run_builds_first() {
    // The compiler does not exist, so an attempt to build is what fails.
    let project = fixtures().join("HelloCLI/HelloCLI.xcodeproj");
    let out = std::env::temp_dir().join("xcp_cli_run");
    let (code, text, _) = xcp(&[
        project.to_str().unwrap(),
        "--run",
        "--triple",
        "arm64-apple-macosx14.0",
        "--clang",
        "/nonexistent/clang",
        "--swiftc",
        "/nonexistent/swiftc",
        "--build-dir",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, Some(1), "nothing was built: {text}");
}

#[test]
fn a_project_that_is_not_there_is_an_error_not_a_crash() {
    let output = Command::new(binary())
        .args([
            "xcodebuild",
            "-project",
            "/nonexistent/App.xcodeproj",
            "-target",
            "App",
            "-list",
        ])
        .output()
        .expect("runs");
    assert!(!output.status.success());
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.contains("xcodebuild: error"), "unhelpful: {text}");
}

#[test]
fn failures_exit_with_xcodebuild_s_codes() {
    // Measured with Xcode 27.2's `xcodebuild` and the same arguments.
    let project = fixtures().join("HelloCLI/HelloCLI.xcodeproj");
    let project = project.to_str().unwrap();
    let broken = std::env::temp_dir().join("xcp_cli_broken.xcodeproj");
    std::fs::create_dir_all(&broken).unwrap();
    std::fs::write(broken.join("project.pbxproj"), "{ garbage").unwrap();
    for (arguments, code) in [
        (vec!["-bogus"], 64),
        (vec!["-project"], 64),
        (vec!["-project", project, "-target"], 64),
        (vec!["-project", project, "-sdk", "nosuchsdk", "build"], 64),
        (vec!["-project", project, "bogusaction"], 65),
        (vec!["-project", project, "-target", "Nope", "build"], 65),
        (
            vec!["-project", project, "-target", "Nope", "-showBuildSettings"],
            65,
        ),
        (vec!["build"], 66),
        (vec!["-project", "/nonexistent.xcodeproj", "-list"], 66),
        (vec!["-project", broken.to_str().unwrap(), "-list"], 74),
    ] {
        let status = Command::new(binary())
            .arg("xcodebuild")
            .args(&arguments)
            .status()
            .expect("runs");
        assert_eq!(status.code(), Some(code), "{arguments:?}");
    }
}

#[test]
fn listing_a_fixture_names_its_targets() {
    let project = fixtures().join("HelloiOS/HelloiOS.xcodeproj");
    let output = Command::new(binary())
        .args(["xcodebuild", "-list", "-project", project.to_str().unwrap()])
        .output()
        .expect("runs");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "list failed: {text}");
    assert!(text.contains("HelloiOS"), "targets not listed: {text}");
}

#[test]
fn resources_reads_a_project_in_the_newer_format() {
    let dir = std::env::temp_dir().join("xcp_cli_xcproj/App.xcodeproj");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let source = fixtures().join("HelloIOSObjC/HelloIOSObjC.xcodeproj");
    let converted = Command::new(binary())
        .args(["project", "convert", "--project", source.to_str().unwrap()])
        .args(["--out", dir.join("project.xcproj").to_str().unwrap()])
        .status()
        .expect("runs");
    assert!(converted.success());
    let output = Command::new(binary())
        .args(["resources", "--project", dir.to_str().unwrap()])
        .args(["--target", "HelloIOSObjC"])
        .output()
        .expect("runs");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "resources failed: {text}");
    assert!(text.contains("greeting.txt"), "resource not listed: {text}");
}

#[test]
fn nib_dump_reads_the_compiled_fixture() {
    let nib = fixtures().join("StoryboardSample/compiled/UIViewController-VC-1.nib");
    let output = Command::new(binary())
        .args(["nib", "dump", "-in", nib.to_str().unwrap()])
        .output()
        .expect("runs");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "dump failed: {text}");
    assert!(
        text.contains("19 objects"),
        "the object count is missing: {text}"
    );
    assert!(
        text.contains("UIClassSwapper"),
        "classes are missing: {text}"
    );
}

#[test]
fn storyboard_compile_writes_a_catalogue() {
    let out = std::env::temp_dir().join("xcp_cli_storyboardc");
    let _ = std::fs::remove_dir_all(&out);
    let storyboard = fixtures().join("StoryboardSample/Main.storyboard");
    let output = Command::new(binary())
        .args([
            "storyboard",
            "compile",
            "-in",
            storyboard.to_str().unwrap(),
            "-out",
            out.to_str().unwrap(),
        ])
        .output()
        .expect("runs");
    assert!(
        output.status.success(),
        "compile failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut names: Vec<String> = std::fs::read_dir(&out)
        .expect("the catalogue exists")
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec![
            "Info.plist",
            "UIViewController-VC-1.nib",
            "VC-1-view-V-1.nib"
        ]
    );
}

#[test]
fn a_storyboard_with_an_unsupported_view_is_refused_by_name() {
    let dir = std::env::temp_dir().join("xcp_cli_unsupported");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let storyboard = dir.join("Main.storyboard");
    std::fs::write(
        &storyboard,
        r#"<document initialViewController="V-1"><scenes><scene><objects>
             <viewController id="V-1"><view id="WV-1"><subviews><datePicker id="D-1"/></subviews></view></viewController>
           </objects></scene></scenes></document>"#,
    )
    .unwrap();
    let output = Command::new(binary())
        .args([
            "storyboard",
            "compile",
            "-in",
            storyboard.to_str().unwrap(),
            "-out",
            dir.join("Out.storyboardc").to_str().unwrap(),
        ])
        .output()
        .expect("runs");
    assert!(
        !output.status.success(),
        "an unsupported view compiled anyway"
    );
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.contains("datePicker"), "the view is not named: {text}");
}

#[test]
fn resources_refuses_a_target_that_is_not_there() {
    let project = fixtures().join("HelloIOSObjC/HelloIOSObjC.xcodeproj");
    let (code, _, error) = xcp(&[
        "resources",
        "--project",
        project.to_str().unwrap(),
        "--target",
        "Nope",
    ]);
    assert_eq!(code, Some(1));
    assert!(error.contains("HelloIOSObjC"), "names no target: {error}");
}

#[test]
fn resources_reports_a_data_model_among_the_sources() {
    let dir = std::env::temp_dir().join("xcp_cli_model/App.xcodeproj");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("project.pbxproj"),
        r#"{ objects = {
            A1 = {isa = PBXProject; mainGroup = G1; targets = (T1); };
            G1 = {isa = PBXGroup; children = (V1); sourceTree = "<group>"; };
            V1 = {isa = XCVersionGroup; path = Model.xcdatamodeld; sourceTree = "<group>"; };
            B1 = {isa = PBXBuildFile; fileRef = V1; };
            P1 = {isa = PBXSourcesBuildPhase; files = (B1); };
            T1 = {isa = PBXNativeTarget; name = App; buildPhases = (P1); };
        }; rootObject = A1; }"#,
    )
    .unwrap();
    let arguments = [
        "resources",
        "--project",
        dir.to_str().unwrap(),
        "--target",
        "App",
    ];
    let (code, text, error) = xcp(&arguments);
    assert_eq!(code, Some(0), "{error}");
    assert!(text.contains("Model.xcdatamodeld"), "got {text}");
    assert!(text.contains("1 file(s) need a compiler"), "got {text}");
}

#[test]
fn a_fixture_s_localised_strings_are_where_its_project_says() {
    let project = fixtures().join("HelloDeps/HelloDeps.xcodeproj");
    let project = project.to_str().unwrap();
    let (code, text, error) = xcp(&["resources", "--project", project, "--target", "HelloDeps"]);
    assert_eq!(code, Some(0), "{error}");
    assert!(text.contains("en.lproj/Localizable.strings"), "got {text}");
    assert!(!text.contains("not on disk"), "got {text}");
}
