//! What paron adds to a Swift toolchain for Linux so that it can build an iOS app.
//!
//! Apple's SDK cannot be in the repository, so nothing here uses it. The modules in
//! `fixtures/SwiftMacros/Stubs` have the few declarations of `SwiftUI` that its macros need, and
//! a folder with three files is the SDK of the other tests.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("paron_swift_{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Run a command that must succeed, and return what it printed.
fn run(command: &mut Command) -> String {
    let output = command.output().unwrap();
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let messages = text(&output.stderr);
    assert!(output.status.success(), "{command:?}\n{messages}");
    text(&output.stdout) + &messages
}

#[test]
fn an_availability_check_asks_the_system_for_the_right_version() {
    let dir = temp_dir("availability");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/swift/availability.c");
    fs::write(
        dir.join("main.c"),
        "#include <stdio.h>
         struct version { unsigned int platform, version; };
         int __isPlatformVersionAtLeast(unsigned, unsigned, unsigned, unsigned);
         _Bool _availability_version_check(unsigned count, const struct version *it) {
             printf(\"%u %u %x\\n\", count, it->platform, it->version);
             return it->version <= 0x110200;
         }
         int main(void) {
             printf(\"%d\\n\", __isPlatformVersionAtLeast(2, 15, 4, 1));
             printf(\"%d\\n\", __isPlatformVersionAtLeast(7, 26, 0, 0));
         }",
    )
    .unwrap();
    let program = dir.join("main");
    run(Command::new("clang")
        .arg(source)
        .arg(dir.join("main.c"))
        .arg("-o")
        .arg(&program));
    assert_eq!(
        run(&mut Command::new(program)),
        "1 2 f0401\n1\n1 7 1a0000\n0\n"
    );
}

#[cfg(target_os = "linux")]
mod linux {
    use super::{run, temp_dir};
    use paron::command::{BuildTarget, ObjcRuntime, Toolchain};
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn target(triple: &str, sdk: &Path) -> BuildTarget {
        BuildTarget {
            triple: triple.to_string(),
            sdk_path: Some(sdk.to_path_buf()),
            objc_runtime: ObjcRuntime::default(),
        }
    }

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/SwiftMacros")
    }

    /// A `swiftc` with the plugins of paron, for this machine.
    fn swiftc_with_plugins(modules: &Path) -> Command {
        let target = target("arm64-apple-ios17.0", modules);
        let adapted = paron::swift::adapt(&Toolchain::default(), &target).unwrap();
        let mut command = Command::new(&adapted.swiftc[0]);
        for pair in adapted.swiftc.windows(2) {
            if ["-load-plugin-library", "-Xfrontend"].contains(&pair[0].as_str()) {
                command.args(pair);
            }
        }
        command
            .current_dir(fixtures())
            .arg("-parse-as-library")
            .arg("-I")
            .arg(modules);
        command
    }

    /// The modules in `Stubs`, for the source files that need them.
    fn stubs(folder: &str, options: &[&str]) -> PathBuf {
        let modules = temp_dir(folder);
        for name in [
            "SwiftUICore",
            "DeveloperToolsSupport",
            "SwiftUI",
            "UIKit",
            "SwiftData",
            "_SwiftData_SwiftUI",
        ] {
            run(swiftc_with_plugins(&modules)
                .args(options)
                .args(["-emit-module", "-module-name", name, "-o"])
                .arg(modules.join(format!("{name}.swiftmodule")))
                .arg(format!("Stubs/{name}.swift")));
        }
        let overlays = modules.join("SwiftData.swiftcrossimport");
        fs::create_dir(&overlays).unwrap();
        fs::write(
            overlays.join("SwiftUI.swiftoverlay"),
            "---\nversion: 1\nmodules:\n  - name: _SwiftData_SwiftUI\n",
        )
        .unwrap();
        modules
    }

    /// The command that prints what the macros make of a source file.
    fn dump(modules: &Path, source: &Path) -> Command {
        let mut command = swiftc_with_plugins(modules);
        command
            .args(["-module-name", "m", "-package-name", "p", "-typecheck"])
            .arg(source)
            .args(["-Xfrontend", "-dump-macro-expansions"]);
        command
    }

    /// The code of each expansion in what `-dump-macro-expansions` prints, without white
    /// space: the layout depends on the version of `SwiftSyntax`. Without the names too, which
    /// have the line of a nested macro in them.
    fn expansions(dump: &str) -> Vec<String> {
        let rule = "-".repeat(30);
        let mut found = Vec::new();
        let mut lines = dump.lines();
        while let Some(line) = lines.next() {
            if line.starts_with("@__swiftmacro_") && lines.next() == Some(&rule) {
                let code = lines.by_ref().take_while(|line| *line != rule);
                let code: String = code.flat_map(str::split_whitespace).collect();
                found.push(with_sorted_json(&code));
            }
        }
        found
    }

    /// `@Animatable` writes JSON, and Apple's has the keys in another order each time.
    fn with_sorted_json(code: &str) -> String {
        let parts = code.split_once("#\"{").and_then(|(before, rest)| {
            let (json, after) = rest.split_once("}\"#")?;
            let json: serde_json::Value = serde_json::from_str(&format!("{{{json}}}")).ok()?;
            Some(format!("{before}{json}{after}"))
        });
        parts.unwrap_or_else(|| code.to_string())
    }

    fn assert_same_expansions(dump: &str, record: &str) {
        let apple = fs::read_to_string(fixtures().join(format!("{record}.expansions"))).unwrap();
        let (mut ours, apple) = (expansions(dump), expansions(&apple));
        assert!(!apple.is_empty(), "{record} has no recorded expansions");
        // Ours can have more: this compiler also prints the ones inside a `#Preview`.
        for code in apple {
            let place = ours.iter().position(|it| *it == code);
            let place = place.unwrap_or_else(|| panic!("{record}: not made: {code}"));
            ours.swap_remove(place);
        }
    }

    #[test]
    fn the_macros_make_the_code_that_apple_s_make() {
        let modules = stubs("macros", &[]);
        for name in ["State", "Entry", "Preview", "Predicate", "Model", "Query"] {
            let source = format!("{name}.swift");
            assert_same_expansions(&run(&mut dump(&modules, Path::new(&source))), name);
        }
        let dumped = run(&mut dump(&modules, Path::new("Animatable.swift")));
        assert_same_expansions(&dumped, "AnimatableValues");
        // The `Foundation` of this machine does not have the functions in this one, so the
        // compiler refuses the code. The code is what Apple's macro makes.
        let dumped = dump(&modules, Path::new("PredicateText.swift"))
            .output()
            .unwrap();
        assert_same_expansions(&String::from_utf8_lossy(&dumped.stderr), "PredicateText");
    }

    #[test]
    fn animatable_makes_pairs_for_the_versions_before_ios_26() {
        let modules = stubs("macros-pairs", &["-D", "BEFORE_IOS_26"]);
        let dumped = run(&mut dump(&modules, Path::new("Animatable.swift")));
        assert_same_expansions(&dumped, "AnimatablePairs");
    }

    /// The messages of the macros about `source`, with their lines and columns.
    fn messages(modules: &Path, source: &Path) -> BTreeSet<String> {
        let output = dump(modules, source).output().unwrap();
        let name = source.file_name().unwrap().to_str().unwrap();
        String::from_utf8_lossy(&output.stderr)
            .lines()
            .filter_map(|line| {
                let message = line.strip_prefix(name)?.strip_prefix(':')?;
                Some(message.rsplit_once(" (from macro '")?.0.to_string())
            })
            .collect()
    }

    #[test]
    fn the_macros_refuse_what_apple_s_refuse() {
        let modules = stubs("macro-errors", &[]);
        for name in ["Model", "Query", "Animatable", "Predicate"] {
            let record = fixtures().join(format!("{name}Errors.messages"));
            let apple = fs::read_to_string(record).unwrap();
            let apple: BTreeSet<_> = apple.lines().map(String::from).collect();
            assert!(!apple.is_empty(), "{name}Errors has no recorded messages");
            let source = format!("{name}Errors.swift");
            assert_eq!(messages(&modules, Path::new(&source)), apple, "{source}");
        }
    }

    /// Apple's plugin stops working for these, so there is nothing to compare with.
    #[test]
    fn a_unique_constraint_through_an_optional_is_an_error() {
        let modules = stubs("macro-optional", &[]);
        let source = modules.join("main.swift");
        fs::write(
            &source,
            "import SwiftData
struct Place: Codable { var x = 1 }
@Model final class A {
    #Unique<A>([\\.place?.x], [\\.place!.x])
    var place: Place?
    init() {}
}",
        )
        .unwrap();
        let output = dump(&modules, &source).output().unwrap();
        let output = String::from_utf8_lossy(&output.stderr);
        for path in ["\\.place?.x", "\\.place!.x"] {
            let message = format!("An unsupported keypath got past compilation for '{path}'");
            assert!(output.contains(&message), "{output}");
        }
    }

    #[test]
    fn the_compiler_reads_the_headers_of_the_sdk() {
        let sdk = temp_dir("shims").join("iPhoneOS.sdk");
        let shims = sdk.join("usr/lib/swift/shims");
        fs::create_dir_all(&shims).unwrap();
        fs::write(
            shims.join("module.modulemap"),
            "module SwiftShims { header \"Shims.h\" }",
        )
        .unwrap();
        // `stddef.h` is a header of clang, which must still be there.
        fs::write(
            shims.join("Shims.h"),
            "#include <stddef.h>\nstruct OnlyInThisSdk { size_t it; };",
        )
        .unwrap();
        let source = sdk.with_file_name("main.swift");
        fs::write(
            &source,
            "import SwiftShims\nfunc f(_: SwiftShims.OnlyInThisSdk) {}",
        )
        .unwrap();

        let target = target("arm64-apple-ios17.0", &sdk);
        let adapted = paron::swift::adapt(&Toolchain::default(), &target).unwrap();
        let again = paron::swift::adapt(&adapted, &target).unwrap();
        assert_eq!(adapted.swiftc, again.swiftc);
        run(Command::new(&adapted.swiftc[0])
            .args(&adapted.swiftc[1..])
            .args(["-target", &target.triple, "-parse-stdlib", "-typecheck"])
            .arg("-sdk")
            .arg(&sdk)
            .arg(&source));
    }

    #[test]
    fn an_availability_check_links_for_a_device_and_a_simulator() {
        let dir = temp_dir("runtime");
        let sdk = dir.join("iPhoneOS.sdk");
        fs::create_dir_all(sdk.join("usr/lib")).unwrap();
        fs::write(
            sdk.join("usr/lib/libSystem.tbd"),
            "--- !tapi-tbd
tbd-version: 4
targets: [ arm64-ios, arm64-ios-simulator ]
install-name: '/usr/lib/libSystem.B.dylib'
exports:
  - targets: [ arm64-ios, arm64-ios-simulator ]
    symbols: [ __availability_version_check, dyld_stub_binder ]
...
",
        )
        .unwrap();
        fs::write(
            dir.join("main.c"),
            "int main(void) { if (__builtin_available(iOS 26, *)) return 0; return 1; }",
        )
        .unwrap();
        for triple in ["arm64-apple-ios17.0", "arm64-apple-ios17.0-simulator"] {
            let target = target(triple, &sdk);
            let library = paron::swift::runtime_library(&Toolchain::default(), &target, &dir)
                .unwrap()
                .expect("Linux needs the library");
            let program = dir.join(triple);
            run(Command::new("clang")
                .args(["-target", triple, "-fuse-ld=lld", "-isysroot"])
                .arg(&sdk)
                .arg(format!(
                    "-B{}",
                    paron::ios::find_macho_linker().unwrap().display()
                ))
                .arg(dir.join("main.c"))
                .arg(library)
                .arg("-o")
                .arg(&program));
            assert_eq!(fs::read(program).unwrap()[..4], [0xcf, 0xfa, 0xed, 0xfe]);
        }
    }

    #[test]
    fn swift_for_an_old_ios_is_refused_with_the_reason() {
        let sdk = temp_dir("old_ios");
        let adapt = |triple: &str| {
            let error = paron::swift::adapt(&Toolchain::default(), &target(triple, &sdk));
            error.err().unwrap_or_default()
        };
        let message = adapt("arm64-apple-ios12.1");
        assert!(
            message.contains("the deployment target is 12.1"),
            "{message}"
        );
        assert!(!adapt("arm64-apple-ios12.2").contains("the deployment target"));
    }

    #[test]
    fn an_app_for_the_first_versions_of_ios_15_needs_a_library_of_xcode() {
        let sdk = temp_dir("compatibility");
        let check = |triple: &str| paron::swift::check_compatibility(&target(triple, &sdk));
        let message = check("arm64-apple-ios15.0").unwrap_err();
        assert!(message.contains("libswiftCompatibility56.a"), "{message}");
        assert_eq!(check("arm64-apple-ios15.4"), Ok(()));

        fs::create_dir_all(sdk.join("usr/lib/swift")).unwrap();
        fs::write(sdk.join("usr/lib/swift/libswiftCompatibility56.a"), "").unwrap();
        assert_eq!(check("arm64-apple-ios15.0"), Ok(()));
    }
}
