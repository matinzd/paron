//! The project of an `.xcodeproj`, in either format.
//!
//! Such a folder has a `project.pbxproj`, or a `project.xcproj`, which Xcode writes since
//! version 27. The newer format is JSON and has a model of its own. This module turns it into
//! the objects of the older one, so that all that comes after it is the same for both.

use std::path::{Path, PathBuf};

use crate::formats::json::parse_relaxed;
use crate::pbxproj::PbxProject;

mod objects;
mod place;

/// The file name Xcode uses inside an `.xcodeproj`.
pub const PROJECT_FILE: &str = "project.xcproj";

/// Whether `path` names a project document in the new format.
pub fn is_xcproj(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()) == Some("xcproj")
}

/// Find the project document to read.
///
/// That is an explicit `.xcproj`, or the `project.xcproj` sitting where a
/// `.pbxproj` would be, when there is no `.pbxproj`. [`read`] refuses a folder
/// that has both.
///
/// `path` may be the project directory, the `.pbxproj` inside it (which is how
/// `-project` resolves), or a loose document.
pub fn locate(path: &Path) -> Option<PathBuf> {
    if is_xcproj(path) {
        return Some(path.to_path_buf());
    }
    let directory = if path.is_dir() { path } else { path.parent()? };
    if directory.join("project.pbxproj").is_file() {
        return None;
    }
    let candidate = directory.join(PROJECT_FILE);
    if candidate.is_file() {
        return Some(candidate);
    }
    None
}

/// The document that holds the project at `path`: see [`locate`].
pub fn document(path: &Path) -> PathBuf {
    locate(path).unwrap_or_else(|| {
        if path.is_dir() {
            path.join("project.pbxproj")
        } else {
            path.to_path_buf()
        }
    })
}

/// The directory that holds the `.xcodeproj` or the `.xcworkspace` a document is in. The paths in
/// the document are relative to it.
pub fn base_dir(document: &Path) -> PathBuf {
    let is_folder = |it: &&Path| {
        let extension = it.extension().and_then(|it| it.to_str());
        !matches!(extension, Some("xcodeproj" | "xcworkspace"))
    };
    let mut folders = document.ancestors().skip(1);
    // The parent of `App.xcodeproj` has no name.
    let folder = folders.find(is_folder);
    let folder = folder.filter(|it| !it.as_os_str().is_empty());
    let folder = folder.unwrap_or(Path::new("."));
    real(folder).unwrap_or_else(|_| folder.to_path_buf())
}

/// The path without symbolic links, as Xcode 27.2 has it. On a Mac, `/tmp` is a link to
/// `/private/tmp`, but Xcode calls it `/tmp`.
pub(crate) fn real(path: &Path) -> std::io::Result<PathBuf> {
    let real = std::fs::canonicalize(path)?;
    let short = ["tmp", "var", "etc"]
        .into_iter()
        .filter(|_| cfg!(target_os = "macos"))
        .find_map(|it| {
            let inside = real.strip_prefix(Path::new("/private").join(it)).ok()?;
            Some(Path::new("/").join(it).join(inside))
        });
    Ok(short.unwrap_or(real))
}

