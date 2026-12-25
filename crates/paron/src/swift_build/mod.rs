//! Building with Swift Build, the engine inside Xcode. See `docs/SWIFT_BUILD.md`.

mod log;
mod platforms;

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::command::{BuildTarget, ObjcRuntime, Toolchain};
use crate::executor::Executor;
use crate::ios::IosSdk;
use crate::sign::{SignOptions, SigningIdentity};
use crate::standin::signing;

/// The version that `scripts/build-swift-build.sh` makes, and that `paron` is tested with.
pub const VERSION: &str = "6.4.4-2";

/// The folder that has `swbuild`: `PARON_SWIFT_BUILD`, or `../lib/paron/swift-build` from the
/// folder of `paron`.
pub fn find() -> Result<PathBuf, String> {
    let chosen = std::env::var_os("PARON_SWIFT_BUILD").filter(|folder| !folder.is_empty());
    match chosen {
        Some(folder) => check(PathBuf::from(folder)),
        None => {
            let paron = std::env::current_exe()
                .and_then(std::fs::canonicalize)
                .map_err(|error| format!("cannot find the folder of paron: {error}"))?;
            check(beside(&paron))
        }
    }
}

fn beside(paron: &Path) -> PathBuf {
    let folder = paron.parent().unwrap_or(Path::new("/"));
    let above = folder.parent().unwrap_or(folder);
    above.join("lib/paron/swift-build")
}

fn check(folder: PathBuf) -> Result<PathBuf, String> {
    if !folder.join("swbuild").is_file() {
        return Err(format!("{} has no Swift Build", folder.display()));
    }
    // One that somebody compiled without the script has no version.
    match std::fs::read_to_string(folder.join("VERSION")) {
        Ok(version) if version.trim() != VERSION => Err(format!(
            "{} is Swift Build {}, and this paron needs {VERSION}",
            folder.display(),
            version.trim()
        )),
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("{}/VERSION: {error}", folder.display()))
        }
        _ => Ok(folder),
    }
}

/// What to build.
#[derive(Debug)]
pub struct Request<'a> {
    /// The `.xcodeproj`.
    pub project: &'a Path,
    pub targets: &'a [String],
    pub configuration: &'a str,
    pub simulator: bool,
    /// The SDK that `--sdk-root` names.
    pub sdk_root: Option<&'a Path>,
    /// The first iOS that the app is for.
    pub deployment_target: Option<&'a str>,
    /// The folder for everything that is made, with the same names in it as with Xcode.
    pub derived_data: &'a Path,
    /// The settings of the command line.
    pub settings: &'a BTreeMap<String, String>,
    pub signing: &'a SignOptions,
    /// The name of the scheme, for a build whose products go into an archive.
    pub archive: Option<&'a str>,
    pub quiet: bool,
}

/// How a build ended.
#[derive(Debug)]
pub struct Outcome {
    pub succeeded: bool,
    /// The commands that failed, as `xcodebuild` names them.
    pub failed: Vec<String>,
    /// The folder with the products.
    pub products: PathBuf,
    /// For an archive, the folder with the products that are installed, such as
    /// `Applications/App.app`.
    pub installed: PathBuf,
    /// What the app is signed with.
    pub identity: Option<SigningIdentity>,
}

/// Keep other builds out of `folder` as long as the file is open: they would write other files
/// under the same names. Swift Build refuses a second build too, but only later.
fn lock(folder: &Path) -> Result<fs::File, String> {
    let failed = |error| format!("{}: {error}", folder.display());
    fs::create_dir_all(folder).map_err(failed)?;
    let file = fs::File::create(folder.join("lock")).map_err(failed)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(fs::TryLockError::WouldBlock) => Err(format!(
            "another build uses {}. Wait for it, or choose another folder with -derivedDataPath",
            folder.display()
        )),
        Err(fs::TryLockError::Error(error)) => Err(failed(error)),
    }
}

