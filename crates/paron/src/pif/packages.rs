//! The Swift packages of a workspace.
//!
//! `swift package dump-pif` describes packages with the same names and settings as Xcode, so
//! what is here is only a package that depends on all the ones that the projects name.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization;

use super::{Member, text};
use crate::formats::plist::Plist;
use crate::pbxproj::{
    PbxObject, PbxProject, is_swift_package, list_folder, plist_to_setting_string,
};
use crate::settings::{on_disk, standardized};

/// The folder of the package that depends on all the others. No other package may have the
/// same name.
const ROOT: &str = "paron-packages";

/// What the name of a product starts with when it is a plug-in.
pub(super) const PLUG_IN: &str = "plugin:";

/// The devices that Xcode lets a package run on. The package manager leaves this to it.
const DEVICES: &str = "1,2,3,4,6,7";

/// The packages of a workspace, as Swift Build reads them.
#[derive(Debug, Default)]
pub struct Packages {
    /// The projects and targets.
    pub(super) objects: Vec<Value>,
    pub(super) warnings: Vec<String>,
    /// Whether nobody looked for them.
    pub(super) is_unknown: bool,
}

impl Packages {
    pub(super) fn unknown() -> Packages {
        Packages {
            is_unknown: true,
            ..Packages::default()
        }
    }

    /// Take the packages from the description of a workspace, without `root`, the package
    /// that is there only for the others.
    pub(super) fn of_workspace(objects: Vec<Value>, root: &str) -> Packages {
        let guid = |it: &Value| {
            let guid = it["contents"]["guid"].as_str();
            guid.unwrap_or_default().to_string()
        };
        let is_package = |it: &Value| {
            it["type"] == "project"
                && guid(it)
                    .strip_prefix("PACKAGE:")
                    .is_some_and(|it| it != root)
        };
        let (mut all, others): (Vec<_>, Vec<_>) = objects.into_iter().partition(is_package);
        let lists = all.iter().map(|it| it["contents"]["targets"].as_array());
        let targets: Vec<Value> = lists.flatten().flatten().cloned().collect();
        for project in &mut all {
            let configurations = project["contents"]["buildConfigurations"].as_array_mut();
            for configuration in configurations.into_iter().flatten() {
                let devices = &mut configuration["buildSettings"]["TARGETED_DEVICE_FAMILY"];
                if *devices == "" {
                    *devices = json!(DEVICES);
                }
            }
        }
        let is_wanted = |it: &Value| it["type"] == "target" && targets.contains(&it["signature"]);
        all.extend(others.into_iter().filter(is_wanted));
        Packages {
            objects: all,
            ..Packages::default()
        }
    }

    /// The signatures of the projects.
    pub(super) fn projects(&self) -> impl Iterator<Item = String> {
        let projects = self.objects.iter().filter(|it| it["type"] == "project");
        projects.filter_map(|it| Some(it["signature"].as_str()?.to_string()))
    }

    /// The target that makes the product `name` of a package. As in Xcode, it does not matter which
    /// package the project names for it. But when more than one has such a product, Xcode takes one
    /// of them by chance, and paron takes the named one.
    pub(super) fn product(&self, name: &str, package: Option<&str>) -> Result<String, String> {
        let end = format!("_{name}.{name}");
        let guids = self.objects.iter().filter_map(|it| {
            let guid = it["contents"]["guid"].as_str()?;
            let package = guid
                .strip_prefix("PACKAGE-PRODUCT:")?
                .strip_suffix(end.as_str())?;
            Some((package, guid))
        });
        let found: Vec<_> = guids.collect();
        let named = found.iter().find(|(it, _)| Some(*it) == package);
        match (named, found.as_slice()) {
            (Some((_, guid)), _) | (None, [(_, guid)]) => Ok(guid.to_string()),
            (None, []) => Err(format!("no package has the product {name}")),
            _ => Err(format!("more than one package has the product {name}")),
        }
    }
}

/// The name that the package manager has for a package: the last part of its place.
fn identity(place: &str) -> String {
    let name = place.trim_end_matches('/').rsplit(['/', ':']).next();
    let name = name.unwrap_or_default();
    name.strip_suffix(".git").unwrap_or(name).to_lowercase()
}

