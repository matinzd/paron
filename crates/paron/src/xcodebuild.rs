//! An `xcodebuild`-compatible command surface.
//!
//! Xcode's tool is invoked as `xcodebuild -project Foo.xcodeproj -target Bar
//! -configuration Debug build`. We expose the same flags on `paron xcodebuild`
//! so existing scripts and muscle memory carry over, translating them onto the
//! project model, settings resolver, and executor.
//!
//! Supported: -project, -target, -scheme, -configuration, -sdk,
//! -derivedDataPath, -archivePath, -showBuildSettings, -list, -version, -quiet,
//! the `build` / `clean` / `archive` actions, and build settings such as
//! `CODE_SIGNING_ALLOWED=NO`. The platform of -destination chooses the SDK.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::command::{BuildTarget, ObjcRuntime};
use crate::executor::Executor;
use crate::ios::IosSdk;
use crate::pbxproj::PbxProject;
use crate::settings::Scope;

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

/// What builds the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Engine {
    /// The engine of `paron`.
    #[default]
    Paron,
    /// Swift Build, the engine inside Xcode. See `docs/SWIFT_BUILD.md`.
    SwiftBuild,
}

/// A parsed `xcodebuild` invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    pub project: PathBuf,
    pub target: Option<String>,
    pub configuration: Option<String>,
    pub sdk: Option<String>,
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
    /// Which Objective-C runtime to compile against. Only `apple` is accepted.
    pub objc_runtime: ObjcRuntime,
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
    pub engine: Engine,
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
    let mut target = None;
    let mut configuration = None;
    let mut sdk = None;
    let mut sdk_root = None;
    let mut identity = None;
    let mut profile = None;
    let mut certificate_chain = None;
    let mut team = None;
    let mut objc_runtime = ObjcRuntime::default();
    let mut scheme = None;
    let mut derived_data = None;
    let mut quiet = false;
    let mut archive_path: Option<PathBuf> = None;
    let mut ipa_path: Option<PathBuf> = None;
    let mut settings = BTreeMap::new();
    let mut destinations = Vec::new();
    let mut action: Option<Action> = None;
    let mut engine = Engine::default();

    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let mut value = || {
            iter.next()
                .cloned()
                .ok_or_else(|| Failure(format!("option '{arg}' requires an argument"), EXIT_USAGE))
        };
        match arg.as_str() {
            "-project" => project = Some(project_path(&value()?)),
            "-target" => target = Some(value()?),
            "-configuration" => configuration = Some(value()?),
            "-sdk" => sdk = Some(value()?),
            "--sdk-root" => sdk_root = Some(value()?.into()),
            "--identity" => identity = Some(value()?),
            "--profile" => profile = Some(value()?.into()),
            "--certificate-chain" => certificate_chain = Some(value()?.into()),
            "--team" => team = Some(value()?),
            "--objc-runtime" | "-objc-runtime" => {
                let name = value()?;
                objc_runtime = ObjcRuntime::parse(&name).ok_or_else(|| {
                    Failure(format!("unknown Objective-C runtime '{name}'"), EXIT_USAGE)
                })?;
            }
            "-scheme" => scheme = Some(value()?),
            "-derivedDataPath" => derived_data = Some(value()?.into()),
            "-archivePath" | "--archive-path" => archive_path = Some(value()?.into()),
            "--ipa" => ipa_path = Some(value()?.into()),
            "-destination" => destinations.push(value()?),
            "-quiet" => quiet = true,
            "--engine" => {
                engine = match value()?.as_str() {
                    "paron" => Engine::Paron,
                    "swift-build" => Engine::SwiftBuild,
                    other => {
                        return Err(Failure(
                            format!("unknown engine '{other}' (known: paron, swift-build)"),
                            EXIT_USAGE,
                        ));
                    }
                }
            }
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

    // As in Xcode, `-sdk` is stronger than `SDKROOT=`.
    let mut sdk = sdk.or(settings.remove("SDKROOT"));
    let mut warnings = Vec::new();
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

    // -version needs no project.
    if action == Some(Action::Version) {
        return Ok(Invocation {
            project: PathBuf::new(),
            target,
            configuration,
            sdk,
            sdk_root,
            identity: None,
            profile: None,
            certificate_chain: None,
            team: None,
            objc_runtime,
            scheme,
            derived_data,
            quiet,
            archive_path: None,
            ipa_path: None,
            settings,
            action: Action::Version,
            engine,
            warnings,
        });
    }

    if engine == Engine::SwiftBuild && action == Some(Action::ShowBuildSettings) {
        return Err(Failure(
            "--engine swift-build cannot show build settings yet; leave it out".into(),
            EXIT_USAGE,
        ));
    }

    let project = project.ok_or_else(|| Failure("no -project given".into(), EXIT_NO_PROJECT))?;
    Ok(Invocation {
        project,
        target,
        configuration,
        sdk,
        sdk_root,
        identity,
        profile,
        certificate_chain,
        team,
        objc_runtime,
        scheme,
        derived_data,
        quiet,
        archive_path,
        ipa_path,
        settings,
        action: action.unwrap_or(Action::Build),
        engine,
        warnings,
    })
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
    if parent.extension().and_then(|e| e.to_str()) == Some("xcodeproj") {
        parent.parent().unwrap_or(Path::new(".")).to_path_buf()
    } else {
        parent.to_path_buf()
    }
}

