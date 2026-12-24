//! What `xcodebuild` passes to the compilers and the linker for each build setting.
//!
//! One project has a target for every value of every setting that a specification
//! file of a compiler or of the linker declares. `xcodebuild` builds it, and its log
//! has the arguments. What a value adds and takes away, compared with a target
//! without the setting, is written to `fixtures/BuildSettings/arguments.tsv`. A test
//! of `paron` reads that file.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use paron::formats::plist::{Plist, PlistDict};

use crate::apple::{dictionaries, output, read_plist, specifications_folder, version, xcode};

/// The specification files to read, with the sources that show their effect.
const TOOLS: [(&str, &[&str]); 3] = [
    ("Clang", &["p.c", "p.m", "p.cpp", "p.mm", "p.s"]),
    ("Ld", &["p.c"]),
    ("Swift", &["p.swift"]),
];

/// The settings of the build system itself that change what the tools get.
const SHARED: [(&str, &[&str]); 12] = [
    ("APPLICATION_EXTENSION_API_ONLY", &["YES", "NO"]),
    (
        "DEBUG_INFORMATION_FORMAT",
        &["dwarf", "dwarf-with-dsym", ""],
    ),
    ("ENABLE_ADDRESS_SANITIZER", &["YES", "NO"]),
    ("ENABLE_CODE_COVERAGE", &["YES", "NO"]),
    ("ENABLE_ENHANCED_SECURITY", &["YES", "NO"]),
    ("ENABLE_TESTABILITY", &["YES", "NO"]),
    ("ENABLE_THREAD_SANITIZER", &["YES", "NO"]),
    ("ENABLE_UNDEFINED_BEHAVIOR_SANITIZER", &["YES", "NO"]),
    ("OTHER_LDFLAGS", &["-probe -other"]),
    ("PRODUCT_MODULE_NAME", &["Other"]),
    ("SUPPRESS_WARNINGS", &["YES", "NO"]),
    ("SWIFT_VERSION", &["4", "4.2", "5", "5.0", "6", "6.0"]),
];

/// Settings that the project needs as they are, so no target changes them.
const FIXED: [&str; 14] = [
    "ALTERNATE_LINKER",
    "ALTERNATE_LINKER_PATH",
    "CLANG_ENABLE_COMPILE_CACHE",
    "CLANG_USE_RESPONSE_FILE",
    "CODESIZE_PROFILE_OUTPUT_DIR",
    "CPP_HEADERMAP_FILE",
    "HEADERMAP_FILE_FORMAT",
    "LINKER_DRIVER",
    "SDKROOT",
    "SWIFT_ENABLE_COMPILE_CACHE",
    "SWIFT_EXEC",
    "SWIFT_LIBRARY_PATH",
    "SWIFT_RESPONSE_FILE_PATH",
    "SYSROOT",
];