/// The folder of a package that a project refers to.
fn local_folder(reference: &PbxObject, directory: &Path) -> Result<PathBuf, String> {
    let folder = on_disk(&directory.join(text(reference, "relativePath")));
    fs::canonicalize(&folder).map_err(|error| format!("{}: {error}", folder.display()))
}

/// The name of the package that a project refers to, unless its folder is missing.
pub(super) fn identity_of(reference: &PbxObject, directory: &Path) -> Option<String> {
    if reference.isa == "XCLocalSwiftPackageReference" {
        let folder = local_folder(reference, directory).ok()?;
        return Some(identity(&folder.to_string_lossy()));
    }
    Some(identity(&text(reference, "repositoryURL")))
}

fn refuse_traits(reference: &PbxObject, package: &str) -> Result<(), String> {
    if reference.get("traits").is_some() {
        return Err(format!(
            "{package}: the traits of a package are not supported yet"
        ));
    }
    Ok(())
}

/// The versions that a project takes of a package, as a manifest has them.
fn requirement(reference: &PbxObject) -> Result<String, String> {
    let url = text(reference, "repositoryURL");
    refuse_traits(reference, &url)?;
    let Some(Plist::Dict(rule)) = reference.get("requirement") else {
        return Err(format!(
            "{url}: the project has no version for this package"
        ));
    };
    let value = |key: &str| {
        let value = rule.get(key).map(plist_to_setting_string);
        value.ok_or_else(|| format!("{url}: the version of this package has no {key}"))
    };
    Ok(match value("kind")?.as_str() {
        "upToNextMajorVersion" => format!("from: {:?}", value("minimumVersion")?),
        "upToNextMinorVersion" => {
            format!(".upToNextMinor(from: {:?})", value("minimumVersion")?)
        }
        "exactVersion" => format!("exact: {:?}", value("version")?),
        "versionRange" => format!(
            "{:?}..<{:?}",
            value("minimumVersion")?,
            value("maximumVersion")?
        ),
        "branch" => format!("branch: {:?}", value("branch")?),
        "revision" => format!("revision: {:?}", value("revision")?),
        other => {
            return Err(format!(
                "{url}: a version of the kind {other} is not supported"
            ));
        }
    })
}

/// The packages in the files of a project.
fn folders_in(member: &Member) -> Vec<PathBuf> {
    let paths = member.project.resolve_all_file_paths(&member.directory());
    let mut all = Vec::new();
    for file in member.project.objects_of_type("PBXFileReference") {
        let folder = paths.get(&file.id).map(|it| on_disk(it));
        all.extend(folder.filter(|it| is_swift_package(it)));
    }
    for group in member
        .project
        .objects_of_type("PBXFileSystemSynchronizedRootGroup")
    {
        let Some(folder) = paths.get(&group.id).map(|it| on_disk(it)) else {
            continue;
        };
        let mut found = Vec::new();
        list_folder(&folder, "", &[], &mut found);
        let found = found.iter().map(|it| folder.join(it));
        all.extend(found.filter(|it| is_swift_package(it)));
    }
    all
}

