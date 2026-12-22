//! `xcp resources`: what a target ships, and what would have to be compiled.
//!
//! A project can name resources that need a compiler `xcp` does not have, such as
//! a data model or a Core ML model. Copying those produces a bundle that installs
//! and finds nothing, so it is worth being able to ask what a target carries
//! before a build.

use std::path::{Path, PathBuf};

use crate::pbxproj::{PbxProject, Resource};

/// One resource, as the build sees it.
#[derive(Debug, Clone)]
pub struct Entry {
    pub source: String,
    /// Where it lands in the bundle.
    pub destination: String,
    /// Whether the project names a file that is not on disk.
    pub missing: bool,
    /// What would have to compile it, when nothing does.
    pub uncompiled: Option<&'static str>,
}

/// Every resource of `target_name`, sorted by destination.
pub fn entries(project: &PbxProject, base_dir: &Path, target_name: &str) -> Vec<Entry> {
    let mut entries: Vec<Entry> = project
        .resolve_resources(base_dir, target_name)
        .into_iter()
        .map(|resource| {
            let name = resource
                .source
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
            // A compiled artefact beside the source means the build ships that
            // and needs no compiler, so the report must not ask for one either.
            let uncompiled = if crate::package::compiled_counterpart(&resource.source).is_some() {
                None
            } else {
                crate::package::uncompiled_kind(name)
            };
            Entry {
                missing: uncompiled.is_none() && !shipped_source(&resource).exists(),
                destination: destination(&resource),
                source: resource.source.display().to_string(),
                uncompiled,
            }
        })
        .collect();
    entries.sort_by(|a, b| a.destination.cmp(&b.destination));
    entries
}

/// What the build reads: a compiled form beside the source, or the source.
fn shipped_source(resource: &Resource) -> PathBuf {
    crate::package::compiled_counterpart(&resource.source)
        .unwrap_or_else(|| resource.source.clone())
}

/// Where a resource lands, in the words a person would look for.
fn destination(resource: &Resource) -> String {
    let shipped = shipped_source(resource);
    let stem = shipped.file_stem().unwrap_or_default().to_string_lossy();
    match shipped.extension().and_then(|extension| extension.to_str()) {
        Some("xcassets") => "Assets.car".to_string(),
        Some("xcstrings") => format!("*.lproj/{stem}.strings"),
        _ => crate::package::bundled_path(resource).display().to_string(),
    }
}

/// Print the resources of a target, and what would stop them from shipping.
///
/// Returns 1 for a target the project does not have, and 0 otherwise.
pub fn run_cli(project: &PbxProject, base_dir: &Path, target: &str) -> i32 {
    if project.target(target).is_none() {
        let names: Vec<String> = project
            .targets()
            .iter()
            .filter_map(|target| target.string("name"))
            .collect();
        eprintln!(
            "xcp resources: target '{target}' not found (available: {})",
            names.join(", ")
        );
        return 1;
    }
    let entries = entries(project, base_dir, target);
    if entries.is_empty() {
        println!("{target} has no resources");
    }
    let settings = crate::settings::ResolvedSettings {
        target: target.to_string(),
        ..Default::default()
    };
    let left_out = crate::left_out::of_target(project, base_dir, &settings, None);
    for entry in &entries {
        let note = match entry.uncompiled {
            Some(what) => format!("  [needs {what}]"),
            None if entry.missing => "  [not on disk]".to_string(),
            None => String::new(),
        };
        println!("  {:<32} {}{note}", entry.destination, entry.source);
    }

    // A data model or a shader is usually listed with the sources.
    let sources = crate::command::uncompiled_sources(&project.resolve_sources(base_dir, target));
    for (source, what) in &sources {
        println!("  {:<32} {source}  [needs {what}]", "(from the sources)");
    }

    for message in left_out.errors.iter().chain(&left_out.warnings) {
        println!("\n{message}");
    }

    let need_compilers = sources.len()
        + entries
            .iter()
            .filter(|entry| entry.uncompiled.is_some())
            .count();
    if need_compilers > 0 {
        println!("\n{need_compilers} file(s) need a compiler that is not implemented.");
    }
    let missing = entries.iter().filter(|entry| entry.missing).count();
    if missing > 0 {
        println!("\n{missing} resource(s) are not on disk, so the build will fail.");
    }
    0
}