/// The settings of a new project that change what the tools get, for `Debug`.
const PROJECT: [(&str, &str); 47] = [
    ("ALWAYS_SEARCH_USER_PATHS", "NO"),
    ("CLANG_CXX_LANGUAGE_STANDARD", "gnu++20"),
    ("CLANG_ENABLE_MODULES", "YES"),
    ("CLANG_ENABLE_OBJC_ARC", "YES"),
    ("CLANG_ENABLE_OBJC_WEAK", "YES"),
    ("CLANG_WARN_BLOCK_CAPTURE_AUTORELEASING", "YES"),
    ("CLANG_WARN_BOOL_CONVERSION", "YES"),
    ("CLANG_WARN_COMMA", "YES"),
    ("CLANG_WARN_CONSTANT_CONVERSION", "YES"),
    ("CLANG_WARN_DEPRECATED_OBJC_IMPLEMENTATIONS", "YES"),
    ("CLANG_WARN_DIRECT_OBJC_ISA_USAGE", "YES_ERROR"),
    ("CLANG_WARN_DOCUMENTATION_COMMENTS", "YES"),
    ("CLANG_WARN_EMPTY_BODY", "YES"),
    ("CLANG_WARN_ENUM_CONVERSION", "YES"),
    ("CLANG_WARN_INFINITE_RECURSION", "YES"),
    ("CLANG_WARN_INT_CONVERSION", "YES"),
    ("CLANG_WARN_NON_LITERAL_NULL_CONVERSION", "YES"),
    ("CLANG_WARN_OBJC_IMPLICIT_RETAIN_SELF", "YES"),
    ("CLANG_WARN_OBJC_LITERAL_CONVERSION", "YES"),
    ("CLANG_WARN_OBJC_ROOT_CLASS", "YES_ERROR"),
    ("CLANG_WARN_QUOTED_INCLUDE_IN_FRAMEWORK_HEADER", "YES"),
    ("CLANG_WARN_RANGE_LOOP_ANALYSIS", "YES"),
    ("CLANG_WARN_STRICT_PROTOTYPES", "YES"),
    ("CLANG_WARN_SUSPICIOUS_MOVE", "YES"),
    ("CLANG_WARN_UNGUARDED_AVAILABILITY", "YES_AGGRESSIVE"),
    ("CLANG_WARN_UNREACHABLE_CODE", "YES"),
    ("CLANG_WARN__DUPLICATE_METHOD_MATCH", "YES"),
    ("ENABLE_STRICT_OBJC_MSGSEND", "YES"),
    ("GCC_C_LANGUAGE_STANDARD", "gnu17"),
    ("GCC_NO_COMMON_BLOCKS", "YES"),
    ("GCC_WARN_64_TO_32_BIT_CONVERSION", "YES"),
    ("GCC_WARN_ABOUT_RETURN_TYPE", "YES_ERROR"),
    ("GCC_WARN_UNDECLARED_SELECTOR", "YES"),
    ("GCC_WARN_UNINITIALIZED_AUTOS", "YES_AGGRESSIVE"),
    ("GCC_WARN_UNUSED_FUNCTION", "YES"),
    ("GCC_WARN_UNUSED_VARIABLE", "YES"),
    ("GENERATE_INFOPLIST_FILE", "YES"),
    ("IPHONEOS_DEPLOYMENT_TARGET", "17.0"),
    ("LD_RUNPATH_SEARCH_PATHS", "@executable_path/Frameworks"),
    ("LOCALIZATION_PREFERS_STRING_CATALOGS", "YES"),
    ("PRODUCT_BUNDLE_IDENTIFIER", "com.example.probe"),
    ("PRODUCT_NAME", "$(TARGET_NAME)"),
    ("SDKROOT", "iphoneos"),
    ("SWIFT_APPROACHABLE_CONCURRENCY", "YES"),
    ("SWIFT_DEFAULT_ACTOR_ISOLATION", "MainActor"),
    ("SWIFT_UPCOMING_FEATURE_MEMBER_IMPORT_VISIBILITY", "YES"),
    ("SWIFT_VERSION", "5.0"),
];

/// What the two configurations of a new project add.
const CONFIGURATIONS: [(&str, &[(&str, &str)]); 2] = [
    (
        "Debug",
        &[
            ("DEBUG_INFORMATION_FORMAT", "dwarf"),
            ("ENABLE_TESTABILITY", "YES"),
            ("GCC_DYNAMIC_NO_PIC", "NO"),
            ("GCC_OPTIMIZATION_LEVEL", "0"),
            ("GCC_PREPROCESSOR_DEFINITIONS", "DEBUG=1"),
            ("ONLY_ACTIVE_ARCH", "YES"),
            ("SWIFT_ACTIVE_COMPILATION_CONDITIONS", "DEBUG"),
            ("SWIFT_OPTIMIZATION_LEVEL", "-Onone"),
        ],
    ),
    (
        "Release",
        &[
            ("DEBUG_INFORMATION_FORMAT", "dwarf-with-dsym"),
            ("ENABLE_NS_ASSERTIONS", "NO"),
            ("SWIFT_COMPILATION_MODE", "wholemodule"),
        ],
    ),
];

/// How long one build of the probe may take.
const LIMIT: Duration = Duration::from_secs(1200);

/// The targets of one project.
const BATCH: usize = 100;

/// A target of the probe: what it sets, and the sources that it has.
struct Probe {
    setting: String,
    value: String,
    sources: &'static [&'static str],
}

/// The arguments of one target, by the kind of source or `link`.
type Arguments = BTreeMap<String, Vec<String>>;

