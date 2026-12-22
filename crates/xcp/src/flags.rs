//! Build settings that become arguments of a compiler or of the linker.
//!
//! Xcode describes each of them in data: the tools it is for, its default value and the
//! arguments for each value. `flags.tsv` holds that for the settings that `xcp` applies,
//! and its first lines explain the columns.

use crate::filetype::Lang;
use crate::settings::{ResolvedSettings, matches_pattern};

const TABLE: &str = include_str!("flags.tsv");

/// Settings that change an app, and that `xcp` does not apply. The build says so when
/// one is on.
const NOT_APPLIED: &[&str] = &[
    // These need a library of the compiler in the app.
    "CLANG_ADDRESS_SANITIZER",
    "CLANG_LIBFUZZER",
    "CLANG_MEMORY_TAGGING_ADDRESS_SANITIZER",
    "CLANG_SANITIZER_COVERAGE",
    "CLANG_SCUDO_SANITIZER",
    "CLANG_THREAD_SANITIZER",
    "CLANG_UNDEFINED_BEHAVIOR_SANITIZER",
    "ENABLE_ADDRESS_SANITIZER",
    "ENABLE_THREAD_SANITIZER",
    "ENABLE_UNDEFINED_BEHAVIOR_SANITIZER",
    "SWIFT_ADDRESS_SANITIZER",
    "SWIFT_LIBFUZZER",
    "SWIFT_MEMORY_TAGGING_ADDRESS_SANITIZER",
    "SWIFT_SCUDO_SANITIZER",
    "SWIFT_THREAD_SANITIZER",
    // Profiles and coverage.
    "CLANG_COVERAGE_MAPPING",
    "CLANG_INSTRUMENT_FOR_OPTIMIZATION_PROFILING",
    "CLANG_USE_OPTIMIZATION_PROFILE",
    "GCC_GENERATE_TEST_COVERAGE_FILES",
    "GCC_INSTRUMENT_PROGRAM_FLOW_ARCS",
    // Only Apple's own `clang` knows these.
    "CLANG_ENABLE_C_TYPED_ALLOCATOR_SUPPORT",
    "CLANG_ENABLE_CPLUSPLUS_TYPED_ALLOCATOR_SUPPORT",
    "ENABLE_POINTER_AUTHENTICATION",
    // Links in another way.
    "ALTERNATE_LINKER",
    "LLVM_LTO",
    "MERGEABLE_LIBRARY",
    "MERGED_BINARY_TYPE",
    "OTHER_LIBTOOLFLAGS",
    "SWIFT_LTO",
    // The contents of the app.
    "ASSETCATALOG_COMPILER_ALTERNATE_APPICON_NAMES",
    "ASSETCATALOG_COMPILER_INCLUDE_ALL_APPICON_ASSETS",
    "CREATE_INFOPLIST_SECTION_IN_BINARY",
    "GCC_INPUT_FILETYPE",
    "INFOPLIST_PREPROCESS",
];

/// What gets the arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Compiler(Lang),
    /// A link that `clang` does.
    ClangLink,
    /// A link that `swiftc` does.
    SwiftLink,
}

impl Tool {
    fn letter(self) -> char {
        match self {
            Tool::Compiler(Lang::C) => 'c',
            Tool::Compiler(Lang::ObjC) => 'm',
            Tool::Compiler(Lang::Cpp) => 'p',
            Tool::Compiler(Lang::ObjCpp) => 'o',
            Tool::Compiler(Lang::Assembly) => 'a',
            Tool::Compiler(Lang::Swift) => 's',
            Tool::ClangLink => 'l',
            Tool::SwiftLink => 'w',
        }
    }
}

/// One line of the table.
struct Row {
    tools: &'static str,
    setting: &'static str,
    default: &'static str,
    condition: &'static str,
    /// The arguments by value.
    arguments: Vec<(&'static str, &'static str)>,
}

fn rows() -> impl Iterator<Item = Row> {
    let lines = TABLE.lines().filter(|line| !line.starts_with('#'));
    lines.map(|line| {
        let mut columns = line.split('\t');
        let mut next = || columns.next().unwrap_or_default();
        Row {
            tools: next(),
            setting: next(),
            default: next(),
            condition: next(),
            arguments: columns.filter_map(|it| it.split_once('=')).collect(),
        }
    })
}

/// The settings of the table with their default values.
pub(crate) fn defaults() -> impl Iterator<Item = (&'static str, &'static str)> {
    rows().map(|row| (row.setting, row.default))
}

/// The arguments that the settings give to one tool.
pub fn arguments(settings: &ResolvedSettings, tool: Tool) -> Vec<String> {
    let mut all = Vec::new();
    for row in rows().filter(|row| row.tools.contains(tool.letter())) {
        if !holds(row.condition, settings) {
            continue;
        }
        let Some(value) = settings.non_empty(row.setting) else {
            continue;
        };
        let find = |name: &str| row.arguments.iter().find(|(value, _)| *value == name);
        if let Some((_, template)) = find("each") {
            for item in settings.list(row.setting) {
                all.extend(fill(template, &item));
            }
        } else if let Some((_, template)) = find(value).or_else(|| find("*")) {
            all.extend(fill(template, value));
        }
    }
    all
}

