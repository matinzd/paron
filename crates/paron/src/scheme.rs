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

use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

use crate::formats::plist::{Plist, Scalar, parse_any};
use crate::formats::xml::{self, Element};
use crate::pbxproj::{PbxObject, PbxProject};

/// What a scheme asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scheme {
    /// The scheme's name (its file name without `.xcscheme`).
    pub name: String,
    /// Targets the build action lists, in order, with the configuration each
    /// entry asks for.
    pub build_entries: Vec<BuildEntry>,
    /// The target that the run action starts. It is built too, also without an entry.
    pub launched: Option<Buildable>,
    /// The target that the profile action starts.
    pub profiled: Option<Buildable>,
    pub build_scripts: Scripts,
    pub archive_scripts: Scripts,
    /// Whether the scripts after the build also run after one that failed.
    pub runs_scripts_after_failure: bool,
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
    /// The titles of what is not a script, such as an email.
    pub others: Vec<String>,
}

/// One script of a scheme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Script {
    pub title: String,
    pub text: String,
    /// The program that reads it, with its arguments. When this is empty, it is `/bin/sh`.
    pub shell: String,
    /// The target whose settings are in its environment.
    pub settings_from: Option<Buildable>,
}

/// A target that a scheme names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buildable {
    pub target: Option<String>,
    /// The target's ID in its project. It is still right when the target has a new name.
    pub identifier: Option<String>,
    /// The project that has the target, from the folder of the project or workspace of the
    /// scheme.
    pub project: Option<String>,
}

impl Buildable {
    /// The name that the target has in its project now.
    pub fn target_in(&self, project: &PbxProject) -> Option<String> {
        let targets = project.targets_of_all_kinds();
        let named = |it: &&&PbxObject| self.target.is_some() && it.string("name") == self.target;
        let target = targets
            .iter()
            .find(|it| Some(&it.id) == self.identifier.as_ref())
            .or_else(|| targets.iter().find(named));
        target?.string("name")
    }

    /// What the scheme calls the target, for a message.
    pub fn written_name(&self) -> &str {
        let name = self.target.as_ref().or(self.identifier.as_ref());
        name.map_or("", String::as_str)
    }
}

/// One `<BuildActionEntry>` of a scheme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildEntry {
    pub buildable: Buildable,
    /// Whether the entry is built for running (the ones `xcodebuild build`
    /// builds).
    pub build_for_running: bool,
    /// Whether the entry is built for an archive.
    pub build_for_archiving: bool,
    /// Whether any action builds the entry.
    pub is_built: bool,
    /// A configuration named on the entry itself, overriding the action's.
    pub configuration: Option<String>,
}

/// Where schemes live inside an `.xcodeproj`.
///
/// These are the shared folder, the one of this user, and those of other users. Xcode does not read
/// the last ones. The name of a user on Linux can be another one than on the Mac that made the
/// scheme.
pub fn scheme_directories(project: &Path) -> Vec<PathBuf> {
    let root = if project.is_dir() {
        project.to_path_buf()
    } else {
        match project.parent() {
            Some(parent) => parent.to_path_buf(),
            None => return Vec::new(),
        }
    };
    let shared = root.join("xcshareddata/xcschemes");
    let entries = std::fs::read_dir(root.join("xcuserdata"));
    let entries = entries.into_iter().flatten().flatten();
    let mut all: Vec<_> = entries.map(|it| it.path().join("xcschemes")).collect();
    all.push(shared);
    all.sort_by_key(|it| owner_of(it));
    all
}

/// Whose schemes a folder has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Owner {
    Shared,
    User,
    OtherUser,
}

fn owner_of(schemes: &Path) -> Owner {
    let user = std::env::var("USER").unwrap_or_default();
    let folder = schemes.parent().and_then(Path::file_name);
    let folder = folder.unwrap_or_default();
    if folder == "xcshareddata" {
        Owner::Shared
    } else if *folder == *format!("{user}.xcuserdatad") {
        Owner::User
    } else {
        Owner::OtherUser
    }
}

