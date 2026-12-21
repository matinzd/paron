//! `xcp resources`: what a target ships, and what would have to be compiled.
//!
//! A project can name resources that need a compiler `xcp` does not have — a
//! `.xib`, a data model, a Core ML model. Copying those produces a bundle that installs
//! and finds nothing, so it is worth being able to ask what a target carries
//! before a build.

use std::path::Path;

/// One resource, as the build sees it.
#[derive(Debug, Clone)]
pub struct Entry {
    pub source: String,
    /// Where it lands in the bundle.
    pub destination: String,
    /// What would have to compile it, when nothing does.
    pub uncompiled: Option<&'static str>,
}

/// Every resource of `target_name`, sorted by destination.
pub fn entries(
    project: &crate::pbxproj::PbxProject,
    base_dir: &Path,
    target_name: &str,
) -> Vec<Entry> {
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
                source: resource.source.display().to_string(),
                destination: resource
                    .destination
                    .clone()
                    .unwrap_or_else(|| name.to_string()),
                uncompiled,
            }
        })
        .collect();
    entries.sort_by(|a, b| a.destination.cmp(&b.destination));
    entries
}

/// Print the resources of a target, and whether any would be shipped uncompiled.
pub fn run_cli(project: &crate::pbxproj::PbxProject, base_dir: &Path, target: &str) -> i32 {
    let entries = entries(project, base_dir, target);
    if entries.is_empty() {
        println!("{target} has no resources");
        return 0;
    }
    let mut need_compilers = 0;
    for entry in &entries {
        match entry.uncompiled {
            Some(what) => {
                need_compilers += 1;
                println!(
                    "  {:<32} {}  [needs {what}]",
                    entry.destination, entry.source
                );
            }
            None => println!("  {:<32} {}", entry.destination, entry.source),
        }
    }
    if need_compilers > 0 {
        println!("\n{need_compilers} resource(s) need a compiler that is not implemented.");
    }
    0
}

#[cfg(test)]
mod tests {

    #[test]
    fn an_interface_file_needs_a_compiler() {
        // An asset catalog does not — its images ship as loose files — and a
        // `.storyboard` does not either, since `xcp` compiles it. A `.xib` still
        // does.
        assert!(crate::package::uncompiled_kind("Assets.xcassets").is_none());
        assert!(crate::package::uncompiled_kind("Main.storyboard").is_none());
        assert!(crate::package::uncompiled_kind("View.xib").is_some());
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
            .find(|entry| entry.destination == "Main.storyboard")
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
}
