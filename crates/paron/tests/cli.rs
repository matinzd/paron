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
    // Paron sets this one itself, for the programs that it starts.
    assert!(named.remove("PARON_SIGNING"));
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

/// The order, the environment and the exit codes are the ones of Xcode 27.2 for the same schemes.
#[test]
fn a_scheme_runs_its_scripts_before_and_after() {
    let folder = std::env::temp_dir().join(format!("paron_scripts_{}", std::process::id()));
    let project = folder.join("HelloiOS.xcodeproj");
    let schemes = project.join("xcshareddata/xcschemes");
    std::fs::create_dir_all(&schemes).expect("a folder");
    let from = fixtures().join("HelloiOS/HelloiOS.xcodeproj/project.pbxproj");
    // One of the scripts writes this file.
    let text = std::fs::read_to_string(from).expect("a project");
    let text = text.replace(
        "isa = XCBuildConfiguration;",
        "isa = XCBuildConfiguration; baseConfigurationReference = FEEDFACE;",
    );
    let file = "objects = { FEEDFACE = {isa = PBXFileReference; path = Made.xcconfig; \
                sourceTree = SOURCE_ROOT; };";
    let text = text.replacen("objects = {", file, 1);
    std::fs::write(project.join("project.pbxproj"), text).expect("a project");

    // The file includes one that is not there before the scripts run.
    let made = project.with_file_name("Made.xcconfig");
    let include = "#include \"Later.xcconfig\"\nLEVEL = low\n";

    let action_in = |shell: &str, title: &str, script: &str, target: &str| {
        let target = match target {
            "" => String::new(),
            _ => format!(
                "<EnvironmentBuildable><BuildableReference \
                 BuildableIdentifier=\"primary\" BlueprintName = \"{target}\" \
                 BlueprintIdentifier = \"6BFD88639D005F6C34CDE519\" ReferencedContainer = \"container:HelloiOS.xcodeproj\"/></EnvironmentBuildable>"
            ),
        };
        let log = folder.join("log").display().to_string();
        let script = script.replace("LOG", &log).replace('"', "&quot;");
        format!(
            "<ExecutionAction ActionType = \"Any.ShellScriptAction\"><ActionContent \
             title = \"{title}\" scriptText = \"{script}\" shellToInvoke = \"{shell}\">{target}\
             </ActionContent></ExecutionAction>"
        )
    };
    let action =
        |title: &str, script: &str, target: &str| action_in("/bin/sh", title, script, target);
    let write_all = |name: &str, before: &str, after: &str, options: &str| {
        let text = format!(
            "<Scheme><BuildAction {options}><PreActions>{before}</PreActions><PostActions>{after}\
             </PostActions><BuildActionEntries><BuildActionEntry>\
             <BuildableReference BuildableIdentifier=\"primary\" BlueprintName = \"HelloiOS\" ReferencedContainer = \"container:HelloiOS.xcodeproj\"/>\
             </BuildActionEntry></BuildActionEntries></BuildAction></Scheme>"
        );
        std::fs::write(schemes.join(format!("{name}.xcscheme")), text).expect("a scheme");
    };
    let write = |name: &str, first: &str, options: &str| {
        let before = [
            // The ID finds the target, because this name is an old one.
            action("Make it", first, "Before"),
            action(
                "No target",
                "echo \"2 $SCHEME_NAME.$TARGET_NAME\" >> LOG",
                "",
            ),
        ];
        let after = action("Then", "echo \"3 $LEVEL\" >> LOG", "HelloiOS");
        write_all(name, &before.concat(), &after, options);
    };
    let make = "echo \"1 $ACTION $PRODUCT_NAME $SCHEME_ACTION_NAME.\" >> LOG; \
                echo 'LEVEL = high' > \"$PROJECT_DIR/Made.xcconfig\"";
    write("Good", make, "");
    write("Bad", "echo 1 >> LOG; exit 3", "");
    write("Always", "true", "runPostActionsOnFailure = \"YES\"");
    let run = |action: &str, scheme: &str| {
        let output = Command::new(binary())
            .args(["xcodebuild", action, "-quiet", "-scheme", scheme])
            .arg("-project")
            .arg(&project)
            // No build gets further than this.
            .env("PARON_SWIFT_BUILD", "/nowhere")
            .output()
            .expect("runs");
        let log = std::fs::read_to_string(folder.join("log")).unwrap_or_default();
        let _ = std::fs::remove_file(folder.join("log"));
        let text = [output.stdout, output.stderr].map(|it| String::from_utf8(it).expect("text"));
        (output.status.code(), log, text.concat())
    };

    let (code, log, errors) = run("clean", "Good");
    // The settings are read one time, before the first script.
    let expected = "1 clean HelloiOS Make it.\n2 Good.\n3 \n";
    assert_eq!((code, log.as_str()), (Some(0), expected), "{errors}");
    std::fs::write(&made, include).expect("a file");
    let (code, log, errors) = run("clean", "Good");
    let expected = "1 clean HelloiOS Make it.\n2 Good.\n3 low\n";
    assert_eq!((code, log.as_str()), (Some(0), expected), "{errors}");
    // The next script also runs, and then nothing does.
    for action in ["clean", "build"] {
        let (code, log, errors) = run(action, "Bad");
        assert_eq!((code, log.as_str()), (Some(65), "1\n2 Bad.\n"));
        let message = "the script 'Make it' of the scheme 'Bad' failed: exit status: 3";
        assert!(errors.contains(message), "{errors}");
        assert!(!errors.contains("Swift Build"), "{errors}");
        let end = format!("** {} FAILED **\n", action.to_uppercase());
        assert!(errors.ends_with(&end), "{errors}");
    }
    let (code, log, _) = run("build", "Good");
    let expected = "1 build HelloiOS Make it.\n2 Good.\n";
    assert_eq!((code, log.as_str()), (Some(65), expected));
    let (code, log, _) = run("build", "Always");
    assert_eq!((code, log.as_str()), (Some(65), "2 Always.\n3 high\n"));

    // A shell can have arguments or be empty, and its name is in the first line of the file.
    let say = "[ \"$1\" = again ] || \"$0\" again || exit; \
               sed 1q \"$0\" >> LOG; echo \"$-\" | tr -cd 'e\\n' >> LOG; echo quiet";
    let shells = [
        "/bin/sh -e",
        "/usr/bin/env bash",
        "",
        "  ",
        "/bin/sh&#10;true",
    ];
    let before = shells.map(|it| action_in(it, "Shell", say, "HelloiOS"));
    let bad = action("Bad", "echo out; echo err >&2; exit 1", "HelloiOS");
    write_all("Shells", &before.concat(), &bad, "");
    let (code, log, text) = run("clean", "Shells");
    // Each script also starts itself once.
    let expected = [
        "#!/bin/sh -e\ne\n",
        "#!/usr/bin/env bash\n\n",
        "#!\n\n",
        "#!  \n\n",
        "#!/bin/sh\n\n",
    ];
    let expected = expected.map(|it| it.repeat(2)).concat();
    assert_eq!(
        (code, log.as_str()),
        (Some(65), expected.as_str()),
        "{text}"
    );
    // Only what a script says that fails.
    assert!(text.starts_with("out\nerr\n"), "{text}");
    // The line is read as the kernel of a Mac does it.
    for (shell, expected) in [
        ("/bin/sh # no", (Some(0), "ran\n")),
        ("sh", (Some(65), "")),
        ("/bin/sh&#13;", (Some(65), "")),
    ] {
        let script = action_in(shell, "Shell", "echo ran >> LOG", "");
        write_all("Line", &script, "", "");
        let (code, log, text) = run("clean", "Line");
        assert_eq!((code, log.as_str()), expected, "{shell}: {text}");
    }

    // The settings are there for each kind of target, also for one that does not build here.
    let text = std::fs::read_to_string(project.join("project.pbxproj")).expect("a project");
    let targets: String = [
        ("Gen", "Aggregate", "iphoneos"),
        ("Agg", "Aggregate", "auto"),
        ("Mac", "Native", "MacOSX"),
        ("TV", "Native", "appletvos"),
    ]
    .map(|(name, kind, sdk)| {
        let product = match kind {
            "Native" => "productType = \"com.apple.product-type.tool\";",
            _ => "",
        };
        format!(
            "{name} = {{isa = PBX{kind}Target; name = {name}; {product} buildConfigurationList = \
                 {name}0; }}; {name}0 = {{isa = XCConfigurationList; buildConfigurations = \
                 ({name}1); }}; {name}1 = {{isa = XCBuildConfiguration; name = Debug; \
                 buildSettings = {{SDKROOT = {sdk}; }}; }};"
        )
    })
    .concat();
    // Xcode opens this project too, and not the damaged one, which no file names.
    let copy = |name: &str, text: &str| {
        let project = project.with_file_name(name);
        std::fs::create_dir_all(&project).expect("a folder");
        std::fs::write(project.join("project.pbxproj"), text).expect("a project");
    };
    // Its configurations have other names.
    copy(
        "Other.xcodeproj",
        &text.replace("name = Debug;", "name = Custom;"),
    );
    copy("Alone.xcodeproj", "{");
    let other = "OTHER = {isa = PBXFileReference; path = Other.xcodeproj; sourceTree = \
                 SOURCE_ROOT; };";
    let text = text.replacen("objects = {", &format!("objects = {{ {other} {targets}"), 1);
    let text = text.replacen("children = (", "children = ( OTHER,", 1);
    std::fs::write(project.join("project.pbxproj"), text).expect("a project");
    let say = "echo \"$TARGET_NAME ${BUILT_PRODUCTS_DIR##*/}$MACH_O_TYPE$EXECUTABLE_NAME\" >> LOG";
    let own = "BlueprintIdentifier = \"6BFD88639D005F6C34CDE519\"";
    let of = |old: &str, new: &str| action("Of", say, "Any").replace(old, new);
    let project_of = action(
        "Of",
        "echo \"$PROJECT_NAME $CONFIGURATION\" >> LOG",
        "HelloiOS",
    );
    let sdk_of = action(
        "Of",
        "echo \"$PLATFORM_NAME.$SDK_NAME$PLATFORM_DIR$TARGETED_DEVICE_FAMILY\" >> LOG",
        "Mac",
    );
    let before = [
        of(own, "BlueprintIdentifier = \"Gen\""),
        of(own, "").replace("Any", "Mac"),
        of("BlueprintName = \"Any\"", ""),
        of(own, ""),
        of("HelloiOS.xcodeproj", "Gone.xcodeproj"),
        of("HelloiOS.xcodeproj", "Alone.xcodeproj"),
        of("ReferencedContainer", "Other"),
        project_of.replace("HelloiOS.xcodeproj", "Other.xcodeproj"),
        sdk_of.replace(own, ""),
        sdk_of.replace(own, "").replace("Mac", "TV"),
    ];
    write_all("Targets", &before.concat(), "", "");
    let (code, log, text) = run("clean", "Targets");
    let expected = "Gen Debug-iphoneos\nMac Debugmh_executeMac\nHelloiOS Debug-iphoneosmh_executeHelloiOS\n \n \n \n \n\
                    Other Release\nmacosx.\nappletvos.3\n";
    assert_eq!((code, log.as_str()), (Some(0), expected), "{text}");
    assert!(text.contains("there is no target 'Any'"), "{text}");
    assert!(
        text.contains("there is no project 'Gone.xcodeproj'"),
        "{text}"
    );

    // The ID also finds the target to build.
    let scheme = schemes.join("Good.xcscheme");
    let text = std::fs::read_to_string(&scheme).expect("a scheme");
    let name = "<BuildActionEntry><BuildableReference BuildableIdentifier=\"primary\" \
                BlueprintName = \"HelloiOS\"";
    for new in [own.to_string(), format!("{own} BlueprintName = \"Old\"")] {
        let new =
            format!("<BuildActionEntry><BuildableReference BuildableIdentifier=\"primary\" {new}");
        std::fs::write(&scheme, text.replace(name, &new)).expect("a scheme");
        let (code, _, text) = run("-showBuildSettings", "Good");
        assert_eq!(code, Some(0), "{text}");
        assert!(text.contains(" TARGET_NAME = HelloiOS\n"), "{text}");
    }
    // As in Xcode, an entry without its target is as one that is not there, and one can name a
    // target that has no product.
    let made = "BlueprintIdentifier = \"Gen\"";
    for (before, target) in [
        ("BlueprintIdentifier = \"GONE\"", "HelloiOS"),
        (made, "Gen"),
    ] {
        let new = format!(
            "<BuildActionEntry><BuildableReference BuildableIdentifier=\"primary\" {before} \
             ReferencedContainer = \"container:HelloiOS.xcodeproj\"/></BuildActionEntry>"
        );
        let new = text.replace("<BuildActionEntry>", &format!("{new}<BuildActionEntry>"));
        std::fs::write(&scheme, new).expect("a scheme");
        let (code, _, text) = run("-showBuildSettings", "Good");
        assert_eq!(code, Some(0), "{text}");
        assert!(
            text.contains(&format!(" TARGET_NAME = {target}\n")),
            "{text}"
        );
    }
    // The target or its project is not there, or nothing is for the action. No script runs.
    let for_nothing = "<BuildActionEntry buildForRunning = \"NO\" buildForTesting = \"NO\" \
                       buildForProfiling = \"NO\" buildForArchiving = \"NO\" \
                       buildForAnalyzing = \"NO\">";
    let gone = "<BuildActionEntry><BuildableReference BuildableIdentifier=\"primary\" \
                BlueprintName = \"Gone\"";
    let entry_of =
        |project| format!("{name} ReferencedContainer = \"container:{project}.xcodeproj\"");
    for (old, new, action, called) in [
        (name, gone, "-showBuildSettings", "build"),
        (name, gone, "build", "build"),
        (name, gone, "clean", "clean"),
        (
            &entry_of("HelloiOS"),
            &entry_of("Nowhere"),
            "build",
            "build",
        ),
        (
            "<BuildActionEntry>",
            "<BuildActionEntry buildForArchiving = \"NO\">",
            "archive",
            "archive",
        ),
        ("<BuildActionEntry>", for_nothing, "clean", "clean"),
    ] {
        assert!(text.contains(old), "{old}");
        std::fs::write(&scheme, text.replace(old, new)).expect("a scheme");
        let (code, log, text) = run(action, "Good");
        assert_eq!((code, log.as_str()), (Some(66), ""), "{text}");
        let message = format!("Scheme Good is not currently configured for the {called} action.");
        assert!(text.contains(&message), "{text}");
    }
    // Another project can have other configurations.
    let text_of_good = text;
    let other = text_of_good.replace(&entry_of("HelloiOS"), &entry_of("Other"));
    std::fs::write(&scheme, other).expect("a scheme");
    let (code, _, text) = run("-showBuildSettings", "Good");
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains(" CONFIGURATION = Release\n"), "{text}");
    let (_, _, errors) = run("build", "Good");
    assert!(errors.contains("/nowhere has no Swift Build"), "{errors}");
    // Each target counts, not only the first one. No script runs.
    let mac = "<BuildActionEntry><BuildableReference BuildableIdentifier=\"primary\" \
               BlueprintName = \"Mac\" \
               ReferencedContainer = \"container:HelloiOS.xcodeproj\"/></BuildActionEntry>\
               </BuildActionEntries>";
    let more = text_of_good.replace("</BuildActionEntries>", mac);
    std::fs::write(&scheme, more).expect("a scheme");
    let (code, log, errors) = run("build", "Good");
    assert_eq!((code, log.as_str()), (Some(64), ""), "{errors}");
    let message = "not for the SDK 'macosx' (in target 'Mac')";
    assert!(errors.contains(message), "{errors}");
    // Nothing is built for a clean, so one target for the destination is enough.
    let simulator = "generic/platform=iOS Simulator";
    let clean = || {
        let output = Command::new(binary())
            .args([
                "xcodebuild",
                "clean",
                "-scheme",
                "Good",
                "-destination",
                simulator,
            ])
            .arg("-project")
            .arg(&project)
            .env("PARON_SWIFT_BUILD", "/nowhere")
            .output()
            .expect("runs");
        let errors = String::from_utf8(output.stderr).expect("text");
        (output.status.code(), errors)
    };
    let (code, errors) = clean();
    assert_eq!(code, Some(0), "{errors}");
    let only_mac = text_of_good.replace(name, &name.replace("HelloiOS", "Mac"));
    std::fs::write(&scheme, only_mac).expect("a scheme");
    let (code, errors) = clean();
    assert_eq!(code, Some(70), "{errors}");
    // The app of the Run action decides alone.
    let run_mac = format!(
        "</BuildAction><LaunchAction><BuildableProductRunnable>{}</BuildableProductRunnable>\
         </LaunchAction>",
        "<BuildableReference BuildableIdentifier=\"primary\" BlueprintName = \"Mac\" \
         ReferencedContainer = \"container:HelloiOS.xcodeproj\"/>"
    );
    let started = text_of_good.replace("</BuildAction>", &run_mac);
    std::fs::write(&scheme, started).expect("a scheme");
    let (code, errors) = clean();
    assert_eq!(code, Some(70), "{errors}");
    // A target that makes no product stops nothing
    let aggregate = mac.replace("\"Mac\"", "\"Agg\"");
    let more = text_of_good.replace("</BuildActionEntries>", &aggregate);
    std::fs::write(&scheme, more).expect("a scheme");
    let (_, log, errors) = run("build", "Good");
    assert!(errors.contains("/nowhere has no Swift Build"), "{errors}");
    assert!(log.starts_with("1 "), "{log}");
    std::fs::write(&scheme, "<Scheme></Scheme>").expect("a scheme");
    let (code, _, errors) = run("-list", "Good");
    assert_eq!(code, Some(66), "{errors}");
    // No warning for a script that does not run.
    let after = of("HelloiOS.xcodeproj", "Gone.xcodeproj");
    write_all("Stopped", &action("Bad", "exit 1", ""), &after, "");
    let (code, _, text) = run("clean", "Stopped");
    assert_eq!(code, Some(65));
    assert!(!text.contains("Gone.xcodeproj"), "{text}");

    std::fs::write(schemes.join("Cut.xcscheme"), "<Scheme><BuildAction>").expect("a scheme");
    let (code, _, errors) = run("clean", "Cut");
    assert_eq!(code, Some(66));
    assert!(errors.contains("Cut.xcscheme"), "{errors}");

    std::fs::remove_dir_all(&folder).expect("it is there");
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
fn resources_reports_a_data_model_among_the_sources() {
    let dir = std::env::temp_dir().join("paron_cli_model/App.xcodeproj");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("project.pbxproj"),
        r#"{ objects = {
            A1 = {isa = PBXProject; mainGroup = G1; targets = (T1); buildConfigurationList = L1; };
            G1 = {isa = PBXGroup; children = (V1); sourceTree = "<group>"; };
            V1 = {isa = XCVersionGroup; path = Model.xcdatamodeld; sourceTree = "<group>"; };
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
    assert!(text.contains("Model.xcdatamodeld"), "got {text}");
    assert!(text.contains("needs `momc`"), "got {text}");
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
        r#"{"DisplayName": "iOS 99.0"}"#,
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

/// The codes are the ones of Xcode 27.2.
#[test]
fn an_unknown_target_or_sdk_stops_a_clean() {
    let project = fixtures().join("HelloiOS/HelloiOS.xcodeproj");
    let folder = std::env::temp_dir().join(format!("paron_clean_{}", std::process::id()));
    for (arguments, code, message) in [
        (&["-target", "Nope"][..], 65, "'Nope'"),
        (&["-scheme", "Nope"], 65, "'Nope'"),
        (
            &["-sdk", "/nowhere/No.sdk"],
            64,
            "SDK \"/nowhere/No.sdk\" cannot be located.",
        ),
        (&["-target", "HelloiOS"], 0, ""),
        (&[], 0, ""),
    ] {
        let output = Command::new(binary())
            .args(["xcodebuild", "clean", "-project"])
            .arg(&project)
            .arg("-derivedDataPath")
            .arg(&folder)
            .args(arguments)
            .output()
            .expect("runs");
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(code), "{arguments:?}: {error}");
        assert!(error.contains(message), "{error}");
    }
}
