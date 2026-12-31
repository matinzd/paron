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

use std::fmt::Display;
use std::fs;
use std::io::{
    self,
    ErrorKind::{NotADirectory, NotFound},
};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::package::copy_tree_with;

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
    /// The Xcode that the SDK comes from. One that was prepared by an older version of `paron` does
    /// not say it.
    pub xcode: Option<XcodeVersion>,
}

/// The version of an Xcode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XcodeVersion {
    /// Such as `27.2`.
    pub version: String,
    /// As Xcode writes it in an app: `2720` for 27.2.
    pub number: String,
    /// Such as `27B52`.
    pub build: String,
}

impl XcodeVersion {
    /// Read the `version.plist` of an Xcode.
    fn read(file: &Path) -> Option<XcodeVersion> {
        let value = |key| crate::xcodebuild::plist_value(file, key);
        let version = value("CFBundleShortVersionString")?;
        let mut parts = version.split('.').map(|part| part.parse::<u32>().ok());
        let mut next = || parts.next().unwrap_or(Some(0));
        Some(XcodeVersion {
            // The rule of Swift Build, also for a part with two digits.
            number: format!("{:04}", next()? * 100 + next()? * 10 + next()?),
            build: value("ProductBuildVersion")?,
            version,
        })
    }
}

/// A prepared SDK has the `version.plist` of its Xcode under this name.
const XCODE_VERSION: &str = "Xcode-version.plist";

/// The file with the version of the Xcode that the SDK at `root` comes from.
fn xcode_version_file(root: &Path) -> Option<PathBuf> {
    let prepared = root.join(XCODE_VERSION);
    if prepared.is_file() {
        return Some(prepared);
    }
    // `<Xcode>/Contents/Developer/Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk`
    let root = fs::canonicalize(root).ok()?;
    let file = root.ancestors().nth(6)?.join("version.plist");
    file.is_file().then_some(file)
}

/// The file that makes a folder an SDK.
const SETTINGS: &str = "SDKSettings.json";

/// What `paron` reads of that file.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SdkSettings {
    display_name: String,
    version: String,
}

impl IosSdk {
    /// Read the SDK at `root`. The error names the path and says what is wrong with it.
    pub fn open(root: &Path) -> Result<IosSdk, String> {
        Self::open_if_there(root)?
            .ok_or_else(|| format!("{} is not an SDK: it has no {SETTINGS}", root.display()))
    }

    /// The same, with `None` when there is no SDK at `root`. One that cannot be read is an error.
    pub fn open_if_there(root: &Path) -> Result<Option<IosSdk>, String> {
        let file = root.join(SETTINGS);
        let failed = |error: &dyn Display| format!("{}: {error}", file.display());
        let text = match fs::read(&file) {
            Err(error) if matches!(error.kind(), NotFound | NotADirectory) => return Ok(None),
            read => read.map_err(|error| failed(&error))?,
        };
        let settings: SdkSettings =
            serde_json::from_slice(&text).map_err(|error| failed(&error))?;
        let name = settings.display_name;
        let simulator = root.to_string_lossy().contains("iPhoneSimulator")
            || name.to_ascii_lowercase().contains("simulator");
        Ok(Some(IosSdk {
            root: root.to_path_buf(),
            name,
            version: settings.version,
            simulator,
            xcode: xcode_version_file(root).and_then(|file| XcodeVersion::read(&file)),
        }))
    }

    /// Find the SDK for devices: the explicit path, then `$IPHONEOS_SDK`, then the one of Xcode, then
    /// the one that `paron sdk install` put in place.
    ///
    /// A path that the user names has to be an SDK: another one does not take its place.
    pub fn discover(explicit: Option<&Path>) -> Result<Option<IosSdk>, String> {
        Self::find(explicit, "IPHONEOS_SDK", "iPhoneOS")
    }

    /// Find the SDK for the simulator in the same way, with `$IPHONESIMULATOR_SDK`.
    pub fn discover_simulator(explicit: Option<&Path>) -> Result<Option<IosSdk>, String> {
        Self::find(explicit, "IPHONESIMULATOR_SDK", "iPhoneSimulator")
    }

    fn find(
        explicit: Option<&Path>,
        variable: &str,
        platform: &str,
    ) -> Result<Option<IosSdk>, String> {
        if let Some(root) = explicit {
            return Self::open(root).map(Some);
        }
        if let Some(root) = std::env::var_os(variable).filter(|it| !it.is_empty()) {
            let sdk = Self::open(Path::new(&root)).map(Some);
            return sdk.map_err(|error| format!("{variable}: {error}"));
        }
        let others = ["Xcode", "Xcode-beta"];
        let others = others.map(|app| format!("/Applications/{app}.app/Contents/Developer"));
        let of_xcode = developer_directory().into_iter().chain(others);
        let of_xcode = of_xcode.map(|developer| {
            format!("{developer}/Platforms/{platform}.platform/Developer/SDKs/{platform}.sdk")
                .into()
        });
        of_xcode
            .chain(installed_sdks().map(|folder| folder.join(format!("{platform}.sdk"))))
            .find_map(|path: PathBuf| Self::open_if_there(&path).transpose())
            .transpose()
    }
}

