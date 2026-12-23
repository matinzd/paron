//! Compile-command generation.
//!
//! Turns resolved build settings plus source files into compiler invocations
//! and a standard `compile_commands.json`. The toolchain is represented as
//! argv *prefixes* (so we can run `["xcrun", "swiftc"]` or a plain `["swiftc"]`),
//! which keeps the module platform-agnostic.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::filetype::{self, Lang, Rule};
use crate::flags::{self, Tool};
use crate::ios::IosSdk;
use crate::pbxproj::SourceFile;
use crate::settings::{ResolvedSettings, matches_pattern, split_words};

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

/// More arguments for the compilers of a target: where they find what the build made
/// before it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtraArguments {
    pub swift: Vec<String>,
    /// For the languages of C.
    pub clang: Vec<String>,
}

/// The sources of a target that need a tool that `xcp` does not have, and that tool.
///
/// These are not skipped silently: an unbuilt `.metal` is an app that cannot load
/// its shaders, and an unbuilt data model is one that fails on its first fetch.
pub fn uncompiled_sources(sources: &[SourceFile]) -> Vec<(String, &'static str)> {
    sources
        .iter()
        .filter_map(|source| match filetype::rule(&source.file_type) {
            Rule::Missing(tool) => Some((source.path.display().to_string(), tool)),
            _ => None,
        })
        .collect()
}

/// A warning for each file between the sources that no tool takes, also not in Xcode.
/// `target` is the name of the target.
pub fn sources_without_a_rule(sources: &[SourceFile], target: &str) -> Vec<String> {
    sources
        .iter()
        .filter(|source| {
            matches!(
                filetype::rule(&source.file_type),
                Rule::Copy | Rule::Link | Rule::Unknown
            )
        })
        .map(|source| {
            format!(
                "no rule to process file '{}' of type '{}' (in target '{target}')",
                source.path.display(),
                source.file_type
            )
        })
        .collect()
}

/// Whether a Swift file imports `AppIntents`. Xcode then writes a description of the
/// intents into the app, which the system reads.
pub fn uses_app_intents<'a>(sources: impl IntoIterator<Item = &'a Path>) -> bool {
    let swift = |path: &&Path| path.extension().is_some_and(|it| it == "swift");
    sources.into_iter().filter(swift).any(|path| {
        std::fs::read_to_string(path).is_ok_and(|text| {
            let mut lines = text.lines();
            lines.any(|line| {
                let code = line.split("//").next().unwrap_or_default();
                let words = code.split([' ', '\t', ';', '.']);
                let mut words = words.filter(|word| !word.is_empty());
                // `import struct AppIntents.IntentParameter` is one too.
                words.any(|word| word == "import") && words.any(|word| word == "AppIntents")
            })
        })
    })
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

/// Build the compile arguments for a single source file in a language other than Swift,
/// whose files are compiled together ([`swift_module_arguments`]).
///
/// `obj_path` is where the emitted object file should be written.
pub fn compile_arguments(
    source: &SourceFile,
    settings: &ResolvedSettings,
    target: &BuildTarget,
    toolchain: &Toolchain,
    obj_path: &Path,
) -> Option<Vec<String>> {
    match source.language()? {
        Lang::Swift => None,
        lang => clang_arguments(source, settings, target, toolchain, obj_path, lang),
    }
}

/// The folders that a setting with search paths names. One that ends in `/**` stands
/// for itself and every folder in it.
fn search_paths(settings: &ResolvedSettings, setting: &str) -> Vec<String> {
    let mut all = Vec::new();
    for path in settings.list(setting) {
        let Some(root) = path.strip_suffix("/**") else {
            all.push(path);
            continue;
        };
        let excluded = settings.list("EXCLUDED_RECURSIVE_SEARCH_PATH_SUBDIRECTORIES");
        // A relative path starts at the folder of the project.
        let project = Path::new(settings.text("SRCROOT"));
        all.extend(folders_in(project, root, &excluded));
    }
    all
}

/// A folder and every folder in it, except those with an excluded name. As in Xcode, the
/// ones nearer to the first folder come first, and a symbolic link to a folder is one too.
fn folders_in(project: &Path, root: &str, excluded: &[String]) -> Vec<String> {
    let mut all = vec![root.to_string()];
    // Links can lead to a folder in many ways, and back to a folder above.
    let mut seen = BTreeSet::new();
    let mut next = 0;
    while let Some(folder) = all.get(next).cloned() {
        next += 1;
        let path = project.join(&folder);
        let Ok(entries) = std::fs::read_dir(&path) else {
            continue;
        };
        if !seen.insert(path.canonicalize().unwrap_or(path)) {
            continue;
        }
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_dir())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| !excluded.iter().any(|it| matches_pattern(it, name)))
            .collect();
        names.sort();
        all.extend(names.iter().map(|name| format!("{folder}/{name}")));
    }
    all
}

