//! Swift for iOS with a toolchain that was made for Linux.
//!
//! The compiler itself can make code for iOS, but three things around it are for Linux:
//!
//! * its folder of resources has headers of Linux, which hide those of the SDK, and a
//!   `SwiftShims` that the compiler then does not look for in the SDK. [`adapt`] gives it a
//!   folder that has only the headers of clang;
//! * the macros of `SwiftUI` and Foundation are plugins that Apple ships for macOS. [`adapt`]
//!   compiles the ones in `macros/`, once for each toolchain;
//! * the library of the compiler with the function behind `#available` is missing.
//!   [`runtime_library`] makes it.
//!
//! On a Mac all of this does nothing: Apple's toolchain has everything.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Mutex;

use crate::command::{BuildTarget, Toolchain, is_ios_triple, is_simulator_triple, version_of};

/// The plugins, by the name of the module that the SDK gives its macros.
const PLUGINS: [(&str, &str); 4] = [
    ("SwiftUIMacros", include_str!("macros/SwiftUIMacros.swift")),
    (
        "PreviewsMacros",
        include_str!("macros/PreviewsMacros.swift"),
    ),
    (
        "FoundationMacros",
        include_str!("macros/FoundationMacros.swift"),
    ),
    (
        "SwiftDataMacros",
        include_str!("macros/SwiftDataMacros.swift"),
    ),
];

const AVAILABILITY: &str = include_str!("availability.c");

/// Whether the build needs what this module makes.
fn is_needed(target: &BuildTarget) -> bool {
    !cfg!(target_os = "macos") && target.sdk_path.is_some() && is_ios_triple(&target.triple)
}

/// The toolchain with the arguments that make its Swift compiler work for iOS.
///
/// # Errors
///
/// Also for an iOS before 12.2, which has no Swift of its own. The compiler then reads a
/// file of Xcode, and its message says only the path of that file.
pub fn adapt(toolchain: &Toolchain, target: &BuildTarget) -> Result<Toolchain, String> {
    let mut toolchain = toolchain.clone();
    let is_adapted = toolchain.swiftc.iter().any(|it| it == "-resource-dir");
    if !is_needed(target) || is_adapted || std::env::var_os("SWIFT_RESOURCE_DIR").is_some() {
        return Ok(toolchain);
    }
    let version = version_of(&target.triple);
    if is_before(&version, (12, 2)) {
        return Err(format!(
            "on Linux, Swift compiles for iOS 12.2 and later, and the deployment target is \
             {version}. Xcode 27.2 supports iOS 15.0 and later: set IPHONEOS_DEPLOYMENT_TARGET \
             = 15.0 in the project"
        ));
    }
    let support = Support::find_or_make(&toolchain.swiftc, &cache_folder()?)?;
    toolchain.swiftc.extend(support.arguments());
    Ok(toolchain)
}

/// The folder of resources for `SWIFT_RESOURCE_DIR`, and the arguments for each Swift file, that
/// make the compiler of Linux work for iOS in Swift Build.
pub fn resources_and_arguments(swiftc: &[String]) -> Result<(PathBuf, Vec<String>), String> {
    let support = Support::find_or_make(swiftc, &cache_folder()?)?;
    // The first two name the folder.
    let arguments = support.arguments().split_off(2);
    Ok((resources(&support.folder), arguments))
}

/// The folders with the libraries that a Swift program for this computer runs with.
pub fn runtime_folders(swiftc: &[String]) -> Result<Vec<PathBuf>, String> {
    let output = run(swiftc, &["-print-target-info"])?;
    let info: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("{} does not say where it is: {error}", swiftc.join(" ")))?;
    let folders = info["paths"]["runtimeLibraryPaths"].as_array();
    let folders = folders.into_iter().flatten().filter_map(|it| it.as_str());
    Ok(folders.map(PathBuf::from).collect())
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
        let mut text = format!("{}\n{}\n", self.version, self.resources.display());
        for (_, source) in PLUGINS {
            text += source;
        }
        let hash = crate::sign::sha256(text.as_bytes());
        hash[..8].iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

/// The folder that [`adapt`] makes for a toolchain.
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
        let mut arguments = vec!["-resource-dir".to_string(), text(resources(&self.folder))];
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

/// A folder of resources with the headers of clang and nothing else. Without a `shims` in
/// it, the compiler takes the one of the SDK.
fn make_resources(folder: &Path, toolchain: &Path) -> io::Result<()> {
    let resources = resources(folder);
    // The linker warns about a folder of libraries that does not exist.
    fs::create_dir_all(resources.join("iphoneos"))?;
    fs::create_dir_all(resources.join("iphonesimulator"))?;
    #[cfg(unix)]
    std::os::unix::fs::symlink(
        fs::canonicalize(toolchain.join("clang"))?,
        resources.join("clang"),
    )?;
    Ok(())
}

