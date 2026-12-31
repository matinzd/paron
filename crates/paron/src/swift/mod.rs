//! Swift for iOS with a toolchain that was made for Linux.
//!
//! The compiler itself can make code for iOS, but some things around it are for Linux:
//!
//! * its folder of resources has headers of Linux, which hide those of the SDK, and a
//!   `SwiftShims` that the compiler then does not look for in the SDK.
//!   [`resources_and_arguments`] gives it a folder that has only the headers of clang;
//! * the macros of `SwiftUI` and Foundation are plugins that Apple ships for macOS. The same
//!   function compiles the ones in `macros/`, once for each toolchain;
//! * the library of the compiler with the function behind `#available` is missing.
//!   [`runtime_library`] makes it;
//! * the modules with which Swift uses C++ are for Linux. [`cxx`] compiles them for iOS;
//! * the libraries for an older iOS are missing. [`compatibility`] has them.
//!
//! On a Mac all of this does nothing: Apple's toolchain has everything.

pub mod compatibility;
pub mod cxx;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Mutex;

use crate::app_intents::SCHEMAS;
use crate::clang::OPTIONS;
use crate::ios::{IosSdk, SwiftToolchain, reported_swift_version};

/// How to start the compilers. The first word is the program, and the others are arguments, as in
/// `["xcrun", "swiftc"]`.
#[derive(Debug, Clone)]
pub struct Toolchain {
    pub swiftc: Vec<String>,
    pub clang: Vec<String>,
}

impl Default for Toolchain {
    fn default() -> Self {
        Self {
            swiftc: vec!["swiftc".to_string()],
            clang: vec!["clang".to_string()],
        }
    }
}

/// What the compilers make code for.
#[derive(Debug, Clone)]
pub struct BuildTarget {
    /// Such as `arm64-apple-ios17.0-simulator`.
    pub triple: String,
    pub sdk: PathBuf,
}

macro_rules! macros {
    ($($file:literal)*) => { &[$(($file, include_str!(concat!("macros/", $file)))),*] };
}

/// The plugins, by the name of the module that the SDK gives its macros, with the names and the
/// text of their files.
///
/// The macros of Foundation are the source of the Swift project, without a change. Its licence is
/// the one of the modules for C++, `cxx/LICENSE.txt`.
const PLUGINS: [(&str, &[(&str, &str)]); 5] = [
    ("SwiftUIMacros", macros!("SwiftUIMacros.swift")),
    ("AppIntentsMacros", macros!("AppIntentsMacros.swift")),
    ("PreviewsMacros", macros!("PreviewsMacros.swift")),
    (
        "FoundationMacros",
        macros!("FoundationMacros/PredicateMacro.swift" "FoundationMacros/BundleMacro.swift"),
    ),
    ("SwiftDataMacros", macros!("SwiftDataMacros.swift")),
];

/// The functions that clang calls, and that Apple's compiler has in a library.
const RUNTIME: [(&str, &str); 2] = [
    ("availability", include_str!("availability.c")),
    ("complex", include_str!("complex/complex.c")),
];

/// Whether the build needs what this module makes.
const IS_NEEDED: bool = !cfg!(target_os = "macos");

/// Refuse a Swift compiler that cannot read the modules of the SDK. Without this, the build ends in
/// many errors about modules.
pub fn check_version(toolchain: &Toolchain, sdk: &IosSdk) -> Result<(), String> {
    let swift = SwiftToolchain::for_sdk(sdk)?;
    let version = version_of(&toolchain.swiftc)?;
    if swift.is_for(&version) {
        return Ok(());
    }
    let swiftc = toolchain.swiftc.join(" ");
    let expected = &swift.expected_version;
    // Only the version has to match. The tag names the toolchain that Apple used.
    let identity = match &swift.expected_tag {
        Some(tag) => format!("built by {tag}"),
        None => "of a matching version".to_string(),
    };
    Err(format!(
        "{swiftc} is Swift {version}, which cannot read the SDK's Swift {expected} modules \
         ({identity}); install a Swift toolchain of that version and put its swiftc on PATH"
    ))
}