/// Build, and print what happens.
pub fn build(request: &Request) -> Result<Outcome, String> {
    let engine = find()
        .map_err(|error| format!("{error}. docs/SWIFT_BUILD.md says how to get Swift Build"))?;
    let made = request.derived_data.join("Build");
    let own = made.join("Intermediates.noindex/Paron.build");
    let folders = Folders::new(&made, request.archive);
    let _lock = lock(&own)?;
    let tools = own.join("tools");
    crate::standin::install(&tools).map_err(|error| format!("{}: {error}", tools.display()))?;
    let write = |name: &str, value: &Value| {
        let path = own.join(name);
        fs::write(&path, value.to_string())
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Ok::<_, String>(path)
    };

    let packages = request.derived_data.join("SourcePackages");
    let description = crate::pif::read(request.project, Some(&packages))?;
    for warning in &description.warnings {
        eprintln!("paron: warning: {warning}");
    }
    let project = write("project.pif", &description.objects)?;

    let caches = crate::swift::caches()?.join("swift-build");
    let sdk = sdk_of(request, request.simulator).ok_or(
        "no iOS SDK found. Pass --sdk-root, or set IPHONEOS_SDK or, for the simulator, \
         IPHONESIMULATOR_SDK",
    )?;
    let toolchain = Toolchain::default();
    let mut settings = settings(request.settings, &caches);
    add_signing(&mut settings, request.signing);
    if request.archive.is_some() {
        // What an earlier archive had and this one does not.
        match fs::remove_dir_all(&folders.installed) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!("{}: {error}", folders.installed.display()));
            }
            _ => {}
        }
        let installed = folders.installed.display().to_string();
        settings.insert("DSTROOT".to_string(), installed);
    }
    let guids = guids(&description.objects, request)?;
    let swift = swift_files(&description.objects);
    if !swift.is_empty() {
        match add_swift(&mut settings, &toolchain, &sdk, request) {
            // Another target of the project can have the Swift code.
            Err(error) if !needs(&description.objects, &guids, &swift) => {
                eprintln!("paron: warning: a target with Swift code does not build: {error}");
            }
            result => result?,
        }
    }
    // The function behind `#available`, which clang needs too. For the first iOS that it can be.
    let oldest = target_for(&sdk, "12.2");
    if let Some(library) = crate::swift::runtime_library(&toolchain, &oldest, &own)? {
        add_words(&mut settings, "OTHER_LDFLAGS", [library.display()]);
    }

    // Most projects name the SDK for devices. It has to be there too, or the setting changes.
    let other = sdk_of(request, !request.simulator);
    if other.is_none() {
        settings.insert("SDKROOT".to_string(), name_of_sdk(request).to_string());
    }
    let platforms: Result<Vec<_>, _> = std::iter::once(sdk)
        .chain(other)
        .map(|sdk| platforms::make(&sdk, &caches.join("platforms")))
        .collect();
    let platforms = std::env::join_paths(platforms?).map_err(|error| error.to_string())?;

    let order = write("request.json", &order(request, &folders, &guids, &settings))?;
    let mut libraries = crate::swift::runtime_folders(&toolchain.swiftc)?;
    if let Some(folders) = std::env::var_os("LD_LIBRARY_PATH") {
        libraries.extend(std::env::split_paths(&folders));
    }
    let libraries = std::env::join_paths(libraries).map_err(|error| error.to_string())?;
    let identity = own.join("signing.json");
    let identity = signing::PrivateFile::write(identity, &signing::to_text(request.signing))
        .map_err(|error| format!("the identity to sign with: {error}"))?;
    let program = engine.join("swbuild");
    let failed = |error: std::io::Error| format!("{}: {error}", program.display());
    let mut child = Command::new(&program)
        .arg("build")
        .arg(project)
        .arg("--buildRequestFile")
        .arg(order)
        .env("LD_LIBRARY_PATH", libraries)
        .env("EXTERNAL_TOOLCHAINS_DIR", &tools)
        .env(signing::VARIABLE, &identity.0)
        // Swift Build writes the environment into its files, and this one can have a password.
        .env_remove("PARON_IDENTITY")
        // clang looks for the linker here before it looks beside itself.
        .env("COMPILER_PATH", tools.join("Paron.xctoolchain/usr/bin"))
        .env("XCODE_EXTRA_PLATFORM_FOLDERS", platforms)
        .stdout(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    let mut log = log::Log::new(request.quiet);
    let mut messages = BufReader::new(child.stdout.take().ok_or("no output")?);
    let mut line = Vec::new();
    while messages.read_until(b'\n', &mut line).map_err(failed)? > 0 {
        // The build goes on when nobody reads the output, as with `| head`.
        let _ = log.line(&String::from_utf8_lossy(&line), &mut std::io::stdout());
        line.clear();
    }
    let _ = log.finish(&mut std::io::stdout());
    let status = child.wait().map_err(failed)?;
    Ok(Outcome {
        succeeded: status.success() && log.succeeded,
        failed: log.failed,
        products: folders.products.join(format!(
            "{}-{}",
            request.configuration,
            name_of_sdk(request)
        )),
        installed: folders.installed,
        identity: request.signing.identity.clone(),
    })
}

