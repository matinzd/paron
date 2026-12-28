//! An `xcodebuild`-compatible command surface.
//!
//! Xcode's tool is invoked as `xcodebuild -project Foo.xcodeproj -target Bar
//! -configuration Debug build`. We expose the same flags on `paron xcodebuild`
//! so existing scripts and muscle memory carry over. Swift Build builds, and on a
//! Mac Apple's own `xcodebuild` does.
//!
//! Supported: -project, -workspace, -target, -scheme, -configuration, -sdk,
//! -derivedDataPath, -archivePath, -showBuildSettings, -list, -version, -quiet,
//! the `build` / `clean` / `archive` actions, and build settings such as
//! `CODE_SIGNING_ALLOWED=NO`. The platform of -destination chooses the SDK.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::ios::IosSdk;
use crate::pbxproj::PbxProject;
use crate::scheme::{Buildable, Scheme, Scripts};
use crate::settings::{ResolvedSettings, Scope, platform_of};
use crate::swift_build::Folders;

mod scripts;
mod xcode;

/// What the user asked `xcodebuild` to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Print the project's targets and configurations.
    List,
    /// Print resolved build settings.
    ShowBuildSettings,
    /// Compile and link.
    Build,
    /// Remove the build products.
    Clean,
    /// Build, then package the app as an `.xcarchive` (and optionally an `.ipa`).
    Archive,
    /// Print the tool's version.
    Version,
}

/// A parsed `xcodebuild` invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    /// For a workspace, this is empty until the scheme says which of its projects it is.
    pub project: PathBuf,
    /// `-workspace`.
    pub workspace: Option<PathBuf>,
    /// The project or workspace that has the file of the scheme, when that is not `project`.
    pub scheme_folder: Option<PathBuf>,
    pub target: Option<String>,
    pub configuration: Option<String>,
    /// What `-sdk` says.
    pub sdk_option: Option<String>,
    /// What `SDKROOT=` says.
    pub sdk_setting: Option<String>,
    /// The SDK for the platform of `-destination`.
    pub destination_sdk: Option<String>,
    /// An explicit iOS SDK directory (otherwise $IPHONEOS_SDK or Xcode).
    pub sdk_root: Option<std::path::PathBuf>,
    /// `--identity <p12>[:password]` to sign with, instead of ad-hoc.
    pub identity: Option<String>,
    /// `--profile <file.mobileprovision>` to embed and take entitlements from.
    pub profile: Option<std::path::PathBuf>,
    /// `--certificate-chain <pem>`: Apple's intermediate certificate.
    pub certificate_chain: Option<std::path::PathBuf>,
    /// `--team <id>`: which team to sign for, when the project does not say.
    pub team: Option<String>,
    /// A scheme name; used as the target when -target is absent.
    pub scheme: Option<String>,
    /// -derivedDataPath: where products go (defaults to `<project dir>/.build`).
    pub derived_data: Option<PathBuf>,
    pub quiet: bool,
    /// `-archivePath`: where the `.xcarchive` goes.
    pub archive_path: Option<PathBuf>,
    /// `--ipa`: also write an `.ipa` here.
    pub ipa_path: Option<PathBuf>,
    /// `NAME=value`: settings that are stronger than those of the project. Each name is
    /// here once. `SDKROOT` is in `sdk`.
    pub settings: BTreeMap<String, String>,
    pub action: Action,
    /// What was asked for and is not done, each one line.
    pub warnings: Vec<String>,
    /// Whether this looks at a project whose scheme has scripts that did not run. They can write
    /// files that are not there.
    pub is_before_scripts: bool,
}

/// The exit codes `xcodebuild` uses, measured against Xcode 27.2. They are the
/// ones `sysexits.h` names.
///
/// A bad option, an option with no value, or an SDK that is not there.
const EXIT_USAGE: i32 = 64;
/// An unknown action, target or scheme, or a build that failed.
const EXIT_FAILED: i32 = 65;
/// No project, or one that does not exist.
const EXIT_NO_PROJECT: i32 = 66;
/// A destination that is not there.
const EXIT_DESTINATION: i32 = 70;
/// A project that is there and cannot be read.
const EXIT_UNREADABLE: i32 = 74;

/// Why an invocation failed: a message for the user, and the exit code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure(pub String, pub i32);

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Parse `xcodebuild`-style arguments (everything after the `xcodebuild` word).
///
/// The action may appear before or after the flags, as with the real tool. A
/// `-project` pointing at a `.xcodeproj` directory is expanded to its
/// `project.pbxproj`.
pub fn parse(args: &[String]) -> Result<Invocation, Failure> {
    let mut project: Option<PathBuf> = None;
    let mut workspace: Option<PathBuf> = None;
    let mut target = None;
    let mut configuration = None;
    let mut sdk_option = None;
    let mut sdk_root = None;
    let mut identity = None;
    let mut profile = None;
    let mut certificate_chain = None;
    let mut team = None;
    let mut scheme = None;
    let mut derived_data = None;
    let mut quiet = false;
    let mut archive_path: Option<PathBuf> = None;
    let mut ipa_path: Option<PathBuf> = None;
    let mut settings = BTreeMap::new();
    let mut destinations = Vec::new();
    let mut action: Option<Action> = None;

    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let mut value = || {
            iter.next()
                .cloned()
                .ok_or_else(|| Failure(format!("option '{arg}' requires an argument"), EXIT_USAGE))
        };
        match arg.as_str() {
            "-project" => project = Some(project_path(&value()?)),
            "-workspace" => workspace = Some(value()?.into()),
            "-target" => target = Some(value()?),
            "-configuration" => configuration = Some(value()?),
            "-sdk" => {
                let name = value()?;
                sdk_option = Some(name_of_sdk(&name).ok_or_else(|| no_sdk(&name))?);
            }
            "--sdk-root" => sdk_root = Some(value()?.into()),
            "--identity" => identity = Some(value()?),
            "--profile" => profile = Some(value()?.into()),
            "--certificate-chain" => certificate_chain = Some(value()?.into()),
            "--team" => team = Some(value()?),
            "-scheme" => scheme = Some(value()?),
            "-derivedDataPath" => derived_data = Some(value()?.into()),
            "-archivePath" | "--archive-path" => archive_path = Some(value()?.into()),
            "--ipa" => ipa_path = Some(value()?.into()),
            "-destination" => destinations.push(value()?),
            "-quiet" => quiet = true,
            "-version" => action = Some(Action::Version),
            "-list" => action = Some(Action::List),
            "-showBuildSettings" => action = Some(Action::ShowBuildSettings),
            "build" => action = Some(Action::Build),
            "clean" => action = Some(Action::Clean),
            "archive" => action = Some(Action::Archive),
            other if other.starts_with('-') => {
                return Err(Failure(format!("unsupported option '{other}'"), EXIT_USAGE));
            }
            other => {
                let Some((name, value)) = other.split_once('=') else {
                    return Err(Failure(
                        format!("unsupported action '{other}'"),
                        EXIT_FAILED,
                    ));
                };
                // Xcode takes the condition as a part of the value, without a message.
                if name.contains('[') {
                    return Err(Failure(
                        format!("a setting on the command line cannot have a condition: '{other}'"),
                        EXIT_USAGE,
                    ));
                }
                if !name.is_empty() {
                    // The last one wins.
                    settings.insert(name.to_string(), value.to_string());
                }
            }
        }
    }

    let sdk_setting = settings.remove("SDKROOT");
    let mut destination_sdk = None;
    let mut warnings = Vec::new();
    let mut destinations = destinations.iter();
    if let Some(destination) = destinations.next() {
        // As in Xcode, it does nothing without a scheme.
        if scheme.is_some() && target.is_none() {
            destination_sdk = sdk_of_destination(destination, &mut warnings)?;
        } else {
            warnings.push("-destination does nothing without -scheme".to_string());
        }
    }
    for left_out in destinations {
        warnings.push(format!(
            "only the first -destination is built, not '{left_out}'"
        ));
    }

    // -version needs no project.
    if action == Some(Action::Version) {
        return Ok(Invocation {
            project: PathBuf::new(),
            workspace: None,
            scheme_folder: None,
            target,
            configuration,
            sdk_option,
            sdk_setting,
            destination_sdk,
            sdk_root,
            identity: None,
            profile: None,
            certificate_chain: None,
            team: None,
            scheme,
            derived_data,
            quiet,
            archive_path: None,
            ipa_path: None,
            settings,
            action: Action::Version,
            warnings,
            is_before_scripts: false,
        });
    }

    if workspace.is_some() {
        let message = if project.is_some() {
            "You cannot specify both an Xcode project and a workspace."
        } else if target.is_some() {
            "You cannot specify targets with a workspace."
        } else if scheme.is_none() && action != Some(Action::List) {
            // With the two spaces of Xcode.
            "If you specify a workspace then you must also specify a scheme.  Use -list to see \
             the schemes in this workspace."
        } else {
            ""
        };
        if !message.is_empty() {
            return Err(Failure(message.into(), EXIT_USAGE));
        }
        project = Some(PathBuf::new());
    }
    let project = project.ok_or_else(|| Failure("no -project given".into(), EXIT_NO_PROJECT))?;
    Ok(Invocation {
        project,
        workspace,
        scheme_folder: None,
        target,
        configuration,
        sdk_option,
        sdk_setting,
        destination_sdk,
        sdk_root,
        identity,
        profile,
        certificate_chain,
        team,
        scheme,
        derived_data,
        quiet,
        archive_path,
        ipa_path,
        settings,
        action: action.unwrap_or(Action::Build),
        warnings,
        is_before_scripts: false,
    })
}

impl Invocation {
    /// The SDK that the command line names. As in Xcode, `-sdk` is stronger than `SDKROOT=`.
    fn sdk(&self) -> Option<&str> {
        let option = self.sdk_option.as_deref();
        option.or(self.sdk_setting.as_deref())
    }

    /// The SDK for the destination. On a Mac, Xcode runs an app for iOS as on a device, so it is
    /// as without a destination.
    fn destination_for_ios(&self) -> Option<&str> {
        let sdk = self.destination_sdk.as_deref();
        sdk.filter(|it| SDKS[0].contains(it))
    }