/// The version that a Swift compiler says it has. One that does not start, or that does not say it,
/// cannot build.
pub fn version_of(swiftc: &[String]) -> Result<String, String> {
    let output = run(swiftc, &["--version"])?;
    let text = String::from_utf8_lossy(&output.stdout);
    reported_swift_version(&text).ok_or_else(|| {
        // `swiftly` writes its errors to the standard output.
        let error = String::from_utf8_lossy(&output.stderr);
        let error = format!("{}\n{}\n{}", output.status, text.trim(), error.trim());
        let lines: Vec<&str> = error.lines().filter(|it| !it.is_empty()).collect();
        format!(
            "`{} --version` names no version of Swift: {}",
            swiftc.join(" "),
            lines.join("\n")
        )
    })
}

/// The folder of resources for `SWIFT_RESOURCE_DIR`, and the arguments for each Swift file, that
/// make the compiler of Linux work for iOS in Swift Build.
pub fn resources_and_arguments(swiftc: &[String]) -> Result<(PathBuf, Vec<String>), String> {
    let support = Support::find_or_make(swiftc, &cache_folder()?)?;
    // The first two name the folder.
    let arguments = support.arguments().split_off(2);
    Ok((resources(&support.folder), arguments))
}

/// The arguments with which the compiler of Xcode finds the macros of Apple's frameworks.
///
/// The ones for the simulator are in the platform for devices too. The compiler looks for it beside
/// the platform of the SDK, and the folder that Swift Build gets has none there.
pub fn plugins_of_xcode(sdk: &IosSdk) -> Vec<String> {
    // `<platforms>/iPhoneSimulator.platform/Developer/SDKs/iPhoneSimulator.sdk`
    let root = fs::canonicalize(&sdk.root).unwrap_or_else(|_| sdk.root.clone());
    let platforms = root.ancestors().nth(4).unwrap_or(&root);
    let programs = platforms.join("iPhoneOS.platform/Developer/usr");
    let plugins = programs.join("lib/swift/host/plugins");
    if !plugins.is_dir() {
        return Vec::new();
    }
    let server = programs.join("bin/swift-plugin-server");
    vec![
        "-external-plugin-path".to_string(),
        format!("{}#{}", plugins.display(), server.display()),
    ]
}

/// Where a toolchain has its programs, and the libraries that a Swift program for this computer
/// runs with.
///
/// The compiler says it itself, because the `swiftc` of `swiftly` is only a link to `swiftly`.
pub fn programs_and_libraries(swiftc: &[String]) -> Result<(PathBuf, Vec<PathBuf>), String> {
    let output = run(swiftc, &["-print-target-info"])?;
    let info: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("{} does not say where it is: {error}", swiftc.join(" ")))?;
    let resources = info["paths"]["runtimeResourcePath"].as_str();
    // `usr/lib/swift`, beside `usr/bin`.
    let programs = resources
        .and_then(|it| Path::new(it).ancestors().nth(2))
        .ok_or_else(|| format!("{} does not say where it is", swiftc.join(" ")))?
        .join("bin");
    let folders = info["paths"]["runtimeLibraryPaths"].as_array();
    let folders = folders.into_iter().flatten().filter_map(|it| it.as_str());
    Ok((programs, folders.map(PathBuf::from).collect()))
}

/// What a Swift toolchain says about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Identity {
    version: String,
    /// The folder with its modules and headers, `usr/lib/swift`.
    resources: PathBuf,
}

impl Identity {
    fn of(swiftc: &[String]) -> Result<Self, String> {
        let output = run(swiftc, &["-print-target-info"])?;
        let text = String::from_utf8_lossy(&output.stdout);
        Self::parse(&text).ok_or_else(|| format!("{} does not say where it is", swiftc.join(" ")))
    }

    fn parse(json: &str) -> Option<Self> {
        let info: serde_json::Value = serde_json::from_str(json).ok()?;
        Some(Self {
            version: info["compilerVersion"].as_str()?.to_string(),
            resources: info["paths"]["runtimeResourcePath"].as_str()?.into(),
        })
    }

