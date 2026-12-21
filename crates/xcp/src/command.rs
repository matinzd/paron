//! Compile-command generation.
//!
//! Turns resolved build settings plus source files into compiler invocations
//! and a standard `compile_commands.json`. The toolchain is represented as
//! argv *prefixes* (so we can run `["xcrun", "swiftc"]` or a plain `["swiftc"]`),
//! which keeps the module platform-agnostic.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::pbxproj::{ResolvedSettings, SettingValue, SourceFile};

/// How to invoke the toolchain. Each field is an argv prefix, so the first
/// element is the program and any following elements are wrapper arguments
/// (e.g. `["xcrun", "swiftc"]`).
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

/// The codegen target: an LLVM triple,(optionally) an SDK path, and which
/// Objective-C runtime to compile against.
#[derive(Debug, Clone)]
pub struct BuildTarget {
    /// LLVM target triple, e.g. `arm64-apple-ios17.0`.
    pub triple: String,
    /// SDK path passed via `-sdk` (Apple) / `-isysroot`. `None` on Linux.
    pub sdk_path: Option<PathBuf>,
    /// Which Objective-C runtime to target when there is no Apple SDK:
    /// `apple` (the ABI iOS and Swift use), or the older GNUstep ABI, which the
    /// command line no longer offers. Ignored when an SDK is given.
    pub objc_runtime: ObjcRuntime,
}

/// The Objective-C runtime ABI to compile against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ObjcRuntime {
    /// The Apple/NeXT ABI: `objc_classlist`, `objc_msgSend`. Matches iOS and
    /// what Swift emits.
    #[default]
    Apple,
    /// The GNUstep ABI: module registration plus `objc_msg_lookup_sender`.
    Gnustep,
}

impl ObjcRuntime {
    /// The `-fobjc-runtime=` value for this ABI.
    pub fn clang_flag(self) -> &'static str {
        match self {
            ObjcRuntime::Apple => "macosx",
            ObjcRuntime::Gnustep => "gnustep",
        }
    }

    /// Parse a user-supplied name. Only the Apple ABI is implemented: the
    /// project's earlier GNUstep-ABI runtime has been removed.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "apple" | "macosx" => Some(ObjcRuntime::Apple),
            _ => None,
        }
    }
}

/// The programming language of a source file, derived from its extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Swift,
    ObjC,
    C,
    /// A header or unknown file: no compile command is emitted.
    None,
}

/// Source kinds that need a compiler this tool does not have, and what compiling
/// them would produce.
///
/// These are not skipped silently: an unbuilt `.metal` is an app that cannot load
/// its shaders, and an unbuilt data model is one that fails on its first fetch.
pub fn uncompiled_source_kind(path: &Path) -> Option<&'static str> {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    match extension {
        "metal" => Some("the Metal compiler, which produces default.metallib"),
        "xcdatamodeld" | "xcdatamodel" => Some("`momc`, which produces a .momd"),
        "mlmodel" | "mlpackage" => Some("`coremlc`, which produces a .mlmodelc"),
        "intentdefinition" => Some("`ibtool`, which produces a .intentdefinitionc"),
        _ if name.ends_with(".xcdatamodeld") => Some("`momc`, which produces a .momd"),
        _ => None,
    }
}

/// The sources a target lists that nothing here can compile.
pub fn uncompiled_sources(sources: &[crate::pbxproj::SourceFile]) -> Vec<(String, &'static str)> {
    sources
        .iter()
        .filter_map(|source| {
            uncompiled_source_kind(&source.path)
                .map(|what| (source.path.display().to_string(), what))
        })
        .collect()
}

pub fn language_of(path: &Path) -> Lang {
    match path.extension().and_then(|s| s.to_str()) {
        Some("swift") => Lang::Swift,
        Some("m") | Some("mm") | Some("M") | Some("MM") => Lang::ObjC,
        Some("c") => Lang::C,
        _ => Lang::None,
    }
}

/// One entry of `compile_commands.json`.
#[derive(Debug, Clone, Serialize)]
pub struct CompileEntry {
    /// The working directory the command is meant to run in.
    pub directory: String,
    /// Absolute path to the source file.
    pub file: String,
    /// The full argument vector (JSON array form, no shell quoting needed).
    pub arguments: Vec<String>,
    /// The object file the command writes.
    pub output: String,
}

