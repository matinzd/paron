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
use crate::scheme::Scheme;
use crate::settings::{Install, ResolvedSettings, Scope};
use crate::swift_build::{Folders, sdk_name};

mod package;
mod scripts;
mod xcframework;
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
    /// Make an XCFramework, with the options for that.
    CreateXcframework(Vec<String>),
}

/// A parsed `xcodebuild` invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    /// For a workspace, this is empty until the scheme says which of its projects it is.
    pub project: PathBuf,
    /// `-workspace`.
    pub workspace: Option<PathBuf>,
    /// The folder of a Swift package that has no project. `project` is empty until the scheme says
    /// what to build.
    pub package: Option<PathBuf>,
    /// The project or workspace that has the file of the scheme, when that is not `project`.
    pub scheme_folder: Option<PathBuf>,
    pub target: Option<String>,
    pub configuration: Option<String>,
    pub sdk: Option<String>,
    /// Whether `-sdk` or `SDKROOT=` is there, which count for each target.
    pub has_sdk_option: bool,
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
}

/// The exit codes `xcodebuild` uses, measured against Xcode 27.2. They are the
/// ones `sysexits.h` names.
///
/// A bad option, an option with no value, or an SDK that is not there.
const EXIT_USAGE: i32 = 64;
/// An unknown action, target or scheme, or a build that failed.
const EXIT_FAILED: i32 = 65;
/// No project, or one that does not exist. Also a scheme that has nothing for the action.
const EXIT_NO_PROJECT: i32 = 66;
/// A destination that is not there.
const EXIT_DESTINATION: i32 = 70;
/// A project that is there and cannot be read.
const EXIT_UNREADABLE: i32 = 74;
/// An archive that cannot be written.
const EXIT_NO_ARCHIVE: i32 = 70;
/// A script of the scheme stopped an archive.
const EXIT_INTERRUPTED: i32 = 75;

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
    let mut sdk = None;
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
    let mut warnings = Vec::new();
    // For the packages of a project.
    let has_sandbox = cfg!(target_os = "macos");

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
            "-sdk" => sdk = Some(value()?),
            "--sdk-root" => sdk_root = Some(value()?.into()),
            "--identity" => identity = Some(value()?),
            "--profile" => profile = Some(value()?.into()),
            "--certificate-chain" => certificate_chain = Some(value()?.into()),
            "--team" => team = Some(value()?),
            "-scheme" => scheme = Some(value()?),
            "-derivedDataPath" => derived_data = Some(value()?.into()),
            "-archivePath" | "--archive-path" => {
                // An empty one counts as none.
                archive_path = Some(value()?).filter(|it| !it.is_empty()).map(Into::into);
            }
            "--ipa" => ipa_path = Some(value()?.into()),
            "-destination" => destinations.push(value()?),
            "-quiet" => quiet = true,
            // What Paron does anyway: nothing asks for a trust in macros and plug-ins, and targets
            // are built at the same time.
            "-skipMacroValidation" | "-skipPackagePluginValidation" | "-parallelizeTargets" => {}
            "-disableAutomaticPackageResolution" | "-onlyUsePackageVersionsFromResolvedFile" => {
                warnings.push(format!(
                    "{arg} does nothing: a package without a version in Package.resolved gets one"
                ));
            }
            "-version" => action = Some(Action::Version),
            "-create-xcframework" => {
                action = Some(Action::CreateXcframework(iter.by_ref().cloned().collect()));
            }
            "-list" => action = Some(Action::List),
            "-showBuildSettings" => action = Some(Action::ShowBuildSettings),
            "build" => action = Some(Action::Build),
            "clean" => action = Some(Action::Clean),
            "archive" => action = Some(Action::Archive),
            "-IDEPackageSupportDisableManifestSandbox=YES" if !has_sandbox => {}
            "-IDEPackageSupportDisablePluginExecutionSandbox=YES" if !has_sandbox => {}
            // Another preference of Xcode. Its `xcodebuild` takes each name, also an unknown one.
            // With two dashes it can be an option of Paron, such as `--team=ABC`.
            other if other.starts_with('-') && !other.starts_with("--") && other.contains('=') => {
                warnings.push(format!("the preference '{other}' does nothing"));
            }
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

    // As in Xcode, `-sdk` is stronger than `SDKROOT=`.
    let mut sdk = sdk.or(settings.remove("SDKROOT"));
    let has_sdk_option = sdk.is_some();
    let mut destinations = destinations.iter();
    if let Some(destination) = destinations.next() {
        // As in Xcode, it is stronger than `-sdk`, and does nothing without a scheme.
        if scheme.is_some() && target.is_none() {
            sdk = sdk_of_destination(destination, &mut warnings)?.or(sdk);
        } else {
            warnings.push("-destination does nothing without -scheme".to_string());
        }
    }
    for left_out in destinations {
        warnings.push(format!(
            "only the first -destination is built, not '{left_out}'"
        ));
    }

    // These need no project.
    if let Some(action @ (Action::Version | Action::CreateXcframework(_))) = action {
        return Ok(Invocation {
            project: PathBuf::new(),
            workspace: None,
            package: None,
            scheme_folder: None,
            target,
            configuration,
            sdk,
            has_sdk_option,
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
            action,
            warnings,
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
    let mut package = None;
    if project.is_none() {
        package = package::find(Path::new("."));
        project = package.as_ref().map(|_| PathBuf::new());
    }
    let project = project.ok_or_else(|| Failure("no -project given".into(), EXIT_NO_PROJECT))?;
    Ok(Invocation {
        project,
        workspace,
        package,
        scheme_folder: None,
        target,
        configuration,
        sdk,
        has_sdk_option,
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
    })
}

impl Invocation {
    /// The project or workspace that the scheme is in.
    fn scheme_folder(&self) -> &Path {
        self.scheme_folder.as_deref().unwrap_or(&self.project)
    }

    /// What the file of the scheme says. Without a file, the scheme is a target with its name.
    fn scheme(&self) -> Option<Scheme> {
        crate::scheme::load(self.scheme_folder(), self.scheme.as_deref()?)
    }

    /// A target is stronger than a scheme.
    fn builds_scheme(&self) -> bool {
        self.scheme.is_some() && self.target.is_none()
    }

    /// The name of the folder for an archive: the scheme, or else the target.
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
        if let Some(package) = &self.package {
            return package.join(".build");
        }
        let container = self.workspace.as_deref();
        container
            .unwrap_or(self.project_folder())
            .with_file_name(".build")
    }

    /// The folder `App.xcodeproj` or `App.xcworkspace` that the paths in the scheme start from.
    fn container_of_scheme(&self) -> &Path {
        let folder = self.scheme_folder();
        match folder.is_dir() {
            true => folder,
            false => self.project_folder(),
        }
    }

    /// The scheme, when it says what to build.
    fn used_scheme(&self) -> Option<Scheme> {
        self.scheme().filter(|_| self.target.is_none())
    }

    /// Find the project for the scheme when there is no `-project`.
    fn open_container(&mut self) -> Result<(), Failure> {
        if let Some(workspace) = self.workspace.clone() {
            return self.open_workspace(&workspace);
        }
        if let Some(package) = &self.package {
            let project = package::write_project(package, self)?;
            self.project = project.join("project.pbxproj");
        }
        Ok(())
    }

    /// Find the scheme in the workspace, and take the project of its first target.
    fn open_workspace(&mut self, workspace: &Path) -> Result<(), Failure> {
        let (_, projects) = projects_of(workspace)?;
        let name = self.scheme.as_deref().unwrap_or_default();
        let workspace = absolute(workspace)?;
        let mut folders = std::iter::once(&workspace).chain(&projects);
        let folder = folders.find(|it| crate::scheme::load(it, name).is_some());
        let project = match folder {
            Some(folder) => {
                self.scheme_folder = Some(folder.clone());
                // Any entry: a scheme can have targets that are not for this action.
                let targets = targets_of_scheme(self, |_| true);
                let project = targets.into_iter().next().map(|(project, _)| project);
                // One with nothing to build has its error later, as it is there.
                project.or_else(|| projects.first().cloned())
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
    // Without a slash at the end, which hides that it is a link.
    let mut path: PathBuf = Path::new(value).components().collect();
    // Xcode follows a link that is the project, but not one that a workspace names.
    if path.is_symlink() {
        path = crate::xcproj::real(&path).unwrap_or(path);
    }
    if path.extension().and_then(|e| e.to_str()) == Some("xcodeproj") {
        return path.join("project.pbxproj");
    }
    path
}

/// Whether the action builds an entry of a scheme.
fn is_for_action(invocation: &Invocation, entry: &crate::scheme::BuildEntry) -> bool {
    match invocation.action {
        Action::Archive => entry.build_for_archiving,
        _ => entry.build_for_running,
    }
}

/// The target when no file of a scheme says it: `-target`, else the one with the name of the scheme,
/// else the project's single target.
fn resolve_target(project: &PbxProject, invocation: &Invocation) -> Result<String, String> {
    match invocation
        .target
        .as_deref()
        .or(invocation.scheme.as_deref())
    {
        Some(name) => {
            let known = project
                .targets()
                .iter()
                .any(|t| t.string("name").as_deref() == Some(name));
            if !known {
                let available: Vec<String> = project
                    .targets()
                    .iter()
                    .filter_map(|t| t.string("name"))
                    .collect();
                return Err(format!(
                    "target '{name}' not found (available: {})",
                    available.join(", ")
                ));
            }
            Ok(name.to_string())
        }
        None => {
            let targets = project.targets();
            if targets.len() == 1 {
                targets[0]
                    .string("name")
                    .ok_or_else(|| "target has no name".to_string())
            } else {
                Err("multiple targets; specify -target".to_string())
            }
        }
    }
}

/// The configuration to build: `-configuration`, or the one that the scheme has for the action, or
/// the default of the project. Xcode also takes the default for a name that the project does not have.
fn configuration_of(project: &PbxProject, invocation: &Invocation) -> String {
    // What Xcode takes when a scheme does not say, or has no file.
    let usual = match invocation.action {
        Action::Archive => "Release",
        _ => "Debug",
    };
    let of_scheme = invocation.builds_scheme().then(|| {
        let name = configuration_of_scheme(invocation);
        name.unwrap_or_else(|| usual.to_string())
    });
    let named = invocation.configuration.clone().or(of_scheme);
    let chosen = project.configuration_for(named.as_deref());
    chosen.or(named).unwrap_or_else(|| "Debug".to_string())
}

/// The configuration that the file of the scheme names for the action.
fn configuration_of_scheme(invocation: &Invocation) -> Option<String> {
    let scheme = invocation.scheme().unwrap_or_default();
    match invocation.action {
        Action::Archive => scheme.archive_configuration,
        _ => scheme.launch_configuration,
    }
}

/// The name that Xcode gives to its engine for all projects of the build. With a scheme, it is a
/// name that the project can be without. With a target there is none then, or when nobody named one.
fn named_configuration(project: &PbxProject, invocation: &Invocation) -> Option<String> {
    let named = invocation.configuration.clone();
    if invocation.builds_scheme() {
        let named = named.or_else(|| configuration_of_scheme(invocation));
        Some(named.unwrap_or_else(|| configuration_of(project, invocation)))
    } else {
        named.filter(|name| project.configuration_names().contains(name))
    }
}

/// What to say when the project does not have the configuration of the command line, and when its
/// packages go to another folder than its own products.
fn configuration_warnings(project: &PbxProject, invocation: &Invocation) -> Vec<String> {
    let mut warnings = Vec::new();
    let used = configuration_of(project, invocation);
    let name = &project.name;
    if let Some(given) = invocation.configuration.as_ref().filter(|it| **it != used) {
        warnings.push(format!(
            "the project {name} has no configuration '{given}', so this takes its default, '{used}'"
        ));
    }
    // Packages take the name of the build, and are built as `Release` when it has none.
    let of_packages = named_configuration(project, invocation).unwrap_or("Release".into());
    if of_packages != used && crate::pif::uses_packages(project) {
        warnings.push(format!(
            "this builds the packages of {name} as '{of_packages}' and its targets as '{used}', so a \
             target may not find a package; '-configuration {used}' is for both"
        ));
    }
    warnings
}

/// Read the project of the invocation. Returns its file too.
fn open_project(invocation: &Invocation) -> Result<(PathBuf, PbxProject), Failure> {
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

    if let Action::CreateXcframework(options) = &invocation.action {
        return match xcframework::create(options) {
            Ok(path) => {
                println!(
                    "xcframework successfully written out to: {}",
                    path.display()
                );
                0
            }
            Err(error) => {
                eprintln!("error: {error}");
                xcframework::EXIT_FAILED
            }
        };
    }

    // -version is answered without touching a project.
    if invocation.action == Action::Version {
        println!("paron {}", env!("CARGO_PKG_VERSION"));
        println!("Build version paron-{}", env!("CARGO_PKG_VERSION"));
        return 0;
    }

    let is_list = invocation.action == Action::List;
    let (opened, is_done) = match (&invocation.workspace, &invocation.package) {
        (Some(workspace), _) if is_list => (list_workspace(workspace), true),
        (_, Some(package)) if is_list => (package::list(package, &invocation), true),
        _ => (invocation.open_container(), false),
    };
    if let Err(e) = opened {
        eprintln!("xcodebuild: error: {e}");
        return e.1;
    }
    if is_done {
        return 0;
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

    if is_of_build {
        for warning in configuration_warnings(&project, &invocation) {
            eprintln!("paron: warning: {warning}");
        }
    }

    match invocation.action {
        // Handled above, before the project is read.
        Action::Version | Action::CreateXcframework(_) => 0,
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
        Action::Clean => {
            for warning in scheme_warnings(&invocation) {
                eprintln!("paron: warning: {warning}");
            }
            // The folder can have more in it, such as an archive.
            let build_dir = invocation.build_dir().join("Build");
            match std::fs::remove_dir_all(&build_dir) {
                Ok(()) => {
                    if !invocation.quiet {
                        println!("** CLEAN SUCCEEDED **");
                    }
                    0
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    if !invocation.quiet {
                        println!("** CLEAN SUCCEEDED **");
                    }
                    0
                }
                Err(e) => {
                    eprintln!(
                        "xcodebuild: error: cannot clean {}: {e}",
                        build_dir.display()
                    );
                    EXIT_FAILED
                }
            }
        }
    }
}

/// The first target of the invocation that is in its project, and the settings of its build.
fn settings_to_show(
    project: &PbxProject,
    invocation: &Invocation,
) -> Result<(String, ResolvedSettings), Failure> {
    let targets = targets_of(project, invocation)?;
    let folder = invocation.project_folder().canonicalize().ok();
    let own = targets.iter().find(|it| it.0.canonicalize().ok() == folder);
    let Some((_, target)) = own else {
        let message = "the targets of the scheme are in other projects";
        return Err(Failure(message.to_string(), EXIT_FAILED));
    };
    let target = target.clone();
    let (settings, _) = settings_of_target(project, invocation, &target, false)?;
    Ok((target, settings))
}

/// The settings of a target in the project of the invocation, and its platform.
/// `is_for_scheme` is whether they are for the scripts of a scheme.
fn settings_of_target(
    project: &PbxProject,
    invocation: &Invocation,
    target: &str,
    is_for_scheme: bool,
) -> Result<(ResolvedSettings, &'static str), Failure> {
    let named = [(PathBuf::new(), target.to_string())];
    let settings = settings_of_build(project, invocation, &named)?;
    let sdk = sdk_of_build(invocation, settings.as_ref())?;
    let found = installed_sdk(invocation, sdk).map_err(|error| Failure(error, EXIT_FAILED))?;
    let settings = settings_with_sdk(
        project,
        invocation,
        target,
        is_for_scheme,
        sdk,
        found.as_ref(),
    )?;
    Ok((settings, sdk))
}

/// The SDK for a platform.
fn installed_sdk(invocation: &Invocation, platform: &str) -> Result<Option<IosSdk>, String> {
    let root = invocation.sdk_root.as_deref();
    match platform {
        "iphonesimulator" => IosSdk::discover_simulator(root),
        _ => IosSdk::discover(root),
    }
}

/// [`settings_of_target`] for the platform `sdk`. Without the SDK in `found`, the settings that do
/// not need it are still right.
fn settings_with_sdk(
    project: &PbxProject,
    invocation: &Invocation,
    target: &str,
    is_for_scheme: bool,
    sdk: &'static str,
    found: Option<&IosSdk>,
) -> Result<ResolvedSettings, Failure> {
    let configuration = &configuration_of(project, invocation);
    let build_dir = invocation.build_dir();
    let folder = format!("{configuration}-{sdk}");
    let made = absolute(&build_dir)?.join("Build");
    let folders = Folders::new(&made, invocation.archive_name(target));
    let objects = folders.intermediates;
    let temporary = objects.join(format!("{}.build", project.name));
    let temporary = temporary.join(&folder).join(format!("{target}.build"));
    let mut scope = Scope {
        overrides: invocation.settings.clone(),
        temporary_dir: Some(temporary),
        is_for_scheme,
        ..Scope::new(
            &absolute(&project.directory(&crate::xcproj::base_dir(&invocation.project)))?,
            &folders.products.join(folder),
            sdk,
            found,
        )
    };
    let resolve = |scope: &Scope| {
        let settings = project.resolve_settings_in(target, configuration, scope);
        settings.map_err(|error| Failure(error.to_string(), EXIT_FAILED))
    };
    if invocation.action == Action::Archive {
        // The settings that choose the folder can use the others of an archive.
        let install = Install::new(folders.installed, &objects, sdk);
        scope.install = Some(install.clone());
        scope.install = Some(install.for_target(&resolve(&scope)?));
    }
    resolve(&scope)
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

/// If the build signs one of its targets. The settings can turn the signature off.
fn is_signed(
    project: &PbxProject,
    invocation: &Invocation,
    request: &crate::swift_build::Request,
) -> bool {
    let platform = crate::swift_build::name_of_sdk(request);
    // `wrong_sdks` says what is wrong with one that cannot be read.
    let sdk = installed_sdk(invocation, platform).ok().flatten();
    let is_allowed = |(_, target): &(PathBuf, String)| {
        let target_object = project.target(target);
        target_object.is_some_and(|it| it.isa == "PBXNativeTarget")
            && settings_with_sdk(project, invocation, target, false, platform, sdk.as_ref())
                .is_ok_and(|it| it.non_empty("CODE_SIGNING_ALLOWED") != Some("NO"))
    };
    !crate::swift_build::has_empty_identity(request.settings)
        && request.targets.iter().any(is_allowed)
}

/// The files that the signature needs and that cannot be read, also the certificate with its
/// password, each one line. The signature is the last step of a build, which is late to find out.
fn unreadable_signing_files(
    project: &PbxProject,
    invocation: &Invocation,
    request: &crate::swift_build::Request,
) -> Vec<String> {
    let signing = request.signing;
    let identity = signing.identity.as_ref().map(|it| &it.p12);
    let identity_option = match invocation.identity {
        Some(_) => "--identity",
        None => "PARON_IDENTITY",
    };
    // An app for the simulator has no profile, and only a certificate has a chain.
    let profile = signing.profile.as_ref().filter(|_| !request.simulator);
    let chain = signing
        .certificate_chain
        .as_ref()
        .filter(|_| identity.is_some());
    let files = [
        (identity_option, identity),
        ("--profile", profile),
        ("--certificate-chain", chain),
    ];
    let problem = |(option, file): (&str, Option<&PathBuf>)| {
        let file = file?;
        let error = std::fs::read(file).err()?;
        let file = file.display();
        Some(format!("cannot read the file of {option}, {file}: {error}"))
    };
    let mut problems: Vec<_> = files.into_iter().filter_map(problem).collect();
    let identity = signing.identity.as_ref();
    let identity = identity.filter(|it| std::fs::read(&it.p12).is_ok());
    let error = identity.and_then(|it| crate::sign::identity_subjects(it).err());
    problems.extend(error.map(|it| it.to_string()));
    if problems.is_empty() || !is_signed(project, invocation, request) {
        return Vec::new();
    }
    problems
}

/// The targets of the scheme that are `wanted`, each with its project. As in Xcode, one that is
/// gone is left out.
fn targets_of_scheme(
    invocation: &Invocation,
    wanted: impl Fn(&crate::scheme::BuildEntry) -> bool,
) -> Vec<(PathBuf, String)> {
    let folder = invocation.container_of_scheme();
    let entries = invocation
        .scheme()
        .into_iter()
        .flat_map(|it| it.build_entries);
    let mut projects = BTreeMap::new();
    let entries = entries.filter(|it| wanted(it));
    let targets = entries.filter_map(|entry| {
        let project = entry.project.map(|it| folder.with_file_name(it));
        // A project that has a new name can have the old one in its schemes.
        let project = project.filter(|it| it.is_dir());
        let project = project.unwrap_or_else(|| folder.to_path_buf());
        let read = projects
            .entry(project.clone())
            .or_insert_with(|| crate::xcproj::open(&project).ok());
        let Some((read, _)) = read else {
            return Some((project, entry.target.name?));
        };
        let name = entry.target.find(read)?.string("name")?;
        Some((project, name))
    });
    targets.collect()
}

/// The targets to build, each with its project: those of the scheme, or the one that is named.
fn targets_of(
    project: &PbxProject,
    invocation: &Invocation,
) -> Result<Vec<(PathBuf, String)>, Failure> {
    if let Some(scheme) = invocation.used_scheme() {
        let targets = targets_of_scheme(invocation, |entry| is_for_action(invocation, entry));
        if targets.is_empty() {
            let action = match invocation.action {
                Action::Archive => "archive",
                _ => "build",
            };
            let message = format!(
                "Scheme {} is not currently configured for the {action} action.",
                scheme.name
            );
            return Err(Failure(message, EXIT_NO_PROJECT));
        }
        return Ok(targets);
    }
    let target = resolve_target(project, invocation);
    let target = target.map_err(|it| Failure(it, EXIT_FAILED))?;
    Ok(vec![(invocation.project_folder().to_path_buf(), target)])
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
            // Xcode does not say it for a build that it does not start.
            if e.1 != EXIT_NO_PROJECT {
                eprintln!("** BUILD FAILED **");
            }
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
        let what = match (&invocation.workspace, &invocation.package) {
            (Some(workspace), _) => format!("workspace {}", name_of(workspace)),
            (None, Some(_)) => format!("workspace {}", project.name),
            (None, None) => format!("project {}", project.name),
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

/// The settings of the first target to build that is in `project`.
fn settings_of_build(
    project: &PbxProject,
    invocation: &Invocation,
    targets: &[(PathBuf, String)],
) -> Result<Option<ResolvedSettings>, Failure> {
    let scope = Scope {
        project_dir: project.directory(&crate::xcproj::base_dir(&invocation.project)),
        overrides: invocation.settings.clone(),
        ..Scope::default()
    };
    let configuration = configuration_of(project, invocation);
    let names = targets.iter().map(|(_, name)| name);
    let own = names.into_iter().find(|it| project.target(it).is_some());
    let settings = own.map(|target| project.resolve_settings_in(target, &configuration, &scope));
    let failed = |error| Failure(format!("resolve settings: {error}"), EXIT_FAILED);
    settings.transpose().map_err(failed)
}

/// The platform that Swift Build builds for.
fn sdk_of_build(
    invocation: &Invocation,
    settings: Option<&ResolvedSettings>,
) -> Result<&'static str, Failure> {
    let from_project = settings.and_then(|it| it.non_empty("SDKROOT"));
    let sdk = invocation.sdk.as_deref().or(from_project);
    let sdk = sdk.unwrap_or("iphoneos");
    let name = sdk_name(sdk);
    if name.starts_with("iphonesimulator") {
        return Ok("iphonesimulator");
    }
    // `auto` is what a project for more than one platform has.
    if name.starts_with("iphoneos") || name == "auto" {
        return Ok("iphoneos");
    }
    let message = format!("paron builds only for iOS, not for the SDK '{sdk}'");
    Err(Failure(message, EXIT_USAGE))
}

fn perform_build(
    project: &PbxProject,
    invocation: &Invocation,
) -> Result<crate::swift_build::Outcome, Failure> {
    for warning in scheme_warnings(invocation) {
        eprintln!("paron: warning: {warning}");
    }
    let scripts = scripts::of_build(project, invocation)?;
    for warning in &scripts.warnings {
        eprintln!("paron: warning: {warning}");
    }
    // They can write files that the build needs, also its settings.
    scripts::run_before(&scripts, invocation)?;
    let outcome = with_request(project, invocation, |request| {
        let mut problems = crate::swift_build::wrong_sdks(request);
        problems.extend(unreadable_signing_files(project, invocation, request));
        if !problems.is_empty() {
            return Err(problems.join("\n"));
        }
        let has_no_identity = !request.simulator && request.signing.identity.is_none();
        if has_no_identity && is_signed(project, invocation, request) {
            eprintln!(
                "paron: warning: no identity to sign with: a device does not start the app. Give \
                 one with --identity"
            );
        }
        crate::swift_build::build(request)
    });
    let is_good = outcome.as_ref().is_ok_and(|it| it.succeeded);
    match scripts::run_after(&scripts, is_good, invocation) {
        // The build has the first error.
        Err(error) if !is_good => eprintln!("xcodebuild: error: {error}"),
        done => done?,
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
    invocation.open_container()?;
    let (_, project) = open_project(&invocation)?;
    let mut warnings = scheme_warnings(&invocation);
    warnings.extend(configuration_warnings(&project, &invocation));
    let scripts = [
        scripts::of_build(&project, &invocation)?,
        scripts::of_archive(&project, &invocation)?,
    ];
    if scripts.iter().any(|it| !it.is_empty()) {
        let warning = "this check runs no script of the scheme, so a file of one can be missing";
        warnings.push(warning.to_string());
    }
    warnings.extend(scripts.into_iter().flat_map(|it| it.warnings));
    with_request(&project, &invocation, |request| {
        let names: Vec<&str> = request.targets.iter().map(|(_, it)| it.as_str()).collect();
        let title = format!("{} ({})", names.join(", "), request.configuration);
        let mut report = crate::swift_build::examine(request);
        let mut problems = crate::swift_build::wrong_sdks(request);
        problems.extend(unreadable_signing_files(&project, &invocation, request));
        report.errors.splice(..0, problems);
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

/// What this action leaves out of the scheme.
fn scheme_warnings(invocation: &Invocation) -> Vec<String> {
    let Some(scheme) = invocation.scheme() else {
        return Vec::new();
    };
    let is_archive = invocation.action == Action::Archive;
    let is_run = invocation.action != Action::Clean && invocation.target.is_none();
    let left_out = [
        ("build", scheme.build_scripts.is_some() && !is_run),
        (
            "archive",
            is_archive && scheme.archive_scripts.is_some() && !is_run,
        ),
    ];
    let left_out = left_out.into_iter().filter(|(_, is_there)| *is_there);
    left_out
        .map(|(action, _)| {
            let name = &scheme.name;
            format!("the scripts before and after the {action} do not run (in scheme '{name}')")
        })
        .collect()
}

/// Find out what to build, and do `work` with it.
fn with_request<T>(
    project: &PbxProject,
    invocation: &Invocation,
    work: impl FnOnce(&crate::swift_build::Request) -> Result<T, String>,
) -> Result<T, Failure> {
    let failed = |message: String| Failure(message, EXIT_FAILED);
    let targets = targets_of(project, invocation)?;
    let configuration = &configuration_of(project, invocation);
    let named_configuration = named_configuration(project, invocation);
    let settings = settings_of_build(project, invocation, &targets)?;
    let setting = |name| settings.as_ref().and_then(|it| it.non_empty(name));
    let sdk = sdk_of_build(invocation, settings.as_ref())?;
    let simulator = sdk == "iphonesimulator";
    let mut signing = sign_options(invocation, simulator, setting("DEVELOPMENT_TEAM"));
    if let (None, Some(identity)) = (&signing.team, &signing.identity) {
        // `unreadable_signing_files` says what is wrong with an identity that cannot be read.
        let subjects = crate::sign::identity_subjects(identity).ok();
        signing.team = subjects.map(|(_, team)| team);
    }
    let request = crate::swift_build::Request {
        project: match &invocation.workspace {
            Some(workspace) => workspace,
            None => invocation.project_folder(),
        },
        targets: &targets,
        configuration,
        named_configuration: named_configuration.as_deref(),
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
    };
    work(&request).map_err(failed)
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
            match e.1 {
                EXIT_INTERRUPTED => eprintln!("** ARCHIVE INTERRUPTED **"),
                EXIT_NO_ARCHIVE | EXIT_NO_PROJECT => {}
                _ => eprintln!("** ARCHIVE FAILED **"),
            }
            e.1
        }
    }
}

fn perform_archive(project: &PbxProject, invocation: &Invocation) -> Result<(), Failure> {
    let failed = |message: String| Failure(message, EXIT_FAILED);
    let scripts = scripts::of_archive(project, invocation)?;
    for warning in &scripts.warnings {
        eprintln!("paron: warning: {warning}");
    }
    let archived = build_for_archive(project, invocation)?;
    // They can change the app.
    scripts::run_for_archive(&scripts.before, "pre", None, invocation);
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
    let archive_path = absolute(&archive_path)?;
    // `CODE_SIGNING_ALLOWED = NO` leaves the app without a signature.
    let identity = archived.identity;
    let identity = identity.filter(|_| app.join("_CodeSignature").exists());
    // The certificate's name: the option itself carries the password.
    let signer = identity.map(|it| crate::sign::identity_subjects(&it));
    let signer = signer.transpose().map_err(|it| failed(it.to_string()))?;
    let (signing_identity, team) = signer.unzip();
    let info_plist = app.join("Info.plist");
    let for_a_device = plist_value(&info_plist, "DTPlatformName").as_deref() == Some("iphoneos");
    if for_a_device && plist_value(&info_plist, "DTXcode").is_none() {
        eprintln!(
            "paron: warning: the SDK does not say which Xcode it is from, and the App Store can \
             refuse an app without that. Make the SDK again with `paron sdk pack` on a Mac"
        );
    }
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
    let written = crate::archive::write_archive(app, &archive_path, &properties);
    if written.is_ok() {
        println!("    Archive {}", archive_path.display());
    }
    // They run without an archive too, and then get no place of one.
    let place = written.is_ok().then_some(archive_path.as_path());
    scripts::run_for_archive(&scripts.after, "post", place, invocation);
    written.map_err(|e| Failure(e.to_string(), EXIT_NO_ARCHIVE))?;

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
                package: None,
                scheme_folder: None,
                target: Some("App".into()),
                configuration: Some("Release".into()),
                sdk: Some("iphoneos".into()),
                has_sdk_option: true,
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
            }
        );
    }

    /// A script of Expo has the first two.
    #[test]
    fn a_preference_of_xcode_does_not_stop_the_build() {
        let with = |option| parse(&args(&["-project", "App.xcodeproj", option]));
        for option in [
            "-IDEPackageSupportDisableManifestSandbox=YES",
            "-IDEPackageSupportDisablePluginExecutionSandbox=YES",
        ] {
            let warnings = with(option).unwrap().warnings;
            assert_eq!(warnings.is_empty(), !cfg!(target_os = "macos"));
        }
        assert_eq!(
            with("-IDEBuildingContinueBuildingAfterErrors=YES")
                .unwrap()
                .warnings,
            ["the preference '-IDEBuildingContinueBuildingAfterErrors=YES' does nothing"]
        );
        for option in ["-IDEBuildingContinueBuildingAfterErrors", "--team=ABC"] {
            let expected = Failure(format!("unsupported option '{option}'"), EXIT_USAGE);
            assert_eq!(with(option), Err(expected));
        }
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
        let bare = ["archive", "-project", "App.xcodeproj", "-archivePath", ""];
        assert_eq!(parse(&args(&bare)).expect("parse").archive_path, None);
        let bare = parse(&args(&bare[..3])).expect("parse");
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
            parsed.sdk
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
            parse(&args(&list)).map(|it| (it.sdk, it.warnings))
        };
        let simulator = Some("iphonesimulator".to_string());
        // As in Xcode, it is stronger than `-sdk`.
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
            for how in ["-target", "-scheme"] {
                let own = [how, "App", "-configuration", names[1]];
                assert_eq!(chosen(&own), names[1]);
                // Another case of the letters is another name.
                for unknown in ["Own", &names[1].to_lowercase()] {
                    let unknown = [how, "App", "-configuration", unknown];
                    assert_eq!(chosen(&unknown), target, "{names:?} {default}");
                }
            }
        }
    }

    /// Measured with builds of Xcode 27.2, by the folders and settings of a library and of packages.
    #[test]
    fn a_target_passes_no_unknown_configuration_to_the_other_projects() {
        let project = |default: &str, product: &str| {
            let text = format!(
                "{{ objects = {{
                    P = {{ isa = PBXProject; buildConfigurationList = L; }};
                    K = {{ isa = XCSwiftPackageProductDependency; productName = {product}; }};
                    L = {{ isa = XCConfigurationList; buildConfigurations = (A, B); }};
                    A = {{ isa = XCBuildConfiguration; name = DebugProd; }};
                    B = {{ isa = XCBuildConfiguration; name = {default}; }};
                }}; rootObject = P; }}"
            );
            PbxProject::parse(text.as_bytes()).unwrap()
        };
        let invocation = |how: &str, name: Option<&str>| {
            let mut list = vec!["-project", "/nonexistent/App.xcodeproj", how, "App"];
            list.extend(name.iter().flat_map(|name| ["-configuration", name]));
            parse(&args(&list)).unwrap()
        };
        let app = project("ReleaseProd", "Kit");
        let named = |how, name| named_configuration(&app, &invocation(how, name));
        let known = Some("ReleaseProd");
        assert_eq!(named("-target", known).as_deref(), known);
        assert_eq!(named("-scheme", known).as_deref(), known);
        assert_eq!(named("-target", Some("Debug")), None);
        assert_eq!(named("-scheme", Some("Debug")).as_deref(), Some("Debug"));
        assert_eq!(named("-target", None), None);

        let warnings = |project: &PbxProject, how, name| {
            configuration_warnings(project, &invocation(how, name)).len()
        };
        assert_eq!(warnings(&app, "-target", known), 0);
        assert_eq!(warnings(&app, "-target", None), 1);
        assert_eq!(warnings(&app, "-target", Some("Debug")), 2);
        assert_eq!(warnings(&app, "-scheme", None), 0);
        assert_eq!(warnings(&app, "-scheme", Some("Debug")), 2);
        let with_plug_in = project("ReleaseProd", r#""plugin:Lint""#);
        assert_eq!(warnings(&with_plug_in, "-target", None), 0);
        let usual = project("Release", "Kit");
        assert_eq!(warnings(&usual, "-target", None), 0);
        assert_eq!(warnings(&usual, "-target", Some("Nope")), 1);
        assert_eq!(warnings(&usual, "-scheme", Some("Nope")), 2);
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
        let text = "{ objects = {
            P = {isa = PBXProject; targets = (T0, T2, T1); };
            T0 = {isa = PBXLegacyTarget; name = Make; };
            T1 = {isa = PBXNativeTarget; name = App; };
            T2 = {isa = PBXNativeTarget; name = Tool; };
        }; rootObject = P; }";
        std::fs::write(folder.join("App.xcodeproj/project.pbxproj"), text).unwrap();
        let entry = |target: &str, running: &str, archiving: &str| {
            format!(
                "<BuildActionEntry buildForRunning=\"{running}\" buildForArchiving=\"{archiving}\">\
                 <BuildableReference {target} \
                 ReferencedContainer=\"container:App.xcodeproj\"/></BuildActionEntry>"
            )
        };
        let text = format!(
            "<Scheme><BuildAction><BuildActionEntries>{}{}{}</BuildActionEntries></BuildAction></Scheme>",
            entry("BlueprintName=\"Make\"", "YES", "YES"),
            entry("BlueprintName=\"Tool\"", "YES", "NO"),
            entry(
                "BlueprintIdentifier=\"T1\" BlueprintName=\"Tool\"",
                "NO",
                "YES"
            )
        );
        std::fs::write(schemes.join("All.xcscheme"), text).unwrap();
        let project = folder.join("App.xcodeproj");
        let project = project.to_str().unwrap();
        let targets = |action: &str| {
            let invocation = parse(&args(&[action, "-project", project, "-scheme", "All"]));
            let invocation = invocation.unwrap();
            let all = targets_of_scheme(&invocation, |entry| is_for_action(&invocation, entry));
            all.into_iter().map(|(_, name)| name).collect::<Vec<_>>()
        };
        assert_eq!(targets("build"), ["Make", "Tool"]);
        // The identifier is of App, and the name of Tool.
        assert_eq!(targets("archive"), ["Make", "App"]);

        // Xcode 27.1 and later can leave out the name of the target.
        let only_run = "<LaunchAction><BuildableProductRunnable><BuildableReference \
                        BlueprintIdentifier=\"T2\" ReferencedContainer=\"container:App.xcodeproj\"/>\
                        </BuildableProductRunnable></LaunchAction>";
        std::fs::write(
            schemes.join("All.xcscheme"),
            format!(
                "<Scheme>{}{only_run}</Scheme>",
                entry("BlueprintIdentifier=\"T1\"", "YES", "YES")
            ),
        )
        .unwrap();
        assert_eq!(targets("build"), ["App", "Tool"]);

        let gone = entry(
            "BlueprintIdentifier=\"T3\" BlueprintName=\"Gone\"",
            "YES",
            "YES",
        );
        std::fs::write(
            schemes.join("All.xcscheme"),
            format!("<Scheme>{gone}</Scheme>"),
        )
        .unwrap();
        let invocation = parse(&args(&["archive", "-project", project, "-scheme", "All"]));
        let (read, _) = crate::xcproj::open(&folder.join("App.xcodeproj")).unwrap();
        let error = targets_of(&read, &invocation.unwrap()).unwrap_err();
        let expected = "Scheme All is not currently configured for the archive action.";
        assert_eq!((error.0.as_str(), error.1), (expected, EXIT_NO_PROJECT));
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
