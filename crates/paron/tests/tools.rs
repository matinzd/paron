//! The tools that `paron tools` writes, called as the scripts of a project call them.

use std::fs;
use std::os::unix::fs::PermissionsExt;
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

    // Scripts find the `cc` that Swift Build calls for an `Info.plist`. Only that call has a target.
    for name in ["cc", "clang"] {
        fs::remove_file(folder.join(name)).unwrap_or_default();
        let script = format!("#!/bin/sh\necho {name} \"$@\"\n");
        fs::write(folder.join(name), script).unwrap();
        fs::set_permissions(folder.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let (other, _) = tools("no_sdk_other");
    // The path of the toolchain can have a symbolic link in it.
    let link = folder.join("link");
    std::os::unix::fs::symlink(&bin, &link).unwrap();
    let compilers = bin.with_file_name("compilers");
    let path = std::env::join_paths([&bin, &link, &compilers, &other, &folder]).unwrap();
    let cc = |args: &[&str]| output(Command::new(link.join("cc")).args(args).env("PATH", &path));
    assert_eq!(cc(&["a.c", "-o", "a"]), "cc a.c -o a");
    assert_eq!(cc(&["-E", "-target", "arm64"]), "clang -E -target arm64");
    let compiled = output(
        Command::new(compilers.join("cc"))
            .arg("a.c")
            .env("PATH", &path),
    );
    assert!(compiled.starts_with("clang --target="), "{compiled}");

    // In a build, the variable has the SDK of the app, for which no program runs here.
    let mut variables = Command::new(bin.join("xcrun"));
    variables.args(["--sdk", "macosx", "env"]);
    let variables = output(as_in_a_build(&mut variables));
    let sdk = variables.lines().find(|it| it.starts_with("SDKROOT="));
    assert!(
        !sdk.is_some_and(|it| it.contains("iPhoneOS")),
        "{variables}"
    );
    assert!(!variables.contains("PLATFORM_FOLDERS"), "{variables}");
    // A Mac has the SDK of macOS, and the open compiler needs it.
    let on_a_mac = cfg!(target_os = "macos");
    assert_eq!(sdk.is_some(), on_a_mac, "{variables}");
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
        ("iphoneos", IosSdk::discover(None).unwrap(), 2),
        (
            "iphonesimulator",
            IosSdk::discover_simulator(None).unwrap(),
            7,
        ),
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
    if IosSdk::discover_simulator(None).unwrap().is_some() && has_linker() {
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
        .unwrap()
        .or_else(|| IosSdk::discover_simulator(None).unwrap())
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

/// `scripts/record-plist-buddy.sh` makes the results with the program of a Mac.
#[test]
fn plist_buddy_answers_as_the_one_of_a_mac() {
    let (tools, work) = tools("plist_buddy");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/PlistBuddy");
    let read = |name: &str| fs::read_to_string(fixtures.join(name)).unwrap();
    let (commands, results) = (read("commands.txt"), read("results.txt"));
    let mut wrong = Vec::new();
    for line in commands.lines() {
        for file in fs::read_dir(&fixtures).unwrap() {
            let file = file.unwrap();
            fs::copy(file.path(), work.join(file.file_name())).unwrap();
        }
        let _ = fs::remove_file(work.join("new.plist"));
        let (way, commands) = line
            .strip_prefix('[')
            .and_then(|it| it.split_once("] "))
            .unwrap_or(("app.plist", line));
        let file = match way {
            "xml" | "input" => "app.plist",
            "new" => "new.plist",
            file => file,
        };
        let commands = commands.split(" | ");
        let mut buddy = Command::new(tools.join("PlistBuddy"));
        buddy.current_dir(&work);
        fs::write(work.join("input"), "").unwrap();
        if way == "input" {
            let lines: String = commands.map(|it| format!("{it}\n")).collect();
            fs::write(work.join("input"), lines).unwrap();
        } else {
            buddy.args((way == "xml").then_some("-x"));
            buddy.args(commands.flat_map(|it| ["-c", it]));
        }
        let input = fs::File::open(work.join("input")).unwrap();
        let output = buddy.arg(file).stdin(input).output().unwrap();
        let mut found = format!("### {line}\n");
        found += &String::from_utf8_lossy(&output.stdout);
        found += &String::from_utf8_lossy(&output.stderr);
        found += &format!("exit {}\n", output.status.code().unwrap());
        let written = fs::read_to_string(work.join(file)).unwrap_or_default();
        if fs::read_to_string(fixtures.join(file)).unwrap_or_default() != written {
            found += &written;
        }
        let expected = results.split("### ").find(|it| {
            it.strip_prefix(line)
                .is_some_and(|rest| rest.starts_with('\n'))
        });
        let expected = format!("### {}", expected.expect("has a result"));
        if found != expected {
            wrong.push(format!("{found}--- instead of\n{expected}"));
        }
    }
    assert!(commands.lines().count() > 200);
    let help = Command::new(tools.join("PlistBuddy")).arg("-h").output();
    assert_eq!(help.unwrap().status.code(), Some(1));
    assert!(
        wrong.is_empty(),
        "{} are wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// `scripts/record-genstrings.sh` makes the results with the program of a Mac.
#[test]
fn genstrings_finds_the_texts_that_the_one_of_a_mac_finds() {
    let (tools, work) = tools("genstrings");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/genstrings");
    let read = |name: &str| fs::read_to_string(fixtures.join(name)).unwrap();
    let mut found = String::new();
    for line in read("commands.txt").lines() {
        fs::remove_dir_all(&work).unwrap();
        fs::create_dir(&work).unwrap();
        for file in fs::read_dir(&fixtures).unwrap() {
            let file = file.unwrap();
            fs::copy(file.path(), work.join(file.file_name())).unwrap();
        }
        let mut genstrings = Command::new(tools.join("genstrings"));
        genstrings.current_dir(&work).args(line.split(' '));
        let output = genstrings.output().unwrap();
        found += &format!("### {line}\n");
        found += &String::from_utf8_lossy(&output.stderr);
        found += &format!("exit {}\n", output.status.code().unwrap());
        let files = fs::read_dir(&work).unwrap().map(|it| it.unwrap().path());
        let mut files: Vec<_> = files
            .filter(|it| it.extension().is_some_and(|it| it == "strings"))
            .collect();
        files.sort();
        for file in files {
            let bytes = fs::read(&file).unwrap();
            let is_big_endian = bytes.starts_with(&[0xfe, 0xff]);
            let units = bytes[2..].chunks(2).map(|it| match is_big_endian {
                true => u16::from_be_bytes(it.try_into().unwrap()),
                false => u16::from_le_bytes(it.try_into().unwrap()),
            });
            let text = String::from_utf16(&units.collect::<Vec<_>>()).unwrap();
            let name = file.file_name().unwrap().to_str().unwrap();
            found += &format!("== {name} {:02x}{:02x}\n{text}", bytes[0], bytes[1]);
        }
    }
    let expected = read("results.txt");
    for (found, expected) in found.split("### ").zip(expected.split("### ")) {
        assert_eq!(found, expected);
    }
    assert_eq!(found.len(), expected.len());
}