/// Build the compile arguments for a single source file.
///
/// `obj_path` is where the emitted object file should be written.
pub fn compile_arguments(
    source: &SourceFile,
    settings: &ResolvedSettings,
    target: &BuildTarget,
    toolchain: &Toolchain,
    obj_path: &Path,
    base_dir: &Path,
) -> Option<Vec<String>> {
    let lang = language_of(&source.path);
    let argv: Vec<String> = match lang {
        Lang::Swift => swift_arguments(source, settings, target, toolchain, obj_path, base_dir)?,
        Lang::ObjC | Lang::C => clang_arguments(
            source, settings, target, toolchain, obj_path, lang, base_dir,
        )?,
        Lang::None => return None,
    };
    Some(argv)
}

/// Expand `HEADER_SEARCH_PATHS` into `-I` arguments.
///
/// Values may be a single string or a list; `$(SRCROOT)` (and `${SRCROOT}`) is
/// replaced with `base_dir`, the directory containing the project, so fixtures
/// can point at in-repo headers without hardcoding absolute paths.
fn header_search_args(settings: &ResolvedSettings, base_dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    // Header search paths are `-I`; framework search paths are `-F`, which is
    // also how a compiler finds a framework's headers (`XCTest/XCTest.h` lives in
    // the platform's developer frameworks, not in the SDK).
    for (setting, flag) in [
        ("HEADER_SEARCH_PATHS", "-I"),
        ("FRAMEWORK_SEARCH_PATHS", "-F"),
    ] {
        let raw: Vec<String> = match settings.settings.get(setting) {
            Some(SettingValue::Str(s)) => s.split_whitespace().map(|p| p.to_string()).collect(),
            Some(SettingValue::List(v)) => v.clone(),
            None => continue,
        };
        let root = base_dir.to_string_lossy().into_owned();
        for entry in raw {
            let entry = entry.trim();
            if entry.is_empty() {
                continue;
            }
            let path = entry
                .replace("$(SRCROOT)", &root)
                .replace("${SRCROOT}", &root);
            out.push(flag.to_string());
            out.push(path);
        }
    }
    out
}

fn swift_arguments(
    source: &SourceFile,
    settings: &ResolvedSettings,
    target: &BuildTarget,
    toolchain: &Toolchain,
    obj_path: &Path,
    base_dir: &Path,
) -> Option<Vec<String>> {
    let mut argv = toolchain.swiftc.clone();
    argv.push("-target".to_string());
    argv.push(target.triple.clone());
    if let Some(sdk) = &target.sdk_path {
        argv.push("-sdk".to_string());
        argv.push(sdk.to_string_lossy().into_owned());
        // The SDK's Swift modules are the ones its interfaces describe; point
        // the compiler at them rather than at the host's standard library.
        if let Some(ios_sdk) = crate::ios::IosSdk::open(sdk) {
            if let Some(swift) = crate::ios::SwiftToolchain::for_sdk(&ios_sdk) {
                let swiftc = std::path::Path::new(&toolchain.swiftc[0]);
                argv.extend(swift.arguments(swiftc));
            }
        }
    }
    // The module name is not cosmetic: a class's Objective-C name is
    // `<module>.<Class>`, and a Swift app's `Info.plist` names its delegate as
    // `$(PRODUCT_MODULE_NAME).AppDelegate`. Left to itself the compiler names the
    // module after the file, so the class the plist asks for does not exist and
    // UIKit aborts in `UIApplicationMain`.
    argv.push("-module-name".to_string());
    argv.push(module_name(settings));

    // `main.swift` is the conventional script-mode entry point (top-level code
    // allowed). Other files are parsed as a library, which is what `@main`
    // types require.
    argv.extend(header_search_args(settings, base_dir));
    let is_main_file = source.path.file_name().and_then(|n| n.to_str()) == Some("main.swift");
    if !is_main_file {
        argv.push("-parse-as-library".to_string());
    }

    // Optimization level.
    if let Some(SettingValue::Str(level)) = settings.settings.get("SWIFT_OPTIMIZATION_LEVEL") {
        if level == "-Onone" || level.starts_with("-O") {
            argv.push(level.clone());
        }
    }

    // Project-supplied Swift flags (e.g. -Xfrontend -enable-objc-interop).
    argv.extend(flag_list(settings, "OTHER_SWIFT_FLAGS", base_dir));

    // Active compilation conditions become -D flags.
    if let Some(conds) = settings.settings.get("SWIFT_ACTIVE_COMPILATION_CONDITIONS") {
        let parts: Vec<String> = match conds {
            SettingValue::Str(s) => s.split_whitespace().map(|p| p.to_string()).collect(),
            SettingValue::List(l) => l.clone(),
        };
        for p in parts {
            argv.push("-D".to_string());
            argv.push(p);
        }
    }

    argv.push("-c".to_string());
    argv.push("-o".to_string());
    argv.push(obj_path.to_string_lossy().into_owned());
    argv.push(source.path.to_string_lossy().into_owned());
    Some(argv)
}

