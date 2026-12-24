//! The iOS SDK, and what it takes to build against it from a non-Apple host.
//!
//! `paron` does not ship or reimplement the SDK: it uses the one installed with
//! Xcode (or any copy of `iPhoneOS.sdk`), which is what makes every API the app
//! uses available — the app links against Apple's own stub libraries.
//!
//! Two things stand between a Linux host and a linked iOS binary:
//!
//! * **The linker.** Mach-O needs `ld64.lld`. It is not part of a default Linux
//!   toolchain, so its location is configurable.
//! * **The stub format.** Current SDKs name architectures that the available
//!   linkers do not know (`arm64e.x1-ios`), and a linker that cannot parse a stub
//!   refuses to link the framework. [`prepare_stubs`] rewrites those architecture
//!   spellings in a copy of the SDK; the symbols themselves are untouched, so
//!   nothing about what the app can call changes.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// An iOS SDK on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IosSdk {
    /// The SDK root: contains `SDKSettings.json`, `usr/lib`, `System/Library`.
    pub root: PathBuf,
    /// Display name from the SDK settings, e.g. "iOS 27.2".
    pub name: String,
    /// The SDK's own version, e.g. "27.2".
    pub version: String,
    /// Whether this is the simulator SDK rather than the device one.
    pub simulator: bool,
}

impl IosSdk {
    /// Load an SDK from `root`, and fail when the directory is not one.
    pub fn open(root: &Path) -> Option<IosSdk> {
        let settings = root.join("SDKSettings.json");
        let text = fs::read_to_string(&settings).ok()?;
        let name = json_string(&text, "DisplayName").unwrap_or_else(|| "iOS".to_string());
        let version = name
            .split_whitespace()
            .last()
            .unwrap_or("0.0")
            .trim_start_matches("iOS")
            .to_string();
        if name.is_empty() {
            return None;
        }
        let simulator = root.to_string_lossy().contains("iPhoneSimulator")
            || name.to_ascii_lowercase().contains("simulator");
        Some(IosSdk {
            root: root.to_path_buf(),
            name,
            version,
            simulator,
        })
    }

    /// Find an SDK: the explicit path, then `$IPHONEOS_SDK`, then the places
    /// Xcode installs one (useful when running on a Mac).
    pub fn discover(explicit: Option<&Path>) -> Option<IosSdk> {
        if let Some(path) = explicit {
            if let Some(sdk) = Self::open(path) {
                return Some(sdk);
            }
        }
        if let Some(path) = std::env::var_os("IPHONEOS_SDK") {
            if let Some(sdk) = Self::open(Path::new(&path)) {
                return Some(sdk);
            }
        }
        let candidates = [
            "/Applications/Xcode.app/Contents/Developer/Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk",
            "/Applications/Xcode-beta.app/Contents/Developer/Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk",
        ];
        for candidate in candidates {
            if let Some(sdk) = Self::open(Path::new(candidate)) {
                return Some(sdk);
            }
        }
        None
    }

    /// Find the simulator SDK: `$IPHONESIMULATOR_SDK`, then the Xcode install.
    pub fn discover_simulator(explicit: Option<&Path>) -> Option<IosSdk> {
        if let Some(path) = explicit {
            if let Some(sdk) = Self::open(path) {
                return Some(sdk);
            }
        }
        if let Some(path) = std::env::var_os("IPHONESIMULATOR_SDK") {
            if let Some(sdk) = Self::open(Path::new(&path)) {
                return Some(sdk);
            }
        }
        let candidates = [
            "/Applications/Xcode.app/Contents/Developer/Platforms/iPhoneSimulator.platform/Developer/SDKs/iPhoneSimulator.sdk",
            "/Applications/Xcode-beta.app/Contents/Developer/Platforms/iPhoneSimulator.platform/Developer/SDKs/iPhoneSimulator.sdk",
        ];
        for candidate in candidates {
            if let Some(sdk) = Self::open(Path::new(candidate)) {
                return Some(sdk);
            }
        }
        None
    }

