//! Building with Swift Build, the engine inside Xcode. See `docs/SWIFT_BUILD.md`.

mod check;
mod empty_pods;
mod letter_case;
mod log;
mod mac_programs;
mod modules;
mod names;
mod platforms;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{BufRead, BufReader, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::clang::{COMMON, OPTIONS};
use crate::filetype::{self, Rule};
use crate::ios::IosSdk;
use crate::settings::{ResolvedSettings, Scope};
use crate::sign::{SignOptions, SigningIdentity};
use crate::standin::signing;
use crate::swift::{BuildTarget, Toolchain, compatibility};

pub use check::{Report, examine, other_system, sdk_name};
use empty_pods::EmptyPods;

/// The variables that give Swift Build its platforms. Xcode knows them too: with the second one, its
/// `xcodebuild` finds no SDK, and `/usr/bin/ld` and others ask it for that.
pub(crate) const OWN_PLATFORMS: [&str; 2] = [
    "XCODE_EXTRA_PLATFORM_FOLDERS",
    "XCODE_ONLY_EXTRA_PLATFORM_FOLDERS",
];

/// The version that `scripts/build-swift-build.sh` makes, and that `paron` is tested with.
pub const VERSION: &str = "6.4.4-2";

/// What a toolchain of `paron tools` has beside the folder of its programs: a link to Swift Build.
pub(crate) const LINK: &str = "swift-build";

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
    let link = above.join(LINK);
    if link.is_symlink() {
        return link;
    }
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
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(format!("{}/VERSION: {error}", folder.display()))
        }
        _ => Ok(folder),
    }
}

/// What to build.
#[derive(Debug)]
pub struct Request<'a> {
    /// The `.xcodeproj` or `.xcworkspace`.
    pub project: &'a Path,
    /// The targets, each with its project.
    pub targets: &'a [(PathBuf, String)],
    /// The configuration of the first project.
    pub configuration: &'a str,
    /// The name for all projects. Each project without it takes its own default.
    pub named_configuration: Option<&'a str>,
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
    let write = |name: &str, value: &dyn std::fmt::Display| {
        let path = own.join(name);
        fs::write(&path, value.to_string())
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Ok::<_, String>(path)
    };

    let sdk = sdk_of(request, request.simulator)?.ok_or(
        "no iOS SDK found. Install it with `paron sdk install`, pass --sdk-root, or set \
         IPHONEOS_SDK or, for the simulator, IPHONESIMULATOR_SDK",
    )?;
    let scope = scope_of(request, &sdk.version);
    let packages = request.derived_data.join("SourcePackages");
    let mut description = crate::pif::read(request.project, Some(&packages), &scope)?;
    choose_platform(&mut description.objects);
    // The compiler of a Mac does it without an option.
    if cfg!(not(target_os = "macos")) {
        allow_cxx_in_libraries(&mut description.objects);
    }
    use_bash(&mut description.objects);
    for warning in &description.warnings {
        eprintln!("paron: warning: {warning}");
    }
    let links = own.join("names");
    names::link(&mut description.objects, &description.names, &links)
        .map_err(|error| format!("{}: {error}", links.display()))?;
    crate::pif::sign_again(&mut description.objects);
    let project = write("project.pif", &description.objects)?;

    let caches = crate::swift::caches()?.join("swift-build");
    let toolchain = Toolchain::default();
    let modules = caches.join("modules");
    let _modules = modules::open(&modules, modules::LIMIT)
        .map_err(|error| format!("{}: {error}", modules.display()))?;
    let mut settings = settings(request.settings, &caches);
    if cfg!(not(target_os = "macos")) {
        let file = write("mac-paths.sh", &mac_paths())?;
        settings.insert("BASH_ENV".to_string(), file.display().to_string());
        add_libraries(&mut settings, &own.join("libraries"))?;
        keep_code_for_tests(&mut settings);
    }
    let scope = Scope {
        products_dir: Some(folders.products_of(request)),
        ..scope
    };
    let mut targets =
        settings_of_targets(&description.objects, request.named_configuration, &scope);
    for (name, reason) in not_possible(&targets) {
        eprintln!("paron: warning: {}", left_out_setting(name, reason));
        if name == LTO {
            for name in ["OTHER_CFLAGS", "OTHER_CPLUSPLUSFLAGS"] {
                add_words(&mut settings, name, ["-fno-lto"]);
            }
        } else if name != "ENABLE_ENHANCED_SECURITY" {
            settings.insert(name.to_string(), "NO".to_string());
        }
    }
    // Also `NO` is an argument that clang does not know.
    for language in ["C", "CPLUSPLUS"] {
        let name = format!("CLANG_ENABLE_{language}_TYPED_ALLOCATOR_SUPPORT");
        settings.insert(name, "compiler-default".to_string());
    }
    if !description.compiled.is_empty() {
        let option = crate::standin::compiled_option(&description.compiled)
            .map_err(|error| format!("the files that a Mac compiled: {error}"))?;
        for name in [
            "IBC_OTHER_FLAGS",
            "IBSC_OTHER_FLAGS",
            "ASSETCATALOG_OTHER_FLAGS",
        ] {
            add_words(&mut settings, name, [&option]);
        }
    }
    add_signing(&mut settings, request.signing);
    if request.archive.is_some() {
        // What an earlier archive had and this one does not.
        match fs::remove_dir_all(&folders.installed) {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                return Err(format!("{}: {error}", folders.installed.display()));
            }
            _ => {}
        }
        let installed = folders.installed.display().to_string();
        settings.insert("DSTROOT".to_string(), installed);
    }
    let guids = guids(&description.objects, request)?;
    let path = std::env::var_os("PATH").unwrap_or_default();
    check_programs_for_pods(&description.objects, &guids, &path)?;
    check_kinds(&description.objects, &guids, &sdk.root)?;
    let pods = with_makers(&description.objects, &guids);
    let pods = targets
        .iter()
        .filter(|(target, _)| pods.iter().any(|it| it["guid"] == target["guid"]));
    let pods = EmptyPods::find(pods.map(|(_, it)| it), empty_pods::cache().as_deref());
    if let Some(message) = pods.error() {
        return Err(message);
    }
    if let Some(message) = pods.warning() {
        eprintln!("paron: warning: {message}");
    }
    let used = files_of_targets(&description.objects, &guids);
    let scripts = if cfg!(target_os = "macos") {
        Vec::new()
    } else {
        let used = with_dependencies(&description.objects, &guids);
        targets.retain(|(target, _)| used.iter().any(|it| it["guid"] == target["guid"]));
        mac_programs::scripts(&targets, request.archive.is_some())
    };
    let cache = caches.join("platforms");
    // The disk of a Mac has no case.
    if cfg!(not(target_os = "macos")) {
        let files = files_with(&description.objects, letter_case::is_framework);
        let files = files.into_iter().map(|(_, path)| path);
        let settings_of_used = targets.iter().map(|(_, it)| it);
        let products = folders.products_of(request);
        let platform = platforms::make(&sdk, &cache)?;
        let root = platforms::sdk_in(&platform, &sdk);
        let headers = letter_case::headers_of(&root)
            .map_err(|error| format!("{}: {error}", root.display()))?;
        let folder = platform.join("headers");
        let mut named = letter_case::Named::default();
        for (project, files) in c_files(&description.objects) {
            let own = settings_of_used.clone();
            let own = own.filter(|it| Path::new(it.text("SRCROOT")) == project);
            let folders: BTreeSet<_> = own
                .flat_map(|it| letter_case::header_folders(it, request.derived_data))
                .collect();
            let folders: Vec<_> = folders.into_iter().collect();
            named.extend(letter_case::headers_in_other_case(&files, &folders));
        }
        let list = letter_case::list(
            files,
            settings_of_used,
            &products,
            &named,
            &headers,
            &folder,
        );
        let options = letter_case::options(&write("letter-case.json", &list)?, &folder);
        for name in ["OTHER_CFLAGS", "OTHER_CPLUSPLUSFLAGS"] {
            add_words(&mut settings, name, options.iter().map(String::as_str));
        }
        let words = options.iter().flat_map(|it| ["-Xcc", it.as_str()]);
        add_words(&mut settings, "OTHER_SWIFT_FLAGS", words);
    }
    if let Some(message) = mac_programs::warning(&scripts) {
        eprintln!("paron: warning: {message}");
    }
    for (kinds, area) in [
        (&["storyboard", "xib"][..], "storyboards and xibs"),
        (&["xcassets"], "asset catalogues"),
    ] {
        let files = files_with(&description.objects, |path| {
            kinds.contains(&crate::package::kind_of(Path::new(path)).as_str())
        });
        if files
            .iter()
            .any(|(it, _)| used.iter().any(|(file, _)| file == it))
        {
            eprintln!("paron: warning: support for {area} is experimental");
        }
    }
    let swift = files_with(&description.objects, is_swift);
    if !swift.is_empty() {
        let is_needed = used
            .iter()
            .any(|(it, _)| swift.iter().any(|(file, _)| file == it));
        match add_swift(&mut settings, &toolchain, &sdk) {
            // Another target of the project can have the Swift code.
            Err(error) if !is_needed => {
                eprintln!("paron: warning: a target with Swift code does not build: {error}");
            }
            result => result?,
        }
    }
    // The functions that clang calls. For the first iOS that it can be.
    let oldest = target_for(&sdk, "12.2");
    if let Some(library) = crate::swift::runtime_library(&toolchain, &oldest, &own)? {
        add_words(&mut settings, "OTHER_LDFLAGS", [library.display()]);
    }

    // Most projects name the SDK for devices. It has to be there too, or the setting changes.
    let other = sdk_of(request, !request.simulator)?;
    if other.is_none() {
        if let Some(program) = program_for_this_computer(&description.objects, &guids) {
            let missing = match request.simulator {
                true => "iphoneos",
                false => "iphonesimulator",
            };
            return Err(format!(
                "a Swift package has a program for this computer, {program}. To build it, paron \
                 needs both SDKs, and {missing} is not installed (`paron sdk install`)"
            ));
        }
        settings.insert("SDKROOT".to_string(), name_of_sdk(request).to_string());
    }
    let computer = platforms::of_a_mac(&sdk, &cache)?;
    let platforms: Result<Vec<_>, _> = std::iter::once(sdk)
        .chain(other)
        .map(|sdk| platforms::make(&sdk, &cache))
        .collect();
    let platforms = platforms?.into_iter().chain(computer);
    let platforms = std::env::join_paths(platforms).map_err(|error| error.to_string())?;

    let order = write("request.json", &order(request, &folders, &guids, &settings))?;
    let (programs, mut libraries) = crate::swift::programs_and_libraries(&toolchain.swiftc)?;
    let path = path_with(programs, &path)?;
    if let Some(folders) = std::env::var_os("LD_LIBRARY_PATH") {
        libraries.extend(std::env::split_paths(&folders));
    }
    let libraries = std::env::join_paths(libraries).map_err(|error| error.to_string())?;
    let identity = own.join("signing.json");
    let identity = signing::PrivateFile::write(identity, &signing::to_text(request.signing))
        .map_err(|error| format!("the identity to sign with: {error}"))?;
    let program = engine.join("swbuild");
    let failed = |error: std::io::Error| format!("{}: {error}", program.display());
    let mut command = Command::new(&program);
    command
        .arg("build")
        .arg(project)
        .arg("--buildRequestFile")
        .arg(order)
        .env("PATH", path)
        .env("LD_LIBRARY_PATH", libraries)
        .env("EXTERNAL_TOOLCHAINS_DIR", &tools)
        .env(signing::VARIABLE, &identity.0)
        // Swift Build writes the environment into its files, and this one can have a password.
        .env_remove("PARON_IDENTITY")
        // clang looks for the linker here before it looks beside itself.
        .env("COMPILER_PATH", tools.join("Paron.xctoolchain/usr/bin"))
        .env(OWN_PLATFORMS[0], platforms)
        // On a Mac, Xcode has a platform with the same name.
        .env(OWN_PLATFORMS[1], "YES")
        .stdout(Stdio::piped())
        // In a terminal, clang adds the width of it to its arguments. Then the modules of the SDK in
        // the shared folder do not match, and each build compiles them again.
        .stderr(Stdio::piped());
    let mut run = || -> std::io::Result<(bool, log::Log)> {
        let mut child = command.spawn()?;
        let mut errors = child.stderr.take().ok_or(ErrorKind::BrokenPipe)?;
        let errors = std::thread::spawn(move || {
            if std::io::copy(&mut errors, &mut std::io::stderr()).is_err() {
                // The build goes on when nobody reads them.
                let _ = std::io::copy(&mut errors, &mut std::io::sink());
            }
        });
        let mut log = log::Log::new(request.quiet);
        let mut messages = BufReader::new(child.stdout.take().ok_or(ErrorKind::BrokenPipe)?);
        let mut line = Vec::new();
        while messages.read_until(b'\n', &mut line)? > 0 {
            // The build goes on when nobody reads the output, as with `| head`.
            let _ = log.line(&String::from_utf8_lossy(&line), &mut std::io::stdout());
            line.clear();
        }
        let _ = log.finish(&mut std::io::stdout());
        let status = child.wait()?;
        let _ = errors.join();
        Ok((status.success() && log.succeeded, log))
    };
    let (mut succeeded, mut log) = run().map_err(failed)?;
    // Both happen sometimes on Linux. The next build goes on where this one stopped.
    let reason = if log.crashed {
        // In the library that waits for the output of the tools.
        Some("Swift Build crashed")
    } else if log.has_busy_script() {
        // Swift Build wrote the script while it started another program, which had the file open too for
        // a moment.
        Some("a script did not start (Text file busy)")
    } else {
        None
    };
    if !succeeded && let Some(reason) = reason {
        eprintln!("paron: warning: {reason}, so paron starts Swift Build once more");
        (succeeded, log) = run().map_err(failed)?;
        if log.crashed {
            eprintln!("error: Swift Build crashed");
        }
    }
    if let Some(message) = mac_programs::error(&scripts, &log.failed_scripts) {
        eprintln!("error: {message}");
    }
    if !succeeded && let Some(message) = missing_compilers(&description.objects, &guids) {
        eprintln!("paron: note: {message}");
    }
    // The first time was before all the messages of the build.
    if !succeeded && let Some(message) = pods.warning() {
        eprintln!("paron: note: {message}");
    }
    Ok(Outcome {
        succeeded,
        failed: log.failed,
        products: folders.products_of(request),
        installed: folders.installed,
        identity: request.signing.identity.clone(),
    })
}

