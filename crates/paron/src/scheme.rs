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
    /// Whether scripts run before or after the build.
    pub has_build_scripts: bool,
    /// The configuration the run action uses, if it says.
    pub launch_configuration: Option<String>,
    /// The configuration the archive action uses, if it says.
    pub archive_configuration: Option<String>,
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
    // A commented-out `<BuildActionEntry>` is what Xcode leaves behind when a
    // target is disabled in a scheme. Reading it as a target asks for a build of
    // something the project may no longer have.
    let text = &strip_comments(text);
    let mut scheme = Scheme {
        name: name.to_string(),
        ..Scheme::default()
    };

    // The configuration of an action is an attribute on its tag.
    let configuration_of = |action: &str| {
        let Some(position) = text.find(&format!("<{action}")) else {
            return Ok(None);
        };
        let tag = &text[position..];
        let end = tag
            .find('>')
            .ok_or_else(|| format!("unterminated <{action}>"))?;
        Ok::<_, String>(attribute(&tag[..end], "buildConfiguration"))
    };
    scheme.launch_configuration = configuration_of("LaunchAction")?;
    scheme.archive_configuration = configuration_of("ArchiveAction")?;

    let build_action = text.split_once("<BuildAction").map_or("", |(_, rest)| rest);
    let build_action = build_action.split("</BuildAction>").next().unwrap_or("");
    scheme.has_build_scripts = build_action.contains("<ExecutionAction");

    // Build action entries.
    let mut rest: &str = text;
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
        let target = attribute(body, "BlueprintName");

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

/// The value of `name="..."` in an XML tag or attribute list, with entities
/// decoded: a target called `A & B` is written `A &amp; B`.
fn attribute(text: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=\"");
    let start = text.find(&needle)? + needle.len();
    let rest = &text[start..];
    let end = rest.find('"')?;
    Some(decode_entities(&rest[..end]))
}

/// Remove `<!-- ... -->`, which may hold elements that look like the real ones.
fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        match rest[start..].find("-->") {
            Some(end) => rest = &rest[start + end + 3..],
            None => return out, // an unterminated comment swallows the rest
        }
    }
    out.push_str(rest);
    out
}