/// `PRODUCT_MODULE_NAME`, or what Xcode would derive from `PRODUCT_NAME`.
fn module_name(settings: &ResolvedSettings) -> String {
    let string_of = |key: &str| match settings.settings.get(key) {
        Some(SettingValue::Str(text)) => Some(text.clone()),
        Some(SettingValue::List(items)) => items.first().cloned(),
        None => None,
    };
    if let Some(name) = string_of("PRODUCT_MODULE_NAME") {
        return name;
    }
    let product = string_of("PRODUCT_NAME")
        .or_else(|| string_of("TARGET_NAME"))
        .unwrap_or_else(|| "App".to_string());
    crate::package::product_module_name(&product)
}

fn clang_arguments(
    source: &SourceFile,
    settings: &ResolvedSettings,
    target: &BuildTarget,
    toolchain: &Toolchain,
    obj_path: &Path,
    lang: Lang,
    base_dir: &Path,
) -> Option<Vec<String>> {
    let mut argv = toolchain.clang.clone();
    argv.push("-target".to_string());
    argv.push(target.triple.clone());
    if let Some(sdk) = &target.sdk_path {
        if is_ios_triple(&target.triple) {
            // Compile against Apple's SDK, as any iOS build does.
            argv.push("-isysroot".to_string());
            argv.push(sdk.to_string_lossy().into_owned());
            argv.push(format!(
                "-F{}",
                sdk.join("System/Library/Frameworks").to_string_lossy()
            ));
            argv.push(format!(
                "-mios-version-min={}",
                deployment_target(settings, &target.triple)
            ));
        } else {
            argv.push("-sdk".to_string());
            argv.push(sdk.to_string_lossy().into_owned());
        }
    }
    // Host builds (no SDK) use the host's Objective-C runtime; blocks are part
    // of the language, so they are always enabled.
    if lang == Lang::ObjC && target.sdk_path.is_none() {
        argv.push(format!(
            "-fobjc-runtime={}",
            target.objc_runtime.clang_flag()
        ));
        argv.push("-fblocks".to_string());
    }
    argv.extend(header_search_args(settings, base_dir));
    if setting_eq(settings, "CLANG_ENABLE_OBJC_ARC", "YES") {
        argv.push("-fobjc-arc".to_string());
    }
    if setting_eq(settings, "CLANG_ENABLE_MODULES", "YES") {
        argv.push("-fmodules".to_string());
    }
    // Project-supplied compiler flags.
    argv.extend(flag_list(settings, "OTHER_CFLAGS", base_dir));
    argv.push("-c".to_string());
    argv.push("-o".to_string());
    argv.push(obj_path.to_string_lossy().into_owned());
    argv.push(source.path.to_string_lossy().into_owned());
    Some(argv)
}

/// Build the link command that combines object files into a final executable.
///
/// For Swift targets we use the Swift compiler as the link driver, which
/// pulls in the Swift runtime libraries automatically. (A raw `ld`/`lld`
/// link path for non-Swift targets is a future refinement.)
/// Build the link arguments.
///
/// `use_clang` selects the driver: a target containing Swift must link with
/// `swiftc` (it pulls in the Swift runtime), while a pure C/Objective-C target
/// links with `clang`. `extra` carries additional flags such as `-L` paths and
/// `-l` libraries, appended after the objects.
#[expect(
    clippy::too_many_arguments,
    reason = "a link line is assembled from the settings, the target and the objects"
)]
pub fn link_arguments(
    settings: &ResolvedSettings,
    target: &BuildTarget,
    toolchain: &Toolchain,
    objects: &[PathBuf],
    exe_path: &Path,
    base_dir: &Path,
    use_clang: bool,
    extra: &[String],
) -> Vec<String> {
    link_arguments_for(
        settings, target, toolchain, objects, exe_path, base_dir, use_clang, extra, false,
    )
}