/// The `PATH` for Swift Build, which takes the folder of the first `swiftc` there as the one of the
/// toolchain. The toolchain comes just before it, so that all other programs stay the same.
fn path_with(toolchain: PathBuf, path: &OsStr) -> Result<OsString, String> {
    let mut folders: Vec<PathBuf> = std::env::split_paths(path).collect();
    let first = folders
        .iter()
        .position(|folder| folder.join("swiftc").is_file());
    folders.insert(first.unwrap_or(0), toolchain);
    std::env::join_paths(folders).map_err(|error| error.to_string())
}

/// What the settings of a build depend on. `version` is the one of the SDK.
fn scope_of(request: &Request, version: &str) -> Scope {
    Scope {
        // For the settings with a condition.
        sdk: Some(format!("{}{version}", name_of_sdk(request))),
        arch: Some("arm64".to_string()),
        overrides: request.settings.clone(),
        ..Scope::default()
    }
}

pub fn name_of_sdk(request: &Request) -> &'static str {
    if request.simulator {
        "iphonesimulator"
    } else {
        "iphoneos"
    }
}

/// What is wrong with the SDKs that a build looks for: with one that is damaged, or that is not where
/// the user says. One that is not installed is not in the list.
pub fn wrong_sdks(request: &Request) -> Vec<String> {
    let sdks = [request.simulator, !request.simulator].map(|it| sdk_of(request, it));
    sdks.into_iter().filter_map(Result::err).collect()
}

fn sdk_of(request: &Request, simulator: bool) -> Result<Option<IosSdk>, String> {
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
        sdk: sdk.root.clone(),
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
        // Nothing takes the place of this tool yet.
        ("GENERATE_INTERMEDIATE_TEXT_BASED_STUBS", "NO"),
        // Xcode shows its previews in another way now. The old way makes each function of a program
        // replaceable.
        ("ENABLE_PREVIEWS", "NO"),
        // Only an editor reads the index. Without a folder for it, the one of a package goes into
        // the folder of the project, with an argument of the compiler as its name.
        ("COMPILER_INDEX_STORE_ENABLE", "NO"),
        // All apps share the compiled modules of the SDK.
        (
            "SDK_EXPLICIT_MODULES_OUTPUT_PATH",
            &modules(modules::EXPLICIT),
        ),
        ("MODULE_CACHE_DIR", &modules(modules::IMPLICIT)),
        // On a Mac, the compiler gets a file from here with the names of all files in the SDK. Its
        // path is a part of the names of the modules, so with one for each build folder, no app
        // finds the modules of another one.
        ("SDK_STAT_CACHE_DIR", &caches.display().to_string()),
    ]
    .map(|(name, value)| (name.to_string(), value.to_string()))
    .into();
    // This only warns about comments, and the open clang can crash in it. It looks for the comments
    // of a method in the file of the `@implementation`, also when the method is in an included one.
    if cfg!(not(target_os = "macos")) {
        let name = "CLANG_WARN_DOCUMENTATION_COMMENTS";
        settings.insert(name.to_string(), "NO".to_string());
    }
    settings.extend(command_line.clone());
    let toolchains = settings.entry("TOOLCHAINS".into()).or_default();
    *toolchains = format!("{} {toolchains} $(inherited)", crate::standin::TOOLCHAIN);
    // Swift Build names the folder of the modules also for C++ that uses none. The clang of Apple
    // accepts that, but the open one warns, and some projects stop at each warning.
    if !settings.contains_key("CLANG_MODULE_CACHE_PATH") {
        settings.insert("CLANG_MODULE_CACHE_PATH".into(), String::new());
        let folder = settings["MODULE_CACHE_DIR"].clone();
        // The compiler of Swift gets its folder from the same setting.
        let words = ["-module-cache-path", &folder];
        add_words(&mut settings, "OTHER_SWIFT_FLAGS", words);
        let option = format!("-fmodules-cache-path={folder}");
        for name in ["OTHER_CFLAGS", "OTHER_CPLUSPLUSFLAGS"] {
            let words = [
                "--start-no-unused-arguments",
                &option,
                "--end-no-unused-arguments",
            ];
            add_words(&mut settings, name, words);
        }
    }
    // These come first, so that an option of the project is stronger.
    settings.insert("PARON_COMMON_NO".into(), COMMON.into());
    let common = "$(PARON_COMMON_$(GCC_NO_COMMON_BLOCKS))";
    let options = OPTIONS.join(" ");
    for (name, words) in [
        ("OTHER_CFLAGS", format!("{common} {options}")),
        (
            "OTHER_SWIFT_FLAGS",
            OPTIONS.map(|it| format!("-Xcc {it}")).join(" "),
        ),
        ("OTHER_CPLUSPLUSFLAGS", options),
    ] {
        let own = settings.get(name).map_or("$(inherited)", String::as_str);
        settings.insert(name.into(), format!("{words} {own}"));
    }
    settings
}

