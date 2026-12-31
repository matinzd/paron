//! The binary end to end: what a user types and what comes back.
//!
//! `main.rs` holds the argument parsing, and nothing else exercises it — a flag
//! that is silently ignored, or a subcommand that exits 0 after doing nothing,
//! would only be noticed by hand.

use std::collections::BTreeSet;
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
    for expected in ["--dump", "xcodebuild", "test", "resources"] {
        assert!(text.contains(expected), "help omits {expected}: {text}");
    }
}

/// `docs/COMMANDS.md` has the subcommands of `--help`, not more and not fewer.
#[test]
fn the_document_has_each_command() {
    let (_, help, _) = paron(&["--help"]);
    let (_, commands) = help.split_once("subcommands:\n").expect("the list");
    let first_word = |line: &str| line.split(' ').next().map(str::to_string);
    let listed: BTreeSet<_> = commands
        .lines()
        .filter_map(|line| line.strip_prefix("  ")?.split_once("  "))
        .filter_map(|(name, _)| first_word(name))
        .filter(|name| !name.is_empty())
        .collect();
    let documented: BTreeSet<_> = include_str!("../../../docs/COMMANDS.md")
        .lines()
        .filter_map(|line| first_word(line.strip_prefix("| `paron ")?))
        .map(|name| name.trim_end_matches('`').to_string())
        .collect();
    assert!(listed.contains("xcodebuild"));
    assert_eq!(documented, listed);
}

/// `docs/COMMANDS.md` has the environment variables that the code names, not more and not fewer.
#[test]
fn the_document_has_each_environment_variable() {
    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    let mut named = BTreeSet::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("a folder") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|it| it == "rs") {
                let code = std::fs::read_to_string(path).expect("code");
                named.extend(
                    code.split('"')
                        .filter(|it| is_variable(it))
                        .map(str::to_string),
                );
            }
        }
    }
    // Paron sets these itself: one for the programs that it starts, and a build setting.
    for own in ["PARON_SIGNING", "PARON_COMMON_NO"] {
        assert!(named.remove(own));
    }
    let document = include_str!("../../../docs/COMMANDS.md");
    let (_, table) = document
        .split_once("## Environment variables")
        .expect("the list");
    let documented: BTreeSet<_> = table
        .lines()
        .filter_map(|line| Some(line.strip_prefix("| `")?.split_once('`')?.0.to_string()))
        .collect();
    assert_eq!(documented, named);
}

/// Whether a text is the name of a variable that a user can set for Paron.
fn is_variable(text: &str) -> bool {
    let ours = ["PARON_", "XDG_"].iter().any(|it| text.starts_with(it));
    let known = ["DEVELOPER_DIR", "IPHONEOS_SDK", "IPHONESIMULATOR_SDK"].contains(&text);
    known
        || ours
            && text
                .chars()
                .all(|it| it.is_ascii_uppercase() || it.is_ascii_digit() || it == '_')
}

/// The installer names the download, so it changes with each release.
#[test]
fn the_version_is_the_one_that_the_installer_gets() {
    let version = env!("CARGO_PKG_VERSION");
    let (code, output, _) = paron(&["--version"]);
    assert_eq!((code, output), (Some(0), format!("paron {version}\n")));
    let installer = include_str!("../../../websites/public/install.sh");
    let line = format!("\nversion={version}\n");
    assert!(
        installer.contains(&line),
        "the installer has another version"
    );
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
    let project = fixtures().join("HelloiOS/HelloiOS.xcodeproj");
    let project = project.to_str().unwrap();
    for arguments in [
        vec!["--definitely-not-a-flag"],
        vec![project],
        vec!["--dump", project, "second.xcodeproj"],
        vec!["resources", "--project", project, "--definitely-not-a-flag"],
    ] {
        let (code, _, error) = paron(&arguments);
        assert_eq!(code, Some(2), "{arguments:?}: {error}");
        assert!(error.contains("unexpected argument"), "got {error}");
    }
}

