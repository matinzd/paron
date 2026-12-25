//! The binary end to end: what a user types and what comes back.
//!
//! `main.rs` holds the argument parsing, and nothing else exercises it — a flag
//! that is silently ignored, or a subcommand that exits 0 after doing nothing,
//! would only be noticed by hand.

use std::path::{Path, PathBuf};
use std::process::Command;

fn binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_paron"))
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
fn paron(arguments: &[&str]) -> (Option<i32>, String, String) {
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
        let (code, _, error) = paron(&arguments);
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
        let (code, _, error) = paron(&[project, flag]);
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
        let (code, _, error) = paron(&arguments);
        assert_eq!(code, Some(2), "{arguments:?}: {error}");
        assert!(error.contains("needs a value"), "got {error}");
    }
}

#[test]
fn a_project_can_be_named_by_its_directory_or_its_document() {
    let directory = fixtures().join("HelloCLI/HelloCLI.xcodeproj");
    let document = directory.join("project.pbxproj");
    let (directory, document) = (directory.to_str().unwrap(), document.to_str().unwrap());
    let (code, expected, error) = paron(&[document]);
    assert_eq!(code, Some(0), "{error}");
    assert!(expected.contains("target: HelloCLI"), "got {expected}");
    for arguments in [
        vec![directory],
        vec!["--project", directory],
        vec!["--project", document],
    ] {
        let (code, text, error) = paron(&arguments);
        assert_eq!(code, Some(0), "{arguments:?}: {error}");
        assert_eq!(text, expected, "{arguments:?}");
    }
}