    /// The platform name a Mach-O linker expects.
    pub fn platform_name(&self) -> &'static str {
        if self.simulator {
            "ios-simulator"
        } else {
            "ios"
        }
    }

    /// The `-mios-version-min` value: the project's deployment target when it
    /// has one, else the SDK version.
    pub fn deployment_target(&self, requested: Option<&str>) -> String {
        match requested {
            Some(value) if !value.trim().is_empty() => value.trim().to_string(),
            _ => self.version.clone(),
        }
    }

    /// Arguments for compiling one source file to an iOS object.
    pub fn compile_args(&self, deployment: &str, arch: &str) -> Vec<String> {
        vec![
            "-target".to_string(),
            format!("{arch}-apple-ios{deployment}"),
            "-isysroot".to_string(),
            self.root.to_string_lossy().into_owned(),
            format!("-F{}", self.frameworks_dir().to_string_lossy()),
            format!("-mios-version-min={deployment}"),
        ]
    }

    /// Arguments for linking, including the linker that can produce Mach-O.
    pub fn link_args(&self, deployment: &str, arch: &str, linker: Option<&Path>) -> Vec<String> {
        let mut args = vec![
            "-target".to_string(),
            format!("{arch}-apple-ios{deployment}"),
            "-isysroot".to_string(),
            self.root.to_string_lossy().into_owned(),
            format!("-F{}", self.frameworks_dir().to_string_lossy()),
            format!("-L{}", self.root.join("usr/lib").to_string_lossy()),
        ];
        if let Some(dir) = linker {
            args.push(format!("-B{}", dir.to_string_lossy()));
        }
        args.push("-fuse-ld=lld".to_string());
        args.push(format!(
            "-Wl,-platform_version,ios,{deployment},{deployment}"
        ));
        args
    }

    pub fn frameworks_dir(&self) -> PathBuf {
        self.root.join("System/Library/Frameworks")
    }
}

/// Copy `source` to `destination`, rewriting the architecture spellings in the
/// `.tbd` stub files so an available linker can read them.
///
/// Only the `targets:` lists change: a stub's symbol list is what the link
/// needs, and it is left exactly as Apple shipped it.
pub fn prepare_stubs(source: &Path, destination: &Path) -> io::Result<usize> {
    fs::create_dir_all(destination)?;
    let mut rewritten = 0;
    copy_and_rewrite(source, destination, &mut rewritten)?;
    copy_compatibility_libraries(source, destination)?;
    Ok(rewritten)
}

/// Put the libraries that Swift links into an app for an older iOS in the prepared SDK.
///
/// Xcode has them next to its compiler and not in the SDK, so a Linux machine that gets only
/// the SDK would not have them. An SDK outside Xcode is prepared without them.
fn copy_compatibility_libraries(source: &Path, destination: &Path) -> io::Result<()> {
    let source = fs::canonicalize(source)?;
    // `<developer>/Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk`
    let mut parents = source.ancestors().skip(3);
    let (platform, developer) = (parents.next(), parents.nth(1));
    let platform = platform.and_then(Path::file_stem).unwrap_or_default();
    let libraries = developer
        .unwrap_or(&source)
        .join("Toolchains/XcodeDefault.xctoolchain/usr/lib/swift")
        .join(platform.to_ascii_lowercase());
    if platform.is_empty() || !libraries.is_dir() {
        return Ok(());
    }
    let destination = destination.join("usr/lib/swift");
    fs::create_dir_all(&destination)?;
    for entry in fs::read_dir(libraries)? {
        let entry = entry?;
        let name = entry.file_name();
        let text = name.to_string_lossy();
        if text.starts_with("libswiftCompatibility") && text.ends_with(".a") {
            let copy = destination.join(&name);
            let _ = fs::remove_file(&copy);
            fs::copy(entry.path(), copy)?;
        }
    }
    Ok(())
}

fn copy_and_rewrite(source: &Path, destination: &Path, rewritten: &mut usize) -> io::Result<()> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let target = destination.join(entry.file_name());
        let file_type = entry.file_type()?;

        if file_type.is_symlink() {
            // Keep symlinks as links; they are how Apple shares stub names.
            if let Ok(link) = fs::read_link(&path) {
                let _ = fs::remove_file(&target);
                #[cfg(unix)]
                let _ = std::os::unix::fs::symlink(link, &target);
            }
            continue;
        }
        if file_type.is_dir() {
            fs::create_dir_all(&target)?;
            copy_and_rewrite(&path, &target, rewritten)?;
            continue;
        }

        // Xcode's files are read-only and a copy keeps that, so a second
        // preparation has to replace them rather than write over them.
        let _ = fs::remove_file(&target);
        if path.extension().and_then(|e| e.to_str()) == Some("tbd") {
            let text = fs::read_to_string(&path)?;
            let patched = rewrite_unknown_architectures(&text);
            if patched != text {
                *rewritten += 1;
            }
            fs::write(&target, patched)?;
        } else {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

/// Replace the architecture spelling Apple writes and linkers do not know.
///
/// `arm64e.x1-ios` is not a triple any linker parses; `arm64-ios` is the same
/// library under a name they do. Apple writes it in *every* platform's stubs —
/// iOS, macOS, Mac Catalyst, watchOS — so rewriting only iOS's leaves the rest
/// unlinkable.
pub fn rewrite_unknown_architectures(text: &str) -> String {
    const PREFIX: &str = "arm64e.x1-";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(PREFIX) {
        out.push_str(&rest[..start]);
        let tail = &rest[start + PREFIX.len()..];
        let platform_length = tail
            .find(|c: char| !(c.is_ascii_alphanumeric()))
            .unwrap_or(tail.len());
        out.push_str("arm64-");
        out.push_str(&tail[..platform_length]);
        rest = &tail[platform_length..];
    }
    out.push_str(rest);
    out
}

/// The Swift toolchain an SDK expects: its interfaces are built by a specific
/// Swift version, and only a matching compiler can read them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwiftToolchain {
    /// The build tag the SDK's interfaces were produced by, e.g.
    /// `swiftlang-6.4.2.1.9`.
    pub expected_tag: Option<String>,
    /// A resource directory to force, from `$SWIFT_RESOURCE_DIR`.
    pub resource_dir: Option<PathBuf>,
    /// The Swift version the SDK's interfaces were built with, if knowable.
    pub expected_version: Option<String>,
}

