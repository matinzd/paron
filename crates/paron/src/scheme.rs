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

use crate::formats::xml::{self, Element};
use crate::pbxproj::{PbxObject, PbxProject};

/// What a scheme asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scheme {
    /// The scheme's name (its file name without `.xcscheme`).
    pub name: String,
    /// The targets of the build action, in order, with the configuration each entry asks for.
    /// After them, what the launch and profile actions run.
    pub build_entries: Vec<BuildEntry>,
    /// What runs before and after the build, or why this cannot be read.
    pub build_scripts: Option<Result<Scripts, String>>,
    /// The same for an archive.
    pub archive_scripts: Option<Result<Scripts, String>>,
    /// The configuration the run action uses, if it says.
    pub launch_configuration: Option<String>,
    /// The configuration the archive action uses, if it says.
    pub archive_configuration: Option<String>,
}

/// What runs before and after an action.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scripts {
    pub before: Vec<Script>,
    pub after: Vec<Script>,
    /// Whether the ones after the action also run when it fails.
    pub run_after_failure: bool,
}

/// One script of a scheme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Script {
    pub title: String,
    pub text: String,
    /// The program that reads it.
    pub shell: String,
    /// The target whose settings are in its environment.
    pub settings_from: Option<ScriptTarget>,
    /// Whether this is a script, and not an email.
    pub is_script: bool,
}

/// A target that a script names. All is empty when Xcode would not find it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScriptTarget {
    /// As in [`BuildEntry`].
    pub project: String,
    pub target: TargetReference,
}

/// How a scheme names a target. Xcode 27.1 and later can leave out the name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TargetReference {
    /// The object of the target in the project (`BlueprintIdentifier`).
    pub identifier: Option<String>,
    /// `BlueprintName`. It can be an old one.
    pub name: Option<String>,
}

impl TargetReference {
    fn new(identifier: Option<String>, name: Option<String>) -> Option<Self> {
        (identifier.is_some() || name.is_some()).then_some(Self { identifier, name })
    }

    /// The target in its project. As in Xcode, the identifier is stronger than the name.
    pub fn find<'a>(&self, project: &'a PbxProject) -> Option<&'a PbxObject> {
        // Also the ones of another build system, which `targets()` leaves out.
        let listed = project.project()?.ids("targets");
        let targets: Vec<_> = listed.iter().filter_map(|it| project.object(it)).collect();
        let has_identifier = |it: &&&PbxObject| Some(&it.id) == self.identifier.as_ref();
        let has_name = |it: &&&PbxObject| self.name.is_some() && it.string("name") == self.name;
        let named = || targets.iter().find(has_name);
        targets.iter().find(has_identifier).or_else(named).copied()
    }

    fn is_same(&self, other: &Self) -> bool {
        match (&self.identifier, &other.identifier) {
            (Some(one), Some(other)) => one == other,
            _ => self.name == other.name,
        }
    }
}