/// The manifest that names all packages: the ones of the workspace, which are in `folders`,
/// and the ones that its projects have or refer to.
pub(super) fn manifest(members: &[Member], folders: &[PathBuf]) -> Result<String, String> {
    let mut local = folders.to_vec();
    let mut all = BTreeMap::new();
    for member in members {
        local.extend(folders_in(member));
        let project = &member.project;
        // A project can still have a reference that it does not list any more. Xcode ignores it.
        let listed = project.project().map(|it| it.ids("packageReferences"));
        let listed = listed.into_iter().flatten();
        for reference in listed.filter_map(|it| project.object(it)) {
            if reference.isa == "XCLocalSwiftPackageReference" {
                refuse_traits(reference, &text(reference, "relativePath"))?;
                local.push(local_folder(reference, &member.directory())?);
                continue;
            }
            let url = text(reference, "repositoryURL");
            let line = format!(".package(url: {url:?}, {})", requirement(reference)?);
            let first = all.entry(identity(&url)).or_insert_with(|| line.clone());
            // A manifest has a package once.
            if *first != line {
                eprintln!(
                    "paron: warning: the projects ask for a package in two ways, and the first \
                     one counts: {first} and {line}"
                );
            }
        }
    }
    // As in Xcode, a package on the disk takes the place of the one with the same name.
    for folder in local {
        let folder =
            fs::canonicalize(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
        let folder = folder.to_string_lossy();
        all.insert(identity(&folder), format!(".package(path: {folder:?})"));
    }
    let lines: Vec<String> = all.into_values().collect();
    Ok(format!(
        "// swift-tools-version: 5.9\nimport PackageDescription\n\n\
         let package = Package(name: {ROOT:?}, dependencies: [\n    {},\n])\n",
        lines.join(",\n    ")
    ))
}

/// Whether a target needs a product of a package that is no plug-in.
pub(crate) fn uses_packages(project: &PbxProject) -> bool {
    let products = project.objects_of_type("XCSwiftPackageProductDependency");
    let mut names = products.iter().map(|it| text(it, "productName"));
    names.any(|it| !it.starts_with(PLUG_IN))
}

pub(super) fn are_needed(members: &[Member]) -> bool {
    members.iter().any(|it| uses_packages(&it.project))
}

/// Get the packages of a workspace into the folder `place`, and describe them. `resolved` is
/// the file in which Xcode keeps the versions.
pub(super) fn read(
    members: &[Member],
    folders: &[PathBuf],
    resolved: &Path,
    place: Option<&Path>,
) -> Result<Packages, String> {
    if !are_needed(members) {
        return Ok(Packages::default());
    }
    let place =
        place.ok_or("the project has Swift packages: name a folder for them with --packages")?;
    let place = std::path::absolute(place).map_err(|error| error.to_string())?;
    let root = place.join(ROOT);
    let failed = |error: std::io::Error| format!("{}: {error}", root.display());
    fs::create_dir_all(&root).map_err(failed)?;
    fs::write(root.join("Package.swift"), manifest(members, folders)?).map_err(failed)?;
    if resolved.is_file() {
        fs::copy(resolved, root.join("Package.resolved")).map_err(failed)?;
    }
    let mut swift = Command::new("swift");
    // On a Mac, a manifest gets the right answers without it.
    if !cfg!(target_os = "macos") {
        let compiler = compiler_for_manifests(&place)
            .map_err(|error| format!("{}: {error}", place.display()))?;
        swift.env("SWIFT_EXEC_MANIFEST", compiler);
    }
    swift
        .args(["package", "--package-path"])
        .arg(&root)
        .arg("--scratch-path")
        .arg(&place)
        // Xcode makes frameworks of them.
        .args(["--experimental-build-dylibs-as-frameworks", "dump-pif"]);
    let (output, messages) = loop {
        let output = swift.output();
        let output = output.map_err(|error| format!("cannot run swift: {error}"))?;
        let messages = String::from_utf8_lossy(&output.stderr).into_owned();
        if output.status.success() {
            break (output, messages);
        }
        // It stops at the first folder that is not there.
        let is_new = link_folder(&messages, &place.join("checkouts"));
        if !is_new.map_err(|error| format!("{}: {error}", place.display()))? {
            return Err(format!("the Swift packages:\n{}", messages.trim_end()));
        }
    };
    let mut objects: Vec<Value> = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("cannot read the description of the packages: {error}"))?;
    name_programs(&mut objects, &place);
    let mut packages = Packages::of_workspace(objects, ROOT);
    let warnings = messages
        .lines()
        .filter_map(|it| it.strip_prefix("warning: "));
    // Nothing in our own package uses the others.
    let warnings = warnings.filter(|it| !it.starts_with(&format!("'{ROOT}'")));
    packages.warnings.extend(warnings.map(str::to_string));
    Ok(packages)
}

/// A plug-in of a package can run a program of the package. The package manager names the place where it
/// would build the program itself, so name the one of this build.
fn name_programs(objects: &mut [Value], packages: &Path) {
    let place = packages.join("out/Products/Debug");
    let place = standardized(&place.to_string_lossy());
    // It can write an accent in two ways.
    let places = [place.nfc().collect(), place.nfd().collect(), place];
    for object in objects {
        replace(object, &places);
    }
}