/// The Xcode developer directory, from `$DEVELOPER_DIR` or `xcode-select`. As with the tools of Apple,
/// the variable can also name the app.
pub fn developer_directory() -> Option<String> {
    if let Ok(dir) = std::env::var("DEVELOPER_DIR")
        && !dir.is_empty()
    {
        let of_app = format!("{dir}/Contents/Developer");
        return Some(if Path::new(&of_app).is_dir() {
            of_app
        } else {
            dir
        });
    }
    let output = std::process::Command::new("xcode-select")
        .arg("-p")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() { None } else { Some(text) }
}

/// Where `paron sdk install` puts the SDKs: `$XDG_DATA_HOME/paron/sdks`, or the same in
/// `~/.local/share`.
pub fn installed_sdks() -> Option<PathBuf> {
    let from = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    let data = from("XDG_DATA_HOME").map(PathBuf::from);
    data.or_else(|| from("HOME").map(|home| Path::new(&home).join(".local/share")))
        .map(|data| data.join("paron/sdks"))
}

/// The program of an extension that has only stickers, in the folder of its platform and in a
/// prepared SDK. Such an extension has no code, and a build copies this program into it.
pub const STICKER_PROGRAM: &str = "Library/Application Support/MessagesApplicationExtensionStub/\
                                   MessagesApplicationExtensionStub";

/// Copy `source` to `destination`, rewriting the architecture spellings in the
/// `.tbd` stub files so an available linker can read them.
///
/// Only the `targets:` lists change: a stub's symbol list is what the link
/// needs, and it is left exactly as Apple shipped it.
pub fn prepare_stubs(source: &Path, destination: &Path) -> io::Result<usize> {
    let mut rewritten = 0;
    copy_tree_with(source, destination, &mut |from, to| {
        if from.extension().is_none_or(|it| it != "tbd") {
            return fs::copy(from, to).map(|_| ());
        }
        let text = fs::read_to_string(from)?;
        let patched = rewrite_unknown_architectures(&text);
        if patched != text {
            rewritten += 1;
        }
        fs::write(to, patched)
    })?;
    copy_sticker_program(source, destination)?;
    if let Some(file) = xcode_version_file(source) {
        fs::write(destination.join(XCODE_VERSION), fs::read(file)?)?;
    }
    Ok(rewritten)
}

/// Put the program of an extension with stickers in the prepared SDK. Xcode has it in the folder of
/// the platform and not in the SDK.
fn copy_sticker_program(source: &Path, destination: &Path) -> io::Result<()> {
    let source = fs::canonicalize(source)?;
    let platform = source.ancestors().nth(3).unwrap_or(&source);
    let program = platform.join(STICKER_PROGRAM);
    if !program.is_file() {
        return Ok(());
    }
    let copy = destination.join(STICKER_PROGRAM);
    fs::create_dir_all(copy.parent().unwrap_or(destination))?;
    // It is there from the last time, and read-only.
    let _ = fs::remove_file(&copy);
    fs::copy(program, copy)?;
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
    /// The Swift version the SDK's interfaces were built with.
    pub expected_version: String,
}

impl SwiftToolchain {
    /// What the SDK says about its Swift modules.
    pub fn for_sdk(sdk: &IosSdk) -> Result<SwiftToolchain, String> {
        let modules = sdk.root.join("usr/lib/swift/Swift.swiftmodule");
        let failed = |path: &Path, error: io::Error| format!("{}: {error}", path.display());
        let files = match fs::read_dir(&modules) {
            Err(error) if error.kind() == NotFound => Vec::new(),
            files => files
                .and_then(Iterator::collect)
                .map_err(|error| failed(&modules, error))?,
        };
        let mut files = files.iter().map(fs::DirEntry::path);
        let interface = files
            .find(|file| file.extension().is_some_and(|it| it == "swiftinterface"))
            .ok_or_else(|| {
                format!(
                    "the SDK at {} has no Swift modules (usr/lib/swift); use a complete SDK from \
                     an Xcode installation",
                    sdk.root.display()
                )
            })?;
        let text = fs::read_to_string(&interface).map_err(|error| failed(&interface, error))?;
        let expected_version = version_from_interface(&text).ok_or_else(|| {
            format!(
                "{} does not say which version of Swift made it",
                interface.display()
            )
        })?;
        Ok(SwiftToolchain {
            expected_version,
            expected_tag: interface_swift_tag(&text),
        })
    }