/// Where the compilers for the C languages look for headers and frameworks. A
/// framework path also finds the headers in it: `XCTest/XCTest.h` is in the platform's
/// developer frameworks, not in the SDK.
fn header_search_args(settings: &ResolvedSettings) -> Vec<String> {
    let mut out = Vec::new();
    let mut add = |setting: &str, flag: &str| {
        for path in search_paths(settings, setting) {
            // The long options and their paths are separate arguments.
            if flag.len() > 2 {
                out.extend([flag.to_string(), path]);
            } else {
                out.push(format!("{flag}{path}"));
            }
        }
    };
    if settings.is_yes("ALWAYS_SEARCH_USER_PATHS") {
        add("USER_HEADER_SEARCH_PATHS", "-I");
    } else {
        add("USER_HEADER_SEARCH_PATHS", "-iquote");
    }
    add("HEADER_SEARCH_PATHS", "-I");
    add("SYSTEM_HEADER_SEARCH_PATHS", "-isystem");
    add("FRAMEWORK_SEARCH_PATHS", "-F");
    add("SYSTEM_FRAMEWORK_SEARCH_PATHS", "-iframework");
    out
}

/// Build the arguments that compile the Swift files of a target. They are one module,
/// in which each file sees the others, so one command compiles them all.
///
/// `file_map` says where the object of each file goes, and
/// `products` is the folder for the module itself.
pub fn swift_module_arguments(
    sources: &[&SourceFile],
    settings: &ResolvedSettings,
    target: &BuildTarget,
    toolchain: &Toolchain,
    file_map: &Path,
    products: &Path,
) -> Vec<String> {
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
    let module = settings.text("PRODUCT_MODULE_NAME");
    argv.extend(["-module-name".to_string(), module.to_string()]);

    for (setting, flag) in [
        ("SWIFT_INCLUDE_PATHS", "-I"),
        ("SWIFT_SYSTEM_INCLUDE_PATHS", "-Isystem"),
        ("FRAMEWORK_SEARCH_PATHS", "-F"),
        ("SYSTEM_FRAMEWORK_SEARCH_PATHS", "-F"),
    ] {
        for path in search_paths(settings, setting) {
            argv.extend([flag.to_string(), path]);
        }
    }
    // The headers that Swift imports are found as in the C languages.
    for argument in header_search_args(settings) {
        argv.extend(["-Xcc".to_string(), argument]);
    }
    // Only `main.swift` has code that is not in a function. The compiler knows that between
    // several files, and takes a file that is alone for such a file.
    if matches!(sources, [source] if !source.path.ends_with("main.swift")) {
        argv.push("-parse-as-library".to_string());
    }

    argv.extend(flags::arguments(settings, Tool::Compiler(Lang::Swift)));
    if let Some(version) = settings.non_empty("SWIFT_VERSION") {
        // `swiftc` knows 5 and 4.2, and not 5.0.
        let version = version.strip_suffix(".0").unwrap_or(version);
        argv.extend(["-swift-version".to_string(), version.to_string()]);
    }
    if let Some(header) = settings.non_empty("SWIFT_OBJC_BRIDGING_HEADER") {
        let flag = if settings.is_yes("SWIFT_BRIDGING_HEADER_IS_INTERNAL") {
            "-internal-import-bridging-header"
        } else {
            "-import-objc-header"
        };
        argv.extend([flag.to_string(), header.to_string()]);
    }
    // The project's own flags are last, so that they win.
    argv.extend(settings.list("OTHER_SWIFT_FLAGS"));

    let jobs = std::thread::available_parallelism().map_or(1, usize::from);
    if argv.iter().any(is_whole_module) {
        // With more than one thread, each file has its own object.
        argv.extend(["-num-threads".to_string(), jobs.max(2).to_string()]);
    } else {
        argv.extend(["-enable-batch-mode", "-incremental"].map(String::from));
        argv.push(format!("-j{jobs}"));
    }
    let text = |path: &Path| path.to_string_lossy().into_owned();
    argv.push("-c".to_string());
    argv.push("-emit-dependencies".to_string());
    argv.extend(["-output-file-map".to_string(), text(file_map)]);
    argv.push("-emit-module".to_string());
    argv.push("-emit-module-path".to_string());
    argv.push(text(&products.join(format!("{module}.swiftmodule"))));
    // What the Objective-C files of the target import to use the Swift classes.
    if let Some(folder) = settings.non_empty("DERIVED_FILE_DIR") {
        let name = settings.non_empty("SWIFT_OBJC_INTERFACE_HEADER_NAME");
        if let Some(name) = name.filter(|_| target.triple.contains("-apple-")) {
            let header = Path::new(folder).join(name);
            argv.push("-emit-objc-header".to_string());
            argv.extend(["-emit-objc-header-path".to_string(), text(&header)]);
        }
    }
    argv.extend(sources.iter().map(|source| text(&source.path)));
    argv
}

/// Where `swiftc` lists what it read, when it compiles a module as a whole.
const MODULE_DEPENDENCIES: &str = "module.d";