    /// The project or workspace that the scheme is in.
    fn scheme_folder(&self) -> &Path {
        let folder = self.scheme_folder.as_deref();
        folder.unwrap_or_else(|| self.project_folder())
    }

    /// What the file of the scheme says. Without a file, the scheme is a target with its name.
    /// [`open_project`] has refused a file that is damaged.
    fn scheme(&self) -> Option<Scheme> {
        crate::scheme::load(self.scheme_folder(), self.scheme.as_deref()?).ok()?
    }

    /// The scheme, when it says what to build.
    fn used_scheme(&self) -> Option<Scheme> {
        self.scheme().filter(|_| self.target.is_none())
    }

    /// The name for the files of an archive, if this makes one.
    fn archive_name<'a>(&'a self, target: &'a str) -> Option<&'a str> {
        let is_archive = self.action == Action::Archive;
        is_archive.then(|| self.scheme.as_deref().unwrap_or(target))
    }

    /// The folder `App.xcodeproj`, which gives the project its name, not the file in it.
    fn project_folder(&self) -> &Path {
        let folder = self.project.parent();
        let folder = folder.filter(|it| it.extension().is_some_and(|it| it == "xcodeproj"));
        folder.unwrap_or(&self.project)
    }

    /// Where products go: `-derivedDataPath`, else `.build` beside the project or workspace.
    fn build_dir(&self) -> PathBuf {
        if let Some(folder) = &self.derived_data {
            return folder.clone();
        }
        let container = self.workspace.as_deref();
        container
            .unwrap_or(self.project_folder())
            .with_file_name(".build")
    }

    /// Find the scheme in the workspace, and take the project of its first target.
    fn open_workspace(&mut self, workspace: &Path) -> Result<(), Failure> {
        let (_, projects) = projects_of(workspace)?;
        let name = self.scheme.as_deref().unwrap_or_default();
        let workspace = absolute(workspace)?;
        let mut folders = std::iter::once(&workspace).chain(&projects);
        let folder = folders.find(|it| !matches!(crate::scheme::load(it, name), Ok(None)));
        if let Some(folder) = folder {
            crate::scheme::load(folder, name).map_err(unreadable_scheme)?;
        }
        let project = match folder {
            Some(folder) => {
                self.scheme_folder = Some(folder.clone());
                // Any entry: a scheme can have targets that are not for this action.
                let first = targets_of_scheme(self).into_iter().next();
                Some(first.ok_or_else(|| not_configured(self))?.project)
            }
            None => projects.into_iter().find(|it| {
                let project = crate::xcproj::open(it);
                project.is_ok_and(|(project, _)| {
                    crate::scheme::names_with_targets(it, &project).contains(&name.to_string())
                })
            }),
        };
        let project = project.ok_or_else(|| {
            let message = format!(
                "The workspace named \"{}\" does not contain a scheme named \"{name}\". The \
                 \"-list\" option can be used to find the names of the schemes in the workspace.",
                name_of(&workspace)
            );
            Failure(message, EXIT_FAILED)
        })?;
        self.project = project.join("project.pbxproj");
        Ok(())
    }
}

/// The name of a project or workspace: its folder without the extension.
fn name_of(folder: &Path) -> String {
    let name = folder.file_stem().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// The name of a workspace, and its projects.
fn projects_of(workspace: &Path) -> Result<(String, Vec<PathBuf>), Failure> {
    if !workspace.is_dir() {
        let message = format!("'{}' does not exist.", workspace.display());
        return Err(Failure(message, EXIT_NO_PROJECT));
    }
    let (projects, _) = crate::pif::contents_of(&absolute(workspace)?)
        .map_err(|error| Failure(error, EXIT_UNREADABLE))?;
    Ok((name_of(workspace), projects))
}

/// `-list -workspace`.
fn list_workspace(workspace: &Path) -> Result<(), Failure> {
    let (name, projects) = projects_of(workspace)?;
    let mut schemes = crate::scheme::names(workspace);
    for project in &projects {
        match crate::xcproj::open(project) {
            Ok((opened, _)) => {
                schemes.extend(crate::scheme::names_with_targets(project, &opened));
            }
            Err(error) => eprintln!("paron: warning: {error}"),
        }
    }
    crate::scheme::sort(&mut schemes);
    println!("Information about workspace \"{name}\":\n    Schemes:");
    for scheme in schemes {
        println!("        {scheme}");
    }
    println!();
    Ok(())
}

/// The SDK for a destination such as `generic/platform=iOS Simulator`, or `None` when it does not
/// say the platform.
fn sdk_of_destination(
    destination: &str,
    warnings: &mut Vec<String>,
) -> Result<Option<String>, Failure> {
    let mut sdk = None;
    let mut others = Vec::new();
    let parts = destination.strip_prefix("generic/").unwrap_or(destination);
    for part in parts.split(',') {
        let Some((key, value)) = part.split_once('=') else {
            return Err(Failure(
                "option 'Destination' requires at least one parameter of the form 'key=value'"
                    .into(),
                EXIT_USAGE,
            ));
        };
        if key.trim() != "platform" {
            others.push(part.trim());
            continue;
        }
        let name = match value.trim() {
            "iOS" => "iphoneos",
            "iOS Simulator" => "iphonesimulator",
            "macOS" => "macosx",
            other => {
                return Err(Failure(
                    format!("paron does not build for the platform '{other}' of -destination"),
                    EXIT_DESTINATION,
                ));
            }
        };
        sdk = Some(name.to_string());
    }
    if !others.is_empty() {
        let others = others.join(",");
        warnings.push(match sdk {
            Some(_) => format!("only the platform of -destination is used, not '{others}'"),
            None => format!("-destination '{others}' names no platform, so it does nothing"),
        });
    }
    Ok(sdk)
}

/// Expand a `.xcodeproj` directory to the `project.pbxproj` inside it.
fn project_path(value: &str) -> PathBuf {
    let path = PathBuf::from(value);
    if path.extension().and_then(|e| e.to_str()) == Some("xcodeproj") {
        return path.join("project.pbxproj");
    }
    path
}

/// The directory a project's relative paths are resolved against: the
/// `.xcodeproj`'s parent, or the document's parent for a loose file.
fn base_dir_for(project: &Path) -> PathBuf {
    let parent = project.parent().unwrap_or(Path::new("."));
    let folder = match parent.extension().and_then(|e| e.to_str()) {
        Some("xcodeproj") => parent.parent().unwrap_or(Path::new(".")),
        _ => parent,
    };
    // The parent of `App.xcodeproj` has no name.
    match folder.as_os_str().is_empty() {
        true => PathBuf::from("."),
        false => folder.to_path_buf(),
    }
}

/// Whether the action builds an entry of a scheme.
fn is_for_action(invocation: &Invocation, target: &SchemeTarget) -> bool {
    match invocation.action {
        Action::Archive => target.is_for_archiving,
        _ => target.is_for_running,
    }
}

/// The message and the code are the ones of Xcode.
fn not_configured(invocation: &Invocation) -> Failure {
    let scheme = invocation.scheme.as_deref().unwrap_or_default();
    let action = match invocation.action {
        Action::Archive => "archive",
        Action::Clean => "clean",
        _ => "build",
    };
    let message = format!("Scheme {scheme} is not currently configured for the {action} action.");
    Failure(message, EXIT_NO_PROJECT)
}

/// Pick the target without the file of a scheme: `-target`, else the one with the name of the
/// scheme, else the project's single target.
fn resolve_target(project: &PbxProject, invocation: &Invocation) -> Result<String, Failure> {
    let failed = |message: String| Failure(message, EXIT_FAILED);
    let requested = invocation.target.as_deref();
    let requested = requested.or(invocation.scheme.as_deref());
    match requested {
        Some(name) => {
            let targets = project.targets_of_all_kinds();
            let available: Vec<_> = targets.iter().filter_map(|it| it.string("name")).collect();
            if !available.iter().any(|it| it == name) {
                return Err(failed(format!(
                    "target '{name}' not found (available: {})",
                    available.join(", ")
                )));
            }
            Ok(name.to_string())
        }
        None => {
            let targets = project.targets();
            if targets.len() == 1 {
                targets[0]
                    .string("name")
                    .ok_or_else(|| failed("target has no name".to_string()))
            } else {
                Err(failed("multiple targets; specify -target".to_string()))
            }
        }
    }
}

/// The configuration to build: `-configuration`, or the one that the scheme has for the action, or
/// the default of the project.
fn configuration_of(project: &PbxProject, invocation: &Invocation) -> String {
    if let Some(name) = &invocation.configuration {
        return name.clone();
    }
    let archive = invocation.action == Action::Archive;
    let scheme = invocation.scheme.as_deref();
    let from_scheme = scheme.filter(|_| invocation.target.is_none()).map(|_| {
        let scheme = invocation.scheme().unwrap_or_default();
        // The other names are what Xcode takes when a scheme does not say, or has no file.
        if archive {
            scheme.archive_configuration.unwrap_or("Release".into())
        } else {
            scheme.launch_configuration.unwrap_or("Debug".into())
        }
    });
    from_scheme
        .filter(|name| project.configuration_names().contains(name))
        .or_else(|| project.default_configuration())
        .unwrap_or_else(|| "Debug".to_string())
}

/// The codes are the ones of Xcode.
fn unreadable_scheme(error: std::io::Error) -> Failure {
    let code = match error.kind() {
        std::io::ErrorKind::InvalidData => EXIT_NO_PROJECT,
        _ => EXIT_FAILED,
    };
    Failure(error.to_string(), code)
}

/// The message and the code are the ones of Xcode.
fn no_sdk(name: &str) -> Failure {
    Failure(format!("SDK \"{name}\" cannot be located."), EXIT_USAGE)
}

/// Whether the SDK is there that `-sdk` says. For another system than iOS, this knows only the
/// names.
fn has_sdk(name: &str, root: Option<&Path>) -> bool {
    let platform = platform_of(name);
    let found = match platform {
        "iphonesimulator" => IosSdk::discover_simulator(root),
        "iphoneos" => IosSdk::discover(root),
        _ => None,
    };
    let version = &name[platform.len()..];
    version.is_empty() || found.is_none_or(|it| it.version == version)
}

/// The name of an SDK, such as `iphoneos27.2`, for what `-sdk` says: a name or a folder.
fn name_of_sdk(written: &str) -> Option<String> {
    let mut name = written.to_string();
    if written.contains('/') {
        let settings = std::fs::read(Path::new(written).join("SDKSettings.json")).ok()?;
        let settings: serde_json::Value = serde_json::from_slice(&settings).ok()?;
        name = settings["CanonicalName"].as_str()?.to_string();
    }
    let is_known = SDKS.iter().flatten().any(|it| *it == platform_of(&name));
    (is_known || name.is_empty()).then_some(name)
}

/// Read the project of the invocation, and look whether its scheme can be read. Returns the file of
/// the project too.
fn open_project(invocation: &Invocation) -> Result<(PathBuf, PbxProject), Failure> {
    if let Some(sdk) = &invocation.sdk_option
        && !has_sdk(sdk, invocation.sdk_root.as_deref())
    {
        return Err(no_sdk(sdk));
    }
    if let Some(name) = &invocation.scheme {
        crate::scheme::load(invocation.scheme_folder(), name).map_err(unreadable_scheme)?;
    }
    // Either project format: `.pbxproj` is the plist one, `.xcproj` the JSON one,
    // and a project directory may hold either.
    let path = crate::xcproj::locate(&invocation.project);
    let path = path.unwrap_or_else(|| invocation.project.clone());
    let input = std::fs::read(&path).map_err(|e| {
        let message = format!("cannot read {}: {e}", path.display());
        let code = match e.kind() {
            std::io::ErrorKind::NotFound => EXIT_NO_PROJECT,
            _ => EXIT_UNREADABLE,
        };
        Failure(message, code)
    })?;
    let project = crate::xcproj::read(&path, &input);
    let project = project.map_err(|message| Failure(message, EXIT_UNREADABLE))?;
    Ok((path, project))
}

/// Run the invocation, printing `xcodebuild`-style output.
///
/// Returns the process exit code: 0 on success, otherwise the code `xcodebuild`
/// gives for the same failure.
pub fn run(args: &[String]) -> i32 {
    let mut invocation = match parse(args) {
        Ok(invocation) => invocation,
        Err(e) => {
            eprintln!("xcodebuild: error: {e}");
            return e.1;
        }
    };

    let is_of_build = matches!(
        invocation.action,
        Action::Build | Action::Archive | Action::ShowBuildSettings
    );
    if is_of_build && xcode::is_used() {
        return xcode::run(args, &invocation);
    }

    for warning in &invocation.warnings {
        eprintln!("paron: warning: {warning}");
    }

    // -version is answered without touching a project.
    if invocation.action == Action::Version {
        println!("paron {}", env!("CARGO_PKG_VERSION"));
        println!("Build version paron-{}", env!("CARGO_PKG_VERSION"));
        return 0;
    }

    if let Some(workspace) = invocation.workspace.clone() {
        let is_list = invocation.action == Action::List;
        let opened = if is_list {
            list_workspace(&workspace)
        } else {
            invocation.open_workspace(&workspace)
        };
        match opened {
            Err(e) => {
                eprintln!("xcodebuild: error: {e}");
                return e.1;
            }
            Ok(()) if is_list => return 0,
            Ok(()) => {}
        }
    }

    let (project_path, project) = match open_project(&invocation) {
        Ok(opened) => opened,
        Err(e) => {
            eprintln!("xcodebuild: error: {e}");
            return e.1;
        }
    };

    if !invocation.settings.is_empty() && !invocation.quiet {
        println!("Build settings from command line:");
        for (name, value) in &invocation.settings {
            println!("    {name} = {value}");
        }
        println!();
    }

    match invocation.action {
        // Handled above, before the project is read.
        Action::Version => 0,
        Action::Archive => archive(&project, &invocation),
        Action::Build => build(&project, &invocation),
        Action::List => {
            let mut targets = Vec::new();
            for t in project.targets() {
                if let Some(name) = t.string("name") {
                    targets.push(name);
                }
            }
            println!("Information about project \"{}\":", project.name);
            println!("    Targets:");
            for t in &targets {
                println!("        {t}");
            }
            println!("\n    Build Configurations:");
            for c in project.configuration_names() {
                println!("        {c}");
            }
            if let Some(default) = project.default_configuration() {
                println!(
                    "\n    If no build configuration is specified and -scheme is not passed then \
                     \"{default}\" is used."
                );
            }
            let schemes = crate::scheme::names_with_targets(&project_path, &project);
            if !schemes.is_empty() {
                println!("\n    Schemes:");
                for scheme in &schemes {
                    println!("        {scheme}");
                }
            }
            println!();
            0
        }
        Action::ShowBuildSettings => {
            let (target, settings) = match settings_to_show(&project, &invocation) {
                Ok(settings) => settings,
                Err(e) => {
                    eprintln!("xcodebuild: error: {e}");
                    return e.1;
                }
            };
            println!("Build settings for action build and target {target}:");
            println!("    Build Settings:");
            for (key, value) in &settings.settings {
                println!("        {key} = {value}");
            }
            0
        }
        Action::Clean => match clean(&project, &invocation) {
            Ok(()) => {
                if !invocation.quiet {
                    println!("** CLEAN SUCCEEDED **");
                }
                0
            }
            Err(e) => {
                eprintln!("xcodebuild: error: {e}");
                eprintln!("** CLEAN FAILED **");
                e.1
            }
        },
    }
}

fn clean(project: &PbxProject, invocation: &Invocation) -> Result<(), Failure> {
    if invocation.scheme.is_some() || invocation.target.is_some() {
        let targets = targets_of(project, invocation)?;
        // As in Xcode, the scripts do not run for a destination that the targets cannot have.
        if invocation.destination_for_ios().is_some() && invocation.sdk().is_none() {
            check_systems(project, invocation, &targets)?;
        }
    }
    let scheme = invocation.used_scheme().unwrap_or_default();
    for warning in scheme_warnings(&scheme, &invocation.action) {
        eprintln!("paron: warning: {warning}");
    }
    let [before, after] = scripts::prepare(&scheme.build_scripts, project, invocation);
    scripts::run(&before, "pre", invocation, None)?;
    // The folder can have more in it, such as an archive.
    let folder = invocation.build_dir().join("Build");
    match std::fs::remove_dir_all(&folder) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            let message = format!("cannot clean {}: {error}", folder.display());
            return Err(Failure(message, EXIT_FAILED));
        }
        _ => {}
    }
    scripts::run(&after, "post", invocation, None)
}

