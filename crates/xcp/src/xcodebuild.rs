//! An `xcodebuild`-compatible command surface.
//!
//! Xcode's tool is invoked as `xcodebuild -project Foo.xcodeproj -target Bar
//! -configuration Debug build`. We expose the same flags on `xcp xcodebuild`
//! so existing scripts and muscle memory carry over, translating them onto the
//! project model, settings resolver, and executor.
//!
//! Supported: -project, -target, -scheme, -configuration, -sdk,
//! -derivedDataPath, -archivePath, -showBuildSettings, -list, -version, -quiet,
//! and the `build` / `clean` / `archive` actions. -destination is accepted and
//! ignored.

use std::path::{Path, PathBuf};

use crate::command::{BuildTarget, ObjcRuntime};
use crate::executor::Executor;
use crate::ios::IosSdk;
use crate::pbxproj::{PbxProject, SettingValue};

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
    pub action: Action,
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
            // -destination selects a simulator or device; we build for the host
            // or -sdk, so accept and ignore it rather than failing scripts.
            "-destination" => {
                value()?;
            }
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
                return Err(Failure(
                    format!("unsupported action '{other}'"),
                    EXIT_FAILED,
                ));
            }
        }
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
            action: Action::Version,
        });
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
        action: action.unwrap_or(Action::Build),
    })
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