/// Compile the plugins, all at the same time.
fn make_plugins(folder: &Path, swiftc: &[String], toolchain: &Path) -> Result<(), String> {
    eprintln!("paron: compiling the macros of Apple's frameworks for this Swift toolchain, once");
    let host = toolchain.join("host");
    let original = host.join("plugins/libFoundationMacros.so");
    let constants = format!(
        "let toolchainPlugin = {:?}\n",
        original.display().to_string()
    );
    let compile = |module: &str, source: &str| -> Result<(), String> {
        let sources = folder.join(module);
        let write = |name: &str, text: &str| {
            fs::write(sources.join(name), text)
                .map_err(|error| format!("{}: {error}", sources.join(name).display()))
        };
        fs::create_dir_all(&sources).map_err(|error| format!("{}: {error}", sources.display()))?;
        write("Macros.swift", source)?;
        write("Constants.swift", &constants)?;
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
            "-module-name",
            module,
        ]
        .map(String::from)
        .to_vec();
        arguments.extend(["-I".to_string(), text(&host), "-L".to_string(), text(&host)]);
        arguments.push(text(&sources.join("Macros.swift")));
        arguments.push(text(&sources.join("Constants.swift")));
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
        let threads = PLUGINS.map(|(module, source)| scope.spawn(move || compile(module, source)));
        threads.into_iter().try_for_each(|thread| {
            thread
                .join()
                .unwrap_or_else(|_| Err("a thread stopped".into()))
        })
    })
}

/// Compile the function behind `#available` for `target` into `folder`, as a library so that
/// only an app that uses it gets it. `None` where the compiler has its own.
pub fn runtime_library(
    toolchain: &Toolchain,
    target: &BuildTarget,
    folder: &Path,
) -> Result<Option<PathBuf>, String> {
    if !is_needed(target) {
        return Ok(None);
    }
    let named = |name: &str| folder.join(name).to_string_lossy().into_owned();
    let (source, object, library) = (
        named("paron-runtime.c"),
        named("paron-runtime.o"),
        named("libparon-runtime.a"),
    );
    // A new library makes every program that has it link again.
    let code = format!("// For {}.\n{AVAILABILITY}", target.triple);
    if fs::read_to_string(&source).is_ok_and(|it| it == code) && Path::new(&library).exists() {
        return Ok(Some(library.into()));
    }
    // When clang fails, an old library beside the new source would look right.
    match fs::remove_file(&library) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!("{library}: {error}"));
        }
        _ => {}
    }
    fs::write(&source, code).map_err(|error| format!("{source}: {error}"))?;
    let compile = [
        "-target",
        &target.triple,
        "-Os",
        "-c",
        &source,
        "-o",
        &object,
    ];
    for (program, arguments) in [
        (toolchain.clang.clone(), compile.to_vec()),
        (vec!["ar".to_string()], vec!["rcs", &library, &object]),
    ] {
        let output = run(&program, &arguments)?;
        if !output.status.success() {
            let messages = String::from_utf8_lossy(&output.stderr);
            return Err(format!("{}: {}", program.join(" "), messages.trim()));
        }
    }
    Ok(Some(library.into()))
}

/// Refuse an app for an iOS that needs a library which only Xcode has.
///
/// iOS 15.0 to 15.3 have a Swift runtime with errors, and `libswiftCompatibility56.a` in the
/// app corrects them. Without it the linker stops on a symbol that says nothing.
pub fn check_compatibility(target: &BuildTarget) -> Result<(), String> {
    let Some(sdk) = target.sdk_path.as_deref().filter(|_| is_needed(target)) else {
        return Ok(());
    };
    let version = version_of(&target.triple);
    let library = Path::new("usr/lib/swift/libswiftCompatibility56.a");
    if !is_before(&version, (15, 4)) || sdk.join(library).exists() {
        return Ok(());
    }
    let platform = if is_simulator_triple(&target.triple) {
        "iphonesimulator"
    } else {
        "iphoneos"
    };
    Err(format!(
        "an app for iOS {version} needs {}, which the SDK at {} does not have. Run `paron sdk \
         prepare` on the Mac, on the SDK inside Xcode, or copy the file from {platform} in \
         XcodeDefault.xctoolchain/usr/lib/swift. With IPHONEOS_DEPLOYMENT_TARGET = 15.4 it \
         is not needed",
        library.display(),
        sdk.display(),
    ))
}

fn is_before(version: &str, limit: (u32, u32)) -> bool {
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

    #[test]
    fn versions_compare_by_number() {
        assert!(is_before("15.0", (15, 4)));
        assert!(is_before("15", (15, 4)));
        assert!(!is_before("15.4", (15, 4)));
        assert!(!is_before("15.10", (15, 4)));
        assert!(!is_before("17.0", (15, 4)));
    }

    #[test]
    fn another_system_needs_nothing() {
        let target = BuildTarget {
            triple: "aarch64-unknown-linux-gnu".to_string(),
            sdk_path: None,
            objc_runtime: crate::command::ObjcRuntime::default(),
        };
        let toolchain = Toolchain::default();
        assert_eq!(adapt(&toolchain, &target).unwrap().swiftc, ["swiftc"]);
        let folder = Path::new("/nonexistent");
        assert_eq!(runtime_library(&toolchain, &target, folder), Ok(None));
        assert_eq!(check_compatibility(&target), Ok(()));
    }
}