impl SwiftToolchain {
    /// What the SDK says about its Swift modules, and any resource directory the
    /// caller insists on.
    ///
    /// A compiler that ships with the same toolchain as the SDK needs nothing:
    /// `-sdk` is enough for it to find the platform's modules *and* its own
    /// `SwiftShims`. `$SWIFT_RESOURCE_DIR` therefore only takes effect when it is
    /// set, and it is not a substitute for a matching compiler — the shims live
    /// in the toolchain, not in the SDK.
    pub fn for_sdk(sdk: &IosSdk) -> Option<SwiftToolchain> {
        let in_sdk = sdk.root.join("usr/lib/swift");
        let interface = interface_text(&in_sdk)?;
        Some(SwiftToolchain {
            expected_version: interface_swift_version(&in_sdk),
            expected_tag: interface_swift_tag(&interface),
            resource_dir: std::env::var_os("SWIFT_RESOURCE_DIR").map(PathBuf::from),
        })
    }

    /// Whether `swiftc` can read the SDK's Swift modules. `None` when the SDK
    /// does not say, in which case the check is skipped rather than guessed.
    pub fn version_matches(&self, swiftc: &Path) -> Option<bool> {
        let expected = self.expected_version.as_deref()?;
        let output = std::process::Command::new(swiftc)
            .arg("--version")
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&output.stdout);
        // Only the version is compared. A toolchain of the same version built by
        // someone other than Apple reads these modules perfectly well — an
        // open-source 6.4.2 builds against the 27.2 SDK — so a differing build
        // tag is not a reason to refuse.
        Some(matches_version(&text, expected))
    }

    /// Arguments that point the compiler at the SDK's Swift modules, and at the
    /// builtin headers of the C compiler behind the importer.
    ///
    /// The second part matters: `-resource-dir` redirects the Swift resources, so
    /// the importer no longer finds `stdbool.h` and friends on its own, and
    /// everything that touches a C header fails with "file not found" rather than
    /// anything resembling the cause.
    pub fn arguments(&self, swiftc: &Path) -> Vec<String> {
        let mut argv = Vec::new();
        if let Some(dir) = &self.resource_dir {
            argv.push("-resource-dir".to_string());
            argv.push(dir.to_string_lossy().into_owned());
        }
        if self.resource_dir.is_some() {
            if let Some(include) = clang_builtin_include(swiftc) {
                argv.push("-Xcc".to_string());
                argv.push("-isystem".to_string());
                argv.push("-Xcc".to_string());
                argv.push(include.to_string_lossy().into_owned());
            }
        }
        argv
    }
}

/// The builtin C headers shipped with the C compiler behind `swiftc`, at
/// `<toolchain>/usr/lib/clang/<version>/include`.
pub fn clang_builtin_include(swiftc: &Path) -> Option<PathBuf> {
    // `swiftc` may be a bare name resolved through PATH; the layout is only
    // discoverable from a real path.
    let resolved = if swiftc.components().count() > 1 {
        swiftc.to_path_buf()
    } else {
        resolve_on_path(swiftc.as_os_str().to_str().unwrap_or("swiftc"))?
    };
    let bin = resolved.parent()?;
    let lib = bin.parent()?.join("lib/clang");
    let mut candidates: Vec<PathBuf> = fs::read_dir(&lib)
        .ok()?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path().join("include"))
        .filter(|include| include.join("stdbool.h").exists())
        .collect();
    candidates.sort();
    candidates.pop() // newest version wins
}