    /// A name for what is made for this toolchain. It changes with the toolchain and with
    /// the sources here.
    fn key(&self) -> String {
        let mut text = format!("{}\n{}\n{SCHEMAS}", self.version, self.resources.display());
        for (_, source) in PLUGINS.iter().flat_map(|(_, sources)| *sources) {
            text += source;
        }
        text += &CXX_HEADERS.concat();
        for (_, source) in cxx::MODULES
            .iter()
            .flat_map(|it| it.sources)
            .chain(cxx::NOTES)
        {
            text += source;
        }
        text += BRIDGING;
        text += &OPTIONS.concat();
        let hash = crate::sign::sha256(text.as_bytes());
        hash[..8].iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

/// The folder that this module makes for a toolchain.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Support {
    folder: PathBuf,
}

impl Support {
    fn find_or_make(swiftc: &[String], cache: &Path) -> Result<Self, String> {
        static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
        let _guard = ONE_AT_A_TIME.lock();
        let identity = Identity::of(swiftc)?;
        let folder = cache.join(identity.key());
        if !folder.is_dir() {
            // Another process may make the same folder now, so it gets its name when it is
            // done.
            let unfinished = cache.join(format!("{}.{}", identity.key(), std::process::id()));
            let _ = fs::remove_dir_all(&unfinished);
            let made = make_resources(&unfinished, &identity.resources)
                .map_err(|error| format!("{}: {error}", unfinished.display()))
                .and_then(|()| make_plugins(&unfinished, swiftc, &identity.resources))
                .and_then(|()| match fs::rename(&unfinished, &folder) {
                    Err(error) if !folder.is_dir() => Err(format!("{}: {error}", folder.display())),
                    _ => Ok(()),
                });
            let _ = fs::remove_dir_all(&unfinished);
            made?;
        }
        Ok(Self { folder })
    }