fn name_of_sdk(request: &Request) -> &'static str {
    if request.simulator {
        "iphonesimulator"
    } else {
        "iphoneos"
    }
}

fn sdk_of(request: &Request, simulator: bool) -> Option<IosSdk> {
    let named = request.sdk_root.filter(|_| simulator == request.simulator);
    if simulator {
        IosSdk::discover_simulator(named)
    } else {
        IosSdk::discover(named)
    }
}

fn target_for(sdk: &IosSdk, version: &str) -> BuildTarget {
    let simulator = if sdk.simulator { "-simulator" } else { "" };
    BuildTarget {
        triple: format!("arm64-apple-ios{version}{simulator}"),
        sdk_path: Some(sdk.root.clone()),
        objc_runtime: ObjcRuntime::default(),
    }
}

type Settings = BTreeMap<String, String>;

/// The settings that a build on Linux needs. The ones of the command line are stronger.
fn settings(command_line: &Settings, caches: &Path) -> Settings {
    let modules = |name: &str| caches.join("modules").join(name).display().to_string();
    let mut settings: Settings = [
        ("ARCHS", "arm64"),
        ("ONLY_ACTIVE_ARCH", "YES"),
        // This needs `sandbox-exec`, which only a Mac has.
        ("DISABLE_TASK_SANDBOXING", "YES"),
        // Nothing takes the place of these tools yet.
        ("GENERATE_INTERMEDIATE_TEXT_BASED_STUBS", "NO"),
        ("ASSETCATALOG_COMPILER_GENERATE_ASSET_SYMBOLS", "NO"),
        // All apps share the compiled modules of the SDK.
        ("SDK_EXPLICIT_MODULES_OUTPUT_PATH", &modules("explicit")),
        ("MODULE_CACHE_DIR", &modules("implicit")),
    ]
    .map(|(name, value)| (name.to_string(), value.to_string()))
    .into();
    settings.extend(command_line.clone());
    let toolchains = settings.entry("TOOLCHAINS".into()).or_default();
    *toolchains = format!("{} {toolchains} $(inherited)", crate::standin::TOOLCHAIN);
    settings
}