/// Link, knowing whether the product is a bundle (a test bundle) rather than an
/// executable: a bundle has no entry point, and the symbols its host provides are
/// resolved when it is loaded.
#[expect(
    clippy::too_many_arguments,
    reason = "a link line is assembled from the settings, the target and the objects"
)]
pub fn link_arguments_for(
    settings: &ResolvedSettings,
    target: &BuildTarget,
    toolchain: &Toolchain,
    objects: &[PathBuf],
    exe_path: &Path,
    base_dir: &Path,
    use_clang: bool,
    extra: &[String],
    is_bundle: bool,
) -> Vec<String> {
    let mut argv = if use_clang {
        toolchain.clang.clone()
    } else {
        toolchain.swiftc.clone()
    };
    argv.push("-target".to_string());
    argv.push(target.triple.clone());
    if let Some(sdk) = &target.sdk_path {
        if is_ios_triple(&target.triple) && !use_clang {
            // swiftc drives the link for targets with Swift sources. It takes
            // `-sdk` rather than clang's `-isysroot`, and reaches the linker
            // through `-use-ld` instead of `-B`.
            argv.push("-sdk".to_string());
            argv.push(sdk.to_string_lossy().into_owned());
            argv.push(format!(
                "-F{}",
                sdk.join("System/Library/Frameworks").to_string_lossy()
            ));
            argv.push(format!("-L{}", sdk.join("usr/lib").to_string_lossy()));
            if let Some(linker) = crate::ios::find_macho_linker() {
                argv.push(format!(
                    "-use-ld={}",
                    linker.join("ld64.lld").to_string_lossy()
                ));
            }
            let deployment = deployment_target(settings, &target.triple);
            let sdk_version = sdk_version(&target.triple);
            for arg in [
                "-platform_version",
                platform_name(&target.triple),
                &deployment,
                &sdk_version,
            ] {
                argv.push("-Xlinker".to_string());
                argv.push(arg.to_string());
            }
            // The linker writes the initial code directory; xcp replaces it with
            // one that also seals Info.plist and CodeResources (xcp::sign).
            argv.push("-Xlinker".to_string());
            argv.push("-adhoc_codesign".to_string());
        } else if is_ios_triple(&target.triple) {
            // A device build: link against the SDK's stubs with a Mach-O linker.
            argv.push("-isysroot".to_string());
            argv.push(sdk.to_string_lossy().into_owned());
            argv.push(format!(
                "-F{}",
                sdk.join("System/Library/Frameworks").to_string_lossy()
            ));
            argv.push(format!("-L{}", sdk.join("usr/lib").to_string_lossy()));
            // Only when a Mach-O linker has to be pointed at: on macOS the
            // compiler's own linker is the right one.
            if let Some(linker) = crate::ios::find_macho_linker() {
                argv.push(format!("-B{}", linker.to_string_lossy()));
                argv.push("-fuse-ld=lld".to_string());
            }
            // The linker writes the initial code directory; xcp replaces it with
            // one that also seals Info.plist and CodeResources (xcp::sign).
            argv.push("-Wl,-adhoc_codesign".to_string());
            // -platform_version takes exactly platform, minimum version and SDK
            // version.
            argv.push(format!(
                "-Wl,-platform_version,{},{},{}",
                platform_name(&target.triple),
                deployment_target(settings, &target.triple),
                sdk_version(&target.triple),
            ));
        } else {
            argv.push("-sdk".to_string());
            argv.push(sdk.to_string_lossy().into_owned());
        }
    }
    if is_bundle {
        // A test bundle is loaded into a host process: no entry point, and the
        // host's symbols are looked up at load time.
        argv.push("-bundle".to_string());
        argv.push("-undefined".to_string());
        argv.push("dynamic_lookup".to_string());
    }
    // Framework search paths apply to the link as well as the compile.
    argv.extend(header_search_args(settings, base_dir));
    argv.push("-o".to_string());
    argv.push(exe_path.to_string_lossy().into_owned());
    for obj in objects {
        argv.push(obj.to_string_lossy().into_owned());
    }
    // The project's own linker flags (xcodebuild's OTHER_LDFLAGS), then any
    // extra flags supplied on the command line.
    argv.extend(linker_flags(settings, base_dir));
    argv.extend(extra.iter().cloned());
    // swiftc is the linker driver for targets with Swift sources, and it wants
    // `-Xlinker <arg>` rather than clang's `-Wl,<arg>`; projects write the
    // latter, so translate.
    if !use_clang {
        argv = argv.iter().flat_map(|arg| expand_wl(arg)).collect();
    }
    argv
}