/// An empty identity on the command line is an old way to say that nothing is signed.
pub fn has_empty_identity(command_line: &BTreeMap<String, String>) -> bool {
    let identity = command_line.get("CODE_SIGN_IDENTITY");
    identity.is_some_and(String::is_empty)
}

/// Let Swift Build sign, with the tool that takes the place of `codesign`.
///
/// It does not look for a certificate itself: it knows only "-", for a signature without one.
/// Then it still finds the entitlements of each target. The tool knows the certificate.
fn add_signing(settings: &mut Settings, options: &SignOptions) {
    if has_empty_identity(settings) {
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

/// Say where the libraries of Swift are that an older iOS does not have, for Swift Build and for the
/// linker.
fn add_libraries(settings: &mut Settings, folder: &Path) -> Result<(), String> {
    compatibility::write(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let name = "SWIFT_STDLIB_TOOL_TOOLCHAINS";
    let toolchains = settings.entry(name.into());
    toolchains.or_insert_with(|| "$(EFFECTIVE_TOOLCHAINS_DIRS)".into());
    add_words(settings, name, [folder.display()]);
    let option = format!("-L{}", folder.join(compatibility::STATIC).display());
    add_words(settings, "OTHER_LDFLAGS", [option]);
    // `lld` takes a function from the first library that has it. The compiler names this one after
    // `libswiftCore`, which has the same functions only since iOS 17.
    for version in ["15", "16"] {
        let name = format!("PARON_LIBRARY_FOR_{version}");
        settings.insert(name, "-lswiftCompatibilityPacks".to_string());
    }
    let name = "$(PARON_LIBRARY_FOR_$(IPHONEOS_DEPLOYMENT_TARGET:base))";
    add_words(settings, "OTHER_LDFLAGS", [name]);
    Ok(())
}

/// With `ENABLE_TESTABILITY`, a program keeps code that only its tests use. Swift Build gives
/// `-rdynamic` to clang for it, and clang gives `-export_dynamic` to the linker. But it leaves that out
/// without a message when it does not know the version of the linker.
fn keep_code_for_tests(settings: &mut Settings) {
    for (is_on, options) in [("YES", "-Xlinker -export_dynamic"), ("NO", "")] {
        settings.insert(format!("PARON_EXPORT_{is_on}"), options.to_string());
    }
    let name = "$(PARON_EXPORT_$(LD_EXPORT_GLOBAL_SYMBOLS))";
    add_words(settings, "OTHER_LDFLAGS", [name]);
}

fn add_swift(settings: &mut Settings, toolchain: &Toolchain, sdk: &IosSdk) -> Result<(), String> {
    crate::swift::check_version(toolchain, sdk)?;
    if cfg!(target_os = "macos") {
        add_words(
            settings,
            "OTHER_SWIFT_FLAGS",
            crate::swift::plugins_of_xcode(sdk),
        );
        return Ok(());
    }
    let (resources, arguments) = crate::swift::resources_and_arguments(&toolchain.swiftc)?;
    crate::swift::cxx::make_modules(&toolchain.swiftc, &resources, sdk)?;
    settings.insert(
        "SWIFT_RESOURCE_DIR".to_string(),
        resources.display().to_string(),
    );
    add_words(settings, "OTHER_SWIFT_FLAGS", arguments);
    // Only a target with the mode `objcxx` finds a setting with its name.
    for (part, word) in CXX_IN_LIBRARIES.into_iter().enumerate() {
        settings.insert(format!("PARON_CXX_{part}_objcxx"), word.to_string());
        let name = format!("$(PARON_CXX_{part}_$(SWIFT_OBJC_INTEROP_MODE))");
        add_words(settings, "OTHER_SWIFT_FLAGS", [name]);
    }
    let headers = resources.join(crate::swift::BRIDGING);
    for name in ["OTHER_CFLAGS", "OTHER_CPLUSPLUSFLAGS"] {
        let words = ["-idirafter".to_string(), headers.display().to_string()];
        add_words(settings, name, words);
    }
    Ok(())
}

fn contents<'a>(objects: &'a Value, kind: &'a str) -> impl Iterator<Item = &'a Value> {
    let objects = objects.as_array().into_iter().flatten();
    objects.filter(move |it| it["type"] == kind)
}

const RUNTIME: &str = "the library that the app needs for it is only in Xcode";
const ALLOCATORS: &str = "the clang of Linux has no typed allocators";

/// The option for clang that asks for the same as `LLVM_LTO`.
const LTO: &str = "-flto";
const NO_LTO: &str = "the linker of Linux cannot read the files that clang makes for it";

/// The settings that stop a build on Linux, or that nothing applies, and why. The app works
/// without each of them.
const NOT_POSSIBLE: [(&str, &str); 13] = [
    ("ENABLE_ADDRESS_SANITIZER", RUNTIME),
    ("ENABLE_THREAD_SANITIZER", RUNTIME),
    ("ENABLE_UNDEFINED_BEHAVIOR_SANITIZER", RUNTIME),
    ("CLANG_COVERAGE_MAPPING", RUNTIME),
    ("GCC_INSTRUMENT_PROGRAM_FLOW_ARCS", RUNTIME),
    ("CLANG_INSTRUMENT_FOR_OPTIMIZATION_PROFILING", RUNTIME),
    ("LLVM_LTO", NO_LTO),
    (
        "MERGED_BINARY_TYPE",
        "the linker of Linux cannot merge libraries",
    ),
    ("CLANG_ENABLE_C_TYPED_ALLOCATOR_SUPPORT", ALLOCATORS),
    ("CLANG_ENABLE_CPLUSPLUS_TYPED_ALLOCATOR_SUPPORT", ALLOCATORS),
    (
        "ENABLE_POINTER_AUTHENTICATION",
        "the app is for arm64 only, and not for arm64e",
    ),
    (
        "ENABLE_MODULE_VERIFIER",
        "nothing checks the headers of the frameworks",
    ),
    // This one stays on. The allocators are a part of it.
    ("ENABLE_ENHANCED_SECURITY", ALLOCATORS),
];

/// The targets of the projects, each with its settings. A package has no project file, so its
/// targets are not here.
fn settings_of_targets<'a>(
    objects: &'a Value,
    configuration: Option<&str>,
    scope: &Scope,
) -> Vec<(&'a Value, ResolvedSettings)> {
    let mut all = Vec::new();
    for project in contents(objects, "project").map(|it| &it["contents"]) {
        let text = |name: &str| Path::new(project[name].as_str().unwrap_or_default());
        let (path, folder) = (text("path"), text("projectDirectory"));
        let Ok((file, _)) = crate::xcproj::open(path) else {
            continue;
        };
        let scope = Scope {
            project_dir: folder.to_path_buf(),
            ..scope.clone()
        };
        let own = project["targets"].as_array().map_or(&[][..], Vec::as_slice);
        let targets = contents(objects, "target").filter(|it| own.contains(&it["signature"]));
        let Some(configuration) = &file.configuration_for(configuration) else {
            continue;
        };
        // Swift Build reports what it cannot read.
        all.extend(targets.filter_map(|target| {
            let target = &target["contents"];
            let name = target["name"].as_str()?;
            let settings = file.written_settings(name, configuration, &scope).ok()?;
            Some((target, settings))
        }));
    }
    all
}

/// The settings of the targets that are not possible here, and such options for clang.
fn not_possible(targets: &[(&Value, ResolvedSettings)]) -> Vec<(&'static str, &'static str)> {
    let is_on = |name: &str| {
        let mut values = targets.iter().map(|(_, it)| it.text(name));
        values.any(|it| !["", "NO", "none", "compiler-default"].contains(&it))
    };
    let mut all = NOT_POSSIBLE.to_vec();
    all.retain(|(name, _)| is_on(name));
    let mut options = targets.iter().flat_map(|(_, it)| {
        let mut options = it.list("OTHER_CFLAGS");
        options.extend(it.list("OTHER_CPLUSPLUSFLAGS"));
        options
    });
    if options.any(|it| it == LTO || it.starts_with("-flto=")) {
        all.push((LTO, NO_LTO));
    }
    all
}

/// What to say about a setting that is [`not_possible`].
fn left_out_setting(name: &str, reason: &str) -> String {
    let part = match name {
        "ENABLE_ENHANCED_SECURITY" => "a part of ",
        _ => "",
    };
    format!("{part}{name} is not used: {reason}")
}

/// Build a project that names no SDK for the platform of the build. On a Mac, Swift Build takes
/// the SDK of macOS first and then changes it. On Linux there is none to start with.
fn choose_platform(objects: &mut Value) {
    for object in objects.as_array_mut().into_iter().flatten() {
        let is_project = object["type"] == "project";
        let configurations = object["contents"]["buildConfigurations"].as_array_mut();
        for configuration in configurations.into_iter().flatten() {
            // The file with settings can name one.
            let has_file = !configuration["baseConfigurationFileReference"].is_null();
            let Some(settings) = configuration["buildSettings"].as_object_mut() else {
                continue;
            };
            let names_none = match settings.get("SDKROOT") {
                Some(sdk) => sdk == "",
                None => is_project && !has_file,
            };
            if names_none {
                settings.insert("SDKROOT".to_string(), json!("auto"));
            }
        }
    }
}

/// For a library whose Swift interface has types of C++. The compiler of Xcode accepts them, and the
/// open one only with this option, which the Swift project has for its own modules.
const CXX_IN_LIBRARIES: [&str; 2] = ["-enable-experimental-feature", "AssumeResilientCxxTypes"];

/// Add [`CXX_IN_LIBRARIES`] for the targets that ask for C++ with an option, as each package does.
/// The others have the setting `SWIFT_OBJC_INTEROP_MODE`. An option in a configuration file is not
/// seen, because only Swift Build reads these files.
fn allow_cxx_in_libraries(objects: &mut Value) {
    let asks = |word: &str| {
        let mode = word.strip_prefix("-cxx-interoperability-mode=");
        mode.is_some_and(|it| it != "off")
    };
    for object in objects.as_array_mut().into_iter().flatten() {
        let configurations = object["contents"]["buildConfigurations"].as_array_mut();
        for configuration in configurations.into_iter().flatten() {
            let settings = configuration["buildSettings"].as_object_mut();
            for (name, words) in settings.into_iter().flatten() {
                // A condition can follow the name, such as `[sdk=iphoneos*]`.
                if name.split('[').next() != Some("OTHER_SWIFT_FLAGS") {
                    continue;
                }
                match words {
                    Value::Array(words) if words.iter().filter_map(Value::as_str).any(asks) => {
                        words.extend(CXX_IN_LIBRARIES.map(Value::from));
                    }
                    Value::String(words) if words.split_whitespace().any(asks) => {
                        *words = format!("{words} {}", CXX_IN_LIBRARIES.join(" "));
                    }
                    _ => {}
                }
            }
        }
    }
}

const SCRIPT: &str = "com.apple.buildphase.shell-script";

/// What runs a script of CocoaPods, whose path follows.
///
/// The scripts name `/bin/sh`, which is `bash` on a Mac and often another shell on Linux. One of
/// them calls `/usr/bin/codesign`, which Linux does not have: the function has that name, and
/// starts the one of the toolchain. The option stops a script at an error in `$(…)`, as in
/// `/bin/sh`. The old `bash` of a Mac does not have it.
const BASH_FOR_PODS: &str = r#"exec bash -c 'shopt -s inherit_errexit 2>/dev/null; /usr/bin/codesign() { codesign "$@"; }; . "$0"'"#;

/// The shell that a Mac has as `/bin/sh`. On Linux that name is often another one, without lists such
/// as `FILES=(a b)`. This one starts the function of [`mac_paths`] with that name.
const BASH_AS_SH: &str = r#"/usr/bin/env -S bash -c '/bin/sh "$0"'"#;

/// What gives a script on Linux the programs of a Mac by their full path, such as
/// `/usr/bin/codesign`.
fn mac_paths() -> String {
    let functions = crate::standin::tools_for_scripts().map(|tool| {
        let folder = if tool == "PlistBuddy" {
            "/usr/libexec"
        } else {
            "/usr/bin"
        };
        format!("{folder}/{tool}() {{ command {tool} \"$@\"; }}\n")
    });
    include_str!("mac-paths.sh").to_string() + &functions.collect::<String>()
}

/// Run the scripts of a project, and the ones that CocoaPods writes, in the shell that they have on
/// a Mac.
fn use_bash(objects: &mut Value) {
    for object in objects.as_array_mut().into_iter().flatten() {
        let phases = object["contents"]["buildPhases"].as_array_mut();
        for phase in phases.into_iter().flatten() {
            if phase["type"] != SCRIPT || phase["shellPath"] != "/bin/sh" {
                continue;
            }
            // Only the path, in quotes.
            let script = phase["scriptContents"].as_str().unwrap_or_default().trim();
            let path = script
                .strip_prefix('"')
                .and_then(|it| it.strip_suffix(".sh\""));
            if path.is_some_and(|it| it.contains("/Target Support Files/") && !it.contains('"')) {
                phase["scriptContents"] = json!(format!("{BASH_FOR_PODS} {script}\n"));
            }
            if cfg!(not(target_os = "macos")) {
                phase["shellPath"] = json!(BASH_AS_SH);
            }
        }
    }
}

/// Stop when a program for the scripts of CocoaPods is missing. Without `file`, one goes on and
/// leaves code for other processors in the app.
fn check_programs_for_pods(objects: &Value, targets: &[Value], path: &OsStr) -> Result<(), String> {
    let is_for_pods = |phase: &Value| {
        let script = phase["scriptContents"].as_str();
        script.is_some_and(|it| it.starts_with(BASH_FOR_PODS))
    };
    let targets = with_dependencies(objects, targets);
    let mut phases = targets
        .iter()
        .flat_map(|it| it["buildPhases"].as_array().into_iter().flatten());
    if !phases.any(is_for_pods) {
        return Ok(());
    }
    let missing: Vec<&str> = ["bash", "file", "rev", "rsync"]
        .into_iter()
        .filter(|it| crate::doctor::find_program(it, path).is_none())
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!(
        "the scripts of CocoaPods need {}, which this computer does not have. Install what is \
         missing (Ubuntu: `apt install bash bsdextrautils file rsync`)",
        missing.join(", ")
    ))
}

/// The files of the projects that `wanted` takes, each with its path in the group that has it. For
/// a file with languages, the target names the group of them.
fn files_with(objects: &Value, wanted: impl Fn(&str) -> bool) -> Vec<(&Value, &str)> {
    let projects = contents(objects, "project");
    let roots = projects.map(|it| (&it["contents"]["groupTree"], None));
    let mut nodes: Vec<(&Value, Option<&Value>)> = roots.collect();
    let mut found = Vec::new();
    while let Some((node, languages)) = nodes.pop() {
        let guid = languages.unwrap_or(&node["guid"]);
        let path = node["path"].as_str().filter(|it| wanted(it));
        found.extend(path.map(|path| (guid, path)));
        let languages = (node["type"] == "variantGroup").then_some(guid);
        let children = node["children"].as_array().into_iter().flatten();
        nodes.extend(children.map(|it| (it, languages)));
    }
    found
}

/// The folder of each project, and the full paths of its files with C, C++ or Objective-C.
fn c_files(objects: &Value) -> Vec<(&Path, Vec<PathBuf>)> {
    let projects = contents(objects, "project").map(|it| &it["contents"]);
    let files = projects.map(|project| {
        let root = Path::new(project["projectDirectory"].as_str().unwrap_or_default());
        let mut nodes = vec![(&project["groupTree"], root.to_path_buf())];
        let mut files = Vec::new();
        while let Some((node, folder)) = nodes.pop() {
            let path = node["path"].as_str().unwrap_or_default();
            let path = match node["sourceTree"].as_str() {
                Some("<group>" | "<absolute>") => folder.join(path),
                Some("SOURCE_ROOT") => root.join(path),
                // Such as a file that the build makes.
                _ => continue,
            };
            let kind = node["fileType"].as_str().unwrap_or_default();
            if kind.starts_with("sourcecode.c.") || kind.starts_with("sourcecode.cpp.") {
                files.push(path);
                continue;
            }
            let children = node["children"].as_array().into_iter().flatten();
            nodes.extend(children.map(|it| (it, path.clone())));
        }
        (root, files)
    });
    files.collect()
}

/// The name of a target of a package that is a program for the computer that builds. A plugin has the
/// same type and nothing to build.
fn program_for_this_computer<'a>(objects: &'a Value, guids: &[Value]) -> Option<&'a str> {
    let used = with_dependencies(objects, guids);
    let program = used.into_iter().find(|it| {
        it["productTypeIdentifier"] == "com.apple.product-type.tool.host-build"
            && it["buildPhases"]
                .as_array()
                .is_some_and(|it| !it.is_empty())
    })?;
    program["name"].as_str()
}

