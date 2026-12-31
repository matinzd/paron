//! `paron check`: what a build would stop at and what it would leave out.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// An empty folder of its own for a test.
fn temporary(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("paron_check_{name}"));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// Run `paron check` without Swift Build, and without an SDK where Xcode has none. Returns its exit code, its report and
/// its errors.
fn check(arguments: &[&str]) -> (Option<i32>, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_paron"))
        .arg("check")
        .args(arguments)
        .env("PARON_SWIFT_BUILD", "/nowhere")
        .env("XDG_DATA_HOME", "/nowhere")
        .env_remove("IPHONEOS_SDK")
        .env_remove("IPHONESIMULATOR_SDK")
        .output()
        .expect("runs");
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (
        output.status.code(),
        text(output.stdout),
        text(output.stderr),
    )
}

/// The items of a report under a heading.
fn items<'a>(report: &'a str, heading: &str) -> Vec<&'a str> {
    let Some((_, rest)) = report.split_once(&format!("\n{heading}\n\n* ")) else {
        return Vec::new();
    };
    let end = rest.find("\n\n").unwrap_or(rest.len());
    rest[..end].split("\n* ").collect()
}

const STOPS: &str = "These stop the build:";
const WARNINGS: &str = "These give a warning:";
const NOT_CHECKED: &str = "Not checked:";

/// Every file below a folder, with what is in it.
fn files(folder: &Path, all: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        match path.is_dir() {
            true => files(&path, all),
            false => {
                let bytes = std::fs::read(&path).unwrap();
                all.insert(path, bytes);
            }
        }
    }
}

/// A project with a target `App` that has these files, and the target `Other`, which `App` does
/// not need. Each phase is a line of a project file.
fn project(folder: &Path, files: &[(&str, &str)], more: &str) -> PathBuf {
    let mut objects = String::new();
    let (mut references, mut built) = (String::new(), String::new());
    for (index, (name, text)) in files.iter().enumerate() {
        let path = folder.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        // A catalogue is a folder, and so is a data model.
        let folders = [".xcassets", ".xcdatamodeld", ".xcmappingmodel"];
        let end = folders
            .iter()
            .find_map(|it| Some(name.find(it)? + it.len()));
        let name = &name[..end.unwrap_or(name.len())];
        objects += &format!(
            "F{index} = {{isa = PBXFileReference; path = \"{name}\"; sourceTree = \"<group>\"; }};
             B{index} = {{isa = PBXBuildFile; fileRef = F{index}; }};\n"
        );
        references += &format!("F{index}, ");
        built += &format!("B{index}, ");
    }
    let project = folder.join("App.xcodeproj");
    std::fs::create_dir_all(&project).unwrap();
    let text = format!(
        r#"{{ objects = {{ {objects} {more}
            A1 = {{isa = PBXProject; mainGroup = G1; targets = (T1, T2); buildConfigurationList = L1; }};
            G1 = {{isa = PBXGroup; children = ({references} F90); sourceTree = "<group>"; }};
            F90 = {{isa = PBXFileReference; path = Other.mlmodel; sourceTree = "<group>"; }};
            B90 = {{isa = PBXBuildFile; fileRef = F90; }};
            P1 = {{isa = PBXSourcesBuildPhase; files = ({built}); }};
            P2 = {{isa = PBXSourcesBuildPhase; files = (B90); }};
            P3 = {{isa = PBXShellScriptBuildPhase; name = Lint; files = (); shellPath = /bin/sh;
                   shellScript = "/bin/sh -c true; /usr/bin/env true; Tools/lint"; }};
            R1 = {{isa = PBXFileReference; path = App.app; sourceTree = BUILT_PRODUCTS_DIR; }};
            R2 = {{isa = PBXFileReference; path = Other.app; sourceTree = BUILT_PRODUCTS_DIR; }};
            T1 = {{isa = PBXNativeTarget; name = App; buildPhases = (P1, P3); productReference = R1;
                   buildConfigurationList = L1; productType = "com.apple.product-type.application"; }};
            T2 = {{isa = PBXNativeTarget; name = Other; buildPhases = (P2); productReference = R2;
                   buildConfigurationList = L1; productType = "com.apple.product-type.application"; }};
            L1 = {{isa = XCConfigurationList; buildConfigurations = (C1); }};
            C1 = {{isa = XCBuildConfiguration; name = Debug; buildSettings = {{ SDKROOT = iphoneos;
                   IPHONEOS_DEPLOYMENT_TARGET = 17.0; ENABLE_ADDRESS_SANITIZER = YES; }}; }};
        }}; rootObject = A1; }}"#
    );
    std::fs::write(project.join("project.pbxproj"), text).unwrap();
    project
}

