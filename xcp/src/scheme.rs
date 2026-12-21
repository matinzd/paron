//! `.xcscheme` files: what `-scheme` actually means.
//!
//! A scheme is an XML document in `xcshareddata/xcschemes` (shared) or
//! `xcuserdata/<user>.xcuserdatad/xcschemes` (personal). It names the targets to
//! build, the configuration to build them in, and the configuration to launch
//! with — which is not necessarily the same one.
//!
//! Without it, `-scheme Name` can only be read as "a target called Name", which
//! happens to work for simple projects and silently does the wrong thing for
//! everything else.

use std::path::{Path, PathBuf};

/// What a scheme asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scheme {
    /// The scheme's name (its file name without `.xcscheme`).
    pub name: String,
    /// Targets the build action lists, in order, with the configuration each
    /// entry asks for.
    pub build_entries: Vec<BuildEntry>,
    /// The configuration the run action uses, if it says.
    pub launch_configuration: Option<String>,
}

/// One `<BuildActionEntry>` of a scheme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildEntry {
    /// The target's name as the entry refers to it (`BlueprintName`).
    pub target: String,
    /// Whether the entry is built for running (the ones `xcodebuild build`
    /// builds).
    pub build_for_running: bool,
    /// A configuration named on the entry itself, overriding the action's.
    pub configuration: Option<String>,
}

/// Where schemes live inside an `.xcodeproj`.
pub fn scheme_directories(project: &Path) -> Vec<PathBuf> {
    let root = if project.is_dir() {
        project.to_path_buf()
    } else {
        match project.parent() {
            Some(parent) => parent.to_path_buf(),
            None => return Vec::new(),
        }
    };
    let mut dirs = vec![root.join("xcshareddata/xcschemes")];
    if let Ok(entries) = std::fs::read_dir(root.join("xcuserdata")) {
        for entry in entries.flatten() {
            dirs.push(entry.path().join("xcschemes"));
        }
    }
    dirs
}

/// Load a scheme by name, searching shared and personal directories.
pub fn load(project: &Path, name: &str) -> Option<Scheme> {
    for directory in scheme_directories(project) {
        let candidate = directory.join(format!("{name}.xcscheme"));
        if let Ok(text) = std::fs::read_to_string(&candidate) {
            return parse(&text, name).ok();
        }
        // A scheme file whose name does not match its `LastUpgradeVersion`-era
        // file name: match on the file's own name.
        if let Ok(entries) = std::fs::read_dir(&directory) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("xcscheme") {
                    continue;
                }
                let file_name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                if file_name != name {
                    continue;
                }
                if let Ok(text) = std::fs::read_to_string(&path) {
                    return parse(&text, name).ok();
                }
            }
        }
    }
    None
}