fn is_swift(path: &str) -> bool {
    path.ends_with(".swift")
}

/// The targets, and the ones that they name as dependencies.
fn with_dependencies<'a>(objects: &'a Value, targets: &[Value]) -> Vec<&'a Value> {
    let mut targets = targets.to_vec();
    let mut index = 0;
    let mut found = Vec::new();
    while let Some(guid) = targets.get(index) {
        let mut all = contents(objects, "target").map(|it| &it["contents"]);
        if let Some(target) = all.find(|it| it["guid"] == *guid) {
            found.push(target);
            for other in target["dependencies"].as_array().into_iter().flatten() {
                if !targets.contains(&other["guid"]) {
                    targets.push(other["guid"].clone());
                }
            }
        }
        index += 1;
    }
    found
}

/// The targets with their dependencies, and the ones that make a file that one of them uses. An app
/// links `Pods_App.framework` and does not name the target that makes it.
fn with_makers<'a>(objects: &'a Value, targets: &[Value]) -> Vec<&'a Value> {
    let paths = files_with(objects, |_| true);
    let paths: HashMap<&Value, &str> = paths.into_iter().collect();
    let mut targets = targets.to_vec();
    loop {
        let found = with_dependencies(objects, &targets);
        let files: HashSet<&OsStr> = files_of_targets(objects, &targets)
            .iter()
            .filter_map(|(file, _)| Path::new(paths.get(file)?).file_name())
            .collect();
        let makers = contents(objects, "target").map(|it| &it["contents"]);
        let makers = makers.filter(|it| {
            let product = it["productReference"]["name"].as_str();
            product.is_some_and(|it| files.contains(OsStr::new(it)))
                && !found.iter().any(|other| other["guid"] == it["guid"])
        });
        let before = targets.len();
        targets.extend(makers.map(|it| it["guid"].clone()));
        if targets.len() == before {
            return found;
        }
    }
}