/// Resolve a bare program name through `$PATH`.
fn resolve_on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// The Swift version from a `.swiftinterface` header, e.g. `6.4.2` from
/// `// swift-compiler-version: Apple Swift version 6.4.2 effective-5.10 ...`.
/// The first `.swiftinterface` of the SDK's Swift module.
fn interface_text(resource_dir: &Path) -> Option<String> {
    let modules = resource_dir.join("Swift.swiftmodule");
    for entry in fs::read_dir(&modules).ok()? {
        let path = entry.ok()?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("swiftinterface") {
            continue;
        }
        return fs::read_to_string(&path).ok();
    }
    None
}

pub fn interface_swift_version(resource_dir: &Path) -> Option<String> {
    let modules = resource_dir.join("Swift.swiftmodule");
    for entry in fs::read_dir(&modules).ok()? {
        let path = entry.ok()?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("swiftinterface") {
            continue;
        }
        let text = fs::read_to_string(&path).ok()?;
        return version_from_interface(&text);
    }
    None
}

fn version_from_interface(text: &str) -> Option<String> {
    let marker = "swift-compiler-version:";
    let start = text.find(marker)? + marker.len();
    let line = text[start..].lines().next()?.trim();
    // "... Apple Swift version 6.4.2 effective-5.10 (swiftlang-...)"
    let after = line.split("Swift version").nth(1)?.trim();
    let version = after.split_whitespace().next()?;
    version
        .chars()
        .next()?
        .is_ascii_digit()
        .then(|| version.to_string())
}

/// Whether `swiftc --version` output satisfies `expected` (same major.minor).
pub fn matches_version(output: &str, expected: &str) -> bool {
    let Some(reported) = reported_swift_version(output) else {
        return false;
    };
    fn major_minor(text: &str) -> (u32, u32) {
        let mut parts = text.split('.');
        let major = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        let minor = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        (major, minor)
    }
    major_minor(&reported) == major_minor(expected)
}

/// The version `swiftc --version` reports.
///
/// The line does not always start with it — Xcode's compiler prints
/// `swift-driver version: 1.168.6 Apple Swift version 6.4.2 (...) — so the
/// marker is searched for rather than anchored.
pub fn reported_swift_version(output: &str) -> Option<String> {
    let after = output.split("Swift version").nth(1)?;
    let version = after.split_whitespace().next()?;
    version
        .chars()
        .next()?
        .is_ascii_digit()
        .then(|| version.to_string())
}

/// The build tag in the parentheses, `swiftlang-6.4.2.1.9` or
/// `swift-6.4.2-RELEASE`.
pub fn reported_swift_tag(output: &str) -> Option<String> {
    let after = output.split("Swift version").nth(1)?;
    let open = after.find('(')?;
    let rest = &after[open + 1..];
    let close = rest.find(')')?;
    Some(rest[..close].split_whitespace().next()?.to_string())
}

/// Whatever an SDK's `.swiftinterface` says about the build tag.
pub fn interface_swift_tag(text: &str) -> Option<String> {
    let marker = "swift-compiler-version:";
    let start = text.find(marker)? + marker.len();
    let line = text[start..].lines().next()?.trim();
    let open = line.find('(')?;
    let rest = &line[open + 1..];
    let close = rest.find(')')?;
    Some(rest[..close].split_whitespace().next()?.to_string())
}

/// Find a Mach-O linker: `$PARON_LD64_LLD`, then `PATH`, then the usual LLVM
/// install directories.
///
/// `PATH` matters because a toolchain does not have to be installed system-wide:
/// a userspace LLVM unpacked somewhere is as good as one from the package
/// manager, and the VM this was tested on has no root. Without any of these the
/// compiler would pick the host `ld`, which cannot link Mach-O at all.
///
/// The `ld64.lld` of a Swift toolchain comes last. It is often the first one on `PATH`, and
/// it refuses to link for iOS ("this version of lld does not support linking for platform").
pub fn find_macho_linker() -> Option<PathBuf> {
    find_macho_linker_in(
        std::env::var_os("PARON_LD64_LLD").map(PathBuf::from),
        std::env::var_os("PATH"),
    )
}

