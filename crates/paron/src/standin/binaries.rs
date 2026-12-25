//! The linker and the small tools of Xcode that work on compiled code.
//!
//! LLVM has a program for most of them. What is here is the difference: what Swift Build asks
//! for that LLVM does not know, and the tools that LLVM does not have.

use std::fs;
use std::io::{Error, ErrorKind, Read, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{dependencies, refused};
use crate::formats::plist::{Plist, parse_any};
use crate::ios;

/// The tools, by the names that Swift Build calls them.
pub(super) const TOOLS: &[&str] = &[
    "appintentsmetadataprocessor",
    "appintentsnltrainingprocessor",
    "appshortcutstringsprocessor",
    "bitcode_strip",
    "copypng",
    "dsymutil",
    "embeddedBinaryValidationUtility",
    "ld",
    "libtool",
    "lipo",
    "strip",
];

/// Do what the tool does, and return the exit status.
pub(super) fn run(tool: &str, args: &[String]) -> Result<i32> {
    match tool {
        "appintentsmetadataprocessor" => look_for_intents(args),
        // These two read what the one above writes, so its warning is enough.
        "appintentsnltrainingprocessor" | "appshortcutstringsprocessor" => Ok(0),
        // Swift Build writes the file first, which LLVM does not take.
        "bitcode_strip" => match args {
            [file, remove, output @ ..] if remove == "-r" => {
                let args = [&[remove.clone(), file.clone()], output].concat();
                run_llvm("llvm-bitcode-strip", &args)
            }
            _ => Err(refused(format!("this call is not supported: {args:?}"))),
        },
        "copypng" => copy_picture(args),
        "embeddedBinaryValidationUtility" => check_embedded(args),
        "ld" => link(args),
        // Swift Build wants a version in this form, and chooses some options by it.
        "libtool" if args == ["-V"] => {
            println!("Apple Inc. version cctools-1040");
            Ok(0)
        }
        "libtool" => run_llvm("llvm-libtool-darwin", args),
        "lipo" => run_llvm("llvm-lipo", args),
        "strip" => run_llvm("llvm-strip", &strip_options(args)?),
        _ => run_llvm(tool, args),
    }
}

/// Run a tool of LLVM that is beside the linker, or else on the `PATH`.
fn run_llvm(name: &str, args: &[String]) -> Result<i32> {
    // The folder of this program may be on the `PATH`, with a tool of the same name.
    let own = std::env::current_exe()?;
    let path = std::env::var_os("PATH").unwrap_or_default();
    let program = ios::find_macho_linker()
        .into_iter()
        .chain(std::env::split_paths(&path).filter(|folder| Some(folder.as_path()) != own.parent()))
        .map(|folder| folder.join(name))
        .find(|program| program.is_file())
        .ok_or_else(|| {
            let message = format!("there is no {name}: install LLVM, for example llvm-21");
            Error::new(ErrorKind::NotFound, message)
        })?;
    let status = Command::new(program).args(args).status()?;
    Ok(status.code().unwrap_or(1))
}

/// `copypng <options> <picture> <copy>`. The options make the file smaller, and iOS also
/// reads one that is not.
fn copy_picture(args: &[String]) -> Result<i32> {
    let known = ["-compress", "-strip-PNG-text"];
    let mut files = args.iter().filter(|arg| !known.contains(&arg.as_str()));
    match (files.next(), files.next(), files.next()) {
        (Some(from), Some(to), None) if !from.starts_with('-') => fs::copy(from, to).map(|_| 0),
        _ => Err(refused(format!("this call is not supported: {args:?}"))),
    }
}

/// The options of Apple's `strip` as `llvm-strip` has them.
fn strip_options(args: &[String]) -> Result<Vec<String>> {
    let mut options = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let letters = arg.strip_prefix('-').filter(|it| !it.is_empty());
        match (arg.as_str(), letters) {
            // LLVM has no information about atoms.
            ("-no_atom_info", _) => {}
            ("-o", _) => options.extend([arg.clone(), value(arg, &mut args)?.clone()]),
            // LLVM always keeps what `u` and `r` ask to keep. Projects write `-rSTx`.
            (_, Some(letters)) if letters.chars().all(|it| "DSTXurx".contains(it)) => {
                let letters = letters.chars().filter(|it| !"ur".contains(*it));
                options.extend(letters.map(|it| format!("-{it}")));
            }
            // Some letters mean something else to LLVM, such as `-s`.
            (_, Some(_)) => return Err(refused(format!("the option {arg} is not supported"))),
            _ => options.push(arg.clone()),
        }
    }
    Ok(options)
}