/// The files that are in the targets, or in the ones that they name as dependencies. Each is
/// with the name of its target.
fn files_of_targets<'a>(objects: &'a Value, targets: &[Value]) -> Vec<(&'a Value, &'a Value)> {
    let mut files = Vec::new();
    for target in with_dependencies(objects, targets) {
        let phases = target["buildPhases"].as_array().into_iter().flatten();
        let used = phases.flat_map(|it| it["buildFiles"].as_array().into_iter().flatten());
        files.extend(used.map(|it| (&it["fileReference"], &target["name"])));
    }
    files
}

/// The kinds of the extensions for Messages start with this.
const MESSAGES_EXTENSION: &str = "com.apple.product-type.app-extension.messages";
/// An extension with only stickers, which has no code.
const STICKER_PACK: &str = "com.apple.product-type.app-extension.messages-sticker-pack";

/// Stop before the build when it needs a kind of target that cannot be built with this SDK.
fn check_kinds(objects: &Value, targets: &[Value], sdk: &Path) -> Result<(), String> {
    for target in with_dependencies(objects, targets) {
        if let Some(message) = unsupported_kind(target) {
            return Err(message);
        }
        let is_stickers = target["productTypeIdentifier"] == STICKER_PACK;
        if is_stickers && platforms::sticker_program(sdk).is_none() {
            let name = target["name"].as_str().unwrap_or_default();
            return Err(format!(
                "{} does not have the program for an extension with stickers (target '{name}'). \
                 Make the SDK again with this version of paron: docs/SDK.md",
                sdk.display()
            ));
        }
    }
    Ok(())
}

/// What to say about a target that Swift Build knows and `paron` does not have everything for.
fn unsupported_kind(target: &Value) -> Option<String> {
    let is_app_for_messages =
        target["productTypeIdentifier"] == "com.apple.product-type.application.messages";
    is_app_for_messages.then(|| {
        let name = target["name"].as_str().unwrap_or_default();
        format!(
            "the target '{name}' is an app that has only an extension for Messages, which is not \
             supported yet"
        )
    })
}

/// The compiler of Apple that a file needs, and that `paron` does not have.
fn missing_compiler(path: &str) -> Option<&'static str> {
    match filetype::rule(filetype::type_of(Path::new(path))) {
        Rule::Missing(tool) => Some(tool),
        _ => None,
    }
}

/// `paron resources`: print the files that the target copies or compiles into its bundle, and the
/// ones that need a compiler of Apple.
pub fn print_resources(project: &Path, target: &str) -> Result<(), String> {
    let objects = crate::pif::read_without_packages(project, &Scope::default())?.objects;
    let mut targets = contents(&objects, "target").map(|it| &it["contents"]);
    let found = targets.find(|it| it["name"] == target);
    let found = found.ok_or_else(|| {
        let names = contents(&objects, "target").filter_map(|it| it["contents"]["name"].as_str());
        let names: Vec<_> = names.collect();
        format!(
            "no target '{target}' in the project, which has: {}",
            names.join(", ")
        )
    })?;
    let files = files_with(&objects, |_| true);
    let mut lines = BTreeSet::new();
    for phase in found["buildPhases"].as_array().into_iter().flatten() {
        let is_copied = phase["type"] == "com.apple.buildphase.resources";
        for file in phase["buildFiles"].as_array().into_iter().flatten() {
            let paths = files.iter().filter(|(it, _)| **it == file["fileReference"]);
            for (_, path) in paths.filter(|(_, path)| !path.is_empty()) {
                match missing_compiler(path) {
                    Some(tool) => _ = lines.insert(format!("{path}  [needs {tool}]")),
                    None if is_copied => _ = lines.insert((*path).to_string()),
                    None => {}
                }
            }
        }
    }
    if lines.is_empty() {
        println!("{target} has no resources");
    }
    for line in lines {
        println!("  {line}");
    }
    Ok(())
}

/// What to say after a build that failed about the files that need a compiler of Apple.
///
/// Swift Build only says that it can't start the compiler. This is no more than a possible
/// reason, because the settings can leave a file out, and a project can have a rule for it.
fn missing_compilers(objects: &Value, targets: &[Value]) -> Option<String> {
    let files = files_with(objects, |path| missing_compiler(path).is_some());
    let used = files_of_targets(objects, targets);
    let lines = used.iter().filter_map(|(guid, target)| {
        let (_, path) = files.iter().find(|(file, _)| file == guid)?;
        let name = Path::new(path).file_name()?.display();
        let target = target.as_str().unwrap_or_default();
        let tool = missing_compiler(path)?;
        Some(format!("\n  {name} needs {tool} (in target '{target}')"))
    });
    let lines: String = lines.collect();
    (!lines.is_empty())
        .then(|| format!("paron does not have the compiler for these files. The build stops at them, unless a setting leaves them out:{lines}"))
}