#[test]
fn a_flag_without_its_value_is_refused() {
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
    let directory = fixtures().join("HelloiOS/HelloiOS.xcodeproj");
    let document = directory.join("project.pbxproj");
    let dump = |project: &Path| paron(&["--dump", project.to_str().unwrap()]);
    let (code, text, error) = dump(&document);
    assert_eq!(code, Some(0), "{error}");
    assert!(text.contains("PBXNativeTarget"), "got {text}");
    assert_eq!(dump(&directory).1, text);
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
    let project = fixtures().join("HelloiOS/HelloiOS.xcodeproj");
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
fn a_project_with_a_file_in_two_groups_is_refused() {
    let project = std::env::temp_dir().join("paron_cli_two_groups/HelloiOS.xcodeproj");
    std::fs::create_dir_all(&project).unwrap();
    let file = "B7EF0AAFB398A01533F68D7A /* AppDelegate.swift */,\n";
    let products = "73039E3D67447457BBBB35E9 /* HelloiOS.app */,\n";
    let text =
        std::fs::read_to_string(fixtures().join("HelloiOS/HelloiOS.xcodeproj/project.pbxproj"));
    let text = text
        .unwrap()
        .replacen(products, &format!("{products}{file}"), 1);
    std::fs::write(project.join("project.pbxproj"), text).unwrap();
    let (code, _, error) = paron(&["xcodebuild", "-project", project.to_str().unwrap(), "-list"]);
    // The words of Xcode 27.2, which has a few more lines around them.
    let message = "The “PBXGroup” with ID “9976EBE07751BC9428CD3591” has an invalid value for \
                   “children”. The reference \"AppDelegate.swift\" is a member of more than one \
                   group, which is not allowed.";
    assert!(error.contains(message), "{error}");
    assert_eq!(code, Some(74), "{error}");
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
        // On a Mac, Apple's tool can print another line before it.
        let line = format!("xcodebuild: error: {message}\n");
        assert!(error.ends_with(&line), "{error}");
    }
}

/// Nothing else builds, so the message says what is missing.
#[test]
fn a_build_without_swift_build_says_what_is_missing() {
    let project = fixtures().join("HelloiOS/HelloiOS.xcodeproj");
    let output = Command::new(binary())
        .args(["xcodebuild", "build", "-project"])
        .arg(project)
        .env("PARON_SWIFT_BUILD", "/nowhere")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(65));
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(error.contains("/nowhere has no Swift Build"), "{error}");
}

/// The end of a build is late for this: the signature is its last step.
#[test]
fn a_signing_file_that_is_not_there_stops_a_build_before_it_starts() {
    let project = fixtures().join("HelloResources/HelloResources.xcodeproj");
    let build = |identity: &str, arguments: &str| {
        let output = Command::new(binary())
            .args(["xcodebuild", "-project"])
            .arg(&project)
            .args(arguments.split(' '))
            .env("PARON_IDENTITY", identity)
            .env("PARON_SWIFT_BUILD", "/nowhere")
            .output()
            .expect("runs");
        let errors = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(65), "{arguments}: {errors}");
        assert!(!errors.contains("open-me"), "{errors}");
        errors
    };

    let file = certificate("signing_files");
    let there = format!("{}:open-me", file.display());
    let first = "xcodebuild: error: cannot read the file of --certificate-chain, no/chain.pem: No \
                 such file or directory (os error 2)\n** BUILD FAILED **\n";
    let chain = "-sdk iphoneos --certificate-chain no/chain.pem";
    assert_eq!(build(&there, chain), first);

    // All of them at once.
    let missing = "no/me.p12:open-me";
    let errors = build(missing, &format!("{chain} --profile no/me.mobileprovision"));
    let starts = [
        "xcodebuild: error: cannot read the file of PARON_IDENTITY, no/me.p12: ",
        "cannot read the file of --profile, no/me.mobileprovision: ",
        "cannot read the file of --certificate-chain, no/chain.pem: ",
    ];
    for (line, start) in errors.lines().zip(starts) {
        assert!(line.starts_with(start), "{errors}");
    }

    // These do not use the file, so the build goes on.
    for (identity, arguments) in [
        ("", chain),
        (missing, "-sdk iphoneos CODE_SIGNING_ALLOWED=NO"),
        (
            missing,
            "-sdk iphoneos CODE_SIGN_IDENTITY= CODE_SIGNING_REQUIRED=NO",
        ),
        (
            missing,
            "-sdk iphonesimulator --certificate-chain no/chain.pem",
        ),
        ("", "-sdk iphonesimulator --profile no/me.mobileprovision"),
    ] {
        let errors = build(identity, arguments);
        let next = "/nowhere has no Swift Build";
        assert!(errors.contains(next), "{arguments}: {errors}");
    }
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
}

/// A new folder with a certificate and its key, `me.p12`, whose password is `open-me`.
fn certificate(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("paron_cli_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    for arguments in [
        "req -x509 -newkey rsa:2048 -nodes -days 9 -subj /CN=Test -keyout key.pem -out cert.pem",
        "pkcs12 -export -inkey key.pem -in cert.pem -out me.p12 -passout pass:open-me",
    ] {
        let mut openssl = Command::new("openssl");
        let openssl = openssl.args(arguments.split(' ')).current_dir(&folder);
        let output = openssl.output().unwrap();
        assert!(output.status.success(), "{output:?}");
    }
    folder.join("me.p12")
}

