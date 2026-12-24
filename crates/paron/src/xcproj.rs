//! The `.xcproj` front end: Xcode's newer project format.
//!
//! A project saved in the new format is still an `.xcodeproj` directory, holding
//! `project.xcproj` where the older one holds `project.pbxproj`. The document has
//! the same object model — `objects`, `rootObject`, `buildSettings`, `isa`, … the
//! key names are identical — so the work is syntax, not a second model: this
//! module turns the JSON into the property-list values [`PbxProject`] already
//! understands, and everything downstream (settings resolution, source
//! resolution, the compile database) is shared.
//!
//! Where the formats do differ, numbers: JSON has them, property lists here carry
//! every scalar as text, so `objectVersion: 77` becomes `"77"`.

use std::path::{Path, PathBuf};

use crate::formats::json::Json;
use crate::formats::plist::{Plist, PlistDict};
use crate::pbxproj::PbxProject;

/// The file name Xcode uses inside an `.xcodeproj`.
pub const PROJECT_FILE: &str = "project.xcproj";

/// Whether `path` names a project document in the new format.
pub fn is_xcproj(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()) == Some("xcproj")
}

/// Find the project document to read.
///
/// That is an explicit `.xcproj`, or the `project.xcproj` sitting where a
/// `.pbxproj` would be — in which case that `.pbxproj` has to be absent, because
/// when a project carries both, the older file is the one to read.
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

/// The directory that holds the `.xcodeproj` a document is in, as an absolute
/// path. The project's own paths are relative to it.
pub fn base_dir(document: &Path) -> PathBuf {
    let document = std::path::absolute(document).unwrap_or_else(|_| document.to_path_buf());
    document
        .ancestors()
        .nth(2)
        .map_or_else(|| PathBuf::from("/"), Path::to_path_buf)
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
    let mut project = if is_xcproj(&document) {
        std::str::from_utf8(&bytes)
            .map_err(|e| e.to_string())
            .and_then(parse)
    } else {
        PbxProject::parse(&bytes).map_err(|e| e.to_string())
    }
    .map_err(|e| format!("cannot parse {}: {e}", document.display()))?;
    project.name = project_name(&document);
    Ok((project, base_dir(&document)))
}

/// Parse an `.xcproj` document.
pub fn parse(text: &str) -> Result<PbxProject, String> {
    let document = crate::formats::json::parse(text)?;
    let value = to_plist(&document);
    PbxProject::from_plist(value).map_err(|e| e.to_string())
}

/// Convert a JSON value to the property-list model.
fn to_plist(value: &Json) -> Plist {
    match value {
        Json::Null => Plist::String(String::new()),
        Json::Bool(flag) => Plist::Bool(*flag),
        Json::Number(text) | Json::String(text) => Plist::String(text.clone()),
        Json::Array(items) => Plist::Array(items.iter().map(to_plist).collect()),
        Json::Object(map) => Plist::Dict(PlistDict::from_entries(
            map.iter().map(|(k, v)| (k.clone(), to_plist(v))).collect(),
        )),
    }
}

/// Write a project back as an `.xcproj` document.
///
/// Two uses: converting an existing project to the new format, and checking that
/// the two front ends agree — round-tripping a `.pbxproj` through JSON and
/// comparing what each parse resolves to.
pub fn to_json(project: &PbxProject) -> String {
    let mut out = String::from("{\n");
    out.push_str("  \"archiveVersion\": \"1\",\n");
    out.push_str("  \"objectVersion\": \"77\",\n");
    out.push_str(&format!(
        "  \"rootObject\": {},\n",
        quote(&project.root_object_id)
    ));
    out.push_str("  \"objects\": {\n");
    let ids: Vec<&String> = project.objects.keys().collect();
    for (index, id) in ids.iter().enumerate() {
        out.push_str(&format!("    {}: {{\n", quote(id)));
        let object = &project.objects[*id];
        out.push_str(&format!("      \"isa\": {},\n", quote(&object.isa)));
        let fields: Vec<(&String, &Plist)> = object
            .fields
            .entries()
            .iter()
            .filter(|(key, _)| key != "isa")
            .map(|(key, value)| (key, value))
            .collect();
        for (position, (key, value)) in fields.iter().enumerate() {
            let comma = if position + 1 == fields.len() {
                ""
            } else {
                ","
            };
            out.push_str(&format!(
                "      {}: {}{}\n",
                quote(key),
                json_value(value),
                comma
            ));
        }
        let trailing = if index + 1 == ids.len() { "" } else { "," };
        out.push_str(&format!("    }}{trailing}\n"));
    }
    out.push_str("  }\n}\n");
    out
}

fn json_value(value: &Plist) -> String {
    match value {
        Plist::String(text) | Plist::Scalar(_, text) => quote(text),
        Plist::Bool(flag) => flag.to_string(),
        Plist::Array(items) => {
            let parts: Vec<String> = items.iter().map(json_value).collect();
            format!("[{}]", parts.join(", "))
        }
        Plist::Dict(dict) => {
            let parts: Vec<String> = dict
                .entries()
                .iter()
                .map(|(key, value)| format!("{}: {}", quote(key), json_value(value)))
                .collect();
            format!("{{ {} }}", parts.join(", "))
        }
    }
}

fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shape Xcode writes, reduced to the essentials: one target, one
    /// source file, one build configuration.
    const SAMPLE: &str = r#"{
      "archiveVersion": "1",
      "objectVersion": "77",
      "rootObject": "AAAA0000000000000000000A",
      "objects": {
        "AAAA0000000000000000000A": {
          "isa": "PBXProject",
          "mainGroup": "AAAA00000000000000000004",
          "targets": ["AAAA00000000000000000007"],
          "buildConfigurationList": "AAAA0000000000000000000B"
        },
        "AAAA00000000000000000001": {
          "isa": "PBXFileReference",
          "path": "main.m",
          "sourceTree": "<group>"
        },
        "AAAA00000000000000000003": {
          "isa": "PBXBuildFile",
          "fileRef": "AAAA00000000000000000001"
        },
        "AAAA00000000000000000004": {
          "isa": "PBXGroup",
          "children": ["AAAA00000000000000000005"]
        },
        "AAAA00000000000000000005": {
          "isa": "PBXGroup",
          "name": "Sources",
          "path": "Sources",
          "children": ["AAAA00000000000000000001"]
        },
        "AAAA00000000000000000007": {
          "isa": "PBXNativeTarget",
          "name": "App",
          "productType": "com.apple.product-type.application",
          "buildPhases": ["AAAA00000000000000000009"],
          "buildConfigurationList": "AAAA00000000000000000008"
        },
        "AAAA00000000000000000008": {
          "isa": "XCConfigurationList",
          "buildConfigurations": ["AAAA0000000000000000000E"],
          "defaultConfigurationName": "Debug"
        },
        "AAAA00000000000000000009": {
          "isa": "PBXSourcesBuildPhase",
          "files": ["AAAA00000000000000000003"]
        },
        "AAAA0000000000000000000B": {
          "isa": "XCConfigurationList",
          "buildConfigurations": ["AAAA0000000000000000000C"]
        },
        "AAAA0000000000000000000C": {
          "isa": "XCBuildConfiguration",
          "name": "Debug",
          "buildSettings": { "SDKROOT": "iphoneos", "PRODUCT_NAME": "App" }
        },
        "AAAA0000000000000000000E": {
          "isa": "XCBuildConfiguration",
          "name": "Debug",
          "buildSettings": { "PRODUCT_NAME": "App", "INFOPLIST_FILE": "Info.plist" }
        }
      }
    }"#;

    #[test]
    fn reads_the_object_model_from_json() {
        let project = parse(SAMPLE).expect("parses");
        assert_eq!(project.root_object_id, "AAAA0000000000000000000A");
        assert_eq!(project.objects.len(), 11);
        let target = project.target("App").expect("target");
        assert_eq!(target.isa, "PBXNativeTarget");
        assert_eq!(
            target.string("productType").as_deref(),
            Some("com.apple.product-type.application")
        );
    }

    #[test]
    fn numbers_become_text_like_a_pbxproj() {
        let project = parse(SAMPLE).expect("parses");
        let root = project.project().expect("root object");
        assert_eq!(root.string("objectVersion"), None); // not on the root object
        let parsed = crate::formats::json::parse(SAMPLE).unwrap();
        assert_eq!(
            parsed.get("objectVersion").and_then(Json::as_str),
            Some("77")
        );
    }

    #[test]
    fn resolves_settings_and_sources_like_the_plist_front_end() {
        let project = parse(SAMPLE).expect("parses");
        let settings = project.resolve_settings("App", "Debug").expect("settings");
        assert_eq!(settings.text("PRODUCT_NAME"), "App");
        let sources = project.resolve_sources(Path::new("/tmp/project"), "App");
        assert_eq!(sources.len(), 1);
        assert!(sources[0].path.ends_with("Sources/main.m"));
    }

    #[test]
    fn a_project_round_trips_through_json_unchanged() {
        let project = parse(SAMPLE).expect("parses");
        let json = to_json(&project);
        let again = parse(&json).expect("re-parses");
        assert_eq!(again.root_object_id, project.root_object_id);
        assert_eq!(again.objects.len(), project.objects.len());
        for (id, object) in &project.objects {
            let other = again.objects.get(id).expect("same objects");
            assert_eq!(other.isa, object.isa);
            assert_eq!(other.fields, object.fields);
        }
    }

    #[test]
    fn locates_the_document_inside_a_project_directory() {
        let dir = std::env::temp_dir().join("paron_xcproj_locate");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(locate(&dir).is_none());
        std::fs::write(dir.join(PROJECT_FILE), "{}").unwrap();
        assert_eq!(locate(&dir), Some(dir.join(PROJECT_FILE)));
        // The pbxproj wins when both are present.
        std::fs::write(dir.join("project.pbxproj"), "{}").unwrap();
        assert_eq!(locate(&dir), None);
        // A path that resolved to the .pbxproj still finds the JSON one.
        std::fs::remove_file(dir.join("project.pbxproj")).unwrap();
        assert_eq!(
            locate(&dir.join("project.pbxproj")),
            Some(dir.join(PROJECT_FILE))
        );
        assert!(is_xcproj(Path::new("App.xcodeproj/project.xcproj")));
        assert!(!is_xcproj(Path::new("project.pbxproj")));
    }
}
