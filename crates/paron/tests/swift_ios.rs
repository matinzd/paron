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

/// The expected numbers are the ones of a program that Xcode compiled.
#[test]
fn complex_numbers_are_divided_as_in_an_app_from_xcode() {
    let dir = temp_dir("complex");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/swift/complex/complex.c");
    // Other names, or the library of the compiler could answer.
    let source = fs::read_to_string(source).unwrap();
    fs::write(
        dir.join("complex.c"),
        source.replace("(__div", "(paron_div"),
    )
    .unwrap();
    fs::write(
        dir.join("main.c"),
        "#include <math.h>
         #include <stdio.h>
         float _Complex paron_divsc3(float, float, float, float);
         double _Complex paron_divdc3(double, double, double, double);
         int main(void) {
             double values[][4] = {
                 {1, 2, 3, -1}, {5, 0, 0, 1e-30}, {0x1p100, -0x1p100, 0x1p100, 0x1.8p101},
                 {1, -2, 0, 0}, {INFINITY, 1, 2, -3}, {3, 4, INFINITY, NAN}, {NAN, 1, 2, NAN},
                 {INFINITY, INFINITY, 1, 0}, {INFINITY, 1, INFINITY, 1}, {1, 2, -0.0, 0},
             };
             for (int i = 0; i < 10; i++) {
                 double *it = values[i];
                 float _Complex x = paron_divsc3(it[0], it[1], it[2], it[3]);
                 double _Complex y = paron_divdc3(it[0], it[1], it[2], it[3]);
                 printf(\"%a %a %a %a\\n\", __real__ x, __imag__ x, __real__ y, __imag__ y);
             }
         }",
    )
    .unwrap();
    let program = dir.join("main");
    run(Command::new("clang")
        .args(["-Os", "-o"])
        .arg(&program)
        .args([dir.join("complex.c"), dir.join("main.c")])
        .arg("-lm"));
    assert_eq!(
        run(&mut Command::new(program)).replace("-nan", "nan"),
        "0x1.99999ap-4 0x1.666666p-1 0x1.999999999999ap-4 0x1.6666666666666p-1
0x0p+0 -0x1.f8defap+101 0x0p+0 -0x1.f8def8808b024p+101
-0x1.99999ap-3 -0x1.99999ap-2 -0x1.999999999999ap-3 -0x1.999999999999ap-2
inf -inf inf -inf
inf inf inf inf
0x0p+0 0x0p+0 0x0p+0 0x0p+0
nan nan nan nan
inf inf inf inf
nan nan nan nan
-inf -inf -inf -inf
"
    );
}

#[cfg(target_os = "linux")]
mod linux {
    use super::{run, temp_dir};
    use paron::swift::{BuildTarget, Toolchain, cxx, resources_and_arguments};
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn target(triple: &str, sdk: &Path) -> BuildTarget {
        BuildTarget {
            triple: triple.to_string(),
            sdk: sdk.to_path_buf(),
        }
    }

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/SwiftMacros")
    }

    /// A `swiftc` with the plugins of paron, for this machine.
    fn swiftc_with_plugins(modules: &Path) -> Command {
        let (_, arguments) = resources_and_arguments(&["swiftc".to_string()]).unwrap();
        let mut command = Command::new("swiftc");
        for pair in arguments.windows(2) {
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
            "CoreSpotlight",
            "AppIntents",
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
        for name in [
            "State",
            "Entry",
            "Preview",
            "Predicate",
            "Model",
            "Query",
            "EntityProperty",
            "UnionValue",
            "Schema",
        ] {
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
                let of_macro = message.rsplit_once(" (from macro '").map(|it| it.0);
                // The compiler has a message of its own for a macro that makes nothing.
                let of_compiler = message.contains(" error: expansion of macro ");
                let found = of_macro.or_else(|| of_compiler.then_some(message))?;
                Some(found.to_string())
            })
            .collect()
    }

    #[test]
    fn the_macros_refuse_what_apple_s_refuse() {
        let modules = stubs("macro-errors", &[]);
        for name in [
            "Model",
            "Query",
            "Animatable",
            "Predicate",
            "EntityProperty",
            "UnionValue",
            "Schema",
        ] {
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
            let message = format!("#Unique takes only names of properties, and not '{path}'");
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

        let (resources, arguments) = resources_and_arguments(&["swiftc".to_string()]).unwrap();
        run(Command::new("swiftc")
            .arg("-resource-dir")
            .arg(resources)
            .args(arguments)
            .args(["-target", "arm64-apple-ios17.0"])
            .args(["-parse-stdlib", "-typecheck", "-sdk"])
            .arg(&sdk)
            .arg(&source));
    }

    /// The source here has to be the one of the toolchain: `scripts/update-cxx-modules.sh`.
    #[test]
    fn the_modules_for_cxx_are_the_ones_of_the_toolchain() {
        let swiftc = ["swiftc".to_string()];
        let info = run(Command::new("swiftc").arg("-print-target-info"));
        let info: serde_json::Value = serde_json::from_str(&info).unwrap();
        let toolchain = info["paths"]["runtimeResourcePath"].as_str().unwrap();
        let folder = temp_dir("cxx");
        // Without the version of the compiler and its arguments.
        let declarations = |file: &Path| -> Vec<String> {
            let text = fs::read_to_string(file).unwrap();
            let lines = text.lines().filter(|it| !it.starts_with("//"));
            lines.map(String::from).collect()
        };
        for module in &cxx::MODULES {
            cxx::compile(&swiftc, module, &[], &folder).unwrap();
            let name = module.name;
            let modules = format!("{toolchain}/linux/{name}.swiftmodule");
            let files = fs::read_dir(modules).unwrap().map(|it| it.unwrap().path());
            let is_public = |it: &PathBuf| {
                let name = it.to_string_lossy();
                name.ends_with(".swiftinterface") && !name.ends_with(".private.swiftinterface")
            };
            let expected = declarations(&files.into_iter().find(is_public).unwrap());
            let ours = declarations(&folder.join(format!("{name}.swiftinterface")));
            assert!(ours.len() > 100, "{name}");
            for (line, (ours, expected)) in ours.iter().zip(&expected).enumerate() {
                assert_eq!(ours, expected, "{name}, line {}", line + 1);
            }
            assert_eq!(ours.len(), expected.len(), "{name}");
        }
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
    symbols: [ __availability_version_check, _logb, _logbf, _scalbn, _scalbnf, dyld_stub_binder ]
...
",
        )
        .unwrap();
        fs::write(
            dir.join("main.c"),
            "float _Complex divide(float _Complex a, float _Complex b) { return a / b; }
             double _Complex divide2(double _Complex a, double _Complex b) { return a / b; }
             int main(void) { if (__builtin_available(iOS 26, *)) return 0; return 1; }",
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