/// The password must be right, and nobody else may see it: the arguments of a program are visible to
/// each user of the computer.
#[test]
fn a_certificate_that_cannot_be_opened_stops_a_build_before_it_starts() {
    let file = certificate("certificate");
    let folder = file.parent().unwrap();
    // An `openssl` that writes down how it is called.
    let path = std::env::var_os("PATH").unwrap();
    let real = std::env::split_paths(&path).map(|it| it.join("openssl"));
    let real = real.into_iter().find(|it| it.is_file()).unwrap();
    let (tools, calls) = (folder.join("tools"), folder.join("calls.txt"));
    std::fs::create_dir(&tools).unwrap();
    let script = format!(
        "#!/bin/sh\n{{ echo \"$@\"; /usr/bin/env; }} >>'{}'\nexec '{}' \"$@\"\n",
        calls.display(),
        real.display()
    );
    std::fs::write(tools.join("openssl"), script).unwrap();
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(tools.join("openssl"), mode).unwrap();

    let build = |identity: &Path, password: &str, path: &Path| {
        let output = Command::new(binary())
            .args(["xcodebuild", "-sdk", "iphoneos", "-project"])
            .arg(fixtures().join("HelloResources/HelloResources.xcodeproj"))
            .args(["--identity", &format!("{}:{password}", identity.display())])
            .env("PATH", path)
            .env("PARON_SWIFT_BUILD", "/nowhere")
            .output()
            .expect("runs");
        assert_eq!(output.status.code(), Some(65), "{output:?}");
        String::from_utf8(output.stderr).unwrap()
    };
    let name = file.display();
    let errors = build(&file, "open-me", &tools);
    assert!(errors.contains("/nowhere has no Swift Build"), "{errors}");
    assert!(!errors.contains("cannot sign"), "{errors}");
    let errors = build(&file, "wrong", &tools);
    let expected = format!("cannot sign with {name}: the password is wrong\n");
    assert!(errors.contains(&expected), "{errors}");
    let errors = build(&file, "open-me", Path::new("/nowhere"));
    let expected = format!("cannot sign with {name}: there is no openssl on the PATH; ");
    assert!(errors.contains(&expected), "{errors}");
    // One fault has one message. Root can read this file, and then there is no fault.
    let locked = folder.join("locked.p12");
    std::fs::copy(&file, &locked).unwrap();
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o000);
    std::fs::set_permissions(&locked, mode).unwrap();
    let errors = build(&locked, "open-me", &tools);
    assert!(!errors.contains("cannot sign"), "{errors}");
    let other = folder.join("cert.pem");
    let errors = build(&other, "open-me", &tools);
    let expected = format!("cannot sign with {}: ", other.display());
    assert!(errors.contains(&expected), "{errors}");
    assert!(!errors.contains("password is wrong"), "{errors}");

    let calls = std::fs::read_to_string(&calls).unwrap();
    assert!(calls.contains("pkcs12"), "{calls}");
    assert!(!calls.contains("open-me"), "{calls}");
    std::fs::remove_dir_all(folder).unwrap();
}