/// Whether the setting gives an argument to a tool.
pub fn is_applied(name: &str) -> bool {
    rows().any(|row| row.setting == name)
}

/// Whether the build warns that it does not apply the setting.
pub fn is_not_applied(name: &str) -> bool {
    NOT_APPLIED.contains(&name)
}

/// The settings that are on and that the build does not apply.
pub fn not_applied(settings: &ResolvedSettings) -> Vec<(&'static str, &str)> {
    let names = NOT_APPLIED.iter();
    names
        .map(|name| (*name, settings.text(name)))
        .filter(|(_, value)| {
            !matches!(
                value.to_ascii_lowercase().as_str(),
                "" | "no" | "none" | "default" | "compiler-default" | "automatic"
            )
        })
        .collect()
}

fn fill<'a>(template: &'a str, value: &'a str) -> impl Iterator<Item = String> + 'a {
    let words = template.split_whitespace();
    words.map(move |word| word.replace('%', value))
}

/// Whether all parts of a condition are true.
fn holds(condition: &str, settings: &ResolvedSettings) -> bool {
    let mut parts = condition.split(',').filter(|part| !part.is_empty());
    parts.all(|part| {
        let (name, values) = part.split_once('=').unwrap_or((part, ""));
        let (name, wanted) = match name.strip_suffix('!') {
            Some(name) => (name, false),
            None => (name, true),
        };
        let actual = settings.text(name);
        let mut values = values.split('|');
        values.any(|value| matches_pattern(value, actual)) == wanted
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECORDING: &str = "BuildSettings/arguments.tsv";

    /// What a build of the recorded project resolves to, with one more setting.
    fn resolve(configuration: &str, setting: &str, value: &str) -> ResolvedSettings {
        let scope = crate::settings::Scope::default();
        let mut all = crate::settings::Assignments::default();
        for (name, value) in crate::settings::defaults("com.apple.product-type.application") {
            all.push(name, value, configuration, &scope);
        }
        for row in recording().iter().filter(|row| row[0] == "project") {
            if row.get(3).is_none_or(|only| only == configuration) {
                all.push(&row[1], &row[2], configuration, &scope);
            }
        }
        if !setting.is_empty() {
            all.push(setting, value, configuration, &scope);
        }
        ResolvedSettings {
            settings: all.resolve(),
            ..ResolvedSettings::default()
        }
    }

    fn recording() -> Vec<Vec<String>> {
        let path = crate::test_fixtures::fixture(RECORDING);
        let text = std::fs::read_to_string(path).unwrap();
        let rows = text.lines();
        rows.map(|row| row.split('\t').map(String::from).collect())
            .collect()
    }

    fn tool(kind: &str) -> Tool {
        match kind {
            "c" => Tool::Compiler(Lang::C),
            "objc" => Tool::Compiler(Lang::ObjC),
            "c++" => Tool::Compiler(Lang::Cpp),
            "objc++" => Tool::Compiler(Lang::ObjCpp),
            "asm" => Tool::Compiler(Lang::Assembly),
            "swift" => Tool::Compiler(Lang::Swift),
            "link" => Tool::ClangLink,
            other => panic!("{other}"),
        }
    }

    /// Arguments that come from the files and folders of the build and not from a
    /// setting, or that change only messages, caches and what a debugger reads.
    const OTHERS: &[&str] = &[
        "-target",
        "arm64-apple-ios17.0*",
        "-isysroot",
        "-sdk",
        "$*",
        "*$ROOT*",
        "*$XCODE*",
        "*$CACHE*",
        "-x",
        "c",
        "c++",
        "objective-c*",
        "assembler-with-cpp",
        "-c",
        "-o",
        "-iquote",
        "-I",
        "-F",
        "-M*",
        "dependencies",
        "--serialize-diagnostics",
        "-ivfsstatcache",
        "-fmessage-length=0",
        "-fdiagnostics-*",
        "-fmacro-backtrace-limit=0",
        "-f*color-diagnostics",
        "-fmodules-prune-*",
        "-fmodules-validate-once-per-build-session",
        "-gmodules",
        "-fobjc-abi-version=2",
        "-fobjc-legacy-dispatch",
        "-objc_abi_version",
        "2",
        "-reproducible",
        "-filelist",
        "-object_path_lto",
        "-dependency_info",
        "-fobjc-arc",
        "-fobjc-link-runtime",
        "-rpath",
        "/usr/lib/swift",
        "-L/usr/lib/swift",
        "-add_ast_path",
        "-module-name",
        "Probe",
        "-swift-version",
        "5",
        "-parse-as-library",
        "-j10",
        "-num-threads",
        "10",
        "-enable-batch-mode",
        "-incremental",
        "-output-file-map",
        "-save-temps",
        "-no-color-diagnostics",
        "-explicit-module-build",
        "-module-cache-path",
        "-emit-*",
        "-*serialize-diagnostics*",
        "-validate-clang-modules-once",
        "-clang-build-session-file",
        "-const-gather-protocols-list",
        "-working-directory",
        "-*emit-module-separately*",
        "-disable-cmo",
        // The build warns about these.
        "-ftyped-*",
    ];

    /// The arguments that depend on settings, sorted. Which option of the driver leads
    /// to the linker is a detail of the driver.
    fn plain(arguments: &[String]) -> Vec<&str> {
        let arguments = arguments.iter().map(String::as_str);
        let mut arguments: Vec<_> = arguments
            .filter(|it| !matches!(*it, "-Xlinker" | "-Xclang-linker" | "-Xcc" | ""))
            .filter(|it| !OTHERS.iter().any(|other| matches_pattern(other, it)))
            .collect();
        arguments.sort_unstable();
        arguments
    }

    #[test]
    fn a_new_project_gets_the_arguments_that_xcode_gives() {
        for row in recording().iter().filter(|row| row[0] == "baseline") {
            let what = format!("{} for {} on {}", row[4], row[1], row[2]);
            let ours = arguments(&resolve(&row[1], "", ""), tool(&row[4]));
            let theirs: Vec<String> = row[5].split(' ').map(String::from).collect();
            assert_eq!(plain(&ours), plain(&theirs), "{what}");
            // A later warning option can undo an earlier one.
            let warnings = |all: &[String]| -> Vec<String> {
                let all = all.iter().filter(|it| it.starts_with("-W"));
                all.cloned().collect()
            };
            assert_eq!(warnings(&ours), warnings(&theirs), "{what}");
        }
    }

    /// Where a link is different on purpose.
    const LINKS: &[(&str, &str)] = &[
        // Also said by `ENABLE_TESTABILITY`, which is what a project sets.
        ("CLANG_LD_EXPORT_GLOBAL_SYMBOLS", "NO"),
        // Only a warning, and `ld64.lld` does not know the option.
        ("LD_WARN_DUPLICATE_LIBRARIES", "YES"),
        // `clang` links Swift too in Xcode, and here `swiftc` does.
        ("SWIFT_ENABLE_APP_EXTENSION", "YES"),
    ];

    #[test]
    fn each_value_of_a_setting_changes_what_it_changes_in_xcode() {
        let missing = |from: &[&str], mut other: Vec<&str>| {
            let mut missing = Vec::new();
            for argument in from {
                match other.iter().position(|it| it == argument) {
                    Some(at) => drop(other.remove(at)),
                    None => missing.push((*argument).to_string()),
                }
            }
            missing
        };
        let words = |text: Option<&String>| {
            let words = text.map(|text| text.split(' ').map(String::from).collect::<Vec<_>>());
            let words = words.unwrap_or_default();
            let words: Vec<String> = plain(&words).iter().map(ToString::to_string).collect();
            words
        };
        let before = resolve("Debug", "", "");
        let mut wrong = Vec::new();
        for row in recording().iter().filter(|row| row[0] == "setting") {
            if !rows().any(|it| it.setting == row[1]) {
                continue;
            }
            let after = resolve("Debug", &row[1], &row[2]);
            for kind in row[3].split(',') {
                if kind == "link" && LINKS.contains(&(&row[1], &row[2])) {
                    continue;
                }
                let (before, after) = (
                    arguments(&before, tool(kind)),
                    arguments(&after, tool(kind)),
                );
                let (before, after) = (plain(&before), plain(&after));
                let ours = (missing(&after, before.clone()), missing(&before, after));
                let theirs = (words(row.get(4)), words(row.get(5)));
                if ours != theirs {
                    wrong.push(format!(
                        "{} = {}, {kind}: {ours:?} and not {theirs:?}",
                        row[1], row[2]
                    ));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_setting_that_is_on_and_not_applied_is_named() {
        let names = |setting, value| {
            let settings = resolve("Release", setting, value);
            let names = not_applied(&settings).into_iter();
            names.map(|(name, _)| name).collect::<Vec<_>>()
        };
        assert_eq!(names("", ""), Vec::<&str>::new());
        assert_eq!(names("LLVM_LTO", "NO"), Vec::<&str>::new());
        assert_eq!(names("LLVM_LTO", "YES_THIN"), ["LLVM_LTO"]);
        assert_eq!(
            names("ENABLE_ENHANCED_SECURITY", "YES"),
            [
                "CLANG_ENABLE_C_TYPED_ALLOCATOR_SUPPORT",
                "CLANG_ENABLE_CPLUSPLUS_TYPED_ALLOCATOR_SUPPORT",
                "ENABLE_POINTER_AUTHENTICATION",
            ]
        );
    }
}