/// `appintentsmetadataprocessor … --source-file-list <file>`: Apple's tool describes the App
/// Intents of a target. This only says that they are not described.
fn look_for_intents(args: &[String]) -> Result<i32> {
    let mut args = args.iter();
    let Some(list) = args
        .find(|arg| *arg == "--source-file-list")
        .and_then(|_| args.next())
    else {
        return Err(refused("there is no list of the files".to_string()));
    };
    for file in fs::read_to_string(list)?.lines() {
        let code = String::from_utf8_lossy(&fs::read(file)?).into_owned();
        let has_intents = code.lines().any(|line| {
            let line = line.split("//").next().unwrap_or_default();
            line.trim_end().ends_with("import AppIntents")
        });
        if has_intents {
            println!(
                "{file}: warning: App Intents are not supported: Siri, Shortcuts and the \
                 configuration of a widget do not find the ones of this app"
            );
            break;
        }
    }
    Ok(0)
}

/// `embeddedBinaryValidationUtility <extension> -info-plist-path <of the app>`: compare the
/// identifiers and the versions, with the words of Apple's tool.
fn check_embedded(args: &[String]) -> Result<i32> {
    let [extension, option, app] = args else {
        return Err(refused(format!("this call is not supported: {args:?}")));
    };
    if option != "-info-plist-path" {
        return Err(refused(format!("the option {option} is not supported")));
    }
    let read = |path: &Path| {
        parse_any(&fs::read(path)?).map_err(|error| Error::new(ErrorKind::InvalidData, error))
    };
    let (child, parent) = (
        read(&Path::new(extension).join("Info.plist"))?,
        read(Path::new(app))?,
    );
    let value = |info: &Plist, key: &str| match info {
        Plist::Dict(info) => info.get(key)?.as_str_value().map(str::to_string),
        _ => None,
    };
    let key = "CFBundleIdentifier";
    let (id, prefix) = (value(&child, key), value(&parent, key).unwrap_or_default());
    if !id.as_ref().is_some_and(|id| id.starts_with(&prefix)) {
        eprintln!(
            "error: Embedded binary's bundle identifier is not prefixed with the parent app's \
             bundle identifier.\n\n\t\tEmbedded Binary Bundle Identifier:\t{}\n\t\tParent App \
             Bundle Identifier:\t\t{prefix}\n",
            id.as_deref().unwrap_or("(null)")
        );
        return Ok(1);
    }
    for key in ["CFBundleVersion", "CFBundleShortVersionString"] {
        let [child, parent] = [&child, &parent].map(|info| {
            value(info, key).map_or("(null)".to_string(), |version| format!("('{version}')"))
        });
        if child != parent {
            eprintln!(
                "warning: The {key} of an app extension {child} must match that of its \
                 containing parent app {parent}."
            );
            // Apple's tool stops at the first difference.
            break;
        }
    }
    Ok(0)
}

/// `ld`: link with the linker of LLVM, or join object files into one with `-r`.
fn link(args: &[String]) -> Result<i32> {
    let args = with_response_files(args)?;
    if args.iter().any(|arg| arg == "-r") {
        return join(&args);
    }
    run_llvm("ld64.lld", &link_options(&args)?)
}