    fn arguments(&self) -> Vec<String> {
        let text = |path: PathBuf| path.to_string_lossy().into_owned();
        let resources = resources(&self.folder);
        let headers = text(resources.join(BRIDGING));
        let mut arguments = vec!["-resource-dir".to_string(), text(resources)];
        // Where clang looks after the folders of the SDK.
        for argument in ["-idirafter", &headers] {
            arguments.extend(["-Xcc".to_string(), argument.to_string()]);
        }
        for (module, _) in PLUGINS {
            arguments.push("-load-plugin-library".to_string());
            arguments.push(text(plugin(&self.folder, module)));
        }
        // `@Query` is in a module that `import SwiftData` and `import SwiftUI` load together.
        // Only the compiler of Xcode does that without being asked.
        arguments.extend(["-Xfrontend", "-enable-cross-import-overlays"].map(String::from));
        arguments
    }
}

fn resources(folder: &Path) -> PathBuf {
    folder.join("resources")
}

fn plugin(folder: &Path, module: &str) -> PathBuf {
    folder.join(format!("lib{module}.so"))
}

/// The folder of the macros. Not the shared temporary folder: the compiler loads code from here.
fn cache_folder() -> Result<PathBuf, String> {
    Ok(caches()?.join("swift"))
}

/// `$XDG_CACHE_HOME/paron`, or the same in `~/.cache`.
pub fn caches() -> Result<PathBuf, String> {
    let from = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    from("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| from("HOME").map(|home| Path::new(&home).join(".cache")))
        .map(|cache| cache.join("paron"))
        .ok_or_else(|| {
            "set HOME or XDG_CACHE_HOME, for the macros of Apple's frameworks".to_string()
        })
}

/// The folder in the resources with a header that C++ code for Swift includes: `swift/bridging`. The
/// clang of Xcode looks for it beside itself, and on Linux that folder has all headers of Linux.
pub const BRIDGING: &str = "include";

/// The headers with which Swift uses C++. They are the same for each system.
const CXX_HEADERS: [&str; 3] = ["libcxxshim.h", "libcxxshim.modulemap", "libcxxstdlibshim.h"];

/// A folder of resources with the headers of clang and the files for C++, and nothing else. Without a
/// `shims` in it, the compiler takes the one of the SDK.
fn make_resources(folder: &Path, toolchain: &Path) -> io::Result<()> {
    let resources = resources(folder);
    #[cfg(unix)]
    use std::os::unix::fs::symlink;

    // The linker warns about a folder of libraries that does not exist.
    for platform in ["iphoneos", "iphonesimulator"] {
        let platform = resources.join(platform);
        fs::create_dir_all(&platform)?;
        for header in CXX_HEADERS {
            symlink(toolchain.join("linux").join(header), platform.join(header))?;
        }
    }
    let notes = resources.join("apinotes");
    fs::create_dir_all(&notes)?;
    for (name, text) in cxx::NOTES {
        fs::write(notes.join(name.trim_start_matches("CxxStdlib/")), text)?;
    }
    let headers = resources.join(BRIDGING);
    fs::create_dir_all(headers.join("swift"))?;
    for header in [
        "module.modulemap",
        "swift/bridging",
        "swift/bridging.modulemap",
    ] {
        // From `usr/lib/swift` to `usr/include`.
        let source = toolchain.join("../../include").join(header);
        symlink(source, headers.join(header))?;
    }
    symlink(
        fs::canonicalize(toolchain.join("clang"))?,
        resources.join("clang"),
    )?;
    Ok(())
}

/// Compile the plugins, all at the same time.
fn make_plugins(folder: &Path, swiftc: &[String], toolchain: &Path) -> Result<(), String> {
    eprintln!("paron: compiling the macros of Apple's frameworks for this Swift toolchain, once");
    let host = toolchain.join("host");
    let constants = format!("let appSchemas = {SCHEMAS:?}\n");
    let compile = |module: &str, sources: &[(&str, &str)]| -> Result<(), String> {
        let text = |path: &Path| path.to_string_lossy().into_owned();
        let mut arguments = [
            "-O",
            "-wmo",
            "-parse-as-library",
            "-emit-library",
            "-lSwiftSyntax",
            "-lSwiftSyntaxBuilder",
            "-lSwiftSyntaxMacros",
            "-lSwiftDiagnostics",
            "-lSwiftIfConfig",
            // The source of Foundation has this for the macros that Apple ships. Without it, they
            // are the ones for the Foundation of Linux.
            "-DFOUNDATION_FRAMEWORK",
            "-module-name",
            module,
        ]
        .map(String::from)
        .to_vec();
        arguments.extend(["-I".to_string(), text(&host), "-L".to_string(), text(&host)]);
        for (name, source) in sources.iter().chain(&[("Constants.swift", &*constants)]) {
            let file = folder.join(module).join(name);
            let failed = |error: io::Error| format!("{}: {error}", file.display());
            fs::create_dir_all(file.parent().unwrap_or(folder)).map_err(failed)?;
            fs::write(&file, source).map_err(failed)?;
            arguments.push(text(&file));
        }
        arguments.extend(["-o".to_string(), text(&plugin(folder, module))]);
        let output = run(swiftc, &arguments)?;
        if output.status.success() {
            return Ok(());
        }
        Err(format!(
            "cannot compile {module}, which SwiftUI apps need. The toolchain must have \
             SwiftSyntax in {}, as the ones from swift.org do:\n{}",
            host.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    };
    std::thread::scope(|scope| {
        let threads =
            PLUGINS.map(|(module, sources)| scope.spawn(move || compile(module, sources)));
        threads.into_iter().try_for_each(|thread| {
            thread
                .join()
                .unwrap_or_else(|_| Err("a thread stopped".into()))
        })
    })
}

/// Compile the functions that clang calls for `target` into `folder`, as a library so that an app
/// gets only the files that it uses. `None` where the compiler has its own.
pub fn runtime_library(
    toolchain: &Toolchain,
    target: &BuildTarget,
    folder: &Path,
) -> Result<Option<PathBuf>, String> {
    if !IS_NEEDED {
        return Ok(None);
    }
    let named = |name: &str| folder.join(name).to_string_lossy().into_owned();
    let library = named("libparon-runtime.a");
    let files = RUNTIME.map(|(name, code)| {
        let named = |kind: &str| named(&format!("paron-{name}.{kind}"));
        let code = format!("// For {}.\n{code}", target.triple);
        (named("c"), named("o"), code)
    });
    // A new library makes every program that has it link again.
    let is_new = |(source, _, code): &(String, String, String)| {
        fs::read_to_string(source).is_ok_and(|it| it == *code)
    };
    if files.iter().all(is_new) && Path::new(&library).exists() {
        return Ok(Some(library.into()));
    }
    // When clang fails, an old library beside the new source would look right.
    match fs::remove_file(&library) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!("{library}: {error}"));
        }
        _ => {}
    }
    let run = |program: &[String], arguments: &[&str]| {
        let output = run(program, arguments)?;
        if output.status.success() {
            return Ok(());
        }
        let messages = String::from_utf8_lossy(&output.stderr);
        Err(format!("{}: {}", program.join(" "), messages.trim()))
    };
    for (source, object, code) in &files {
        fs::write(source, code).map_err(|error| format!("{source}: {error}"))?;
        let compile = ["-target", &target.triple, "-Os", "-c", source, "-o", object];
        run(&toolchain.clang, &compile)?;
    }
    let mut pack = vec!["rcs", library.as_str()];
    pack.extend(files.iter().map(|(_, object, _)| object.as_str()));
    run(&["ar".to_string()], &pack)?;
    Ok(Some(library.into()))
}

pub(crate) fn is_before(version: &str, limit: (u32, u32)) -> bool {
    let mut parts = version.split('.').map(|part| part.parse().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0)) < limit
}

