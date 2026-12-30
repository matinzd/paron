//! The modules `Cxx` and `CxxStdlib`, with which Swift uses C++.
//!
//! Xcode has them for iOS, and the toolchain for Linux has them only for Linux. They are a part of
//! the Swift project, whose source of them is in `cxx/` (`scripts/update-cxx-modules.sh`). This
//! compiles them for iOS, once for each toolchain.

use std::fs;
use std::path::Path;

use super::run;
use crate::ios::IosSdk;

/// Give functions their names and arguments as Apple's clang does, by the rules of clang 4.
///
/// The open clang follows its newest rules without this option. Then a call of a library from Xcode
/// does not find a function, or gives it the wrong arguments.
pub const ABI: &str = "-fclang-abi-compat=4.0";

/// A module of the Swift project.
#[derive(Debug)]
pub struct Module {
    pub name: &'static str,
    /// In the order of the Swift project, in which the interface has them.
    pub(super) sources: &'static [(&'static str, &'static str)],
    arguments: &'static [&'static str],
}

macro_rules! sources {
    ($($file:literal)*) => { &[$(($file, include_str!(concat!("cxx/", $file)))),*] };
}

/// The second one needs the first one.
pub const MODULES: [Module; 2] = [
    Module {
        name: "Cxx",
        sources: sources!(
            "Cxx/CxxConvertibleToBool.swift"
            "Cxx/CxxConvertibleToCollection.swift"
            "Cxx/CxxDictionary.swift"
            "Cxx/CxxPair.swift"
            "Cxx/CxxOptional.swift"
            "Cxx/CxxSet.swift"
            "Cxx/CxxRandomAccessCollection.swift"
            "Cxx/CxxSequence.swift"
            "Cxx/CxxBorrowingSequence.swift"
            "Cxx/CxxVector.swift"
            "Cxx/CxxSpan.swift"
            "Cxx/UnsafeCxxIterators.swift"
        ),
        arguments: &[
            "-enable-upcoming-feature",
            "MemberImportVisibility",
            "-enable-experimental-feature",
            "BuiltinModule",
            "-Xcc",
            "-nostdinc++",
        ],
    },
    Module {
        name: "CxxStdlib",
        sources: sources!(
            "CxxStdlib/std.swift"
            "CxxStdlib/Chrono.swift"
            "CxxStdlib/String.swift"
        ),
        arguments: &[
            "-enable-experimental-feature",
            "AssumeResilientCxxTypes",
            "-Xfrontend",
            "-module-interface-preserve-types-as-written",
            "-Xfrontend",
            "-disable-module-selectors-in-module-interface",
        ],
    },
];

/// What Swift has to know about the types of the C++ library.
pub(super) const NOTES: &[(&str, &str)] = sources!(
    "CxxStdlib/std.apinotes"
    "CxxStdlib/std_span.apinotes"
    "CxxStdlib/std_string_view.apinotes"
);

/// The arguments that the Swift project compiles both with.
const ARGUMENTS: [&str; 11] = [
    "-parse-as-library",
    "-O",
    "-wmo",
    "-static",
    "-enable-library-evolution",
    "-strict-memory-safety",
    "-cxx-interoperability-mode=default",
    "-language-mode",
    "5",
    "-library-level",
    "api",
];
const FRONTEND: [&str; 4] = [
    "-enable-lexical-lifetimes=false",
    "-require-explicit-availability=ignore",
    "-disable-implicit-concurrency-module-import",
    "-disable-implicit-string-processing-module-import",
];
const FEATURES: [&str; 7] = [
    "AllowUnsafeAttribute",
    "InoutLifetimeDependence",
    "LifetimeDependence",
    "LifetimeDependenceMutableAccessors",
    "Lifetimes",
    "NonescapableTypes",
    "SuppressedAssociatedTypesWithDefaults",
];
/// The names that the source has for versions of the systems, from `utils/availability-macros.def`.
const VERSIONS: [&str; 4] = [
    "SwiftCompatibilitySpan 5.0:macOS 10.14.4, iOS 12.2, watchOS 5.2, tvOS 12.2, visionOS 1.0",
    "SwiftStdlib 5.7:macOS 13.0, iOS 16.0, watchOS 9.0, tvOS 16.0",
    "SwiftStdlib 6.2:anyAppleOS 26.0",
    "SwiftStdlib 6.4:anyAppleOS 27.0",
];