/// The target of the invocation, and the settings of its build.
fn settings_to_show(
    project: &PbxProject,
    invocation: &Invocation,
) -> Result<(String, ResolvedSettings), Failure> {
    let (folder, target) = targets_of(project, invocation)?.swap_remove(0);
    let other;
    let mut project = project;
    if folder != invocation.project_folder() {
        other = crate::xcproj::open(&folder)
            .map_err(|error| Failure(error.to_string(), EXIT_FAILED))?;
        project = &other.0;
    }
    let configuration = configuration_of(project, invocation);
    let configuration = &project.configuration_or_default(&configuration);
    let purpose = Purpose::Build;
    let (scope, _) = scope_of(
        project,
        &folder,
        &target,
        configuration,
        invocation,
        purpose,
    )?;
    let settings = project.resolve_settings_in(&target, configuration, &scope);
    let settings = settings.map_err(|error| Failure(error.to_string(), EXIT_FAILED))?;
    Ok((target, settings))
}

/// What the settings of a target are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose<'a> {
    Build,
    /// `built` is the SDK that the first target of the build has without a `-destination`.
    Script {
        built: Option<&'a str>,
    },
}

/// What the settings of a target depend on, and the folders of its build. `folder` is the
/// `.xcodeproj` with the target.
fn scope_of(
    project: &PbxProject,
    folder: &Path,
    target: &str,
    configuration: &str,
    invocation: &Invocation,
    purpose: Purpose<'_>,
) -> Result<(Scope, Folders), Failure> {
    let is_before_build = purpose != Purpose::Build;
    let project_dir = absolute(&project.directory(&base_dir_for(folder)))?;
    let scope = Scope {
        project_dir: project_dir.clone(),
        overrides: invocation.settings.clone(),
        is_before_build,
        ..Scope::default()
    };
    let settings = project.resolve_settings_in(target, configuration, &scope);
    let settings = settings.map_err(|error| Failure(error.to_string(), EXIT_FAILED))?;
    let sdk = match purpose {
        Purpose::Build => sdk_of_build(invocation, &settings)?.to_string(),
        Purpose::Script { built } => sdk_of(invocation, &settings, built),
    };
    // Without the SDK, the settings that do not need it are still right.
    let root = invocation.sdk_root.as_deref();
    let found = match sdk.as_str() {
        "iphonesimulator" => IosSdk::discover_simulator(root),
        "iphoneos" => IosSdk::discover(root),
        _ => None,
    };
    let mut overrides = scope.overrides;
    let is_named = invocation.sdk().or(invocation.destination_sdk.as_deref());
    if is_before_build && is_named.is_some() && found.is_none() {
        overrides.insert("SDKROOT".to_string(), sdk.clone());
    }
    let made = absolute(&invocation.build_dir())?.join("Build");
    let folders = Folders::new(&made, invocation.archive_name(target));
    let folder = match platform_of(&sdk) {
        "macosx" => configuration.to_string(),
        platform => format!("{configuration}-{platform}"),
    };
    let objects = folders
        .intermediates
        .join(format!("{}.build", project.name));
    let temporary_dir = objects.join(&folder).join(format!("{target}.build"));
    let scope = Scope {
        is_install: invocation.action == Action::Archive,
        temporary_dir: Some(temporary_dir),
        overrides,
        is_before_build,
        ..Scope::new(
            &project_dir,
            &folders.products.join(folder),
            &sdk,
            found.as_ref(),
        )
    };
    Ok((scope, folders))
}

/// The bundle of tests that `xcodebuild build` makes with these arguments. The frameworks that it
/// uses are beside it.
pub fn test_bundle(args: &[String]) -> Result<PathBuf, Failure> {
    let invocation = parse(args)?;
    if xcode::is_used() {
        return xcode::product(args, &invocation);
    }
    let (project, _) = crate::xcproj::open(&invocation.project)
        .map_err(|error| Failure(error.to_string(), EXIT_FAILED))?;
    let (_, settings) = settings_to_show(&project, &invocation)?;
    // A folder that the project names can start from its own.
    let folder = Path::new(settings.text("SRCROOT")).join(settings.text("TARGET_BUILD_DIR"));
    Ok(folder.join(settings.text("FULL_PRODUCT_NAME")))
}