/// The settings as `paron` itself reads them, also on a Mac.
fn own_settings(project: &Path, arguments: &[&str]) -> (Option<i32>, String, String) {
    let output = Command::new(binary())
        .args(["xcodebuild", "-showBuildSettings", "-project"])
        .arg(project)
        .args(arguments)
        .env("PARON_SWIFT_BUILD", "/nowhere")
        .output()
        .expect("runs");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn the_settings_are_only_those_of_a_build_for_ios() {
    let project = fixtures().join("HelloIOSObjC/HelloIOSObjC.xcodeproj");
    let (code, text, error) = own_settings(&project, &["-sdk", "macosx"]);
    assert_eq!((code, text.as_str()), (Some(64), ""));
    assert!(error.contains("only for iOS"), "{error}");
}

/// The target and the message are the ones of Xcode 27.2.
#[test]
fn the_settings_are_of_the_first_target_of_the_scheme_that_is_there() {
    let folder = std::env::temp_dir().join(format!("paron_first_{}", std::process::id()));
    let project = folder.join("HelloiOS.xcodeproj");
    let schemes = project.join("xcshareddata/xcschemes");
    std::fs::create_dir_all(&schemes).expect("a folder");
    let from = fixtures().join("HelloiOS/HelloiOS.xcodeproj/project.pbxproj");
    std::fs::copy(from, project.join("project.pbxproj")).expect("a project");
    let entry = |identifier: &str| {
        format!(
            "<BuildActionEntry><BuildableReference BlueprintIdentifier = \"{identifier}\" \
             ReferencedContainer = \"container:HelloiOS.xcodeproj\"/></BuildActionEntry>"
        )
    };
    let gone = entry("000000000000000000000000");
    let app = entry("6BFD88639D005F6C34CDE519");
    // The second scheme has the name of the target.
    for (name, entries) in [("Shared", format!("{gone}{app}")), ("HelloiOS", gone)] {
        let text = format!("<Scheme>{entries}</Scheme>");
        std::fs::write(schemes.join(format!("{name}.xcscheme")), text).expect("a scheme");
    }
    let (code, text, error) = own_settings(&project, &["-scheme", "Shared"]);
    assert_eq!(code, Some(0), "{error}");
    let first = "Build settings for action build and target HelloiOS:";
    assert!(text.starts_with(first), "{text}");
    let (code, text, error) = own_settings(&project, &["-scheme", "HelloiOS"]);
    assert_eq!((code, text.as_str()), (Some(66), ""));
    let expected = "Scheme HelloiOS is not currently configured for the build action.";
    assert!(error.contains(expected), "{error}");
    std::fs::remove_dir_all(folder).unwrap();
}

#[cfg(target_os = "macos")]
#[test]
fn the_settings_from_xcode_come_without_a_word_on_signing() {
    let output = Command::new(binary())
        .args(["xcodebuild", "-showBuildSettings", "-project"])
        .arg(fixtures().join("HelloIOSObjC/HelloIOSObjC.xcodeproj"))
        .env("PARON_IDENTITY", "/some.p12")
        .env_remove("PARON_SWIFT_BUILD")
        .output()
        .expect("runs");
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{errors}");
    assert!(!errors.contains("PARON_IDENTITY"), "{errors}");
}

#[test]
fn a_project_can_choose_the_folder_of_its_products() {
    let project = fixtures().join("HelloIOSObjC/HelloIOSObjC.xcodeproj");
    let chosen = ["CONFIGURATION_BUILD_DIR=/chosen"];
    let (code, text, error) = own_settings(&project, &chosen);
    assert_eq!(code, Some(0), "{error}");
    for name in ["BUILT_PRODUCTS_DIR", "TARGET_BUILD_DIR"] {
        assert!(
            text.contains(&format!("        {name} = /chosen\n")),
            "{text}"
        );
    }
}

#[test]
fn the_resources_of_a_project_with_packages_need_no_package_manager() {
    let project = fixtures().join("SwiftBuild/Packages/Packages.xcodeproj");
    let project = project.to_str().unwrap();
    let arguments = ["resources", "--project", project, "--target", "Packages"];
    let (code, text, error) = paron(&arguments);
    assert_eq!((code, error.as_str()), (Some(0), ""));
    assert_eq!(text, "Packages has no resources\n");
}

#[test]
fn a_setting_of_the_command_line_is_stronger_than_the_project_s() {
    // Measured with Xcode 27.2 and the same arguments.
    let project = fixtures().join("HelloIOSObjC/HelloIOSObjC.xcodeproj");
    let (code, text, error) = own_settings(
        &project,
        &[
            "PRODUCT_BUNDLE_IDENTIFIER=$(inherited).$(SUFFIX)",
            "SUFFIX=dev",
            "TARGET_NAME=Other",
        ],
    );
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
fn a_project_in_the_new_format_has_its_lists() {
    let project = fixtures().join("SwiftBuild/NewFormat/Lib/Lib.xcodeproj");
    let output = Command::new(binary())
        .args(["xcodebuild", "-list", "-project"])
        .arg(&project)
        .output()
        .expect("runs");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    assert!(text.contains("Targets:\n        Words\n"), "{text}");
    assert!(
        text.contains("Configurations:\n        Debug\n        Release\n"),
        "{text}"
    );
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
             <viewController id="V-1"><view key="view" id="WV-1"><subviews><futureView id="D-1"/></subviews></view></viewController>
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
    assert!(text.contains("futureView"), "the view is not named: {text}");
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
fn resources_reports_a_machine_learning_model_among_the_sources() {
    let dir = std::env::temp_dir().join("paron_cli_model/App.xcodeproj");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("project.pbxproj"),
        r#"{ objects = {
            A1 = {isa = PBXProject; mainGroup = G1; targets = (T1); buildConfigurationList = L1; };
            G1 = {isa = PBXGroup; children = (V1); sourceTree = "<group>"; };
            V1 = {isa = PBXFileReference; path = Model.mlmodel; sourceTree = "<group>"; };
            B1 = {isa = PBXBuildFile; fileRef = V1; };
            P1 = {isa = PBXSourcesBuildPhase; files = (B1); };
            T1 = {isa = PBXNativeTarget; name = App; buildPhases = (P1); buildConfigurationList = L1;
                  productType = "com.apple.product-type.application"; };
            L1 = {isa = XCConfigurationList; buildConfigurations = (C1); };
            C1 = {isa = XCBuildConfiguration; name = Debug; buildSettings = { }; };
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
    assert!(text.contains("Model.mlmodel"), "got {text}");
    assert!(text.contains("needs `coremlc`"), "got {text}");
}

#[test]
fn a_localised_file_is_listed_with_its_folder() {
    let project = fixtures().join("SwiftBuild/Odd/Odd.xcodeproj");
    let project = project.to_str().unwrap();
    let (code, text, error) = paron(&["resources", "--project", project, "--target", "Odd"]);
    assert_eq!(code, Some(0), "{error}");
    assert!(text.contains("en.lproj/z.strings"), "got {text}");
}

#[test]
fn a_file_with_an_sdk_is_installed_for_the_user() {
    let folder = std::env::temp_dir().join(format!("paron_cli_sdk_{}", std::process::id()));
    let sdk = folder.join("iPhoneOS.sdk");
    std::fs::create_dir_all(&sdk).unwrap();
    std::fs::write(
        sdk.join("SDKSettings.json"),
        r#"{"DisplayName": "iOS 99.0", "Version": "99.0"}"#,
    )
    .unwrap();
    let file = folder.join("sdk.tar.gz");
    let tar = Command::new("tar")
        .arg("-czf")
        .arg(&file)
        .arg("-C")
        .arg(&folder)
        .arg("iPhoneOS.sdk")
        .status();
    assert!(tar.unwrap().success());
    let paron = |arguments: &[&str]| {
        Command::new(binary())
            .args(arguments)
            .env("XDG_DATA_HOME", &folder)
            .env_remove("IPHONEOS_SDK")
            .output()
            .unwrap()
    };
    let output = paron(&["sdk", "install", file.to_str().unwrap()]);
    assert!(output.status.success());
    let place = folder.join("paron/sdks/iPhoneOS.sdk");
    assert!(place.join("SDKSettings.json").is_file());
    // On a Mac, the SDK of Xcode comes first.
    if cfg!(target_os = "linux") {
        let output = paron(&["doctor"]);
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(text.contains(place.to_str().unwrap()), "{text}");
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// A Mac can have several, and the one that is chosen can have another name than `Xcode.app`.
#[test]
fn the_sdk_is_the_one_of_the_chosen_xcode() {
    let app = std::env::temp_dir().join(format!("paron_cli_chosen_{}.app", std::process::id()));
    let developer = app.join("Contents/Developer");
    let sdk = developer.join("Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk");
    std::fs::create_dir_all(&sdk).unwrap();
    let settings = r#"{"DisplayName": "iOS 99.0", "Version": "99.0"}"#;
    std::fs::write(sdk.join("SDKSettings.json"), settings).unwrap();
    for chosen in [&developer, &app] {
        let mut doctor = Command::new(binary());
        let doctor = doctor.arg("doctor").env("DEVELOPER_DIR", chosen);
        // A `swiftc` of the Mac would ask to install the tools that this folder does not have.
        let doctor = doctor.env("PATH", &app).env_remove("IPHONEOS_SDK");
        let output = doctor.output().unwrap();
        let text = String::from_utf8_lossy(&output.stdout);
        let expected = format!("iOS 99.0 ({})", sdk.display());
        assert!(text.contains(&expected), "{text}");
    }
    std::fs::remove_dir_all(&app).unwrap();
}

/// Without this, a build takes another SDK and does not say so.
#[test]
fn an_sdk_that_the_user_names_has_to_be_one() {
    let folder = std::env::temp_dir().join(format!("paron_cli_no_sdk_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let sdk = folder.to_str().unwrap();
    let paron = |arguments: &[&str]| {
        let mut command = Command::new(binary());
        command.args(arguments).env("IPHONEOS_SDK", sdk);
        // Without this, `xcodebuild` is the one of Xcode on a Mac.
        command.env("PARON_SWIFT_BUILD", "/nowhere");
        command.output().unwrap()
    };
    let project = fixtures().join("HelloiOS/HelloiOS.xcodeproj");
    let settings = [
        "xcodebuild",
        "-project",
        project.to_str().unwrap(),
        "-target",
        "HelloiOS",
        "-sdk",
        "iphoneos",
        "-showBuildSettings",
    ];
    let missing = format!("{sdk} is not an SDK: it has no SDKSettings.json");
    let of_variable = format!("IPHONEOS_SDK: {missing}");

    let output = paron(&["doctor"]);
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.lines().find(|line| line.contains("iOS SDK")).unwrap();
    assert!(line.starts_with("FAIL"), "{line}");
    assert!(line.ends_with(&of_variable), "{line}");

    let output = paron(&settings);
    let error = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(65), "{error}");
    assert!(error.contains(&of_variable), "{error}");

    // A build says it before anything about the signature.
    let options = &settings[..settings.len() - 1];
    let output = paron(&[options, &["build"]].concat());
    let error = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(65), "{error}");
    assert!(error.contains(&of_variable), "{error}");
    assert!(!error.contains("identity"), "{error}");
    let mut doctor = Command::new(binary());
    let doctor = doctor.arg("doctor").env("IPHONESIMULATOR_SDK", sdk);
    let output = doctor.output().unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    let expected = format!("IPHONESIMULATOR_SDK: {missing}");
    assert!(text.contains(&expected), "{text}");
    assert_eq!(output.status.code(), Some(1), "{text}");

    // The option wins over the variable.
    let other = folder.join("other");
    let option = ["--sdk-root", other.to_str().unwrap()];
    let output = paron(&[&settings[..], &option].concat());
    let error = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(65), "{error}");
    assert!(error.contains("other is not an SDK"), "{error}");
    assert!(!error.contains("IPHONEOS_SDK"), "{error}");

    // One that is damaged says where.
    std::fs::write(folder.join("SDKSettings.json"), "{\n").unwrap();
    let output = paron(&settings);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("SDKSettings.json: EOF"), "{error}");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_wrong_use_of_the_sdk_commands_shows_how_to_use_them() {
    for arguments in [
        &["sdk", "install"][..],
        &["sdk", "install", "--help"],
        &["sdk", "pack", "more"],
    ] {
        let (code, _, error) = paron(arguments);
        assert_eq!(code, Some(2), "{arguments:?}");
        assert!(error.starts_with("usage: paron sdk"), "{error}");
    }
}

/// The order, the environment and the exit codes are the ones of Xcode 27.2 for the same schemes.
#[test]
fn a_scheme_runs_its_scripts_before_and_after_a_build() {
    let folder = std::env::temp_dir().join(format!("paron_scripts_{}", std::process::id()));
    let project = folder.join("HelloiOS.xcodeproj");
    let schemes = project.join("xcshareddata/xcschemes");
    std::fs::create_dir_all(&schemes).expect("a folder");
    let from = fixtures().join("HelloiOS/HelloiOS.xcodeproj/project.pbxproj");
    let text = std::fs::read_to_string(from).expect("a project");
    // Another folder in an archive for the simulator.
    let condition = "buildSettings = { \
                     \"INSTALL_PATH[sdk=iphonesimulator*]\" = \"/Other/$(ACTION)\";";
    let text = text.replace("buildSettings = {", condition);
    std::fs::write(project.join("project.pbxproj"), text).expect("a project");

    let reference = |target: &str| {
        format!(
            "<BuildableReference BuildableIdentifier = \"primary\" BlueprintName = \"{target}\" \
             ReferencedContainer = \"container:HelloiOS.xcodeproj\"/>"
        )
    };
    let action = |title: &str, script: &str, target: &str| {
        let target = match target {
            "" => String::new(),
            // Xcode 27.1 and later can leave out the name of the target.
            "HelloiOS" => {
                "<EnvironmentBuildable><BuildableReference BuildableIdentifier = \"primary\" \
                           BlueprintIdentifier = \"6BFD88639D005F6C34CDE519\" \
                           ReferencedContainer = \"container:HelloiOS.xcodeproj\"/>\
                           </EnvironmentBuildable>"
                    .to_string()
            }
            _ => format!(
                "<EnvironmentBuildable>{}</EnvironmentBuildable>",
                reference(target)
            ),
        };
        let log = folder.join("log").display().to_string();
        let script = script.replace("LOG", &log).replace('"', "&quot;");
        format!(
            "<ExecutionAction ActionType = \"Xcode.IDEStandardExecutionActionsCore.\
             ExecutionActionType.ShellScriptAction\"><ActionContent title = \"{title}\" scriptText = \"{script}\">{target}</ActionContent>\
             </ExecutionAction>"
        )
    };
    let write = |name: &str, first: &str, options: &str| {
        let no_target = "echo \"2 $SCHEME_NAME.$TARGET_NAME\" >> LOG";
        let before = [
            action("Make it", first, "HelloiOS"),
            action("No target", no_target, ""),
            action("Other", "echo other >> LOG", "Other"),
        ];
        let after = action(
            "Then",
            "echo \"3 $PLATFORM_NAME $IDE_BUILD_OPERATION_RESULT\" >> LOG",
            "HelloiOS",
        );
        let text = format!(
            "<Scheme><BuildAction {options}><PreActions>{}</PreActions><PostActions>{after}\
             </PostActions><BuildActionEntries><BuildActionEntry>{}</BuildActionEntry>\
             </BuildActionEntries></BuildAction></Scheme>",
            before.concat(),
            reference("HelloiOS"),
        );
        std::fs::write(schemes.join(format!("{name}.xcscheme")), text).expect("a scheme");
    };
    let first = "echo \"1 $ACTION $PRODUCT_NAME $SCHEME_ACTION_NAME.\" >> LOG";
    write("Good", first, "");
    write("Bad", "echo 1 >> LOG; echo why; exit 3", "");
    write("Always", "true", "runPostActionsOnFailure = \"YES\"");
    write("Mac", first, "");
    write(
        "Place",
        "echo ${TARGET_BUILD_DIR##*ProductsLocation} $INSTALL_PATH >> LOG",
        "",
    );
    let run = |command: &[&str], scheme: &str| {
        let sdk = if scheme == "Mac" {
            "macosx"
        } else {
            "iphonesimulator"
        };
        let output = Command::new(binary())
            .args(command)
            .args(["-scheme", scheme, "-sdk", sdk, "-project"])
            .arg(&project)
            // No build gets further than this.
            .env("PARON_SWIFT_BUILD", "/nowhere")
            .output()
            .expect("runs");
        let log = std::fs::read_to_string(folder.join("log")).unwrap_or_default();
        let _ = std::fs::remove_file(folder.join("log"));
        let text = |it: &[u8]| String::from_utf8_lossy(it).into_owned();
        let all = text(&output.stdout) + &text(&output.stderr);
        (output.status.code(), log, all)
    };
    let build = ["xcodebuild", "build", "-quiet"];

    let (code, log, output) = run(&build, "Good");
    let expected = "1 build HelloiOS Make it.\n2 Good.\n";
    assert_eq!((code, log.as_str()), (Some(65), expected), "{output}");
    let other = "the script 'Other' of the scheme does not run: its target 'Other' is not an entry";
    assert!(output.contains(other), "{output}");
    // The next script also runs, and then nothing does.
    let (code, log, output) = run(&build, "Bad");
    assert_eq!((code, log.as_str()), (Some(65), "1\n2 Bad.\n"), "{output}");
    let message = "the script 'Make it' of the scheme failed: exit status: 3";
    assert!(output.starts_with("why\n"), "{output}");
    assert!(output.contains(message), "{output}");
    assert!(!output.contains("Swift Build"), "{output}");
    let (_, log, output) = run(&build, "Always");
    assert_eq!(log, "2 Always.\n3 iphonesimulator Failed\n", "{output}");

    // No script runs for a build that cannot start.
    let (code, log, output) = run(&["xcodebuild", "build"], "Mac");
    assert_eq!((code, log.as_str()), (Some(64), ""), "{output}");

    // What does not run is said.
    let not_run = "the scripts before and after the build do not run (in scheme 'Good')";
    let (_, log, output) = run(&["check"], "Good");
    assert_eq!(log, "", "{output}");
    assert!(output.contains("runs no script of the scheme"), "{output}");
    assert!(output.contains(other), "{output}");
    let (_, log, output) = run(&["xcodebuild", "build", "-target", "HelloiOS"], "Good");
    assert_eq!(log, "", "{output}");
    assert!(output.contains(not_run), "{output}");
    let derived = folder.join("made").display().to_string();
    let (_, log, output) = run(
        &["xcodebuild", "clean", "-derivedDataPath", &derived],
        "Good",
    );
    assert_eq!(log, "", "{output}");
    assert!(output.contains(not_run), "{output}");

    // An archive has a build, and its own words and code when a script stops it.
    let archive = ["xcodebuild", "archive", "-quiet"];
    let (code, log, output) = run(&archive, "Good");
    let expected = expected.replace("build", "install");
    assert_eq!((code, log), (Some(65), expected), "{output}");
    assert!(output.contains("** ARCHIVE FAILED **"), "{output}");
    let (code, log, output) = run(&archive, "Bad");
    assert_eq!((code, log.as_str()), (Some(75), "1\n2 Bad.\n"), "{output}");
    assert!(output.contains("** ARCHIVE INTERRUPTED **"), "{output}");
    let (_, log, output) = run(&archive, "Place");
    assert_eq!(log, "/Other/install /Other/install\n2 Place.\n", "{output}");
    std::fs::remove_dir_all(&folder).expect("it is there");
}

/// The scripts that run do so in Xcode 27.2 too, with the same platform. For `Folder`, Xcode needs an
/// SDK at that path.
#[test]
fn a_script_with_the_settings_of_a_target_for_another_system_does_not_run() {
    let folder = std::env::temp_dir().join(format!("paron_mac_script_{}", std::process::id()));
    let project = folder.join("Mixed.xcodeproj");
    let schemes = project.join("xcshareddata/xcschemes");
    std::fs::create_dir_all(&schemes).expect("a folder");
    let target = |name: &str, settings: &str| {
        format!(
            "{name} = {{isa = PBXNativeTarget; name = {name}; buildConfigurationList = L{name}; \
             productType = \"com.apple.product-type.framework\"; }}; \
             L{name} = {{isa = XCConfigurationList; buildConfigurations = (C{name}); }}; \
             C{name} = {{isa = XCBuildConfiguration; name = Debug; buildSettings = {{{settings}}}; }};"
        )
    };
    let conditions = "\"SDKROOT[sdk=iphoneos*]\" = iphoneos; \
                      \"SDKROOT[sdk=iphonesimulator*]\" = iphonesimulator;";
    let targets = [
        ("Phone", "SDKROOT = iphoneos;"),
        ("Folder", "SDKROOT = \"/SDKs/iPhoneOS27.2.sdk\";"),
        ("Auto", "SDKROOT = auto;"),
        ("Driver", "SDKROOT = driverkit;"),
        ("Mac", "SDKROOT = macosx;"),
        (
            "Many",
            "SDKROOT = auto; SUPPORTED_PLATFORMS = \"macosx appletvos\";",
        ),
        ("None", ""),
        (
            "Listed",
            "SUPPORTED_PLATFORMS = \"iphoneos iphonesimulator\";",
        ),
        ("Conditions", conditions),
    ];
    let text = format!(
        "{{ objects = {{ P = {{isa = PBXProject; mainGroup = G; targets = (Phone, Folder, Auto, Driver, Mac, Many, None, Listed, Conditions); \
         buildConfigurationList = LP; }}; G = {{isa = PBXGroup; children = (); }}; \
         LP = {{isa = XCConfigurationList; buildConfigurations = (CP); }}; \
         CP = {{isa = XCBuildConfiguration; name = Debug; buildSettings = {{}}; }}; {} }}; \
         rootObject = P; }}",
        targets
            .map(|(name, settings)| target(name, settings))
            .concat()
    );
    std::fs::write(project.join("project.pbxproj"), text).expect("a project");
    let reference = |target: &str| {
        format!(
            "<BuildableReference BuildableIdentifier = \"primary\" BlueprintName = \"{target}\" \
             ReferencedContainer = \"container:Mixed.xcodeproj\"/>"
        )
    };
    let targets = targets.map(|(name, _)| name);
    let log = folder.join("log");
    let script = |target: &str| {
        format!(
            "<ExecutionAction ActionType = \"Xcode.IDEStandardExecutionActionsCore.\
             ExecutionActionType.ShellScriptAction\"><ActionContent title = \"{target}\" \
             scriptText = \"echo $TARGET_NAME $PLATFORM_NAME &gt;&gt; {}\"><EnvironmentBuildable>\
             {}</EnvironmentBuildable></ActionContent></ExecutionAction>",
            log.display(),
            reference(target)
        )
    };
    let entry = |target| format!("<BuildActionEntry>{}</BuildActionEntry>", reference(target));
    let text = format!(
        "<Scheme><BuildAction><PreActions>{}</PreActions><BuildActionEntries>{}\
         </BuildActionEntries></BuildAction></Scheme>",
        targets.map(script).concat(),
        targets.map(entry).concat()
    );
    std::fs::write(schemes.join("Mixed.xcscheme"), text).expect("a scheme");
    for (options, expected) in [
        (&[][..], &["Phone", "Folder", "Listed"][..]),
        (
            &["-destination", "generic/platform=iOS Simulator"],
            &["Phone", "Folder", "Listed"],
        ),
        (
            &["-destination", "generic/platform=iOS"],
            &["Phone", "Folder", "Listed"],
        ),
        (
            &["-sdk", "iphonesimulator"],
            &[
                "Phone",
                "Folder",
                "Auto",
                "Driver",
                "Many",
                "None",
                "Listed",
                "Conditions",
            ],
        ),
        (
            &["SDKROOT=iphoneos"],
            &[
                "Phone",
                "Folder",
                "Auto",
                "Driver",
                "Many",
                "None",
                "Listed",
                "Conditions",
            ],
        ),
    ] {
        let is_simulator = options
            .iter()
            .any(|it| it.to_lowercase().contains("simulator"));
        let platform = if is_simulator {
            "iphonesimulator"
        } else {
            "iphoneos"
        };
        let lines = |it: &&str| format!("{it} {platform}\n");
        let expected = expected.iter().map(lines).collect::<String>();
        let output = Command::new(binary())
            .args(["xcodebuild", "build", "-scheme", "Mixed", "-project"])
            .arg(&project)
            .args(options)
            .env("PARON_SWIFT_BUILD", "/nowhere")
            .output()
            .expect("runs");
        let errors = String::from_utf8_lossy(&output.stderr);
        let found = std::fs::read_to_string(&log).unwrap_or_default();
        assert_eq!(found, expected, "{errors}");
        std::fs::remove_file(&log).expect("it is there");
        for target in targets.iter().filter(|it| !expected.contains(**it)) {
            let warning = format!(
                "the script '{target}' of the scheme does not run: its target '{target}' has \
                 another platform than the build"
            );
            assert!(errors.contains(&warning), "{errors}");
        }
    }
    std::fs::remove_dir_all(&folder).expect("it is there");
}

#[test]
fn the_error_for_an_sdk_that_is_not_for_ios_has_the_words_of_the_user() {
    let project = fixtures().join("HelloiOS/HelloiOS.xcodeproj");
    for sdk in ["MacOSX", "/SDKs/MacOSX.sdk", "/"] {
        let (code, _, error) =
            paron(&["check", "-project", project.to_str().unwrap(), "-sdk", sdk]);
        assert_eq!(code, Some(64), "{error}");
        let message = format!("paron builds only for iOS, not for the SDK '{sdk}'");
        assert!(error.contains(&message), "{error}");
    }
}
