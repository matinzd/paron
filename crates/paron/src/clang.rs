//! What Apple's clang does without being asked, and the clang of swift.org only with an option.

/// The options for every file, also for the clang inside the Swift compiler.
pub const OPTIONS: [&str; 4] = [
    // Functions get their names and arguments by the rules of clang 4. By the newest rules, a call
    // of a library from Xcode does not find a function, or gives it the wrong arguments.
    "-fclang-abi-compat=4.0",
    // A C++ function that ends without its `return` goes back to its caller, and does not stop the
    // app.
    "-fno-strict-return",
    // A cast to a final class compares the names of the classes. Two libraries of an app can each
    // have their own table for the same class, and the open clang compares these.
    "-fno-assume-unique-vtables",
    // `delete` calls the function that an app can replace, without the size.
    "-fno-sized-deallocation",
];

/// Two C files can declare the same variable without a value, and share it. An app asks clang to
/// refuse that with `GCC_NO_COMMON_BLOCKS`.
pub const COMMON: &str = "-fcommon";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::swift::programs_and_libraries;
    use std::path::Path;
    use std::process::Command;

    /// What the clang of the Swift toolchain makes of a file, in its own language.
    fn made(file: &Path, options: &[&str]) -> String {
        let (programs, _) = programs_and_libraries(&["swiftc".to_string()]).unwrap();
        let output = Command::new(programs.join("clang"))
            .args(OPTIONS)
            .args([COMMON, "-target", "arm64-apple-ios15.0", "-S", "-emit-llvm"])
            .args(["-isysroot", "/", "-w", "-o", "-"])
            .args(options)
            .arg(file)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    /// `scripts/record-cxx-abi.sh` makes the same list with the clang of Xcode.
    #[test]
    fn functions_have_the_names_and_arguments_of_apples_clang() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/CxxAbi");
        let options = ["-std=c++20", "-Xclang", "-no-enable-noundef-analysis"];
        let text = made(&folder.join("Functions.cpp"), &options);
        let functions: Vec<_> = text
            .lines()
            .filter(|it| it.starts_with("declare ") || it.starts_with("define "))
            .collect();
        let recorded = std::fs::read_to_string(folder.join("Functions.txt")).unwrap();
        assert_eq!(functions, recorded.lines().collect::<Vec<_>>());
    }

    /// The clang of Xcode passes this without the options.
    #[test]
    fn code_does_what_it_does_with_apples_clang() {
        let folder = std::env::temp_dir().join(format!("paron_clang_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for (name, code, has, has_not) in [
            (
                "common.c",
                "int shared;",
                "@shared = common ",
                "@shared = global",
            ),
            (
                "return.cpp",
                "int find(int x) { x++; }",
                "ret i32",
                "unreachable",
            ),
            (
                "cast.cpp",
                "struct Base { virtual ~Base(); };
                 struct Last final : Base { virtual void own(); };
                 Last *cast(Base *base) { return dynamic_cast<Last *>(base); }",
                "@__dynamic_cast",
                "@_ZTV4Last",
            ),
            (
                "delete.cpp",
                "void remove(int *number) { delete number; }",
                "@_ZdlPv(",
                "@_ZdlPvm(",
            ),
        ] {
            let file = folder.join(name);
            std::fs::write(&file, code).unwrap();
            let text = made(&file, &["-O1"]);
            assert!(text.contains(has) && !text.contains(has_not), "{text}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