/// One `<BuildActionEntry>` of a scheme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildEntry {
    pub target: TargetReference,
    /// The project that has the target, from the folder of the project or workspace of the
    /// scheme.
    pub project: Option<String>,
    /// Whether the entry is built for running (the ones `xcodebuild build`
    /// builds).
    pub build_for_running: bool,
    /// Whether the entry is built for an archive.
    pub build_for_archiving: bool,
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
            if path.extension().and_then(|e| e.to_str()) == Some("xcscheme")
                && let Some(name) = path.file_stem().and_then(|s| s.to_str())
            {
                found.push(name.to_string());
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

/// The names that `-scheme` takes for a project.
///
/// Xcode makes a scheme for each target that no file of a scheme builds, except for tests of
/// something else and for the extension that is the code of a watch app.
pub fn names_with_targets(folder: &Path, project: &PbxProject) -> Vec<String> {
    let mut names = names(folder);
    let schemes = names.iter().filter_map(|it| load(folder, it));
    // A scheme can also build a target of another project, with the same name.
    let file = |it: &&Path| it.extension().is_some_and(|it| it == "xcodeproj");
    let own = folder.ancestors().find(file).unwrap_or(folder);
    let is_own = |entry: &BuildEntry| {
        let project = entry.project.as_deref();
        project.is_none_or(|it| own.with_file_name(it) == own)
    };
    let built: Vec<String> = schemes
        .flat_map(|it| it.build_entries)
        .filter(is_own)
        .filter_map(|it| it.target.find(project)?.string("name"))
        .collect();
    let is = |target: &PbxObject, kinds: &[&str]| {
        let kind = target.string("productType").unwrap_or_default();
        kinds.iter().any(|it| kind.ends_with(it))
    };
    let is_test = |it: &&PbxObject| is(it, &[".bundle.unit-test", ".bundle.ui-testing"]);
    let mut targets = project.targets();
    if !targets.iter().all(is_test) {
        targets.retain(|it| !is_test(it));
    }
    targets.retain(|it| !is(it, &[".watchkit2-extension"]));
    let made = targets.iter().filter_map(|it| it.string("name"));
    names.extend(made.filter(|it| !built.contains(it)));
    sort(&mut names);
    names
}

/// In the order of Xcode.
pub fn sort(names: &mut Vec<String>) {
    names.sort_by_key(|it| (it.to_lowercase(), it.clone()));
    names.dedup();
}

/// Parse a scheme document.
///
/// A small reader is enough: schemes are well-formed XML written by one tool,
/// and the parts that matter are `<BuildActionEntry>` elements with a
/// target, and the `<LaunchAction>`'s `buildConfiguration`.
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

    let has_scripts = |action: &str| {
        let action_text = text.split_once(&format!("<{action}"));
        let action_text =
            action_text.and_then(|(_, rest)| rest.split(&format!("</{action}>")).next());
        action_text.is_some_and(|it| it.contains("<ExecutionAction"))
    };
    let scripts = |name: &str| {
        has_scripts(name).then(|| {
            let root = xml::parse(text)?;
            let action = root.child(name);
            action.map(scripts_of).ok_or(format!("no <{name}>"))
        })
    };
    scheme.build_scripts = scripts("BuildAction");
    scheme.archive_scripts = scripts("ArchiveAction");

    // Build action entries.
    let mut rest: &str = text;
    while let Some(position) = rest.find("<BuildActionEntry") {
        let entry = &rest[position..];
        let end = entry.find('>').ok_or("unterminated <BuildActionEntry>")?;
        let tag = &entry[..end];
        let is_built_for = |action| attribute(tag, action).is_none_or(|value| value != "NO");
        let configuration = attribute(tag, "buildConfiguration");

        // The target is named by the entry's <BuildableReference>.
        let body_end = entry.find("</BuildActionEntry>").unwrap_or(entry.len());
        let body = &entry[end..body_end];
        let target = TargetReference::new(
            attribute(body, "BlueprintIdentifier"),
            attribute(body, "BlueprintName"),
        );

        if let Some(target) = target {
            scheme.build_entries.push(BuildEntry {
                target,
                project: attribute(body, "ReferencedContainer")
                    .and_then(|it| it.strip_prefix("container:").map(str::to_string)),
                build_for_running: is_built_for("buildForRunning"),
                build_for_archiving: is_built_for("buildForArchiving"),
                configuration,
            });
        }
        rest = &entry[end..];
    }

    // Xcode also builds what the scheme runs. `build` always builds the app of the launch
    // action. The entry of an app decides if it is in an archive, and one without an entry is.
    let root = xml::parse(text).ok();
    for (action, is_launch) in [("LaunchAction", true), ("ProfileAction", false)] {
        let Some(app) = root.as_ref().and_then(|it| what_runs(it.child(action)?)) else {
            continue;
        };
        let is_app =
            |it: &&mut BuildEntry| it.target.is_same(&app.target) && it.project == app.project;
        match scheme.build_entries.iter_mut().find(is_app) {
            Some(entry) => entry.build_for_running |= is_launch,
            None => scheme.build_entries.push(BuildEntry {
                build_for_running: is_launch,
                ..app
            }),
        }
    }

    if scheme.build_entries.is_empty() && scheme.launch_configuration.is_none() {
        return Err("no build entries and no launch action".to_string());
    }
    Ok(scheme)
}

/// The app that a launch or profile action runs, on this device or from one that is near it.
fn what_runs(action: &Element) -> Option<BuildEntry> {
    let kinds = ["BuildableProductRunnable", "RemoteRunnable"];
    let runnable = kinds.iter().find_map(|it| action.child(it))?;
    let reference = runnable.child("BuildableReference")?;
    let text = |name| reference.attribute(name).map(str::to_string);
    let project = reference.attribute("ReferencedContainer");
    Some(BuildEntry {
        target: TargetReference::new(text("BlueprintIdentifier"), text("BlueprintName"))?,
        project: project.and_then(|it| it.strip_prefix("container:").map(str::to_string)),
        build_for_running: true,
        build_for_archiving: true,
        configuration: None,
    })
}