fn replace(value: &mut Value, places: &[String; 3]) {
    match value {
        Value::String(text) => {
            for place in places {
                *text = text.replace(place, "$(BUILD_DIR)/$(CONFIGURATION)");
            }
        }
        Value::Array(all) => all.iter_mut().for_each(|it| replace(it, places)),
        Value::Object(all) => all.values_mut().for_each(|it| replace(it, places)),
        _ => {}
    }
}

/// Give the folder of a target the name that the manifest has for it, when only the case of its
/// letters is different: a Mac does not see that. This is only for a package that was downloaded
/// into `checkouts`, and not for one of the user. The answer is whether there is a new link.
fn link_folder(messages: &str, checkouts: &Path) -> std::io::Result<bool> {
    let names = messages.lines().find_map(|line| {
        let (package, rest) = line
            .strip_prefix("error: '")?
            .split_once("': invalid custom path '")?;
        Some((package, rest.split_once("' for target '")?.0))
    });
    let Some((package, folder)) = names else {
        return Ok(false);
    };
    let mut at = on_disk(&checkouts.join(package));
    let mut is_new = false;
    for part in Path::new(folder).components() {
        at.push(part);
        if at.exists() {
            continue;
        }
        if at.is_symlink() {
            fs::remove_file(&at)?;
        }
        let found = on_disk(&at);
        if found == at || !found.exists() {
            break;
        }
        // A relative link still works when the folder of the project moves.
        let name = found.file_name().unwrap_or_default();
        std::os::unix::fs::symlink(name, &at)?;
        is_new = true;
    }
    Ok(is_new)
}