/// A path that a command can use from another directory.
///
/// Swift Build runs commands in the folder of the project, so nothing they name may be
/// relative to the one `paron` was started in.
fn absolute(path: &Path) -> Result<PathBuf, Failure> {
    std::path::absolute(path).map_err(|e| Failure(e.to_string(), EXIT_FAILED))
}

/// What to sign with: `--identity`, else `$PARON_IDENTITY` for a device build.
///
/// The simulator takes an ad-hoc signature, so a variable left set in the environment does not
/// change those builds.
fn signing_identity(
    invocation: &Invocation,
    simulator: bool,
    from_environment: Option<String>,
) -> Option<crate::sign::SigningIdentity> {
    invocation
        .identity
        .clone()
        .or_else(|| from_environment.filter(|value| !simulator && !value.is_empty()))
        .as_deref()
        .map(crate::sign::SigningIdentity::parse)
}

/// What the options and the project say about signing. `team` is the one of the project.
fn sign_options(
    invocation: &Invocation,
    simulator: bool,
    team: Option<&str>,
) -> crate::sign::SignOptions {
    let platform = if simulator {
        "iPhoneSimulator"
    } else {
        "iPhoneOS"
    };
    crate::sign::SignOptions {
        identity: signing_identity(invocation, simulator, std::env::var("PARON_IDENTITY").ok()),
        profile: invocation.profile.clone(),
        certificate_chain: invocation.certificate_chain.clone(),
        entitlements_file: None,
        team: invocation.team.clone().or_else(|| team.map(str::to_string)),
        platform: Some(platform.to_string()),
    }
}

/// A target of a scheme.
struct SchemeTarget {
    project: PathBuf,
    name: String,
    is_for_running: bool,
    is_for_archiving: bool,
    /// Whether any action builds it.
    is_built: bool,
}

/// The targets of the scheme that are there.
fn targets_of_scheme(invocation: &Invocation) -> Vec<SchemeTarget> {
    let folder = invocation.scheme_folder();
    let scheme = invocation.scheme().unwrap_or_default();
    // As in Xcode, an entry is not in the scheme when its target is not there, or when nothing
    // that is open names its project.
    let find = |buildable: &Buildable| {
        let project = folder.with_file_name(buildable.project.as_ref()?);
        if !scripts::is_opened(&project, invocation) {
            return None;
        }
        let name = match crate::xcproj::open(&project) {
            Ok((opened, _)) => buildable.target_in(&opened)?,
            // The build stops at this project, and says why.
            Err(_) => buildable.written_name().to_string(),
        };
        Some((project, name))
    };
    let targets = scheme.build_entries.iter().filter_map(|entry| {
        let (project, name) = find(&entry.buildable)?;
        Some(SchemeTarget {
            project,
            name,
            is_for_running: entry.build_for_running,
            is_for_archiving: entry.build_for_archiving,
            is_built: entry.is_built,
        })
    });
    let mut targets: Vec<_> = targets.collect();
    if let Some((project, name)) = scheme.launched.as_ref().and_then(find) {
        let is_this = |it: &&mut SchemeTarget| it.name == name && it.project == project;
        match targets.iter_mut().find(is_this) {
            Some(entry) => entry.is_for_running = true,
            None => targets.push(SchemeTarget {
                project,
                name,
                is_for_running: true,
                is_for_archiving: true,
                is_built: true,
            }),
        }
    }
    targets
}

/// The targets to build, each with its project: those of the scheme, or the one that is named.
fn targets_of(
    project: &PbxProject,
    invocation: &Invocation,
) -> Result<Vec<(PathBuf, String)>, Failure> {
    if invocation.used_scheme().is_none() {
        let target = resolve_target(project, invocation)?;
        return Ok(vec![(invocation.project_folder().to_path_buf(), target)]);
    }
    let mut targets = targets_of_scheme(invocation);
    if targets.iter().any(|it| is_for_action(invocation, it)) {
        targets.retain(|it| is_for_action(invocation, it));
    } else if invocation.action == Action::Archive {
        targets.clear();
    } else {
        // A scheme for tests has nothing to run.
        targets.retain(|it| it.is_built);
        targets.truncate(1);
    }
    match targets.is_empty() {
        true => Err(not_configured(invocation)),
        false => Ok(targets
            .into_iter()
            .map(|it| (it.project, it.name))
            .collect()),
    }
}

/// `build`.
fn build(project: &PbxProject, invocation: &Invocation) -> i32 {
    match perform_build(project, invocation) {
        Ok(outcome) if outcome.succeeded => {
            if !invocation.quiet {
                println!("** BUILD SUCCEEDED **\n");
            }
            0
        }
        Ok(outcome) => {
            eprintln!("** BUILD FAILED **\n");
            print_failed_commands(project, invocation, outcome.failed);
            EXIT_FAILED
        }
        Err(e) => {
            eprintln!("xcodebuild: error: {e}");
            eprintln!("** BUILD FAILED **");
            e.1
        }
    }
}

fn print_failed_commands(project: &PbxProject, invocation: &Invocation, mut failed: Vec<String>) {
    if let Some(scheme) = &invocation.scheme {
        let action = match invocation.action {
            Action::Archive => "Archiving",
            _ => "Building",
        };
        let what = match &invocation.workspace {
            Some(workspace) => format!("workspace {}", name_of(workspace)),
            None => format!("project {}", project.name),
        };
        failed.push(format!("{action} {what} with scheme {scheme}"));
    }
    if !invocation.quiet && !failed.is_empty() {
        eprintln!("\nThe following build commands failed:");
        for command in &failed {
            eprintln!("\t{command}");
        }
        let count = failed.len();
        let s = if count == 1 { "" } else { "s" };
        eprintln!("({count} failure{s})");
    }
}

/// The settings of each target to build. `project` is the one of the invocation.
fn settings_of_build(
    project: &PbxProject,
    invocation: &Invocation,
    targets: &[(PathBuf, String)],
) -> Vec<Result<ResolvedSettings, Failure>> {
    let settings = |folder: &Path, target: &str| {
        let failed = |error: String| Failure(format!("resolve settings: {error}"), EXIT_FAILED);
        let other;
        let project = match folder == invocation.project_folder() {
            true => project,
            false => {
                other = crate::xcproj::open(folder).map_err(|error| failed(error.to_string()))?;
                &other.0
            }
        };
        let scope = Scope {
            project_dir: project.directory(&base_dir_for(folder)),
            overrides: invocation.settings.clone(),
            is_before_build: invocation.is_before_scripts,
            ..Scope::default()
        };
        let configuration = configuration_of(project, invocation);
        let configuration = project.configuration_or_default(&configuration);
        let settings = project.resolve_settings_in(target, &configuration, &scope);
        settings.map_err(|error| failed(error.to_string()))
    };
    let targets = targets.iter();
    targets.map(|(folder, it)| settings(folder, it)).collect()
}

/// The platform that Swift Build builds a target for.
fn sdk_of_build(
    invocation: &Invocation,
    settings: &ResolvedSettings,
) -> Result<&'static str, Failure> {
    let destination = invocation.destination_sdk.as_deref();
    let written = settings.text("SDKROOT");
    // A script can still write what is not there.
    let is_open = written.is_empty()
        || written == "auto" && settings.text("SUPPORTED_PLATFORMS").trim().is_empty();
    let sdk = match destination {
        Some("macosx") => "macosx".to_string(),
        _ if is_open && invocation.sdk().is_none() => destination.unwrap_or("iphoneos").to_string(),
        _ => sdk_of(invocation, settings, None),
    };
    let sdk = SDKS[0].into_iter().find(|it| *it == sdk).ok_or(sdk);
    sdk.map_err(|sdk| {
        let target = &settings.target;
        let message =
            format!("paron builds only for iOS, not for the SDK '{sdk}' (in target '{target}')");
        Failure(message, EXIT_USAGE)
    })
}

/// Stop at a target that is not for iOS, before the scripts of the scheme run.
fn check_systems(
    project: &PbxProject,
    invocation: &Invocation,
    targets: &[(PathBuf, String)],
) -> Result<(), Failure> {
    let mut now = invocation.clone();
    now.is_before_scripts = true;
    // The build reports settings that cannot be read, because a script can still write them.
    for settings in settings_of_build(project, &now, targets).iter().flatten() {
        sdk_of_build(invocation, settings).map_err(|Failure(message, code)| {
            let is_destination = invocation.destination_sdk.is_some() && invocation.sdk().is_none();
            Failure(
                message,
                if is_destination {
                    EXIT_DESTINATION
                } else {
                    code
                },
            )
        })?;
    }
    Ok(())
}

/// The SDK of the first target to build, if it is for iOS.
fn sdk_of_first(project: &PbxProject, invocation: &Invocation) -> Option<&'static str> {
    let mut targets = targets_of(project, invocation).ok()?;
    targets.truncate(1);
    let settings = settings_of_build(project, invocation, &targets).swap_remove(0);
    let sdk = sdk_of(invocation, &settings.ok()?, None);
    SDKS[0].into_iter().find(|it| *it == sdk)
}

/// The names of the SDKs, first the one for a device.
const SDKS: [[&str; 2]; 6] = [
    ["iphoneos", "iphonesimulator"],
    ["appletvos", "appletvsimulator"],
    ["watchos", "watchsimulator"],
    ["xros", "xrsimulator"],
    ["macosx", "macosx"],
    ["driverkit", "driverkit"],
];