/// The configuration names declared by the project's configuration list.
pub fn configurations(project: &PbxProject) -> Vec<String> {
    let mut names = Vec::new();
    for list in project.objects_of_type("XCConfigurationList") {
        for reference in list.ids("buildConfigurations") {
            if let Some(config) = project.object(reference) {
                if let Some(name) = config.string("name") {
                    if !names.contains(&name) {
                        names.push(name);
                    }
                }
            }
        }
    }
    names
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

    // -version is answered without touching a project.
    if invocation.action == Action::Version {
        println!("xcp {}", env!("CARGO_PKG_VERSION"));
        println!("Build version xcp-{}", env!("CARGO_PKG_VERSION"));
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
    let project = match crate::xcproj::is_xcproj(&project_path) {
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
            println!(
                "Information about project \"{}\":",
                project_name(&invocation.project)
            );
            println!("    Targets:");
            for t in &targets {
                println!("        {t}");
            }
            println!("    Build Configurations:");
            for c in configurations(&project) {
                println!("        {c}");
            }
            let schemes = crate::scheme::names(&project_path);
            if !schemes.is_empty() {
                println!("    Schemes:");
                for scheme in &schemes {
                    println!("        {scheme}");
                }
            }
            println!("    Default Configuration: Debug");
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
            let configuration = invocation.configuration.as_deref().unwrap_or("Debug");
            let settings_dir = base_dir_for(&invocation.project);
            let settings = match project.resolve_settings_in(&target, configuration, &settings_dir)
            {
                Ok(settings) => settings,
                Err(e) => {
                    eprintln!("xcodebuild: error: {e}");
                    return EXIT_FAILED;
                }
            };
            println!("Build settings for action build and target {target}:");
            println!("    Build Settings:");
            for (key, value) in &settings.settings {
                match value {
                    SettingValue::Str(s) => println!("        {key} = {s}"),
                    SettingValue::List(items) => {
                        println!("        {key} = {}", items.join(" "));
                    }
                }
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

fn project_name(project_file: &Path) -> String {
    project_file
        .parent()
        .and_then(|p| p.file_stem())
        .and_then(|s| s.to_str())
        .unwrap_or("project")
        .to_string()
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
    let configuration = invocation.configuration.as_deref().unwrap_or("Debug");
    // Compile commands run in the project's directory, so nothing they name may be
    // relative to the one `xcp` was started in.
    let absolute = |path: &Path| std::path::absolute(path).map_err(|e| failed(e.to_string()));
    let base_dir = absolute(&project_dir(&invocation.project))?;
    let build_dir = absolute(&build_dir_for(
        &invocation.project,
        invocation.derived_data.as_deref(),
    ))?;

    // With `-sdk iphoneos` the build targets a device: the SDK is located on
    // this machine (--sdk-root, $IPHONEOS_SDK, or an Xcode installation) and
    // becomes the sysroot, so the app compiles against Apple's headers and links
    // against its stubs. Without -sdk, the host triple is used.
    // A project's deployment target decides what the binary claims to run on; the
    // SDK's own version is only a fallback. Xcode compiles `-target
    // arm64-apple-ios17.0` against the newest SDK, so a build here produces the
    // same triple whatever SDK happens to be installed.
    let deployment_of = |fallback: &str| -> String {
        project
            .resolve_settings_in(&target, configuration, &base_dir)
            .ok()
            .and_then(|settings| {
                let value = settings.settings.get("IPHONEOS_DEPLOYMENT_TARGET")?;
                match value {
                    crate::pbxproj::SettingValue::Str(text) => Some(text.clone()),
                    crate::pbxproj::SettingValue::List(items) => items.first().cloned(),
                }
            })
            .unwrap_or_else(|| fallback.to_string())
    };

    let build_target = match &invocation.sdk {
        Some(sdk) if sdk.to_ascii_lowercase().starts_with("iphonesimulator") => {
            let simulator = IosSdk::discover_simulator(invocation.sdk_root.as_deref());
            match &simulator {
                Some(found) => {
                    let deployment = deployment_of(&found.version);
                    BuildTarget {
                        // The simulator is a separate platform to the linker, and
                        // the triple says so.
                        triple: format!("{}-apple-ios{}-simulator", host_arch(), deployment),
                        sdk_path: Some(absolute(&found.root)?),
                        objc_runtime: invocation.objc_runtime,
                    }
                }
                None => {
                    return Err(Failure(
                        "no iOS Simulator SDK found. Pass --sdk-root, set \
                         IPHONESIMULATOR_SDK, or install Xcode."
                            .to_string(),
                        EXIT_USAGE,
                    ));
                }
            }
        }
        Some(sdk) if sdk.to_ascii_lowercase().starts_with("iphoneos") => {
            let ios = IosSdk::discover(invocation.sdk_root.as_deref());
            match &ios {
                Some(found) => {
                    let deployment = deployment_of(&found.version);
                    BuildTarget {
                        // A device is arm64 whatever runs the build: an Intel or
                        // x86_64 host still produces an arm64 app.
                        triple: format!("arm64-apple-ios{deployment}"),
                        sdk_path: Some(absolute(&found.root)?),
                        objc_runtime: invocation.objc_runtime,
                    }
                }
                None => {
                    return Err(Failure(
                        "no iOS SDK found. Pass --sdk-root, set IPHONEOS_SDK, or \
                         install Xcode."
                            .to_string(),
                        EXIT_USAGE,
                    ));
                }
            }
        }
        Some(sdk) => BuildTarget {
            triple: triple_for_sdk(sdk)
                .ok_or_else(|| Failure(format!("SDK \"{sdk}\" cannot be located."), EXIT_USAGE))?,
            sdk_path: None,
            objc_runtime: invocation.objc_runtime,
        },
        None => BuildTarget {
            triple: host_triple(),
            sdk_path: None,
            objc_runtime: invocation.objc_runtime,
        },
    };

    let mut executor = Executor::default();
    // The project may name its entitlements file; the team comes from the
    // command line or the project's settings.
    let settings = project
        .resolve_settings_in(&target, configuration, &base_dir)
        .ok();
    let entitlements_file =
        settings
            .as_ref()
            .and_then(|s| match s.settings.get("CODE_SIGN_ENTITLEMENTS") {
                Some(SettingValue::Str(path)) if !path.is_empty() => Some(base_dir.join(path)),
                _ => None,
            });
    let team = invocation.team.clone().or_else(|| {
        settings
            .as_ref()
            .and_then(|s| match s.settings.get("DEVELOPMENT_TEAM") {
                Some(SettingValue::Str(team)) if !team.is_empty() => Some(team.clone()),
                _ => None,
            })
    });
    executor.sign_options = crate::sign::SignOptions {
        identity: signing_identity(invocation, std::env::var("XCP_IDENTITY").ok()),
        profile: invocation.profile.clone(),
        certificate_chain: invocation.certificate_chain.clone(),
        entitlements_file,
        team,
        platform: Some(
            if build_target.triple.contains("-simulator") {
                "iPhoneSimulator"
            } else {
                "iPhoneOS"
            }
            .to_string(),
        ),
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

/// What to sign with: `--identity`, else `$XCP_IDENTITY` for a device build.
///
/// The simulator and the host take an ad-hoc signature, so a variable left set in
/// the environment does not change those builds.
fn signing_identity(
    invocation: &Invocation,
    from_environment: Option<String>,
) -> Option<crate::sign::SigningIdentity> {
    let device = invocation
        .sdk
        .as_deref()
        .is_some_and(|sdk| sdk.to_ascii_lowercase().starts_with("iphoneos"));
    invocation
        .identity
        .clone()
        .or_else(|| from_environment.filter(|value| device && !value.is_empty()))
        .as_deref()
        .map(crate::sign::SigningIdentity::parse)
}

/// `archive`: build, then package the app the way an `.xcarchive` and an `.ipa`
/// are laid out.
fn archive(project: &PbxProject, invocation: &Invocation) -> i32 {
    let output = match perform_build(project, invocation) {
        Ok(output) => output,
        Err(e) => {
            eprintln!("xcodebuild: error: {e}");
            eprintln!("** ARCHIVE FAILED **");
            return e.1;
        }
    };
    let Some(bundle) = output.app_bundle else {
        eprintln!("xcodebuild: error: this target produces no app bundle to archive");
        eprintln!("** ARCHIVE FAILED **");
        return EXIT_FAILED;
    };
    let archive_path = invocation
        .archive_path
        .clone()
        .unwrap_or_else(|| bundle.path.with_extension("xcarchive"));
    let properties = crate::archive::ArchiveProperties {
        identifier: crate::sign::bundle_identifier(&bundle.info_plist),
        short_version: plist_value(&bundle.info_plist, "CFBundleShortVersionString"),
        version: plist_value(&bundle.info_plist, "CFBundleVersion"),
        // The certificate's name: the option itself carries the password.
        signing_identity: signing_identity(invocation, std::env::var("XCP_IDENTITY").ok())
            .and_then(|identity| crate::sign::identity_subjects(&identity))
            .map(|(name, _)| name),
        name: bundle
            .path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string()),
    };
    if let Err(e) = crate::archive::write_archive(&bundle.path, &archive_path, &properties) {
        eprintln!("xcodebuild: error: {e}");
        eprintln!("** ARCHIVE FAILED **");
        return EXIT_FAILED;
    }
    println!("    Archive {}", archive_path.display());

    if let Some(ipa) = &invocation.ipa_path {
        if let Err(e) = crate::archive::write_ipa(&bundle.path, ipa) {
            eprintln!("xcodebuild: error: {e}");
            eprintln!("** ARCHIVE FAILED **");
            return EXIT_FAILED;
        }
        println!("    Export {}", ipa.display());
    }
    println!("** ARCHIVE SUCCEEDED **");
    0
}

/// A string out of a bundle's `Info.plist`, when it can be read.
fn plist_value(info_plist: &Path, key: &str) -> Option<String> {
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
    match dict.get(key)? {
        crate::formats::plist::Plist::String(value) => Some(value.clone()),
        _ => None,
    }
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
            signing_identity(&parse(&args(&list)).unwrap(), Some("env.p12:pw".into()))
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
                action: Action::Build,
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