/// The file with what the compiler read to make `object` with the command `argv`.
pub(crate) fn dependency_file(object: &Path, argv: &[String]) -> PathBuf {
    if argv.iter().any(is_whole_module) {
        object.with_file_name(MODULE_DEPENDENCIES)
    } else {
        object.with_extension("d")
    }
}

fn is_whole_module(argument: &String) -> bool {
    argument == "-whole-module-optimization" || argument == "-wmo"
}

/// The file that tells `swiftc` where to put what it makes of each source.
fn output_file_map(objects: &[(&SourceFile, PathBuf)], target_dir: &Path) -> serde_json::Value {
    let path = |path: PathBuf| path.to_string_lossy().into_owned();
    let mut map = serde_json::Map::new();
    let state = target_dir.join("module.swiftdeps");
    map.insert(
        String::new(),
        serde_json::json!({
            "swift-dependencies": path(state),
            // Of all the files together, when they are compiled as one.
            "dependencies": path(target_dir.join(MODULE_DEPENDENCIES)),
        }),
    );
    for (source, object) in objects {
        map.insert(
            path(source.path.clone()),
            serde_json::json!({
                "object": path(object.clone()),
                "dependencies": path(object.with_extension("d")),
                "swift-dependencies": path(object.with_extension("swiftdeps")),
            }),
        );
    }
    map.into()
}

fn clang_arguments(
    source: &SourceFile,
    settings: &ResolvedSettings,
    target: &BuildTarget,
    toolchain: &Toolchain,
    obj_path: &Path,
    lang: Lang,
) -> Option<Vec<String>> {
    let mut argv = toolchain.clang.clone();
    argv.push("-target".to_string());
    argv.push(target.triple.clone());
    if let Some(sdk) = &target.sdk_path {
        argv.push("-isysroot".to_string());
        argv.push(sdk.to_string_lossy().into_owned());
        if is_ios_triple(&target.triple) {
            argv.push(format!(
                "-F{}",
                sdk.join("System/Library/Frameworks").to_string_lossy()
            ));
            argv.push(format!(
                "-mios-version-min={}",
                deployment_target(settings, &target.triple)
            ));
        }
    }
    // Host builds (no SDK) use the host's Objective-C runtime; blocks are part
    // of the language, so they are always enabled.
    if lang.is_objc() && target.sdk_path.is_none() {
        argv.push(format!(
            "-fobjc-runtime={}",
            target.objc_runtime.clang_flag()
        ));
        argv.push("-fblocks".to_string());
    }
    argv.extend(flags::arguments(settings, Tool::Compiler(lang)));
    if let Some(header) = settings.non_empty("GCC_PREFIX_HEADER") {
        // The header can be for Objective-C only, and Xcode does not give it to that file.
        let is_generated = crate::version_info::is_source(&source.path, settings);
        if lang != Lang::Assembly && !is_generated {
            argv.extend(["-include".to_string(), header.to_string()]);
        }
    }
    argv.extend(header_search_args(settings));
    // Where `swiftc` and the scripts of the project write headers.
    if let Some(folder) = settings.non_empty("DERIVED_FILE_DIR") {
        argv.push(format!("-I{folder}"));
    }
    argv.extend(settings.list("WARNING_CFLAGS"));
    // Project-supplied compiler flags, then the ones for this file only.
    argv.extend(settings.list(if lang.is_cpp() {
        "OTHER_CPLUSPLUSFLAGS"
    } else {
        "OTHER_CFLAGS"
    }));
    argv.extend(split_words(&settings.expand(&source.flags)));
    argv.extend(lang.clang_name().map(|name| format!("-x{name}")));
    // The headers that the file reads, for the next build.
    argv.extend(["-MMD".to_string(), "-MF".to_string()]);
    argv.push(obj_path.with_extension("d").to_string_lossy().into_owned());
    argv.push("-c".to_string());
    argv.push("-o".to_string());
    argv.push(obj_path.to_string_lossy().into_owned());
    argv.push(source.path.to_string_lossy().into_owned());
    Some(argv)
}

/// The compiler that links a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Program {
    Clang,
    /// It also links the runtime libraries of Swift.
    Swiftc,
}

/// How a target links, which follows from the languages of its sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Driver {
    pub program: Program,
    /// Whether the C++ standard library is linked.
    pub has_cpp: bool,
    /// Whether the Objective-C runtime is linked.
    pub has_objc: bool,
}

impl Driver {
    pub fn for_sources(sources: &[SourceFile]) -> Self {
        let has = |test: fn(Lang) -> bool| {
            let mut languages = sources.iter().filter_map(SourceFile::language);
            languages.any(test)
        };
        Self {
            program: if has(|lang| lang == Lang::Swift) {
                Program::Swiftc
            } else {
                Program::Clang
            },
            has_cpp: has(Lang::is_cpp),
            has_objc: has(Lang::is_objc),
        }
    }
}