fn run<S: AsRef<std::ffi::OsStr>>(program: &[String], arguments: &[S]) -> Result<Output, String> {
    let (first, rest) = program.split_first().ok_or("no compiler is named")?;
    Command::new(first)
        .args(rest)
        .args(arguments)
        .output()
        .map_err(|error| format!("{first}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_toolchain_says_its_version_and_folder() {
        let json = r#"{"compilerVersion": "Swift version 6.4.4 (swift-6.4.4-RELEASE)",
            "paths": {"runtimeResourcePath": "/usr/lib/swift"}}"#;
        let identity = Identity::parse(json).unwrap();
        assert_eq!(identity.resources, Path::new("/usr/lib/swift"));
        let other = Identity {
            version: "Swift version 6.4.5".to_string(),
            ..identity.clone()
        };
        assert_ne!(identity.key(), other.key());
        assert_eq!(Identity::parse("{}"), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_compiler_has_to_say_a_version_that_reads_the_sdk() {
        let root = std::env::temp_dir().join(format!("paron_swift_{}", std::process::id()));
        let modules = root.join("usr/lib/swift/Swift.swiftmodule");
        fs::create_dir_all(&modules).unwrap();
        let interface =
            "// swift-compiler-version: Apple Swift version 6.4.2 (swiftlang-6.4.2.1)\n";
        fs::write(modules.join("arm64.swiftinterface"), interface).unwrap();
        let settings = r#"{"DisplayName": "iOS 27.2", "Version": "27.2"}"#;
        fs::write(root.join("SDKSettings.json"), settings).unwrap();
        let sdk = IosSdk::open(&root).unwrap();
        // The shell gets `--version` as the name of the script, which is `$0`.
        let check = |script: &str| {
            let swiftc = ["/bin/sh", "-c", script].map(str::to_string).to_vec();
            let toolchain = Toolchain {
                swiftc,
                ..Toolchain::default()
            };
            check_version(&toolchain, &sdk)
        };
        assert_eq!(
            check("echo 'Swift version 6.4.4 (swift-6.4.4-RELEASE)'"),
            Ok(())
        );
        for (script, reason) in [
            (
                "echo Swift version 6.3.2",
                "is Swift 6.3.2, which cannot read",
            ),
            (
                "echo hello",
                "names no version of Swift: exit status: 0\nhello",
            ),
            (
                "echo no toolchain >&2; exit 3",
                "exit status: 3\nno toolchain",
            ),
        ] {
            let error = check(script).unwrap_err();
            assert!(error.contains(reason), "{error}");
        }

        let toolchain = Toolchain {
            swiftc: vec!["/nowhere/swiftc".to_string()],
            ..Toolchain::default()
        };
        let error = check_version(&toolchain, &sdk).unwrap_err();
        assert!(error.starts_with("/nowhere/swiftc: "), "{error}");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(is_before("15.0", (15, 4)));
        assert!(is_before("15", (15, 4)));
        assert!(!is_before("15.4", (15, 4)));
        assert!(!is_before("15.10", (15, 4)));
        assert!(!is_before("17.0", (15, 4)));
    }
}