/// Take the arguments out of the `@files` that clang writes when there are many.
fn with_response_files(args: &[String]) -> Result<Vec<String>> {
    let mut all = Vec::new();
    for arg in args {
        let Some(file) = arg.strip_prefix('@').filter(|it| Path::new(it).is_file()) else {
            all.push(arg.clone());
            continue;
        };
        // Every argument is in quotes, with a backslash before a quote and a backslash.
        let text = fs::read_to_string(file)?;
        let (mut quoted, mut chars) = (false, text.chars());
        while let Some(char) = chars.next() {
            match char {
                '"' => {
                    quoted = !quoted;
                    if quoted {
                        all.push(String::new());
                    }
                }
                _ if !quoted => {}
                '\\' => all.last_mut().unwrap().extend(chars.next()),
                _ => all.last_mut().unwrap().push(char),
            }
        }
    }
    Ok(all)
}

/// The value after an option.
fn value<'a>(option: &str, args: &mut impl Iterator<Item = &'a String>) -> Result<&'a String> {
    args.next()
        .ok_or_else(|| refused(format!("{option} has no value")))
}

/// The files that a `-filelist <file>` or `-filelist <file>,<folder>` names.
fn listed(list: &str) -> Result<Vec<String>> {
    let (file, folder) = match list.rsplit_once(',') {
        Some((file, folder)) if !Path::new(list).exists() => (file, Path::new(folder)),
        _ => (list, Path::new("")),
    };
    let names = fs::read_to_string(file)?;
    let names = names.lines().filter(|name| !name.is_empty());
    Ok(names
        .map(|name| folder.join(name).to_string_lossy().into_owned())
        .collect())
}

/// Whether [`join`] made this object file.
fn is_joined(path: &str) -> bool {
    let mut start = [0; 8];
    path.ends_with(".o")
        && fs::File::open(path).is_ok_and(|mut file| file.read_exact(&mut start).is_ok())
        && &start == b"!<arch>\n"
}

/// The arguments for the linker of LLVM.
fn link_options(args: &[String]) -> Result<Vec<String>> {
    let mut options = Vec::new();
    let mut args = args.iter();
    let mut sdk = None;
    let mut minimum = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            // clang writes the older options when nothing tells it the version of the linker.
            "-iphoneos_version_min" => minimum = Some(("ios", value(arg, &mut args)?)),
            "-ios_simulator_version_min" => {
                minimum = Some(("ios-simulator", value(arg, &mut args)?));
            }
            "-filelist" => {
                // Before the list: the linker does not load an archive again.
                let list = value(arg, &mut args)?;
                for file in listed(list)?.into_iter().filter(|it| is_joined(it)) {
                    options.extend(["-force_load".to_string(), file]);
                }
                options.extend([arg.clone(), list.clone()]);
            }
            "-o" | "-force_load" | "-object_path_lto" => {
                options.extend([arg.clone(), value(arg, &mut args)?.clone()]);
            }
            "-syslibroot" => {
                let folder = value(arg, &mut args)?;
                sdk = Some(folder);
                options.extend([arg.clone(), folder.clone()]);
            }
            // Without this, the linker takes only the parts that something asks for.
            file if is_joined(file) => options.extend(["-force_load".to_string(), arg.clone()]),
            _ => options.push(arg.clone()),
        }
    }
    if let Some((platform, version)) = minimum {
        let sdk = sdk.and_then(|folder| ios::IosSdk::open(Path::new(folder)));
        options.extend(["-platform_version", platform, version].map(str::to_string));
        options.push(sdk.map_or_else(|| version.clone(), |sdk| sdk.version));
    }
    Ok(options)
}