/// Build the link arguments.
///
/// `extra` carries additional flags such as `-L` paths and
/// `-l` libraries, appended after the objects.
pub fn link_arguments(
    settings: &ResolvedSettings,
    target: &BuildTarget,
    toolchain: &Toolchain,
    objects: &[PathBuf],
    exe_path: &Path,
    driver: Driver,
    extra: &[String],
) -> Vec<String> {
    link_arguments_for(
        settings,
        target,
        toolchain,
        objects,
        exe_path,
        driver,
        extra,
        Linked::Program,
    )
}

/// What a link makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Linked {
    Program,
    /// A bundle has no entry point, and the symbols its host provides are resolved when it
    /// is loaded.
    TestBundle,
    /// The code of a framework, or a `.dylib`.
    DynamicLibrary,
}

/// Link, knowing what the product is.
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
    driver: Driver,
    extra: &[String],
    product: Linked,
) -> Vec<String> {
    let use_clang = driver.program == Program::Clang;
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
            argv.extend(sub_frameworks(sdk));
            argv.push(format!("-L{}", sdk.join("usr/lib").to_string_lossy()));
            if let Some(linker) = crate::ios::find_macho_linker() {
                argv.push(format!(
                    "-use-ld={}",
                    linker.join("ld64.lld").to_string_lossy()
                ));
                // Or clang takes the linker for one that knows only options from before
                // `-platform_version`, and lld warns about them.
                argv.push("-Xclang-linker".to_string());
                argv.push("-mlinker-version=520".to_string());
            }
            let deployment = deployment_target(settings, &target.triple);
            let sdk_version = sdk_version(target);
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
            argv.extend(sub_frameworks(sdk));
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
                sdk_version(target),
            ));
        } else {
            let flag = if use_clang { "-isysroot" } else { "-sdk" };
            argv.push(flag.to_string());
            argv.push(sdk.to_string_lossy().into_owned());
        }
    }
    match product {
        Linked::Program => {}
        Linked::TestBundle => {
            argv.extend(["-bundle", "-undefined", "dynamic_lookup"].map(String::from));
        }
        Linked::DynamicLibrary => {
            let flag = if use_clang {
                "-dynamiclib"
            } else {
                "-emit-library"
            };
            argv.extend([flag, "-Xlinker", "-install_name", "-Xlinker"].map(String::from));
            argv.push(install_name(settings).to_string());
        }
    }
    // The linker of another system does not know these.
    if target.triple.contains("-apple-") {
        let tool = if use_clang {
            Tool::ClangLink
        } else {
            Tool::SwiftLink
        };
        argv.extend(flags::arguments(settings, tool));
    }
    for (setting, flag) in [
        ("LIBRARY_SEARCH_PATHS", "-L"),
        ("FRAMEWORK_SEARCH_PATHS", "-F"),
    ] {
        let paths = search_paths(settings, setting);
        argv.extend(paths.iter().map(|path| format!("{flag}{path}")));
    }
    let flag = if use_clang { "-iframework" } else { "-Fsystem" };
    for path in search_paths(settings, "SYSTEM_FRAMEWORK_SEARCH_PATHS") {
        argv.extend([flag.to_string(), path]);
    }
    argv.push("-o".to_string());
    argv.push(exe_path.to_string_lossy().into_owned());
    for obj in objects {
        argv.push(obj.to_string_lossy().into_owned());
    }
    if driver.has_cpp {
        argv.push("-lc++".to_string());
    }
    // `swiftc` does this without a flag.
    if use_clang
        && driver.has_objc
        && target.sdk_path.is_some()
        && settings.text("CLANG_LINK_OBJC_RUNTIME") != "NO"
    {
        argv.push("-fobjc-link-runtime".to_string());
    }
    // The project's own linker flags (xcodebuild's OTHER_LDFLAGS), then any
    // extra flags supplied on the command line.
    argv.extend(settings.list("OTHER_LDFLAGS"));
    argv.extend(extra.iter().cloned());
    // swiftc is the linker driver for targets with Swift sources, and it wants
    // `-Xlinker <arg>` rather than clang's `-Wl,<arg>`; projects write the
    // latter, so translate.
    if !use_clang {
        argv = argv.iter().flat_map(|arg| expand_wl(arg)).collect();
    }
    argv
}

/// Where a program finds a dynamic library when it starts, such as
/// `@rpath/Part.framework/Part`.
fn install_name(settings: &ResolvedSettings) -> &str {
    let name = settings.text("LD_DYLIB_INSTALL_NAME");
    let has_no_folder = settings.text("DYLIB_INSTALL_NAME_BASE").is_empty();
    // Only a library that is not in a framework is then found by its name alone.
    if has_no_folder && settings.non_empty("WRAPPER_NAME").is_none() {
        name.trim_start_matches('/')
    } else {
        name
    }
}