    /// Whether a compiler of this version can read the SDK's Swift modules.
    ///
    /// Only the major and minor version count. A toolchain of the same version built by someone
    /// other than Apple reads these modules perfectly well — an open-source 6.4.2 builds against
    /// the 27.2 SDK — so a differing build tag is not a reason to refuse.
    pub fn is_for(&self, version: &str) -> bool {
        let expected = self.expected_version.split('.').take(2);
        version.split('.').take(2).eq(expected)
    }
}

/// The Swift version from a `.swiftinterface` header, e.g. `6.4.2` from
/// `// swift-compiler-version: Apple Swift version 6.4.2 effective-5.10 ...`.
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

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_sdk(dir: &Path) -> PathBuf {
        let root = dir.join("iPhoneOS.sdk");
        fs::create_dir_all(root.join("System/Library/Frameworks/UIKit.framework")).unwrap();
        fs::create_dir_all(root.join("usr/lib")).unwrap();
        fs::write(
            root.join("SDKSettings.json"),
            r#"{ "DisplayName" : "iOS 27.2", "Version" : "27.2" }"#,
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
        assert_eq!(sdk.xcode, None);
    }

    #[test]
    fn a_folder_without_an_sdk_is_not_the_same_as_a_damaged_sdk() {
        let dir = temp_dir("reject");
        let file = dir.join(SETTINGS);
        for root in [&dir, &dir.join("missing")] {
            assert_eq!(IosSdk::open_if_there(root), Ok(None));
            let error = IosSdk::open(root).unwrap_err();
            assert!(error.starts_with(root.to_str().unwrap()), "{error}");
            assert!(error.contains("is not an SDK"), "{error}");
        }
        for (text, reason) in [
            ("", "EOF while parsing"),
            (r#"{"DisplayName": "iOS 27.2", "Ver"#, "EOF while parsing"),
            (r#"{"DisplayName": "iOS 27.2"}"#, "missing field `Version`"),
            (r#"{"Version": "27.2"}"#, "missing field `DisplayName`"),
        ] {
            fs::write(&file, text).unwrap();
            let error = IosSdk::open_if_there(&dir).unwrap_err();
            assert!(error.starts_with(file.to_str().unwrap()), "{error}");
            assert!(error.contains(reason), "{error}");
        }
    }

    #[test]
    fn only_the_settings_of_the_sdk_itself_count() {
        let dir = temp_dir("nested");
        let settings = r#"{"DefaultProperties": {"DisplayName": "other", "Version": "1"},
                           "Version": "27.2", "DisplayName": "iOS \"27\" \u2013 beta"}"#;
        fs::write(dir.join(SETTINGS), settings).unwrap();
        let sdk = IosSdk::open(&dir).unwrap();
        assert_eq!(
            (&*sdk.name, &*sdk.version),
            ("iOS \"27\" \u{2013} beta", "27.2")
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

    #[cfg(unix)]
    #[test]
    fn preparing_stops_at_a_link_that_it_cannot_make() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_dir("links");
        let root = fake_sdk(&dir);
        let out = dir.join("prepared");
        let link = |sdk: &Path| sdk.join("usr/lib/libz.tbd");
        std::os::unix::fs::symlink("libz.1.tbd", link(&root)).unwrap();
        // A second preparation replaces the link, which names no file here.
        for _ in 0..2 {
            prepare_stubs(&root, &out).unwrap();
            assert_eq!(fs::read_link(link(&out)).unwrap(), Path::new("libz.1.tbd"));
        }

        fs::remove_file(link(&out)).unwrap();
        fs::create_dir(link(&out)).unwrap();
        let error = prepare_stubs(&root, &out).unwrap_err().to_string();
        assert!(error.contains(link(&out).to_str().unwrap()), "{error}");

        // Nothing is in the way, and the link itself cannot be made.
        fs::remove_dir(link(&out)).unwrap();
        let folder = out.join("usr/lib");
        let set_mode = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode));
        set_mode(0o555).unwrap();
        let is_root = fs::write(folder.join("file"), "").is_ok();
        let result = prepare_stubs(&root, &out);
        set_mode(0o755).unwrap();
        if is_root {
            eprintln!("skipping: root can write into each folder");
            return;
        }
        let error = result.unwrap_err().to_string();
        assert!(error.starts_with("cannot copy "), "{error}");
        assert!(error.contains(link(&out).to_str().unwrap()), "{error}");
    }

    #[test]
    fn an_sdk_says_which_swift_reads_its_modules() {
        let dir = temp_dir("swiftver");
        let sdk = IosSdk::open(&fake_sdk(&dir)).unwrap();
        let error = SwiftToolchain::for_sdk(&sdk).unwrap_err();
        assert!(error.contains("has no Swift modules"), "{error}");

        let modules = sdk.root.join("usr/lib/swift/Swift.swiftmodule");
        fs::create_dir_all(&modules).unwrap();
        fs::write(modules.join("arm64e-apple-ios.swiftdoc"), "").unwrap();
        let error = SwiftToolchain::for_sdk(&sdk).unwrap_err();
        assert!(error.contains("has no Swift modules"), "{error}");

        let file = modules.join("arm64e-apple-ios.swiftinterface");
        fs::write(&file, "// swift-interface-format-version: 1.0\n").unwrap();
        let error = SwiftToolchain::for_sdk(&sdk).unwrap_err();
        assert!(error.starts_with(file.to_str().unwrap()), "{error}");
        assert!(error.contains("does not say which version"), "{error}");

        let interface = concat!(
            "// swift-interface-format-version: 1.0\n",
            "// swift-compiler-version: Apple Swift version 6.4.2 effective-5.10 ",
            "(swiftlang-6.4.2.1.9 clang-2100.4.1.1)\n",
            "// swift-module-flags: -target arm64e-apple-ios27.2\n",
        );
        fs::write(&file, interface).unwrap();
        let expected = SwiftToolchain {
            expected_tag: Some("swiftlang-6.4.2.1.9".to_string()),
            expected_version: "6.4.2".to_string(),
        };
        assert_eq!(SwiftToolchain::for_sdk(&sdk), Ok(expected));
    }

    #[test]
    fn the_simulator_sdk_is_told_apart_from_the_device_one() {
        let dir = temp_dir("simulator");
        let root = dir.join("iPhoneSimulator.sdk");
        fs::create_dir_all(root.join("System/Library/Frameworks")).unwrap();
        fs::write(
            root.join("SDKSettings.json"),
            r#"{ "DisplayName" : "Simulator - iOS 27.2", "Version" : "27.2" }"#,
        )
        .unwrap();
        let sdk = IosSdk::open(&root).expect("opens");
        assert!(sdk.simulator);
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
    fn a_prepared_sdk_still_says_which_xcode_it_is_from() {
        let xcode = temp_dir("xcode_version").join("Xcode.app/Contents");
        let root = fake_sdk(&xcode.join("Developer/Platforms/iPhoneOS.platform/Developer/SDKs"));
        for (version, number) in [
            ("27.2", "2720"),
            ("27.2.1", "2721"),
            ("27.10", "2800"),
            ("9", "0900"),
        ] {
            let info = format!(
                "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict>\
                 <key>CFBundleShortVersionString</key><string>{version}</string>\
                 <key>ProductBuildVersion</key><string>27B52</string></dict></plist>"
            );
            fs::write(xcode.join("version.plist"), info).unwrap();
            let expected = Some(XcodeVersion {
                version: version.to_string(),
                number: number.to_string(),
                build: "27B52".to_string(),
            });
            assert_eq!(IosSdk::open(&root).unwrap().xcode, expected);
            // Also after a second time, as with `paron sdk pack` of a prepared one.
            let out = xcode.with_file_name("prepared");
            let again = xcode.with_file_name("again");
            prepare_stubs(&root, &out).unwrap();
            prepare_stubs(&out, &again).unwrap();
            assert_eq!(IosSdk::open(&again).unwrap().xcode, expected);
        }
    }

    #[test]
    fn only_the_program_for_stickers_comes_from_outside_the_sdk() {
        let developer = temp_dir("stickers");
        let root = fake_sdk(&developer.join("Platforms/iPhoneOS.platform/Developer/SDKs"));
        let swift = developer.join("Toolchains/XcodeDefault.xctoolchain/usr/lib/swift");
        fs::create_dir_all(swift.join("iphoneos")).unwrap();
        fs::write(swift.join("iphoneos/libswiftCompatibility56.a"), "").unwrap();
        let platform = developer.join("Platforms/iPhoneOS.platform");
        let program = platform.join(STICKER_PROGRAM);
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(program, "program").unwrap();

        let out = developer.join("prepared");
        prepare_stubs(&root, &out).unwrap();
        assert!(!out.join("usr/lib/swift/libswiftCompatibility56.a").exists());
        let program = fs::read_to_string(out.join(STICKER_PROGRAM));
        assert_eq!(program.unwrap(), "program");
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
    fn only_the_major_and_minor_version_have_to_match() {
        let is_for = |expected: &str, version: &str| {
            let sdk = SwiftToolchain {
                expected_tag: None,
                expected_version: expected.to_string(),
            };
            sdk.is_for(version)
        };
        for version in ["6.4", "6.4.0", "6.4.2", "6.4.4"] {
            assert!(is_for("6.4.2", version), "{version}");
        }
        for version in ["6.2.4", "6.40", "5.4.2", "6.4-dev", "6", ""] {
            assert!(!is_for("6.4.2", version), "{version}");
        }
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