/// Every scheme name a project offers.
pub fn names(project: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for directory in scheme_directories(project) {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("xcscheme") {
                if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
                    found.push(name.to_string());
                }
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

/// Parse a scheme document.
///
/// A small reader is enough: schemes are well-formed XML written by one tool,
/// and the parts that matter are `<BuildActionEntry>` elements with a
/// `BlueprintName`, and the `<LaunchAction>`'s `buildConfiguration`.
pub fn parse(text: &str, name: &str) -> Result<Scheme, String> {
    let mut scheme = Scheme {
        name: name.to_string(),
        ..Scheme::default()
    };

    // The launch action's configuration: the attribute on the LaunchAction tag.
    if let Some(position) = text.find("<LaunchAction") {
        let tag = &text[position..];
        let end = tag.find('>').ok_or("unterminated <LaunchAction>")?;
        if let Some(value) = attribute(&tag[..end], "buildConfiguration") {
            scheme.launch_configuration = Some(value);
        }
    }

    // Build action entries.
    let mut rest = text;
    while let Some(position) = rest.find("<BuildActionEntry") {
        let entry = &rest[position..];
        let end = entry.find('>').ok_or("unterminated <BuildActionEntry>")?;
        let tag = &entry[..end];
        let build_for_running = attribute(tag, "buildForRunning")
            .map(|value| value != "NO")
            .unwrap_or(true);
        let configuration = attribute(tag, "buildConfiguration");

        // The target is named by the entry's <BuildableReference>.
        let body_end = entry.find("</BuildActionEntry>").unwrap_or(entry.len());
        let body = &entry[end..body_end];
        let target = body
            .find("BlueprintName")
            .and_then(|at| attribute(&body[at..body.len().min(at + 400)], "BlueprintName"));

        if let Some(target) = target {
            scheme.build_entries.push(BuildEntry {
                target,
                build_for_running,
                configuration,
            });
        }
        rest = &entry[end..];
    }

    if scheme.build_entries.is_empty() && scheme.launch_configuration.is_none() {
        return Err("no build entries and no launch action".to_string());
    }
    Ok(scheme)
}

/// The value of `name="..."` in an XML tag or attribute list.
fn attribute(text: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=\"");
    let start = text.find(&needle)? + needle.len();
    let rest = &text[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Scheme LastUpgradeVersion="2700" version="1.7">
   <BuildAction parallelizeBuildables="YES" buildImplicitDependencies="YES">
      <BuildActionEntries>
         <BuildActionEntry buildForTesting="YES" buildForRunning="YES" buildForProfiling="YES" buildForArchiving="YES" buildForAnalyzing="YES">
            <BuildableReference
               BuildableIdentifier="primary"
               BlueprintIdentifier="AAAA"
               BuildableName="App.app"
               BlueprintName="App"
               ReferencedContainer="container:App.xcodeproj">
            </BuildableReference>
         </BuildActionEntry>
         <BuildActionEntry buildForTesting="YES" buildForRunning="NO" buildForProfiling="NO" buildForArchiving="YES" buildForAnalyzing="YES">
            <BuildableReference
               BuildableIdentifier="primary"
               BlueprintIdentifier="BBBB"
               BuildableName="Helper.app"
               BlueprintName="Helper"
               ReferencedContainer="container:App.xcodeproj">
            </BuildableReference>
         </BuildActionEntry>
      </BuildActionEntries>
   </BuildAction>
   <LaunchAction buildConfiguration="Debug" selectedDebuggerIdentifier="Xcode.DebuggerFoundation.Debugger.LLDB">
      <BuildableProductRunnable runnableDebuggingMode="0">
         <BuildableReference
            BuildableIdentifier="primary"
            BlueprintIdentifier="AAAA"
            BuildableName="App.app"
            BlueprintName="App"
            ReferencedContainer="container:App.xcodeproj">
         </BuildableReference>
      </BuildableProductRunnable>
   </LaunchAction>
</Scheme>
"#;

    #[test]
    fn reads_the_targets_and_their_flags() {
        let scheme = parse(SAMPLE, "App").expect("parses");
        assert_eq!(scheme.name, "App");
        assert_eq!(scheme.build_entries.len(), 2);
        assert_eq!(scheme.build_entries[0].target, "App");
        assert!(scheme.build_entries[0].build_for_running);
        assert_eq!(scheme.build_entries[1].target, "Helper");
        assert!(!scheme.build_entries[1].build_for_running);
    }

    #[test]
    fn reads_the_launch_configuration() {
        let scheme = parse(SAMPLE, "App").expect("parses");
        assert_eq!(scheme.launch_configuration.as_deref(), Some("Debug"));
    }

    #[test]
    fn rejects_a_document_that_is_not_a_scheme() {
        assert!(parse("<notascheme/>", "X").is_err());
    }

    #[test]
    fn finds_schemes_on_disk() {
        let root = std::env::temp_dir().join("xcp_scheme_lookup");
        let _ = std::fs::remove_dir_all(&root);
        let shared = root.join("xcshareddata/xcschemes");
        std::fs::create_dir_all(&shared).unwrap();
        std::fs::write(shared.join("App.xcscheme"), SAMPLE).unwrap();
        assert_eq!(names(&root), vec!["App".to_string()]);
        let scheme = load(&root, "App").expect("loads");
        assert_eq!(scheme.build_entries.len(), 2);
        assert!(load(&root, "Missing").is_none());
    }
}