/// Pick the target: `-target`, else the target a scheme builds, else the
/// project's single target. A scheme's name need not match its target's.
fn resolve_target(
    project: &PbxProject,
    invocation: &Invocation,
    project_path: &Path,
) -> Result<String, String> {
    let from_scheme = invocation
        .scheme
        .as_deref()
        .and_then(|name| crate::scheme::load(project_path, name))
        .and_then(|scheme| {
            scheme
                .build_entries
                .iter()
                .find(|entry| entry.build_for_running)
                .or_else(|| scheme.build_entries.first())
                .map(|entry| entry.target.clone())
        });
    let requested = invocation
        .target
        .as_deref()
        .or(from_scheme.as_deref())
        .or(invocation.scheme.as_deref());
    match requested {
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
/// the default of the project.
fn configuration_of(project: &PbxProject, invocation: &Invocation) -> String {
    if let Some(name) = &invocation.configuration {
        return name.clone();
    }
    let archive = invocation.action == Action::Archive;
    let scheme = invocation.scheme.as_deref();
    let from_scheme = scheme.filter(|_| invocation.target.is_none()).map(|name| {
        let scheme = crate::scheme::load(&invocation.project, name).unwrap_or_default();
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

/// Run the invocation, printing `xcodebuild`-style output.
///
/// Returns the process exit code: 0 on success, otherwise the code `xcodebuild`
/// gives for the same failure.
pub fn run(args: &[String]) -> i32 {
    let invocation = match parse(args) {
        Ok(invocation) => invocation,
        Err(e) => {
            eprintln!("xcodebuild: error: {e}");
            return e.1;
        }
    };

    for warning in &invocation.warnings {
        eprintln!("paron: warning: {warning}");
    }

    // -version is answered without touching a project.
    if invocation.action == Action::Version {
        println!("paron {}", env!("CARGO_PKG_VERSION"));
        println!("Build version paron-{}", env!("CARGO_PKG_VERSION"));
        return 0;
    }

    // Either project format: `.pbxproj` is the plist one, `.xcproj` the JSON one,
    // and a project directory may hold either.
    let project_path = match crate::xcproj::locate(&invocation.project) {
        Some(path) => path,
        None => invocation.project.clone(),
    };
    let input = match std::fs::read(&project_path) {
        Ok(input) => input,
        Err(e) => {
            eprintln!(
                "xcodebuild: error: cannot read {}: {e}",
                project_path.display()
            );
            return if e.kind() == std::io::ErrorKind::NotFound {
                EXIT_NO_PROJECT
            } else {
                EXIT_UNREADABLE
            };
        }
    };
    let mut project = match crate::xcproj::is_xcproj(&project_path) {
        true => match std::str::from_utf8(&input)
            .map_err(|e| e.to_string())
            .and_then(crate::xcproj::parse)
        {
            Ok(project) => project,
            Err(e) => {
                eprintln!(
                    "xcodebuild: error: cannot parse {}: {e}",
                    project_path.display()
                );
                return EXIT_UNREADABLE;
            }
        },
        false => match PbxProject::parse(&input) {
            Ok(project) => project,
            Err(e) => {
                eprintln!("xcodebuild: error: cannot parse project: {e}");
                return EXIT_UNREADABLE;
            }
        },
    };

    project.name = crate::xcproj::project_name(&project_path);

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
            let schemes = crate::scheme::names(&project_path);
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
            let target = match resolve_target(&project, &invocation, &project_path) {
                Ok(target) => target,
                Err(e) => {
                    eprintln!("xcodebuild: error: {e}");
                    return EXIT_FAILED;
                }
            };
            let configuration = &configuration_of(&project, &invocation);
            let build_dir = build_dir_for(&invocation.project, invocation.derived_data.as_deref());
            let scope = scope_of(&invocation, &target).unwrap_or_else(|_| Scope {
                // Without the SDK, the settings that do not need it are still right.
                project_dir: base_dir_for(&invocation.project),
                products_dir: absolute(&build_dir).ok().map(|it| it.join(&target)),
                overrides: invocation.settings.clone(),
                ..Scope::default()
            });
            for warning in scope.ignored_overrides() {
                eprintln!("paron: warning: {warning}");
            }
            let settings = match project.resolve_settings_in(&target, configuration, &scope) {
                Ok(settings) => settings,
                Err(e) => {
                    eprintln!("xcodebuild: error: {e}");
                    return EXIT_FAILED;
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
            let build_dir = build_dir_for(&invocation.project, invocation.derived_data.as_deref());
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
        Action::Build if invocation.engine == Engine::SwiftBuild => {
            build_with_swift_build(&project, &invocation)
        }
        Action::Build => build(&project, &invocation),
    }
}

/// Where products go: -derivedDataPath if given, else beside the project.
fn build_dir_for(project_file: &Path, derived_data: Option<&Path>) -> PathBuf {
    match derived_data {
        Some(path) => path.to_path_buf(),
        None => build_dir(project_file),
    }
}

/// The directory `xcodebuild` puts products in for this project.
fn build_dir(project_file: &Path) -> PathBuf {
    project_file
        .parent()
        .and_then(|p| p.parent())
        .unwrap_or(Path::new("."))
        .join(".build")
}

/// The project's directory (the one containing the `.xcodeproj`).
pub fn project_dir(project_file: &Path) -> PathBuf {
    project_file
        .parent()
        .and_then(|p| p.parent())
        // `-project App.xcodeproj` leaves nothing in front of the project.
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Build the invocation's target and hand back what was produced.
///
/// `build` prints and `archive` packages, but they run the same steps.
fn perform_build(
    project: &PbxProject,
    invocation: &Invocation,
) -> Result<crate::executor::BuildOutput, Failure> {
    let failed = |message: String| Failure(message, EXIT_FAILED);
    let target =
        resolve_target(project, invocation, Path::new(&invocation.project)).map_err(failed)?;
    if invocation.target.is_none() {
        let scheme = invocation.scheme.as_deref();
        let scheme = scheme.and_then(|it| crate::scheme::load(&invocation.project, it));
        for warning in scheme.map_or_else(Vec::new, |it| left_out_of(&it, project, &target)) {
            eprintln!("paron: warning: {warning}");
        }
    }
    let configuration = &configuration_of(project, invocation);
    let base_dir = absolute(&project_dir(&invocation.project))?;
    let build_dir = absolute(&build_dir_for(
        &invocation.project,
        invocation.derived_data.as_deref(),
    ))?;
    let mut build_target = build_target_of(invocation)?;
    let scope = scope_of(invocation, &target)?;
    for warning in scope.ignored_overrides() {
        eprintln!("paron: warning: {warning}");
    }
    let settings = project
        .resolve_settings_in(&target, configuration, &scope)
        .map_err(|e| failed(format!("resolve settings: {e}")))?;
    // A project's deployment target decides what the binary claims to run on; the
    // SDK's own version is only a fallback. Xcode compiles `-target
    // arm64-apple-ios17.0` against the newest SDK, so a build here produces the
    // same triple whatever SDK happens to be installed.
    if let (Some(_), Some(version)) = (
        &build_target.sdk_path,
        settings.non_empty("IPHONEOS_DEPLOYMENT_TARGET"),
    ) {
        build_target.triple = ios_triple(version, build_target.triple.contains("-simulator"));
    }

    let mut executor = Executor {
        is_install: invocation.action == Action::Archive,
        overrides: invocation.settings.clone(),
        ..Executor::default()
    };
    let simulator = build_target.triple.contains("-simulator");
    let team = settings.non_empty("DEVELOPMENT_TEAM");
    executor.sign_options = crate::sign::SignOptions {
        entitlements_file: settings
            .non_empty("CODE_SIGN_ENTITLEMENTS")
            .map(|path| base_dir.join(path)),
        ..sign_options(invocation, is_for_device(invocation), team, simulator)
    };
    executor
        .build_with_dependencies(
            project,
            &base_dir,
            &build_dir,
            &target,
            configuration,
            &build_target,
            false,
        )
        .map_err(|e| failed(e.to_string()))
}

/// What a scheme asks for and a build of `target` does not do, each one line.
fn left_out_of(scheme: &crate::scheme::Scheme, project: &PbxProject, target: &str) -> Vec<String> {
    let name = &scheme.name;
    let built = project.build_order(target);
    let entries = scheme.build_entries.iter();
    let mut warnings: Vec<String> = entries
        .filter(|entry| entry.build_for_running && !built.contains(&entry.target))
        .map(|entry| {
            format!(
                "only '{target}' is built: '{}' is left out (in scheme '{name}')",
                entry.target
            )
        })
        .collect();
    if scheme.has_build_scripts {
        warnings.push(format!(
            "the scripts before and after the build do not run (in scheme '{name}')"
        ));
    }
    warnings
}

/// A path that a command can use from another directory.
///
/// Compile commands run in the project's directory, so nothing they name may be
/// relative to the one `paron` was started in.
fn absolute(path: &Path) -> Result<PathBuf, Failure> {
    std::path::absolute(path).map_err(|e| Failure(e.to_string(), EXIT_FAILED))
}

/// What the settings of an invocation are for.
fn scope_of(invocation: &Invocation, target: &str) -> Result<Scope, Failure> {
    let build_dir = build_dir_for(&invocation.project, invocation.derived_data.as_deref());
    Ok(Scope {
        is_install: invocation.action == Action::Archive,
        overrides: invocation.settings.clone(),
        ..Scope::new(
            &absolute(&project_dir(&invocation.project))?,
            &absolute(&build_dir)?.join(target),
            &build_target_of(invocation)?,
        )
    })
}

/// The triple of an iOS build. A device is arm64 whatever runs the build; the
/// simulator is a separate platform to the linker, and the triple says so.
fn ios_triple(version: &str, simulator: bool) -> String {
    if simulator {
        format!("{}-apple-ios{version}-simulator", host_arch())
    } else {
        format!("arm64-apple-ios{version}")
    }
}

/// What an invocation builds for, with the version of the SDK as the deployment
/// target.
///
/// With `-sdk iphoneos` the build targets a device: the SDK is located on
/// this machine (--sdk-root, $IPHONEOS_SDK, or an Xcode installation) and
/// becomes the sysroot, so the app compiles against Apple's headers and links
/// against its stubs. Without -sdk, the host triple is used.
fn build_target_of(invocation: &Invocation) -> Result<BuildTarget, Failure> {
    let root = invocation.sdk_root.as_deref();
    let name = invocation.sdk.as_deref().map(str::to_ascii_lowercase);
    let found = match name.as_deref() {
        Some(sdk) if sdk.starts_with("iphonesimulator") => {
            Some(IosSdk::discover_simulator(root).ok_or(
                "no iOS Simulator SDK found. Pass --sdk-root, set \
                 IPHONESIMULATOR_SDK, or install Xcode.",
            ))
        }
        Some(sdk) if sdk.starts_with("iphoneos") => Some(IosSdk::discover(root).ok_or(
            "no iOS SDK found. Pass --sdk-root, set IPHONEOS_SDK, or \
             install Xcode.",
        )),
        _ => None,
    };
    let found = found
        .transpose()
        .map_err(|message| Failure(message.to_string(), EXIT_USAGE))?;
    let triple = match (&found, &invocation.sdk) {
        (Some(sdk), _) => {
            let simulator = name.is_some_and(|sdk| sdk.starts_with("iphonesimulator"));
            ios_triple(&sdk.version, simulator)
        }
        (None, Some(sdk)) => triple_for_sdk(sdk)
            .ok_or_else(|| Failure(format!("SDK \"{sdk}\" cannot be located."), EXIT_USAGE))?,
        (None, None) => host_triple(),
    };
    Ok(BuildTarget {
        triple,
        sdk_path: found.map(|sdk| absolute(&sdk.root)).transpose()?,
        objc_runtime: invocation.objc_runtime,
    })
}

/// What to sign with: `--identity`, else `$PARON_IDENTITY` for a device build.
///
/// The simulator and the host take an ad-hoc signature, so a variable left set in
/// the environment does not change those builds.
fn signing_identity(
    invocation: &Invocation,
    device: bool,
    from_environment: Option<String>,
) -> Option<crate::sign::SigningIdentity> {
    invocation
        .identity
        .clone()
        .or_else(|| from_environment.filter(|value| device && !value.is_empty()))
        .as_deref()
        .map(crate::sign::SigningIdentity::parse)
}

fn is_for_device(invocation: &Invocation) -> bool {
    let sdk = invocation.sdk.as_deref();
    sdk.is_some_and(|sdk| sdk.to_ascii_lowercase().starts_with("iphoneos"))
}

/// What the options and the project say about signing. `team` is the one of the project.
fn sign_options(
    invocation: &Invocation,
    device: bool,
    team: Option<&str>,
    simulator: bool,
) -> crate::sign::SignOptions {
    let platform = if simulator {
        "iPhoneSimulator"
    } else {
        "iPhoneOS"
    };
    crate::sign::SignOptions {
        identity: signing_identity(invocation, device, std::env::var("PARON_IDENTITY").ok()),
        profile: invocation.profile.clone(),
        certificate_chain: invocation.certificate_chain.clone(),
        entitlements_file: None,
        team: invocation.team.clone().or_else(|| team.map(str::to_string)),
        platform: Some(platform.to_string()),
    }
}

/// The targets to build: the ones that the scheme builds for running, or the one that is named.
fn targets_of(project: &PbxProject, invocation: &Invocation) -> Result<Vec<String>, String> {
    let scheme = invocation.scheme.as_deref();
    let scheme = scheme.filter(|_| invocation.target.is_none());
    let scheme = scheme.and_then(|name| crate::scheme::load(&invocation.project, name));
    let entries = scheme.into_iter().flat_map(|it| it.build_entries);
    let targets: Vec<String> = entries
        .filter(|it| it.build_for_running)
        .map(|it| it.target)
        .collect();
    if targets.is_empty() {
        let target = resolve_target(project, invocation, &invocation.project)?;
        return Ok(vec![target]);
    }
    Ok(targets)
}

/// `build --engine swift-build`.
fn build_with_swift_build(project: &PbxProject, invocation: &Invocation) -> i32 {
    match perform_swift_build(project, invocation) {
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
        let (action, project) = match invocation.action {
            Action::Archive => ("Archiving", &project.name),
            _ => ("Building", &project.name),
        };
        failed.push(format!("{action} project {project} with scheme {scheme}"));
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

fn perform_swift_build(
    project: &PbxProject,
    invocation: &Invocation,
) -> Result<crate::swift_build::Outcome, Failure> {
    let failed = |message: String| Failure(message, EXIT_FAILED);
    let targets = targets_of(project, invocation).map_err(failed)?;
    let configuration = &configuration_of(project, invocation);
    let scope = Scope {
        project_dir: base_dir_for(&invocation.project),
        overrides: invocation.settings.clone(),
        ..Scope::default()
    };
    let settings = targets.first().map(|target| {
        project
            .resolve_settings_in(target, configuration, &scope)
            .map_err(|e| failed(format!("resolve settings: {e}")))
    });
    let settings = settings.transpose()?;
    let setting = |name| settings.as_ref().and_then(|it| it.non_empty(name));
    let sdk = invocation.sdk.as_deref().or(setting("SDKROOT"));
    let sdk = sdk.unwrap_or("iphoneos").to_ascii_lowercase();
    let simulator = sdk.starts_with("iphonesimulator");
    // `auto` is what a project for more than one platform has.
    if !simulator && !sdk.starts_with("iphoneos") && sdk != "auto" {
        return Err(failed(format!(
            "--engine swift-build builds for iOS, not for the SDK '{sdk}'"
        )));
    }
    if std::env::var_os("PARON_SKIP_SCRIPTS").is_some() {
        return Err(failed(
            "PARON_SKIP_SCRIPTS is set, but Swift Build runs the scripts of a project".to_string(),
        ));
    }
    let scheme = invocation.scheme.as_deref();
    let scheme = scheme.and_then(|it| crate::scheme::load(&invocation.project, it));
    if let Some(scheme) = scheme.filter(|it| it.has_build_scripts) {
        eprintln!(
            "paron: warning: the scripts before and after the build do not run (in scheme '{}')",
            scheme.name
        );
    }
    let mut signing = sign_options(
        invocation,
        !simulator,
        setting("DEVELOPMENT_TEAM"),
        simulator,
    );
    if let (None, Some(identity)) = (&signing.team, &signing.identity) {
        signing.team = crate::sign::identity_subjects(identity).map(|(_, team)| team);
    }
    if !simulator && signing.identity.is_none() && setting("CODE_SIGNING_ALLOWED") != Some("NO") {
        eprintln!(
            "paron: warning: no identity to sign with: a device does not start the app. Give one \
             with --identity"
        );
    }
    let derived_data = build_dir_for(&invocation.project, invocation.derived_data.as_deref());
    // The folder `App.xcodeproj`, which gives the project its name, not the file in it.
    let folder = invocation.project.parent();
    let folder = folder.filter(|it| it.extension().is_some_and(|it| it == "xcodeproj"));
    crate::swift_build::build(&crate::swift_build::Request {
        project: folder.unwrap_or(&invocation.project),
        targets: &targets,
        configuration,
        simulator,
        sdk_root: invocation.sdk_root.as_deref(),
        deployment_target: setting("IPHONEOS_DEPLOYMENT_TARGET"),
        derived_data: &absolute(&derived_data)?,
        settings: &invocation.settings,
        signing: &signing,
        archive: (invocation.action == Action::Archive)
            .then(|| {
                invocation
                    .scheme
                    .as_deref()
                    .or(targets.first().map(String::as_str))
            })
            .flatten(),
        quiet: invocation.quiet,
    })
    .map_err(failed)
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
    let archived = if invocation.engine == Engine::SwiftBuild {
        archive_with_swift_build(project, invocation)?
    } else {
        // A framework is a bundle too, but the archive has a place for an app.
        let target = resolve_target(project, invocation, Path::new(&invocation.project));
        let is_app = target.is_ok_and(|it| project.has_product_type(&it, ".application"));
        let bundle = match is_app {
            true => perform_build(project, invocation)?.app_bundle,
            false => None,
        };
        Archived {
            app: bundle.ok_or_else(|| failed(NO_APP.to_string()))?.path,
            debug_symbols: Vec::new(),
            identity: signing_identity(
                invocation,
                is_for_device(invocation),
                std::env::var("PARON_IDENTITY").ok(),
            ),
        }
    };
    let app = &archived.app;
    let name = app.file_stem().map(|it| it.to_string_lossy().into_owned());
    let archive_path = invocation.archive_path.clone();
    let archive_path = archive_path.unwrap_or_else(|| match invocation.engine {
        Engine::Paron => app.with_extension("xcarchive"),
        // The app is deep in the folders of the build.
        Engine::SwiftBuild => {
            build_dir_for(&invocation.project, invocation.derived_data.as_deref())
                .join(name.as_deref().unwrap_or("App"))
                .with_extension("xcarchive")
        }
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

    if let Some(ipa) = &invocation.ipa_path {
        crate::archive::write_ipa(app, ipa).map_err(|e| failed(e.to_string()))?;
        println!("    Export {}", ipa.display());
    }
    Ok(())
}

const NO_APP: &str = "this target produces no app bundle to archive";

/// Build what an archive has, as `xcodebuild` does: with the products in the folder that the
/// installer of a Mac would copy.
fn archive_with_swift_build(
    project: &PbxProject,
    invocation: &Invocation,
) -> Result<Archived, Failure> {
    let failed = |message: String| Failure(message, EXIT_FAILED);
    let outcome = perform_swift_build(project, invocation)?;
    if !outcome.succeeded {
        print_failed_commands(project, invocation, outcome.failed);
        return Err(failed(String::new()));
    }
    let list = |folder: &Path, extension: &str| {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        let mut found: Vec<_> = entries
            .map(|it| it.path())
            .filter(|it| extension.is_empty() || it.extension().is_some_and(|it| it == extension))
            .collect();
        found.sort();
        found
    };
    let apps = list(&outcome.installed.join("Applications"), "app");
    let app = match apps.as_slice() {
        [app] => app.clone(),
        [] => return Err(failed(NO_APP.to_string())),
        _ => return Err(failed(format!("the scheme makes {} apps", apps.len()))),
    };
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

/// `build`: run the build and report it.
fn build(project: &PbxProject, invocation: &Invocation) -> i32 {
    match perform_build(project, invocation) {
        Ok(output) => {
            if !invocation.quiet {
                // An application product is reported as its bundle, which is
                // what gets installed.
                let artefact = match &output.app_bundle {
                    Some(bundle) => &bundle.path,
                    None => &output.exe_path,
                };
                let here = std::env::current_dir().unwrap_or_default();
                let artefact = artefact.strip_prefix(&here).unwrap_or(artefact).display();
                println!(
                    "    Built {artefact} for {}",
                    invocation.target.as_deref().unwrap_or("target")
                );
                println!("** BUILD SUCCEEDED **");
            }
            0
        }
        Err(e) => {
            eprintln!("xcodebuild: error: {e}");
            eprintln!("** BUILD FAILED **");
            e.1
        }
    }
}

/// The LLVM triple for the host, used when no `-sdk` is given.
pub fn host_triple() -> String {
    let arch = if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else if cfg!(target_arch = "x86_64") {
        "x86_64"
    } else {
        "unknown"
    };
    let os = if cfg!(target_os = "linux") {
        "unknown-linux-gnu"
    } else if cfg!(target_os = "macos") {
        "apple-macosx"
    } else {
        "unknown"
    };
    format!("{arch}-{os}")
}

/// Map an SDK name to a triple. Only the SDKs we can currently target are
/// recognised; the Apple ones are what `xcodebuild` scripts pass.
fn host_arch() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x86_64"
    }
}

/// The triple an SDK's name stands for, or `None` for a name that is no SDK.
fn triple_for_sdk(sdk: &str) -> Option<String> {
    let sdk = sdk.to_ascii_lowercase();
    let arch = host_arch();
    if sdk.starts_with("iphoneos") {
        // The device is arm64; only the simulator follows the host.
        Some("arm64-apple-ios17.0".to_string())
    } else if sdk.starts_with("iphonesimulator") {
        Some(format!("{arch}-apple-ios17.0-simulator"))
    } else if sdk.starts_with("macosx") {
        Some(format!("{arch}-apple-macosx14.0"))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_environment_s_identity_is_the_default_for_a_device_only() {
        let signs_with = |extra: &[&str]| {
            let mut list = vec!["-project", "App.xcodeproj"];
            list.extend(extra);
            let invocation = parse(&args(&list)).unwrap();
            let device = is_for_device(&invocation);
            signing_identity(&invocation, device, Some("env.p12:pw".into()))
                .map(|identity| (identity.p12, identity.password))
        };
        let env = Some((PathBuf::from("env.p12"), "pw".to_string()));
        assert_eq!(signs_with(&["-sdk", "iphoneos"]), env);
        assert_eq!(signs_with(&["-sdk", "iphonesimulator"]), None);
        assert_eq!(signs_with(&[]), None);
        assert_eq!(
            signs_with(&["-sdk", "iphoneos", "--identity", "flag.p12"]),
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
                target: Some("App".into()),
                configuration: Some("Release".into()),
                sdk: Some("iphoneos".into()),
                sdk_root: None,
                identity: None,
                profile: None,
                certificate_chain: None,
                team: None,
                objc_runtime: ObjcRuntime::Apple,
                scheme: None,
                derived_data: None,
                quiet: false,
                archive_path: None,
                ipa_path: None,
                settings: BTreeMap::new(),
                action: Action::Build,
                engine: Engine::Paron,
                warnings: Vec::new(),
            }
        );
    }

    #[test]
    fn the_engine_is_paron_unless_the_option_names_another() {
        let engine = |more: &[&str]| {
            let all = [&["-project", "App.xcodeproj"], more].concat();
            parse(&args(&all)).map(|it| it.engine)
        };
        assert_eq!(engine(&["build"]), Ok(Engine::Paron));
        assert_eq!(engine(&["--engine", "paron", "archive"]), Ok(Engine::Paron));
        let swift = ["--engine", "swift-build"];
        for more in [&["build"][..], &["archive"], &["clean"], &["-list"]] {
            assert_eq!(engine(&[&swift, more].concat()), Ok(Engine::SwiftBuild));
        }
        engine(&["--engine", "make"]).unwrap_err();
        let error = engine(&[&swift[..], &["-showBuildSettings"]].concat()).unwrap_err();
        assert!(error.0.contains("cannot show build settings yet"));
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
            assert_eq!(chosen(&["-configuration", "Own"]), "Own");
        }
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
        let err = parse(&args(&[
            "-project",
            "A",
            "-workspace",
            "App.xcworkspace",
            "build",
        ]))
        .unwrap_err();
        assert!(err.0.contains("-workspace"), "got {err}");
    }

    #[test]
    fn sdk_names_map_to_triples() {
        // A device triple is arm64 on every build host: an Intel Mac or an
        // x86_64 Linux box still produces an arm64 app.
        assert_eq!(
            triple_for_sdk("iphoneos").as_deref(),
            Some("arm64-apple-ios17.0")
        );
        assert!(
            triple_for_sdk("iphonesimulator")
                .unwrap()
                .contains("apple-ios")
        );
        assert!(triple_for_sdk("macosx").unwrap().contains("apple-macosx"));
        // Building for the host instead would hide a misspelt name.
        assert_eq!(triple_for_sdk("weird-sdk"), None);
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
    fn derived_data_path_overrides_the_build_directory() {
        let project = Path::new("/work/App.xcodeproj/project.pbxproj");
        assert_eq!(
            build_dir_for(project, Some(Path::new("/tmp/dd"))),
            PathBuf::from("/tmp/dd")
        );
        assert_eq!(build_dir_for(project, None), PathBuf::from("/work/.build"));
    }

    #[test]
    fn build_dir_sits_beside_the_project() {
        let dir = build_dir(Path::new("/work/App.xcodeproj/project.pbxproj"));
        assert_eq!(dir, PathBuf::from("/work/.build"));
        assert_eq!(
            project_dir(Path::new("/work/App.xcodeproj/project.pbxproj")),
            PathBuf::from("/work")
        );
        // `-project App.xcodeproj`, from the project's own directory.
        assert_eq!(
            project_dir(Path::new("App.xcodeproj/project.pbxproj")),
            PathBuf::from(".")
        );
    }
}