/// The search itself, with the environment passed in so it can be tested.
pub fn find_macho_linker_in(
    explicit: Option<PathBuf>,
    path_var: Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    if let Some(path) = explicit {
        if path.join("ld64.lld").is_file() {
            return Some(path);
        }
        if path.is_file() && path.ends_with("ld64.lld") {
            return path.parent().map(Path::to_path_buf);
        }
    }
    // On macOS the compiler's own linker is Apple's `ld`, which understands
    // every platform; there is nothing to add to the command line.
    if cfg!(target_os = "macos") {
        return None;
    }
    let usual = [
        "/usr/lib/llvm-21/bin",
        "/usr/lib/llvm-20/bin",
        "/usr/lib/llvm-19/bin",
        "/usr/lib/llvm-18/bin",
        "/usr/bin",
    ];
    let mut found: Vec<PathBuf> = std::env::split_paths(&path_var.unwrap_or_default())
        .chain(usual.map(PathBuf::from))
        .filter(|dir| dir.join("ld64.lld").exists())
        .collect();
    let best = found.iter().position(|dir| !is_of_swift(dir)).unwrap_or(0);
    (!found.is_empty()).then(|| found.swap_remove(best))
}

/// Whether the `ld64.lld` in `dir` is a part of a Swift toolchain.
pub(crate) fn is_of_swift(dir: &Path) -> bool {
    std::process::Command::new(dir.join("ld64.lld"))
        .arg("--version")
        .output()
        .is_ok_and(|output| String::from_utf8_lossy(&output.stdout).contains("swiftlang"))
}

