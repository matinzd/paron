//! The tools that `paron tools` writes, called as the scripts of a project call them.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use paron::ios::{IosSdk, find_macho_linker};
use paron::sign::architectures_of;

/// The folder of the tools, and an empty one to work in.
fn tools(name: &str) -> (PathBuf, PathBuf) {
    let folder = std::env::temp_dir().join(format!("paron_tools_{name}"));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("work")).unwrap();
    let paron = Command::new(env!("CARGO_BIN_EXE_paron"))
        .arg("tools")
        .arg(&folder)
        .status();
    assert!(paron.unwrap().success());
    (
        folder.join("Paron.xctoolchain/usr/bin"),
        folder.join("work"),
    )
}

fn output(command: &mut Command) -> String {
    let output = command.output().unwrap();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{command:?}: {errors}");
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

/// The number of the system in `LC_BUILD_VERSION`, for a file with one architecture.
fn system_of(program: &Path) -> u32 {
    const BUILD_VERSION: u32 = 0x32;
    let data = fs::read(program).unwrap();
    let number = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap());
    let mut at = 32;
    // The header says how many commands there are.
    for _ in 0..number(16) {
        if number(at) == BUILD_VERSION {
            return number(at + 8);
        }
        at += number(at + 4) as usize;
    }
    panic!("{} does not say its system", program.display());
}

/// Whether there is a linker for iOS. On a Mac, `scripts/tools-of-linux.sh` puts one on the `PATH`.
/// The one of a Swift toolchain does not link for the simulator.
fn has_linker() -> bool {
    let on_path = Command::new("ld64.lld").arg("--version").output();
    find_macho_linker().is_some()
        || on_path.is_ok_and(|it| !String::from_utf8_lossy(&it.stdout).contains("swiftlang"))
}

fn as_in_a_build(command: &mut Command) -> &mut Command {
    command
        .env("SDKROOT", "/iPhoneOS.sdk")
        .env("TOOLCHAINS", "paron.tools")
        .env("XCODE_EXTRA_PLATFORM_FOLDERS", "/platforms")
        .env("XCODE_ONLY_EXTRA_PLATFORM_FOLDERS", "YES")
        // On a new Mac, Apple's `xcrun` has nothing in its cache.
        .env("xcrun_nocache", "1")
}

/// Without an SDK, or with the one of macOS, a script wants a program for this computer. That needs
/// neither an SDK nor a linker.
#[test]
fn a_script_without_an_sdk_gets_the_compiler_of_the_computer() {
    let (bin, _) = tools("no_sdk");
    let toolchain = bin.ancestors().nth(2).unwrap();
    // Any program with the name will do, so that a computer without a compiler has one too.
    let folder = toolchain.with_file_name("own");
    fs::create_dir(&folder).unwrap();
    fs::copy(bin.join("xcrun"), folder.join("cc")).unwrap();
    let mut without = Command::new(bin.join("xcrun"));
    without.args(["--find", "cc"]).env_remove("SDKROOT");
    let mut for_a_mac = Command::new(bin.join("xcrun"));
    for_a_mac.args(["--sdk", "macosx", "--find", "cc"]);
    for command in [&mut without, &mut for_a_mac] {
        let found = output(command.env("PATH", &folder));
        assert_eq!(Path::new(&found), folder.join("cc"));
    }

    // In a build, the variable has the SDK of the app, for which no program runs here.
    let mut variables = Command::new(bin.join("xcrun"));
    variables.args(["--sdk", "macosx", "env"]);
    let variables = output(as_in_a_build(&mut variables));
    assert!(!variables.contains("iPhoneOS.sdk"), "{variables}");
    assert!(!variables.contains("PLATFORM_FOLDERS"), "{variables}");
    // A Mac has the SDK of macOS, and the open compiler needs it.
    let on_a_mac = cfg!(target_os = "macos");
    assert_eq!(variables.contains("SDKROOT="), on_a_mac, "{variables}");
}