/// The kind of an action that is a script.
const SHELL_SCRIPT: &str =
    "Xcode.IDEStandardExecutionActionsCore.ExecutionActionType.ShellScriptAction";

fn scripts_of(action: &Element) -> Scripts {
    let scripts = |list| {
        let list = action.child(list).into_iter();
        let actions = list.flat_map(|it| it.children_named("ExecutionAction"));
        actions.map(script_of).collect()
    };
    Scripts {
        before: scripts("PreActions"),
        after: scripts("PostActions"),
        run_after_failure: action.attribute("runPostActionsOnFailure") == Some("YES"),
    }
}

fn script_of(action: &Element) -> Script {
    let content = action.child("ActionContent");
    let text = |name| Some(content?.attribute(name)?.to_string());
    let target = content.and_then(|it| it.child("EnvironmentBuildable"));
    Script {
        title: text("title").unwrap_or_default(),
        text: text("scriptText").unwrap_or_default(),
        shell: text("shellToInvoke").unwrap_or_else(|| "/bin/sh".to_string()),
        settings_from: target.map(|it| target_of(it).unwrap_or_default()),
        is_script: action.attribute("ActionType") == Some(SHELL_SCRIPT),
    }
}

fn target_of(element: &Element) -> Option<ScriptTarget> {
    let mut references = element.children_named("BuildableReference");
    let is_primary = |it: &&Element| it.attribute("BuildableIdentifier") == Some("primary");
    let reference = references.find(is_primary)?;
    let project = reference.attribute("ReferencedContainer")?;
    let text = |name| reference.attribute(name).map(str::to_string);
    Some(ScriptTarget {
        project: project.strip_prefix("container:")?.to_string(),
        target: TargetReference::new(text("BlueprintIdentifier"), text("BlueprintName"))?,
    })
}