/// The name of the `.xcodeproj` that a document is in.
pub fn project_name(document: &Path) -> String {
    let folder = document.parent().and_then(Path::file_stem);
    folder.map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// Read the project at `path`, in either format, and find its [`base_dir`].
pub fn open(path: &Path) -> Result<(PbxProject, PathBuf), String> {
    let document = document(path);
    let bytes =
        std::fs::read(&document).map_err(|e| format!("cannot read {}: {e}", document.display()))?;
    Ok((read(&document, &bytes)?, base_dir(&document)))
}

/// Read a project from the contents of its document, which says the format by its name.
pub fn read(document: &Path, contents: &[u8]) -> Result<PbxProject, String> {
    let other = if is_xcproj(document) {
        "project.pbxproj"
    } else {
        PROJECT_FILE
    };
    // Xcode does not open it either: the two can say something else.
    if document.with_file_name(other).is_file() {
        return Err(format!(
            "{} has a project.pbxproj and a {PROJECT_FILE}: keep only one of them",
            document.parent().unwrap_or(document).display()
        ));
    }
    let project = if is_xcproj(document) {
        std::str::from_utf8(contents)
            .map_err(|e| e.to_string())
            .and_then(parse)
    } else {
        PbxProject::parse(contents).map_err(|e| e.to_string())
    };
    let mut project = project.map_err(|e| format!("cannot parse {}: {e}", document.display()))?;
    project
        .check_groups()
        .map_err(|e| format!("{}: {e}", document.display()))?;
    project.name = project_name(document);
    Ok(project)
}

/// Parse an `.xcproj` document.
pub fn parse(text: &str) -> Result<PbxProject, String> {
    objects::project(&parse_relaxed(text)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::plist::Plist;
    use crate::pbxproj::{PbxObject, strings_of};

    /// A small project as Xcode writes it.
    const SAMPLE: &str = r#"{
      "default-configuration": "Release",
      "configurations": [
        { "name": "Debug", "file": "Settings/App.xcconfig" },
        "Release",
      ],
      "localizations": { "development": "en", "supported": [ "Base" ] },
      "packages": [
        { "kind": "remote", "repository": "https://example.com/Kit.git", "version": { "branch": "main" } },
      ],
      "files": [
        {
          "kind": "group",
          "path": "Sources",
          "children": [
            { "path": "b.m", "target-membership": [ "App/compile-sources" ] },
            { "path": "a.m", "target-membership": [ { "build-phase": "App/compile-sources", "arguments": "-DA" } ] },
          ],
        },
        { "kind": "group", "name": "Settings", "children": [ { "path": "App.xcconfig" } ] },
        { "kind": "group", "name": "Products", "children": [ { "path": "<PRODUCTS>/App.app", "type": "wrapper.application" } ] },
      ],
      "targets": [
        {
          "name": "App",
          "id": "0000000000000000000000A1",
          "product": "Products/App.app",
          "product-type": "application",
          "build-phases": [ "compile-sources", "resources", { "kind": "copy", "name": "Embed" } ],
          "package-product-members": [
            { "package": "Kit", "product-name": "Kit", "build-phase": { "build-phase": "copy/Embed" } },
          ],
          "build-settings": { "NAME": "any", "SDKROOT": "iphoneos" },
        },
      ],
    }"#;

    /// The sample with one change in its text.
    fn changed(from: &str, to: &str) -> Result<PbxProject, String> {
        assert_eq!(SAMPLE.matches(from).count(), 1, "{from}");
        parse(&SAMPLE.replace(from, to))
    }

    fn message(from: &str, to: &str) -> String {
        changed(from, to).err().unwrap_or_default()
    }

    /// The only object of a kind.
    fn only<'a>(project: &'a PbxProject, isa: &str) -> &'a PbxObject {
        let mut all = project.objects.values().filter(|it| it.isa == isa);
        let first = all.next().unwrap();
        assert!(all.next().is_none(), "more than one {isa}");
        first
    }

    #[test]
    fn a_phase_has_its_files_in_the_order_of_their_names() {
        let project = parse(SAMPLE).unwrap();
        let phase = only(&project, "PBXSourcesBuildPhase");
        let files = phase.ids("files").into_iter().map(|id| {
            let file = project.object(id).unwrap().string("fileRef").unwrap();
            project.object(&file).unwrap().string("path").unwrap()
        });
        assert_eq!(files.collect::<Vec<_>>(), ["a.m", "b.m"]);
        let paths = project.resolve_all_file_paths(Path::new("/project"));
        assert!(paths.values().any(|it| it.ends_with("Sources/a.m")));
    }

    #[test]
    fn ids_do_not_depend_on_what_else_is_in_the_file() {
        let ids = |project: PbxProject| only(&project, "PBXSourcesBuildPhase").id.clone();
        let more =
            r#""files": [ { "path": "first.txt", "target-membership": [ "App/resources" ] },"#;
        assert_eq!(
            ids(parse(SAMPLE).unwrap()),
            ids(changed(r#""files": ["#, more).unwrap())
        );
    }

    #[test]
    fn what_paron_does_not_know_stops_with_its_name() {
        for (from, to, expected) in [
            (
                r#""default-configuration""#,
                r#""zap": 1, "default-configuration""#,
                r#"the key "zap" is not known here"#,
            ),
            (
                r#""arguments": "-DA""#,
                r#""arguments": "-DA", "zap": true"#,
                r#"files[0].children[1].target-membership[0]: the key "zap" is not known here"#,
            ),
            (
                r#""kind": "group", "name": "Settings""#,
                r#""kind": "zap", "name": "Settings""#,
                r#"files[1].kind: "zap" is not known here"#,
            ),
            (
                r#"[ "compile-sources", "resources","#,
                r#"[ "compile-sources", "zap","#,
                r#"targets[0].build-phases[1]: the phase "zap" is not known here"#,
            ),
            (
                r#""name": "Embed""#,
                r#""name": "Embed", "bundle-base-path": "zap""#,
                r#"targets[0].build-phases[2].bundle-base-path: "zap" is not known here"#,
            ),
            (
                r#""id": "0000000000000000000000A1","#,
                r#""id": "0000000000000000000000A1", "kind": "zap","#,
                r#"targets[0].kind: "zap" is not known here"#,
            ),
            (
                r#"{ "branch": "main" }"#,
                r#"{ "branch": "main", "zap": "1" }"#,
                r#"packages[0].version: the key "zap" is not known here"#,
            ),
            (
                r#""default-configuration""#,
                r#""required-capabilities": [ "zap" ], "default-configuration""#,
                "the project needs a version of Xcode with support for zap, which paron does not have",
            ),
        ] {
            assert_eq!(message(from, to), expected);
        }
    }

    #[test]
    fn a_name_has_to_be_for_one_thing() {
        let file = "the project has no such file, or more than one";
        let phase = "the project has no such phase, or more than one";
        for (from, to, expected) in [
            (
                "Settings/App.xcconfig",
                "Settings/Lost.xcconfig",
                format!("configurations[0].file: {file}"),
            ),
            (
                r#"{ "path": "App.xcconfig" }"#,
                r#"{ "path": "App.xcconfig" }, { "path": "x/App.xcconfig" }"#,
                format!("configurations[0].file: {file}"),
            ),
            (
                r#""Products/App.app""#,
                r#""id:nothing""#,
                format!("targets[0].product: {file}"),
            ),
            (
                r#"[ "App/compile-sources" ]"#,
                r#"[ "App/headers" ]"#,
                format!("files[0].children[0].target-membership[0]: {phase}"),
            ),
            (
                r#"[ "compile-sources", "resources","#,
                r#"[ "compile-sources", "compile-sources","#,
                format!("files[0].children[0].target-membership[0]: {phase}"),
            ),
            // There can be many copies, so a copy always needs its name.
            (
                "copy/Embed",
                "copy",
                format!("targets[0].package-product-members[0].build-phase.build-phase: {phase}"),
            ),
            (
                r#""package": "Kit""#,
                r#""package": "Lost""#,
                "targets[0].package-product-members[0].package: the project has no package with \
                 this name, or more than one"
                    .to_string(),
            ),
            (
                r#""Release",
      ]"#,
                r#""Release", "Debug" ]"#,
                "configurations[2]: the configuration Debug is there twice".to_string(),
            ),
            (
                r#""path": "b.m""#,
                r#""path": "b.m", "id": "0000000000000000000000A1""#,
                "the id 0000000000000000000000A1 is there twice".to_string(),
            ),
        ] {
            assert!(
                message(from, to).ends_with(&expected),
                "{}",
                message(from, to)
            );
        }
    }

    #[test]
    fn a_value_of_another_kind_is_an_error() {
        for (from, to, expected) in [
            (
                r#""NAME": "any""#,
                r#""NAME": 1"#,
                "targets[0].build-settings.NAME: this has to be text",
            ),
            (
                r#""default-configuration": "Release","#,
                "",
                r#"there is no "default-configuration""#,
            ),
            (
                r#""path": "b.m""#,
                r#""path": "~/b.m""#,
                r#"files[0].children[0].path: "~/b.m" is not a path that Xcode writes"#,
            ),
            (
                r#""path": "b.m""#,
                r#""path": "<ZAP>/b.m""#,
                r#"files[0].children[0].path: "<ZAP>/b.m" is not a path that Xcode writes"#,
            ),
            (
                r#"[ "compile-sources", "resources","#,
                r#"[ "compile-sources", "resources", "script","#,
                "targets[0].build-phases[2]: this phase has to be an object",
            ),
        ] {
            assert_eq!(message(from, to), expected);
        }
    }

    #[test]
    fn a_setting_can_be_for_some_configurations() {
        let value = |settings: &str, configuration: &str| {
            let text = SAMPLE.replace(r#", "file": "Settings/App.xcconfig""#, "");
            let project = parse(&text.replace(r#""NAME": "any""#, settings)).unwrap();
            let settings = project.resolve_settings("App", configuration).unwrap();
            settings.text("NAME").to_string()
        };
        let two = r#""NAME[config=Debug]": "one", "NAME[config=Rel*]": "two""#;
        assert_eq!(value(two, "Debug"), "one");
        assert_eq!(value(two, "Release"), "two");
        // Xcode takes the entry that says the least.
        let all = r#""NAME[config=Debug]": "exact", "NAME[config=D*]": "some", "NAME": "any""#;
        assert_eq!(value(all, "Debug"), "any");
        let both = r#""NAME[config=Debug]": "exact", "NAME[config=D*]": "some""#;
        assert_eq!(value(both, "Debug"), "some");
        // For these two, the order in Xcode is another one each time.
        assert_eq!(
            message(
                r#""NAME": "any""#,
                r#""NAME[config=D*]": "1", "NAME[config=*g]": "2""#
            ),
            "targets[0].build-settings.NAME[config=*g]: two entries set NAME for the \
             configuration Debug"
        );
        assert_eq!(
            message(
                r#""NAME": "any""#,
                r#""NAME[config=Debug][config=Release]": "1""#
            ),
            "targets[0].build-settings.NAME[config=Debug][config=Release]: a setting can have \
             one condition for the configuration"
        );
    }

    #[test]
    fn a_package_has_each_kind_of_version() {
        for (version, expected) in [
            (r#"{ "revision": "abc" }"#, "revision abc"),
            (r#"{ "branch": "main" }"#, "branch main"),
            (r#"{ "version": "1.2.3" }"#, "exactVersion 1.2.3"),
            (
                r#"{ "version-range": "1.0.0..<2.0.0" }"#,
                "versionRange 2.0.0 1.0.0",
            ),
            (
                r#"{ "version-range-min": "1.0.0", "version-range-max": "2.0.0" }"#,
                "versionRange 2.0.0 1.0.0",
            ),
            (
                r#"{ "up-to-next-minor-version": "1.0.0" }"#,
                "upToNextMinorVersion 1.0.0",
            ),
            (
                r#"{ "up-to-next-major-version": "1.0.0" }"#,
                "upToNextMajorVersion 1.0.0",
            ),
        ] {
            let project = changed(r#"{ "branch": "main" }"#, version).unwrap();
            let package = only(&project, "XCRemoteSwiftPackageReference");
            let Some(Plist::Dict(rule)) = package.get("requirement") else {
                panic!("no version");
            };
            let fields = ["kind", "revision", "branch", "version"];
            let fields = fields
                .into_iter()
                .chain(["maximumVersion", "minimumVersion"]);
            let fields = fields.filter_map(|it| rule.get(it)?.as_str_value());
            assert_eq!(fields.collect::<Vec<_>>().join(" "), expected);
        }
    }

    #[test]
    fn a_file_in_a_phase_has_its_attributes() {
        for (key, expected) in [
            (r#""header-role": "public""#, "Public"),
            (r#""mach-interface-generation": "both""#, "Client Server"),
            (r#""is-weak": true"#, "Weak"),
            (r#""code-sign-on-copy": true"#, "CodeSignOnCopy"),
            (r#""code-generation": "skip""#, "no_codegen"),
            (r#""code-generation": "default""#, ""),
            (
                r#""code-generation-visibility": "private""#,
                "private_codegen",
            ),
            (
                r#""header-preservation": "remove-on-copy""#,
                "RemoveHeadersOnCopy",
            ),
            (r#""decompress": true"#, "--decompress"),
        ] {
            let project = changed(r#""arguments": "-DA""#, key).unwrap();
            let settings = project.objects.values().find_map(|it| it.get("settings"));
            let attributes = match settings {
                Some(Plist::Dict(it)) => it.get("ATTRIBUTES").map(strings_of),
                _ => None,
            };
            assert_eq!(attributes.unwrap_or_default().join(" "), expected);
        }
    }

    #[test]
    fn the_folder_of_a_project_is_the_real_one() {
        // Measured with Xcode 27.2, which stays beside a link that a workspace names.
        let dir = std::env::temp_dir().join("paron_xcproj_real");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Elsewhere/App.xcodeproj")).unwrap();
        std::fs::create_dir_all(dir.join("Links")).unwrap();
        let link = |to: &str, at: &str| std::os::unix::fs::symlink(to, dir.join(at)).unwrap();
        link("Elsewhere", "Link");
        link("../Elsewhere/App.xcodeproj", "Links/App.xcodeproj");
        let of = |project: &str| base_dir(&dir.join(project).join("project.pbxproj"));
        assert_eq!(of("Link/App.xcodeproj"), dir.join("Elsewhere"));
        assert_eq!(of("Links/App.xcodeproj"), dir.join("Links"));
        let real = real(&dir.join("Links/App.xcodeproj")).unwrap();
        assert_eq!(real, dir.join("Elsewhere/App.xcodeproj"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn locates_the_document_inside_a_project_directory() {
        let dir = std::env::temp_dir().join("paron_xcproj_locate");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(locate(&dir).is_none());
        std::fs::write(dir.join(PROJECT_FILE), SAMPLE).unwrap();
        assert_eq!(locate(&dir), Some(dir.join(PROJECT_FILE)));
        // A path that resolved to the .pbxproj still finds the JSON one.
        assert_eq!(
            locate(&dir.join("project.pbxproj")),
            Some(dir.join(PROJECT_FILE))
        );
        open(&dir).unwrap();
        // Xcode does not open a project with both either.
        std::fs::write(dir.join("project.pbxproj"), "{}").unwrap();
        let error = open(&dir).err().unwrap();
        assert!(error.ends_with("keep only one of them"), "{error}");
        assert!(is_xcproj(Path::new("App.xcodeproj/project.xcproj")));
        assert!(!is_xcproj(Path::new("project.pbxproj")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