/// The open compiler takes the first `ld` on the `PATH`, which is Paron's in a build.
#[cfg(target_os = "macos")]
#[test]
fn a_script_links_a_program_for_this_mac() {
    let (bin, work) = tools("for_this_mac");
    fs::write(work.join("a.c"), "int main(void) { return 0; }").unwrap();
    let mut compile = Command::new(bin.join("xcrun"));
    compile.args(["--sdk", "macosx", "cc", "a.c", "-o", "a", "-B"]);
    output(as_in_a_build(compile.arg(&bin)).current_dir(&work));
    output(&mut Command::new(work.join("a")));

    // Swift Build starts the linker with the variables of a build, but not the one of a script.
    let sdk = Command::new("/usr/bin/xcrun")
        .args(["--sdk", "macosx", "--show-sdk-path"])
        .output()
        .unwrap();
    let sdk = String::from_utf8(sdk.stdout).unwrap();
    let mut compile = Command::new("/usr/bin/cc");
    output(compile.args(["-c", "a.c", "-o", "a.o"]).current_dir(&work));
    let mut link = Command::new(bin.join("ld"));
    link.args(["-platform_version", "macos", "14.0", "14.0"]);
    link.args(["-arch", "arm64", "-syslibroot", sdk.trim(), "-lSystem"]);
    link.args(["a.o", "-o", "b"]);
    as_in_a_build(&mut link).env_remove("SDKROOT");
    output(link.current_dir(&work));
    output(&mut Command::new(work.join("b")));

    // A script can start any program of the Mac, also with the SDK of the app.
    let mut git = Command::new(bin.join("xcrun"));
    git.args(["--sdk", "iphoneos", "git", "--version"]);
    assert!(output(as_in_a_build(&mut git)).starts_with("git version"));
}

#[test]
fn a_script_compiles_for_the_sdk_that_it_names() {
    let sdks = [
        ("iphoneos", IosSdk::discover(None), 2),
        ("iphonesimulator", IosSdk::discover_simulator(None), 7),
    ];
    let (bin, work) = tools("compile");
    let run = |tool: &Path, args: &[&str]| {
        let mut command = Command::new(tool);
        // In a build, this names an SDK.
        output(command.args(args).current_dir(&work).env_remove("SDKROOT"))
    };
    let xcrun = |args: &[&str]| run(&bin.join("xcrun"), args);
    fs::write(work.join("a.c"), "int main(void) { return 0; }").unwrap();
    fs::write(
        work.join("a.cpp"),
        "#include <string>\nint main() { return (int)std::string().size(); }",
    )
    .unwrap();
    for (name, sdk, system) in sdks {
        if sdk.is_none() || !has_linker() {
            eprintln!("skipping: no SDK {name}, or no linker");
            continue;
        }
        // As the script for glog in React Native, which keeps both for a `configure`.
        let compiler = PathBuf::from(xcrun(&["-find", "-sdk", name, "cc"]));
        // On a Mac, the compiler of Xcode would also build for the right system.
        assert!(compiler.ends_with("usr/compilers/cc"), "{compiler:?}");
        let sdk = xcrun(&["-sdk", name, "--show-sdk-path"]);
        let arguments = ["-arch", "arm64", "-isysroot", &sdk];
        run(&compiler, &[&arguments[..], &["a.c", "-o", "a"]].concat());
        assert_eq!(system_of(&work.join("a")), system, "{name}");
        xcrun(&["--sdk", name, "clang++", "a.cpp", "-o", "b"]);
        assert_eq!(system_of(&work.join("b")), system, "{name}");
    }
    if IosSdk::discover_simulator(None).is_some() && has_linker() {
        // clang calls `lipo` for two of them.
        let line = "--sdk iphonesimulator clang -arch arm64 -arch x86_64 -dynamiclib a.c -o c";
        xcrun(&line.split(' ').collect::<Vec<_>>());
        let mut architectures = architectures_of(&fs::read(work.join("c")).unwrap());
        architectures.sort_unstable();
        assert_eq!(architectures, ["arm64", "x86_64"]);
        xcrun(&["lipo", "-remove", "x86_64", "-output", "c", "c"]);
        assert_eq!(
            architectures_of(&fs::read(work.join("c")).unwrap()),
            ["arm64"]
        );
    }
}

/// Scripts of React Native read the version of Xcode from the first line.
#[test]
fn a_script_reads_the_version_of_xcode() {
    let xcode = IosSdk::discover(None)
        .or_else(|| IosSdk::discover_simulator(None))
        .and_then(|it| it.xcode);
    let Some(xcode) = xcode else {
        eprintln!("skipping: no SDK that says from which Xcode it is");
        return;
    };
    let (bin, _) = tools("version");
    let expected = format!("Xcode {}\nBuild version {}", xcode.version, xcode.build);
    let version = output(Command::new(bin.join("xcodebuild")).arg("-version"));
    assert_eq!(version, expected);
    let version = output(Command::new(bin.join("xcrun")).args(["xcodebuild", "-version"]));
    assert_eq!(version, expected);
}