/// Make the static library `library` of `objects`.
pub(crate) fn archive(library: &Path, objects: &[PathBuf]) -> Result<(), String> {
    // `ar` keeps what an old library has.
    if library.exists() {
        std::fs::remove_file(library).map_err(|error| format!("{}: {error}", library.display()))?;
    }
    let output = std::process::Command::new("ar")
        .arg("rcs")
        .arg(library)
        .args(objects)
        .output()
        .map_err(|error| format!("ar: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let messages = String::from_utf8_lossy(&output.stderr);
    Err(format!("ar: {}: {}", library.display(), messages.trim()))
}

/// Where the SDK has the parts of UIKit and others that an app links without naming them.
/// Apple's linker looks there on its own.
fn sub_frameworks(sdk: &Path) -> Option<String> {
    let folder = sdk.join("System/Library/SubFrameworks");
    folder.is_dir().then(|| format!("-F{}", folder.display()))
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
pub(crate) fn deployment_target(settings: &ResolvedSettings, triple: &str) -> String {
    settings
        .non_empty("IPHONEOS_DEPLOYMENT_TARGET")
        .map_or_else(|| version_of(triple), str::to_string)
}

/// The version of the SDK, which the system reads to know the behaviour that an app
/// expects.
fn sdk_version(target: &BuildTarget) -> String {
    let sdk = target.sdk_path.as_deref().and_then(IosSdk::open);
    sdk.map_or_else(|| version_of(&target.triple), |sdk| sdk.version)
}

/// The version in an iOS triple: `17.0` for both `arm64-apple-ios17.0` and
/// `arm64-apple-ios17.0-simulator`.
pub(crate) fn version_of(triple: &str) -> String {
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

/// The name of the object of a source. Two sources with one name, in two folders or in
/// two languages, need two objects. `taken` has the names so far, in small letters
/// because a file system may see no difference.
fn object_name(source: &Path, taken: &mut BTreeSet<String>) -> String {
    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
    let mut name = stem.to_string();
    let mut number = 2;
    while !taken.insert(name.to_lowercase()) {
        name = format!("{stem}-{number}");
        number += 1;
    }
    name + ".o"
}

/// Build a full `compile_commands.json` entry list for a target: the commands the
/// executor runs. The Swift files share one command, which reads a file that this
/// function writes.
///
/// `extra` is for what the build made first, such as the modules of Swift packages.
/// `base_dir` is the directory containing the `.xcodeproj` (the working
/// directory for commands); `build_dir` is where object files are written.
#[expect(
    clippy::too_many_arguments,
    reason = "an entry is assembled from the sources, the settings and the toolchain"
)]
pub fn build_compile_db(
    sources: &[SourceFile],
    base_dir: &Path,
    build_dir: &Path,
    target_name: &str,
    settings: &ResolvedSettings,
    target: &BuildTarget,
    toolchain: &Toolchain,
    extra: &ExtraArguments,
) -> std::io::Result<Vec<CompileEntry>> {
    let target_dir = build_dir.join(target_name);
    let mut names = BTreeSet::new();
    let objects: Vec<(&SourceFile, PathBuf)> = sources
        .iter()
        .map(|source| {
            (
                source,
                target_dir.join(object_name(&source.path, &mut names)),
            )
        })
        .collect();
    let is_swift = |source: &SourceFile| source.language() == Some(Lang::Swift);
    let mut swift = objects.clone();
    swift.retain(|(source, _)| is_swift(source));
    let mut module = Vec::new();
    if !swift.is_empty() {
        let file_map = target_dir.join("output-file-map.json");
        std::fs::create_dir_all(&target_dir)?;
        // A file that did not change keeps its time, or the module is always out of date.
        let map = output_file_map(&swift, &target_dir).to_string();
        if std::fs::read_to_string(&file_map).ok().as_ref() != Some(&map) {
            std::fs::write(&file_map, map)?;
        }
        let sources: Vec<&SourceFile> = swift.iter().map(|(source, _)| *source).collect();
        module = swift_module_arguments(
            &sources,
            settings,
            target,
            toolchain,
            &file_map,
            &target_dir,
        );
    }

    let mut entries = Vec::with_capacity(sources.len());
    // `swiftc` does not make the folder for the header that it writes.
    if let Some(folder) = settings.non_empty("DERIVED_FILE_DIR") {
        std::fs::create_dir_all(folder)?;
    }
    for (source, object) in &objects {
        let arguments = if is_swift(source) {
            Some(module.clone())
        } else {
            compile_arguments(source, settings, target, toolchain, object)
        };
        let Some(mut arguments) = arguments else {
            continue;
        };
        let extra = if is_swift(source) {
            &extra.swift
        } else {
            &extra.clang
        };
        arguments.extend(extra.iter().cloned());
        entries.push(CompileEntry {
            directory: base_dir.to_string_lossy().into_owned(),
            file: source.path.to_string_lossy().into_owned(),
            arguments,
            output: object.to_string_lossy().into_owned(),
        });
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const CLANG: Driver = Driver {
        program: Program::Clang,
        has_cpp: false,
        has_objc: false,
    };
    const SWIFTC: Driver = Driver {
        program: Program::Swiftc,
        has_cpp: false,
        has_objc: false,
    };

    fn settings() -> ResolvedSettings {
        ResolvedSettings {
            target: "App".to_string(),
            configuration: "Debug".to_string(),
            settings: BTreeMap::new(),
            ..Default::default()
        }
    }

    fn source(path: &str) -> SourceFile {
        SourceFile {
            path: PathBuf::from(path),
            file_type: filetype::type_of(Path::new(path)).to_string(),
            flags: String::new(),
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
        )
        .expect("c gets a compile command");
        assert!(!argv.iter().any(|a| a == "-fobjc-runtime=gnustep"));
    }

    #[test]
    fn a_library_is_linked_with_the_name_that_programs_load() {
        let link = |pairs: &[(&str, &str)], driver: Driver| {
            let mut settings = settings();
            for (name, value) in pairs {
                settings
                    .settings
                    .insert(name.to_string(), value.to_string());
            }
            link_arguments_for(
                &settings,
                &apple_target(),
                &Toolchain::default(),
                &[],
                Path::new("/b/Part"),
                driver,
                &[],
                Linked::DynamicLibrary,
            )
        };
        let has = |argv: &[String], expected: &[&str]| {
            argv.windows(expected.len()).any(|part| part == expected)
        };
        let framework = [
            ("MACH_O_TYPE", "mh_dylib"),
            ("WRAPPER_NAME", "Part.framework"),
            ("LD_DYLIB_INSTALL_NAME", "/Part.framework/Part"),
            ("DYLIB_CURRENT_VERSION", "3"),
            ("DYLIB_COMPATIBILITY_VERSION", "2"),
        ];
        for (driver, flag) in [(CLANG, "-dynamiclib"), (SWIFTC, "-emit-library")] {
            let argv = link(&framework, driver);
            for expected in [
                &[flag][..],
                &[
                    "-Xlinker",
                    "-install_name",
                    "-Xlinker",
                    "/Part.framework/Part",
                ],
                &["-Xlinker", "-current_version", "-Xlinker", "3"],
                &["-Xlinker", "-compatibility_version", "-Xlinker", "2"],
            ] {
                assert!(has(&argv, expected), "{expected:?} in {argv:?}");
            }
        }
        // Without a folder in its name, a library that is alone has only its name.
        let argv = link(&[("LD_DYLIB_INSTALL_NAME", "/Part.dylib")], CLANG);
        assert!(has(&argv, &["-install_name", "-Xlinker", "Part.dylib"]));
    }

    #[test]
    fn files_compiled_as_one_have_one_list_of_what_was_read() {
        let object = Path::new("/b/a.o");
        let list = |argv: &[&str]| {
            let argv: Vec<String> = argv.iter().map(|it| it.to_string()).collect();
            dependency_file(object, &argv)
        };
        assert_eq!(list(&["-c"]), Path::new("/b/a.d"));
        assert_eq!(list(&["-c", "-wmo"]), Path::new("/b/module.d"));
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
            CLANG,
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
            SWIFTC,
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
            SWIFTC,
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
            CLANG,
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
            ..Default::default()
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
            CLANG,
            &[],
        );
        assert!(
            argv.iter()
                .any(|a| a.contains("-platform_version,ios-simulator,17.0,17.0"))
        );
        assert!(argv.iter().any(|a| a.contains("iPhoneSimulator.sdk")));
    }

    #[test]
    fn the_parts_of_the_frameworks_are_found_when_the_sdk_has_them() {
        let sdk = std::env::temp_dir().join("xcp_command_sub_frameworks.sdk");
        let _ = std::fs::remove_dir_all(&sdk);
        let target = BuildTarget {
            triple: "arm64-apple-ios17.0".to_string(),
            sdk_path: Some(sdk.clone()),
            objc_runtime: ObjcRuntime::default(),
        };
        let folder = sdk.join("System/Library/SubFrameworks");
        let flag = format!("-F{}", folder.display());
        let has_flag = |driver: Driver| {
            link_arguments_for(
                &settings(),
                &target,
                &Toolchain::default(),
                &[],
                Path::new("App"),
                driver,
                &[],
                Linked::Program,
            )
            .contains(&flag)
        };
        assert!(!has_flag(SWIFTC));
        std::fs::create_dir_all(&folder).unwrap();
        assert!(has_flag(SWIFTC));
        assert!(has_flag(CLANG));
    }

    #[test]
    fn other_flags_are_passed_to_the_right_compiler() {
        let mut s = settings();
        s.settings.insert(
            "OTHER_SWIFT_FLAGS".to_string(),
            "-Xfrontend -enable-objc-interop".to_string(),
        );
        s.settings.insert(
            "OTHER_CFLAGS".to_string(),
            "-fvisibility=hidden".to_string(),
        );

        let swift = swift_module_arguments(
            &[&source("/p/App.swift")],
            &s,
            &linux_target_with(ObjcRuntime::Apple),
            &Toolchain::default(),
            Path::new("/b/map.json"),
            Path::new("/b"),
        );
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
        )
        .expect("c gets a compile command");
        assert!(c.iter().any(|a| a == "-fvisibility=hidden"), "got {c:?}");
        assert!(!c.iter().any(|a| a == "-enable-objc-interop"));
    }

    fn arguments_for(source: &SourceFile, settings: &ResolvedSettings) -> Vec<String> {
        let toolchain = Toolchain::default();
        let object = Path::new("/b/out.o");
        compile_arguments(source, settings, &apple_target(), &toolchain, object)
            .expect("a compile command")
    }

    #[test]
    fn a_module_compiles_file_by_file_or_as_a_whole() {
        let compile = |mode: &str| {
            let mut settings = settings();
            settings
                .settings
                .insert("SWIFT_COMPILATION_MODE".to_string(), mode.to_string());
            swift_module_arguments(
                &[&source("/p/A.swift"), &source("/p/B.swift")],
                &settings,
                &apple_target(),
                &Toolchain::default(),
                Path::new("/b/map.json"),
                Path::new("/b"),
            )
        };
        let has = |argv: &[String], flag: &str| argv.iter().any(|it| it == flag);
        let single = compile("singlefile");
        assert!(has(&single, "-incremental"), "{single:?}");
        assert!(!has(&single, "-whole-module-optimization"), "{single:?}");
        let whole = compile("wholemodule");
        assert!(has(&whole, "-whole-module-optimization"), "{whole:?}");
        // Without threads the module has one object, and the others are missing.
        assert!(has(&whole, "-num-threads"), "{whole:?}");
        assert!(!has(&whole, "-incremental"), "{whole:?}");
        for argv in [single, whole] {
            assert!(argv.ends_with(&["/p/A.swift".to_string(), "/p/B.swift".to_string()]));
            assert!(!has(&argv, "-parse-as-library"), "{argv:?}");
        }
    }

    #[test]
    fn a_file_that_is_alone_is_a_library_unless_it_is_the_main_one() {
        for (path, is_library) in [("/p/App.swift", true), ("/p/main.swift", false)] {
            let argv = swift_module_arguments(
                &[&source(path)],
                &settings(),
                &apple_target(),
                &Toolchain::default(),
                Path::new("/b/map.json"),
                Path::new("/b"),
            );
            let has_flag = argv.iter().any(|it| it == "-parse-as-library");
            assert_eq!(has_flag, is_library, "{path}");
        }
    }

    #[test]
    fn each_language_is_named_to_the_compiler() {
        for (path, name) in [
            ("/p/a.c", "-xc"),
            ("/p/a.m", "-xobjective-c"),
            ("/p/a.cpp", "-xc++"),
            ("/p/a.mm", "-xobjective-c++"),
            ("/p/a.S", "-xassembler-with-cpp"),
        ] {
            let argv = arguments_for(&source(path), &settings());
            assert!(argv.iter().any(|it| it == name), "{path}: {argv:?}");
        }
        // The type that the project records is stronger than the extension.
        let mut recorded = source("/p/a.c");
        recorded.file_type = "sourcecode.cpp.cpp".to_string();
        let argv = arguments_for(&recorded, &settings());
        assert!(argv.iter().any(|it| it == "-xc++"), "{argv:?}");
    }

    #[test]
    fn a_file_has_flags_of_its_own_after_those_of_the_target() {
        let mut settings = settings();
        settings
            .settings
            .insert("OTHER_CFLAGS".to_string(), "-DN=1".to_string());
        settings
            .settings
            .insert("NUMBER".to_string(), "2".to_string());
        let mut file = source("/p/a.c");
        file.flags = "-UN \"-DN=$(NUMBER) 3\"".to_string();
        let argv = arguments_for(&file, &settings);
        let at = |argument: &str| argv.iter().position(|it| it == argument);
        assert!(at("-DN=1").is_some() && at("-DN=1") < at("-UN"), "{argv:?}");
        assert!(at("-DN=2 3").is_some(), "{argv:?}");
    }

    #[test]
    fn sources_with_one_name_have_two_objects() {
        let mut taken = BTreeSet::new();
        let mut name = |path: &str| object_name(Path::new(path), &mut taken);
        assert_eq!(name("/p/Engine.c"), "Engine.o");
        assert_eq!(name("/p/Deep/Engine.cpp"), "Engine-2.o");
        assert_eq!(name("/p/engine.m"), "engine-3.o");
        assert_eq!(name("/p/Engine-2.c"), "Engine-2-2.o");
    }

    #[test]
    fn the_languages_of_a_target_decide_how_it_links() {
        let driver = |paths: &[&str]| {
            let sources: Vec<SourceFile> = paths.iter().map(|path| source(path)).collect();
            Driver::for_sources(&sources)
        };
        assert_eq!(driver(&["a.c", "a.s"]), CLANG);
        assert_eq!(driver(&["a.c", "a.swift"]), SWIFTC);
        let mixed = driver(&["a.swift", "a.mm"]);
        assert_eq!(mixed.program, Program::Swiftc);
        assert!(mixed.has_cpp && mixed.has_objc);
        let link = |driver| {
            let toolchain = Toolchain::default();
            let output = Path::new("App");
            link_arguments(
                &settings(),
                &apple_target(),
                &toolchain,
                &[],
                output,
                driver,
                &[],
            )
        };
        assert!(link(mixed).contains(&"-lc++".to_string()));
        assert!(!link(CLANG).contains(&"-lc++".to_string()));
        assert!(link(driver(&["a.m"])).contains(&"-fobjc-link-runtime".to_string()));
    }

    #[test]
    fn a_target_uses_app_intents_when_a_swift_file_imports_them() {
        let folder = std::env::temp_dir().join("xcp_app_intents");
        std::fs::create_dir_all(&folder).expect("makes a folder");
        let uses = |name: &str, text: &str| {
            let path = folder.join(name);
            std::fs::write(&path, text).expect("writes");
            uses_app_intents([path.as_path()])
        };
        assert!(uses("A.swift", "import SwiftUI\nimport AppIntents\n"));
        assert!(uses("B.swift", "public import AppIntents"));
        assert!(uses(
            "C.swift",
            "import AppIntents; import UIKit // for Siri"
        ));
        assert!(uses("D.swift", "import struct AppIntents.IntentParameter"));
        assert!(!uses("E.swift", "import SwiftUI\nstruct AppIntents {}"));
        assert!(!uses("F.swift", "    // import AppIntents"));
        assert!(!uses("G.swift", "import AppIntentsHelper"));
    }

    #[test]
    fn a_file_that_no_tool_takes_is_named() {
        let sources = [
            source("/p/a.c"),
            source("/p/a.h"),
            source("/p/Main.storyboard"),
            source("/p/notes.txt"),
            source("/p/Old.pas"),
        ];
        assert_eq!(
            sources_without_a_rule(&sources, "App"),
            [
                "no rule to process file '/p/notes.txt' of type 'text' (in target 'App')",
                "no rule to process file '/p/Old.pas' of type 'sourcecode.pascal' \
                 (in target 'App')",
            ]
        );
    }

    #[test]
    fn header_search_paths_become_arguments() {
        let mut s = settings();
        s.settings.insert(
            "HEADER_SEARCH_PATHS".to_string(),
            "/proj/include \"/abs/with space\"".to_string(),
        );
        let argv = compile_arguments(
            &source("/p/main.m"),
            &s,
            &linux_target_with(ObjcRuntime::Apple),
            &Toolchain::default(),
            Path::new("/b/main.o"),
        )
        .expect("objc gets a compile command");
        assert!(argv.contains(&"-I/proj/include".to_string()), "{argv:?}");
        assert!(argv.contains(&"-I/abs/with space".to_string()), "{argv:?}");
    }

    /// The order is that of Xcode 27.2, which goes on behind the link `up` until the system
    /// stops it.
    #[cfg(unix)]
    #[test]
    fn a_search_path_has_the_folders_behind_symbolic_links() {
        let project = std::env::temp_dir().join("xcp_search_links");
        let _ = std::fs::remove_dir_all(&project);
        for folder in ["Headers/a", "Headers/z", "Other/deep"] {
            std::fs::create_dir_all(project.join(folder)).expect("makes a folder");
        }
        for (target, link) in [("..", "a/up"), ("../Other", "link"), ("z", "same")] {
            let link = project.join("Headers").join(link);
            std::os::unix::fs::symlink(target, link).expect("makes a link");
        }
        assert_eq!(
            folders_in(&project, "Headers", &[]),
            [
                "Headers",
                "Headers/a",
                "Headers/link",
                "Headers/same",
                "Headers/z",
                "Headers/a/up",
                "Headers/link/deep",
            ]
        );
    }

    #[test]
    fn the_file_with_the_version_has_no_prefix_header() {
        let mut settings = settings();
        for (name, value) in [
            ("GCC_PREFIX_HEADER", "Prefix.pch"),
            ("PRODUCT_NAME", "App"),
            ("VERSIONING_SYSTEM", "apple-generic"),
            ("DERIVED_FILE_DIR", "/b/DerivedSources"),
        ] {
            let settings = &mut settings.settings;
            settings.insert(name.to_string(), value.to_string());
        }
        let has_header = |path| {
            let argv = compile_arguments(
                &source(path),
                &settings,
                &apple_target(),
                &Toolchain::default(),
                Path::new("/b/file.o"),
            );
            argv.expect("compiles").contains(&"Prefix.pch".to_string())
        };
        assert!(has_header("/p/main.c"));
        assert!(has_header("/p/App_vers.c"));
        assert!(has_header("/p/DerivedSources/App_vers.c"));
        assert!(!has_header("/b/DerivedSources/App_vers.c"));
    }
}

#[cfg(test)]
mod uncompiled_tests {
    use super::*;

    fn source(path: &str) -> crate::pbxproj::SourceFile {
        crate::pbxproj::SourceFile {
            path: PathBuf::from(path),
            file_type: filetype::type_of(Path::new(path)).to_string(),
            flags: String::new(),
        }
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