/// Let Swift Build sign, with the tool that takes the place of `codesign`.
///
/// It does not look for a certificate itself: it knows only "-", for a signature without one.
/// Then it still finds the entitlements of each target. The tool knows the certificate.
fn add_signing(settings: &mut Settings, options: &SignOptions) {
    // An empty identity is an old way to say that nothing is signed.
    if settings
        .get("CODE_SIGN_IDENTITY")
        .is_some_and(String::is_empty)
    {
        return;
    }
    settings.insert("CODE_SIGN_IDENTITY".into(), "-".into());
    settings.insert("AD_HOC_CODE_SIGNING_ALLOWED".into(), "YES".into());
    // The default is the one in `/usr/bin`.
    settings.insert("CODESIGN".into(), "codesign".into());
    if let Some(team) = &options.team {
        settings.insert("DEVELOPMENT_TEAM".into(), team.clone());
    }
    let option = signing::identity_option(options);
    add_words(settings, "OTHER_CODE_SIGN_FLAGS", [option]);
}

/// Add words to a setting that is a list.
fn add_words<T: ToString>(settings: &mut Settings, name: &str, words: impl IntoIterator<Item = T>) {
    let list = settings
        .entry(name.to_string())
        .or_insert_with(|| "$(inherited)".to_string());
    for word in words {
        *list += " ";
        for character in word.to_string().chars() {
            if matches!(character, ' ' | '"' | '\'' | '\\') {
                list.push('\\');
            }
            list.push(character);
        }
    }
}

fn add_swift(
    settings: &mut Settings,
    toolchain: &Toolchain,
    sdk: &IosSdk,
    request: &Request,
) -> Result<(), String> {
    let target = target_for(sdk, request.deployment_target.unwrap_or(&sdk.version));
    Executor::check_swift_toolchain(&target, toolchain).map_err(|error| error.to_string())?;
    crate::swift::check_compatibility(&target)?;
    let (resources, arguments) = crate::swift::resources_and_arguments(&toolchain.swiftc)?;
    settings.insert(
        "SWIFT_RESOURCE_DIR".to_string(),
        resources.display().to_string(),
    );
    add_words(settings, "OTHER_SWIFT_FLAGS", arguments);
    Ok(())
}

fn contents<'a>(objects: &'a Value, kind: &'a str) -> impl Iterator<Item = &'a Value> {
    let objects = objects.as_array().into_iter().flatten();
    objects.filter(move |it| it["type"] == kind)
}

/// The names that the description has for the files in Swift.
fn swift_files(objects: &Value) -> Vec<&Value> {
    let projects = contents(objects, "project");
    let mut nodes: Vec<&Value> = projects.map(|it| &it["contents"]["groupTree"]).collect();
    let mut found = Vec::new();
    while let Some(node) = nodes.pop() {
        if node["path"]
            .as_str()
            .is_some_and(|it| it.ends_with(".swift"))
        {
            found.push(&node["guid"]);
        }
        nodes.extend(node["children"].as_array().into_iter().flatten());
    }
    found
}

/// Whether one of the targets, or one that they name as a dependency, has one of the files.
fn needs(objects: &Value, targets: &[Value], files: &[&Value]) -> bool {
    let mut targets = targets.to_vec();
    let mut index = 0;
    while let Some(guid) = targets.get(index) {
        let mut all = contents(objects, "target").map(|it| &it["contents"]);
        if let Some(target) = all.find(|it| it["guid"] == *guid) {
            let phases = target["buildPhases"].as_array().into_iter().flatten();
            let mut used = phases.flat_map(|it| it["buildFiles"].as_array().into_iter().flatten());
            if used.any(|it| files.contains(&&it["fileReference"])) {
                return true;
            }
            for other in target["dependencies"].as_array().into_iter().flatten() {
                if !targets.contains(&other["guid"]) {
                    targets.push(other["guid"].clone());
                }
            }
        }
        index += 1;
    }
    false
}

/// The names that the description has for the targets to build.
fn guids(objects: &Value, request: &Request) -> Result<Vec<Value>, String> {
    let project = std::path::absolute(request.project).map_err(|error| error.to_string())?;
    let is_this = |it: &&Value| it["contents"]["path"].as_str().map(Path::new) == Some(&project);
    let project = contents(objects, "project").find(is_this);
    let own = project.and_then(|it| it["contents"]["targets"].as_array());
    let own: Vec<&Value> = own.into_iter().flatten().collect();
    let guid = |name: &String| {
        contents(objects, "target")
            .filter(|it| own.contains(&&it["signature"]))
            .find(|it| it["contents"]["name"] == **name)
            .map(|it| it["contents"]["guid"].clone())
            .ok_or_else(|| format!("the target '{name}' is left out of the project"))
    };
    request.targets.iter().map(guid).collect()
}