/// Load a scheme by name.
///
/// When this user has one and there is a shared one too, Xcode takes the one that is first in the
/// list of this user. When this one is damaged, that is an error of the kind
/// [`ErrorKind::InvalidData`]. When only one of the two can be read, it is that one. A scheme of
/// another user is for a user who has none.
pub fn load(project: &Path, name: &str) -> Result<Option<Scheme>, Error> {
    let directories = scheme_directories(project);
    let failed = |path: &Path, kind: ErrorKind, error: String| {
        Error::new(kind, format!("cannot read {}: {error}", path.display()))
    };
    let mut files = Vec::new();
    let mut unreadable = None;
    for directory in &directories {
        let path = directory.join(format!("{name}.xcscheme"));
        let owner = owner_of(directory);
        match std::fs::read(&path) {
            Ok(text) => files.push((owner, path, text)),
            Err(error) if error.kind() == ErrorKind::NotFound || owner == Owner::OtherUser => {}
            Err(error) => unreadable = Some(failed(&path, error.kind(), error.to_string())),
        }
    }
    let user = directories
        .iter()
        .find(|it| owner_of(it) == Owner::User)
        .and_then(|it| std::fs::read(it.join("xcschememanagement.plist")).ok())
        .and_then(|it| parse_any(&it).ok());
    files.sort_by_key(|(owner, ..)| {
        let place = user.as_ref().and_then(|it| place_in(it, name, *owner));
        // Xcode takes this place for a scheme without one.
        let place = place.unwrap_or(i32::MAX as u64);
        (*owner == Owner::OtherUser, place)
    });
    if unreadable.is_some() {
        files.retain(|(owner, ..)| *owner != Owner::OtherUser);
    }
    for (owner, path, text) in files {
        let text = std::str::from_utf8(&text).map_err(|error| error.to_string());
        match text.and_then(|it| parse(it, name)) {
            Ok(scheme) => return Ok(Some(scheme)),
            Err(_) if owner == Owner::OtherUser => {}
            Err(error) => return Err(failed(&path, ErrorKind::InvalidData, error)),
        }
    }
    unreadable.map_or(Ok(None), Err)
}