/// Whether `triple` names an iOS target (`arm64-apple-ios17.0`).
pub(crate) fn is_ios_triple(triple: &str) -> bool {
    triple.contains("-apple-ios")
}

/// Whether `triple` names the simulator (`arm64-apple-ios17.0-simulator`).
pub(crate) fn is_simulator_triple(triple: &str) -> bool {
    triple.contains("-apple-ios") && triple.contains("-simulator")
}

/// The platform a Mach-O linker wants for `triple`.
fn platform_name(triple: &str) -> &'static str {
    if is_simulator_triple(triple) {
        "ios-simulator"
    } else {
        "ios"
    }
}

/// The deployment target: the project's `IPHONEOS_DEPLOYMENT_TARGET` when it has
/// one, else the version in the triple.
fn deployment_target(settings: &ResolvedSettings, triple: &str) -> String {
    if let Some(SettingValue::Str(value)) = settings.settings.get("IPHONEOS_DEPLOYMENT_TARGET") {
        if !value.trim().is_empty() {
            return value.trim().to_string();
        }
    }
    sdk_version(triple)
}

/// The version in an iOS triple: `17.0` for both `arm64-apple-ios17.0` and
/// `arm64-apple-ios17.0-simulator`.
fn sdk_version(triple: &str) -> String {
    let Some(after) = triple.split("-ios").nth(1) else {
        return "17.0".to_string();
    };
    after
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect()
}

/// Expand a clang-style `-Wl,a,b` into `-Xlinker a -Xlinker b` arguments.
fn expand_wl(arg: &str) -> Vec<String> {
    let Some(rest) = arg.strip_prefix("-Wl,") else {
        return vec![arg.to_string()];
    };
    let mut out = Vec::new();
    for part in rest.split(',') {
        if part.is_empty() {
            continue;
        }
        out.push("-Xlinker".to_string());
        out.push(part.to_string());
    }
    out
}

/// Expand a flag-list setting (a list, or a space-separated string), with
/// `$(SRCROOT)` replaced by `base_dir`.
///
/// Used for `OTHER_SWIFT_FLAGS` and `OTHER_CFLAGS`, which projects use to pass
/// flags the build-system model does not know about.
fn flag_list(settings: &ResolvedSettings, key: &str, base_dir: &Path) -> Vec<String> {
    let raw: Vec<String> = match settings.settings.get(key) {
        Some(SettingValue::Str(s)) => s.split_whitespace().map(|p| p.to_string()).collect(),
        Some(SettingValue::List(v)) => v.clone(),
        None => return Vec::new(),
    };
    let root = base_dir.to_string_lossy().into_owned();
    let mut out = Vec::new();
    for flag in raw {
        let flag = flag.trim();
        if flag.is_empty() {
            continue;
        }
        out.push(
            flag.replace("$(SRCROOT)", &root)
                .replace("${SRCROOT}", &root),
        );
    }
    out
}

/// Expand `OTHER_LDFLAGS` into linker arguments, in order.
///
/// The setting is a list (or space-separated string) of flags, so library
/// order is preserved — which matters when `-Wl,--whole-archive` has to wrap
/// specific libraries. `$(SRCROOT)` expands to the project directory.
fn linker_flags(settings: &ResolvedSettings, base_dir: &Path) -> Vec<String> {
    let raw: Vec<String> = match settings.settings.get("OTHER_LDFLAGS") {
        Some(SettingValue::Str(s)) => s.split_whitespace().map(|p| p.to_string()).collect(),
        Some(SettingValue::List(v)) => v.clone(),
        None => return Vec::new(),
    };
    let root = base_dir.to_string_lossy().into_owned();
    let mut out = Vec::new();
    for flag in raw {
        let flag = flag.trim();
        if flag.is_empty() {
            continue;
        }
        out.push(
            flag.replace("$(SRCROOT)", &root)
                .replace("${SRCROOT}", &root),
        );
    }
    out
}

