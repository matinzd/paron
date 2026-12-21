//! `xcp resources`: what a target ships, and what would have to be compiled.
//!
//! A project can name resources that need a compiler of their own — asset
//! catalogs and interface files. Copying those produces a bundle that installs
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
            Entry {
                source: resource.source.display().to_string(),
                destination: resource
                    .destination
                    .clone()
                    .unwrap_or_else(|| name.to_string()),
                uncompiled: crate::package::uncompiled_kind(name),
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
    fn a_storyboard_needs_a_compiler() {
        // An asset catalog does not: its images ship as loose files, which
        // `imageNamed:` also looks for.
        assert!(crate::package::uncompiled_kind("Assets.xcassets").is_none());
        assert!(crate::package::uncompiled_kind("Main.storyboard").is_some());
        assert!(crate::package::uncompiled_kind("View.xib").is_some());
        assert!(crate::package::uncompiled_kind("greeting.txt").is_none());
        assert!(crate::package::uncompiled_kind("en.lproj").is_none());
    }
}
