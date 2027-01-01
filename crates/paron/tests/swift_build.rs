//! Build the example projects.
//!
//! This needs Swift Build and the SDK of the simulator, which is not free to share. Without them
//! the tests say so and pass. `docs/SWIFT_BUILD.md` says how to run them.

use std::collections::{BTreeMap, BTreeSet};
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
    let ready = folder.join("swbuild").is_file()
        && paron::ios::IosSdk::discover_simulator(None)
            .unwrap()
            .is_some();
    if !ready {
        eprintln!("skipping: no Swift Build, or no SDK of the simulator");
    }
    ready
}

/// An empty folder that only this run uses.
fn temporary(name: &str) -> PathBuf {
    let name = format!("paron_engine_{name}_{}", std::process::id());
    let folder = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn build(project: &Path, name: &str, out: &Path) -> Output {
    build_command(project, name, out).output().unwrap()
}

fn build_command(project: &Path, name: &str, out: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_paron"));
    command
        .args(["xcodebuild", "build", "-quiet", "-sdk", "iphonesimulator"])
        .args(["-configuration", "Debug", "-target", name])
        .arg("-project")
        .arg(project.join(format!("{name}.xcodeproj")))
        .arg("-derivedDataPath")
        .arg(out)
        // Without a scheme, Xcode writes the index of a package into the project.
        .arg("COMPILER_INDEX_STORE_ENABLE=NO");
    command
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

/// Xcode makes the list on a Mac, where `paron` calls it, and Swift Build on Linux.
#[test]
fn an_app_has_the_files_that_xcode_gives_it() {
    let has_xcode = cfg!(target_os = "macos")
        && paron::ios::IosSdk::discover_simulator(None)
            .unwrap()
            .is_some();
    if !has_xcode && !is_ready() {
        return;
    }
    let out = temporary("files");
    let expected = std::fs::read_to_string(fixtures().join("SwiftBuild/files.txt")).unwrap();
    for app in expected.split("\n\n") {
        let (name, expected) = app.split_once(":\n").unwrap();
        let _ = std::fs::remove_dir_all(&out);
        let output = build(&fixtures().join(name), name, &out);
        assert!(output.status.success(), "{name}: {output:?}");
        if name == "HelloFrameworks" {
            // The library for `Span` is there, and is signed once more.
            let output = build(&fixtures().join(name), name, &out);
            assert!(output.status.success(), "{name}, again: {output:?}");
        }
        let products = out.join("Build/Products/Debug-iphonesimulator");
        let files = files_of(&products.join(format!("{name}.app")));
        let files = files.iter().filter_map(|it| it.to_str());
        // Xcode adds a copy of a data model that loads faster, and a model for the phrases of App
        // Shortcuts (docs/LIMITATIONS.md).
        let only_xcode = [".omo", ".ssu.yaml", "/nlu.lzfse", ".version"];
        let files = files.filter(|it| !only_xcode.iter().any(|end| it.ends_with(end)));
        let files: Vec<_> = files.collect();
        assert_eq!(files.join("\n"), expected.trim_end(), "{name}");
    }
    std::fs::remove_dir_all(&out).unwrap();
}

/// Xcode wrote `HelloRealistic.xcproj`, from the project in the older format.
#[test]
fn both_formats_of_a_project_make_the_same_app() {
    if !is_ready() {
        return;
    }
    let folder = temporary("formats");
    let project = folder.join("HelloRealistic");
    copy_example("HelloRealistic", &project);
    let out = folder.join("made");
    let make = || {
        let _ = std::fs::remove_dir_all(&out);
        // Swift Build writes the keys of the Info.plist in another order each time, and a signature
        // has the hash of that file.
        let mut command = build_command(&project, "HelloRealistic", &out);
        let output = command.arg("CODE_SIGNING_ALLOWED=NO").output().unwrap();
        assert!(output.status.success(), "{output:?}");
        let app = out.join("Build/Products/Debug-iphonesimulator/HelloRealistic.app");
        let mut files = BTreeMap::new();
        for name in files_of(&app) {
            let contents = std::fs::read(app.join(&name)).unwrap();
            files.insert(name, contents);
        }
        let info = files.remove(Path::new("Info.plist")).unwrap();
        (in_order(&parse_any(&info).unwrap()), files)
    };
    let (older_info, older) = make();
    let inside = project.join("HelloRealistic.xcodeproj");
    std::fs::remove_file(inside.join("project.pbxproj")).unwrap();
    let new = fixtures().join("SwiftBuild/HelloRealistic.xcproj");
    std::fs::copy(new, inside.join("project.xcproj")).unwrap();
    let (new_info, new) = make();
    assert_eq!(new_info, older_info);
    assert!(new.keys().eq(older.keys()), "{:?}", new.keys());
    let other = new.iter().filter(|(name, it)| older[*name] != **it);
    let other: Vec<_> = other.map(|it| it.0).collect();
    assert!(other.is_empty(), "{other:?}");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// The compiler writes the names of a build into the Info.plist first. Linux often has another `cc`.
#[test]
fn an_info_plist_can_have_names_for_the_preprocessor() {
    if !is_ready() {
        return;
    }
    let (project, out) = (temporary("preprocess"), temporary("preprocess_out"));
    copy_example("HelloRealistic", &project);
    let info = project.join("Info.plist");
    let text = std::fs::read_to_string(&info).unwrap();
    let name = "$(PRODUCT_NAME)";
    assert!(text.contains(name));
    let text = text.replace(name, "\n#if IS_TEST\nSHOWN_NAME\n#endif\n");
    std::fs::write(&info, text).unwrap();
    let mut command = build_command(&project, "HelloRealistic", &out);
    command.arg("INFOPLIST_PREPROCESS=YES");
    command.arg("INFOPLIST_PREPROCESSOR_DEFINITIONS=IS_TEST=1 SHOWN_NAME=Hammer");
    let output = command.output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let app = out.join("Build/Products/Debug-iphonesimulator/HelloRealistic.app");
    let info = parse_any(&std::fs::read(app.join("Info.plist")).unwrap()).unwrap();
    let info = in_order(&info);
    assert!(
        info.contains("Hammer") && !info.contains("SHOWN_NAME"),
        "{info}"
    );
    std::fs::remove_dir_all(&project).unwrap();
    std::fs::remove_dir_all(&out).unwrap();
}

/// A property list as text, with its keys in the order of their names.
fn in_order(value: &Plist) -> String {
    match value {
        Plist::Dict(entries) => {
            let entries = entries
                .entries()
                .iter()
                .map(|(key, it)| (key, in_order(it)));
            format!("{:?}", entries.collect::<BTreeMap<_, _>>())
        }
        Plist::Array(items) => format!("{:?}", items.iter().map(in_order).collect::<Vec<_>>()),
        other => format!("{other:?}"),
    }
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
    let out = temporary("error");
    let project = out.join("HelloIOSObjC");
    copy_example("HelloIOSObjC", &project);
    let source = project.join("Sources/main.m");
    let mut code = std::fs::read_to_string(&source).unwrap();
    let line = code.lines().count() + 1;
    code += "int broken(void) { return missing; }\n";
    std::fs::write(&source, code).unwrap();

    let output = build(&project, "HelloIOSObjC", &out.join("made"));
    assert_eq!(output.status.code(), Some(65));
    let text = String::from_utf8(output.stdout).unwrap();
    let source = source.display();
    let expected = format!("{source}:{line}:27: error: use of undeclared identifier 'missing'\n");
    assert!(text.contains(&expected), "{text}");
    let errors = String::from_utf8(output.stderr).unwrap();
    // Swift Build sometimes crashes, and the build then starts once more (docs/SWIFT_BUILD.md).
    let again = "so paron starts Swift Build once more\n";
    let errors = errors.split_once(again).map_or(&*errors, |it| it.1);
    assert_eq!(errors, "** BUILD FAILED **\n\n");
    std::fs::remove_dir_all(&out).unwrap();
}

/// Nothing names the engine here.
#[test]
fn a_workspace_builds_the_projects_of_its_scheme() {
    if !is_ready() {
        return;
    }
    let folder = temporary("workspace");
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

/// Measured with Xcode 27.2. One folder for all products lets the app find its library.
#[test]
fn each_project_without_the_configuration_takes_its_own_default() {
    if !is_ready() {
        return;
    }
    let folder = temporary("configurations");
    copy_example("SwiftBuild/TwoProjects", &folder);
    for (project, name, default) in [
        ("TwoProjects", "Other", "Release"),
        ("Lib/Lib", "Debug", "Debug"),
    ] {
        let path = folder.join(format!("{project}.xcodeproj/project.pbxproj"));
        let text = std::fs::read_to_string(&path).unwrap();
        let says = r#"INFOPLIST_KEY_NSHumanReadableCopyright = "$(CONFIGURATION)";"#;
        let default = format!("defaultConfigurationName = {default};");
        let changed = text
            .replace("name = Debug;", &format!("name = {name};"))
            .replace("defaultConfigurationName = Release;", &default)
            .replace("MARKETING_VERSION = 1.0;", says);
        assert_ne!(text, changed);
        std::fs::write(path, changed).unwrap();
    }
    let products = folder.join("products");
    let build = |container: &str, file: &str, how: &str, given: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_paron"))
            .args(["xcodebuild", "-sdk", "iphonesimulator", "-quiet"])
            .args([how, "TwoProjects", "-configuration", given, container])
            .arg(folder.join(file))
            .arg(format!("CONFIGURATION_BUILD_DIR={}", products.display()))
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let warning = format!("the project TwoProjects has no configuration '{given}'");
        assert!(String::from_utf8_lossy(&output.stderr).contains(&warning));
        ["TwoProjects.app", "Words.framework"].map(|product| {
            let info = std::fs::read(products.join(product).join("Info.plist")).unwrap();
            let Plist::Dict(info) = parse_any(&info).unwrap() else {
                panic!("{product} has no dictionary");
            };
            let said = info.get("NSHumanReadableCopyright").unwrap();
            said.as_str_value().unwrap().to_string()
        })
    };
    let with_scheme = build("-workspace", "TwoProjects.xcworkspace", "-scheme", "Debug");
    assert_eq!(with_scheme, ["Release", "Debug"]);
    let with_target = build("-project", "TwoProjects.xcodeproj", "-target", "Nope");
    assert_eq!(with_target, ["Release", "Debug"]);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Measured with Xcode 27.2. The app is built as `Release`, its default, and so are the packages.
#[test]
fn an_app_finds_its_packages_without_the_configuration() {
    if !is_ready() {
        return;
    }
    let folder = temporary("configuration_of_packages");
    copy_example("SwiftBuild/Packages", &folder);
    let output = Command::new(env!("CARGO_BIN_EXE_paron"))
        .args(["xcodebuild", "-sdk", "iphonesimulator", "-quiet"])
        .args(["-target", "Packages", "-configuration", "Nope", "-project"])
        .arg(folder.join("Packages.xcodeproj"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// The message is the one of Xcode.
#[test]
fn a_lost_target_of_another_project_stops_only_the_target_that_needs_it() {
    if !is_ready() {
        return;
    }
    let folder = temporary("lost");
    copy_example("SwiftBuild/TwoProjects", &folder);
    let project = folder.join("TwoProjects.xcodeproj/project.pbxproj");
    let text = std::fs::read_to_string(&project).unwrap();
    let lost = text
        .replace("remoteGlobalIDString = BB", "remoteGlobalIDString = CC")
        .replace("remoteInfo = Words", "remoteInfo = Nope");
    assert_ne!(text, lost);
    std::fs::write(&project, lost).unwrap();
    let run = |scheme: &str| {
        Command::new(env!("CARGO_BIN_EXE_paron"))
            .args(["xcodebuild", "-sdk", "iphonesimulator", "-quiet"])
            .args(["-scheme", scheme, "-workspace"])
            .arg(folder.join("TwoProjects.xcworkspace"))
            .output()
            .unwrap()
    };
    let output = run("Words");
    assert!(output.status.success(), "{output:?}");
    let output = run("TwoProjects");
    assert!(!output.status.success(), "{output:?}");
    let said = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    let message = "error: This Copy Files build phase contains a reference to a missing file \
                   'Words.framework'. (in target 'TwoProjects' from project 'TwoProjects')";
    assert!(said.contains(message), "{said}");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// The scripts of CocoaPods copy the frameworks into one app, and compile and copy the resources of
/// the pod into the other. Xcode makes the lists on a Mac.
#[test]
fn the_scripts_of_cocoapods_fill_an_app() {
    let has_xcode = cfg!(target_os = "macos")
        && paron::ios::IosSdk::discover_simulator(None)
            .unwrap()
            .is_some();
    if !has_xcode && !is_ready() {
        return;
    }
    let folder = temporary("pods");
    copy_example("HelloPods", &folder);
    for (scheme, expected) in [
        (
            "HelloPods",
            &[
                "Frameworks/Greeting.framework/Card.nib",
                "Frameworks/Greeting.framework/Greeting",
                "Frameworks/Greeting.framework/Info.plist",
                "Frameworks/Greeting.framework/_CodeSignature/CodeResources",
                "Frameworks/Greeting.framework/words.txt",
                "HelloPods",
                "Info.plist",
                "PkgInfo",
                "_CodeSignature/CodeResources",
            ][..],
        ),
        (
            "HelloStaticPods",
            &[
                "Card.nib",
                "HelloStaticPods",
                "Info.plist",
                "PkgInfo",
                "_CodeSignature/CodeResources",
                "words.txt",
            ],
        ),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_paron"))
            .args(["xcodebuild", "build", "-quiet", "-scheme", scheme])
            .args(["-destination", "generic/platform=iOS Simulator"])
            .arg("-workspace")
            .arg(folder.join("HelloPods.xcworkspace"))
            .arg("-derivedDataPath")
            .arg(folder.join("made"))
            .output()
            .unwrap();
        assert!(output.status.success(), "{scheme}: {output:?}");
        let products = folder.join("made/Build/Products/Debug-iphonesimulator");
        let files = files_of(&products.join(format!("{scheme}.app")));
        let files = files.iter().filter_map(|it| it.to_str());
        // The picture is in `Assets.car` or a file of its own, and Xcode has two libraries for
        // its previews.
        let (pictures, files): (Vec<_>, Vec<_>) = files
            .filter(|it| !it.ends_with(".dylib"))
            .partition(|it| it.ends_with(".png") || it.ends_with(".car"));
        assert_eq!(files, expected, "{scheme}");
        assert_eq!(pictures.len(), 1, "{scheme}: {pictures:?}");
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Xcode 27.2 gives these names to the same files. It keeps the name of a file that the project lists,
/// and writes all others with accents of their own.
#[test]
fn a_resource_has_the_accents_that_xcode_gives_it() {
    if !is_ready() {
        return;
    }
    let folder = temporary("accents");
    let project = folder.join("HelloResources");
    copy_example("HelloResources", &project);
    let write = |name: &str, text: &str| {
        let path = project.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("HelloResources/Caf\u{e9}.txt", "one");
    write(
        "HelloResources/de.lproj/Men\u{fc}.strings",
        "\"a\" = \"b\";\n",
    );
    write(
        "HelloResources/en.lproj/Men\u{fc}.strings",
        "\"a\" = \"c\";\n",
    );
    write("The\u{301}.txt", "one");
    write("Donn\u{e9}es/a.txt", "one");
    let atlas = project.join("E\u{301}toiles.atlas");
    copy_example("HelloAssets/Resources/Coins.atlas", &atlas);
    let screen = fixtures().join("HelloStoryboard/App/Base.lproj/Main.storyboard");
    std::fs::copy(screen, project.join("\u{c9}cran.storyboard")).unwrap();
    let model = "HelloCoreData/HelloCoreData/Journal.xcdatamodeld/Journal.xcdatamodel";
    copy_example(model, &project.join("Mod\u{e8}le.xcdatamodel"));

    let description = project.join("HelloResources.xcodeproj/project.pbxproj");
    let mut text = std::fs::read_to_string(&description).unwrap();
    let listed = [
        "Th\u{e9}.txt",
        "Donn\u{e9}es",
        "\u{c9}toiles.atlas",
        "\u{c9}cran.storyboard",
        "Mod\u{e8}le.xcdatamodel",
    ];
    let (mut objects, mut children, mut members) = (String::new(), String::new(), String::new());
    for (index, name) in listed.iter().enumerate() {
        let kind = if name.contains('.') {
            ""
        } else {
            "lastKnownFileType = folder; "
        };
        objects += &format!(
            "F{index} = {{isa = PBXFileReference; {kind}path = \"{name}\"; sourceTree = \"<group>\"; }};
            B{index} = {{isa = PBXBuildFile; fileRef = F{index}; }};\n"
        );
        children += &format!("F{index}, ");
        members += &format!("B{index}, ");
    }
    for (before, after) in [
        ("objects = {\n", objects),
        ("\t\t\tchildren = (\n", children),
        // A model belongs to the sources, and Xcode takes it here too.
        (
            "isa = PBXResourcesBuildPhase;\n\t\t\tbuildActionMask = 2147483647;\n\t\t\tfiles = (\n",
            members,
        ),
    ] {
        assert!(text.contains(before), "{before}");
        text = text.replacen(before, &format!("{before}{after}"), 1);
    }
    std::fs::write(&description, text).unwrap();

    let out = folder.join("made");
    let app = out.join("Build/Products/Debug-iphonesimulator/HelloResources.app");
    let make = || {
        let output = build(&project, "HelloResources", &out);
        assert!(output.status.success(), "{output:?}");
        let mut names = BTreeSet::new();
        for file in files_of(&app) {
            let name = file.iter().map(|it| it.to_str().unwrap());
            names.extend(name.filter(|it| !it.is_ascii()).map(str::to_string));
        }
        names
    };
    let expected = [
        "Cafe\u{301}.txt",
        "Donne\u{301}es",
        "E\u{301}cran.storyboardc",
        "Menu\u{308}.strings",
        "Mode\u{300}le.mom",
        "Th\u{e9}.txt",
    ];
    let expected: BTreeSet<String> = expected.map(str::to_string).into();
    assert_eq!(make(), expected);
    assert!(app.join("%C3%89toiles.atlasc").is_dir());

    // A change of the files arrives in the app, and nothing with another name stays there.
    let copies = ["Cafe\u{301}.txt", "Th\u{e9}.txt", "Donne\u{301}es/a.txt"];
    let sources = [
        "HelloResources/Caf\u{e9}.txt",
        "The\u{301}.txt",
        "Donn\u{e9}es/a.txt",
    ];
    for source in sources {
        write(source, "another");
    }
    assert_eq!(make(), expected);
    for name in copies {
        let text = std::fs::read_to_string(app.join(name)).unwrap();
        assert_eq!(text, "another", "{name}");
        assert!(!app.join(name).is_symlink(), "{name}");
    }
    assert!(!app.join("Donne\u{301}es").is_symlink());
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Swift Build gives the texts of the other languages to `ibtool`, and copies no such file itself.
#[test]
fn the_translations_of_a_screen_are_in_the_app() {
    if !is_ready() {
        return;
    }
    let folder = temporary("translations");
    let project = folder.join("HelloStoryboard");
    copy_example("HelloStoryboard", &project);
    let menu = fixtures().join("StoryboardSample/Menu.xib");
    std::fs::copy(menu, project.join("App/Base.lproj/Menu.xib")).unwrap();
    let dutch = project.join("App/nl.lproj");
    std::fs::create_dir(&dutch).unwrap();
    std::fs::write(dutch.join("Menu.strings"), "\"a.title\" = \"Kaart\";\n").unwrap();
    let made = folder.join("made");
    let shipped = made.join("Build/Products/Debug-iphonesimulator/HelloStoryboard.app/nl.lproj");
    // A changed text comes into the app too.
    for text in ["Van een storyboard", "Uit een storyboard"] {
        let texts = format!("\"L-1.text\" = \"{text}\";\n");
        std::fs::write(dutch.join("Main.strings"), &texts).unwrap();
        let output = build(&project, "HelloStoryboard", &made);
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{errors}");
        let main = std::fs::read_to_string(shipped.join("Main.strings")).unwrap();
        assert_eq!(main, texts);
    }
    assert!(shipped.join("Menu.strings").is_file());
    let screen = shipped.with_file_name("Base.lproj");
    assert!(screen.join("Menu.nib").exists());
    assert!(!screen.join("Main.storyboardc/StringsFiles.plist").exists());
    std::fs::remove_dir_all(&folder).unwrap();
}

/// The system finds a font only when the `Info.plist` names its file. Here only the storyboard does.
#[test]
fn a_font_that_only_a_storyboard_names_is_in_the_info_plist() {
    if !is_ready() {
        return;
    }
    let folder = temporary("fonts");
    let project = folder.join("HelloStoryboard");
    copy_example("HelloStoryboard", &project);
    let font = "FoxitSerifBoldItalic.otf";
    let fonts = fixtures().join("../crates/vector/fonts");
    std::fs::copy(fonts.join(font), project.join("App").join(font)).unwrap();
    let screen = project.join("App/Base.lproj/Main.storyboard");
    let text = std::fs::read_to_string(&screen).unwrap();
    let list = format!(
        "<customFonts key=\"customFonts\"><array key=\"{font}\"><string>Foxit</string></array>\
         </customFonts><scenes>"
    );
    std::fs::write(&screen, text.replace("<scenes>", &list)).unwrap();
    let made = folder.join("made");
    let output = build(&project, "HelloStoryboard", &made);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{errors}");
    let app = made.join("Build/Products/Debug-iphonesimulator/HelloStoryboard.app");
    assert!(app.join(font).is_file());
    let Plist::Dict(info) = parse_any(&std::fs::read(app.join("Info.plist")).unwrap()).unwrap()
    else {
        panic!("no dictionary");
    };
    let named = Plist::Array(vec![Plist::String(font.to_string())]);
    assert_eq!(info.get("UIAppFonts"), Some(&named));
    std::fs::remove_dir_all(&folder).unwrap();
}

/// The way to build an app with a screen that paron does not compile.
#[test]
fn a_storyboard_that_a_mac_compiled_is_in_the_app() {
    if !is_ready() {
        return;
    }
    let folder = temporary("compiled");
    let project = folder.join("HelloStoryboard");
    copy_example("HelloStoryboard", &project);
    let screens = project.join("App/Base.lproj");
    let source = std::fs::read_to_string(screens.join("Main.storyboard")).unwrap();
    let source = source.replace("<objects>", "<objects><unknownView id=\"no-pa-ro\"/>");
    std::fs::write(screens.join("Main.storyboard"), source).unwrap();
    let refused = folder.join("refused");
    let refused = build(&project, "HelloStoryboard", &refused);
    assert_eq!(refused.status.code(), Some(65));

    std::fs::create_dir(screens.join("Main.storyboardc")).unwrap();
    std::fs::write(screens.join("Main.storyboardc/Info.plist"), "from a Mac").unwrap();
    let made = folder.join("made");
    let output = build(&project, "HelloStoryboard", &made);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{errors}");
    let line = "warning: support for storyboards and xibs is experimental";
    assert_eq!(errors.matches(line).count(), 1, "{errors}");
    let app = made.join("Build/Products/Debug-iphonesimulator/HelloStoryboard.app");
    let shipped = app.join("Base.lproj/Main.storyboardc/Info.plist");
    assert_eq!(std::fs::read_to_string(&shipped).unwrap(), "from a Mac");

    // A new one takes the place of it, also when nothing else changed.
    let newer = "a newer one from a Mac";
    std::fs::write(screens.join("Main.storyboardc/Info.plist"), newer).unwrap();
    let output = build(&project, "HelloStoryboard", &made);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(std::fs::read_to_string(shipped).unwrap(), newer);

    // The same for a catalogue, also when `paron` compiled it before.
    for text in ["one", "two"] {
        std::fs::write(project.join("App/Assets.car"), text).unwrap();
        let output = build(&project, "HelloStoryboard", &made);
        assert!(output.status.success(), "{output:?}");
        let shipped = std::fs::read_to_string(app.join("Assets.car"));
        assert_eq!(shipped.unwrap(), text);
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// A package once wrote an index for an editor into the folder of the project. And with the old kind
/// of previews, each function of a program is one that another can replace.
#[test]
fn a_build_makes_nothing_for_an_editor() {
    if !is_ready() {
        return;
    }
    let (project, out) = (temporary("alone"), temporary("alone_out"));
    copy_example("SwiftBuild/Packages", &project);
    let before = files_of(&project);
    let output = build(&project, "Packages", &out);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(files_of(&project), before);

    let output = build(&fixtures().join("HelloSwiftUI"), "HelloSwiftUI", &out);
    assert!(output.status.success(), "{output:?}");
    let app = out.join("Build/Products/Debug-iphonesimulator/HelloSwiftUI.app");
    let program = std::fs::read(app.join("HelloSwiftUI")).unwrap();
    let replaceable = b"swift_getFunctionReplacement";
    assert!(
        !program
            .windows(replaceable.len())
            .any(|it| it == replaceable)
    );
    std::fs::remove_dir_all(&project).unwrap();
    std::fs::remove_dir_all(&out).unwrap();
}

/// The macro is a program for this computer, which the compiler runs. The app is for the phone.
#[test]
fn a_package_has_a_macro() {
    if !is_ready() {
        return;
    }
    let (project, out) = (temporary("macros"), temporary("macros_out"));
    copy_example("SwiftBuild/Macros", &project);
    let output = build(&project, "Macros", &out);
    assert!(output.status.success(), "{output:?}");
    let app = out.join("Build/Products/Debug-iphonesimulator/Macros.app");
    let program = std::fs::read(app.join("Macros")).unwrap();
    let made = b"a macro made this";
    assert!(program.windows(made.len()).any(|it| it == made));
    std::fs::remove_dir_all(&project).unwrap();
    std::fs::remove_dir_all(&out).unwrap();
}

/// Expo builds a package in this way for each app. The schemes and the files are the ones of
/// Xcode 27.2.
#[test]
fn a_package_needs_no_project() {
    if !is_ready() {
        return;
    }
    let (package, out) = (temporary("package"), temporary("package_out"));
    copy_example("SwiftBuild/OnlyPackage", &package);
    let tools = temporary("package_tools");
    let mut paron = Command::new(env!("CARGO_BIN_EXE_paron"));
    let status = paron.arg("tools").arg(&tools).status().unwrap();
    assert!(status.success());
    let run = |args: &[&str]| {
        let mut command = Command::new(tools.join("Paron.xctoolchain/usr/bin/xcodebuild"));
        command.current_dir(&package).args(args);
        // It has to find Swift Build without the variable.
        command.env_remove("PARON_SWIFT_BUILD");
        command.arg("-derivedDataPath").arg(&out).output().unwrap()
    };
    let output = run(&["-list"]);
    let list = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        list,
        "Information about workspace \"OnlyPackage\":\n    Schemes:\n        develop\n        greet\n        \
         Kit\n        OnlyPackage-Package\n\n"
    );

    let build = |scheme: &str| {
        run(&[
            "build",
            "-quiet",
            "-scheme",
            scheme,
            "-configuration",
            "Release",
            "-destination",
            "generic/platform=iOS Simulator",
            "ARCHS=arm64",
            "BUILD_LIBRARY_FOR_DISTRIBUTION=YES",
        ])
    };
    let products = out.join("Build/Products/Release-iphonesimulator");
    let output = build("Kit");
    assert!(output.status.success(), "{output:?}");
    assert!(
        products
            .join("PackageFrameworks/Kit.framework/Kit")
            .is_file()
    );
    let interface = "Kit.swiftmodule/arm64-apple-ios-simulator.swiftinterface";
    assert!(products.join(interface).is_file());
    assert!(!products.join("greet").exists());
    let output = build("OnlyPackage-Package");
    assert!(output.status.success(), "{output:?}");
    let messages = String::from_utf8_lossy(&output.stderr);
    assert!(
        messages.contains("the program develop is left out"),
        "{messages}"
    );
    let program = std::fs::read(products.join("greet")).unwrap();
    assert!(paron::sign::find_signature(&program).is_some());

    let output = build("Missing");
    assert_eq!(output.status.code(), Some(65), "{output:?}");
    for folder in [&package, &out, &tools] {
        std::fs::remove_dir_all(folder).unwrap();
    }
}

/// The Yoga of React Native stops at each warning. C++ does not use modules, and clang once warned
/// about the folder for them.
#[test]
fn cxx_builds_when_each_warning_is_an_error() {
    if !is_ready() {
        return;
    }
    let out = temporary("cxx_warnings");
    let output = build_command(&fixtures().join("HelloCxx"), "HelloCxx", &out)
        .args(["CLANG_ENABLE_MODULES=YES", "OTHER_CFLAGS=-Werror"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    std::fs::remove_dir_all(&out).unwrap();
}

/// Two files in C share a variable that has no value, unless the app does not want that.
#[test]
fn two_files_share_a_variable_as_with_xcode() {
    if !is_ready() {
        return;
    }
    let out = temporary("common");
    let project = out.join("HelloCxx");
    copy_example("HelloCxx", &project);
    for name in ["one", "two"] {
        let code = format!("int shared;\nint {name}(void) {{ return shared; }}\n");
        std::fs::write(project.join(format!("HelloCxx/{name}.c")), code).unwrap();
    }
    // Without the setting, Swift Build has a default for it.
    for (setting, builds) in [
        (None, true),
        (Some("GCC_NO_COMMON_BLOCKS=NO"), true),
        (Some("GCC_NO_COMMON_BLOCKS=YES"), false),
    ] {
        // The linker says nothing about a symbol that is not in the app. With this, all are.
        let output = build_command(&project, "HelloCxx", &out.join("made"))
            .arg("ENABLE_TESTABILITY=YES")
            .args(setting)
            .output()
            .unwrap();
        assert_eq!(output.status.success(), builds, "{output:?}");
        let text = String::from_utf8_lossy(&output.stdout);
        assert_eq!(text.contains("duplicate symbol"), !builds, "{text}");
    }
    std::fs::remove_dir_all(&out).unwrap();
}

#[test]
fn an_app_keeps_the_code_that_only_tests_use() {
    if !is_ready() {
        return;
    }
    let out = temporary("tests");
    let project = out.join("HelloCxx");
    copy_example("HelloCxx", &project);
    let code = "int only_for_tests(void) { return 1; }\n";
    std::fs::write(project.join("HelloCxx/one.c"), code).unwrap();
    for (setting, is_kept) in [("YES", true), ("NO", false)] {
        let output = build_command(&project, "HelloCxx", &out.join("made"))
            .arg(format!("ENABLE_TESTABILITY={setting}"))
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let products = out.join("made/Build/Products/Debug-iphonesimulator");
        let program = std::fs::read(products.join("HelloCxx.app/HelloCxx")).unwrap();
        let name = b"_only_for_tests";
        let has_it = program.windows(name.len()).any(|it| it == name);
        assert_eq!(has_it, is_kept, "{setting}");
    }
    std::fs::remove_dir_all(&out).unwrap();
}

/// A view of Expo is like this. The comments are long, because clang only crashes when it reads
/// outside of its memory. That depends on the computer: with this length it crashed on Linux.
#[test]
fn a_method_in_an_included_file_does_not_stop_clang() {
    if !is_ready() {
        return;
    }
    let out = temporary("comments");
    let project = out.join("HelloIOSObjC");
    copy_example("HelloIOSObjC", &project);
    let settings = project.join("HelloIOSObjC.xcodeproj/project.pbxproj");
    let text = std::fs::read_to_string(&settings).unwrap();
    let name = "PRODUCT_NAME =";
    assert!(text.contains(name));
    let warning = format!("CLANG_WARN_DOCUMENTATION_COMMENTS = YES; {name}");
    std::fs::write(&settings, text.replace(name, &warning)).unwrap();
    let source = project.join("Sources/main.m");
    let words = "word ".repeat(20_000);
    let text = std::fs::read_to_string(&source).unwrap();
    let text = format!(
        "/** {words} */\n{text}\n@interface Shared : NSObject\n@end\n@implementation Shared\n\
         - (void)own {{}}\n#include \"Shared.h\"\n@end\n/** Beside nothing. */\n"
    );
    std::fs::write(&source, text).unwrap();
    let method = format!("// {words}\n- (void)shared {{}}\n");
    std::fs::write(project.join("Sources/Shared.h"), method).unwrap();

    let output = build(&project, "HelloIOSObjC", &out.join("made"));
    assert!(output.status.success(), "{output:?}");
    std::fs::remove_dir_all(&out).unwrap();
}

/// The interface of the module has a class of C++.
#[test]
fn a_module_for_distribution_can_have_types_of_cxx() {
    if !is_ready() {
        return;
    }
    let out = temporary("cxx_distribution");
    let output = build_command(&fixtures().join("HelloCxx"), "HelloCxx", &out)
        .arg("BUILD_LIBRARY_FOR_DISTRIBUTION=YES")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    std::fs::remove_dir_all(&out).unwrap();
}

/// A package asks for C++ with an option of the compiler, here only for iOS.
#[test]
fn a_package_for_distribution_can_have_types_of_cxx() {
    if !is_ready() {
        return;
    }
    let (project, out) = (temporary("cxx_package"), temporary("cxx_package_out"));
    copy_example("SwiftBuild/Packages", &project);
    // The app uses the package, so it needs C++ too.
    let settings = project.join("Packages.xcodeproj/project.pbxproj");
    let text = std::fs::read_to_string(&settings).unwrap();
    let name = "PRODUCT_NAME =";
    assert!(text.contains(name));
    let with_cxx = format!("SWIFT_OBJC_INTEROP_MODE = objcxx; {name}");
    std::fs::write(&settings, text.replace(name, &with_cxx)).unwrap();
    let tools = project.join("Tools");
    let manifest = tools.join("Package.swift");
    let text = std::fs::read_to_string(&manifest).unwrap();
    let target = ".target(name: \"Tools\")";
    assert!(text.contains(target));
    let targets = ".target(name: \"Words\"), .target(name: \"Tools\", dependencies: [\"Words\"], \
                   swiftSettings: [.interoperabilityMode(.Cxx, .when(platforms: [.iOS]))])";
    std::fs::write(&manifest, text.replace(target, targets)).unwrap();
    let words = tools.join("Sources/Words");
    std::fs::create_dir_all(words.join("include")).unwrap();
    let header = "#pragma once\nstruct Word { int length; int twice() const; };\n";
    std::fs::write(words.join("include/Words.h"), header).unwrap();
    let code = "#include \"Words.h\"\nint Word::twice() const { return 2 * length; }\n";
    std::fs::write(words.join("Words.cpp"), code).unwrap();
    let swift = "import Words\npublic let toolName = \"hammer\"\n\
                 extension Word { public var size: Int { Int(twice()) } }\n";
    std::fs::write(tools.join("Sources/Tools/Tools.swift"), swift).unwrap();

    let output = build_command(&project, "Packages", &out)
        .arg("BUILD_LIBRARY_FOR_DISTRIBUTION=YES")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    std::fs::remove_dir_all(&project).unwrap();
    std::fs::remove_dir_all(&out).unwrap();
}

/// A plugin of a package runs on this computer, and here a tool and a program of the package write a
/// file for it.
#[test]
fn a_package_can_have_a_plugin_for_the_build() {
    if !is_ready() {
        return;
    }
    let (project, out) = (temporary("plugin"), temporary("plugin_out"));
    copy_example("SwiftBuild/Packages", &project);
    let tools = project.join("Tools");
    let manifest = tools.join("Package.swift");
    let text = std::fs::read_to_string(&manifest).unwrap();
    let target = ".target(name: \"Tools\")";
    assert!(text.contains(target));
    let targets = ".target(name: \"Tools\", plugins: [\"Names\"]), \
                   .executableTarget(name: \"Maker\"), \
                   .plugin(name: \"Names\", capability: .buildTool(), dependencies: [\"Maker\"])";
    std::fs::write(&manifest, text.replace(target, targets)).unwrap();
    std::fs::create_dir_all(tools.join("Plugins/Names")).unwrap();
    let plugin = r#"
import PackagePlugin
@main struct Names: BuildToolPlugin {
    func createBuildCommands(context: PluginContext, target: Target) throws -> [Command] {
        let file = context.pluginWorkDirectory.appending("Name.swift")
        let made = context.pluginWorkDirectory.appending("Made.swift")
        let script = "echo 'let written = \"hammer\"' > \"$0\""
        return [.buildCommand(displayName: "Name", executable: Path("/bin/sh"),
                              arguments: ["-c", script, file], outputFiles: [file]),
                .buildCommand(displayName: "Made", executable: try context.tool(named: "Maker").path,
                              arguments: [made], outputFiles: [made])]
    }
}
"#;
    std::fs::write(tools.join("Plugins/Names/Names.swift"), plugin).unwrap();
    let swift = "public let toolName = written + made\n";
    std::fs::write(tools.join("Sources/Tools/Tools.swift"), swift).unwrap();
    std::fs::create_dir_all(tools.join("Sources/Maker")).unwrap();
    let maker = r#"
import Foundation
try "let made = \"nail\"".write(toFile: CommandLine.arguments[1], atomically: true, encoding: .utf8)
"#;
    std::fs::write(tools.join("Sources/Maker/main.swift"), maker).unwrap();

    // `Release` first, so that there is no program in the folder for `Debug`.
    for configuration in ["Release", "Debug"] {
        let mut build = build_command(&project, "Packages", &out);
        let output = build.args(["-configuration", configuration]).output();
        let output = output.unwrap();
        assert!(output.status.success(), "{output:?}");
    }
    std::fs::remove_dir_all(&project).unwrap();
    std::fs::remove_dir_all(&out).unwrap();
}

/// A build of the target of the fixture, with a script in the place of Swift Build.
#[cfg(unix)]
fn build_with(script: &str, folder: &Path) -> Command {
    let mut command = with_engine(script, folder);
    command
        .arg("-project")
        .arg(fixtures().join("HelloiOS/HelloiOS.xcodeproj"))
        .args(["-target", "HelloiOS"]);
    command
}

/// A build with a script in the place of Swift Build, which is in `folder/engine`.
#[cfg(unix)]
fn with_engine(script: &str, folder: &Path) -> Command {
    use std::os::unix::fs::PermissionsExt;

    let engine = folder.join("engine");
    std::fs::create_dir_all(&engine).unwrap();
    let program = engine.join("swbuild");
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, PermissionsExt::from_mode(0o755)).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_paron"));
    command
        .args(["xcodebuild", "build", "-sdk", "iphonesimulator"])
        .arg("-derivedDataPath")
        .arg(folder.join("made"))
        .env("PARON_SWIFT_BUILD", engine);
    command
}

/// What the scripts of a scheme write, and the exit codes, are the ones of Xcode 27.2.
#[cfg(unix)]
#[test]
fn the_scripts_of_a_scheme_know_how_the_build_ended() {
    let sdk = paron::ios::IosSdk::discover_simulator(None).unwrap();
    let swift = paron::swift::Toolchain::default();
    if sdk.is_none_or(|sdk| paron::swift::check_version(&swift, &sdk).is_err()) {
        eprintln!("skipping: no SDK of the simulator, or no Swift that reads it");
        return;
    }
    let folder = temporary("scripts");
    let project = folder.join("HelloiOS.xcodeproj");
    let schemes = project.join("xcshareddata/xcschemes");
    std::fs::create_dir_all(&schemes).unwrap();
    let from = fixtures().join("HelloiOS/HelloiOS.xcodeproj/project.pbxproj");
    std::fs::copy(from, project.join("project.pbxproj")).unwrap();
    // A file, and not a pipe: a build whose scripts read nothing can end before a pipe is written.
    let input = folder.join("input");
    std::fs::write(&input, "hello\n").unwrap();
    let log = folder.join("log");
    let action = |kind: &str, script: &str| {
        let script = script.replace("LOG", log.to_str().unwrap());
        format!(
            "<ExecutionAction ActionType = \"{kind}.ShellScriptAction\"><ActionContent \
             title = \"It\" scriptText = \"{script}\"/></ExecutionAction>"
        )
    };
    let script = "Xcode.IDEStandardExecutionActionsCore.ExecutionActionType";
    let read = action(script, "read it; echo $it &gt;&gt; LOG");
    let empty = action(script, "") + &action(script, "echo next &gt;&gt; LOG");
    let other = action("Other", "echo other &gt;&gt; LOG");
    let always = "runPostActionsOnFailure = \"YES\"";
    for (before, options, result, code, expected) in [
        (&read, always, "ok", 0, "hello\n.Succeeded\n"),
        (&read, always, "failed", 65, "hello\n.Failed\n"),
        (&read, "", "ok", 0, "hello\n.\n"),
        (&read, "", "failed", 65, "hello\n"),
        (&empty, always, "ok", 65, "next\n"),
        (&other, "", "ok", 0, ".\n"),
    ] {
        let after = action(script, "echo .$IDE_BUILD_OPERATION_RESULT &gt;&gt; LOG");
        let text = format!(
            "<Scheme><BuildAction {options}><PreActions>{before}</PreActions><PostActions>{after}\
             </PostActions><BuildActionEntries><BuildActionEntry><BuildableReference \
             BuildableIdentifier = \"primary\" BlueprintName = \"HelloiOS\" \
             ReferencedContainer = \"container:HelloiOS.xcodeproj\"/></BuildActionEntry>\
             </BuildActionEntries></BuildAction></Scheme>"
        );
        std::fs::write(schemes.join("It.xcscheme"), text).unwrap();
        let engine =
            format!("#!/bin/sh\necho '{{\"kind\":\"buildCompleted\",\"result\":\"{result}\"}}'\n");
        let output = with_engine(&engine, &folder)
            .args(["-scheme", "It", "-project"])
            .arg(&project)
            .stdin(std::fs::File::open(&input).unwrap())
            .output()
            .unwrap();
        let found = std::fs::read_to_string(&log).unwrap_or_default();
        let found = (output.status.code(), found.as_str());
        assert_eq!(found, (Some(code), expected), "{output:?}");
        std::fs::remove_file(&log).unwrap();
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// clang adds the width of a terminal to its arguments, and the modules of the SDK that another
/// build compiled do not match then.
#[cfg(unix)]
#[test]
fn swift_build_does_not_see_the_terminal() {
    if !is_ready() {
        return;
    }
    let folder = temporary("terminal");
    // The file takes the place of the terminal.
    let script = r#"#!/bin/sh
[ -p /dev/stderr ] && echo "a pipe" >&2
exit 1
"#;
    let mut command = build_with(script, &folder);
    let errors = folder.join("errors");
    let file = std::fs::File::create(&errors).unwrap();
    let status = command.stderr(file).status().unwrap();
    assert_eq!(status.code(), Some(65));
    let errors = std::fs::read_to_string(errors).unwrap();
    assert!(errors.contains("a pipe\n"), "{errors}");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Each has its own folder, and its own build folder.
#[test]
fn two_projects_share_the_modules_of_the_sdk() {
    if !is_ready() {
        return;
    }
    let folder = temporary("shared_modules");
    let cache = folder.join("cache");
    let modules = cache.join("paron/swift-build/modules");
    let build = |name: &str| {
        let project = folder.join(name);
        if !project.exists() {
            copy_example("SwiftBuild/OnlyPackage", &project);
        }
        let mut command = Command::new(env!("CARGO_BIN_EXE_paron"));
        command
            .current_dir(&project)
            .args(["xcodebuild", "build", "-quiet", "-scheme", "Kit"])
            .args(["-destination", "generic/platform=iOS Simulator"])
            .arg("-derivedDataPath")
            .arg(project.join("made"))
            .env("XDG_CACHE_HOME", &cache);
        let output = command.output().unwrap();
        assert!(output.status.success(), "{output:?}");
        let mut names = BTreeSet::new();
        for name in files_of(&modules.join("explicit")) {
            let kind = name.extension().unwrap_or_default();
            if kind == "pcm" || kind == "swiftmodule" {
                names.insert(name);
            }
        }
        names
    };
    let one = build("one");
    assert!(!one.is_empty());
    assert_eq!(build("two"), one);

    // As when they are above the limit for the size.
    for name in ["explicit", "implicit"] {
        std::fs::remove_dir_all(modules.join(name)).unwrap();
    }
    let source = folder.join("one/Sources/Kit/Kit.swift");
    let code = std::fs::read_to_string(&source).unwrap();
    std::fs::write(&source, format!("{code}\nfunc another() {{}}\n")).unwrap();
    assert_eq!(build("one"), one);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// On Linux, Swift Build sometimes crashes while it waits for a tool.
#[cfg(unix)]
#[test]
fn a_crash_of_swift_build_starts_it_once_more() {
    if !is_ready() {
        return;
    }
    let folder = temporary("crash");
    let script = r#"#!/bin/sh
echo "error: failed to close session: The Xcode build system has crashed. Build again to continue."
echo run >> "$(dirname "$0")/runs"
exit 1
"#;
    let output = build_with(script, &folder).output().unwrap();
    assert_eq!(output.status.code(), Some(65));
    let errors = String::from_utf8(output.stderr).unwrap();
    assert!(errors.contains("Swift Build crashed, so paron"), "{errors}");
    assert!(errors.contains("error: Swift Build crashed\n"), "{errors}");
    let runs = std::fs::read_to_string(folder.join("engine/runs")).unwrap();
    assert_eq!(runs.lines().count(), 2);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// The words of the shell of Linux when the file of a script is still open for writing.
#[cfg(unix)]
#[test]
fn a_busy_script_starts_swift_build_once_more() {
    if !is_ready() {
        return;
    }
    let folder = temporary("busy_engine");
    let script = r#"#!/bin/sh
runs="$(dirname "$0")/runs"
echo run >> "$runs"
[ $(wc -l < "$runs") -eq 1 ] || { echo '{"kind":"buildCompleted","result":"ok"}'; exit 0; }
echo '{"kind":"taskStarted","id":7,"ruleInfo":"PhaseScriptExecution Lint"}'
echo '{"kind":"taskOutput","taskID":7,"data":"/bin/sh: 1: Script-1.sh: Text file busy"}'
echo '{"kind":"taskComplete","id":7,"result":"failed"}'
echo '{"kind":"buildCompleted","result":"failed"}'
exit 1
"#;
    let output = build_with(script, &folder).output().unwrap();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(
        errors.contains("a script did not start (Text file busy)"),
        "{errors}"
    );
    let runs = std::fs::read_to_string(folder.join("engine/runs")).unwrap();
    assert_eq!(runs.lines().count(), 2, "{output:?}");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Each of these stopped the build at a tool or a library that Linux does not have.
#[test]
fn a_setting_that_is_not_possible_on_linux_is_named_and_left_out() {
    if !is_ready() {
        return;
    }
    let out = temporary("settings");
    let project = out.join("HelloIOSObjC");
    copy_example("HelloIOSObjC", &project);
    let file = project.join("HelloIOSObjC.xcodeproj/project.pbxproj");
    let text = std::fs::read_to_string(&file).unwrap();
    let names = [
        "ENABLE_ADDRESS_SANITIZER",
        "CLANG_COVERAGE_MAPPING",
        "CLANG_INSTRUMENT_FOR_OPTIMIZATION_PROFILING",
        "LLVM_LTO",
        "ENABLE_ENHANCED_SECURITY",
        "ENABLE_POINTER_AUTHENTICATION",
    ];
    let on: String = names.iter().map(|it| format!("{it} = YES; ")).collect();
    let start = "buildSettings = {";
    let on = text.replace(
        start,
        &format!(
            "{start} {on} \"MERGED_BINARY_TYPE[sdk=iphone*]\" = manual; OTHER_CFLAGS = \"-flto\";"
        ),
    );
    std::fs::write(&file, on).unwrap();
    let output = build(&project, "HelloIOSObjC", &out.join("made"));
    let errors = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{errors}");
    for name in names.iter().chain(&["MERGED_BINARY_TYPE", "-flto"]) {
        let line = format!("{name} is not used: ");
        assert_eq!(errors.matches(&line).count(), 1, "{name}: {errors}");
    }
    std::fs::remove_dir_all(&out).unwrap();
}

/// A Mac finds the folder of a target in any case of its letters. The package of Element for iOS
/// that reads voice messages has such a folder.
#[cfg(target_os = "linux")]
#[test]
fn a_folder_of_a_downloaded_package_is_found_in_any_letter_case() {
    if !is_ready() {
        return;
    }
    let out = temporary("package_case");
    let (project, package) = (out.join("project"), out.join("Voice"));
    copy_example("HelloIOSObjC", &project);
    std::fs::create_dir_all(package.join("Sources/VoiceKit")).unwrap();
    std::fs::create_dir_all(package.join("Sources/Sounds")).unwrap();
    let manifest = r#"// swift-tools-version: 5.9
        import PackageDescription
        let package = Package(name: "Voice", products: [.library(name: "Voice", targets: ["Voice"])],
            targets: [.target(name: "Sounds", path: "Sources/SOUNDS"),
                      .target(name: "Voice", dependencies: ["Sounds"], path: "sources/VoiceKIT")])"#;
    for (path, text) in [
        ("Package.swift", manifest),
        ("Sources/Sounds/Sounds.swift", "public let volume = 1\n"),
        (
            "Sources/VoiceKit/Voice.swift",
            "import Sounds\npublic let voice = volume\n",
        ),
    ] {
        std::fs::write(package.join(path), text).unwrap();
    }
    for arguments in [
        &["init", "-q"][..],
        &["add", "."],
        &[
            "-c",
            "user.name=a",
            "-c",
            "user.email=a@example.com",
            "commit",
            "-qm",
            "a",
        ],
        &["tag", "1.0.0"],
    ] {
        let git = Command::new("git")
            .arg("-C")
            .arg(&package)
            .args(arguments)
            .status();
        assert!(git.unwrap().success());
    }
    let file = project.join("HelloIOSObjC.xcodeproj/project.pbxproj");
    let text = std::fs::read_to_string(&file).unwrap();
    let objects = format!(
        "objects = {{ KA = {{isa = XCRemoteSwiftPackageReference; repositoryURL = {package:?}; \
         requirement = {{kind = exactVersion; version = 1.0.0; }}; }}; \
         KB = {{isa = XCSwiftPackageProductDependency; package = KA; productName = Voice; }};"
    );
    let text = text
        .replacen("objects = {", &objects, 1)
        .replace(
            "isa = PBXProject;",
            "isa = PBXProject; packageReferences = (KA);",
        )
        .replace(
            "isa = PBXNativeTarget;",
            "isa = PBXNativeTarget; packageProductDependencies = (KB);",
        );
    std::fs::write(&file, text).unwrap();
    let output = build(&project, "HelloIOSObjC", &out.join("made"));
    assert!(output.status.success(), "{output:?}");
    std::fs::remove_dir_all(&out).unwrap();
}

/// A project with these scripts, each with its name, and a program for a Mac in `Tools`.
#[cfg(target_os = "linux")]
fn project_with_scripts(project: &Path, scripts: &[(&str, &str)]) {
    use std::os::unix::fs::PermissionsExt;

    copy_example("HelloIOSObjC", project);
    let file = project.join("HelloIOSObjC.xcodeproj/project.pbxproj");
    let mut text = std::fs::read_to_string(&file).unwrap();
    for (index, (name, script)) in scripts.iter().enumerate() {
        let id = format!("CC000000000000000000000{index}");
        let script = script.replace('\\', "\\\\").replace('"', "\\\"");
        let sources = "BB0000000000000000000009 /* Sources */,";
        text = text.replace(sources, &format!("{id}, {sources}"));
        let phase = format!(
            "objects = {{ {id} = {{isa = PBXShellScriptBuildPhase; files = (); name = {name}; \
             shellPath = /bin/sh; shellScript = \"{script}\"; }};"
        );
        text = text.replacen("objects = {", &phase, 1);
    }
    std::fs::write(&file, text).unwrap();
    // The header of a program for macOS.
    let numbers = [
        0xfeed_facf_u32,
        0x0100_000c,
        0,
        2,
        1,
        24,
        0,
        0,
        0x32,
        24,
        1,
        0,
        0,
        0,
    ];
    let program: Vec<u8> = numbers.into_iter().flat_map(u32::to_le_bytes).collect();
    let tool = project.join("Tools/lint");
    std::fs::create_dir_all(tool.parent().unwrap()).unwrap();
    std::fs::write(&tool, program).unwrap();
    std::fs::set_permissions(&tool, PermissionsExt::from_mode(0o755)).unwrap();
}

/// Sometimes the file of a script is still open for writing when the script starts.
#[cfg(target_os = "linux")]
#[test]
fn a_script_that_is_busy_starts_once_more() {
    if !is_ready() {
        return;
    }
    let out = temporary("busy");
    let project = out.join("project");
    // The words of the shell, the first time only.
    let script = "mkdir \"$SRCROOT/first\" 2>/dev/null || exit 0
        echo '/bin/sh: 1: /made/Script-1.sh: Text file busy' >&2
        exit 126";
    project_with_scripts(&project, &[("Lint", script)]);
    let output = build(&project, "HelloIOSObjC", &out.join("made"));
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{output:?}");
    assert!(errors.contains("a script did not start"), "{errors}");
    std::fs::remove_dir_all(&out).unwrap();
}

/// Linux cannot run it, and says so in words that do not help.
#[cfg(target_os = "linux")]
#[test]
fn a_program_for_a_mac_in_a_script_has_a_name() {
    if !is_ready() {
        return;
    }
    let out = temporary("mac_programs");
    let run = |name: &str, scripts: &[(&str, &str)]| {
        let project = out.join(name);
        project_with_scripts(&project, scripts);
        let output = build(&project, "HelloIOSObjC", &out.join("made").join(name));
        let errors = String::from_utf8(output.stderr).unwrap();
        (output.status.code(), errors)
    };
    let line = |project: &str, program: &str, script: &str| {
        let program = out.join(project).join(program);
        let program = program.display();
        format!("\n  {program} (in script '{script}' of target 'HelloIOSObjC')\n")
    };
    let title = "these programs are for a Mac, and Linux cannot run them";

    // The build goes on after a script that handles the error, and after one that looks for the
    // system.
    let (code, errors) = run("handled", &[("Lint", "\"$SRCROOT/Tools/lint\" || true")]);
    assert_eq!(code, Some(0), "{errors}");
    assert!(
        errors.contains(&format!("paron: warning: {title}")),
        "{errors}"
    );
    assert!(
        errors.contains(&line("handled", "Tools/lint", "Lint")),
        "{errors}"
    );
    assert!(!errors.contains("error: "), "{errors}");
    let guarded = "[ \"$(uname)\" = Darwin ] || exit 0\nTools/lint";
    let (code, errors) = run(
        "guarded",
        &[
            ("Lint", guarded),
            ("Tools", "xcrun -f codesign && /usr/bin/xcrun -f codesign"),
        ],
    );
    assert_eq!(code, Some(0), "{errors}");
    assert!(!errors.contains(title), "{errors}");

    // This one is not there before the build, as a program that the script downloads.
    let generate = "mkdir -p made && cp Tools/lint made/node && cd made && env ./node";
    let scripts = [("Generate", generate), ("Lint", "Tools/lint")];
    let (code, errors) = run("failed", &scripts);
    assert_eq!(code, Some(65), "{errors}");
    let (_, error) = errors
        .split_once(&format!("error: {title}:"))
        .expect(&errors);
    for (program, script) in [("made/node", "Generate"), ("Tools/lint", "Lint")] {
        let line = line("failed", program, script);
        assert!(error.contains(&line), "{errors}");
    }
    std::fs::remove_dir_all(&out).unwrap();
}

#[test]
fn a_missing_compiler_has_a_name() {
    if !is_ready() {
        return;
    }
    let out = temporary("missing");
    let project = out.join("HelloSwiftUI");
    copy_example("HelloSwiftUI", &project);
    std::fs::write(project.join("HelloSwiftUI/Sleep.mlmodel"), "").unwrap();
    let output = build(&project, "HelloSwiftUI", &out.join("made"));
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

/// Make a certificate and a profile that only this test trusts. No text in Paron has the words of the
/// password, because a test looks for them in all files of a build. Return their options, for a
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
            &["-passout", "pass:open sesame"],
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
        "me.p12:open sesame",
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

/// The scripts see the same as in Xcode 27.2, and one that fails changes nothing.
#[test]
fn the_scripts_of_an_archive_change_the_app_and_get_the_archive() {
    if !is_ready() {
        return;
    }
    let out = temporary("archive_scripts");
    let project = out.join("HelloiOS/HelloiOS.xcodeproj");
    copy_example("HelloiOS", &out.join("HelloiOS"));
    let schemes = project.join("xcshareddata/xcschemes");
    std::fs::create_dir_all(&schemes).unwrap();
    let target = "<BuildableReference BuildableIdentifier = \"primary\" \
                  BlueprintName = \"HelloiOS\" ReferencedContainer = \"container:HelloiOS.xcodeproj\"/>";
    let log = out.join("log");
    let action = |script: &str| {
        format!(
            "<ExecutionAction ActionType = \"Xcode.IDEStandardExecutionActionsCore.\
             ExecutionActionType.ShellScriptAction\"><ActionContent title = \"It\" \
             scriptText = \"{script} &gt;&gt; {}; exit 3\"><EnvironmentBuildable>{target}\
             </EnvironmentBuildable></ActionContent></ExecutionAction>",
            log.display()
        )
    };
    let before = action(
        "echo new &gt; $CODESIGNING_FOLDER_PATH/added.txt; \
         echo $ACTION ${TARGET_BUILD_DIR##*/S/} .$ARCHIVE_PATH",
    );
    let after = action(
        "test -f $ARCHIVE_PRODUCTS_PATH/Applications/HelloiOS.app/added.txt; added=$?; \
         test -d $ARCHIVE_DSYMS_PATH/$DWARF_DSYM_FILE_NAME; echo $added $? .$ARCHIVE_PATH",
    );
    let scheme = format!(
        "<Scheme><BuildAction><BuildActionEntries><BuildActionEntry>{target}</BuildActionEntry>\
         </BuildActionEntries></BuildAction><ArchiveAction buildConfiguration = \"Release\">\
         <PreActions>{before}</PreActions><PostActions>{after}</PostActions></ArchiveAction></Scheme>"
    );
    std::fs::write(schemes.join("S.xcscheme"), scheme).unwrap();
    let run = |archive: &Path| {
        let output = Command::new(env!("CARGO_BIN_EXE_paron"))
            .args(["xcodebuild", "archive", "-scheme", "S", "-project"])
            .arg(&project)
            .args(["-sdk", "iphonesimulator", "-derivedDataPath"])
            .arg(out.join("made"))
            .arg("-archivePath")
            .arg(archive)
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&output.stderr).into_owned();
        let failed = "warning: the script 'It' of the scheme failed: exit status: 3";
        assert_eq!(errors.matches(failed).count(), 2, "{errors}");
        let found = std::fs::read_to_string(&log).unwrap();
        std::fs::remove_file(&log).unwrap();
        (output.status.code(), found, errors)
    };
    let before = "install InstallationBuildProductsLocation/Applications .";
    let archive = out.join("App.xcarchive");
    let (code, found, errors) = run(&archive);
    let expected = format!("{before}\n0 0 .{}\n", archive.display());
    assert_eq!((code, found), (Some(0), expected), "{errors}");

    // An archive cannot be in a file.
    let (code, found, errors) = run(&project.join("project.pbxproj/App.xcarchive"));
    let expected = format!("{before}\n1 1 .\n");
    assert_eq!((code, found), (Some(70), expected), "{errors}");
    assert!(
        errors.contains("project.pbxproj/App.xcarchive/Products/Applications: "),
        "{errors}"
    );
    assert_eq!(errors.matches("App.xcarchive").count(), 1, "{errors}");
    assert!(!errors.contains("** ARCHIVE"), "{errors}");
    std::fs::remove_dir_all(out).unwrap();
}

#[test]
fn an_archive_has_an_extension_with_its_own_entitlements() {
    if !is_ready() || paron::ios::IosSdk::discover(None).unwrap().is_none() {
        return;
    }
    let out = temporary("archive");
    let folder = out.join("identity");
    let options = identity(&folder);
    let example = out.join("HelloExtension");
    copy_example("HelloExtension", &example);
    // An app that is for a Mac too has all of its entitlements in one file.
    let file = example.join("App/App.entitlements");
    let text = std::fs::read_to_string(&file).unwrap();
    let more = "<dict><key>com.apple.security.app-sandbox</key><true/>";
    std::fs::write(&file, text.replace("<dict>", more)).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_paron"))
        .args(["xcodebuild", "archive"])
        .args(["-scheme", "HelloExtension", "-project"])
        .arg(example.join("HelloExtension.xcodeproj"))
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
    assert!(!text.contains("entitlement com.apple.security.app-sandbox"));

    let app = out.join("App.xcarchive/Products/Applications/HelloExtension.app");
    let info = std::fs::read(app.join("Info.plist")).unwrap();
    let Plist::Dict(info) = parse_any(&info).unwrap() else {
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
    assert!(!text.contains("open sesame") && !errors.contains("open sesame"));
    let mut made = BTreeSet::new();
    files(&out.join("made"), &out.join("made"), &mut made);
    for file in made {
        let data = std::fs::read(out.join("made").join(&file)).unwrap_or_default();
        let found = data.windows(11).any(|it| it == b"open sesame");
        assert!(!found, "{}", file.display());
    }
    std::fs::remove_dir_all(&out).unwrap();
}

/// The script that copies the framework of a pod signs it again, and a device takes only a signature
/// with the certificate.
#[test]
fn a_pod_in_an_app_for_a_device_is_signed_with_the_certificate() {
    if !is_ready() || paron::ios::IosSdk::discover(None).unwrap().is_none() {
        return;
    }
    let folder = temporary("signed_pods");
    copy_example("HelloPods", &folder);
    let output = Command::new(env!("CARGO_BIN_EXE_paron"))
        .args(["xcodebuild", "build", "-quiet", "-scheme", "HelloPods"])
        .args(["-destination", "generic/platform=iOS"])
        .args(["-workspace", "HelloPods.xcworkspace"])
        .args(["-derivedDataPath", "made"])
        .args(identity(&folder))
        .current_dir(&folder)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let app = folder.join("made/Build/Products/Debug-iphoneos/HelloPods.app");
    let pod = std::fs::read(app.join("Frameworks/Greeting.framework/Greeting")).unwrap();
    assert!(String::from_utf8_lossy(&pod).contains("Apple Development: Test Person"));
    std::fs::remove_dir_all(&folder).unwrap();
}

/// The package has XCFrameworks. The two dynamic ones have no signature for a device, and are in the
/// app with the certificate. The two static ones are in the program.
#[test]
fn the_binary_targets_of_a_package_are_in_an_app_for_a_device() {
    if !is_ready() || paron::ios::IosSdk::discover(None).unwrap().is_none() {
        return;
    }
    let folder = temporary("binary_targets");
    copy_example("SwiftBuild/Binaries", &folder);
    let output = Command::new(env!("CARGO_BIN_EXE_paron"))
        .args(["xcodebuild", "build", "-quiet", "-sdk", "iphoneos"])
        .args(["-configuration", "Debug", "-target", "Binaries"])
        .args(["-project", "Binaries.xcodeproj"])
        .args(["-derivedDataPath", "made"])
        .args(identity(&folder))
        .current_dir(&folder)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let app = folder.join("made/Build/Products/Debug-iphoneos/Binaries.app");
    let all = files_of(&app);
    let frameworks = all.iter().filter_map(|it| it.to_str());
    let frameworks: Vec<_> = frameworks
        .filter(|it| it.starts_with("Frameworks/"))
        .collect();
    let expected = ["Motor", "Spring"].map(|name| {
        ["Info.plist", name, "_CodeSignature/CodeResources"]
            .map(|file| format!("Frameworks/{name}.framework/{file}"))
    });
    assert_eq!(frameworks, expected.concat());
    for name in ["Motor", "Spring"] {
        let place = format!("{name}.framework/{name}");
        let code = std::fs::read(app.join("Frameworks").join(place)).unwrap();
        let text = String::from_utf8_lossy(&code);
        assert!(text.contains("Apple Development: Test Person"), "{name}");
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_pod_whose_files_are_missing_stops_the_build() {
    if !is_ready() {
        return;
    }
    let folder = temporary("empty_pods");
    copy_example("HelloPods", &folder);
    let pods = folder.join("Pods");
    // As for a pod that `pod install` downloads. The other app has the same pod, with its files.
    let settings =
        pods.join("Target Support Files/Greeting-framework/Greeting-framework.debug.xcconfig");
    let text = std::fs::read_to_string(&settings).unwrap();
    let text = text.replace("${PODS_ROOT}/../Greeting", "${PODS_ROOT}/Greeting");
    std::fs::write(&settings, text).unwrap();
    std::fs::create_dir(pods.join("Greeting")).unwrap();
    let run = |scheme: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_paron"))
            .args(["xcodebuild", "build", "-quiet", "-scheme", scheme])
            .args(["-destination", "generic/platform=iOS Simulator"])
            .args(["-workspace", "HelloPods.xcworkspace"])
            .args(["-derivedDataPath", "made"])
            .env("CP_CACHE_DIR", folder.join("cache"))
            .current_dir(&folder)
            .output()
            .unwrap();
        let errors = String::from_utf8(output.stderr).unwrap();
        (output.status.success(), errors)
    };
    let title = "the folders of these pods are empty";
    let line = "/Pods/Greeting\n";

    // CocoaPods finds nothing to compile in the empty folder, so its target is another kind.
    let project = pods.join("Pods.xcodeproj/project.pbxproj");
    let complete = std::fs::read_to_string(&project).unwrap();
    let name = "Build configuration list for PBXNativeTarget \"Greeting-framework\"";
    let (before, after) = complete.split_once(name).unwrap();
    let (before, target) = before.rsplit_once("isa = PBXNativeTarget;").unwrap();
    let empty = format!("{before}isa = PBXAggregateTarget;{target}{name}{after}");
    std::fs::write(&project, empty).unwrap();
    let (succeeded, errors) = run("HelloPods");
    std::fs::write(&project, complete).unwrap();
    assert!(!succeeded, "{errors}");
    let error = format!("{title}, although the pods have files:\n");
    assert!(errors.contains(&error) && errors.contains(line), "{errors}");
    assert!(!folder.join("made/Build/Products").exists(), "{errors}");
    let (succeeded, errors) = run("HelloStaticPods");
    assert!(succeeded && !errors.contains(title), "{errors}");

    // Without a podspec, nobody knows if the pod has files. This one is complete.
    std::fs::remove_file(pods.join("Local Podspecs/Greeting.podspec.json")).unwrap();
    let source = folder.join("App/App.swift");
    let code = std::fs::read_to_string(&source).unwrap();
    std::fs::write(&source, format!("{code}\nlet broken = missing\n")).unwrap();
    let (succeeded, errors) = run("HelloPods");
    assert!(!succeeded, "{errors}");
    for kind in ["warning", "note"] {
        let message = format!("paron: {kind}: {title}. That is right only for");
        assert_eq!(errors.matches(&message).count(), 1, "{errors}");
    }
    std::fs::write(&source, code).unwrap();
    let (succeeded, errors) = run("HelloPods");
    assert!(succeeded, "{errors}");
    assert_eq!(errors.matches(title).count(), 1, "{errors}");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_test_bundle_is_built_on_linux_and_runs_on_a_mac() {
    let sdk = paron::ios::IosSdk::discover_simulator(None).unwrap();
    let libraries = sdk.map(|it| it.root.join("../../Library/Frameworks/XCTest.framework"));
    if !is_ready() || !libraries.is_some_and(|it| it.is_dir()) {
        eprintln!("skipping: no XCTest beside the SDK");
        return;
    }
    let project = temporary("tests");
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

/// The app says which extensions it takes, and the extension says that it is one.
#[test]
fn an_extension_names_its_extension_point() {
    if !is_ready() {
        return;
    }
    let out = temporary("extension_kit");
    let project = fixtures().join("HelloExtensionKit");
    let output = build(&project, "HelloExtensionKit", &out);
    assert!(output.status.success(), "{output:?}");
    let extensions = out
        .join("Build/Products/Debug-iphonesimulator")
        .join("HelloExtensionKit.app/Extensions");
    let read = |file: &str| {
        let data = std::fs::read(extensions.join(file)).unwrap();
        let Plist::Dict(content) = parse_any(&data).unwrap() else {
            panic!("no dictionary");
        };
        content
    };
    let name = "com.example.hello-extensionkit.editor";
    let defined = read("HelloExtensionKit.appexpt");
    assert!(defined.get(name).is_some(), "{defined:?}");
    let info = read("Editor.appex/Info.plist");
    let Some(Plist::Dict(attributes)) = info.get("EXAppExtensionAttributes") else {
        panic!("no attributes: {info:?}");
    };
    let bound = attributes.get("EXExtensionPointIdentifier");
    assert_eq!(bound.and_then(Plist::as_str_value), Some(name));
    std::fs::remove_dir_all(&out).unwrap();
}

/// The simulator reads the entitlements from a section of the program, and not from the signature.
#[test]
fn the_simulator_gets_the_entitlements_in_the_program() {
    if !is_ready() {
        return;
    }
    let out = temporary("simulated");
    let output = Command::new(env!("CARGO_BIN_EXE_paron"))
        .args(["xcodebuild", "build"])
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