/// Where the results go, in the folders that Xcode has too.
struct Folders {
    products: PathBuf,
    intermediates: PathBuf,
    installed: PathBuf,
}

impl Folders {
    fn new(made: &Path, archive: Option<&str>) -> Self {
        let intermediates = made.join("Intermediates.noindex");
        match archive {
            None => Self {
                products: made.join("Products"),
                installed: made.join("Products"),
                intermediates,
            },
            Some(scheme) => {
                let folder = intermediates.join("ArchiveIntermediates").join(scheme);
                Self {
                    products: folder.join("BuildProductsPath"),
                    intermediates: folder.join("IntermediateBuildFilesPath"),
                    installed: folder.join("InstallationBuildProductsLocation"),
                }
            }
        }
    }
}

/// What Swift Build is asked for.
fn order(request: &Request, folders: &Folders, guids: &[Value], settings: &Settings) -> Value {
    let sdk = name_of_sdk(request);
    let headers = folders.intermediates.join("PrecompiledHeaders");
    let parameters = json!({
        "action": if request.archive.is_some() { "install" } else { "build" },
        "configurationName": request.configuration,
        "activeArchitecture": "arm64",
        "activeRunDestination": {
            "platform": sdk,
            "sdk": sdk,
            "targetArchitecture": "arm64",
            "supportedArchitectures": ["arm64"],
            "disableOnlyActiveArch": false,
        },
        "arenaInfo": {
            "derivedDataPath": request.derived_data.display().to_string(),
            "buildProductsPath": folders.products,
            "buildIntermediatesPath": folders.intermediates,
            "pchPath": headers,
            "indexPCHPath": headers,
            "indexEnableDataStore": false,
        },
        "overrides": { "commandLine": { "table": settings } },
    });
    let targets = guids.iter();
    let targets = targets.map(|guid| json!({ "guid": guid, "parameters": parameters }));
    json!({
        "configuredTargets": targets.collect::<Value>(),
        "parameters": parameters,
        "useParallelTargets": true,
        // As the schemes of Xcode do, unless they are told not to.
        "useImplicitDependencies": true,
        "dependencyScope": "workspace",
        "useDryRun": false,
        "continueBuildingAfterErrors": false,
        "hideShellScriptEnvironment": true,
        "showNonLoggedProgress": true,
        "buildCommand": { "command": "build", "style": "buildOnly", "skipDependencies": false },
        "enableIndexBuildArena": false,
        "useLegacyBuildLocations": false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_builds_do_not_use_one_folder() {
        let folder = std::env::temp_dir().join("paron_swift_build_lock");
        let first = lock(&folder).unwrap();
        assert!(lock(&folder).unwrap_err().contains("another build uses"));
        drop(first);
        lock(&folder).unwrap();
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_command_line_is_stronger_than_the_settings_of_linux() {
        let own = [
            ("ARCHS", "arm64e"),
            ("OTHER_LDFLAGS", "-lz"),
            ("TOOLCHAINS", "mine"),
        ];
        let own = own.map(|(name, value)| (name.to_string(), value.to_string()));
        let mut settings = settings(&own.into(), Path::new("/cache"));
        add_words(&mut settings, "OTHER_LDFLAGS", ["/a b/c.a"]);
        add_words(&mut settings, "OTHER_SWIFT_FLAGS", ["-x"]);
        assert_eq!(settings["ARCHS"], "arm64e");
        assert_eq!(settings["OTHER_LDFLAGS"], r"-lz /a\ b/c.a");
        assert_eq!(settings["OTHER_SWIFT_FLAGS"], "$(inherited) -x");
        assert_eq!(settings["TOOLCHAINS"], "paron.tools mine $(inherited)");
        assert_eq!(settings["MODULE_CACHE_DIR"], "/cache/modules/implicit");
    }

    #[test]
    fn a_target_is_found_in_its_own_project() {
        let project = |path: &str, target: &str| json!({"type": "project", "contents": {"path": path, "targets": [target]}});
        let target = |signature: &str| {
            json!({"type": "target", "signature": signature,
                "contents": {"name": "App", "guid": format!("guid-{signature}")}})
        };
        let objects = json!([
            project("/a/Other.xcodeproj", "one"),
            project("/a/App.xcodeproj", "two"),
            target("one"),
            target("two"),
        ]);
        let find = |name: &str| {
            let settings = Settings::new();
            let signing = SignOptions::default();
            let request = Request {
                signing: &signing,
                archive: None,
                project: Path::new("/a/App.xcodeproj"),
                targets: &[name.to_string()],
                configuration: "Debug",
                simulator: true,
                sdk_root: None,
                deployment_target: None,
                derived_data: Path::new("/out"),
                settings: &settings,
                quiet: false,
            };
            guids(&objects, &request)
        };
        assert_eq!(find("App"), Ok(vec![json!("guid-two")]));
        assert!(find("Watch").unwrap_err().contains("'Watch' is left out"));
    }

    #[test]
    fn swift_is_needed_for_a_target_and_its_dependencies() {
        let target = |name: &str, file: &str, other: &[&str]| {
            let others: Vec<_> = other.iter().map(|it| json!({"guid": it})).collect();
            json!({"type": "target", "contents": {"guid": name, "dependencies": others,
                "buildPhases": [{"buildFiles": [{"fileReference": file}]}]}})
        };
        let objects = json!([
            {"type": "project", "contents": {"groupTree": {"children": [
                {"guid": "swift", "path": "a.swift"}, {"guid": "c", "path": "a.c"},
            ]}}},
            target("Kit", "swift", &["App"]),
            target("App", "c", &["Kit"]),
            target("Tool", "c", &["App-not-here"]),
        ]);
        let files = swift_files(&objects);
        assert_eq!(files, [&json!("swift")]);
        assert!(needs(&objects, &[json!("Kit")], &files));
        assert!(needs(&objects, &[json!("App")], &files));
        assert!(!needs(&objects, &[json!("Tool")], &files));
    }

    #[test]
    fn the_script_makes_the_version_that_paron_needs() {
        let script = include_str!("../../../../scripts/build-swift-build.sh");
        assert!(script.contains(&format!("\nversion={VERSION}\n")));
    }

    #[test]
    fn it_is_in_the_folder_beside_the_one_of_paron() {
        assert_eq!(
            beside(Path::new("/opt/paron/bin/paron")),
            Path::new("/opt/paron/lib/paron/swift-build")
        );
    }

    #[test]
    fn another_version_is_an_error() {
        let folder = std::env::temp_dir().join("paron_swift_build_version");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        assert!(
            check(folder.clone())
                .unwrap_err()
                .contains("no Swift Build")
        );

        std::fs::write(folder.join("swbuild"), "").unwrap();
        assert_eq!(check(folder.clone()), Ok(folder.clone()));
        std::fs::write(folder.join("VERSION"), format!("{VERSION}\n")).unwrap();
        assert_eq!(check(folder.clone()), Ok(folder.clone()));
        std::fs::write(folder.join("VERSION"), [0xff]).unwrap();
        assert!(check(folder.clone()).unwrap_err().contains("VERSION"));
        std::fs::write(folder.join("VERSION"), "6.4.3-1\n").unwrap();
        assert!(
            check(folder)
                .unwrap_err()
                .contains("is Swift Build 6.4.3-1")
        );
    }
}