fn setting_eq(settings: &ResolvedSettings, key: &str, expected: &str) -> bool {
    matches!(settings.settings.get(key), Some(SettingValue::Str(s)) if s == expected)
}

/// Build a full `compile_commands.json` entry list for a target: the commands the
/// executor runs.
///
/// `include_dirs` are the modules of the Swift packages the build made first.
/// `base_dir` is the directory containing the `.xcodeproj` (the working
/// directory for commands); `build_dir` is where object files are written.
#[expect(
    clippy::too_many_arguments,
    reason = "an entry is assembled from the project, its settings and the toolchain"
)]
pub fn build_compile_db(
    project: &crate::pbxproj::PbxProject,
    base_dir: &Path,
    build_dir: &Path,
    target_name: &str,
    settings: &ResolvedSettings,
    target: &BuildTarget,
    toolchain: &Toolchain,
    include_dirs: &[PathBuf],
) -> Vec<CompileEntry> {
    let sources = project.resolve_sources(base_dir, target_name);
    let mut entries = Vec::with_capacity(sources.len());
    let target_dir = build_dir.join(target_name);
    for source in &sources {
        let obj_path = target_dir.join(format!(
            "{}.o",
            source
                .path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("out")
        ));
        if let Some(mut arguments) =
            compile_arguments(source, settings, target, toolchain, &obj_path, base_dir)
        {
            arguments.extend(
                include_dirs
                    .iter()
                    .map(|dir| format!("-I{}", dir.display())),
            );
            entries.push(CompileEntry {
                directory: base_dir.to_string_lossy().into_owned(),
                file: source.path.to_string_lossy().into_owned(),
                arguments,
                output: obj_path.to_string_lossy().into_owned(),
            });
        }
    }
    entries
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn settings() -> ResolvedSettings {
        ResolvedSettings {
            target: "App".to_string(),
            configuration: "Debug".to_string(),
            settings: BTreeMap::new(),
        }
    }

    fn source(path: &str) -> SourceFile {
        SourceFile {
            path: PathBuf::from(path),
            file_type: None,
        }
    }

    fn linux_target_with(runtime: ObjcRuntime) -> BuildTarget {
        BuildTarget {
            triple: "aarch64-unknown-linux-gnu".to_string(),
            sdk_path: None,
            objc_runtime: runtime,
        }
    }

    fn apple_target() -> BuildTarget {
        BuildTarget {
            triple: "arm64-apple-ios17.0".to_string(),
            sdk_path: Some(PathBuf::from("/SDKs/iPhoneOS.sdk")),
            objc_runtime: ObjcRuntime::Apple,
        }
    }

    #[test]
    fn default_objc_runtime_is_the_apple_abi() {
        // The default matters: it decides which runtime an app links against.
        assert_eq!(ObjcRuntime::default(), ObjcRuntime::Apple);
        let argv = compile_arguments(
            &source("/p/main.m"),
            &settings(),
            &linux_target_with(ObjcRuntime::default()),
            &Toolchain::default(),
            Path::new("/b/main.o"),
            Path::new("/proj"),
        )
        .expect("objc gets a compile command");
        assert!(
            argv.iter().any(|a| a == "-fobjc-runtime=macosx"),
            "expected the Apple runtime in {argv:?}"
        );
    }

    #[test]
    fn gnustep_runtime_can_still_be_selected() {
        let argv = compile_arguments(
            &source("/p/main.m"),
            &settings(),
            &linux_target_with(ObjcRuntime::Gnustep),
            &Toolchain::default(),
            Path::new("/b/main.o"),
            Path::new("/proj"),
        )
        .expect("objc gets a compile command");
        assert!(
            argv.iter().any(|a| a == "-fobjc-runtime=gnustep"),
            "expected -fobjc-runtime=gnustep in {argv:?}"
        );
    }

    #[test]
    fn objc_with_an_apple_sdk_uses_the_platform_runtime() {
        let argv = compile_arguments(
            &source("/p/main.m"),
            &settings(),
            &apple_target(),
            &Toolchain::default(),
            Path::new("/b/main.o"),
            Path::new("/proj"),
        )
        .expect("objc gets a compile command");
        assert!(
            !argv.iter().any(|a| a == "-fobjc-runtime=gnustep"),
            "SDK builds should not force the GNUstep runtime: {argv:?}"
        );
    }

    #[test]
    fn c_does_not_force_the_objc_runtime() {
        let argv = compile_arguments(
            &source("/p/main.c"),
            &settings(),
            &linux_target_with(ObjcRuntime::Apple),
            &Toolchain::default(),
            Path::new("/b/main.o"),
            Path::new("/proj"),
        )
        .expect("c gets a compile command");
        assert!(!argv.iter().any(|a| a == "-fobjc-runtime=gnustep"));
    }

    #[test]
    fn link_picks_the_driver_and_appends_extra_flags() {
        let toolchain = Toolchain::default();
        let objects = vec![PathBuf::from("/b/main.o")];

        // Pure C/ObjC: clang drives the link.
        let clang_argv = link_arguments(
            &settings(),
            &linux_target_with(ObjcRuntime::Apple),
            &toolchain,
            &objects,
            Path::new("/b/app"),
            Path::new("/proj"),
            true,
            &["-lobjc".to_string(), "-Wl,--whole-archive".to_string()],
        );
        assert_eq!(clang_argv[0], "clang");
        // Extra flags come after the objects so library order is preserved.
        let obj_pos = clang_argv.iter().position(|a| a == "/b/main.o").unwrap();
        let lib_pos = clang_argv.iter().position(|a| a == "-lobjc").unwrap();
        assert!(lib_pos > obj_pos, "extra flags must follow objects");

        // A Swift target links through swiftc.
        let swift_argv = link_arguments(
            &settings(),
            &linux_target_with(ObjcRuntime::Apple),
            &toolchain,
            &objects,
            Path::new("/b/app"),
            Path::new("/proj"),
            false,
            &[],
        );
        assert_eq!(swift_argv[0], "swiftc");
    }

    #[test]
    fn clang_style_linker_flags_are_translated_for_swiftc() {
        // swiftc wants -Xlinker <arg>; projects write -Wl,<arg>.
        let toolchain = Toolchain::default();
        let objects = vec![PathBuf::from("/b/main.o")];
        let extra = vec!["-Wl,--whole-archive".to_string(), "-lfoo".to_string()];

        let swift = link_arguments(
            &settings(),
            &linux_target_with(ObjcRuntime::Apple),
            &toolchain,
            &objects,
            Path::new("/b/app"),
            Path::new("/proj"),
            false,
            &extra,
        );
        assert!(
            swift
                .windows(2)
                .any(|w| w[0] == "-Xlinker" && w[1] == "--whole-archive"),
            "expected -Xlinker --whole-archive in {swift:?}"
        );
        assert!(!swift.iter().any(|a| a.starts_with("-Wl,")));

        // clang takes -Wl, directly.
        let clang_argv = link_arguments(
            &settings(),
            &linux_target_with(ObjcRuntime::Apple),
            &toolchain,
            &objects,
            Path::new("/b/app"),
            Path::new("/proj"),
            true,
            &extra,
        );
        assert!(clang_argv.iter().any(|a| a == "-Wl,--whole-archive"));
    }

    #[test]
    fn a_simulator_triple_links_for_the_simulator_platform() {
        let settings = ResolvedSettings {
            target: "App".to_string(),
            configuration: "Debug".to_string(),
            settings: BTreeMap::new(),
        };
        let target = BuildTarget {
            triple: "arm64-apple-ios17.0-simulator".to_string(),
            sdk_path: Some(PathBuf::from("/SDKs/iPhoneSimulator.sdk")),
            objc_runtime: ObjcRuntime::Apple,
        };
        let argv = link_arguments(
            &settings,
            &target,
            &Toolchain::default(),
            &[PathBuf::from("main.o")],
            Path::new("App"),
            Path::new("/proj"),
            true,
            &[],
        );
        assert!(
            argv.iter()
                .any(|a| a.contains("-platform_version,ios-simulator,17.0,17.0"))
        );
        assert!(argv.iter().any(|a| a.contains("iPhoneSimulator.sdk")));
    }

    #[test]
    fn other_flags_are_passed_to_the_right_compiler() {
        let mut s = settings();
        s.settings.insert(
            "OTHER_SWIFT_FLAGS".to_string(),
            SettingValue::List(vec![
                "-Xfrontend".to_string(),
                "-enable-objc-interop".to_string(),
            ]),
        );
        s.settings.insert(
            "OTHER_CFLAGS".to_string(),
            SettingValue::Str("-fvisibility=hidden".to_string()),
        );

        let swift = compile_arguments(
            &source("/p/App.swift"),
            &s,
            &linux_target_with(ObjcRuntime::Apple),
            &Toolchain::default(),
            Path::new("/b/App.o"),
            Path::new("/proj"),
        )
        .expect("swift gets a compile command");
        assert!(swift.iter().any(|a| a == "-Xfrontend"), "got {swift:?}");
        assert!(
            swift.iter().any(|a| a == "-enable-objc-interop"),
            "got {swift:?}"
        );
        assert!(!swift.iter().any(|a| a == "-fvisibility=hidden"));

        let c = compile_arguments(
            &source("/p/main.c"),
            &s,
            &linux_target_with(ObjcRuntime::Apple),
            &Toolchain::default(),
            Path::new("/b/main.o"),
            Path::new("/proj"),
        )
        .expect("c gets a compile command");
        assert!(c.iter().any(|a| a == "-fvisibility=hidden"), "got {c:?}");
        assert!(!c.iter().any(|a| a == "-enable-objc-interop"));
    }

    #[test]
    fn header_search_paths_expand_srcroot() {
        let mut s = settings();
        s.settings.insert(
            "HEADER_SEARCH_PATHS".to_string(),
            SettingValue::List(vec![
                "$(SRCROOT)/include".to_string(),
                "/abs/inc".to_string(),
            ]),
        );
        let argv = compile_arguments(
            &source("/p/main.m"),
            &s,
            &linux_target_with(ObjcRuntime::Apple),
            &Toolchain::default(),
            Path::new("/b/main.o"),
            Path::new("/proj"),
        )
        .expect("objc gets a compile command");
        let joined = argv.join(" ");
        assert!(joined.contains("-I /proj/include"), "got {joined}");
        assert!(joined.contains("-I /abs/inc"), "got {joined}");
    }
}