/// Two scenes, each with a view that nobody knows.
const STORYBOARD: &str = r#"<document type="com.apple.InterfaceBuilder3.CocoaTouch.Storyboard.XIB"
    initialViewController="V-1"><scenes>
    <scene><objects>
      <viewController id="V-1"><view key="view" id="W-1"><subviews>
        <firstView id="D-1"/><secondView id="D-2"/></subviews></view>
        <connections><segue destination="V-2" kind="show" identifier="next" id="S-1"/></connections>
      </viewController>
    </objects></scene>
    <scene><objects>
      <viewController id="V-2"><view key="view" id="W-2"><subviews><thirdView id="D-3"/></subviews></view>
      </viewController>
    </objects></scene></scenes></document>"#;

/// `MOMC_NO_WARNINGS` and the like are settings of the project.
#[test]
fn a_data_model_is_checked_as_the_build_compiles_it() {
    let folder = temporary("data_model");
    let model = r#"<model type="com.apple.IDECoreDataModeler.DataModel"><entity name="A">
        <relationship name="b" destinationEntity="A"/>PART</entity></model>"#;
    let name = "Store.xcdatamodeld/Store.xcdatamodel/contents";
    let report = |part: &str| {
        let project = project(&folder, &[(name, &model.replace("PART", part))], "");
        let project = project.to_str().unwrap();
        check(&["-project", project, "-target", "App"]).1
    };
    let good = report("");
    let place = "Store.xcdatamodeld/Store.xcdatamodel";
    let warning = format!("{place}:A.b: warning: A.b should have an inverse");
    assert!(items(&good, WARNINGS).contains(&&*warning), "{good}");
    assert_eq!(items(&good, STOPS), [""; 0], "{good}");
    let bad = report(r#"<fetchedProperty name="c"/>"#);
    let errors = items(&bad, STOPS);
    assert_eq!(errors.len(), 1, "{bad}");
    assert!(errors[0].starts_with(place), "{bad}");
    assert!(errors[0].contains("fetchedProperty"), "{bad}");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_mapping_model_is_checked_as_the_build_compiles_it() {
    let folder = temporary("mapping_model");
    let name = "Shop.xcmappingmodel/xcmapping.xml";
    let shop = fixtures().join("CoreData/MappingModels").join(name);
    let shop = std::fs::read_to_string(shop).unwrap();
    let report = |text: &str| {
        let project = project(&folder, &[(name, text)], "");
        let project = project.to_str().unwrap();
        check(&["-project", project, "-target", "App"]).1
    };
    let good = report(&shop);
    assert_eq!(items(&good, STOPS), [""; 0], "{good}");
    let bad = report(&shop.replace("$source.customer", "$source.customer + 1"));
    let errors = items(&bad, STOPS);
    assert_eq!(errors.len(), 1, "{bad}");
    assert!(errors[0].starts_with("Shop.xcmappingmodel"), "{bad}");
    assert!(errors[0].contains("$source.customer + 1"), "{bad}");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_report_has_all_problems_of_a_target_at_once() {
    let folder = temporary("all");
    let strings = r#"{"sourceLanguage": "en", "version": "1.0", "strings": {"files": {"localizations":
        {"en": {"stringUnit": {"state": "new", "value": "%#@x@"}, "substitutions": {"x": {
            "stringUnit": {"state": "new", "value": "%arg files"}}}}}}}}"#;
    let sources = [
        ("Main.storyboard", STORYBOARD),
        (
            "LaunchScreen.storyboard",
            &STORYBOARD.replace("<document ", "<document launchScreen=\"YES\" "),
        ),
        ("Texts.xcstrings", strings),
        ("Sleep.mlmodel", ""),
        ("Intents.swift", "import AppIntents\n"),
        ("Damaged.xcassets/A.imageset/Contents.json", "{"),
    ];
    let project = project(&folder, &sources, "");
    // The header of a program for macOS.
    let numbers = [0xfeed_facf_u32, 0x0100_000c, 0, 2, 1, 24, 0, 0, 0x32, 24, 1];
    let mut program: Vec<u8> = numbers.into_iter().flat_map(u32::to_le_bytes).collect();
    program.resize(56, 0);
    std::fs::create_dir_all(folder.join("Tools")).unwrap();
    std::fs::write(folder.join("Tools/lint"), program).unwrap();
    let (mut before, mut after) = (BTreeMap::new(), BTreeMap::new());
    files(&folder, &mut before);

    let project = project.to_str().unwrap();
    let (code, report, errors) = check(&["-project", project, "-target", "App"]);

    assert_eq!((code, errors.as_str()), (Some(65), ""), "{report}");
    let stops = items(&report, STOPS);
    for expected in [
        "Main.storyboard: <firstView> ",
        "Main.storyboard: <secondView> ",
        "Main.storyboard: <thirdView> ",
        "Texts.xcstrings: A substitution that is no plural is not supported (en: files|==|",
        "Sleep.mlmodel needs `coremlc`",
        "Damaged.xcassets/A.imageset",
    ] {
        let count = stops.iter().filter(|it| it.starts_with(expected)).count();
        assert_eq!(count, 1, "{expected}: {report}");
    }
    assert_eq!(stops.len(), 6, "{report}");
    let warnings = items(&report, WARNINGS);
    for expected in [
        "ENABLE_ADDRESS_SANITIZER is not used: ",
        "LaunchScreen.storyboard: <firstView> ",
        "Intents.swift: ",
        "these programs are for a Mac, and Linux cannot run them",
    ] {
        let has = warnings.iter().any(|it| it.starts_with(expected));
        assert!(has, "{expected}: {report}");
    }
    let program = "\n    Tools/lint (in script 'Lint' of target 'App')\n";
    assert_eq!(report.matches("(in script").count(), 1, "{report}");
    assert!(report.contains(program), "{report}");
    // Nobody else has this folder, and the other target is not in this build.
    assert!(!report.contains(folder.to_str().unwrap()), "{report}");
    assert!(!report.contains("Other"), "{report}");
    files(&folder, &mut after);
    assert!(before == after, "the check changed a file");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn the_swift_packages_are_named_as_not_checked() {
    let folder = temporary("packages");
    let package = r#"
        K1 = {isa = XCRemoteSwiftPackageReference; repositoryURL = "https://example.com/a";
              requirement = {kind = exactVersion; version = 1.0.0; }; };
        K2 = {isa = XCSwiftPackageProductDependency; package = K1; productName = A; };"#;
    let project = project(&folder, &[], package);
    let changes = [
        (
            "mainGroup = G1;",
            "mainGroup = G1; packageReferences = (K1);",
        ),
        (
            "name = App;",
            "name = App; packageProductDependencies = (K2);",
        ),
    ];
    change(&project, &changes);
    let (code, report, _) = check(&["-project", project.to_str().unwrap(), "-target", "App"]);
    assert_eq!(code, Some(0), "{report}");
    let packages = "the Swift packages, which a build downloads";
    assert_eq!(items(&report, NOT_CHECKED), [packages], "{report}");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn the_examples_have_nothing_that_stops_a_build() {
    let mut count = 0;
    for entry in std::fs::read_dir(fixtures()).unwrap() {
        let folder = entry.unwrap().path();
        let name = folder.file_name().unwrap().to_str().unwrap();
        let project = folder.join(format!("{name}.xcodeproj"));
        if !project.is_dir() {
            continue;
        }
        let (code, report, errors) =
            check(&["-project", project.to_str().unwrap(), "-target", name]);
        assert_eq!((code, errors.as_str()), (Some(0), ""), "{report}");
        assert!(report.starts_with(&format!("{name} (")), "{report}");
        assert!(
            report.contains("\nNothing here stops the build."),
            "{report}"
        );
        count += 1;
    }
    assert!(count > 8, "only {count} examples");
}

#[test]
fn a_workspace_is_checked_by_its_scheme() {
    let workspace = fixtures().join("HelloPods/HelloPods.xcworkspace");
    let workspace = workspace.to_str().unwrap();
    let (code, report, errors) = check(&["-workspace", workspace, "-scheme", "HelloPods"]);
    assert_eq!((code, errors.as_str()), (Some(0), ""), "{report}");
    assert!(report.starts_with("HelloPods ("), "{report}");

    // The names in the report start at the folder of the workspace.
    let folder = temporary("workspace");
    std::fs::create_dir(folder.join("Inside")).unwrap();
    project(
        &folder.join("Inside"),
        &[("Main.storyboard", STORYBOARD)],
        "",
    );
    let workspace = folder.join("W.xcworkspace");
    std::fs::create_dir(&workspace).unwrap();
    let contents = "<Workspace><FileRef location = \"group:Inside/App.xcodeproj\"/></Workspace>";
    std::fs::write(workspace.join("contents.xcworkspacedata"), contents).unwrap();
    let (_, report, errors) = check(&["-workspace", workspace.to_str().unwrap(), "-scheme", "App"]);
    let stops = items(&report, STOPS);
    let is_short = |it: &&str| it.starts_with("Inside/Main.storyboard: ");
    assert_eq!(stops.len(), 3, "{report}{errors}");
    assert!(stops.iter().all(is_short), "{report}");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// It is enough that one target of the scheme is signed.
#[test]
fn a_signing_file_that_is_not_there_stops_a_build() {
    let folder = temporary("signing");
    let more = "L2 = {isa = XCConfigurationList; buildConfigurations = (C2); };
        C2 = {isa = XCBuildConfiguration; name = Debug; buildSettings = { SDKROOT = iphoneos;
              \"CODE_SIGNING_ALLOWED[sdk=iphoneos*]\" = NO; }; };";
    let project = project(&folder, &[], more);
    let of_app = "productReference = R1;
                   buildConfigurationList = L1;";
    change(&project, &[(of_app, &of_app.replace("L1", "L2"))]);
    let entry = |name: &&str| {
        format!(
            "<BuildActionEntry buildForRunning = \"YES\"><BuildableReference \
             BlueprintName = \"{name}\" ReferencedContainer = \"container:App.xcodeproj\"/>\
             </BuildActionEntry>"
        )
    };
    let schemes = project.join("xcshareddata/xcschemes");
    std::fs::create_dir_all(&schemes).unwrap();
    let errors = |targets: &[&str]| {
        let entries: String = targets.iter().map(entry).collect();
        let scheme = format!(
            "<Scheme><BuildAction><BuildActionEntries>{entries}</BuildActionEntries></BuildAction>\
             </Scheme>"
        );
        std::fs::write(schemes.join("S.xcscheme"), scheme).unwrap();
        let project = project.to_str().unwrap();
        let options = ["-sdk", "iphoneos", "--profile", "no/me.mobileprovision"];
        let (_, report, errors) =
            check(&[&["-project", project, "-scheme", "S"], &options[..]].concat());
        assert!(report.starts_with(&targets.join(", ")), "{report}{errors}");
        let items = items(&report, STOPS).into_iter();
        let own = items.filter(|it| it.starts_with("cannot read the file of"));
        own.map(str::to_string).collect::<Vec<_>>()
    };
    let expected = "cannot read the file of --profile, no/me.mobileprovision: No such file or \
                    directory (os error 2)";
    assert_eq!(errors(&["App", "Other"]), [expected]);
    assert_eq!(errors(&["Other"]), [expected]);
    assert!(errors(&["App"]).is_empty());
    std::fs::remove_dir_all(&folder).unwrap();
}

/// The settings of a target can need the SDK, and they say whether a build signs it.
#[test]
fn a_wrong_sdk_does_not_hide_a_wrong_signing_file() {
    let project = fixtures().join("HelloiOS/HelloiOS.xcodeproj");
    let project = project.to_str().unwrap();
    let errors = |more: &[&str]| {
        let options = [
            "-project", project, "-target", "HelloiOS", "-sdk", "iphoneos",
        ];
        let wrong = ["--sdk-root", "/nowhere", "--profile", "/nowhere/profile"];
        let (code, report, _) = check(&[&options[..], &wrong, more].concat());
        assert_eq!(code, Some(65), "{report}");
        let items = items(&report, STOPS);
        items.into_iter().map(str::to_string).collect::<Vec<_>>()
    };
    let sdk = "/nowhere is not an SDK: it has no SDKSettings.json";
    let profile = "cannot read the file of --profile, /nowhere/profile: No such file or directory \
                   (os error 2)";
    assert_eq!(errors(&[]), [sdk, profile]);
    assert_eq!(errors(&["CODE_SIGNING_ALLOWED=NO"]), [sdk]);
}

#[test]
fn only_a_build_or_an_archive_can_be_checked() {
    let project = fixtures().join("HelloiOS/HelloiOS.xcodeproj");
    let project = project.to_str().unwrap();
    let options = ["-project", project, "-target", "HelloiOS"];
    let with = |word: &'static str| [&options[..], &[word]].concat();
    assert_eq!(check(&with("archive")).0, Some(0));
    for word in ["test", "clean", "-definitely-not-an-option"] {
        let (code, report, errors) = check(&with(word));
        assert_ne!(code, Some(0), "{word}");
        assert_eq!(report, "", "{word}");
        assert!(errors.starts_with("paron check: "), "{word}: {errors}");
    }
}

/// Measured with Xcode 27.2: the path is made short before the disk is asked.
#[test]
fn a_path_through_a_symbolic_link_goes_back_to_the_folder_of_the_link() {
    let folder = temporary("through_link");
    std::fs::create_dir_all(folder.join("Elsewhere/Package")).unwrap();
    std::fs::write(folder.join("Elsewhere/Main.storyboard"), "").unwrap();
    std::os::unix::fs::symlink("Elsewhere/Package", folder.join("Link")).unwrap();
    let project = project(&folder, &[("Main.storyboard", STORYBOARD)], "");
    let path = (
        "path = \"Main.storyboard\"",
        "path = \"Link/../Main.storyboard\"",
    );
    change(&project, &[path]);
    let (_, report, _) = check(&["-project", project.to_str().unwrap(), "-target", "App"]);
    // The file of this name in the other folder is empty.
    let stops = items(&report, STOPS);
    assert_eq!(stops.len(), 3, "{report}");
    assert!(
        stops.iter().all(|it| it.starts_with("Main.storyboard: ")),
        "{report}"
    );
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Measured with Xcode 27.2: the folder of a project is the real one, also when the link is the project.
#[test]
fn a_project_behind_a_symbolic_link_starts_from_its_real_folder() {
    let folder = temporary("behind_link");
    std::fs::create_dir_all(folder.join("Elsewhere/Package")).unwrap();
    std::fs::create_dir_all(folder.join("Links")).unwrap();
    let project = project(
        &folder.join("Elsewhere/Package"),
        &[("Main.storyboard", STORYBOARD)],
        "",
    );
    change(
        &project,
        &[(
            "path = \"Main.storyboard\"",
            "path = \"../Main.storyboard\"",
        )],
    );
    let name = project.file_name().unwrap();
    std::fs::rename(
        folder.join("Elsewhere/Package/Main.storyboard"),
        folder.join("Elsewhere/Main.storyboard"),
    )
    .unwrap();
    let link = |to: &Path, at: PathBuf| std::os::unix::fs::symlink(to, at).unwrap();
    link(&folder.join("Elsewhere/Package"), folder.join("Link"));
    link(&project, folder.join("Links").join(name));
    // The files of this name beside the links are empty.
    std::fs::write(folder.join("Main.storyboard"), "").unwrap();
    for path in [
        project.clone(),
        folder.join("Link").join(name),
        folder.join("Links").join(name),
        folder.join("Links").join(name).join(""),
    ] {
        let (_, report, _) = check(&["-project", path.to_str().unwrap(), "-target", "App"]);
        let stops = items(&report, STOPS);
        assert_eq!(stops.len(), 3, "{}: {report}", path.display());
        let is_short = |it: &&str| it.starts_with("../Main.storyboard: ");
        assert!(stops.iter().all(is_short), "{}: {report}", path.display());
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Change the project file.
fn change(project: &Path, changes: &[(&str, &str)]) {
    let file = project.join("project.pbxproj");
    let mut text = std::fs::read_to_string(&file).unwrap();
    for (old, new) in changes {
        assert!(text.contains(old), "no {old}");
        text = text.replace(old, new);
    }
    std::fs::write(&file, text).unwrap();
}

#[test]
fn a_file_that_a_build_does_not_compile_is_no_problem() {
    let folder = temporary("unused");
    let sources = [("Sleep.mlmodel", ""), ("Main.storyboard", STORYBOARD)];
    let rule = r#"U1 = {isa = PBXBuildRule; fileType = pattern.proxy; filePatterns = "*.mlmodel";
        compilerSpec = com.apple.compilers.proxy.script; outputFiles = (); script = "true"; };"#;
    let project = project(&folder, &sources, rule);
    let arguments = ["-project", project.to_str().unwrap(), "-target", "App"];
    let stops = |changes: &[(&str, &str)]| {
        let file = project.join("project.pbxproj");
        let text = std::fs::read_to_string(&file).unwrap();
        change(&project, changes);
        let (_, report, errors) = check(&arguments);
        std::fs::write(&file, text).unwrap();
        assert_eq!(errors, "");
        let items = items(&report, STOPS).into_iter();
        items
            .map(|it| it.split(' ').next().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    let storyboard = ["Main.storyboard:"; 3];
    assert_eq!(stops(&[]), [&["Sleep.mlmodel"], &storyboard[..]].concat());
    // The project has its own program for it.
    let with_rule = ("name = App;", "name = App; buildRules = (U1);");
    assert_eq!(stops(&[with_rule]), storyboard);
    // It is only in the app for a Mac.
    let for_mac = (
        "fileRef = F0;",
        "fileRef = F0; platformFilter = maccatalyst;",
    );
    assert_eq!(stops(&[for_mac]), storyboard);
    let for_ios = ("fileRef = F0;", "fileRef = F0; platformFilter = ios;");
    assert_eq!(stops(&[for_ios]), stops(&[]));
    let left_out = (
        "SDKROOT = iphoneos;",
        "SDKROOT = iphoneos; EXCLUDED_SOURCE_FILE_NAMES = \"*.storyboard\";",
    );
    assert_eq!(stops(&[left_out]), ["Sleep.mlmodel"]);
    let only_one = (
        "SDKROOT = iphoneos;",
        "SDKROOT = iphoneos; EXCLUDED_SOURCE_FILE_NAMES = \"*\"; \
         INCLUDED_SOURCE_FILE_NAMES = \"*.mlmodel\";",
    );
    assert_eq!(stops(&[only_one]), ["Sleep.mlmodel"]);
    // A file beside the folder of the project.
    let outside = ("path = \"Sleep.mlmodel\"", "path = \"../Sleep.mlmodel\"");
    assert_eq!(stops(&[outside])[0], "../Sleep.mlmodel");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_target_that_paron_cannot_build_is_named() {
    let folder = temporary("targets");
    let project = project(&folder, &[], "");
    let arguments = ["-project", project.to_str().unwrap(), "-target", "App"];
    let needs_other = [
        ("name = App;", "name = App; dependencies = (D1);"),
        (
            "A1 = {isa = PBXProject;",
            "D1 = {isa = PBXTargetDependency; target = T2; }; A1 = {isa = PBXProject;",
        ),
    ];
    change(&project, &needs_other);
    change(
        &project,
        &[("DEPLOYMENT_TARGET = 17.0", "DEPLOYMENT_TARGET = 14.0")],
    );
    let (code, report, _) = check(&arguments);
    assert_eq!(code, Some(65), "{report}");
    let expected = "these deployment targets are too old. The SDK of Xcode 27 is for iOS 15.0 and \
                    newer:\n    14.0 (in target 'App')\n    14.0 (in target 'Other')";
    assert!(items(&report, STOPS).contains(&expected), "{report}");

    let tool = "name = Other; productType = \"com.apple.product-type.tool\";";
    change(
        &project,
        &[("DEPLOYMENT_TARGET = 14.0", "DEPLOYMENT_TARGET = 15.0")],
    );
    let file = project.join("project.pbxproj");
    let text = std::fs::read_to_string(&file).unwrap();
    let (before, other) = text.split_once("name = Other;").unwrap();
    let other = other.replacen(
        "productType = \"com.apple.product-type.application\";",
        "",
        1,
    );
    std::fs::write(&file, [before, tool, &other].concat()).unwrap();
    let (code, report, _) = check(&arguments);
    assert_eq!(code, Some(65), "{report}");
    let expected = "the target 'Other' is for the command line, which is not supported";
    assert_eq!(items(&report, STOPS), [expected], "{report}");
    std::fs::remove_dir_all(&folder).unwrap();
}