/// The value of `name = "..."` in an XML tag or attribute list, with entities
/// decoded: a target called `A & B` is written `A &amp; B`. Xcode writes the
/// spaces around the `=`, and other tools leave them out.
fn attribute(text: &str, name: &str) -> Option<String> {
    let value = |(start, _)| {
        let before: &str = &text[..start];
        if !before.is_empty() && !before.ends_with(char::is_whitespace) {
            return None;
        }
        let rest = text[start + name.len()..].trim_start();
        let rest = rest.strip_prefix('=')?.trim_start().strip_prefix('"')?;
        Some(decode_entities(&rest[..rest.find('"')?]))
    };
    text.match_indices(name).find_map(value)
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
        assert_eq!(scheme.build_entries[0].target.name.as_deref(), Some("App"));
        assert!(scheme.build_entries[0].build_for_running);
        let project = scheme.build_entries[0].project.as_deref();
        assert_eq!(project, Some("App.xcodeproj"));
        assert_eq!(
            scheme.build_entries[1].target.name.as_deref(),
            Some("Helper")
        );
        assert!(!scheme.build_entries[1].build_for_running);
        assert!(scheme.build_entries[1].build_for_archiving);
        let text = SAMPLE.replacen("buildForArchiving=\"YES\"", "buildForArchiving=\"NO\"", 1);
        let scheme = parse(&text, "App").unwrap();
        assert!(!scheme.build_entries[0].build_for_archiving);
    }

    #[test]
    fn the_spaces_of_xcode_change_nothing() {
        let text = SAMPLE.replace('=', " = ");
        let spaced = parse(&text, "App").unwrap();
        assert_eq!(spaced, parse(SAMPLE, "App").unwrap());
        assert_eq!(
            attribute("aName = \"1\" Name = \"2\"", "Name").unwrap(),
            "2"
        );
    }

    #[test]
    fn the_scripts_of_the_build_are_read() {
        let action = |kind: &str, content: &str| {
            let kind = format!("Xcode.IDEStandardExecutionActionsCore.ExecutionActionType.{kind}");
            format!("<ExecutionAction ActionType = \"{kind}\">{content}</ExecutionAction>")
        };
        let from = |identifier: &str| {
            format!(
                "<EnvironmentBuildable><BuildableReference BuildableIdentifier = \"{identifier}\" \
                 BlueprintName = \"App\" ReferencedContainer = \"container:App.xcodeproj\"/>\
                 </EnvironmentBuildable></ActionContent>"
            )
        };
        let one = "<ActionContent title = \"One\" scriptText = \"a &amp;&amp; b&#10;c\nd\">";
        let one = action("ShellScriptAction", &format!("{one}{}", from("primary")));
        let two = "<ActionContent title = \"Two\" shellToInvoke = \"/bin/zsh\">";
        let two = action("ShellScriptAction", &format!("{two}{}", from("other")));
        let email = action("SendEmailAction", "<ActionContent title = \"Tell all\"/>");
        let scheme = |build: &str, archive: &str| {
            let text = format!(
                "<Scheme><BuildAction runPostActionsOnFailure = \"YES\">{build}</BuildAction>\
                 <LaunchAction buildConfiguration = \"Debug\"><PreActions>{one}</PreActions>\
                 </LaunchAction><ArchiveAction>{archive}</ArchiveAction></Scheme>"
            );
            parse(&text, "All").expect("parses")
        };
        let before = format!("<PreActions>{one}</PreActions>");
        let after = format!("<PostActions>{two}{email}</PostActions>");
        let found = scheme(&format!("{before}{after}"), "");
        assert_eq!(found.archive_scripts, None);
        let script = |title: &str, settings_from| Script {
            title: title.to_string(),
            text: String::new(),
            shell: "/bin/sh".to_string(),
            settings_from,
            is_script: true,
        };
        let app = ScriptTarget {
            project: "App.xcodeproj".to_string(),
            target: TargetReference {
                identifier: None,
                name: Some("App".to_string()),
            },
        };
        let expected = Scripts {
            before: vec![Script {
                // A line break that has no number is a space in XML, and in Xcode.
                text: "a && b\nc d".to_string(),
                ..script("One", Some(app))
            }],
            after: vec![
                Script {
                    shell: "/bin/zsh".to_string(),
                    // Xcode finds only a primary reference.
                    ..script("Two", Some(ScriptTarget::default()))
                },
                Script {
                    is_script: false,
                    ..script("Tell all", None)
                },
            ],
            run_after_failure: true,
        };
        let before_only = expected.before.clone();
        assert_eq!(found.build_scripts, Some(Ok(expected)));

        let found = scheme("", &before);
        assert_eq!(found.build_scripts, None);
        let expected = Scripts {
            before: before_only,
            ..Scripts::default()
        };
        assert_eq!(found.archive_scripts, Some(Ok(expected)));
        let damaged = scheme("<PreActions><ExecutionAction></PreActions>", "");
        assert!(matches!(damaged.build_scripts, Some(Err(_))));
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
            assert_eq!(scheme.build_entries[0].target.name, Some(name));
        }
    }

    #[test]
    fn rejects_a_document_that_is_not_a_scheme() {
        parse("<notascheme/>", "X").unwrap_err();
    }

    #[test]
    fn a_project_without_schemes_has_one_for_each_target() {
        let names = |targets: &[(&str, &str)]| {
            let target = |(name, kind): &(&str, &str)| match *kind {
                "" => format!("{name} = {{ isa = PBXAggregateTarget; name = {name}; }};"),
                kind => format!(
                    "{name} = {{ isa = PBXNativeTarget; name = {name}; \
                     productType = \"com.apple.product-type.{kind}\"; }};"
                ),
            };
            let listed: Vec<&str> = targets.iter().map(|(name, _)| *name).collect();
            let listed = listed.join(", ");
            let targets: String = targets.iter().map(target).collect();
            let text = format!(
                "// !$*UTF8*$!\n{{ objects = {{ P = {{ isa = PBXProject; \
                 targets = ({listed}); }}; {targets} }}; rootObject = P; }}"
            );
            let project = PbxProject::parse(text.as_bytes()).unwrap();
            names_with_targets(Path::new("/nowhere/App.xcodeproj"), &project)
        };
        let tests = ("Specs", "bundle.unit-test");
        let screens = ("Screens", "bundle.ui-testing");
        assert_eq!(
            names(&[("Kit", "framework"), tests, ("App", "application")]),
            ["App", "Kit"]
        );
        assert_eq!(names(&[tests, screens]), ["Screens", "Specs"]);
        assert_eq!(names(&[("All", ""), tests]), ["All"]);
        let clock = ("Clock", "watchkit2-extension");
        assert_eq!(
            names(&[clock, ("iPad", "tool"), ("Jam", "tool")]),
            ["iPad", "Jam"]
        );
    }

    /// Xcode 27.2 lists the same schemes for such a project.
    #[test]
    fn a_target_of_another_project_does_not_take_the_place_of_an_own_one() {
        let folder = std::env::temp_dir().join(format!("paron_own_{}", std::process::id()));
        let folder = folder.join("App.xcodeproj");
        let shared = folder.join("xcshareddata/xcschemes");
        std::fs::create_dir_all(&shared).unwrap();
        let text = "{ objects = { P = {isa = PBXProject; targets = (T); }; T = {isa = PBXNativeTarget; \
                    name = Helper; productType = \"com.apple.product-type.framework\"; }; }; \
                    rootObject = P; }";
        let project = PbxProject::parse(text.as_bytes()).unwrap();
        for (container, expected) in [
            ("App.xcodeproj", &["Other"][..]),
            ("Lib.xcodeproj", &["Helper", "Other"]),
        ] {
            let text = SAMPLE.replace("container:App.xcodeproj", &format!("container:{container}"));
            std::fs::write(shared.join("Other.xcscheme"), text).unwrap();
            for path in [&folder, &folder.join("project.pbxproj")] {
                assert_eq!(names_with_targets(path, &project), expected);
            }
        }
        // The identifier is of the target, and the name is an old one or is not there.
        for (reference, expected) in [
            ("BlueprintIdentifier = \"T\"", &["Other"][..]),
            (
                "BlueprintIdentifier = \"T\" BlueprintName = \"Before\"",
                &["Other"],
            ),
            ("BlueprintIdentifier = \"Gone\"", &["Helper", "Other"]),
        ] {
            let text = format!(
                "<Scheme><BuildActionEntry><BuildableReference {reference} \
                 ReferencedContainer = \"container:App.xcodeproj\"/></BuildActionEntry></Scheme>"
            );
            std::fs::write(shared.join("Other.xcscheme"), text).unwrap();
            assert_eq!(names_with_targets(&folder, &project), expected);
        }
        std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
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
            .filter_map(|entry| entry.target.name.as_deref())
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
                .any(|entry| entry.target.name.as_deref() == Some("A & B")),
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
            .find(|entry| entry.target.name.as_deref() == Some("Helper"))
            .expect("Helper");
        assert!(
            !helper.build_for_running,
            "buildForRunning=\"NO\" was ignored"
        );
        let main = scheme
            .build_entries
            .iter()
            .find(|entry| entry.target.name.as_deref() == Some("A & B"))
            .expect("main");
        assert!(main.build_for_running);
    }

    #[test]
    fn what_a_scheme_runs_is_built_too() {
        // What Xcode 27.2 builds for these schemes.
        let reference = |name: &str| {
            format!(
                "<BuildableReference BlueprintName=\"{name}\" \
                 ReferencedContainer=\"container:App.xcodeproj\"/>"
            )
        };
        let runs = |action: &str, element: &str, name: &str| {
            let reference = reference(name);
            format!(
                "<{action} buildConfiguration=\"Debug\"><{element}>{reference}</{element}></{action}>"
            )
        };
        let launch = runs("LaunchAction", "BuildableProductRunnable", "App");
        let profile = runs("ProfileAction", "BuildableProductRunnable", "Other");
        let entry = |name: &str, flags: &str| {
            let reference = reference(name);
            format!("<BuildActionEntry {flags}>{reference}</BuildActionEntry>")
        };
        let not_running = entry("App", "buildForRunning=\"NO\"");
        let not_archived = entry("App", "buildForArchiving=\"NO\"");
        let other = entry("Other", "");
        let remote = runs("LaunchAction", "RemoteRunnable", "App");
        let settings_only = runs("LaunchAction", "MacroExpansion", "App");
        let cases: [(String, &[&str], &[&str]); 8] = [
            (launch.clone(), &["App"], &["App"]),
            (format!("{launch}{profile}"), &["App"], &["App", "Other"]),
            (
                format!("{other}{launch}"),
                &["Other", "App"],
                &["Other", "App"],
            ),
            (not_running.clone(), &[], &["App"]),
            (format!("{not_running}{launch}"), &["App"], &["App"]),
            (format!("{not_archived}{launch}"), &["App"], &[]),
            (remote, &["App"], &["App"]),
            (settings_only, &[], &[]),
        ];
        for (text, build, archive) in cases {
            let scheme = parse(&format!("<Scheme>{text}</Scheme>"), "App").expect("parses");
            let names = |wanted: fn(&BuildEntry) -> bool| {
                let entries = scheme.build_entries.iter().filter(|it| wanted(it));
                let names = entries.map(|it| it.target.name.as_deref().unwrap_or_default());
                names.collect::<Vec<_>>()
            };
            assert_eq!(names(|it| it.build_for_running), build, "build of {text}");
            assert_eq!(
                names(|it| it.build_for_archiving),
                archive,
                "archive of {text}"
            );
        }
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