#[cfg(test)]
mod uncompiled_tests {
    use super::*;

    fn source(path: &str) -> crate::pbxproj::SourceFile {
        crate::pbxproj::SourceFile {
            path: PathBuf::from(path),
            file_type: None,
        }
    }

    #[test]
    fn source_kinds_nothing_compiles_are_named() {
        assert!(uncompiled_source_kind(Path::new("Shaders/Blur.metal")).is_some());
        assert!(uncompiled_source_kind(Path::new("Model.xcdatamodeld")).is_some());
        assert!(uncompiled_source_kind(Path::new("Classifier.mlmodel")).is_some());
        assert!(uncompiled_source_kind(Path::new("Intents.intentdefinition")).is_some());
        // What this tool does compile, and what it never compiled anyway, are not
        // offenders: a header in the Sources phase is normal.
        assert!(uncompiled_source_kind(Path::new("main.m")).is_none());
        assert!(uncompiled_source_kind(Path::new("App.swift")).is_none());
        assert!(uncompiled_source_kind(Path::new("Header.h")).is_none());
        assert!(uncompiled_source_kind(Path::new("README.md")).is_none());
    }

    #[test]
    fn a_target_that_needs_a_missing_compiler_is_reported_with_its_files() {
        let sources = [
            source("Sources/App.swift"),
            source("Sources/Blur.metal"),
            source("Resources/Model.xcdatamodeld"),
        ];
        let offenders = uncompiled_sources(&sources);
        assert_eq!(offenders.len(), 2, "got {offenders:?}");
        assert!(offenders[0].0.ends_with("Blur.metal"));
        assert!(offenders[1].0.ends_with("Model.xcdatamodeld"));
    }

    #[test]
    fn an_ordinary_target_has_no_offenders() {
        let sources = [source("main.m"), source("Helper.c"), source("View.mm")];
        assert!(uncompiled_sources(&sources).is_empty());
    }
}