/// Build the probe and give the text of the fixture.
pub fn record() -> Result<String, String> {
    let contents = xcode()?;
    let mut probes = vec![
        Probe::baseline(TOOLS[0].1),
        Probe::baseline(TOOLS[2].1),
        // The linker gets what a C target needs, not what C++ and Swift add.
        Probe::baseline(TOOLS[1].1),
    ];
    let mut seen = BTreeSet::new();
    for (tool, sources) in TOOLS {
        let path = specifications_folder(&contents).join(format!("{tool}.xcspec"));
        for specification in dictionaries(&read_plist(&path)?) {
            let options = specification.get("Options").map(dictionaries);
            for option in options.unwrap_or_default() {
                let name = option.get("Name").and_then(Plist::as_str_value);
                let Some(name) = name.filter(|name| is_for_a_project(name)) else {
                    continue;
                };
                for value in values(option) {
                    if seen.insert((tool, name.to_string(), value.clone())) {
                        probes.push(Probe {
                            setting: name.to_string(),
                            value,
                            sources,
                        });
                    }
                }
            }
        }
    }
    for (name, values) in SHARED {
        for value in values {
            for (_, sources) in TOOLS {
                probes.push(Probe {
                    setting: name.to_string(),
                    value: (*value).to_string(),
                    sources,
                });
            }
        }
    }

    let scratch = std::env::temp_dir().join(format!("paron-arguments-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).map_err(|error| error.to_string())?;
    // The log names the folder without its symbolic links.
    let scratch = scratch.canonicalize().map_err(|error| error.to_string())?;
    let text = write(&probes, &scratch, &contents);
    std::fs::remove_dir_all(&scratch).map_err(|error| error.to_string())?;
    text
}

impl Probe {
    fn baseline(sources: &'static [&'static str]) -> Probe {
        Probe {
            setting: String::new(),
            value: String::new(),
            sources,
        }
    }
}

fn write(probes: &[Probe], scratch: &Path, contents: &Path) -> Result<String, String> {
    let mut text = format!(
        "xcode\t{}\n",
        version(&output(Command::new("xcodebuild").arg("-version"), LIMIT)?)
    );
    for (name, value) in PROJECT {
        let _ = writeln!(text, "project\t{name}\t{value}");
    }
    for (configuration, settings) in CONFIGURATIONS {
        for (name, value) in settings {
            let _ = writeln!(text, "project\t{name}\t{value}\t{configuration}");
        }
    }
    for (configuration, sdk) in [
        ("Debug", "iphoneos"),
        ("Release", "iphoneos"),
        ("Debug", "iphonesimulator"),
        ("Release", "iphonesimulator"),
    ] {
        let built = build(&probes[..3], scratch, contents, configuration, sdk)?;
        for (sources, arguments) in ["all", "swift", "c"].iter().zip(&built) {
            for (kind, arguments) in arguments {
                let _ = writeln!(
                    text,
                    "baseline\t{configuration}\t{sdk}\t{sources}\t{kind}\t{}",
                    arguments.join(" ")
                );
            }
        }
    }
    let mut built = Vec::new();
    for probes in probes.chunks(BATCH) {
        built.extend(build(probes, scratch, contents, "Debug", "iphoneos")?);
    }
    // A target with a value that does not compile can stop the ones after it.
    for (probe, arguments) in probes.iter().zip(&mut built) {
        if arguments.is_empty() {
            let alone = build(
                std::slice::from_ref(probe),
                scratch,
                contents,
                "Debug",
                "iphoneos",
            )?;
            *arguments = alone.into_iter().next().unwrap_or_default();
        }
    }
    let mut rows = BTreeSet::new();
    for (probe, arguments) in probes.iter().zip(&built).skip(3) {
        let baseline = probes
            .iter()
            .zip(&built)
            .take(3)
            .find(|(it, _)| it.sources == probe.sources)
            .map(|(_, arguments)| arguments)
            .ok_or("every kind of target has a baseline")?;
        if arguments.is_empty() {
            eprintln!("nothing for {} = {}", probe.setting, probe.value);
        }
        // The same change for several languages is one row.
        let mut changes: BTreeMap<(String, String), Vec<&str>> = BTreeMap::new();
        for (kind, arguments) in arguments {
            // A shared setting has a target of its own for the linker.
            if kind == "link" && probe.sources.len() > 1 && is_shared(&probe.setting) {
                continue;
            }
            let before = baseline.get(kind).map(Vec::as_slice).unwrap_or_default();
            let change = (missing(arguments, before), missing(before, arguments));
            changes.entry(change).or_default().push(kind);
        }
        for ((added, removed), kinds) in changes {
            rows.insert(format!(
                "setting\t{}\t{}\t{}\t{added}\t{removed}\n",
                probe.setting,
                probe.value,
                kinds.join(",")
            ));
        }
    }
    text.extend(rows);
    Ok(text)
}

fn is_shared(name: &str) -> bool {
    SHARED.iter().any(|(shared, _)| *shared == name)
}

/// The arguments of one list that the other does not have.
fn missing(from: &[String], other: &[String]) -> String {
    let mut other = other.to_vec();
    let mut missing = Vec::new();
    for argument in from {
        if let Some(at) = other.iter().position(|it| it == argument) {
            other.remove(at);
        } else {
            missing.push(argument.as_str());
        }
    }
    missing.join(" ")
}

/// Whether a project may set an option of a specification.
fn is_for_a_project(name: &str) -> bool {
    name.bytes()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        && !name.starts_with('_')
        && !name.starts_with("SWIFTC_")
        && !FIXED.contains(&name)
}

/// The values to try: all of an enumeration, or one that shows where it goes.
fn values(option: &PlistDict) -> Vec<String> {
    let kind = option.get("Type").and_then(Plist::as_str_value);
    let listed: Vec<String> = match option.get("Values") {
        Some(Plist::Array(items)) => items
            .iter()
            .filter_map(|item| match item {
                Plist::Dict(dict) => dict.get("Value").and_then(Plist::as_str_value),
                other => other.as_str_value(),
            })
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    };
    match kind {
        Some("Boolean" | "bool" | "Bool") => ["YES", "NO"].map(String::from).to_vec(),
        Some("Enumeration") => listed,
        Some("Path" | "PathList" | "path") => vec!["/probe/path".to_string()],
        _ => vec!["probe".to_string()],
    }
}

/// Build every target, and give the arguments of each.
fn build(
    probes: &[Probe],
    scratch: &Path,
    contents: &Path,
    configuration: &str,
    sdk: &str,
) -> Result<Vec<Arguments>, String> {
    let text = |error: std::io::Error| error.to_string();
    let project = scratch.join("Probe.xcodeproj");
    std::fs::create_dir_all(&project).map_err(text)?;
    for (name, source) in [
        ("p.c", "int main(void) { return 0; }\n"),
        ("p.m", "void objc(void) {}\n"),
        ("p.cpp", "void cpp() {}\n"),
        ("p.mm", "void objcpp() {}\n"),
        ("p.s", "\n"),
        ("p.swift", "@main struct App { static func main() {} }\n"),
    ] {
        std::fs::write(scratch.join(name), source).map_err(text)?;
    }
    std::fs::write(project.join("project.pbxproj"), document(probes)).map_err(text)?;
    let build = scratch.join("build");
    if build.exists() {
        std::fs::remove_dir_all(&build).map_err(text)?;
    }
    // Some flags do not compile, and the log has them all the same.
    let log = output(
        Command::new("sh")
            .args(["-c", "xcodebuild \"$@\" 2>&1; true", "sh"])
            .args(["-project", "Probe.xcodeproj", "-alltargets"])
            .args([
                "-configuration",
                configuration,
                "-sdk",
                sdk,
                "-arch",
                "arm64",
            ])
            .args(["-IDEBuildingContinueBuildingAfterErrors=YES"])
            .args(["SYMROOT=build/out", "OBJROOT=build/obj"])
            .args(["CODE_SIGNING_ALLOWED=NO", "COMPILER_INDEX_STORE_ENABLE=NO"])
            .arg("build")
            .current_dir(scratch),
        LIMIT,
    )?;
    let mut built = vec![Arguments::new(); probes.len()];
    let mut own = 0;
    for line in log.lines() {
        if let Some((_, rest)) = line.split_once("(in target 'T") {
            own = rest
                .split('\'')
                .next()
                .and_then(|number| number.parse().ok())
                .unwrap_or(own);
        }
        let Some(command) = line.strip_prefix("    ") else {
            continue;
        };
        let words = words(command);
        let words = words
            .strip_prefix(&["builtin-SwiftDriver".to_string(), "--".to_string()])
            .unwrap_or(&words);
        let Some((tool, arguments)) = words.split_first() else {
            continue;
        };
        let last = |name: &str| arguments.iter().any(|it| it.ends_with(name));
        let kind = match tool.rsplit('/').next() {
            Some("swiftc") if last(".SwiftFileList") => "swift",
            Some("clang" | "clang++") if arguments.iter().any(|it| it == "-c") => {
                let kinds = [
                    ("/p.c", "c"),
                    ("/p.m", "objc"),
                    ("/p.cpp", "c++"),
                    ("/p.mm", "objc++"),
                    ("/p.s", "asm"),
                ];
                match kinds.into_iter().find(|(name, _)| last(name)) {
                    Some((_, kind)) => kind,
                    None => continue,
                }
            }
            Some("clang" | "clang++") if arguments.iter().any(|it| it == "-filelist") => "link",
            _ => continue,
        };
        let mut all = Vec::new();
        for argument in arguments {
            // The arguments that all sources share are in a file.
            match argument.strip_prefix('@') {
                Some(path) if path.ends_with(".resp") => {
                    let shared = std::fs::read_to_string(path).map_err(text)?;
                    all.extend(self::words(&shared));
                }
                _ => all.push(argument.clone()),
            }
        }
        let name = format!("T{own}");
        let all = all
            .iter()
            .map(|it| anonymous(it, &name, scratch, contents))
            .collect();
        if let Some(target) = built.get_mut(own) {
            target.insert(kind.to_string(), all);
        }
    }
    Ok(built)
}

/// An argument without the names of folders on this machine.
fn anonymous(argument: &str, target: &str, scratch: &Path, contents: &Path) -> String {
    let scratch = scratch.to_string_lossy();
    let argument = argument
        .replace(&*scratch, "$ROOT")
        .replace(scratch.trim_start_matches("/private"), "$ROOT")
        .replace(&*contents.to_string_lossy(), "$XCODE");
    let argument = match argument.split_once("/var/folders/") {
        Some((start, rest)) => {
            let start = start.trim_end_matches("/private");
            format!("{start}$CACHE/{}", rest.rsplit('/').next().unwrap_or(rest))
        }
        None => argument,
    };
    // The name of the target, and not `-DT1` or `T10`.
    let mut out = String::new();
    let mut rest = argument.as_str();
    while let Some(at) = rest.find(target) {
        let is_part = |c: char| c.is_ascii_alphanumeric();
        let before = rest[..at].chars().next_back().or(out.chars().next_back());
        let after = rest[at + target.len()..].chars().next();
        out.push_str(&rest[..at]);
        if before.is_some_and(is_part) || after.is_some_and(is_part) {
            out.push_str(target);
        } else {
            out.push_str("Probe");
        }
        rest = &rest[at + target.len()..];
    }
    out + rest
}

/// Split a command as a shell does.
fn words(command: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut is_word = false;
    let mut quote = None;
    let mut characters = command.chars();
    while let Some(character) = characters.next() {
        match (character, quote) {
            ('\\', None | Some('"')) => {
                word.extend(characters.next());
                is_word = true;
            }
            ('"' | '\'', None) => {
                quote = Some(character);
                is_word = true;
            }
            (_, Some(open)) if character == open => quote = None,
            (_, None) if character.is_whitespace() => {
                if is_word {
                    words.push(std::mem::take(&mut word));
                }
                is_word = false;
            }
            _ => {
                word.push(character);
                is_word = true;
            }
        }
    }
    if is_word {
        words.push(word);
    }
    words
}

/// The project: an application for each probe.
fn document(probes: &[Probe]) -> String {
    let mut objects = String::new();
    let mut targets = Vec::new();
    let sources = ["p.c", "p.m", "p.cpp", "p.mm", "p.s", "p.swift"];
    for name in sources {
        let kind = match name {
            "p.c" => "sourcecode.c.c",
            "p.m" => "sourcecode.c.objc",
            "p.cpp" => "sourcecode.cpp.cpp",
            "p.mm" => "sourcecode.cpp.objcpp",
            "p.s" => "sourcecode.asm",
            _ => "sourcecode.swift",
        };
        let _ = writeln!(
            objects,
            "\"{name}\" = {{isa = PBXFileReference; lastKnownFileType = {kind}; \
             path = \"{name}\"; sourceTree = \"<group>\"; }};"
        );
    }
    for (number, probe) in probes.iter().enumerate() {
        let mut files = Vec::new();
        for name in probe.sources {
            let id = format!("\"B{number}{name}\"");
            let _ = writeln!(
                objects,
                "{id} = {{isa = PBXBuildFile; fileRef = \"{name}\"; }};"
            );
            files.push(id);
        }
        let mut settings = String::new();
        if !probe.setting.is_empty() {
            let _ = write!(settings, "{} = \"{}\"; ", probe.setting, probe.value);
        }
        let _ = writeln!(
            objects,
            "T{number} = {{isa = PBXNativeTarget; name = T{number}; productName = T{number}; \
             buildPhases = (S{number}, K{number}); buildRules = (); dependencies = (); \
             buildConfigurationList = L{number}; productReference = R{number}; \
             productType = \"com.apple.product-type.application\"; }};\n\
             R{number} = {{isa = PBXFileReference; explicitFileType = wrapper.application; \
             path = T{number}.app; sourceTree = BUILT_PRODUCTS_DIR; }};\n\
             S{number} = {{isa = PBXSourcesBuildPhase; files = ({}); }};\n\
             K{number} = {{isa = PBXFrameworksBuildPhase; files = (); }};\n\
             L{number} = {{isa = XCConfigurationList; \
             buildConfigurations = (D{number}, E{number}); }};\n\
             D{number} = {{isa = XCBuildConfiguration; name = Debug; \
             buildSettings = {{{settings}}}; }};\n\
             E{number} = {{isa = XCBuildConfiguration; name = Release; \
             buildSettings = {{{settings}}}; }};",
            files.join(", ")
        );
        targets.push(format!("T{number}"));
    }
    let mut lists = Vec::new();
    for (configuration, own) in CONFIGURATIONS {
        let mut settings = String::new();
        for (name, value) in PROJECT.iter().chain(own) {
            let _ = write!(settings, "{name} = \"{value}\"; ");
        }
        let _ = writeln!(
            objects,
            "{configuration} = {{isa = XCBuildConfiguration; name = {configuration}; \
             buildSettings = {{{settings}}}; }};"
        );
        lists.push(configuration);
    }
    let products: Vec<String> = (0..probes.len())
        .map(|number| format!("R{number}"))
        .collect();
    let files: Vec<String> = sources.iter().map(|name| format!("\"{name}\"")).collect();
    format!(
        "// !$*UTF8*$!\n{{ archiveVersion = 1; classes = {{}}; objectVersion = 77; objects = {{\n\
         {objects}\
         Group = {{isa = PBXGroup; children = ({}, Products); sourceTree = \"<group>\"; }};\n\
         Products = {{isa = PBXGroup; children = ({}); name = Products; \
         sourceTree = \"<group>\"; }};\n\
         List = {{isa = XCConfigurationList; buildConfigurations = ({}); \
         defaultConfigurationName = Release; }};\n\
         Project = {{isa = PBXProject; buildConfigurationList = List; mainGroup = Group; \
         productRefGroup = Products; compatibilityVersion = \"Xcode 16.0\"; \
         attributes = {{LastUpgradeCheck = 2720; }}; targets = ({}); }};\n\
         }}; rootObject = Project; }}\n",
        files.join(", "),
        products.join(", "),
        lists.join(", "),
        targets.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_split_as_a_shell_does() {
        assert_eq!(
            words("clang -std\\=gnu17 '-Da b' \"c\\\"d\"  -x ''"),
            ["clang", "-std=gnu17", "-Da b", "c\"d", "-x", ""]
        );
    }

    #[test]
    fn a_change_is_what_one_list_has_more_of() {
        let list = |text: &str| words(text);
        assert_eq!(missing(&list("-a -b -b"), &list("-b -c")), "-a -b");
        assert_eq!(missing(&list("-a"), &list("-a -b")), "");
    }

    #[test]
    fn an_argument_does_not_name_this_machine() {
        let clean = |argument: &str| {
            let contents = Path::new("/Applications/Xcode.app/Contents");
            anonymous(
                argument,
                "T1",
                Path::new("/private/var/folders/a/b"),
                contents,
            )
        };
        assert_eq!(
            clean("-I/var/folders/a/b/out/T1/T1.d"),
            "-I$ROOT/out/Probe/Probe.d"
        );
        assert_eq!(clean("/private/var/folders/c/d"), "$CACHE/d");
        assert_eq!(clean("T10"), "T10");
        assert_eq!(clean("-I/Applications/Xcode.app/Contents/x"), "-I$XCODE/x");
    }

    #[test]
    fn the_probe_is_a_project() {
        let probes = [
            Probe::baseline(TOOLS[0].1),
            Probe {
                setting: "GCC_FAST_MATH".to_string(),
                value: "YES".to_string(),
                sources: TOOLS[0].1,
            },
        ];
        let project = paron::PbxProject::parse(document(&probes).as_bytes()).expect("parses");
        let settings = project.resolve_settings("T1", "Debug").expect("resolves");
        assert_eq!(settings.text("GCC_FAST_MATH"), "YES");
    }
}