/// The names that the description has for the targets to build.
fn guids(objects: &Value, request: &Request) -> Result<Vec<Value>, String> {
    // A workspace can write the path of a project in another way than its scheme.
    let real = |path: &Path| {
        fs::canonicalize(path)
            .or_else(|_| std::path::absolute(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };
    let guid = |(project, name): &(PathBuf, String)| {
        let path = real(project);
        let is_this = |it: &&Value| {
            let its = it["contents"]["path"].as_str();
            its.is_some_and(|it| real(Path::new(it)) == path)
        };
        let project = contents(objects, "project").find(is_this);
        let own = project.and_then(|it| it["contents"]["targets"].as_array());
        let own: Vec<&Value> = own.into_iter().flatten().collect();
        contents(objects, "target")
            .filter(|it| own.contains(&&it["signature"]))
            .find(|it| it["contents"]["name"] == **name)
            .map(|it| it["contents"]["guid"].clone())
            .ok_or_else(|| format!("the target '{name}' is left out of the project"))
    };
    request.targets.iter().map(guid).collect()
}

/// Where the results go, in the folders that Xcode has too.
pub(crate) struct Folders {
    pub(crate) products: PathBuf,
    pub(crate) intermediates: PathBuf,
    pub(crate) installed: PathBuf,
}

impl Folders {
    pub(crate) fn new(made: &Path, archive: Option<&str>) -> Self {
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

    /// Where the build puts the products of the targets.
    fn products_of(&self, request: &Request) -> PathBuf {
        let sdk = name_of_sdk(request);
        self.products
            .join(format!("{}-{sdk}", request.configuration))
    }
}

/// The settings that are only right for a program of the phone. A macro of a Swift package is a
/// program for this computer, in the same build.
const ONLY_FOR_THE_PHONE: [&str; 12] = [
    "AD_HOC_CODE_SIGNING_ALLOWED",
    "ARCHS",
    "CLANG_MODULE_CACHE_PATH",
    "CODESIGN",
    "CODE_SIGN_IDENTITY",
    "DEVELOPMENT_TEAM",
    "OTHER_CFLAGS",
    "OTHER_CODE_SIGN_FLAGS",
    "OTHER_CPLUSPLUSFLAGS",
    "OTHER_LDFLAGS",
    "OTHER_SWIFT_FLAGS",
    "SWIFT_RESOURCE_DIR",
];

/// The settings of the command line, with the condition for the ones that a macro must not get.
fn for_the_phone(settings: &Settings) -> Settings {
    let with_condition = |(name, value): (&String, &String)| {
        let condition = match ONLY_FOR_THE_PHONE.contains(&name.as_str()) {
            true => "[sdk=iphone*]",
            false => "",
        };
        (format!("{name}{condition}"), value.clone())
    };
    settings.iter().map(with_condition).collect()
}

/// What Swift Build is asked for.
fn order(request: &Request, folders: &Folders, guids: &[Value], settings: &Settings) -> Value {
    let sdk = name_of_sdk(request);
    let headers = folders.intermediates.join("PrecompiledHeaders");
    let parameters = json!({
        "action": if request.archive.is_some() { "install" } else { "build" },
        "configurationName": request.named_configuration,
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
        "overrides": { "commandLine": { "table": for_the_phone(settings) } },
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
    fn the_files_with_c_code_have_their_full_paths() {
        let file = |tree: &str, path: &str, kind: &str| {
            let kind = format!("sourcecode.{kind}");
            json!({"type": "file", "path": path, "sourceTree": tree, "fileType": kind})
        };
        let group = |path: &str, children: &[Value]| json!({"type": "group", "path": path, "sourceTree": "<group>", "children": children});
        let code = [
            file("<group>", "View.m", "c.objc"),
            file("SOURCE_ROOT", "Top.h", "c.h"),
            file("BUILT_PRODUCTS_DIR", "Made.h", "c.h"),
            file("<group>", "View.swift", "swift"),
            group("", &[file("<group>", "../Core.mm", "cpp.objcpp")]),
            file("<absolute>", "/kit/Kit.hpp", "cpp.h"),
        ];
        let tree = group("", &[group("Views", &code)]);
        let project = json!({"projectDirectory": "/app", "groupTree": tree});
        let objects = json!([{"type": "project", "contents": project}]);
        let [(root, mut files)] = c_files(&objects).try_into().unwrap();
        files.sort();
        assert_eq!(root, Path::new("/app"));
        let expected = [
            "/app/Top.h",
            "/app/Views/../Core.mm",
            "/app/Views/View.m",
            "/kit/Kit.hpp",
        ];
        assert_eq!(files, expected.map(PathBuf::from));
    }

    #[test]
    fn two_builds_do_not_use_one_folder() {
        let folder = std::env::temp_dir().join(format!("paron_lock_{}", std::process::id()));
        let first = lock(&folder).unwrap();
        assert!(lock(&folder).unwrap_err().contains("another build uses"));
        // Not only closed: a process that another test starts can have it open for a moment.
        first.unlock().unwrap();
        lock(&folder).unwrap();
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn swift_build_finds_the_toolchain_and_not_a_link_to_it() {
        let folder = std::env::temp_dir().join(format!("paron_path_{}", std::process::id()));
        let links = folder.join("swiftly/bin");
        fs::create_dir_all(&links).unwrap();
        fs::write(links.join("swiftc"), "").unwrap();
        let own = folder.join("own");
        let path = std::env::join_paths([&own, &links, Path::new("/usr/bin")]).unwrap();
        let path = path_with("/toolchain/usr/bin".into(), &path).unwrap();
        let folders: Vec<PathBuf> = std::env::split_paths(&path).collect();
        let expected = [
            &own,
            Path::new("/toolchain/usr/bin"),
            &links,
            Path::new("/usr/bin"),
        ];
        assert_eq!(folders, expected);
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
        assert_eq!(
            settings["OTHER_SWIFT_FLAGS"],
            "-Xcc -fclang-abi-compat=4.0 -Xcc -fno-strict-return -Xcc -fno-assume-unique-vtables \
             -Xcc -fno-sized-deallocation $(inherited) -module-cache-path /cache/modules/implicit -x"
        );
        assert_eq!(settings["TOOLCHAINS"], "paron.tools mine $(inherited)");
        assert_eq!(settings["MODULE_CACHE_DIR"], "/cache/modules/implicit");
        assert_eq!(settings["CLANG_MODULE_CACHE_PATH"], "");
        for (name, common) in [
            ("OTHER_CFLAGS", "$(PARON_COMMON_$(GCC_NO_COMMON_BLOCKS)) "),
            ("OTHER_CPLUSPLUSFLAGS", ""),
        ] {
            let expected = "-fclang-abi-compat=4.0 -fno-strict-return -fno-assume-unique-vtables \
                            -fno-sized-deallocation $(inherited) --start-no-unused-arguments \
                            -fmodules-cache-path=/cache/modules/implicit --end-no-unused-arguments";
            assert_eq!(settings[name], format!("{common}{expected}"));
        }
        assert_eq!(settings["PARON_COMMON_NO"], "-fcommon");
    }

    #[test]
    fn only_the_open_clang_does_not_check_comments() {
        let name = "CLANG_WARN_DOCUMENTATION_COMMENTS".to_string();
        let without = settings(&Settings::new(), Path::new("/cache"));
        let value = (!cfg!(target_os = "macos")).then_some("NO");
        assert_eq!(without.get(&name).map(String::as_str), value);
        let own = Settings::from([(name.clone(), "YES".to_string())]);
        assert_eq!(settings(&own, Path::new("/cache"))[&name], "YES");
    }

    #[test]
    fn code_for_tests_stays_in_the_program() {
        let mut settings = Settings::new();
        keep_code_for_tests(&mut settings);
        let expected = "$(inherited) $(PARON_EXPORT_$(LD_EXPORT_GLOBAL_SYMBOLS))";
        assert_eq!(settings["OTHER_LDFLAGS"], expected);
        for (value, options) in [("YES", "-Xlinker -export_dynamic"), ("NO", "")] {
            assert_eq!(settings[&format!("PARON_EXPORT_{value}")], options);
        }
    }

    #[test]
    fn the_libraries_for_an_older_ios_are_found() {
        let folder = std::env::temp_dir().join("paron_add libraries");
        let name = "SWIFT_STDLIB_TOOL_TOOLCHAINS";
        let mut settings = Settings::new();
        add_libraries(&mut settings, &folder).unwrap();
        let escaped = folder.display().to_string().replace(' ', r"\ ");
        let expected = format!("$(EFFECTIVE_TOOLCHAINS_DIRS) {escaped}");
        assert_eq!(settings[name], expected);
        let for_old = "$(PARON_LIBRARY_FOR_$(IPHONEOS_DEPLOYMENT_TARGET:base))";
        let expected = format!("$(inherited) -L{escaped}/usr/lib/swift/$(PLATFORM_NAME) {for_old}");
        assert_eq!(settings["OTHER_LDFLAGS"], expected);
        for (version, is_old) in [("15", true), ("16", true), ("17", false)] {
            let name = format!("PARON_LIBRARY_FOR_{version}");
            let expected = is_old.then_some("-lswiftCompatibilityPacks");
            assert_eq!(settings.get(&name).map(String::as_str), expected, "{name}");
        }
        let library = "usr/lib/swift/iphoneos/libswiftCompatibility56.a";
        assert!(folder.join(library).is_file());
    }

    #[test]
    fn a_macro_does_not_get_the_settings_of_the_phone() {
        let settings = settings(&Settings::new(), Path::new("/cache"));
        let settings = for_the_phone(&settings);
        assert_eq!(settings["ARCHS[sdk=iphone*]"], "arm64");
        assert!(!settings.contains_key("ARCHS"));
        assert_eq!(settings["CLANG_MODULE_CACHE_PATH[sdk=iphone*]"], "");
        assert!(!settings.contains_key("CLANG_MODULE_CACHE_PATH"));
        assert_eq!(settings["DISABLE_TASK_SANDBOXING"], "YES");
    }

    #[test]
    fn a_macro_is_a_program_for_this_computer() {
        let target = |name: &str, kind: &str, phases: &[&str], dependency: &str| {
            json!({"type": "target", "contents": {"name": name, "guid": name,
                "productTypeIdentifier": format!("com.apple.product-type.{kind}"),
                "buildPhases": phases, "dependencies": [{"guid": dependency}]}})
        };
        let code = &["sources"];
        let objects = json!([
            target("App", "application", code, "Kit"),
            target("Kit", "library.static", code, "KitMacros"),
            target("KitMacros", "tool.host-build", code, ""),
            target("Other", "application", code, "Plugin"),
            target("Plugin", "tool.host-build", &[], ""),
        ]);
        let find = |name: &str| program_for_this_computer(&objects, &[name.into()]);
        assert_eq!(find("App"), Some("KitMacros"));
        assert_eq!(find("Other"), None);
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
                targets: &[("/a/App.xcodeproj".into(), name.to_string())],
                configuration: "Debug",
                named_configuration: Some("Debug"),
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
    fn a_project_without_an_sdk_is_for_the_platform_of_the_build() {
        let object = |kind: &str, configuration: Value| json!({"type": kind, "contents": {"buildConfigurations": [configuration]}});
        let mut objects = json!([
            object("project", json!({"buildSettings": {}})),
            object("project", json!({"buildSettings": {"SDKROOT": ""}})),
            object("project", json!({"buildSettings": {"SDKROOT": "iphoneos"}})),
            object(
                "project",
                json!({"buildSettings": {}, "baseConfigurationFileReference": "f"})
            ),
            object("target", json!({"buildSettings": {}})),
            object("target", json!({"buildSettings": {"SDKROOT": ""}})),
        ]);
        choose_platform(&mut objects);
        let objects = objects.as_array().unwrap().iter();
        let sdk = |it: &Value| {
            let settings = &it["contents"]["buildConfigurations"][0]["buildSettings"];
            settings["SDKROOT"].as_str().unwrap_or("-").to_string()
        };
        let sdks: Vec<String> = objects.map(sdk).collect();
        assert_eq!(sdks, ["auto", "auto", "iphoneos", "-", "-", "auto"]);
    }

    #[test]
    fn stickers_need_a_program_in_the_sdk() {
        let target = |name: &str, kind: &str, others: Value| {
            json!({"type": "target", "contents": {"guid": name, "name": name,
                "productTypeIdentifier": kind, "dependencies": others}})
        };
        let app = "com.apple.product-type.application";
        let objects = json!([
            target("App", app, json!([{"guid": "Fruit"}])),
            target("Fruit", STICKER_PACK, json!([])),
            target("Only", &format!("{app}.messages"), json!([])),
        ]);
        let sdk = std::env::temp_dir().join("paron_kinds");
        let _ = fs::remove_dir_all(&sdk);
        let check = |target: &str| check_kinds(&objects, &[json!(target)], &sdk);
        let error = check("App").unwrap_err();
        assert!(error.contains("(target 'Fruit')"), "{error}");
        let program = sdk.join(crate::ios::STICKER_PROGRAM);
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(program, "").unwrap();
        assert_eq!(check("App"), Ok(()));
        let error = check("Only").unwrap_err();
        assert!(error.contains("'Only' is an app that has only"), "{error}");
    }

    #[test]
    fn a_target_needs_what_is_in_its_dependencies() {
        let target = |name: &str, file: &str, other: &[&str]| {
            let others: Vec<_> = other.iter().map(|it| json!({"guid": it})).collect();
            json!({"type": "target", "contents": {"guid": name, "name": name, "dependencies": others,
                "buildPhases": [{"buildFiles": [{"fileReference": file}]}]}})
        };
        let objects = json!([
            {"type": "project", "contents": {"groupTree": {"children": [
                {"guid": "swift", "path": "a.swift"}, {"guid": "c", "path": "a.c"},
                {"guid": "model", "path": "Models/Sleep.mlmodel"},
                {"guid": "main", "type": "variantGroup", "path": "", "children": [
                    {"guid": "main-base", "path": "Base.lproj/Main.storyboard"},
                ]},
            ]}}},
            target("Kit", "swift", &["App"]),
            target("App", "c", &["Kit"]),
            target("Tool", "c", &["App-not-here"]),
            target("Clock", "model", &["Kit"]),
        ]);
        let swift = files_with(&objects, is_swift);
        assert_eq!(swift, [(&json!("swift"), "a.swift")]);
        // A target names the group of the languages, not each file.
        let storyboards = files_with(&objects, |it| it.ends_with(".storyboard"));
        let main = json!("main");
        assert_eq!(storyboards, [(&main, "Base.lproj/Main.storyboard")]);
        let files = |target: &str| {
            let files = files_of_targets(&objects, &[json!(target)]);
            let text = |(file, target): (&Value, &Value)| format!("{file} {target}");
            files.into_iter().map(text).collect::<Vec<_>>()
        };
        assert_eq!(files("Kit"), [r#""swift" "Kit""#, r#""c" "App""#]);
        assert_eq!(files("App"), [r#""c" "App""#, r#""swift" "Kit""#]);
        assert_eq!(files("Tool"), [r#""c" "Tool""#]);

        assert_eq!(missing_compilers(&objects, &[json!("App")]), None);
        let message = missing_compilers(&objects, &[json!("Clock")]).unwrap();
        let line = "Sleep.mlmodel needs `coremlc`, which produces a .mlmodelc (in target 'Clock')";
        assert!(message.ends_with(line), "{message}");
    }

    #[test]
    fn a_setting_is_read_from_the_folder_that_the_project_names() {
        let folder = std::env::temp_dir().join(format!("paron_below_{}", std::process::id()));
        let project = folder.join("App.xcodeproj");
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(folder.join("Below")).unwrap();
        fs::write(folder.join("Below/a.xcconfig"), "LLVM_LTO = YES").unwrap();
        let text = r#"{ objects = {
            P = {isa = PBXProject; mainGroup = G; targets = (T); projectDirPath = Below; buildConfigurationList = L; };
            G = {isa = PBXGroup; children = (X); sourceTree = "<group>"; };
            X = {isa = PBXFileReference; path = a.xcconfig; sourceTree = "<group>"; };
            T = {isa = PBXNativeTarget; name = App; buildConfigurationList = L;
                 productType = "com.apple.product-type.application"; };
            L = {isa = XCConfigurationList; buildConfigurations = (C); };
            C = {isa = XCBuildConfiguration; name = Debug; buildSettings = {}; baseConfigurationReference = X; };
        }; rootObject = P; }"#;
        for kind in ["PBXNativeTarget", "PBXAggregateTarget"] {
            let text = text.replace("PBXNativeTarget", kind);
            fs::write(project.join("project.pbxproj"), text).unwrap();
            let objects = crate::pif::read_without_packages(&project, &Scope::default())
                .unwrap()
                .objects;
            let found = not_possible(&settings_of_targets(
                &objects,
                Some("Debug"),
                &Scope::default(),
            ));
            assert_eq!(found, [("LLVM_LTO", NO_LTO)], "{kind}");
        }
        for (options, is_found) in [
            ("OTHER_CFLAGS = -g -flto", true),
            ("OTHER_CPLUSPLUSFLAGS = -flto=thin", true),
            ("OTHER_CFLAGS = -DNAME=-flto", false),
            ("OTHER_CFLAGS = -fno-lto -flto-jobs=4", false),
        ] {
            fs::write(folder.join("Below/a.xcconfig"), options).unwrap();
            let objects = crate::pif::read_without_packages(&project, &Scope::default());
            let objects = objects.unwrap().objects;
            let found = not_possible(&settings_of_targets(
                &objects,
                Some("Debug"),
                &Scope::default(),
            ));
            let expected = is_found.then_some((LTO, NO_LTO));
            assert_eq!(found, Vec::from_iter(expected), "{options}");
        }
        fs::remove_dir_all(&folder).unwrap();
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

    #[test]
    fn a_target_that_asks_for_cxx_with_an_option_can_have_it_in_a_library() {
        let changed = |flags: Value| {
            let mut objects = json!([{"contents": {"buildConfigurations": [
                {"buildSettings": {"OTHER_SWIFT_FLAGS": flags}},
            ]}}]);
            allow_cxx_in_libraries(&mut objects);
            objects[0]["contents"]["buildConfigurations"][0]["buildSettings"]["OTHER_SWIFT_FLAGS"]
                .take()
        };
        let [option, feature] = CXX_IN_LIBRARIES;
        let mode = "-cxx-interoperability-mode=default";
        assert_eq!(
            changed(json!(["$(inherited)", mode])),
            json!(["$(inherited)", mode, option, feature])
        );
        assert_eq!(
            changed(json!(format!("-g {mode}"))),
            json!(format!("-g {mode} {option} {feature}"))
        );
        let conditional = "OTHER_SWIFT_FLAGS[__platform_filter=ios;ios-simulator]";
        let mut objects = json!([{"contents": {"buildConfigurations": [
            {"buildSettings": {conditional: [mode], "OTHER_LDFLAGS": [mode]}},
        ]}}]);
        allow_cxx_in_libraries(&mut objects);
        assert_eq!(
            objects[0]["contents"]["buildConfigurations"][0]["buildSettings"],
            json!({conditional: [mode, option, feature], "OTHER_LDFLAGS": [mode]})
        );
        for same in [
            json!("-cxx-interoperability-mode=off"),
            json!(["-g"]),
            json!(null),
        ] {
            assert_eq!(changed(same.clone()), same);
        }
    }

    #[test]
    fn the_scripts_of_cocoapods_run_in_bash() {
        let project = crate::test_fixtures::fixture("HelloPods/HelloPods.xcodeproj");
        let mut objects = crate::pif::read_without_packages(&project, &Scope::default())
            .unwrap()
            .objects;
        use_bash(&mut objects);
        let phases = |target: &str| -> BTreeMap<String, bool> {
            let mut targets = contents(&objects, "target").map(|it| &it["contents"]);
            let target = targets.find(|it| it["name"] == target).unwrap();
            let phases = target["buildPhases"].as_array().unwrap().iter();
            let text = |it: &Value| it.as_str().unwrap().to_string();
            phases
                .filter(|it| it["type"] == SCRIPT)
                .map(|it| {
                    let is_changed = text(&it["scriptContents"]).starts_with(BASH_FOR_PODS);
                    (text(&it["name"]), is_changed)
                })
                .collect()
        };
        let expected = |script: &str| {
            let manifest = "[CP] Check Pods Manifest.lock";
            [(manifest.to_string(), false), (script.to_string(), true)].into()
        };
        assert_eq!(phases("HelloPods"), expected("[CP] Embed Pods Frameworks"));
        assert_eq!(
            phases("HelloStaticPods"),
            expected("[CP] Copy Pods Resources")
        );

        let targets: Vec<Value> = contents(&objects, "target")
            .map(|it| it["contents"]["guid"].clone())
            .collect();
        let error = check_programs_for_pods(&objects, &targets, OsStr::new("")).unwrap_err();
        assert!(error.contains("need bash, file, rev, rsync,"), "{error}");
        assert_eq!(
            check_programs_for_pods(&objects, &[], OsStr::new("")),
            Ok(())
        );
    }

    #[test]
    fn an_app_has_the_pods_of_the_framework_that_it_links() {
        let project = crate::test_fixtures::fixture("HelloPods/HelloPods.xcworkspace");
        let objects = crate::pif::read_without_packages(&project, &Scope::default())
            .unwrap()
            .objects;
        let targets = || contents(&objects, "target").map(|it| &it["contents"]);
        for (app, pods) in [
            ("HelloPods", ["Pods-HelloPods", "Greeting-framework"]),
            (
                "HelloStaticPods",
                ["Pods-HelloStaticPods", "Greeting-library"],
            ),
        ] {
            let app = targets().find(|it| it["name"] == app).unwrap();
            let found = with_makers(&objects, &[app["guid"].clone()]);
            let names: Vec<_> = found.iter().map(|it| &it["name"]).collect();
            assert_eq!(names, [&app["name"], &json!(pods[0]), &json!(pods[1])]);
        }
    }

    /// What it writes is what a Mac writes.
    #[cfg(unix)]
    #[test]
    fn a_script_has_the_shell_of_a_mac() {
        use std::os::unix::fs::PermissionsExt;
        let mut objects = json!([{"contents": {"buildPhases": [
            {"type": SCRIPT, "shellPath": "/bin/sh", "scriptContents": ""},
            {"type": SCRIPT, "shellPath": "/bin/zsh", "scriptContents": ""},
        ]}}]);
        use_bash(&mut objects);
        let phases = &objects[0]["contents"]["buildPhases"];
        assert_eq!(phases[1]["shellPath"], "/bin/zsh");
        // As Swift Build does it.
        let shell = phases[0]["shellPath"].as_str().unwrap();
        let text = format!(
            "#!{shell}\nFILES=(a 'b c')\necho \"${{#FILES[@]}}\\t${{FILES[1]}}\"\n\
             OUT=\"$0 out\"\necho 1 > $OUT\ncat < $OUT\nrm \"$OUT\"\n\
             set -e\nx=$(false; echo no)\necho \"not reached\"\n"
        );
        let script = std::env::temp_dir().join(format!("paron_script_{}.sh", std::process::id()));
        fs::write(&script, text).unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        let functions = script.with_extension("functions");
        fs::write(&functions, mac_paths()).unwrap();
        let output = Command::new("/bin/sh")
            .arg("-c")
            .arg(&script)
            .env("BASH_ENV", &functions)
            .output()
            .unwrap();
        assert_eq!(String::from_utf8(output.stdout).unwrap(), "2\tb c\n1\n");
        assert_eq!(output.status.code(), Some(1));
        fs::remove_file(&script).unwrap();
        fs::remove_file(&functions).unwrap();
    }

    /// The scripts of Sentry and React Native do this.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_script_calls_the_programs_of_a_mac_by_their_paths() {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("paron_paths_{}", std::process::id()));
        fs::create_dir_all(folder.join("from")).unwrap();
        fs::write(folder.join("from/file"), "").unwrap();
        fs::write(folder.join("mac-paths.sh"), mac_paths()).unwrap();
        fs::write(folder.join("lib.sh"), "LIST=(a b)\n").unwrap();
        let program = |name: &str, text: &str| {
            let path = folder.join(name);
            fs::write(&path, text).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            path
        };
        for tool in ["codesign", "PlistBuddy"] {
            program(tool, "#!/bin/sh\nprintf '<%s>' \"$@\"\necho\n");
        }
        program("inner", "#!/bin/bash\n/bin/cp -RX -c from/. \"to 1\"\n");
        program(
            "other.sh",
            "source ./lib.sh\necho \"${LIST[1]}\"\n/bin/cp -RX from to2\n/bin/sh third.sh\n",
        );
        program("third.sh", "[[ -d to2 ]] && echo \"$name $text\" > $OUT\n");
        let script = program(
            "script",
            &format!(
                "#!{BASH_AS_SH}\ncodesign() {{ /usr/bin/codesign \"$@\"; }}\nset -eu\n\
                 codesign -s - 'My App'\n/usr/libexec/PlistBuddy -c 'Print :A' a.plist\nmkdir 'to 1'\n./inner\n\
                 export OUT='to 1/third' name=My text=App\n/bin/sh other.sh\n/bin/sh -c 'echo \"$1\"' name 'c d'\nls 'to 1' to2\n\
                 cat 'to 1/third'\n"
            ),
        );
        let path = std::env::var_os("PATH").unwrap();
        let output = Command::new(&script)
            .current_dir(&folder)
            .env("BASH_ENV", folder.join("mac-paths.sh"))
            .env("PATH", path_with(folder.clone(), &path).unwrap())
            .output()
            .unwrap();
        assert_eq!(String::from_utf8(output.stderr).unwrap(), "");
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            "<-s><-><My App>\n<-c><Print :A><a.plist>\nb\nc d\nto 1:\nfile\nthird\n\nto2:\nfile\nMy App\n"
        );
        fs::remove_dir_all(&folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_script_of_cocoapods_calls_the_codesign_of_the_toolchain() {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("paron_pods_{}", std::process::id()));
        let scripts = folder.join("Target Support Files/Pods-App");
        fs::create_dir_all(&scripts).unwrap();
        let script = scripts.join("Pods-App-frameworks.sh");
        // The parts of the real one that need `bash`, or that depend on how it is started.
        let text = r#"#!/bin/sh
set -e
set -u
set -o pipefail
function on_error {
  echo "${0##*/}:$1: error: Unexpected failure"
}
trap 'on_error $LINENO' ERR
OPTIONS=(--force --sign)
eval "/usr/bin/codesign ${OPTIONS[@]} - 'My App/A.framework' &"
wait
false
echo "not reached"
"#;
        fs::write(&script, text).unwrap();
        let codesign = folder.join("codesign");
        fs::write(&codesign, "#!/bin/sh\nprintf '<%s>' \"$@\"\necho\n").unwrap();
        fs::set_permissions(&codesign, fs::Permissions::from_mode(0o755)).unwrap();

        let mut objects = json!([{"contents": {"buildPhases": [{
            "type": SCRIPT,
            "shellPath": "/bin/sh",
            "scriptContents":
                "\"${PODS_ROOT}/Target Support Files/Pods-App/Pods-App-frameworks.sh\"\n",
        }]}}]);
        use_bash(&mut objects);
        let phase = &objects[0]["contents"]["buildPhases"][0]["scriptContents"];
        let path = std::env::var_os("PATH").unwrap();
        let output = Command::new("/bin/sh")
            .args(["-c", phase.as_str().unwrap()])
            .env("PODS_ROOT", &folder)
            .env("PATH", path_with(folder.clone(), &path).unwrap())
            .output()
            .unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        let expected = "<--force><--sign><-><My App/A.framework>\n\
                        Pods-App-frameworks.sh:12: error: Unexpected failure\n";
        assert_eq!(text, expected);
        assert_eq!(output.status.code(), Some(1));
        fs::remove_dir_all(&folder).unwrap();
    }
}