/// The SDK of a target, which can be for another system than iOS.
///
/// Without a `-destination`, `built` is the SDK of the build that a script belongs to. The rules are
/// the ones of Xcode 27.2, except that a target for more than one system is for iOS here.
fn sdk_of(invocation: &Invocation, settings: &ResolvedSettings, built: Option<&str>) -> String {
    let destination = invocation.destination_for_ios();
    let mut sdk = invocation.sdk().unwrap_or(settings.text("SDKROOT"));
    let platforms = settings.text("SUPPORTED_PLATFORMS").split_whitespace();
    let platforms: Vec<_> = platforms.collect();
    let is_for = |platform: &str| match platforms.is_empty() {
        true => SDKS[0].contains(&platform) && SDKS[0].contains(&platform_of(sdk)),
        false => platforms.contains(&platform),
    };
    if let Some(platform) = destination.or(built).filter(|it| is_for(it)) {
        return platform.to_string();
    }
    // Without a build around it, a target that can be for iOS is for iOS.
    let is_alone = destination.or(built).or(invocation.sdk()).is_none();
    if is_alone && !SDKS[0].contains(&platform_of(sdk)) && platforms.contains(&SDKS[0][0]) {
        return SDKS[0][0].to_string();
    }
    let system_of = |platform: &str| SDKS.iter().find(|it| it.contains(&platform));
    if sdk == "auto" {
        let mut systems = platforms.iter().filter_map(|it| system_of(it));
        let is_mac = match destination {
            Some(_) => false,
            None => built.is_some() || platforms.contains(&"macosx"),
        };
        sdk = if SDKS[0].iter().any(|it| platforms.contains(it)) {
            SDKS[0][0]
        } else if is_mac {
            "macosx"
        } else {
            systems
                .find(|it| it[0] != "macosx")
                .map_or("macosx", |it| it[0])
        };
    }
    let platform = platform_of(sdk);
    // A name that Xcode does not know is the Mac to it.
    let Some([device, simulator]) = system_of(platform) else {
        return "macosx".to_string();
    };
    if SDKS[0].contains(&platform) {
        // The version is the one of the SDK that is found.
        return platform.to_string();
    }
    let version = &sdk[platform.len()..];
    let platform = match destination.or(built).filter(|_| invocation.sdk().is_none()) {
        Some("iphoneos") if destination.is_some() => device,
        Some("iphonesimulator") => simulator,
        _ => platform,
    };
    format!("{platform}{version}")
}

fn perform_build(
    project: &PbxProject,
    invocation: &Invocation,
) -> Result<crate::swift_build::Outcome, Failure> {
    let scheme = invocation.used_scheme().unwrap_or_default();
    for warning in scheme_warnings(&scheme, &invocation.action) {
        eprintln!("paron: warning: {warning}");
    }
    // Nothing runs for what does not build. A script can still write a file with settings.
    let targets = targets_of(project, invocation)?;
    check_systems(project, invocation, &targets)?;
    let [before, after] = scripts::prepare(&scheme.build_scripts, project, invocation);
    // They can write files that the build needs, also its settings.
    scripts::run(&before, "pre", invocation, None)?;
    let outcome = with_request(project, invocation, |request, settings| {
        let is_signed = settings.non_empty("CODE_SIGNING_ALLOWED") != Some("NO");
        if !request.simulator && request.signing.identity.is_none() && is_signed {
            eprintln!(
                "paron: warning: no identity to sign with: a device does not start the app. Give \
                 one with --identity"
            );
        }
        crate::swift_build::build(request)
    });
    let succeeded = outcome.as_ref().is_ok_and(|it| it.succeeded);
    if succeeded || scheme.runs_scripts_after_failure {
        let done = scripts::run(&after, "post", invocation, None);
        match done {
            // The build has the first error.
            Err(error) if !succeeded => eprintln!("xcodebuild: error: {error}"),
            done => done?,
        }
    }
    outcome
}

/// `paron check`: say what a build would stop at and what it would leave out, without a build. It
/// takes the options of a build. Returns the exit code.
pub fn check(args: &[String]) -> i32 {
    match checked(args) {
        Ok((title, report)) => {
            use std::io::Write;
            // Nobody has to read all of it, as with `| head`.
            let _ = std::io::stdout().write_all(to_text(&title, &report).as_bytes());
            match report.errors.is_empty() {
                true => 0,
                false => EXIT_FAILED,
            }
        }
        Err(e) => {
            eprintln!("paron check: {e}");
            e.1
        }
    }
}

/// What the report is about, and the report.
fn checked(args: &[String]) -> Result<(String, crate::swift_build::Report), Failure> {
    let mut invocation = parse(args)?;
    if !matches!(invocation.action, Action::Build | Action::Archive) {
        let message = "only a build and an archive can be checked".to_string();
        return Err(Failure(message, EXIT_USAGE));
    }
    if let Some(workspace) = invocation.workspace.clone() {
        invocation.open_workspace(&workspace)?;
    }
    let (_, project) = open_project(&invocation)?;
    let scheme = invocation.used_scheme().unwrap_or_default();
    invocation.is_before_scripts = !scheme.build_scripts.before.is_empty();
    with_request(&project, &invocation, |request, _| {
        let names: Vec<&str> = request.targets.iter().map(|(_, it)| it.as_str()).collect();
        let title = format!("{} ({})", names.join(", "), request.own_configuration);
        let warnings = scheme_warnings(&scheme, &invocation.action);
        let mut report = crate::swift_build::examine(request);
        for (scripts, action) in scripts_for(&scheme, &invocation.action) {
            if !scripts.before.is_empty() || !scripts.after.is_empty() {
                report.not_checked.push(format!(
                    "the scripts that the scheme '{}' runs before and after {action}",
                    scheme.name
                ));
            }
        }
        report
            .warnings
            .splice(..0, invocation.warnings.iter().cloned().chain(warnings));
        Ok((title, report))
    })
}

/// The report as text, which is also Markdown, for an issue.
fn to_text(title: &str, report: &crate::swift_build::Report) -> String {
    let mut text = format!(
        "{title} with paron {}, without Xcode\n",
        env!("CARGO_PKG_VERSION")
    );
    for (heading, items) in [
        ("These stop the build:", &report.errors),
        ("These give a warning:", &report.warnings),
        ("Not checked:", &report.not_checked),
    ] {
        if !items.is_empty() {
            text += &format!("\n{heading}\n\n");
        }
        for item in items {
            text += &format!("* {}\n", item.replace('\n', "\n  "));
        }
    }
    text += match report.errors.is_empty() {
        true => {
            "\nNothing here stops the build. The compilers can still find errors in the code.\n"
        }
        false => "\nA file can have more than this, which shows after these are gone.\n",
    };
    text
}

/// The scripts that an action runs. An archive also has those of the build.
fn scripts_for<'a>(scheme: &'a Scheme, action: &Action) -> Vec<(&'a Scripts, &'static str)> {
    let mut scripts = vec![(&scheme.build_scripts, "a build")];
    if *action == Action::Archive {
        scripts.push((&scheme.archive_scripts, "an archive"));
    }
    scripts
}

/// What an action leaves out of the scheme.
fn scheme_warnings(scheme: &Scheme, action: &Action) -> Vec<String> {
    let scripts = scripts_for(scheme, action);
    let others = scripts.into_iter().flat_map(|(it, _)| &it.others);
    let warning = |title: &String| {
        let name = &scheme.name;
        format!("'{title}' is not done: only the scripts of a scheme run (in scheme '{name}')")
    };
    others.map(warning).collect()
}

/// Find out what to build, and do `work` with it and with the settings of the target.
fn with_request<T>(
    project: &PbxProject,
    invocation: &Invocation,
    work: impl FnOnce(&crate::swift_build::Request, &ResolvedSettings) -> Result<T, String>,
) -> Result<T, Failure> {
    let failed = |message: String| Failure(message, EXIT_FAILED);
    let targets = targets_of(project, invocation)?;
    let configuration = &configuration_of(project, invocation);
    // The first target that is in this project counts.
    let own = |(folder, _): &(PathBuf, String)| folder == invocation.project_folder();
    let own = targets.iter().position(own).unwrap_or(0);
    let settings = settings_of_build(project, invocation, &targets).swap_remove(own)?;
    let setting = |name| settings.non_empty(name);
    let sdk = sdk_of_build(invocation, &settings)?;
    let simulator = sdk == "iphonesimulator";
    let mut signing = sign_options(invocation, simulator, setting("DEVELOPMENT_TEAM"));
    if let (None, Some(identity)) = (&signing.team, &signing.identity) {
        signing.team = crate::sign::identity_subjects(identity).map(|(_, team)| team);
    }
    let request = crate::swift_build::Request {
        project: match &invocation.workspace {
            Some(workspace) => workspace,
            None => invocation.project_folder(),
        },
        targets: &targets,
        configuration,
        own_configuration: &settings.configuration,
        simulator,
        sdk_root: invocation.sdk_root.as_deref(),
        deployment_target: setting("IPHONEOS_DEPLOYMENT_TARGET"),
        derived_data: &absolute(&invocation.build_dir())?,
        settings: &invocation.settings,
        signing: &signing,
        archive: targets
            .first()
            .and_then(|(_, target)| invocation.archive_name(target)),
        quiet: invocation.quiet,
        is_before_scripts: invocation.is_before_scripts,
    };
    work(&request, &settings).map_err(failed)
}

/// What an archive has of a build.
struct Archived {
    app: PathBuf,
    debug_symbols: Vec<PathBuf>,
    identity: Option<crate::sign::SigningIdentity>,
}

/// `archive`: build, then package the app the way an `.xcarchive` and an `.ipa`
/// are laid out.
fn archive(project: &PbxProject, invocation: &Invocation) -> i32 {
    match perform_archive(project, invocation) {
        Ok(()) => {
            println!("** ARCHIVE SUCCEEDED **");
            0
        }
        Err(e) => {
            // Swift Build has said what is wrong.
            if !e.0.is_empty() {
                eprintln!("xcodebuild: error: {e}");
            }
            eprintln!("** ARCHIVE FAILED **");
            e.1
        }
    }
}