#[test]
fn run_builds_first() {
    // The compiler does not exist, so an attempt to build is what fails.
    let project = fixtures().join("HelloCLI/HelloCLI.xcodeproj");
    let out = std::env::temp_dir().join("paron_cli_run");
    let (code, text, _) = paron(&[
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
    let broken = std::env::temp_dir().join("paron_cli_broken.xcodeproj");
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
fn a_workspace_has_the_schemes_of_its_projects() {
    // Measured with Xcode 27.2's `xcodebuild` and the same arguments.
    let folder = fixtures().join("SwiftBuild/TwoProjects/TwoProjects.xcworkspace");
    let folder = folder.to_str().unwrap();
    let run = |arguments: &[&str]| paron(&[&["xcodebuild", "-workspace"], arguments].concat());
    let (code, text, _) = run(&[folder, "-list"]);
    let list = "Information about workspace \"TwoProjects\":\n    Schemes:\n        \
                TwoProjects\n        Words\n\n";
    assert_eq!((code, text.as_str()), (Some(0), list));
    for (arguments, code, message) in [
        (
            [folder, "-scheme", "Nope"],
            65,
            "The workspace named \"TwoProjects\" does not contain a scheme named \"Nope\". The \
             \"-list\" option can be used to find the names of the schemes in the workspace.",
        ),
        (
            ["Nope.xcworkspace", "-scheme", "Nope"],
            66,
            "'Nope.xcworkspace' does not exist.",
        ),
    ] {
        let (status, _, error) = run(&arguments);
        assert_eq!(status, Some(code), "{error}");
        assert_eq!(error, format!("xcodebuild: error: {message}\n"));
    }
}

/// Without Swift Build, the old engine builds a project, but it can't build a workspace.
#[test]
fn a_workspace_needs_swift_build() {
    let folder = fixtures().join("SwiftBuild/TwoProjects/TwoProjects.xcworkspace");
    let output = Command::new(binary())
        .args(["xcodebuild", "build", "-scheme", "Words", "-workspace"])
        .arg(folder)
        .env("PARON_SWIFT_BUILD", "/nowhere")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(65));
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(
        error.contains("only Swift Build builds a workspace"),
        "{error}"
    );
    assert!(error.contains("/nowhere has no Swift Build"), "{error}");
}

#[test]
fn a_setting_of_the_command_line_is_stronger_than_the_project_s() {
    // Measured with Xcode 27.2 and the same arguments.
    let project = fixtures().join("HelloIOSObjC/HelloIOSObjC.xcodeproj");
    let (code, text, error) = paron(&[
        "xcodebuild",
        "-project",
        project.to_str().unwrap(),
        "-showBuildSettings",
        "PRODUCT_BUNDLE_IDENTIFIER=$(inherited).$(SUFFIX)",
        "SUFFIX=dev",
        "TARGET_NAME=Other",
    ]);
    assert_eq!(code, Some(0), "{error}");
    let command_line = "Build settings from command line:
    PRODUCT_BUNDLE_IDENTIFIER = $(inherited).$(SUFFIX)
    SUFFIX = dev
    TARGET_NAME = Other

Build settings for action build and target HelloIOSObjC:
";
    assert!(text.starts_with(command_line), "got {text}");
    for line in [
        "PRODUCT_BUNDLE_IDENTIFIER = com.example.hello-ios-objc.dev",
        "TARGET_NAME = Other",
    ] {
        assert!(
            text.contains(&format!("        {line}\n")),
            "no {line}: {text}"
        );
    }
}

#[test]
fn a_setting_of_the_command_line_is_for_each_target_of_the_build() {
    let dir = std::env::temp_dir().join(format!("paron_cli_settings_{}", std::process::id()));
    let project = dir.join("App.xcodeproj");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(dir.join("part.c"), "int part(void) { return ANSWER; }\n").unwrap();
    std::fs::write(
        dir.join("main.c"),
        "int part(void);\nint main(void) { return part() - ANSWER; }\n",
    )
    .unwrap();
    std::fs::write(
        project.join("project.pbxproj"),
        r#"{ objects = {
        A1 = {isa = PBXProject; mainGroup = G1; targets = (T1, T2); buildConfigurationList = L1; };
        G1 = {isa = PBXGroup; children = (F1, F2); sourceTree = "<group>"; };
        F1 = {isa = PBXFileReference; path = main.c; sourceTree = "<group>"; };
        F2 = {isa = PBXFileReference; path = part.c; sourceTree = "<group>"; };
        P2 = {isa = PBXFileReference; path = libPart.a; sourceTree = BUILT_PRODUCTS_DIR; };
        B1 = {isa = PBXBuildFile; fileRef = F1; };
        B2 = {isa = PBXBuildFile; fileRef = F2; };
        B3 = {isa = PBXBuildFile; fileRef = P2; };
        S1 = {isa = PBXSourcesBuildPhase; files = (B1); };
        S2 = {isa = PBXSourcesBuildPhase; files = (B2); };
        K1 = {isa = PBXFrameworksBuildPhase; files = (B3); };
        L1 = {isa = XCConfigurationList; buildConfigurations = (C1); };
        C1 = {isa = XCBuildConfiguration; name = Debug; buildSettings = { PRODUCT_NAME = "$(TARGET_NAME)"; }; };
        T1 = {isa = PBXNativeTarget; name = App; buildPhases = (S1, K1);
              buildConfigurationList = L1; productType = "com.apple.product-type.tool"; };
        T2 = {isa = PBXNativeTarget; name = Part; buildPhases = (S2); productReference = P2;
              buildConfigurationList = L1; productType = "com.apple.product-type.library.static"; };
    }; rootObject = A1; }"#,
    )
    .unwrap();
    let (code, text, error) = paron(&[
        "xcodebuild",
        "-project",
        project.to_str().unwrap(),
        "-target",
        "App",
        "build",
        "GCC_PREPROCESSOR_DEFINITIONS=ANSWER=42",
        "SYMROOT=/elsewhere",
    ]);
    assert_eq!(code, Some(0), "{text}{error}");
    assert!(
        error.contains("paron: warning: the setting SYMROOT=/elsewhere is not applied"),
        "got {error}"
    );
    // The same warning without a build, also when the SDK is not there.
    let project = project.to_str().unwrap();
    for sdk in [&[][..], &["-sdk", "iphoneos", "--sdk-root", "/nonexistent"]] {
        let list = ["-target", "App", "-showBuildSettings", "SYMROOT=/elsewhere"];
        let list = [&["xcodebuild", "-project", project][..], sdk, &list].concat();
        let (_, text, error) = paron(&list);
        assert!(
            error.contains("SYMROOT=/elsewhere is not applied"),
            "{error}"
        );
        let listed = text.split("Build Settings:").last().unwrap_or_default();
        assert!(!listed.contains("SYMROOT = /elsewhere"), "got {listed}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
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
    // What Xcode 27.2 prints.
    assert_eq!(
        text,
        "Information about project \"HelloiOS\":
    Targets:
        HelloiOS

    Build Configurations:
        Debug
        Release

    If no build configuration is specified and -scheme is not passed then \"Debug\" is used.

    Schemes:
        HelloiOS

"
    );
}

#[test]
fn resources_reads_a_project_in_the_newer_format() {
    let dir = std::env::temp_dir().join("paron_cli_xcproj/App.xcodeproj");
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
    let out = std::env::temp_dir().join("paron_cli_storyboardc");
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
    let dir = std::env::temp_dir().join("paron_cli_unsupported");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let storyboard = dir.join("Main.storyboard");
    std::fs::write(
        &storyboard,
        r#"<document initialViewController="V-1"><scenes><scene><objects>
             <viewController id="V-1"><view key="view" id="WV-1"><subviews><datePicker id="D-1"/></subviews></view></viewController>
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
    let (code, _, error) = paron(&[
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
    let dir = std::env::temp_dir().join("paron_cli_model/App.xcodeproj");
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
    let (code, text, error) = paron(&arguments);
    assert_eq!(code, Some(0), "{error}");
    assert!(text.contains("Model.xcdatamodeld"), "got {text}");
    assert!(text.contains("1 file(s) need a compiler"), "got {text}");
}

#[test]
fn a_fixture_s_localised_strings_are_where_its_project_says() {
    let project = fixtures().join("HelloDeps/HelloDeps.xcodeproj");
    let project = project.to_str().unwrap();
    let (code, text, error) = paron(&["resources", "--project", project, "--target", "HelloDeps"]);
    assert_eq!(code, Some(0), "{error}");
    assert!(text.contains("en.lproj/Localizable.strings"), "got {text}");
    assert!(!text.contains("not on disk"), "got {text}");
}

/// Write a project whose target `App` contains the product of `Part`, a target of this
/// kind, and give the folder of the project.
fn project_with_a_part(name: &str, kind: &str) -> String {
    let dir = std::env::temp_dir().join(format!("paron_cli_part_{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    let project = dir.join("App.xcodeproj");
    let schemes = project.join("xcshareddata/xcschemes");
    std::fs::create_dir_all(&schemes).unwrap();
    std::fs::write(dir.join("main.c"), "int main(void) { return 0; }\n").unwrap();
    std::fs::write(
        project.join("project.pbxproj"),
        format!(
            r#"{{ objects = {{
            A1 = {{isa = PBXProject; mainGroup = G1; targets = (T1, T2); buildConfigurationList = L1; }};
            G1 = {{isa = PBXGroup; children = (F1); sourceTree = "<group>"; }};
            F1 = {{isa = PBXFileReference; path = main.c; sourceTree = "<group>"; }};
            B1 = {{isa = PBXBuildFile; fileRef = F1; }};
            F2 = {{isa = PBXFileReference; path = Part.x; sourceTree = BUILT_PRODUCTS_DIR; }};
            B2 = {{isa = PBXBuildFile; fileRef = F2; }};
            S1 = {{isa = PBXSourcesBuildPhase; files = (B1); }};
            E1 = {{isa = PBXCopyFilesBuildPhase; dstSubfolderSpec = 13; files = (B2); }};
            L1 = {{isa = XCConfigurationList; buildConfigurations = (C1); }};
            C1 = {{isa = XCBuildConfiguration; name = Debug; buildSettings = {{ PRODUCT_NAME = "$(TARGET_NAME)"; }}; }};
            D1 = {{isa = PBXTargetDependency; target = T2; }};
            T1 = {{isa = PBXNativeTarget; name = App; buildPhases = (S1, E1); dependencies = (D1);
                  buildConfigurationList = L1; productType = "com.apple.product-type.application"; }};
            T2 = {{isa = PBXNativeTarget; name = Part; buildPhases = (S1); productReference = F2;
                  buildConfigurationList = L1; productType = "com.apple.product-type.{kind}"; }};
        }}; rootObject = A1; }}"#
        ),
    )
    .unwrap();
    let entry = |target: &str| {
        format!(
            "<BuildActionEntry buildForRunning=\"YES\"><BuildableReference BlueprintName=\"{target}\"/></BuildActionEntry>"
        )
    };
    let scheme = format!(
        "<Scheme><BuildAction>{}{}</BuildAction></Scheme>",
        entry("App"),
        entry("Part")
    );
    std::fs::write(schemes.join("All.xcscheme"), scheme).unwrap();
    project.to_string_lossy().into_owned()
}

/// Build with a compiler that does not exist, so only what comes before it is printed.
fn build_without_a_compiler(project: &str) -> String {
    let arguments = ["--build", "--triple", "arm64-apple-ios17.0"];
    let compilers = ["--clang", "/nonexistent/clang", "--target", "App"];
    let (code, _, error) = paron(&[&[project], &arguments[..], &compilers[..]].concat());
    assert_eq!(code, Some(1), "{error}");
    error
}

#[test]
fn a_bundle_of_the_project_stops_the_build_by_name() {
    let error = build_without_a_compiler(&project_with_a_part("bundle", "bundle"));
    assert!(
        error.contains("the bundle 'Part' cannot be built yet (in target 'App')"),
        "got {error}"
    );
    assert!(!error.contains("compil"), "it did not stop first: {error}");
}

#[test]
fn an_app_extension_of_the_project_gives_a_warning() {
    let project = project_with_a_part("extension", "app-extension");
    let error = build_without_a_compiler(&project);
    assert!(
        error.contains("paron: warning: the app extension 'Part' is left out (in target 'App')"),
        "got {error}"
    );
    assert!(error.contains("compil"), "the app was not built: {error}");
    let (_, text, _) = paron(&["resources", "--project", &project, "--target", "App"]);
    assert!(text.contains("the app extension 'Part'"), "got {text}");
}

#[test]
fn a_scheme_with_more_targets_says_what_it_does_not_build() {
    let project = project_with_a_part("scheme", "app-extension");
    let (_, _, error) = paron(&[
        "xcodebuild",
        "-project",
        &project,
        "-scheme",
        "All",
        "build",
    ]);
    assert!(
        error.contains("only 'App' is built: 'Part' is left out (in scheme 'All')"),
        "got {error}"
    );
}

/// A project whose app contains a framework, each with the same two resources: a storyboard
/// and an asset catalogue.
fn project_with_resources(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("paron-cli-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let project = root.join("App.xcodeproj");
    for folder in ["App.xcodeproj", "Assets.xcassets"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    let storyboard = fixtures().join("StoryboardSample/Main.storyboard");
    std::fs::copy(storyboard, root.join("Main.storyboard")).unwrap();
    std::fs::write(root.join("Assets.xcassets/Contents.json"), "{}").unwrap();
    std::fs::write(root.join("main.c"), "int main(void) { return 0; }\n").unwrap();
    let kind = "com.apple.product-type";
    std::fs::write(
        project.join("project.pbxproj"),
        format!(
            r#"{{ objects = {{
            A1 = {{isa = PBXProject; mainGroup = G1; targets = (T1, T2); buildConfigurationList = L1; }};
            G1 = {{isa = PBXGroup; children = (F1, F3, F4); sourceTree = "<group>"; }};
            F1 = {{isa = PBXFileReference; path = main.c; sourceTree = "<group>"; }};
            F2 = {{isa = PBXFileReference; path = Part.framework; sourceTree = BUILT_PRODUCTS_DIR; }};
            F3 = {{isa = PBXFileReference; path = Main.storyboard; sourceTree = "<group>"; }};
            F4 = {{isa = PBXFileReference; path = Assets.xcassets; sourceTree = "<group>"; }};
            B1 = {{isa = PBXBuildFile; fileRef = F1; }};
            B2 = {{isa = PBXBuildFile; fileRef = F2; }};
            B3 = {{isa = PBXBuildFile; fileRef = F3; }};
            B4 = {{isa = PBXBuildFile; fileRef = F4; }};
            S1 = {{isa = PBXSourcesBuildPhase; files = (B1); }};
            R1 = {{isa = PBXResourcesBuildPhase; files = (B3, B4); }};
            E1 = {{isa = PBXCopyFilesBuildPhase; dstPath = ""; dstSubfolderSpec = 10; files = (B2); }};
            C1 = {{isa = XCBuildConfiguration; name = Debug; buildSettings = {{PRODUCT_NAME = "$(TARGET_NAME)"; }}; }};
            L1 = {{isa = XCConfigurationList; buildConfigurations = (C1); }};
            T1 = {{isa = PBXNativeTarget; name = App; buildPhases = (S1, R1, E1);
                  buildConfigurationList = L1; productType = "{kind}.application"; }};
            T2 = {{isa = PBXNativeTarget; name = Part; buildPhases = (S1, R1); productReference = F2;
                  buildConfigurationList = L1; productType = "{kind}.framework"; }};
        }}; rootObject = A1; }}"#
        ),
    )
    .unwrap();
    root
}

#[test]
fn an_experimental_area_is_named_once_in_a_build() {
    let root = project_with_resources("experimental");
    let project = root.join("App.xcodeproj");
    let project = project.to_str().unwrap();
    let storyboards = "paron: warning: support for storyboards and xibs is experimental\n";
    let catalogues = "paron: warning: support for asset catalogues is experimental\n";

    let error = build_without_a_compiler(project);
    assert_eq!(error.matches(storyboards).count(), 1, "got {error}");
    assert_eq!(error.matches(catalogues).count(), 1, "got {error}");
    assert!(error.contains("compil"), "it stopped the build: {error}");

    // What a Mac compiled is not the work of paron.
    std::fs::create_dir(root.join("Main.storyboardc")).unwrap();
    std::fs::write(root.join("Assets.car"), "").unwrap();
    let error = build_without_a_compiler(project);
    assert!(error.contains("compil"), "it stopped the build: {error}");
    assert!(!error.contains("experimental"), "got {error}");

    // A tool has no bundle, so nothing compiles its resources.
    std::fs::remove_dir(root.join("Main.storyboardc")).unwrap();
    std::fs::remove_file(root.join("Assets.car")).unwrap();
    let document = root.join("App.xcodeproj/project.pbxproj");
    let text = std::fs::read_to_string(&document).unwrap();
    let tool = text
        .replace("product-type.application", "product-type.tool")
        .replace("product-type.framework", "product-type.library.dynamic");
    std::fs::write(&document, tool).unwrap();
    let error = build_without_a_compiler(project);
    assert!(error.contains("compil"), "it stopped the build: {error}");
    assert!(!error.contains("experimental"), "got {error}");
}