/// Put the modules for the platform of the SDK where the compiler looks for them: in its folder of
/// resources, which [`super::resources_and_arguments`] made.
pub fn make_modules(swiftc: &[String], resources: &Path, sdk: &IosSdk) -> Result<(), String> {
    let (platform, suffix) = if sdk.simulator {
        ("iphonesimulator", "-simulator")
    } else {
        ("iphoneos", "")
    };
    let folder = resources.join(platform);
    let library = |module: &Module| format!("libswift{}.a", module.name);
    if MODULES.iter().all(|it| folder.join(library(it)).is_file()) {
        return Ok(());
    }
    eprintln!("paron: compiling the modules for C++ for this Swift toolchain, once");
    let work = resources.join(format!("{platform}.{}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let target = [
        "-target".to_string(),
        // Paron builds no app for an older iOS.
        format!("arm64-apple-ios15.0{suffix}"),
        "-sdk".to_string(),
        text(&sdk.root),
        "-resource-dir".to_string(),
        text(resources),
    ];
    let made = MODULES.iter().try_for_each(|module| {
        compile(swiftc, module, &target, &work)?;
        let library = library(module);
        let object = format!("{}.o", module.name);
        let arguments = [
            "rcs".to_string(),
            text(&work.join(&library)),
            text(&work.join(object)),
        ];
        let output = run(&["ar".to_string()], &arguments)?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
        }
        let name = format!("{}.swiftmodule", module.name);
        let made = work.join("made").join(&name);
        let failed = |error: std::io::Error| format!("{}: {error}", folder.display());
        fs::create_dir_all(&made).map_err(failed)?;
        for kind in ["swiftdoc", "swiftinterface"] {
            let from = work.join(format!("{}.{kind}", module.name));
            let to = made.join(format!("arm64-apple-ios{suffix}.{kind}"));
            fs::rename(from, to).map_err(failed)?;
        }
        // The library is the last one, because it says that the module is complete.
        for (from, name) in [(made, name), (work.join(&library), library)] {
            match fs::rename(from, folder.join(&name)) {
                // Another process made the same.
                Err(error) if !folder.join(name).exists() => return Err(failed(error)),
                _ => {}
            }
        }
        Ok(())
    });
    let _ = fs::remove_dir_all(&work);
    made
}

/// Compile a module into `folder`, as an object file and an interface, both with its name.
///
/// `target` has the arguments that say for which system.
pub fn compile(
    swiftc: &[String],
    module: &Module,
    target: &[String],
    folder: &Path,
) -> Result<(), String> {
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let named = |kind: &str| text(&folder.join(format!("{}.{kind}", module.name)));
    let mut arguments = ARGUMENTS.map(String::from).to_vec();
    let mut pair = |option: &str, value: &str| {
        arguments.extend([option.to_string(), value.to_string()]);
    };
    pair("-target-min-inlining-version", "min");
    pair("-module-name", module.name);
    pair("-module-cache-path", &text(&folder.join("cache")));
    pair("-I", &text(folder));
    for argument in FRONTEND {
        pair("-Xfrontend", argument);
    }
    for feature in FEATURES {
        pair("-enable-experimental-feature", feature);
    }
    for version in VERSIONS {
        pair("-Xfrontend", "-define-availability");
        pair("-Xfrontend", version);
    }
    pair("-emit-module-path", &named("swiftmodule"));
    pair("-emit-module-interface-path", &named("swiftinterface"));
    pair("-o", &named("o"));
    pair("-Xcc", ABI);
    arguments.push("-emit-object".to_string());
    arguments.extend(module.arguments.iter().map(|it| it.to_string()));
    arguments.extend_from_slice(target);
    for (name, source) in module.sources {
        let file = folder.join("source").join(name);
        fs::create_dir_all(file.parent().unwrap_or(folder))
            .and_then(|()| fs::write(&file, source))
            .map_err(|error| format!("{}: {error}", file.display()))?;
        arguments.push(text(&file));
    }
    let output = run(swiftc, &arguments)?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "cannot compile the module {}, with which Swift uses C++:\n{}",
        module.name,
        String::from_utf8_lossy(&output.stderr).trim()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::swift::programs_and_libraries;
    use std::process::Command;

    /// `scripts/record-cxx-abi.sh` makes the same list with the clang of Xcode.
    #[test]
    fn functions_have_the_names_and_arguments_of_apples_clang() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/CxxAbi");
        // The one of the Swift toolchain, with which Paron builds.
        let (programs, _) = programs_and_libraries(&["swiftc".to_string()]).unwrap();
        let output = Command::new(programs.join("clang++"))
            .args([ABI, "-std=c++20", "-target", "arm64-apple-ios15.0", "-S"])
            .args(["-emit-llvm", "-Xclang", "-no-enable-noundef-analysis"])
            .args(["-isysroot", "/", "-o", "-"])
            .arg(folder.join("Functions.cpp"))
            .output()
            .unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        let functions: Vec<_> = text
            .lines()
            .filter(|it| it.starts_with("declare ") || it.starts_with("define "))
            .collect();
        let recorded = fs::read_to_string(folder.join("Functions.txt")).unwrap();
        assert_eq!(functions, recorded.lines().collect::<Vec<_>>());
    }
}