fn perform_archive(project: &PbxProject, invocation: &Invocation) -> Result<(), Failure> {
    let failed = |message: String| Failure(message, EXIT_FAILED);
    let scheme = invocation.used_scheme().unwrap_or_default();
    let [before, after] = scripts::prepare(&scheme.archive_scripts, project, invocation);
    let run = |scripts, when, archive| {
        if let Err(error) = scripts::run(scripts, when, invocation, archive) {
            // Xcode makes the archive all the same, and says nothing.
            eprintln!("paron: warning: {error}");
        }
    };
    let archived = build_for_archive(project, invocation)?;
    // They can change the app.
    run(&before, "pre", None);
    let app = &archived.app;
    let name = app.file_stem().map(|it| it.to_string_lossy().into_owned());
    let archive_path = invocation.archive_path.clone();
    let archive_path = archive_path.unwrap_or_else(|| {
        // The app is deep in the folders of the build.
        invocation
            .build_dir()
            .join(name.as_deref().unwrap_or("App"))
            .with_extension("xcarchive")
    });
    // `CODE_SIGNING_ALLOWED = NO` leaves the app without a signature.
    let identity = archived.identity;
    let identity = identity.filter(|_| app.join("_CodeSignature").exists());
    // The certificate's name: the option itself carries the password.
    let signer = identity.and_then(|it| crate::sign::identity_subjects(&it));
    let (signing_identity, team) = signer.unzip();
    let info_plist = app.join("Info.plist");
    let program = plist_value(&info_plist, "CFBundleExecutable");
    let program = program.and_then(|it| std::fs::read(app.join(it)).ok());
    let properties = crate::archive::ArchiveProperties {
        identifier: crate::sign::bundle_identifier(&info_plist),
        short_version: plist_value(&info_plist, "CFBundleShortVersionString"),
        version: plist_value(&info_plist, "CFBundleVersion"),
        signing_identity,
        team,
        name,
        scheme: invocation.scheme.clone(),
        architectures: program.map_or_else(Vec::new, |it| crate::sign::architectures_of(&it)),
        debug_symbols: archived.debug_symbols,
    };
    crate::archive::write_archive(app, &archive_path, &properties)
        .map_err(|e| failed(e.to_string()))?;
    println!("    Archive {}", archive_path.display());
    let archive = absolute(&archive_path)?;
    run(&after, "post", Some(&archive));

    if let Some(ipa) = &invocation.ipa_path {
        crate::archive::write_ipa(app, ipa).map_err(|e| failed(e.to_string()))?;
        println!("    Export {}", ipa.display());
    }
    Ok(())
}

/// What a folder has with this extension, or all of it.
fn list(folder: &Path, extension: &str) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut found: Vec<_> = entries
        .map(|it| it.path())
        .filter(|it| extension.is_empty() || it.extension().is_some_and(|it| it == extension))
        .collect();
    found.sort();
    found
}

/// The app of an archive, which is in `folder`.
fn only_app(folder: &Path) -> Result<PathBuf, Failure> {
    let message = match list(folder, "app").as_slice() {
        [app] => return Ok(app.clone()),
        [] => "this target produces no app bundle to archive".to_string(),
        apps => format!("the scheme makes {} apps", apps.len()),
    };
    Err(Failure(message, EXIT_FAILED))
}

/// Build what an archive has, as `xcodebuild` does: with the products in the folder that the
/// installer of a Mac would copy.
fn build_for_archive(project: &PbxProject, invocation: &Invocation) -> Result<Archived, Failure> {
    let failed = |message: String| Failure(message, EXIT_FAILED);
    let outcome = perform_build(project, invocation)?;
    if !outcome.succeeded {
        print_failed_commands(project, invocation, outcome.failed);
        return Err(failed(String::new()));
    }
    let app = only_app(&outcome.installed.join("Applications"))?;
    for other in list(&outcome.installed, "") {
        if !other.ends_with("Applications") {
            eprintln!(
                "paron: warning: the archive has only the app, and not what is in {}. Xcode sets \
                 SKIP_INSTALL for a library that is in an app",
                other.display()
            );
        }
    }
    Ok(Archived {
        app,
        debug_symbols: list(&outcome.products, "dSYM"),
        identity: outcome.identity,
    })
}