/// `ld -r`: put object files into one. The linker of LLVM can't, so this makes an archive
/// with the name of the object file, and [`link_options`] takes all of it.
fn join(args: &[String]) -> Result<i32> {
    let (mut output, mut info, mut inputs) = (None, None, Vec::new());
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-o" => output = Some(value(arg, &mut args)?),
            "-dependency_info" => info = Some(value(arg, &mut args)?),
            "-filelist" => inputs.extend(listed(value(arg, &mut args)?)?),
            file if file.ends_with(".o") => inputs.push(arg.clone()),
            // What the last link needs, and gets again.
            "-arch"
            | "-framework"
            | "-iphoneos_version_min"
            | "-ios_simulator_version_min"
            | "-lto_library"
            | "-mllvm"
            | "-objc_abi_version"
            | "-object_path_lto"
            | "-syslibroot" => {
                value(arg, &mut args)?;
            }
            "-platform_version" => {
                args.nth(2);
            }
            "-r" | "-demangle" | "-dynamic" | "-no_deduplicate" | "-w" => {}
            other if ["-F", "-L", "-l"].iter().any(|it| other.starts_with(it)) => {}
            other => {
                return Err(refused(format!(
                    "{other} is not supported together with -r"
                )));
            }
        }
    }
    let output = output.ok_or_else(|| refused("-r has no output".to_string()))?;
    // `llvm-ar` adds to an archive that is there.
    match fs::remove_file(output) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    // L takes the files out of an archive that this made earlier.
    let mut options = ["qcsDL", "--format=darwin", output]
        .map(str::to_string)
        .to_vec();
    options.extend(inputs.iter().cloned());
    let status = run_llvm("llvm-ar", &options)?;
    if let Some(info) = info {
        let inputs: Vec<&Path> = inputs.iter().map(Path::new).collect();
        let list = dependencies("ld", &inputs, &[PathBuf::from(output)]);
        fs::write(info, list)?;
    }
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty folder for one test.
    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("paron_binaries_{name}"));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|arg| arg.to_string()).collect()
    }

    #[test]
    fn the_linker_gets_joined_files_whole() {
        let out = folder("whole");
        let path = |name: &str| out.join(name).to_str().unwrap().to_string();
        fs::write(path("Kit.o"), "!<arch>\nmore").unwrap();
        fs::write(path("main.o"), "an object file").unwrap();
        fs::write(path("list"), "main.o\nKit.o\n").unwrap();
        let (kit, main) = (path("Kit.o"), path("main.o"));
        let list = format!("{},{}", path("list"), out.display());
        let options = |args: &[&str]| link_options(&strings(args)).unwrap();
        assert_eq!(options(&[&main, &kit]), [&main, "-force_load", &kit]);
        assert_eq!(options(&["-o", &kit]), ["-o", &kit]);
        assert_eq!(
            options(&["-filelist", &list]),
            ["-force_load", &kit, "-filelist", &list]
        );
    }

    #[test]
    fn the_older_options_for_the_version_become_the_new_one() {
        let sdk = folder("version");
        let settings = r#"{"DisplayName": "Simulator - iOS 27.2"}"#;
        fs::write(sdk.join("SDKSettings.json"), settings).unwrap();
        let sdk = sdk.to_str().unwrap();
        let args = ["-ios_simulator_version_min", "17.0", "-syslibroot", sdk];
        assert_eq!(
            link_options(&strings(&args)).unwrap(),
            [
                "-syslibroot",
                sdk,
                "-platform_version",
                "ios-simulator",
                "17.0",
                "27.2"
            ]
        );
        link_options(&strings(&["-iphoneos_version_min"])).unwrap_err();
    }

    #[test]
    fn arguments_come_out_of_a_response_file() {
        let file = folder("response").join("args");
        fs::write(&file, r#""-o" "a \"b\" \\c" "" "-r" "#).unwrap();
        let args = strings(&["-v", &format!("@{}", file.display()), "@rpath/x"]);
        assert_eq!(
            with_response_files(&args).unwrap(),
            ["-v", "-o", r#"a "b" \c"#, "", "-r", "@rpath/x"]
        );
    }

    #[test]
    fn joining_stops_at_what_it_does_not_know() {
        for args in [&["-r", "-o", "x", "libKit.a"][..], &["-r", "a.o"]] {
            assert!(link(&strings(args)).is_err(), "{args:?}");
        }
    }

    /// Needs the tools of LLVM, which every machine that builds on Linux has.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_joined_file_goes_into_a_library_with_all_its_code() {
        let out = folder("join");
        let path = |name: &str| out.join(name).to_str().unwrap().to_string();
        let mut objects = Vec::new();
        // Two files with the same name, as targets have in different folders.
        for name in ["one", "two"] {
            fs::create_dir(out.join(name)).unwrap();
            let (source, object) = (
                path(&format!("{name}/file.c")),
                path(&format!("{name}/file.o")),
            );
            fs::write(&source, format!("int from_{name}(void) {{ return 1; }}")).unwrap();
            let status = Command::new("clang")
                .args([
                    "-target",
                    "arm64-apple-ios17.0",
                    "-c",
                    &source,
                    "-o",
                    &object,
                ])
                .status();
            assert!(status.unwrap().success());
            objects.push(object);
        }
        let (kit, info) = (path("Kit.o"), path("info"));
        let mut call = strings(&[
            "-r",
            "-arch",
            "arm64",
            "-dependency_info",
            &info,
            "-o",
            &kit,
        ]);
        call.extend(objects.iter().cloned());
        // The second time replaces the file.
        for _ in 0..2 {
            assert_eq!(link(&call).unwrap(), 0);
        }
        let [one, two] = objects.as_slice() else {
            unreachable!()
        };
        let list = format!("\0ld\0\x10{one}\0\x10{two}\0@{kit}\0");
        assert_eq!(fs::read_to_string(&info).unwrap(), list);

        let (library, list) = (path("Kit.dylib"), path("list"));
        fs::write(&list, format!("{kit}\n")).unwrap();
        for input in [&[kit.as_str()][..], &["-filelist", &list]] {
            let call = ["-dylib", "-arch", "arm64", "-iphoneos_version_min", "17.0"];
            let call = [&call[..], &["-o", &library], input].concat();
            assert_eq!(link(&strings(&call)).unwrap(), 0);
            let library = String::from_utf8_lossy(&fs::read(&library).unwrap()).into_owned();
            assert!(library.contains("_from_one") && library.contains("_from_two"));
        }
    }

    #[test]
    fn strip_does_not_take_a_letter_with_another_meaning() {
        let args = strings(&["-D", "-rSTx", "-no_atom_info", "-o", "out", "in"]);
        assert_eq!(
            strip_options(&args).unwrap(),
            ["-D", "-S", "-T", "-x", "-o", "out", "in"]
        );
        strip_options(&strings(&["-s", "symbols", "in"])).unwrap_err();
    }

    #[test]
    fn an_extension_has_an_identifier_below_the_one_of_the_app() {
        let out = folder("embedded");
        let check = |id: &str| {
            let info = |id: &str| {
                format!(
                    "<plist><dict><key>CFBundleIdentifier</key><string>{id}</string></dict></plist>"
                )
            };
            fs::write(out.join("Info.plist"), info(id)).unwrap();
            fs::write(out.join("App.plist"), info("com.a.app")).unwrap();
            let app = out.join("App.plist");
            let args = [
                out.to_str().unwrap(),
                "-info-plist-path",
                app.to_str().unwrap(),
            ];
            check_embedded(&strings(&args)).unwrap()
        };
        // As Apple's tool answers.
        assert_eq!(check("com.a.app.widget"), 0);
        assert_eq!(check("com.a.app"), 0);
        assert_eq!(check("com.a.App.widget"), 1);
        assert_eq!(check("com.b.widget"), 1);
    }

    #[test]
    fn a_picture_is_copied() {
        let out = folder("picture");
        let path = |name: &str| out.join(name).to_str().unwrap().to_string();
        fs::write(path("a.png"), "picture").unwrap();
        let call = [
            "-compress",
            "-strip-PNG-text",
            &path("a.png"),
            &path("b.png"),
        ];
        assert_eq!(copy_picture(&strings(&call)).unwrap(), 0);
        assert_eq!(fs::read_to_string(path("b.png")).unwrap(), "picture");
        copy_picture(&strings(&["-new", &path("a.png"), &path("c.png")])).unwrap_err();
    }
}