fn decode_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        match tail.find(';') {
            Some(end) => {
                let entity = &tail[1..end];
                let decoded = match entity {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    other => other
                        .strip_prefix("#x")
                        .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                        .or_else(|| other.strip_prefix('#').and_then(|dec| dec.parse().ok()))
                        .and_then(char::from_u32),
                };
                match decoded {
                    Some(character) => {
                        out.push(character);
                        rest = &tail[end + 1..];
                    }
                    None => {
                        out.push('&');
                        rest = &tail[1..];
                    }
                }
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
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
    fn scripts_around_the_build_are_seen() {
        let of = |action: &str, script: &str| {
            let text = format!(
                "<Scheme><BuildAction>{action}</BuildAction>\
                 <LaunchAction buildConfiguration=\"Debug\">{script}</LaunchAction></Scheme>"
            );
            parse(&text, "All").expect("parses").has_build_scripts
        };
        let script = "<PreActions><ExecutionAction></ExecutionAction></PreActions>";
        assert!(of(script, ""));
        assert!(!of("", script));
    }

    #[test]
    fn reads_the_launch_configuration() {
        let scheme = parse(SAMPLE, "App").expect("parses");
        assert_eq!(scheme.launch_configuration.as_deref(), Some("Debug"));
    }

    #[test]
    fn a_long_target_name_that_is_not_ascii_is_read_whole() {
        // Both sides of a character boundary at every offset.
        for padding in 0..4 {
            let name = format!("{}{}", "a".repeat(padding), "é😀".repeat(100));
            let text = SAMPLE.replace(
                "BlueprintName=\"App\"",
                &format!("BlueprintName=\"{name}\""),
            );
            let scheme = parse(&text, "App").expect("parses");
            assert_eq!(scheme.build_entries[0].target, name);
        }
    }

    #[test]
    fn rejects_a_document_that_is_not_a_scheme() {
        parse("<notascheme/>", "X").unwrap_err();
    }

    #[test]
    fn finds_schemes_on_disk() {
        let root = std::env::temp_dir().join("paron_scheme_lookup");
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

#[cfg(test)]
mod coverage {
    use super::*;

    /// A scheme with the shapes Xcode writes, including the ones a string search
    /// can get wrong.
    const TRICKY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Scheme LastUpgradeVersion="2700" version="1.7">
   <!-- <BuildActionEntry buildForRunning="YES"><BuildableReference BlueprintName="Commented" /></BuildActionEntry> -->
   <BuildAction>
      <BuildActionEntries>
         <BuildActionEntry buildForRunning="YES">
            <BuildableReference BuildableIdentifier="primary" BlueprintName="A &amp; B" ReferencedContainer="container:App.xcodeproj"></BuildableReference>
         </BuildActionEntry>
         <BuildActionEntry buildForRunning="NO">
            <BuildableReference BuildableIdentifier="primary" BlueprintName="Helper" ReferencedContainer="container:App.xcodeproj"></BuildableReference>
         </BuildActionEntry>
      </BuildActionEntries>
   </BuildAction>
   <LaunchAction buildConfiguration="Debug &amp; Test"></LaunchAction>
</Scheme>
"#;

    #[test]
    fn an_entry_inside_a_comment_is_not_a_target() {
        // The reader searches for text, so a commented-out entry is the mistake it
        // is most likely to make: Xcode keeps commented entries when a target is
        // disabled, and building one that is not in the project fails the build.
        let scheme = parse(TRICKY, "App").expect("parses");
        let targets: Vec<&str> = scheme
            .build_entries
            .iter()
            .map(|entry| entry.target.as_str())
            .collect();
        assert!(
            !targets.iter().any(|target| target.contains("Commented")),
            "a commented-out entry was read as a target: {targets:?}"
        );
    }

    #[test]
    fn xml_entities_in_names_and_configurations_are_decoded() {
        let scheme = parse(TRICKY, "App").expect("parses");
        assert!(
            scheme
                .build_entries
                .iter()
                .any(|entry| entry.target == "A & B"),
            "entity not decoded: {:?}",
            scheme.build_entries
        );
        assert_eq!(scheme.launch_configuration.as_deref(), Some("Debug & Test"));
    }

    #[test]
    fn an_entry_not_built_for_running_is_marked() {
        let scheme = parse(TRICKY, "App").expect("parses");
        let helper = scheme
            .build_entries
            .iter()
            .find(|entry| entry.target == "Helper")
            .expect("Helper");
        assert!(
            !helper.build_for_running,
            "buildForRunning=\"NO\" was ignored"
        );
        let main = scheme
            .build_entries
            .iter()
            .find(|entry| entry.target == "A & B")
            .expect("main");
        assert!(main.build_for_running);
    }

    #[test]
    fn a_scheme_that_says_nothing_useful_is_refused() {
        parse("<Scheme></Scheme>", "Empty").unwrap_err();
    }

    #[test]
    fn a_scheme_is_found_by_either_directory() {
        let dir = std::env::temp_dir().join("paron_scheme_dirs");
        let _ = std::fs::remove_dir_all(&dir);
        let project = dir.join("App.xcodeproj");
        std::fs::create_dir_all(project.join("xcshareddata/xcschemes")).unwrap();
        std::fs::create_dir_all(project.join("xcuserdata/someone.xcuserdatad/xcschemes")).unwrap();
        std::fs::write(
            project.join("xcshareddata/xcschemes/Shared.xcscheme"),
            TRICKY,
        )
        .unwrap();
        std::fs::write(
            project.join("xcuserdata/someone.xcuserdatad/xcschemes/Personal.xcscheme"),
            TRICKY,
        )
        .unwrap();

        let mut found = names(&project);
        found.sort();
        assert_eq!(found, vec!["Personal".to_string(), "Shared".to_string()]);
        assert!(
            load(&project, "Shared").is_some(),
            "shared scheme not found"
        );
        assert!(
            load(&project, "Personal").is_some(),
            "personal scheme not found"
        );
    }
}