/// A string out of a bundle's `Info.plist`, when it can be read.
pub(crate) fn plist_value(info_plist: &Path, key: &str) -> Option<String> {
    let bytes = std::fs::read(info_plist).ok()?;
    let plist = match String::from_utf8(bytes.clone()) {
        Ok(text) if crate::formats::xmlplist::is_xml(&text) => {
            crate::formats::xmlplist::parse(&text).ok()?
        }
        _ => crate::formats::bplist::parse(&bytes).ok()?,
    };
    let crate::formats::plist::Plist::Dict(dict) = plist else {
        return None;
    };
    dict.get(key)?.as_str_value().map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    /// `docs/COMMANDS.md` has the options that `parse` takes, not more and not fewer.
    #[test]
    fn the_document_has_each_option() {
        let option =
            |line: &str, quote| Some(line.split(quote).nth(1)?.split(' ').next()?.to_string());
        let code = include_str!("xcodebuild.rs").lines().map(str::trim);
        let taken: BTreeSet<_> = code
            .filter(|line| line.starts_with("\"-") && line.contains(" => "))
            .filter_map(|line| option(line, '"'))
            .collect();
        let document = include_str!("../../../docs/COMMANDS.md").lines();
        let documented: BTreeSet<_> = document
            .filter(|line| line.starts_with("| `-"))
            .filter_map(|line| option(line, '`'))
            .collect();
        assert!(taken.contains("-project"));
        assert_eq!(documented, taken);
    }

    #[test]
    fn the_environment_s_identity_is_the_default_for_a_device_only() {
        let signs_with = |simulator: bool, extra: &[&str]| {
            let invocation = parse(&args(&[&["-project", "App.xcodeproj"], extra].concat()));
            signing_identity(&invocation.unwrap(), simulator, Some("env.p12:pw".into()))
                .map(|identity| (identity.p12, identity.password))
        };
        let env = Some((PathBuf::from("env.p12"), "pw".to_string()));
        assert_eq!(signs_with(false, &[]), env);
        assert_eq!(signs_with(true, &[]), None);
        assert_eq!(
            signs_with(false, &["--identity", "flag.p12"]),
            Some((PathBuf::from("flag.p12"), String::new()))
        );
    }

    #[test]
    fn parses_a_typical_build_invocation() {
        let parsed = parse(&args(&[
            "-project",
            "App.xcodeproj",
            "-target",
            "App",
            "-configuration",
            "Release",
            "-sdk",
            "iphoneos",
            "build",
        ]))
        .expect("parse");
        assert_eq!(
            parsed,
            Invocation {
                project: PathBuf::from("App.xcodeproj/project.pbxproj"),
                workspace: None,
                scheme_folder: None,
                target: Some("App".into()),
                configuration: Some("Release".into()),
                sdk_option: Some("iphoneos".into()),
                sdk_setting: None,
                destination_sdk: None,
                sdk_root: None,
                identity: None,
                profile: None,
                certificate_chain: None,
                team: None,
                scheme: None,
                derived_data: None,
                quiet: false,
                archive_path: None,
                ipa_path: None,
                settings: BTreeMap::new(),
                action: Action::Build,
                warnings: Vec::new(),
                is_before_scripts: false,
            }
        );
    }

    #[test]
    fn archive_takes_a_path_and_an_optional_ipa() {
        let parsed = parse(&args(&[
            "archive",
            "-project",
            "App.xcodeproj",
            "-target",
            "App",
            "-sdk",
            "iphoneos",
            "-archivePath",
            "out/App.xcarchive",
            "--ipa",
            "out/App.ipa",
        ]))
        .expect("parse");
        assert_eq!(parsed.action, Action::Archive);
        assert_eq!(
            parsed.archive_path,
            Some(PathBuf::from("out/App.xcarchive"))
        );
        assert_eq!(parsed.ipa_path, Some(PathBuf::from("out/App.ipa")));

        // An archive without -archivePath still parses; the action names the
        // default location when it runs.
        let bare = parse(&args(&["archive", "-project", "App.xcodeproj"])).expect("parse");
        assert_eq!(bare.archive_path, None);
        assert_eq!(bare.ipa_path, None);
    }

    #[test]
    fn action_may_come_first_and_defaults_to_build() {
        let first = parse(&args(&["clean", "-project", "A.xcodeproj"])).expect("parse");
        assert_eq!(first.action, Action::Clean);

        let defaulted = parse(&args(&["-project", "A.xcodeproj"])).expect("parse");
        assert_eq!(defaulted.action, Action::Build);
    }

    #[test]
    fn a_setting_is_a_name_and_the_rest_of_the_argument() {
        // Measured with Xcode 27.2: the last one wins, a value may be empty or contain
        // `=`, and an argument without a name is dropped.
        let line = ["A=1", "FLAGS=x=y", "EMPTY=", "=x", "build", "A=2"];
        let line = [&["-project", "A.xcodeproj"], &line[..]].concat();
        let parsed = parse(&args(&line)).expect("parse");
        let expected = [("A", "2"), ("EMPTY", ""), ("FLAGS", "x=y")];
        let expected = expected.map(|(name, value)| (name.to_string(), value.to_string()));
        assert_eq!(parsed.settings, BTreeMap::from(expected));
        assert_eq!(parsed.action, Action::Build);
    }

    #[test]
    fn the_sdk_option_is_stronger_than_the_setting() {
        let sdk = |extra: &[&str]| {
            let line = [&["-project", "A.xcodeproj", "SDKROOT=iphoneos"], extra].concat();
            let parsed = parse(&args(&line)).expect("parse");
            assert!(parsed.settings.is_empty());
            parsed.sdk().map(str::to_string)
        };
        assert_eq!(sdk(&[]).as_deref(), Some("iphoneos"));
        let option = sdk(&["-sdk", "iphonesimulator"]);
        assert_eq!(option.as_deref(), Some("iphonesimulator"));
    }

    #[test]
    fn the_platform_of_the_destination_chooses_the_sdk() {
        let parsed = |extra: &[&str]| {
            let mut list = vec!["-project", "App.xcodeproj"];
            list.extend(extra);
            parse(&args(&list)).map(|it| (it.destination_sdk, it.warnings))
        };
        let simulator = Some("iphonesimulator".to_string());
        assert_eq!(
            parsed(&[
                "-scheme",
                "App",
                "-sdk",
                "iphoneos",
                "-destination",
                "generic/platform=iOS Simulator"
            ]),
            Ok((simulator.clone(), Vec::new()))
        );
        let (sdk, warnings) = parsed(&[
            "-scheme",
            "App",
            "-destination",
            "platform=iOS Simulator,name=iPhone 17,OS=latest",
        ])
        .unwrap();
        assert_eq!(sdk, simulator);
        assert!(
            warnings[0].contains("'name=iPhone 17,OS=latest'"),
            "{warnings:?}"
        );
        // Xcode does not use it without a scheme, and says nothing.
        let (sdk, warnings) = parsed(&[
            "-target",
            "App",
            "-destination",
            "generic/platform=iOS Simulator",
        ])
        .unwrap();
        assert_eq!((sdk, warnings.len()), (None, 1));
        let code = |destination| {
            let result = parsed(&["-scheme", "App", "-destination", destination]);
            result.unwrap_err().1
        };
        assert_eq!(code("iPhone 17"), EXIT_USAGE);
        assert_eq!(code("generic/platform=tvOS"), EXIT_DESTINATION);
    }

    /// Measured with `xcodebuild -showBuildSettings` of Xcode 27.2, for a project with these
    /// names and this default, and no file for its scheme.
    #[test]
    fn the_configuration_is_the_one_that_xcode_chooses() {
        for (names, default, target, build, archive) in [
            (["Debug", "Release"], "Debug", "Debug", "Debug", "Release"),
            (["Debug", "Release"], "Nope", "Release", "Debug", "Release"),
            (["Alpha", "Beta"], "", "Alpha", "Alpha", "Alpha"),
            (["Alpha", "Beta"], "Beta", "Beta", "Beta", "Beta"),
            (["Zzz", "Debug"], "", "Zzz", "Debug", "Zzz"),
            (["Release", "Debug"], "", "Release", "Debug", "Release"),
        ] {
            let project = format!(
                r#"{{ objects = {{
                    P = {{ isa = PBXProject; buildConfigurationList = L; }};
                    L = {{ isa = XCConfigurationList; buildConfigurations = (A, B);
                           defaultConfigurationName = "{default}"; }};
                    A = {{ isa = XCBuildConfiguration; name = {}; }};
                    B = {{ isa = XCBuildConfiguration; name = {}; }};
                }}; rootObject = P; }}"#,
                names[0], names[1]
            );
            let project = PbxProject::parse(project.as_bytes()).unwrap();
            let chosen = |extra: &[&str]| {
                let mut list = vec!["-project", "/nonexistent/App.xcodeproj"];
                list.extend(extra);
                configuration_of(&project, &parse(&args(&list)).unwrap())
            };
            assert_eq!(chosen(&["-target", "App"]), target, "{names:?} {default}");
            assert_eq!(chosen(&["-scheme", "App"]), build, "{names:?} {default}");
            assert_eq!(
                chosen(&["-scheme", "App", "archive"]),
                archive,
                "{names:?} {default}"
            );
            assert_eq!(chosen(&["-configuration", "Own"]), "Own");
        }
    }

    /// Measured with `xcodebuild` of Xcode 27.2, for a script of a scheme whose app has the SDK
    /// `built` without a destination, or for the app itself.
    #[test]
    fn a_target_has_the_sdk_that_xcode_chooses() {
        const IOS: &str = "iphoneos iphonesimulator";
        const TV: &str = "appletvos appletvsimulator";
        let both = |other: &str| format!("{other} {IOS}");
        let (mac_and_ios, tv_and_ios) = (both("macosx"), both(TV));
        for (written, platforms, option, destination, built, expected) in [
            ("iphoneos", "", "", "", "iphoneos", "iphoneos"),
            ("iphonesimulator", "", "", "", "iphoneos", "iphoneos"),
            ("iphoneos", "", "", "", "iphonesimulator", "iphonesimulator"),
            ("iphoneos", "iphoneos", "", "iOS Simulator", "", "iphoneos"),
            ("iphoneos", "", "", "macOS", "iphoneos", "iphoneos"),
            ("iphonesimulator", "", "", "macOS", "iphoneos", "iphoneos"),
            ("auto", &mac_and_ios, "", "macOS", "iphoneos", "iphoneos"),
            ("auto", TV, "", "macOS", "iphoneos", "macosx"),
            ("auto", IOS, "", "", "iphoneos", "iphoneos"),
            ("auto", IOS, "", "iOS Simulator", "", "iphonesimulator"),
            // For another system.
            ("macosx", "", "", "", "iphoneos", "macosx"),
            ("macosx", "", "", "iOS Simulator", "", "macosx"),
            ("MacOSX", "", "", "", "iphoneos", "macosx"),
            ("nope", "", "", "iOS", "", "macosx"),
            ("driverkit", "", "", "", "iphoneos", "driverkit"),
            ("appletvos27.2", "", "", "", "iphoneos", "appletvos27.2"),
            (
                "appletvos",
                "",
                "",
                "",
                "iphonesimulator",
                "appletvsimulator",
            ),
            (
                "appletvsimulator",
                "",
                "",
                "",
                "iphoneos",
                "appletvsimulator",
            ),
            (
                "appletvos27.2",
                "",
                "",
                "iOS Simulator",
                "",
                "appletvsimulator27.2",
            ),
            ("watchos", "", "", "iOS Simulator", "", "watchsimulator"),
            ("xrsimulator", "", "", "iOS", "", "xros"),
            ("auto", TV, "", "", "", "appletvos"),
            ("auto", TV, "", "", "iphoneos", "macosx"),
            ("auto", TV, "", "iOS Simulator", "", "appletvsimulator"),
            ("auto", "macosx", "", "", "", "macosx"),
            ("auto", "macosx", "", "iOS", "", "macosx"),
            // For more systems, also iOS.
            ("macosx", &mac_and_ios, "", "", "iphoneos", "iphoneos"),
            (
                "macosx",
                &mac_and_ios,
                "",
                "iOS Simulator",
                "",
                "iphonesimulator",
            ),
            (
                "macosx",
                &mac_and_ios,
                "macosx",
                "iOS Simulator",
                "",
                "iphonesimulator",
            ),
            ("macosx", &mac_and_ios, "macosx", "", "", "macosx"),
            ("appletvos", &tv_and_ios, "", "", "", "iphoneos"),
            ("appletvos", &tv_and_ios, "", "", "iphoneos", "iphoneos"),
            // With `-sdk` or `SDKROOT=`.
            ("iphoneos", "", "macosx", "", "", "macosx"),
            ("iphoneos", "", "macosx", "iOS Simulator", "", "macosx"),
            (
                "iphoneos",
                "",
                "appletvos",
                "iOS Simulator",
                "",
                "appletvos",
            ),
            (
                "macosx",
                "",
                "iphoneos",
                "iOS Simulator",
                "",
                "iphonesimulator",
            ),
            ("iphoneos", "", "iphonesimulator", "", "", "iphonesimulator"),
        ] {
            let settings = [("SDKROOT", written), ("SUPPORTED_PLATFORMS", platforms)];
            let settings = settings.map(|(name, value)| (name.to_string(), value.to_string()));
            let settings = ResolvedSettings {
                settings: BTreeMap::from(settings),
                ..ResolvedSettings::default()
            };
            let setting = format!("SDKROOT={option}");
            let options = match option.is_empty() {
                true => vec![vec![]],
                false => vec![vec!["-sdk", option], vec![setting.as_str()]],
            };
            for option in options {
                let mut list = args(&["-project", "A", "-scheme", "S"]);
                list.extend(args(&option));
                if !destination.is_empty() {
                    let platform = format!("generic/platform={destination}");
                    list.extend(args(&["-destination", &platform]));
                }
                let built = Some(built).filter(|it| !it.is_empty());
                let sdk = sdk_of(&parse(&list).unwrap(), &settings, built);
                assert_eq!(sdk, expected, "{written} {platforms} {list:?} {built:?}");
            }
        }
    }

    #[test]
    fn a_build_is_only_for_ios() {
        let sdk = |written: &str, platforms: &str, options: &[&str]| {
            let settings = [("SDKROOT", written), ("SUPPORTED_PLATFORMS", platforms)];
            let settings = settings.map(|(name, value)| (name.to_string(), value.to_string()));
            let settings = ResolvedSettings {
                target: "App".to_string(),
                settings: BTreeMap::from(settings),
                ..ResolvedSettings::default()
            };
            let list = [&["-project", "A", "-scheme", "S"], options].concat();
            sdk_of_build(&parse(&args(&list)).unwrap(), &settings)
        };
        let simulator = ["-destination", "generic/platform=iOS Simulator"];
        assert_eq!(sdk("iphoneos", "", &simulator), Ok("iphonesimulator"));
        assert_eq!(sdk("auto", "macosx iphoneos", &[]), Ok("iphoneos"));
        // The file with these settings can be one that a script writes.
        assert_eq!(sdk("", "", &simulator), Ok("iphonesimulator"));
        assert_eq!(sdk("auto", "", &[]), Ok("iphoneos"));
        let of_mac = ["-destination", "platform=macOS"];
        for (written, platforms, options, expected) in [
            ("macosx", "", &[][..], "macosx"),
            ("auto", "macosx", &[], "macosx"),
            ("auto", "appletvos", &simulator, "appletvsimulator"),
            ("iphoneos", "", &of_mac, "macosx"),
            (
                "iphoneos",
                "",
                &[&["-sdk", "macosx"], &simulator[..]].concat(),
                "macosx",
            ),
            ("iphoneos", "", &["SDKROOT="], "macosx"),
        ] {
            let error = sdk(written, platforms, options).unwrap_err();
            let message = format!(
                "paron builds only for iOS, not for the SDK '{expected}' (in target 'App')"
            );
            assert_eq!(
                (error.0, error.1),
                (message, EXIT_USAGE),
                "{written} {options:?}"
            );
        }
    }

    #[test]
    fn the_sdk_can_be_a_folder() {
        let folder = std::env::temp_dir().join(format!("paron_sdk_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.display().to_string();
        let sdk =
            |name: &str| parse(&args(&["-project", "A", "-sdk", name])).map(|it| it.sdk_option);
        let missing = |name: &str| no_sdk(name);
        assert_eq!(sdk(&path), Err(missing(&path)));
        let settings = r#"{"CanonicalName": "iphoneos27.2", "Version": "27.2"}"#;
        std::fs::write(folder.join("SDKSettings.json"), settings).unwrap();
        assert_eq!(sdk(&path), Ok(Some("iphoneos27.2".to_string())));
        assert_eq!(sdk("MacOSX"), Err(missing("MacOSX")));
        assert_eq!(missing("MacOSX").0, "SDK \"MacOSX\" cannot be located.");
        assert_eq!(missing("MacOSX").1, EXIT_USAGE);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// As with Xcode 27.2.
    #[test]
    fn a_scheme_builds_the_app_that_it_starts() {
        let folder = std::env::temp_dir().join(format!("paron_launched_{}", std::process::id()));
        let schemes = folder.join("App.xcodeproj/xcshareddata/xcschemes");
        std::fs::create_dir_all(&schemes).unwrap();
        let text = |entries: &[(&str, &str)], launched: &str| {
            let reference = |target: &str| {
                format!(
                    "<BuildableReference BlueprintName=\"{target}\" \
                     ReferencedContainer=\"container:App.xcodeproj\"/>"
                )
            };
            let entries = entries.iter().map(|(target, is_built)| {
                let actions = ["Running", "Testing", "Profiling", "Archiving", "Analyzing"];
                let actions = actions.map(|it| format!("buildFor{it}=\"{is_built}\""));
                let actions = actions.join(" ");
                let target = reference(target);
                format!("<BuildActionEntry {actions}>{target}</BuildActionEntry>")
            });
            let entries: String = entries.collect();
            let launched = match launched {
                "" => String::new(),
                name => {
                    let target = reference(name);
                    format!("<BuildableProductRunnable>{target}</BuildableProductRunnable>")
                }
            };
            format!(
                "<Scheme><BuildAction><BuildActionEntries>{entries}</BuildActionEntries>\
                 </BuildAction><LaunchAction buildConfiguration=\"Debug\">{launched}\
                 </LaunchAction></Scheme>"
            )
        };
        let path = folder.join("App.xcodeproj");
        let project = r#"{ objects = {
            P = { isa = PBXProject; targets = (A, B); };
            A = { isa = PBXNativeTarget; name = App; };
            B = { isa = PBXNativeTarget; name = Tool; };
        }; rootObject = P; }"#;
        std::fs::write(path.join("project.pbxproj"), project).unwrap();
        let (project, _) = crate::xcproj::open(&path).unwrap();
        let path = path.to_str().unwrap();
        for (entries, launched, build, archive) in [
            (&[][..], "App", &["App"][..], &["App"][..]),
            (&[], "", &[], &[]),
            (
                &[("Tool", "YES")],
                "App",
                &["Tool", "App"],
                &["Tool", "App"],
            ),
            (&[("Tool", "NO")], "App", &["App"], &["App"]),
            (&[("App", "NO")], "App", &["App"], &[]),
            (&[("App", "NO")], "", &[], &[]),
            (&[("Gone", "YES")], "App", &["App"], &["App"]),
            (&[("Tool", "NO")], "Gone", &[], &[]),
        ] {
            std::fs::write(schemes.join("S.xcscheme"), text(entries, launched)).unwrap();
            for (action, expected) in [("build", build), ("clean", build), ("archive", archive)] {
                let list = args(&[action, "-project", path, "-scheme", "S"]);
                let targets = targets_of(&project, &parse(&list).unwrap());
                let targets = match targets {
                    Ok(targets) => targets.into_iter().map(|(_, name)| name).collect(),
                    Err(error) => {
                        assert_eq!(error.1, EXIT_NO_PROJECT);
                        Vec::new()
                    }
                };
                assert_eq!(targets, expected, "{entries:?} {launched} {action}");
            }
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_scheme_names_the_configuration_of_each_action() {
        let folder = std::env::temp_dir().join("paron_scheme_configuration");
        let _ = std::fs::remove_dir_all(&folder);
        let schemes = folder.join("App.xcodeproj/xcshareddata/xcschemes");
        std::fs::create_dir_all(&schemes).unwrap();
        std::fs::write(
            schemes.join("Own.xcscheme"),
            r#"<Scheme><LaunchAction buildConfiguration="Release">
               </LaunchAction><ArchiveAction buildConfiguration="Debug"></ArchiveAction></Scheme>"#,
        )
        .unwrap();
        let project = PbxProject::parse(
            br#"{ objects = {
                P = { isa = PBXProject; buildConfigurationList = L; };
                L = { isa = XCConfigurationList; buildConfigurations = (A, B); };
                A = { isa = XCBuildConfiguration; name = Debug; };
                B = { isa = XCBuildConfiguration; name = Release; };
            }; rootObject = P; }"#,
        )
        .unwrap();
        let path = folder.join("App.xcodeproj").display().to_string();
        let chosen = |action| {
            let list = args(&["-project", &path, "-scheme", "Own", action]);
            configuration_of(&project, &parse(&list).unwrap())
        };
        assert_eq!(chosen("build"), "Release");
        assert_eq!(chosen("archive"), "Debug");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_setting_with_a_condition_is_refused() {
        // Xcode makes `iphoneos*]=x` the value of `A`, without a message.
        let error = parse(&args(&["-project", "A", "A[sdk=iphoneos*]=x"])).unwrap_err();
        assert!(error.0.contains("A[sdk=iphoneos*]=x"), "got {error}");
    }

    #[test]
    fn a_pbxproj_path_is_accepted_directly() {
        let parsed = parse(&args(&["-project", "A.xcodeproj/project.pbxproj"])).expect("parse");
        assert_eq!(parsed.project, PathBuf::from("A.xcodeproj/project.pbxproj"));
    }

    #[test]
    fn missing_project_and_unknown_flags_are_errors() {
        parse(&args(&["build"])).unwrap_err();
        parse(&args(&["-project"])).unwrap_err();
        let err = parse(&args(&["-project", "A", "-toolchain", "Other", "build"])).unwrap_err();
        assert!(err.0.contains("-toolchain"), "got {err}");
    }

    #[test]
    fn an_archive_has_exactly_one_app() {
        let folder = std::env::temp_dir().join(format!("paron_apps_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let error = only_app(&folder).unwrap_err();
        assert!(error.0.contains("no app bundle"), "{error}");
        std::fs::create_dir(folder.join("One.app")).unwrap();
        assert_eq!(only_app(&folder), Ok(folder.join("One.app")));
        std::fs::create_dir(folder.join("Two.app")).unwrap();
        let error = only_app(&folder).unwrap_err();
        assert_eq!(error.0, "the scheme makes 2 apps");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_scheme_has_other_targets_for_an_archive() {
        let folder = std::env::temp_dir().join(format!("paron_entries_{}", std::process::id()));
        let schemes = folder.join("App.xcodeproj/xcshareddata/xcschemes");
        std::fs::create_dir_all(&schemes).unwrap();
        let entry = |target: &str, running: &str, archiving: &str| {
            format!(
                "<BuildActionEntry buildForRunning=\"{running}\" buildForArchiving=\"{archiving}\">\
                 <BuildableReference BlueprintName=\"{target}\" \
                 ReferencedContainer=\"container:App.xcodeproj\"/></BuildActionEntry>"
            )
        };
        let text = format!(
            "<Scheme><BuildAction><BuildActionEntries>{}{}</BuildActionEntries></BuildAction></Scheme>",
            entry("Tool", "YES", "NO"),
            entry("App", "NO", "YES")
        );
        std::fs::write(schemes.join("All.xcscheme"), text).unwrap();
        let project = folder.join("App.xcodeproj");
        let project = project.to_str().unwrap();
        let targets = |action: &str| {
            let invocation = parse(&args(&[action, "-project", project, "-scheme", "All"]));
            let invocation = invocation.unwrap();
            let mut all = targets_of_scheme(&invocation);
            all.retain(|it| is_for_action(&invocation, it));
            all.into_iter().map(|it| it.name).collect::<Vec<_>>()
        };
        assert_eq!(targets("build"), ["Tool"]);
        assert_eq!(targets("archive"), ["App"]);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_workspace_needs_a_scheme_and_no_target() {
        let parse = |more: &[&str]| {
            let start = ["-workspace", "App.xcworkspace"];
            parse(&args(&[&start, more].concat()))
        };
        // The messages of Xcode 27.2.
        for (more, message) in [
            (
                &["-project", "App.xcodeproj"][..],
                "You cannot specify both an Xcode project and a workspace.",
            ),
            (
                &["-target", "App"],
                "You cannot specify targets with a workspace.",
            ),
            (
                &["clean"],
                "If you specify a workspace then you must also specify a scheme.  Use -list to \
                 see the schemes in this workspace.",
            ),
        ] {
            let error = parse(more).unwrap_err();
            assert_eq!((error.0.as_str(), error.1), (message, EXIT_USAGE));
        }
        parse(&["-list"]).unwrap();
        let parsed = parse(&["-scheme", "App"]).unwrap();
        assert_eq!(parsed.workspace, Some("App.xcworkspace".into()));
    }

    #[test]
    fn scheme_and_derived_data_path_are_accepted() {
        let parsed = parse(&args(&[
            "-project",
            "A.xcodeproj",
            "-scheme",
            "App",
            "-destination",
            "generic/platform=iOS",
            "-derivedDataPath",
            "/tmp/dd",
            "build",
        ]))
        .expect("parse");
        assert_eq!(parsed.scheme.as_deref(), Some("App"));
        assert_eq!(parsed.derived_data, Some(PathBuf::from("/tmp/dd")));
        assert_eq!(parsed.target, None);
    }

    #[test]
    fn version_needs_no_project() {
        let parsed = parse(&args(&["-version"])).expect("parse");
        assert_eq!(parsed.action, Action::Version);
    }

    #[test]
    fn products_go_beside_the_project_or_the_workspace() {
        let folder = |line: &str| {
            let line: Vec<&str> = line.split(' ').collect();
            parse(&args(&line)).unwrap().build_dir()
        };
        let here = Path::new("/work/.build");
        assert_eq!(folder("-project /work/App.xcodeproj"), here);
        assert_eq!(folder("-project /work/App.xcodeproj/project.pbxproj"), here);
        assert_eq!(folder("-workspace /work/All.xcworkspace -scheme App"), here);
        assert_eq!(folder("-project App.xcodeproj"), Path::new(".build"));
        assert_eq!(
            folder("-project /work/App.xcodeproj -derivedDataPath /tmp/dd"),
            Path::new("/tmp/dd")
        );
    }
}