/// Write the compiler that gives a manifest the answers of a Mac into `folder`.
fn compiler_for_manifests(folder: &Path) -> std::io::Result<PathBuf> {
    // The package manager keeps what a manifest says until a variable has another value, and the
    // path of the compiler is one. So a new paron asks again.
    let name = concat!("swiftc-for-manifests-", env!("CARGO_PKG_VERSION"));
    let compiler = folder.join(name);
    fs::write(&compiler, include_str!("swiftc-for-manifests.sh"))?;
    fs::set_permissions(&compiler, fs::Permissions::from_mode(0o755))?;
    Ok(compiler)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_of_a_package_has_the_place_of_this_build() {
        // Both ways to write the accent, and a letter that JSON writes in another way.
        let command = |place: &str| {
            json!([{"contents": {"customTasks": [{
                "commandLine": [format!("{place}/Debug/Maker"), format!("{place}/Debug-linux-aarch64/Maker")],
                "outputFilePaths": ["/a/plugins/Made.swift"],
            }]}}])
        };
        for name in ["caf\u{e9} \"1\"", "cafe\u{301} \"1\""] {
            let mut objects = command(&format!("/{name}/out/Products"));
            let packages = Path::new("/b/../caf\u{e9} \"1\"/.");
            name_programs(objects.as_array_mut().unwrap(), packages);
            assert_eq!(
                objects[0]["contents"]["customTasks"][0],
                json!({
                    "commandLine": [
                        "$(BUILD_DIR)/$(CONFIGURATION)/Maker",
                        "$(BUILD_DIR)/$(CONFIGURATION)-linux-aarch64/Maker",
                    ],
                    "outputFilePaths": ["/a/plugins/Made.swift"],
                })
            );
        }
    }

    /// The disk of a Mac finds these folders without a link.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_gets_a_link_with_the_name_of_the_manifest() {
        let out = std::env::temp_dir().join("paron_packages_letter_case");
        let _ = fs::remove_dir_all(&out);
        let link = |project: &str, folder: &str| {
            let error = "error: 'voice': invalid custom path";
            let messages = format!("a\n{error} '{folder}' for target 'A'\n");
            link_folder(&messages, &out.join(project)).unwrap()
        };
        let sources = |project: &str| out.join(project).join("Voice/Sources");
        fs::create_dir_all(sources("one").join("Kit")).unwrap();
        fs::create_dir_all(sources("one").join("Sounds")).unwrap();

        assert!(link("one", "sources/KIT"));
        assert!(!link("one", "sources/KIT"));
        assert!(link("one", "sources/SOUNDS"));
        assert!(!link("one", "Sources/Nowhere"));
        // The links work in another place too.
        fs::rename(out.join("one"), out.join("two")).unwrap();
        let voice = out.join("two/Voice");
        assert!(voice.join("sources/KIT").is_dir() && voice.join("sources/SOUNDS").is_dir());

        // One that points to nothing is made again.
        fs::remove_file(voice.join("Sources/KIT")).unwrap();
        std::os::unix::fs::symlink("Gone", voice.join("Sources/KIT")).unwrap();
        assert!(link("two", "Sources/KIT"));
        assert!(voice.join("Sources/KIT").is_dir());

        // A dead link of the package gets no link, or this would never end.
        std::os::unix::fs::symlink("Gone", voice.join("Sources/HUM")).unwrap();
        assert!(!link("two", "Sources/hum"));

        assert!(!link_folder("error: other", &out).unwrap());
        fs::remove_dir_all(&out).unwrap();
    }

    #[test]
    fn a_manifest_gets_the_answers_of_a_mac() {
        // The first line is from Kanna.
        let manifest = "\
#if swift(>=5.3) && !os(Linux)
let dependencies: [Target.Dependency] = []
#elseif os(macOS) || os( OSX )
  #if os(iOS) || os(Linux)
import Darwin.C
#elseif canImport(Darwin) || canImport(Glibc) || canImport(AppKit)
import Darwin
let text = \"os(Linux)\"
";
        let expected = "\
#if swift(>=5.3) && !false
let dependencies: [Target.Dependency] = []
#elseif true || true
  #if false || false
import Glibc
#elseif true || false || canImport(AppKit)
import Glibc
let text = \"os(Linux)\"
";
        let folder = std::env::temp_dir().join("paron_manifest_answers");
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("manifest.swift");
        fs::write(&file, manifest).unwrap();
        // As the package manager writes it.
        let path = file.display().to_string().replace('/', "\\/");
        let overlay = format!(
            r#"{{"version":0,"roots":[{{"external-contents":"{path}","name":"a","type":"file"}}]}}"#
        );
        fs::write(folder.join("vfs.yaml"), overlay).unwrap();
        // In the place of the real compiler.
        fs::write(folder.join("swiftc"), "#!/bin/sh\necho \"$@\"\n").unwrap();
        fs::set_permissions(folder.join("swiftc"), fs::Permissions::from_mode(0o755)).unwrap();
        let compiler = compiler_for_manifests(&folder).unwrap();
        let compile = |arguments: [&str; 4]| {
            Command::new(&compiler)
                .current_dir(&folder)
                .args(arguments)
                .env("PATH", format!("{}:/usr/bin:/bin", folder.display()))
                .output()
                .unwrap()
        };
        // A plugin has no overlay, and stays as it is.
        let output = compile(["-L", "/api", "-lPackagePlugin", "a plugin.swift"]);
        assert_eq!(output.stdout, b"-L /api -lPackagePlugin a plugin.swift\n");
        assert!(
            !compile(["-L", "/api", "-lOther", "other.swift"])
                .status
                .success()
        );
        let output = compile(["-vfsoverlay", "vfs.yaml", "-o", "a program"]);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(output.stdout, b"-vfsoverlay vfs.yaml -o a program\n");
        assert_eq!(fs::read_to_string(&file).unwrap(), expected);
        fs::remove_dir_all(&folder).unwrap();
    }
    use crate::pbxproj::PbxProject;

    #[test]
    fn the_manifest_has_the_versions_of_the_project() {
        let folder = std::env::temp_dir().join("paron_packages_manifest");
        let _ = fs::remove_dir_all(&folder);
        for package in ["Own", "Near"] {
            fs::create_dir_all(folder.join(package)).unwrap();
            fs::write(folder.join(package).join("Package.swift"), "").unwrap();
        }
        let rules = [
            "{kind = upToNextMajorVersion; minimumVersion = 1.2.0; }",
            "{kind = upToNextMinorVersion; minimumVersion = 1.2.0; }",
            "{kind = exactVersion; version = 1.2.0; }",
            "{kind = versionRange; minimumVersion = 1.2.0; maximumVersion = 3.0.0; }",
            "{kind = branch; branch = main; }",
            "{kind = revision; revision = abc; }",
        ];
        let mut objects = String::new();
        let mut listed = "L, Z, N".to_string();
        for (index, rule) in rules.iter().enumerate() {
            listed = format!("R{index}, {listed}");
            objects += &format!(
                "R{index} = {{isa = XCRemoteSwiftPackageReference; \
                 repositoryURL = \"https://example.com/p{index}.git\"; requirement = {rule}; }};"
            );
        }
        let text = format!(
            "{{ objects = {{ P = {{isa = PBXProject; mainGroup = G; packageReferences = ({listed}); }};
             {objects}
             G = {{isa = PBXGroup; children = (F); sourceTree = \"<group>\"; }};
             F = {{isa = PBXFileReference; path = Near; sourceTree = \"<group>\"; }};
             L = {{isa = XCLocalSwiftPackageReference; relativePath = Own; }};
             O1 = {{isa = XCLocalSwiftPackageReference; relativePath = Missing; }};
             O2 = {{isa = XCRemoteSwiftPackageReference; repositoryURL = \"https://example.com/old\"; }};
             Z = {{isa = XCRemoteSwiftPackageReference; repositoryURL = \"https://example.com/P0\";
                 requirement = {{kind = branch; branch = second; }}; }};
             N = {{isa = XCRemoteSwiftPackageReference; repositoryURL = \"git@example.com:a/near.git\";
                 requirement = {{kind = branch; branch = main; }}; }}; }}; rootObject = P; }}"
        );
        let member = Member {
            project: PbxProject::parse(text.as_bytes()).unwrap(),
            path: folder.join("App.xcodeproj"),
            base_dir: folder.clone(),
        };
        let folder = fs::canonicalize(&folder).unwrap();
        let path = |name: &str| format!(".package(path: {:?})", folder.join(name));
        let url = |index: usize, version: &str| {
            format!(".package(url: \"https://example.com/p{index}.git\", {version})")
        };
        let expected = [
            // The one on the disk, and not the one with the same name from the network.
            path("Near"),
            path("Own"),
            url(0, "from: \"1.2.0\""),
            url(1, ".upToNextMinor(from: \"1.2.0\")"),
            url(2, "exact: \"1.2.0\""),
            url(3, "\"1.2.0\"..<\"3.0.0\""),
            url(4, "branch: \"main\""),
            url(5, "revision: \"abc\""),
        ];
        let text = manifest(&[member], &[]).unwrap();
        let found: Vec<&str> = text
            .lines()
            .filter_map(|it| it.trim().strip_suffix(','))
            .collect();
        assert_eq!(found, expected);
    }
    #[test]
    fn a_product_is_found_by_its_name_first() {
        let object = |guid: &str| json!({"contents": {"guid": format!("PACKAGE-PRODUCT:{guid}")}});
        let packages = Packages {
            objects: ["a_One.One", "a_Two.Two", "b_Two.Two"].map(object).to_vec(),
            ..Packages::default()
        };
        for (name, package, expected) in [
            ("One", None, Ok("PACKAGE-PRODUCT:a_One.One")),
            ("One", Some("a"), Ok("PACKAGE-PRODUCT:a_One.One")),
            // The package that the project names is another one, or is not there any more.
            ("One", Some("b"), Ok("PACKAGE-PRODUCT:a_One.One")),
            ("Two", Some("b"), Ok("PACKAGE-PRODUCT:b_Two.Two")),
            (
                "Two",
                Some("c"),
                Err("more than one package has the product Two"),
            ),
            (
                "Two",
                None,
                Err("more than one package has the product Two"),
            ),
            ("Three", Some("a"), Err("no package has the product Three")),
        ] {
            let found = packages.product(name, package);
            assert_eq!(found.as_deref().map_err(String::as_str), expected);
        }
    }
}