/// The place of a scheme in the list of a user, `xcschememanagement.plist`.
fn place_in(list: &Plist, name: &str, owner: Owner) -> Option<u64> {
    let key = match owner {
        Owner::User => format!("{name}.xcscheme"),
        Owner::Shared => format!("{name}.xcscheme_^#shared#^_"),
        Owner::OtherUser => return None,
    };
    let get = |of: &Plist, key: &str| match of {
        Plist::Dict(entries) => entries.get(key).cloned(),
        _ => None,
    };
    let place = match get(&get(&get(list, "SchemeUserState")?, &key)?, "orderHint")? {
        Plist::Bool(is_second) => i128::from(is_second),
        Plist::Scalar(Scalar::Integer, place) => place.parse().ok()?,
        Plist::Scalar(Scalar::Real, place) => match place.parse::<f64>().ok()? {
            // To Xcode, each one with a fraction is -1.
            place if place < 0.0 && place.is_finite() && place.fract() != 0.0 => -1,
            place => place as i128,
        },
        _ => return None,
    };
    // A negative one is after all others, because Xcode reads it as a number without a sign.
    Some(place as u64)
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
/// Xcode makes a scheme for each app that no file of a scheme starts, and for each other target
/// that none builds or starts. Those for tests of something else and for the extension that is the
/// code of a watch app are left out.
pub fn names_with_targets(folder: &Path, project: &PbxProject) -> Vec<String> {
    let mut names = names(folder);
    let schemes = names.iter().filter_map(|it| load(folder, it).ok()?);
    // A scheme can also build a target of another project, with the same name.
    let file = |it: &&Path| it.extension().is_some_and(|it| it == "xcodeproj");
    let own = folder.ancestors().find(file).unwrap_or(folder);
    let is_own = |buildable: &Buildable| {
        let project = buildable.project.as_deref();
        project.is_none_or(|it| own.with_file_name(it) == own)
    };
    let own_name = |it: Buildable| Some(it).filter(is_own)?.target_in(project);
    let (mut built, mut started) = (Vec::new(), Vec::new());
    for scheme in schemes {
        let entries = scheme.build_entries.into_iter().filter(|it| it.is_built);
        built.extend(entries.filter_map(|it| own_name(it.buildable)));
        let both = scheme.launched.into_iter().chain(scheme.profiled);
        started.extend(both.filter_map(own_name));
    }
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
    targets.retain(|it| {
        let has = |names: &[String]| it.string("name").is_some_and(|it| names.contains(&it));
        let is_program = is(it, &[".application", ".on-demand-install-capable", ".tool"]);
        !has(&started) && (is_program || !has(&built))
    });
    names.extend(targets.iter().filter_map(|it| it.string("name")));
    sort(&mut names);
    names
}

/// In the order of Xcode.
pub fn sort(names: &mut Vec<String>) {
    names.sort_by_key(|it| (it.to_lowercase(), it.clone()));
    names.dedup();
}

/// Parse a scheme document.
pub fn parse(text: &str, name: &str) -> Result<Scheme, String> {
    let root = xml::parse(text)?;
    if root.name != "Scheme" {
        return Err(format!("<{}> is not a scheme", root.name));
    }
    let attribute = |action: &str, name: &str| {
        let value = root.child(action)?.attribute(name)?;
        Some(value.to_string())
    };
    let scripts = |action| root.child(action).map(scripts_of).unwrap_or_default();
    let build = root.child("BuildAction");
    let entries = build.and_then(|it| it.child("BuildActionEntries"));
    let entries = entries.into_iter();
    Ok(Scheme {
        name: name.to_string(),
        build_entries: entries
            .flat_map(|it| it.children_named("BuildActionEntry"))
            .filter_map(entry_of)
            .collect(),
        launched: root.child("LaunchAction").and_then(started_by),
        profiled: root.child("ProfileAction").and_then(started_by),
        build_scripts: scripts("BuildAction"),
        archive_scripts: scripts("ArchiveAction"),
        runs_scripts_after_failure: attribute("BuildAction", "runPostActionsOnFailure").as_deref()
            == Some("YES"),
        launch_configuration: attribute("LaunchAction", "buildConfiguration"),
        archive_configuration: attribute("ArchiveAction", "buildConfiguration"),
    })
}

fn entry_of(entry: &Element) -> Option<BuildEntry> {
    let is_built_for = |action| entry.attribute(action) != Some("NO");
    let actions = [
        "buildForRunning",
        "buildForTesting",
        "buildForProfiling",
        "buildForArchiving",
        "buildForAnalyzing",
    ];
    Some(BuildEntry {
        buildable: buildable_in(entry)?,
        build_for_running: is_built_for("buildForRunning"),
        build_for_archiving: is_built_for("buildForArchiving"),
        is_built: actions.into_iter().any(is_built_for),
        configuration: entry.attribute("buildConfiguration").map(str::to_string),
    })
}

/// The target that an action starts. As in Xcode, the last runnable counts. It can also be one
/// without a target, such as a `<PathRunnable>`.
fn started_by(action: &Element) -> Option<Buildable> {
    let mut children = action.children.iter();
    let runnable = children.rfind(|it| it.name.ends_with("Runnable"))?;
    let is_target = ["BuildableProductRunnable", "RemoteRunnable"].contains(&&*runnable.name);
    buildable_in(runnable).filter(|_| is_target)
}

/// The target that the `<BuildableReference>` in an element names. Xcode uses only one that is
/// `primary`, and writes no other.
fn buildable_in(element: &Element) -> Option<Buildable> {
    let reference = element.child("BuildableReference")?;
    if reference.attribute("BuildableIdentifier") != Some("primary") {
        return None;
    }
    let project = reference.attribute("ReferencedContainer");
    let project = project.and_then(|it| it.split_once(':'));
    let identifier = reference.attribute("BlueprintIdentifier");
    Some(Buildable {
        target: reference.attribute("BlueprintName").map(str::to_string),
        identifier: identifier.map(str::to_string),
        project: project.map(|(_, path)| path.to_string()),
    })
}

fn scripts_of(action: &Element) -> Scripts {
    let mut others = Vec::new();
    let mut scripts = |list| {
        let list = action.child(list).into_iter();
        let actions = list.flat_map(|it| it.children_named("ExecutionAction"));
        let script = |action: &Element| {
            let kind = action.attribute("ActionType").unwrap_or_default();
            let content = action.child("ActionContent")?;
            let text = |name| content.attribute(name).map(str::to_string);
            let title = text("title").unwrap_or_default();
            if !kind.ends_with(".ShellScriptAction") {
                others.push(title);
                return None;
            }
            Some(Script {
                title,
                text: text("scriptText").unwrap_or_default(),
                shell: text("shellToInvoke").unwrap_or("/bin/sh".to_string()),
                settings_from: content.child("EnvironmentBuildable").and_then(buildable_in),
            })
        };
        actions.filter_map(script).collect()
    };
    let before = scripts("PreActions");
    let after = scripts("PostActions");
    Scripts {
        before,
        after,
        others,
    }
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
        assert_eq!(scheme.launched.unwrap().written_name(), "App");
        assert_eq!(scheme.build_entries[0].buildable.written_name(), "App");
        assert!(scheme.build_entries[0].build_for_running);
        let project = scheme.build_entries[0].buildable.project.as_deref();
        assert_eq!(project, Some("App.xcodeproj"));
        assert_eq!(scheme.build_entries[1].buildable.written_name(), "Helper");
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
    }

    #[test]
    fn the_scripts_of_an_action_are_read() {
        let action = |kind: &str, content: &str| {
            let kind = format!("Xcode.IDEStandardExecutionActionsCore.ExecutionActionType.{kind}");
            format!("<ExecutionAction ActionType = \"{kind}\">{content}</ExecutionAction>")
        };
        let one = action(
            "ShellScriptAction",
            "<ActionContent title = \"One\" scriptText = \"a &amp;&amp; b&#10;c\nd\">\
             <EnvironmentBuildable><BuildableReference \
             BuildableIdentifier=\"primary\" BlueprintName = \"App\" \
             BlueprintIdentifier = \"AAAA\" ReferencedContainer = \"container:App.xcodeproj\"/></EnvironmentBuildable>\
             </ActionContent>",
        );
        let two = action(
            "ShellScriptAction",
            "<ActionContent title = \"Two\" scriptText = \"\" shellToInvoke = \"/bin/zsh\"/>",
        );
        let email = action("SendEmailAction", "<ActionContent title = \"Tell all\"/>");
        let text = format!(
            "<Scheme><BuildAction runPostActionsOnFailure = \"YES\"><PreActions>{one}</PreActions>\
             <PostActions>{two}{email}</PostActions></BuildAction>\
             <LaunchAction buildConfiguration = \"Debug\"><PreActions>{two}</PreActions>\
             </LaunchAction></Scheme>"
        );
        let scheme = parse(&text, "All").expect("parses");
        let one = Script {
            title: "One".to_string(),
            // A line break that has no number is a space in XML, and in Xcode.
            text: "a && b\nc d".to_string(),
            shell: "/bin/sh".to_string(),
            settings_from: Some(Buildable {
                target: Some("App".to_string()),
                identifier: Some("AAAA".to_string()),
                project: Some("App.xcodeproj".to_string()),
            }),
        };
        let two = Script {
            title: "Two".to_string(),
            text: String::new(),
            shell: "/bin/zsh".to_string(),
            settings_from: None,
        };
        let expected = Scripts {
            before: vec![one],
            after: vec![two],
            others: vec!["Tell all".to_string()],
        };
        assert_eq!(scheme.build_scripts, expected);
        assert_eq!(scheme.archive_scripts, Scripts::default());
        assert!(scheme.runs_scripts_after_failure);
        assert!(!parse(SAMPLE, "App").unwrap().runs_scripts_after_failure);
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
            assert_eq!(scheme.build_entries[0].buildable.written_name(), name);
        }
    }

    #[test]
    fn rejects_a_document_that_is_not_a_scheme() {
        parse("<notascheme/>", "X").unwrap_err();
    }

    #[test]
    fn a_project_without_schemes_has_one_for_each_target() {
        let names = |targets: &[(&str, &str)]| {
            let target = |(name, kind): &(&str, &str)| {
                format!(
                    "{name} = {{ isa = PBXNativeTarget; name = {name}; \
                     productType = \"com.apple.product-type.{kind}\"; }};"
                )
            };
            let targets: String = targets.iter().map(target).collect();
            let text = format!(
                "// !$*UTF8*$!\n{{ objects = {{ P = {{ isa = PBXProject; }}; {targets} }}; \
                 rootObject = P; }}"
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
        let clock = ("Clock", "watchkit2-extension");
        assert_eq!(
            names(&[clock, ("iPad", "tool"), ("Jam", "tool")]),
            ["iPad", "Jam"]
        );
    }

    /// As with Xcode 27.2.
    #[test]
    fn only_a_scheme_that_starts_an_app_takes_the_place_of_its_own_one() {
        let folder = std::env::temp_dir().join(format!("paron_started_{}", std::process::id()));
        let folder = folder.join("App.xcodeproj");
        let shared = folder.join("xcshareddata/xcschemes");
        std::fs::create_dir_all(&shared).unwrap();
        let target = |(name, kind): (&str, &str)| {
            format!(
                "{name} = {{isa = PBXNativeTarget; name = {name}; productType = \
                 \"com.apple.product-type.{kind}\"; }}; "
            )
        };
        let targets = [
            ("App", "application"),
            ("Clip", "application.on-demand-install-capable"),
            ("Tool", "tool"),
            ("Kit", "framework"),
        ];
        let targets = targets.map(target).concat();
        let text =
            format!("{{ objects = {{ P = {{isa = PBXProject; }}; {targets} }}; rootObject = P; }}");
        let project = PbxProject::parse(text.as_bytes()).unwrap();
        let entries = ["App", "Clip", "Tool", "Kit"].map(|name| {
            format!(
                "<BuildActionEntry><BuildableReference BuildableIdentifier=\"primary\" \
                 BlueprintName=\"{name}\" \
                 ReferencedContainer=\"container:App.xcodeproj\"/></BuildActionEntry>"
            )
        });
        let starts = |action: &str, name: &str| {
            format!(
                "<{action}><BuildableProductRunnable><BuildableReference \
                 BuildableIdentifier=\"primary\" BlueprintName=\"{name}\" \
                 ReferencedContainer=\"container:App.xcodeproj\"/></BuildableProductRunnable></{action}>"
            )
        };
        for (actions, expected) in [
            (String::new(), &["App", "Clip", "S", "Tool"][..]),
            (starts("LaunchAction", "App"), &["Clip", "S", "Tool"]),
            (
                starts("LaunchAction", "App") + &starts("ProfileAction", "Tool"),
                &["Clip", "S"],
            ),
        ] {
            let text = format!(
                "<Scheme><BuildAction><BuildActionEntries>{}</BuildActionEntries></BuildAction>\
                 {actions}</Scheme>",
                entries.concat()
            );
            std::fs::write(shared.join("S.xcscheme"), text).unwrap();
            assert_eq!(names_with_targets(&folder, &project), expected, "{actions}");
        }
        std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
    }

    /// Xcode 27.2 lists the same schemes for such a project.
    #[test]
    fn a_target_of_another_project_does_not_take_the_place_of_an_own_one() {
        let folder = std::env::temp_dir().join(format!("paron_own_{}", std::process::id()));
        let folder = folder.join("App.xcodeproj");
        let shared = folder.join("xcshareddata/xcschemes");
        std::fs::create_dir_all(&shared).unwrap();
        let text = "{ objects = { P = {isa = PBXProject; }; T = {isa = PBXNativeTarget; \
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
        let scheme = load(&root, "App").expect("loads").expect("is there");
        assert_eq!(scheme.build_entries.len(), 2);
        assert_eq!(load(&root, "Missing").unwrap(), None);

        std::fs::write(shared.join("Marked.xcscheme"), format!("\u{feff}{SAMPLE}")).unwrap();
        assert!(load(&root, "Marked").expect("loads").is_some());
        std::fs::write(shared.join("Cut.xcscheme"), &SAMPLE[..200]).unwrap();
        let error = load(&root, "Cut").unwrap_err();
        assert!(error.to_string().contains("Cut.xcscheme"), "{error}");
        std::fs::write(shared.join("Wide.xcscheme"), b"\xff\xfe<\0").unwrap();
        load(&root, "Wide").unwrap_err();
    }

    #[test]
    fn the_shared_scheme_comes_first_and_one_of_others_last() {
        let root = std::env::temp_dir().join(format!("paron_users_{}", std::process::id()));
        let user = std::env::var("USER").unwrap_or_default();
        let folders = [
            "xcshareddata".to_string(),
            format!("xcuserdata/{user}.xcuserdatad"),
            "xcuserdata/other.xcuserdatad".to_string(),
        ];
        let good = |kind: &str| {
            let text = SAMPLE.replace("LaunchAction buildConfiguration=\"Debug\"", "LaunchAction");
            text.replace(
                "<LaunchAction",
                &format!("<LaunchAction buildConfiguration=\"{kind}\""),
            )
        };
        for (files, expected) in [
            ([Some("shared"), Some("own"), Some("other")], Some("shared")),
            ([None, Some("own"), Some("other")], Some("own")),
            ([None, None, Some("other")], Some("other")),
            ([None, Some("own"), Some("")], Some("own")),
            ([None, None, Some("")], None),
        ] {
            for (folder, kind) in folders.iter().zip(files) {
                let folder = root.join(folder).join("xcschemes");
                std::fs::create_dir_all(&folder).unwrap();
                let file = folder.join("App.xcscheme");
                match kind {
                    Some("") => std::fs::write(file, "<Scheme>").unwrap(),
                    Some(kind) => std::fs::write(file, good(kind)).unwrap(),
                    None => drop(std::fs::remove_file(file)),
                }
            }
            let scheme = load(&root, "App").unwrap();
            let found = scheme.and_then(|it| it.launch_configuration);
            assert_eq!(found.as_deref(), expected, "{files:?}");
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// As in Xcode 27.2. Without two different places, the name of the scheme decides there.
    #[test]
    fn the_list_of_the_user_decides_between_two_schemes() {
        let root = std::env::temp_dir().join(format!("paron_list_{}", std::process::id()));
        let user = std::env::var("USER").unwrap_or_default();
        let own = root.join(format!("xcuserdata/{user}.xcuserdatad/xcschemes"));
        let shared = root.join("xcshareddata/xcschemes");
        let list = own.join("xcschememanagement.plist");
        let file = |folder: &Path| folder.join("App.xcscheme");
        for folder in [&own, &shared] {
            std::fs::create_dir_all(folder).unwrap();
        }
        let good = |kind: &str| SAMPLE.replace("Debug", kind);
        let found = || {
            let scheme = load(&root, "App").map_err(|error| error.kind())?;
            Ok(scheme.and_then(|it| it.launch_configuration))
        };
        let hint = |place: &str| format!("<key>orderHint</key>{place}");
        for (of_user, of_shared, expected) in [
            (None, None, "shared"),
            (Some("<real>0</real>"), Some("<integer>1</integer>"), "own"),
            (
                Some("<integer>-1</integer>"),
                Some("<integer>-5</integer>"),
                "shared",
            ),
            (Some("<integer>-1</integer>"), None, "shared"),
            (
                Some("<real>-0.5</real>"),
                Some("<integer>1</integer>"),
                "shared",
            ),
            (
                Some("<real>-2.5</real>"),
                Some("<integer>-2</integer>"),
                "shared",
            ),
            (
                Some("<real>-3.0</real>"),
                Some("<integer>-2</integer>"),
                "own",
            ),
            (
                Some("<integer>-2</integer>"),
                Some("<real>-3e0</real>"),
                "shared",
            ),
            (
                Some("<real>-inf</real>"),
                Some("<integer>-2</integer>"),
                "own",
            ),
            (
                Some("<integer>-1</integer>"),
                Some("<real>-inf</real>"),
                "shared",
            ),
            (Some("<true/>"), Some("<integer>2</integer>"), "own"),
            (
                Some("<integer>9223372036854775806</integer>"),
                Some("<integer>9223372036854775807</integer>"),
                "own",
            ),
            (None, Some("<integer>-1</integer>"), "own"),
            (
                Some("<integer>0</integer>"),
                Some("<integer>1</integer>"),
                "own",
            ),
            (
                Some("<integer>1</integer>"),
                Some("<integer>0</integer>"),
                "shared",
            ),
            (Some("<integer>5</integer>"), None, "own"),
            (None, Some("<integer>5</integer>"), "shared"),
            (
                Some("<integer>-1</integer>"),
                Some("<integer>0</integer>"),
                "shared",
            ),
            (
                Some("<string>0</string>"),
                Some("<integer>1</integer>"),
                "shared",
            ),
        ] {
            let text = format!(
                "<plist version=\"1.0\"><dict><key>SchemeUserState</key><dict>\
                 <key>App.xcscheme</key><dict>{}</dict>\
                 <key>App.xcscheme_^#shared#^_</key><dict>{}</dict></dict></dict></plist>",
                of_user.map(hint).unwrap_or_default(),
                of_shared.map(hint).unwrap_or_default(),
            );
            std::fs::write(&list, text).unwrap();
            std::fs::write(file(&own), good("own")).unwrap();
            std::fs::write(file(&shared), good("shared")).unwrap();
            assert_eq!(found(), Ok(Some(expected.to_string())));
            // Only a damaged file that this takes is an error.
            let (taken, other) = match expected {
                "own" => (&own, &shared),
                _ => (&shared, &own),
            };
            std::fs::write(file(other), "<Scheme>").unwrap();
            assert_eq!(found(), Ok(Some(expected.to_string())));
            std::fs::write(file(taken), "<Scheme>").unwrap();
            assert_eq!(found(), Err(ErrorKind::InvalidData));
        }
        // Nobody can read a folder as a file. The other one is taken, if there is one.
        std::fs::remove_file(file(&own)).unwrap();
        std::fs::create_dir(file(&own)).unwrap();
        std::fs::write(file(&shared), good("shared")).unwrap();
        assert_eq!(found(), Ok(Some("shared".to_string())));
        std::fs::remove_file(file(&shared)).unwrap();
        let other = root.join("xcuserdata/other.xcuserdatad/xcschemes");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(file(&other), good("other")).unwrap();
        assert_eq!(found(), Err(ErrorKind::IsADirectory));
        std::fs::remove_dir_all(&root).unwrap();
    }
}

#[cfg(test)]
mod coverage {
    use super::*;

    /// A scheme with the shapes Xcode writes, including a comment and entities.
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
        // Xcode keeps commented entries when a target is disabled, and building one
        // that is not in the project fails the build.
        let scheme = parse(TRICKY, "App").expect("parses");
        let targets: Vec<&str> = scheme
            .build_entries
            .iter()
            .map(|entry| entry.buildable.written_name())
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
                .any(|entry| entry.buildable.written_name() == "A & B"),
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
            .find(|entry| entry.buildable.written_name() == "Helper")
            .expect("Helper");
        assert!(
            !helper.build_for_running,
            "buildForRunning=\"NO\" was ignored"
        );
        let main = scheme
            .build_entries
            .iter()
            .find(|entry| entry.buildable.written_name() == "A & B")
            .expect("main");
        assert!(main.build_for_running);
    }

    #[test]
    fn a_scheme_can_be_empty() {
        let scheme = parse("<Scheme></Scheme>", "Empty").unwrap();
        assert_eq!((scheme.build_entries.len(), scheme.launched), (0, None));
    }

    /// As with Xcode 27.2.
    #[test]
    fn only_a_primary_reference_names_a_target() {
        let other = TRICKY.replace("primary", "secondary");
        assert!(!parse(TRICKY, "Tricky").unwrap().build_entries.is_empty());
        assert!(parse(&other, "Tricky").unwrap().build_entries.is_empty());
    }

    /// As with Xcode 27.2.
    #[test]
    fn the_last_runnable_counts() {
        let started = |runnables: &[(&str, &str)]| {
            let runnable = |(kind, target): &(&str, &str)| {
                format!(
                    "<{kind}><BuildableReference BuildableIdentifier=\"primary\" \
                     BlueprintName=\"{target}\"/></{kind}>"
                )
            };
            let runnables: String = runnables.iter().map(runnable).collect();
            let text = format!("<Scheme><LaunchAction>{runnables}</LaunchAction></Scheme>");
            let launched = parse(&text, "S").unwrap().launched;
            launched.map(|it| it.written_name().to_string())
        };
        let app = ("BuildableProductRunnable", "App");
        let path = ("PathRunnable", "Path");
        assert_eq!(started(&[path, app]).as_deref(), Some("App"));
        assert_eq!(started(&[app, path]), None);
        assert_eq!(
            started(&[("RemoteRunnable", "Watch"), app]).as_deref(),
            Some("App")
        );
        assert_eq!(
            started(&[("RemoteRunnable", "Watch")]).as_deref(),
            Some("Watch")
        );
        assert_eq!(started(&[("MacroExpansion", "App")]), None);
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
            load(&project, "Shared").expect("loads").is_some(),
            "shared scheme not found"
        );
        assert!(
            load(&project, "Personal").expect("loads").is_some(),
            "personal scheme not found"
        );
    }
}