#[cfg(test)]
mod tests {

    #[test]
    fn interface_files_are_compiled_here() {
        // An asset catalog, a `.storyboard` and a `.xib` compile here, so none of them asks for a compiler nobody has.
        assert!(crate::package::uncompiled_kind("Assets.xcassets").is_none());
        assert!(crate::package::uncompiled_kind("Main.storyboard").is_none());
        assert!(crate::package::uncompiled_kind("View.xib").is_none());
        assert!(crate::package::uncompiled_kind("greeting.txt").is_none());
        assert!(crate::package::uncompiled_kind("en.lproj").is_none());
    }
}

#[cfg(test)]
mod coverage {
    use super::*;

    /// A project with one target whose resources phase lists the given files.
    fn project_with(resources: &[&str]) -> crate::pbxproj::PbxProject {
        let mut files = String::new();
        let mut phases = String::new();
        let mut children = String::new();
        for (index, path) in resources.iter().enumerate() {
            let name = format!("F{index}");
            let build = format!("B{index}");
            children.push_str(&format!("{name}, "));
            files.push_str(&format!(
                "{name} = {{isa = PBXFileReference; path = \"{path}\"; sourceTree = \"<group>\"; }}; \
                 {build} = {{isa = PBXBuildFile; fileRef = {name}; }}; "
            ));
            phases.push_str(&format!("{build}, "));
        }
        let text = format!(
            "{{ objects = {{ A1 = {{isa = PBXProject; mainGroup = G1; targets = (T1); }}; \
             G1 = {{isa = PBXGroup; children = ({children}); sourceTree = \"<group>\"; }}; \
             {files} P1 = {{isa = PBXResourcesBuildPhase; files = ({phases}); }}; \
             T1 = {{isa = PBXNativeTarget; name = App; buildPhases = (P1); \
                   productType = \"com.apple.product-type.application\"; }}; }}; \
             rootObject = A1; }}"
        );
        crate::pbxproj::PbxProject::parse(text.as_bytes()).expect("parse")
    }

    #[test]
    fn a_resource_that_needs_a_compiler_is_reported_as_such() {
        let dir = std::env::temp_dir().join("xcp_resources_plain");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let project = project_with(&["Main.storyboard", "notes.txt"]);
        let entries = entries(&project, &dir, "App");

        let storyboard = entries
            .iter()
            .find(|entry| entry.destination == "Main.storyboardc")
            .expect("the storyboard");
        // A storyboard compiles here now, so it asks for nothing.
        assert!(
            storyboard.uncompiled.is_none(),
            "a storyboard is compiled, so it should need nothing"
        );
        let notes = entries
            .iter()
            .find(|entry| entry.destination == "notes.txt")
            .expect("notes");
        assert!(notes.uncompiled.is_none(), "a text file needs no compiler");
    }

    #[test]
    fn a_resource_whose_compiled_form_is_present_needs_nothing() {
        // What the report says and what the build does have to agree: with a
        // `.storyboardc` beside the source, packaging ships that and no compiler
        // is needed — reporting otherwise sends the reader looking for one.
        let dir = std::env::temp_dir().join("xcp_resources_compiled");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Main.storyboardc")).unwrap();
        let project = project_with(&["Main.storyboard"]);
        let entries = entries(&project, &dir, "App");
        assert_eq!(entries.len(), 1);
        assert!(
            entries[0].uncompiled.is_none(),
            "a compiled storyboard is reported as needing a compiler"
        );
    }

    #[test]
    fn a_resource_is_reported_where_it_lands() {
        let dir = std::env::temp_dir().join("xcp_resources_destinations");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        let project = project_with(&[
            "notes.txt",
            "View.xib",
            "Localizable.xcstrings",
            "Assets.xcassets",
        ]);
        let entries = entries(&project, &dir, "App");
        let landed: Vec<(&str, bool)> = entries
            .iter()
            .map(|entry| (entry.destination.as_str(), entry.missing))
            .collect();
        assert_eq!(
            landed,
            [
                ("*.lproj/Localizable.strings", true),
                ("Assets.car", true),
                ("View.nib", true),
                ("notes.txt", false),
            ]
        );
    }
}