/// The first `"key": "value"` string in a flat JSON object. `SDKSettings.json`
/// is only ever read for its display name, so a full parser is not warranted.
fn json_string(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let start = text.find(&needle)? + needle.len();
    let rest = &text[start..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    let mut chars = after.chars();
    if chars.next() != Some('"') {
        return None;
    }
    let mut value = String::new();
    for ch in chars {
        match ch {
            '"' => return Some(value),
            '\\' => {}
            other => value.push(other),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_sdk(dir: &Path) -> PathBuf {
        let root = dir.join("iPhoneOS.sdk");
        fs::create_dir_all(root.join("System/Library/Frameworks/UIKit.framework")).unwrap();
        fs::create_dir_all(root.join("usr/lib")).unwrap();
        fs::write(
            root.join("SDKSettings.json"),
            r#"{ "DisplayName" : "iOS 27.2", "CanonicalName" : "iphoneos27.2" }"#,
        )
        .unwrap();
        fs::write(
            root.join("System/Library/Frameworks/UIKit.framework/UIKit.tbd"),
            "--- !tapi-tbd\ntbd-version: 4\ntargets: [ arm64e-ios, arm64e.x1-ios ]\n",
        )
        .unwrap();
        root
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("paron_ios_{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn opens_an_sdk_and_reads_its_version() {
        let dir = temp_dir("open");
        let root = fake_sdk(&dir);
        let sdk = IosSdk::open(&root).expect("sdk should open");
        assert_eq!(sdk.name, "iOS 27.2");
        assert_eq!(sdk.version, "27.2");
        assert_eq!(sdk.frameworks_dir(), root.join("System/Library/Frameworks"));
    }

    #[test]
    fn rejects_a_directory_that_is_not_an_sdk() {
        let dir = temp_dir("reject");
        assert!(IosSdk::open(&dir).is_none());
    }

    #[test]
    fn compile_arguments_target_ios_with_the_sdk_as_sysroot() {
        let dir = temp_dir("compile");
        let root = fake_sdk(&dir);
        let sdk = IosSdk::open(&root).unwrap();
        let args = sdk.compile_args("17.0", "arm64");
        assert_eq!(args[1], "arm64-apple-ios17.0");
        assert!(args.contains(&"-isysroot".to_string()));
        assert!(args.contains(&root.to_string_lossy().into_owned()));
        assert!(args.iter().any(|a| a == "-mios-version-min=17.0"));
        assert!(
            args.iter()
                .any(|a| a.ends_with("System/Library/Frameworks"))
        );
    }

    #[test]
    fn preparing_twice_replaces_read_only_files() {
        let dir = std::env::temp_dir().join("paron_ios_prepare_twice");
        let _ = fs::remove_dir_all(&dir);
        let source = dir.join("sdk");
        fs::create_dir_all(&source).unwrap();
        let header = source.join("UIKit.h");
        fs::write(&header, "@import Foundation;").unwrap();
        let mut permissions = fs::metadata(&header).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&header, permissions).unwrap();
        for _ in 0..2 {
            prepare_stubs(&source, &dir.join("out")).unwrap();
        }
    }

    #[test]
    fn link_arguments_select_a_macho_linker_and_platform_version() {
        let dir = temp_dir("link");
        let root = fake_sdk(&dir);
        let sdk = IosSdk::open(&root).unwrap();
        let linker = PathBuf::from("/usr/lib/llvm-20/bin");
        let args = sdk.link_args("17.0", "arm64", Some(&linker));
        assert!(args.contains(&"-fuse-ld=lld".to_string()));
        assert!(args.contains(&"-B/usr/lib/llvm-20/bin".to_string()));
        assert!(args.contains(&"-Wl,-platform_version,ios,17.0,17.0".to_string()));
        assert!(args.iter().any(|a| a.ends_with("usr/lib")));
    }

    #[test]
    fn deployment_target_prefers_the_projects_value() {
        let dir = temp_dir("deployment");
        let root = fake_sdk(&dir);
        let sdk = IosSdk::open(&root).unwrap();
        assert_eq!(sdk.deployment_target(Some("15.0")), "15.0");
        assert_eq!(sdk.deployment_target(None), "27.2");
        assert_eq!(sdk.deployment_target(Some("   ")), "27.2");
    }

    #[test]
    fn reads_the_swift_version_an_sdk_expects() {
        let dir = temp_dir("swiftver");
        let modules = dir.join("Swift.swiftmodule");
        fs::create_dir_all(&modules).unwrap();
        let interface = concat!(
            "// swift-interface-format-version: 1.0\n",
            "// swift-compiler-version: Apple Swift version 6.4.2 effective-5.10 ",
            "(swiftlang-6.4.2.1.9 clang-2100.4.1.1)\n",
            "// swift-module-flags: -target arm64e-apple-ios27.2\n",
        );
        fs::write(modules.join("arm64e-apple-ios.swiftinterface"), interface).unwrap();
        assert_eq!(interface_swift_version(&dir).as_deref(), Some("6.4.2"));
    }

    #[test]
    fn compares_reported_swift_versions_by_major_and_minor() {
        let reported =
            "Swift version 6.4.2 (swift-6.4.2-RELEASE)\nTarget: aarch64-unknown-linux-gnu\n";
        assert!(matches_version(reported, "6.4.2"));
        assert!(matches_version(reported, "6.4.0"));
        assert!(!matches_version(reported, "6.2.4"));
        assert!(!matches_version("garbage", "6.4.2"));
    }

    #[test]
    fn a_toolchain_reports_its_arguments_and_resource_dir() {
        let dir = temp_dir("swiftargs");
        let modules = dir.join("Swift.swiftmodule");
        fs::create_dir_all(&modules).unwrap();
        fs::write(
            modules.join("x.swiftinterface"),
            "// swift-compiler-version: Apple Swift version 6.4.2 effective-5.10\n",
        )
        .unwrap();
        let toolchain = SwiftToolchain {
            resource_dir: Some(dir.clone()),
            expected_version: interface_swift_version(&dir),
            expected_tag: None,
        };
        let argv = toolchain.arguments(Path::new("/nonexistent/swiftc"));
        assert_eq!(argv[0], "-resource-dir");
        assert_eq!(argv[1], dir.to_string_lossy());

        // Without an explicit resource directory nothing is added: a compiler
        // shipped with the SDK's toolchain finds the modules through `-sdk` and
        // finds its own `SwiftShims`, which a redirected resource directory
        // hides.
        let hosts_own = SwiftToolchain {
            resource_dir: None,
            expected_version: None,
            expected_tag: None,
        };
        assert!(
            hosts_own
                .arguments(Path::new("/nonexistent/swiftc"))
                .is_empty()
        );

        // A real toolchain also points the importer at its C builtin headers.
        let fake_toolchain = dir.clone();
        let bin = fake_toolchain.join("bin");
        let include = fake_toolchain.join("lib/clang/21/include");
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(&include).unwrap();
        fs::write(include.join("stdbool.h"), "").unwrap();
        let swiftc = bin.join("swiftc");
        assert_eq!(clang_builtin_include(&swiftc), Some(include.clone()));
        let argv = toolchain.arguments(&swiftc);
        assert!(argv.contains(&"-isystem".to_string()));
        assert!(argv.iter().any(|a| a.ends_with("lib/clang/21/include")));
        assert_eq!(toolchain.expected_version.as_deref(), Some("6.4.2"));
    }

    #[test]
    fn the_simulator_sdk_is_told_apart_from_the_device_one() {
        let dir = temp_dir("simulator");
        let root = dir.join("iPhoneSimulator.sdk");
        fs::create_dir_all(root.join("System/Library/Frameworks")).unwrap();
        fs::write(
            root.join("SDKSettings.json"),
            r#"{ "DisplayName" : "iOS 27.2 Simulator" }"#,
        )
        .unwrap();
        let sdk = IosSdk::open(&root).expect("opens");
        assert!(sdk.simulator);
        assert_eq!(sdk.platform_name(), "ios-simulator");
    }

    #[test]
    fn preparing_stubs_rewrites_only_the_architecture_lists() {
        let dir = temp_dir("stubs");
        let root = fake_sdk(&dir);
        let out = dir.join("prepared");
        let changed = prepare_stubs(&root, &out).unwrap();
        assert_eq!(changed, 1);
        let stub =
            fs::read_to_string(out.join("System/Library/Frameworks/UIKit.framework/UIKit.tbd"))
                .unwrap();
        assert!(stub.contains("arm64-ios"), "expected arm64 to be listed");
        assert!(!stub.contains("arm64e.x1-ios"));
        // The rest of the file is untouched.
        assert!(stub.starts_with("--- !tapi-tbd\ntbd-version: 4\n"));
    }

    #[test]
    fn preparing_an_sdk_in_xcode_adds_the_libraries_for_an_older_ios() {
        let developer = temp_dir("compatibility");
        let root = fake_sdk(&developer.join("Platforms/iPhoneOS.platform/Developer/SDKs"));
        let swift = developer.join("Toolchains/XcodeDefault.xctoolchain/usr/lib/swift");
        for (platform, text) in [("iphoneos", "device"), ("iphonesimulator", "simulator")] {
            fs::create_dir_all(swift.join(platform)).unwrap();
            fs::write(swift.join(platform).join("libswiftCompatibility56.a"), text).unwrap();
        }
        fs::write(swift.join("iphoneos/libswiftCore.a"), "other").unwrap();

        let out = developer.join("prepared");
        prepare_stubs(&root, &out).unwrap();
        let copied = out.join("usr/lib/swift/libswiftCompatibility56.a");
        assert_eq!(fs::read_to_string(copied).unwrap(), "device");
        assert!(!out.join("usr/lib/swift/libswiftCore.a").exists());
    }
}

#[cfg(test)]
mod linker_tests {
    use super::*;

    #[test]
    fn a_userspace_linker_is_found_on_the_path() {
        // No root, no system install: a toolchain unpacked somewhere and put on
        // PATH has to be enough.
        let dir = std::env::temp_dir().join("paron_linker_path");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ld64.lld"), b"not really a linker").unwrap();

        let path = std::env::join_paths([&dir]).unwrap();
        if cfg!(target_os = "macos") {
            // macOS links with Apple's own `ld`; there is nothing to look for.
            assert_eq!(find_macho_linker_in(None, Some(path)), None);
            return;
        }
        assert_eq!(find_macho_linker_in(None, Some(path)), Some(dir));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_linker_of_a_swift_toolchain_is_not_the_first_choice() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join("paron_linker_swift");
        let _ = std::fs::remove_dir_all(&root);
        let linker = |name: &str, version: &str| {
            let (dir, file) = (root.join(name), root.join(name).join("ld64.lld"));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&file, format!("#!/bin/sh\necho '{version}'\n")).unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
            dir
        };
        let swift = linker(
            "swift",
            "LLD 21.0.0 (https://github.com/swiftlang/llvm-project.git b665)",
        );
        let llvm = linker("llvm", "Ubuntu LLD 21.1.8");
        let path = std::env::join_paths([&swift, &llvm]).unwrap();
        assert_eq!(find_macho_linker_in(None, Some(path)), Some(llvm));
    }

    #[test]
    fn an_explicit_linker_wins() {
        let dir = std::env::temp_dir().join("paron_linker_explicit");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let linker = dir.join("ld64.lld");
        std::fs::write(&linker, b"not really a linker").unwrap();

        // Every caller joins `ld64.lld` to the answer, so it is a directory
        // whether the variable names that or the linker itself.
        for explicit in [&linker, &dir] {
            assert_eq!(
                find_macho_linker_in(Some(explicit.clone()), None),
                Some(dir.clone()),
                "PARON_LD64_LLD={}",
                explicit.display()
            );
        }
    }

    #[test]
    fn an_explicit_linker_that_is_not_there_falls_through() {
        let missing = std::env::temp_dir()
            .join("paron_linker_missing")
            .join("ld64.lld");
        let empty = std::env::join_paths([std::env::temp_dir()]).unwrap();
        let found = find_macho_linker_in(Some(missing), Some(empty));
        // Either a system install answers, or there is none — but never a path
        // that does not exist.
        assert!(
            found
                .as_ref()
                .is_none_or(|path| path.join("ld64.lld").exists())
        );
    }
}

#[cfg(test)]
mod swift_version_tests {
    use super::*;

    // What Xcode's compiler prints: the version is not at the start of the line.
    const APPLE: &str = "swift-driver version: 1.168.6 Apple Swift version 6.4.2 (swiftlang-6.4.2.1.9 clang-2100.4.1.1)\nTarget: arm64-apple-macosx27.2.0\n";
    // What an open-source toolchain of the same version prints.
    const SOURCE: &str =
        "Swift version 6.4.2 (swift-6.4.2-RELEASE)\nTarget: x86_64-unknown-linux-gnu\n";

    #[test]
    fn the_version_is_found_however_the_line_begins() {
        assert_eq!(reported_swift_version(APPLE).as_deref(), Some("6.4.2"));
        assert_eq!(reported_swift_version(SOURCE).as_deref(), Some("6.4.2"));
        assert_eq!(reported_swift_version("no version here"), None);
    }

    #[test]
    fn either_build_of_the_same_version_is_accepted() {
        // Apple's own compiler and an open-source one of the same version both
        // read the SDK's modules; the build tag is not a reason to refuse.
        assert!(matches_version(APPLE, "6.4.2"));
        assert!(matches_version(SOURCE, "6.4.2"));
    }

    #[test]
    fn a_different_version_is_refused() {
        assert!(!matches_version(SOURCE, "6.5.1"));
        assert!(!matches_version(APPLE, "6.5"));
    }

    #[test]
    fn the_tag_is_read_from_an_interface() {
        let text = "// swift-compiler-version: Apple Swift version 6.4.2 effective-5.10 (swiftlang-6.4.2.1.9 clang-2100.4.1.1)\n";
        assert_eq!(
            interface_swift_tag(text).as_deref(),
            Some("swiftlang-6.4.2.1.9")
        );
        assert_eq!(version_from_interface(text).as_deref(), Some("6.4.2"));
    }
}

#[cfg(test)]
mod stub_rewriting {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("paron_stubs_{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// An SDK whose stubs carry the architecture spellings Apple ships, one per
    /// platform.
    fn sdk_with_stubs(dir: &Path) -> PathBuf {
        let root = dir.join("SDK");
        let lib = root.join("usr/lib");
        std::fs::create_dir_all(&lib).unwrap();
        // (file, platform): the file name is a library's, the platform is what
        // Apple writes in the architecture.
        for (file, platform) in [
            ("ios", "ios"),
            ("macos", "macos"),
            ("catalyst", "maccatalyst"),
            ("watchos", "watchos"),
        ] {
            std::fs::write(
                lib.join(format!("lib{file}.tbd")),
                format!(
                    "--- !tapi-tbd\ntbd-version: 4\ntargets: [ arm64e-{platform}, arm64e.x1-{platform} ]\n"
                ),
            )
            .unwrap();
        }
        root
    }

    #[test]
    fn every_platforms_architecture_spelling_is_rewritten() {
        // A linker does not know `arm64e.x1-<platform>`; Apple writes it in every
        // platform's stubs, not only iOS's.
        let dir = temp_dir("all");
        let source = sdk_with_stubs(&dir);
        let destination = dir.join("prepared");
        let rewritten = prepare_stubs(&source, &destination).expect("prepares");
        assert_eq!(rewritten, 4, "one stub per platform should be rewritten");

        for (file, platform) in [
            ("ios", "ios"),
            ("macos", "macos"),
            ("catalyst", "maccatalyst"),
            ("watchos", "watchos"),
        ] {
            let text = std::fs::read_to_string(destination.join(format!("usr/lib/lib{file}.tbd")))
                .unwrap();
            assert!(
                !text.contains("arm64e.x1-"),
                "{platform} still carries the unknown spelling: {text}"
            );
            assert!(
                text.contains(&format!("arm64-{platform}")),
                "{platform} lost its architecture: {text}"
            );
        }
    }

    #[test]
    fn a_stub_without_the_unknown_spelling_is_left_alone() {
        let dir = temp_dir("untouched");
        let root = dir.join("SDK/usr/lib");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("libplain.tbd"), "targets: [ arm64-ios ]\n").unwrap();
        let destination = dir.join("prepared");
        let rewritten = prepare_stubs(&dir.join("SDK"), &destination).expect("prepares");
        assert_eq!(rewritten, 0);
        assert_eq!(
            std::fs::read_to_string(destination.join("usr/lib/libplain.tbd")).unwrap(),
            "targets: [ arm64-ios ]\n"
        );
    }
}
