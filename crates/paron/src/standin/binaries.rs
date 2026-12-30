//! The linker and the small tools of Xcode that work on compiled code.
//!
//! LLVM has a program for most of them. What is here is the difference: what Swift Build asks
//! for that LLVM does not know, and the tools that LLVM does not have.

use std::ffi::OsStr;
use std::fs;
use std::io::{Error, ErrorKind, Read, Result};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::slice;

use super::{dependencies, refused};
use crate::formats::plist::{Plist, parse_any};
use crate::ios::{self, IosSdk};
use crate::sign::{places_of_slices, without_architectures};

/// The tools, by the names that Swift Build calls them.
pub(super) const TOOLS: &[&str] = &[
    "appintentsmetadataprocessor",
    "appintentsnltrainingprocessor",
    "appshortcutstringsprocessor",
    "bitcode_strip",
    "codesign",
    "command",
    "copypng",
    "derq",
    "ditto",
    "dsymutil",
    "embeddedBinaryValidationUtility",
    "exutil",
    "ld",
    "libtool",
    "lipo",
    "strip",
    "xcrun",
];

/// The compilers that `xcrun` finds for an SDK, in `usr/compilers` of the toolchain. A script can
/// keep the path and call it later, as the one that sets up glog for React Native does.
pub(super) const COMPILERS: &[&str] = &["c++", "cc", "clang", "clang++"];

/// Do what the tool does, and return the exit status.
pub(super) fn run(tool: &str, args: &[String]) -> Result<i32> {
    match tool {
        "appintentsmetadataprocessor" => super::intents::describe(args),
        "appintentsnltrainingprocessor" => super::intents::train(args),
        "appshortcutstringsprocessor" => super::intents::check_phrases(args),
        // Swift Build writes the file first, which LLVM does not take.
        "bitcode_strip" => match args {
            [file, remove, option, copy] if remove == "-r" && option == "-o" => {
                let options = slice::from_ref(remove);
                remove_with_llvm("llvm-bitcode-strip", options, file, copy, false)
            }
            _ => Err(refused(format!("this call is not supported: {args:?}"))),
        },
        "codesign" => super::signing::codesign(args),
        // On a Mac, this part of the shell is also a program. React Native calls it from Ruby.
        "command" => {
            let status = start("/bin/sh")
                .args(["-c", "command \"$@\"", tool])
                .args(args)
                .status()?;
            Ok(status.code().unwrap_or(1))
        }
        "copypng" => copy_picture(args),
        "derq" => super::signing::derq(args),
        "ditto" => copy_with_folders(args),
        "embeddedBinaryValidationUtility" => check_embedded(args),
        "exutil" => super::extensions::run(args),
        "ld" => link(args),
        // Swift Build wants a version in this form, and chooses some options by it.
        "libtool" if args == ["-V"] => {
            println!("Apple Inc. version cctools-1040");
            Ok(0)
        }
        "libtool" => run_llvm("llvm-libtool-darwin", args),
        "lipo" => lipo(args),
        "strip" => strip(args),
        "xcrun" => run_by_name(args, std::env::var("SDKROOT").ok().as_deref()),
        _ => run_llvm(tool, args),
    }
}

/// The tools of LLVM that a build needs, besides the linker. `paron doctor` looks for them.
pub(crate) const LLVM_TOOLS: [&str; 6] = [
    "dsymutil",
    "llvm-ar",
    "llvm-bitcode-strip",
    "llvm-libtool-darwin",
    "llvm-lipo",
    "llvm-strip",
];

/// Where the tools of LLVM can be: beside the linker, or else on the `PATH`.
pub(crate) fn llvm_folders() -> Vec<PathBuf> {
    // The folder of this program may be on the `PATH`, with a tool of the same name.
    let own = std::env::current_exe().unwrap_or_default();
    let path = std::env::var_os("PATH").unwrap_or_default();
    ios::find_macho_linker()
        .into_iter()
        .chain(std::env::split_paths(&path).filter(|folder| Some(folder.as_path()) != own.parent()))
        .collect()
}

/// Run a tool of LLVM.
fn run_llvm(name: &str, args: &[String]) -> Result<i32> {
    debug_assert!(name == "ld64.lld" || LLVM_TOOLS.contains(&name), "{name}");
    let program = llvm_folders()
        .into_iter()
        .map(|folder| folder.join(name))
        .find(|program| program.is_file())
        .ok_or_else(|| {
            let message = format!("there is no {name}: install LLVM, for example llvm-21");
            Error::new(ErrorKind::NotFound, message)
        })?;
    let status = start(program).args(args).status()?;
    Ok(status.code().unwrap_or(1))
}

/// `lipo <options>`. LLVM's has no `-remove`, which the scripts of CocoaPods call.
fn lipo(args: &[String]) -> Result<i32> {
    if !args.iter().any(|arg| arg == "-remove") {
        return run_llvm("llvm-lipo", args);
    }
    let (mut removed, mut output, mut inputs) = (Vec::<&str>::new(), None, Vec::new());
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "-remove" => removed.push(value(arg, &mut rest)?),
            "-output" => output = Some(value(arg, &mut rest)?),
            option if option.starts_with('-') => {
                let message = format!("the option {option} is not supported with -remove");
                return Err(refused(message));
            }
            _ => inputs.push(arg),
        }
    }
    let [input] = inputs[..] else {
        return Err(refused("-remove needs one input file".to_string()));
    };
    let output = output.ok_or_else(|| refused("there is no -output".to_string()))?;
    let named = |path: &str, error: Error| Error::new(error.kind(), format!("{path}: {error}"));
    let data = fs::read(input).map_err(|it| named(input, it))?;
    let result = without_architectures(&data, &removed).map_err(|it| named(input, it))?;
    let permissions = fs::metadata(input)?.permissions();
    fs::write(output, result).map_err(|it| named(output, it))?;
    fs::set_permissions(output, permissions)?;
    Ok(0)
}

/// `clang <arguments>`, which makes code for Apple's systems, as the one of Xcode does. clang takes
/// the system and its version from the SDK, which is in `-isysroot` or `SDKROOT`.
pub(super) fn compile(tool: &str, args: &[String]) -> Result<i32> {
    let own = std::env::current_exe()?;
    let toolchain = own.parent().and_then(Path::parent).unwrap_or(Path::new(""));
    let path = std::env::var_os("PATH").unwrap_or_default();
    let folders = std::env::split_paths(&path).filter(|it| Some(it.as_path()) != own.parent());
    let path = std::env::join_paths(folders).map_err(Error::other)?;
    let name = match tool.ends_with("++") {
        true => "clang++",
        false => "clang",
    };
    let program = crate::doctor::find_program(name, &path)
        .ok_or_else(|| Error::new(ErrorKind::NotFound, format!("there is no {name}")))?;
    let status = start(program)
        // It comes first, so that a target in the arguments is stronger.
        .args(["--target=arm64-apple-darwin", crate::clang::COMMON])
        .args(crate::clang::OPTIONS)
        .args(args)
        // Where clang looks for the linker, `lipo` and `dsymutil`.
        .env("COMPILER_PATH", toolchain.join("bin"))
        .status()?;
    Ok(status.code().unwrap_or(1))
}

/// The exit status of Apple's `xcrun` for a call that it cannot read.
const XCRUN_USAGE: i32 = 64;
/// The exit status of Apple's `xcrun` when it does not find the tool.
const XCRUN_NOT_FOUND: i32 = 72;

/// What a call of `xcrun` asks for, before the name of the tool.
#[derive(Debug, Default, PartialEq, Eq)]
struct Lookup<'a> {
    is_search: bool,
    sdk: Option<&'a str>,
    /// `path` or `version`, of the SDK.
    shown: Option<&'static str>,
    /// The tool and its arguments.
    rest: &'a [String],
}

impl<'a> Lookup<'a> {
    /// Apple's tool takes each option with one or two dashes, and in any order.
    fn parse(args: &'a [String]) -> Result<Self> {
        let mut lookup = Self {
            rest: args,
            ..Self::default()
        };
        while let [option, rest @ ..] = lookup.rest {
            let Some(name) = option.strip_prefix('-') else {
                break;
            };
            lookup.rest = rest;
            match name.strip_prefix('-').unwrap_or(name) {
                "f" | "find" => lookup.is_search = true,
                "r" | "run" => lookup.is_search = false,
                // Nothing is kept here.
                "n" | "no-cache" => {}
                "sdk" => {
                    let [sdk, rest @ ..] = rest else {
                        return Err(Error::new(
                            ErrorKind::InvalidInput,
                            format!("argument to '{option}' is missing"),
                        ));
                    };
                    lookup.sdk = Some(sdk);
                    lookup.rest = rest;
                }
                "show-sdk-path" => lookup.shown = Some("path"),
                "show-sdk-version" => lookup.shown = Some("version"),
                _ => return Err(refused(format!("the option {option} is not supported"))),
            }
        }
        let problem = match (lookup.rest, lookup.shown) {
            ([], None) => "no utility name specified".to_string(),
            ([extra, ..], Some(_)) => {
                format!("unexpected trailing argument '{extra}' with --show-sdk option")
            }
            ([_, extra, ..], None) if lookup.is_search => {
                format!("unexpected trailing argument '{extra}' with --find option")
            }
            _ => return Ok(lookup),
        };
        Err(Error::new(ErrorKind::InvalidInput, problem))
    }
}

/// `xcrun <options> <tool> <arguments>`, which only scripts call: a tool of this toolchain, or else
/// a program on the `PATH`. `sdkroot` is the variable with that name.
fn run_by_name(args: &[String], sdkroot: Option<&str>) -> Result<i32> {
    let lookup = match Lookup::parse(args) {
        Err(error) if error.kind() == ErrorKind::InvalidInput => {
            eprintln!("xcrun: error: {error}");
            return Ok(XCRUN_USAGE);
        }
        lookup => lookup?,
    };
    let sdkroot = sdkroot.filter(|it| !it.is_empty());
    let named = match lookup.sdk {
        // For Apple's tool, this is the SDK that it has without a build.
        Some("") => Some("macosx"),
        other => other.or(sdkroot).or(lookup.shown.map(|_| "macosx")),
    };
    // Such a program is for the computer that builds.
    let is_for_the_computer = named == Some("macosx");
    let sdk = named.and_then(|name| {
        if is_for_the_computer {
            return sdk_of_this_mac();
        }
        sdk_named(name, sdkroot, |is_simulator| match is_simulator {
            true => IosSdk::discover_simulator(None),
            false => IosSdk::discover(None),
        })
    });
    if let (None, Some(name)) = (&sdk, named)
        && (!is_for_the_computer || lookup.shown.is_some())
    {
        eprintln!(
            "xcrun: error: SDK \"{name}\" cannot be located. paron has the SDKs iphoneos and \
             iphonesimulator, when they are installed"
        );
        return Ok(match lookup.shown {
            Some(_) => 1,
            None => XCRUN_NOT_FOUND,
        });
    }
    if let (Some(shown), Some(sdk)) = (lookup.shown, &sdk) {
        match shown {
            "version" => println!("{}", sdk.version),
            _ => println!("{}", fs::canonicalize(&sdk.root)?.display()),
        }
        return Ok(0);
    }
    let [tool, args @ ..] = lookup.rest else {
        return Err(refused("there is no tool to run".to_string()));
    };
    let path = std::env::var_os("PATH").unwrap_or_default();
    let own = std::env::current_exe()?;
    // Without an SDK, a script wants a program for this computer.
    let own = match COMPILERS.contains(&tool.as_str()) && sdk.is_some() && !is_for_the_computer {
        true => own
            .ancestors()
            .nth(2)
            .unwrap_or(&own)
            .join("compilers")
            .join(tool),
        // For `/bin/sh`, this is the path itself.
        false => own.with_file_name(tool),
    };
    let program = Some(own)
        .filter(|it| it.is_file())
        .or_else(|| crate::doctor::find_program(tool, &path));
    let Some(program) = program else {
        // The text of Apple's.
        eprintln!(
            "xcrun: error: unable to find utility \"{tool}\", not a developer tool or in PATH"
        );
        return Ok(XCRUN_NOT_FOUND);
    };
    if lookup.is_search {
        println!("{}", program.display());
        return Ok(0);
    }
    let mut command = start(program);
    command.args(args);
    if let Some(sdk) = sdk {
        command.env("SDKROOT", fs::canonicalize(sdk.root)?);
    } else if is_for_the_computer {
        // In a build, this has the SDK of the app.
        command.env_remove("SDKROOT");
    }
    let status = command.status()?;
    Ok(status.code().unwrap_or(1))
}

/// Start a program, as each tool here does. It does not get the variables that [`OWN_PLATFORMS`]
/// names, because the ones of a Mac in `/usr/bin` do not find their SDK with them.
///
/// [`OWN_PLATFORMS`]: crate::swift_build::OWN_PLATFORMS
fn start(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    for name in crate::swift_build::OWN_PLATFORMS {
        command.env_remove(name);
    }
    command
}

/// The SDK of macOS, which only a Mac has and needs: the open compiler finds no headers without it.
fn sdk_of_this_mac() -> Option<IosSdk> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let mut xcrun = start("/usr/bin/xcrun");
    let answer = xcrun.args(["--sdk", "macosx", "--show-sdk-path"]).output();
    let path = String::from_utf8(answer.ok()?.stdout).ok()?;
    IosSdk::open(Path::new(path.trim()))
}

/// The SDK that `xcrun --sdk` names: `iphoneos`, `iphoneos27.2` or a path. In a build, `sdkroot` is
/// the one that the build uses, and it is taken when it fits the name. `installed` has the others,
/// by whether they are for the simulator.
fn sdk_named(
    name: &str,
    sdkroot: Option<&str>,
    installed: impl Fn(bool) -> Option<IosSdk>,
) -> Option<IosSdk> {
    let (is_simulator, version) = match name.strip_prefix("iphonesimulator") {
        Some(version) => (true, version),
        None => match name.strip_prefix("iphoneos") {
            Some(version) => (false, version),
            None => return IosSdk::open(Path::new(name)),
        },
    };
    let fits = |sdk: &IosSdk| {
        // The variable can also have the SDK of another system.
        sdk.name.contains("iOS")
            && sdk.simulator == is_simulator
            && (version.is_empty() || version == sdk.version)
    };
    let of_build = sdkroot.map(Path::new).and_then(IosSdk::open);
    let of_build = of_build.filter(fits);
    of_build.or_else(|| installed(is_simulator).filter(fits))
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

/// `ditto <from> <to>`, which only scripts call. It makes the folders that the copy needs, and adds
/// the files of a folder to the ones that are there.
fn copy_with_folders(args: &[String]) -> Result<i32> {
    let [from, to] = args else {
        return Err(refused(format!("this call is not supported: {args:?}")));
    };
    if from.starts_with('-') {
        return Err(refused(format!("the option {from} is not supported")));
    }
    let (from, mut to) = (Path::new(from), PathBuf::from(to));
    if from.is_dir() {
        return crate::package::copy_tree(from, &to).map(|()| 0);
    }
    if to.is_dir() {
        to.push(from.file_name().unwrap_or_default());
    }
    fs::create_dir_all(to.parent().unwrap_or(Path::new("")))?;
    let named = |error: Error| Error::new(error.kind(), format!("{}: {error}", from.display()));
    fs::copy(from, to).map(|_| 0).map_err(named)
}

/// `strip <options> <files>`, or `strip <options> <file> -o <copy>`.
fn strip(args: &[String]) -> Result<i32> {
    let Stripping {
        options,
        files,
        copy,
        swift,
    } = strip_options(args)?;
    if files.is_empty() {
        return Err(refused("there is no file to change".to_string()));
    }
    if copy.is_some() && files.len() != 1 {
        return Err(refused("-o is for one file".to_string()));
    }
    // Apple's tool also looks at `-T` only together with another option.
    let swift = swift && !options.is_empty();
    // As with Apple's tool, a file that fails does not stop the next ones.
    let mut result = Ok(0);
    for file in &files {
        let to = copy.as_ref().unwrap_or(file);
        let status = remove_with_llvm("llvm-strip", &options, file, to, swift);
        if matches!(status, Ok(0)) {
            continue;
        }
        if let Err(error) = std::mem::replace(&mut result, status) {
            eprintln!("error: strip: {error}");
        }
    }
    result
}

/// Remove things from a file with a tool of LLVM, and write the result to `to`, which can be the
/// same file. If this fails, nothing is written. `swift` is whether the symbols of Swift go.
fn remove_with_llvm(
    tool: &str,
    options: &[String],
    from: &str,
    to: &str,
    swift: bool,
) -> Result<i32> {
    let named = |path: &str, error: Error| Error::new(error.kind(), format!("{path}: {error}"));
    let mut data = fs::read(from).map_err(|it| named(from, it))?;
    for place in places_of_slices(&data).map_err(|it| named(from, it))? {
        let program = &mut data[place];
        pad_table_for_linker(program);
        if swift {
            mark_swift_symbols(program);
        }
    }
    // The name of the file goes into its signature, so it is the right one from the start.
    let name = Path::new(to).file_name().and_then(|it| it.to_str());
    // Not for `folder/` or `..`.
    let Some(name) = name.filter(|it| to.ends_with(it)) else {
        return Err(refused(format!("'{to}' is not the path of a file")));
    };
    let folder = Path::new(to).with_file_name(format!(".{name}.paron"));
    let new = folder.join(name);
    // A run that was stopped can have left one. A build has one call at a time for an output, so
    // it is not of another run.
    match fs::remove_dir_all(&folder) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(named(to, error)),
        _ => {}
    }
    fs::create_dir(&folder).map_err(|it| named(to, it))?;
    let work = || {
        fs::write(&new, &data).map_err(|it| named(to, it))?;
        let path = new.to_string_lossy().into_owned();
        let output = ["-o".to_string(), path.clone(), path];
        let status = run_llvm(tool, &[options, &output].concat())?;
        if status != 0 {
            return Ok(status);
        }
        let result = fs::read(&new)?;
        let mut places = places_of_slices(&result)?.into_iter();
        if places.any(|place| has_names_out_of_place(&result[place])) {
            let message = "iOS 27 would not load the result, because the names of its symbols are \
                           not at a multiple of 8";
            return Err(named(from, Error::new(ErrorKind::InvalidData, message)));
        }
        // A library from elsewhere can be read-only.
        fs::set_permissions(&new, fs::metadata(from)?.permissions())?;
        fs::rename(&new, to).map_err(|it| named(to, it))?;
        Ok(0)
    };
    let result = work();
    let _ = fs::remove_dir_all(&folder);
    result
}

/// What the table for the linker has in place of a symbol without a name: "local" and "absolute".
const NO_SYMBOL: u32 = 0xc000_0000;

/// The number of 4 bytes at a place in a file.
fn number(data: &[u8], at: usize) -> Option<usize> {
    let bytes = data.get(at..at + 4)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?) as usize)
}

/// Where a linked program has some of its commands.
#[derive(Debug, PartialEq)]
struct Commands {
    symbols: usize,
    /// For the table of the linker.
    linked: Option<usize>,
    /// The version of the SDK in one of them, and not a command.
    sdk: Option<usize>,
}

/// For a file that is not a linked program, this is `None`.
fn commands(data: &[u8]) -> Option<Commands> {
    const LINKED: usize = 0x4;
    if number(data, 0)? != 0xfeed_facf || number(data, 24)? & LINKED == 0 {
        return None;
    }
    let (mut symbols, mut linked, mut sdk) = (None, None, None);
    let mut command = 32;
    for _ in 0..number(data, 16)? {
        match number(data, command)? {
            0x2 => symbols = Some(command),
            0xb => linked = Some(command),
            0x32 => sdk = Some(command + 16),
            // One for each system, in programs for older ones.
            0x24 | 0x25 | 0x2f | 0x30 => sdk = Some(command + 12),
            _ => {}
        }
        command += number(data, command + 4).filter(|size| *size >= 8)?;
    }
    Some(Commands {
        symbols: symbols?,
        linked,
        sdk,
    })
}

/// Whether iOS 27 refuses a program for the place of the names of its symbols. It must be a
/// multiple of 8 in a program for the SDK of iOS 27 or later.
fn has_names_out_of_place(data: &[u8]) -> bool {
    let numbers = || {
        let commands = commands(data)?;
        let sdk = number(data, commands.sdk?)?;
        Some((number(data, commands.symbols + 16)?, sdk >> 16))
    };
    numbers().is_some_and(|(names, sdk)| names % 8 != 0 && sdk >= 27)
}

/// Give the table for the linker an even number of entries, with one that nothing uses.
///
/// The names of the symbols come after this table. LLVM before 23 puts them directly after it, and
/// not at the next multiple of 8, although an entry has 4 bytes. The linker left 4 empty bytes
/// there, which are the place for the new entry. `None` if there is nothing to do.
fn pad_table_for_linker(data: &mut [u8]) -> Option<()> {
    let Commands {
        symbols, linked, ..
    } = commands(data)?;
    let linked = linked?;
    let count = number(data, linked + 60)?;
    let end = number(data, linked + 56)? + count * 4;
    if count % 2 == 0 || end + 4 != number(data, symbols + 16)? {
        return None;
    }
    let empty = data.get_mut(end..end + 4).filter(|it| *it == [0; 4])?;
    empty.copy_from_slice(&NO_SYMBOL.to_le_bytes());
    data[linked + 60..linked + 64].copy_from_slice(&(count as u32 + 1).to_le_bytes());
    Some(())
}

/// Mark the symbols that `-T` removes as symbols for a debugger, which `-S` and `-x` remove.
///
/// LLVM has `-T` too. It also removes what a library exports, and it leaves the numbers of the
/// removed symbols in the table for the linker. Then it fails on its own result.
/// Only a linked program has such symbols to remove. For another file this is `None`.
fn mark_swift_symbols(data: &mut [u8]) -> Option<()> {
    const FOR_DEBUGGER: u8 = 0x20;
    let Commands {
        symbols, linked, ..
    } = commands(data)?;
    let names = number(data, symbols + 16)?;
    let first = number(data, symbols + 8)?;
    let mut removed = Vec::new();
    for index in 0..number(data, symbols + 12)? {
        let symbol = first + index * 16;
        let name = data.get(names + number(data, symbol)?..)?;
        let kind = *data.get(symbol + 4)?;
        let (is_exported, is_undefined) = (kind & 0x1 != 0, kind & 0xe == 0);
        let is_swift = name.starts_with(b"_$s") || name.starts_with(b"_$S");
        let is_removed = is_swift && kind & 0xe0 == 0 && (!is_exported || is_undefined);
        if is_removed {
            data[symbol + 4] = FOR_DEBUGGER;
        }
        removed.push(is_removed);
    }
    if let Some(linked) = linked {
        let table = number(data, linked + 56)?;
        for entry in 0..number(data, linked + 60)? {
            let at = table + entry * 4;
            if removed.get(number(data, at)?) == Some(&true) {
                data[at..at + 4].copy_from_slice(&NO_SYMBOL.to_le_bytes());
            }
        }
    }
    Some(())
}

#[derive(Debug, Default, PartialEq)]
struct Stripping {
    /// For `llvm-strip`.
    options: Vec<String>,
    files: Vec<String>,
    copy: Option<String>,
    /// Whether the symbols of Swift are removed.
    swift: bool,
}

/// Read the options of Apple's `strip`.
fn strip_options(args: &[String]) -> Result<Stripping> {
    let mut all = Stripping::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let letters = arg.strip_prefix('-').filter(|it| !it.is_empty());
        match (arg.as_str(), letters) {
            // LLVM has no information about atoms.
            ("-no_atom_info", _) => {}
            ("-o", _) => all.copy = Some(value(arg, &mut args)?.clone()),
            // LLVM always keeps what `u` and `r` ask to keep. Projects write `-rSTx`.
            (_, Some(letters)) if letters.chars().all(|it| "DSTXurx".contains(it)) => {
                all.swift |= letters.contains('T');
                let letters = letters.chars().filter(|it| !"Tur".contains(*it));
                all.options.extend(letters.map(|it| format!("-{it}")));
            }
            // Some letters mean something else to LLVM, such as `-s`.
            (_, Some(_)) => return Err(refused(format!("the option {arg} is not supported"))),
            _ => all.files.push(arg.clone()),
        }
    }
    Ok(all)
}

/// `embeddedBinaryValidationUtility <extension> -signing-cert - -info-plist-path <of the app>`:
/// compare the identifiers and the versions, with the words of Apple's tool. The certificate is
/// the same for both.
fn check_embedded(args: &[String]) -> Result<i32> {
    let (extension, app) = match args {
        [extension, option, app] | [extension, _, _, option, app]
            if option == "-info-plist-path" && (args.len() == 3 || args[1] == "-signing-cert") =>
        {
            (extension, app)
        }
        _ => return Err(refused(format!("this call is not supported: {args:?}"))),
    };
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
///
/// This is the first `ld` on the `PATH` of a script. So on a Mac, a compiler also calls it for a
/// program for that Mac, which is for the linker of the system.
fn link(args: &[String]) -> Result<i32> {
    let args = with_response_files(args)?;
    let platform = args.windows(2).find(|it| it[0] == "-platform_version");
    if cfg!(target_os = "macos") && platform.is_some_and(|it| it[1] == "macos") {
        let status = start("/usr/bin/ld").args(args).status()?;
        return Ok(status.code().unwrap_or(1));
    }
    if args.iter().any(|arg| arg == "-r") {
        return join(&args);
    }
    let options = link_options(&args)?;
    let status = run_llvm("ld64.lld", &options)?;
    // On a Mac it is in the toolchain of Xcode.
    if status == 0 && cfg!(not(target_os = "macos")) {
        check_span_library(&options)?;
    }
    Ok(status)
}

/// Refuse a program for an older iOS that needs the library with `Span`, when the SDK does not have
/// it: an older `paron` prepared it without. The app would not start there, and Swift Build says
/// nothing.
fn check_span_library(options: &[String]) -> Result<()> {
    let after = |option| {
        let mut pairs = options.windows(2);
        pairs.find(|it| it[0] == option).map(|it| &it[1])
    };
    let (Some(program), Some(sdk)) = (after("-o"), after("-syslibroot")) else {
        return Ok(());
    };
    let simulator = after("-platform_version").is_some_and(|it| it.ends_with("-simulator"));
    let library = ios::folder_of_span_library(simulator).join(ios::SPAN_LIBRARY);
    if Path::new(sdk).join(&library).is_file() || !needs_span_library(&fs::read(program)?) {
        return Ok(());
    }
    // Swift Build takes a file that is there for a finished one.
    fs::remove_file(program)?;
    Err(refused(format!(
        "{program} uses Span, and on an iOS before 26 it needs {}, which the SDK does not have. \
         Make the SDK again on the Mac with `paron sdk pack`. With IPHONEOS_DEPLOYMENT_TARGET = \
         26.0 the file is not needed",
        library.display()
    )))
}

/// Whether a program looks for the library in its app, and not in iOS.
fn needs_span_library(program: &[u8]) -> bool {
    let name = format!("@rpath/{}\0", ios::SPAN_LIBRARY);
    program.windows(name.len()).any(|it| it == name.as_bytes())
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
pub(super) fn value<'a>(
    option: &str,
    args: &mut impl Iterator<Item = &'a String>,
) -> Result<&'a String> {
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

/// How to optimize the code, which the clang of Xcode passes on. For the linker of LLVM it is only
/// about the size of its own tables, and `-Os` is an error.
const OPTIMIZATIONS: [&str; 7] = ["-O0", "-O1", "-O2", "-O3", "-Os", "-Oz", "-Ofast"];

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
            // `codesign` runs later. The one of Apple makes the room for a signature itself, and
            // ours takes the room that the linker made.
            "-no_adhoc_codesign" => options.push("-adhoc_codesign".to_string()),
            level if OPTIMIZATIONS.contains(&level) => {}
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
            | "-final_output"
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
            level if OPTIMIZATIONS.contains(&level) => {}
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
    use std::os::unix::fs::PermissionsExt;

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
    fn the_linker_does_not_get_how_to_optimize_the_code() {
        let options = link_options(&strings(&["-Os", "-ObjC", "-O0", "a.o"])).unwrap();
        assert_eq!(options, ["-ObjC", "a.o"]);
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
            "-final_output",
            "Kit",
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
            Stripping {
                options: strings(&["-D", "-S", "-x"]),
                files: strings(&["in"]),
                copy: Some("out".to_string()),
                swift: true,
            }
        );
        strip_options(&strings(&["-s", "symbols", "in"])).unwrap_err();
    }

    /// Needs the tools of LLVM, which every machine that builds on Linux has.
    #[test]
    #[cfg(target_os = "linux")]
    fn the_names_of_the_symbols_stay_at_a_multiple_of_8() {
        let out = folder("aligned");
        let path = |name: &str| out.join(name).to_str().unwrap().to_string();
        let library = |arch: &str, sdk: &str, text: &str| {
            let [source, object, library] =
                ["c", "o", "dylib"].map(|it| path(&format!("{arch}.{it}")));
            fs::write(&source, text).unwrap();
            let target = format!("{arch}-apple-ios17.0-simulator");
            let status = Command::new("clang")
                .args(["-target", &target, "-c", &source, "-o", &object])
                .status();
            assert!(status.unwrap().success());
            let call = ["-dylib", "-arch", arch, "-undefined", "dynamic_lookup"];
            let version = ["-platform_version", "ios-simulator", "17.0", sdk];
            let call = [&call[..], &version, &["-o", &library, &object]].concat();
            assert_eq!(link(&strings(&call)).unwrap(), 0);
            library
        };
        // For each part: the number of entries in the table for the linker, and where the names are.
        let read = |file: &str| {
            let data = fs::read(file).unwrap();
            let places = places_of_slices(&data).unwrap().into_iter();
            let read = |place| {
                let part = &data[place];
                let commands = commands(part).unwrap();
                let entries = number(part, commands.linked.unwrap() + 60).unwrap();
                (entries, number(part, commands.symbols + 16).unwrap() % 8)
            };
            places.map(read).collect::<Vec<_>>()
        };
        // Each variable of another library is one entry.
        let text = "extern int a; int *get(void) { return &a; }";
        let one = library("arm64", "27.0", text);
        let two = library(
            "x86_64",
            "27.0",
            "extern int a, b; int *get(int c) { return c ? &a : &b; }",
        );
        let both = path("both.dylib");
        let call = strings(&["-create", &one, &two, "-output", &both]);
        assert_eq!(run_llvm("llvm-lipo", &call).unwrap(), 0);
        assert_eq!(read(&both), [(2, 0), (1, 0)]);

        let mut permissions = fs::metadata(&both).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&both, permissions).unwrap();
        let (stripped, copy) = (path("stripped.dylib"), path("copy.dylib"));
        // Of a run that was stopped.
        let left = out.join(".stripped.dylib.paron");
        fs::create_dir(&left).unwrap();
        fs::write(left.join("stripped.dylib"), "a part").unwrap();
        for (tool, args) in [
            ("strip", ["-Sx", &both, "-o", &stripped]),
            ("bitcode_strip", [&both, "-r", "-o", &copy]),
        ] {
            assert_eq!(run(tool, &strings(&args)).unwrap(), 0, "{tool}");
            assert_eq!(read(args[3]), [(2, 0), (2, 0)], "{tool}");
            assert!(fs::metadata(args[3]).unwrap().permissions().readonly());
            // The signature has the name of the file.
            let data = String::from_utf8_lossy(&fs::read(args[3]).unwrap()).into_owned();
            let name = Path::new(args[3]).file_name().unwrap().to_str().unwrap();
            assert!(data.contains(&format!("\0{name}\0")), "{tool}");
        }

        // Without the empty bytes, there is no place for the entry, and nothing is written.
        fs::remove_file(&copy).unwrap();
        let has_folder_left = || {
            let mut files = fs::read_dir(&out)
                .unwrap()
                .map(|it| it.unwrap().file_name());
            files.any(|it| it.to_string_lossy().ends_with(".paron"))
        };
        let mut full = fs::read(&one).unwrap();
        let linked = commands(&full).unwrap().linked.unwrap();
        let end = number(&full, linked + 56).unwrap() + 4;
        full[end..end + 4].copy_from_slice(b"full");
        assert_eq!(run_llvm("llvm-strip", &strings(&["-S", &one])).unwrap(), 0);
        let without_place = fs::read(&one).unwrap();
        // LLVM from version 23 puts the names in place itself, so there it does not fail.
        let is_new_llvm = read(&one) == [(1, 0)];
        for data in [full, without_place] {
            fs::write(&one, &data).unwrap();
            for (tool, args) in [
                ("strip", &["-Sx", &one][..]),
                ("bitcode_strip", &[&one, "-r", "-o", &copy]),
            ] {
                let result = run(tool, &strings(args));
                if is_new_llvm {
                    assert_eq!(result.unwrap(), 0);
                    assert_eq!(read(args.last().unwrap())[0].1, 0);
                    let _ = fs::remove_file(&copy);
                    continue;
                }
                let error = result.unwrap_err().to_string();
                assert!(error.starts_with(&one), "{error}");
                assert!(error.contains("not at a multiple of 8"), "{error}");
                assert!(fs::read(&one).unwrap() == data);
                assert!(!Path::new(&copy).exists() && !has_folder_left());
            }
        }
        // iOS 27 loads such a program if it is for an older SDK.
        let older = library("arm64", "26.0", text);
        let call = strings(&["-S", &older]);
        assert_eq!(run_llvm("llvm-strip", &call).unwrap(), 0);
        assert_eq!(read(&older), [(1, if is_new_llvm { 0 } else { 4 })]);
        assert_eq!(strip(&strings(&["-Sx", &older])).unwrap(), 0);

        // LLVM refuses the first file, and the second one still changes.
        let bad = path("bad.dylib");
        fs::write(&bad, "no program").unwrap();
        let call = strings(&[&bad, "-r", "-o", &copy]);
        assert_ne!(run("bitcode_strip", &call).unwrap(), 0);
        assert!(!Path::new(&copy).exists() && !has_folder_left());
        let good = library("arm64", "27.0", text);
        assert_ne!(strip(&strings(&["-Sx", &bad, &good])).unwrap(), 0);
        assert_eq!(read(&good), [(2, 0)]);
        strip(&strings(&["-Sx"])).unwrap_err();
        let missing = path("missing/out.dylib");
        let call = strings(&["-Sx", &good, "-o", &missing]);
        let error = strip(&call).unwrap_err().to_string();
        assert!(error.starts_with(&missing), "{error}");
        // For a path without the name of a file, there is no folder to work in.
        let below = out.join("below");
        fs::create_dir(&below).unwrap();
        // What the name would be for these paths.
        let folders = [".below.paron", "..paron"].map(|it| out.join(it));
        for folder in &folders {
            fs::create_dir(folder).unwrap();
        }
        for output in [".", "..", ""].map(|it| below.join(it)) {
            let call = strings(&["-Sx", &good, "-o", output.to_str().unwrap()]);
            let error = strip(&call).unwrap_err().to_string();
            assert!(error.contains("is not the path of a file"), "{error}");
        }
        assert!(folders.iter().all(|it| it.exists()));
    }

    #[test]
    fn ios_27_refuses_names_out_of_place_for_its_own_sdk() {
        let (version_27, version_26) = (27 << 16, 26 << 16 | 0x500);
        for (command, sdk, names, is_refused) in [
            (0x32, version_27, 4, true),
            (0x32, version_27, 8, false),
            (0x32, version_26, 4, false),
            (0x24, version_27, 4, true),
            (0x25, version_27, 4, true),
            (0x25, version_26, 4, false),
            (0x2f, version_27, 4, true),
            (0x30, version_27, 4, true),
            // Another command.
            (0x1b, version_27, 4, false),
        ] {
            let mut numbers = vec![0xfeed_facf_u32, 0, 0, 6, 2, 48, 0x4, 0];
            numbers.extend([0x2, 24, 0, 0, names, 0]);
            // The version of the system comes before the one of the SDK.
            numbers.extend(match command {
                0x32 => [command, 24, 2, 17 << 16, sdk, 0],
                _ => [command, 24, 17 << 16, sdk, 0, 0],
            });
            let program: Vec<u8> = numbers.iter().flat_map(|it| it.to_le_bytes()).collect();
            let found = has_names_out_of_place(&program);
            assert_eq!(found, is_refused, "{command:#x} {sdk:#x} {names}");
        }
    }

    #[test]
    fn only_the_swift_symbols_of_a_library_itself_go() {
        let numbers = |all: &[u32]| {
            all.iter()
                .flat_map(|it| it.to_le_bytes())
                .collect::<Vec<_>>()
        };
        let names = b"\0_$slocal\0_$sexported\0_$sother\0_local\0";
        let kinds = [(1, 0x0e), (10, 0x0f), (22, 0x01), (31, 0x0e)];
        // The header, the table of the symbols and the one for the linker, in this order.
        let (symbols, linked) = (32 + 24 + 80, 32 + 24 + 80 + 16 * 4);
        let mut program = numbers(&[0xfeed_facf, 0, 0, 6, 2, 104, 0x4, 0]);
        program.extend(numbers(&[
            0x2,
            24,
            symbols,
            4,
            linked + 16,
            names.len() as u32,
        ]));
        program.extend(numbers(&[0xb, 80]));
        program.extend(numbers(&[0; 12]));
        program.extend(numbers(&[linked, 4, 0, 0, 0, 0]));
        for (name, kind) in kinds {
            program.extend(numbers(&[name, kind, 0, 0]));
        }
        program.extend(numbers(&[2, 1, 0, 3]));
        program.extend(names);

        let mut damaged = program.clone();
        // A command without a size.
        damaged[36] = 0;
        assert_eq!(commands(&damaged), None);

        let mut object = program.clone();
        object[24] = 0;
        assert_eq!(mark_swift_symbols(&mut object), None);
        assert_eq!(mark_swift_symbols(&mut b"!<arch>\n".to_vec()), None);

        assert_eq!(mark_swift_symbols(&mut program), Some(()));
        let kind = |index: usize| program[symbols as usize + index * 16 + 4];
        assert_eq!(
            [kind(0), kind(1), kind(2), kind(3)],
            [0x20, 0x0f, 0x20, 0x0e]
        );
        let table = numbers(&[0xc000_0000, 1, 0xc000_0000, 3]);
        assert_eq!(program[linked as usize..][..16], table);
    }

    #[test]
    fn a_program_with_span_needs_an_sdk_that_has_the_library() {
        let folder = folder("span");
        let (program, sdk) = (folder.join("App"), folder.join("SDK"));
        let library = sdk.join("usr/lib/swift-6.2/iphonesimulator/libswiftCompatibilitySpan.dylib");
        fs::create_dir_all(library.parent().unwrap()).unwrap();
        let check = |text: &str| {
            fs::write(&program, text).unwrap();
            let [program, sdk] = [&program, &sdk].map(|it| it.to_str().unwrap());
            let options = ["-syslibroot", sdk, "-o", program, "-platform_version"];
            let version = ["ios-simulator", "17.0", "27.2"];
            check_span_library(&strings(&[&options[..], &version].concat()))
        };
        // For iOS 26, the linker writes the place in iOS.
        check("/usr/lib/swift/libswiftCompatibilitySpan.dylib\0").unwrap();
        let error = check("@rpath/libswiftCompatibilitySpan.dylib\0").unwrap_err();
        assert!(error.to_string().contains("paron sdk pack"), "{error}");
        assert!(!program.exists());
        fs::write(&library, "").unwrap();
        check("@rpath/libswiftCompatibilitySpan.dylib\0").unwrap();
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
    fn a_script_without_a_shell_finds_a_program() {
        let command = |args: &[&str]| run("command", &strings(args)).unwrap();
        assert_eq!(command(&["-v", "sh"]), 0);
        assert_ne!(command(&["-v", "no-such-program"]), 0);
        assert_eq!(command(&["sh", "-c", "exit 3"]), 3);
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

    #[test]
    fn a_script_finds_and_runs_a_tool_by_its_name() {
        let run = |args: &[&str]| run_by_name(&strings(args), None);
        assert_eq!(run(&["--find", "sh"]).unwrap(), 0);
        assert_eq!(run(&["sh", "-c", "exit 3"]).unwrap(), 3);
        // The status of Apple's in each case.
        assert_eq!(run(&["-r", "-n", "/bin/sh", "-c", "exit 4"]).unwrap(), 4);
        assert_eq!(run(&["no-such-tool", "a"]).unwrap(), 72);
        assert_eq!(run(&["--find", "no-such-tool"]).unwrap(), 72);
        for args in [
            &["--sdk"][..],
            &["--find"],
            &[],
            &["--find", "sh", "more"],
            &["--sdk", "iphoneos", "--show-sdk-path", "clang"],
        ] {
            assert_eq!(run(args).unwrap(), 64, "{args:?}");
        }
        let error = run(&["--toolchain", "x", "sh"]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Unsupported);
    }

    #[test]
    fn a_script_asks_for_an_sdk() {
        let out = folder("xcrun_sdk");
        let sdk = |name: &str, shown: &str| {
            let root = out.join(format!("{name}.sdk"));
            fs::create_dir(&root).unwrap();
            let settings = format!(r#"{{"DisplayName": "{shown}"}}"#);
            fs::write(root.join("SDKSettings.json"), settings).unwrap();
            fs::canonicalize(root).unwrap().display().to_string()
        };
        let device = sdk("iPhoneOS", "iOS 27.2");
        let simulator = sdk("iPhoneSimulator", "Simulator - iOS 27.2");
        let run = |args: &[&str], sdkroot: &str| run_by_name(&strings(args), Some(sdkroot));

        // As in Xcode, the tool gets the SDK in a variable, and without `--sdk` the one of the build.
        let test = |sdk: &str| format!("test \"$SDKROOT\" = '{sdk}'");
        let has = |sdk: &str| ["sh".to_string(), "-c".to_string(), test(sdk)];
        for (options, sdkroot, expected) in [
            (&[][..], &simulator, &simulator),
            (&["--sdk", "iphonesimulator"], &simulator, &simulator),
            (&["-sdk", "iphoneos27.2"], &device, &device),
            (&["--sdk", &device], &simulator, &device),
        ] {
            let args = [strings(options), has(expected).to_vec()].concat();
            let status = run_by_name(&args, Some(sdkroot)).unwrap();
            assert_eq!(status, 0, "{options:?} {sdkroot}");
        }

        // In any order, and the last question counts.
        let args = strings(&[
            "-find",
            "-sdk",
            "iphoneos",
            "--show-sdk-version",
            "-show-sdk-path",
        ]);
        let expected = Lookup {
            is_search: true,
            sdk: Some("iphoneos"),
            shown: Some("path"),
            rest: &[],
        };
        assert_eq!(Lookup::parse(&args).unwrap(), expected);
        assert_eq!(run_by_name(&args, Some(&device)).unwrap(), 0);

        // The SDK of the build is not taken for another system, platform or version.
        let mac = sdk("MacOSX", "macOS 27.2");
        let older = sdk("Older", "iOS 26.0");
        let found = |name: &str, sdkroot: &str| {
            let installed = |is_simulator| {
                let root = if is_simulator { &simulator } else { &device };
                IosSdk::open(Path::new(root))
            };
            let sdk = sdk_named(name, Some(sdkroot), installed);
            sdk.map(|it| it.root.display().to_string())
        };
        for (name, sdkroot, expected) in [
            ("iphoneos", &older, Some(&older)),
            ("iphoneos27.2", &older, Some(&device)),
            ("iphoneos", &mac, Some(&device)),
            ("iphoneos", &simulator, Some(&device)),
            ("iphonesimulator", &older, Some(&simulator)),
            ("iphoneos26.5", &older, None),
        ] {
            assert_eq!(found(name, sdkroot).as_ref(), expected, "{name} {sdkroot}");
        }

        // One that is not there does not become another one.
        for name in ["iphoneos26.5", "nosuch"] {
            let shown = run(&["--sdk", name, "--show-sdk-path"], &device).unwrap();
            assert_eq!(shown, 1);
            assert_eq!(run(&["--sdk", name, "true"], &device).unwrap(), 72);
        }
        // Without a name, it is that of macOS. A program is then for this computer, also where that
        // SDK is not there.
        let is_there = sdk_of_this_mac().is_some();
        for name in ["macosx", ""] {
            let shown = run(&["--sdk", name, "--show-sdk-path"], &device).unwrap();
            assert_eq!(shown, i32::from(!is_there));
            assert_eq!(run(&["--sdk", name, "true"], &device).unwrap(), 0);
        }
        let shown = run_by_name(&strings(&["--show-sdk-path"]), None).unwrap();
        assert_eq!(shown, i32::from(!is_there));
    }

    #[test]
    fn an_architecture_is_removed_as_apples_tool_does() {
        let out = folder("lipo");
        let path = |name: &str| out.join(name).to_str().unwrap().to_string();
        // Three slices that are at the places where Apple's `lipo` puts them.
        let (x86, arm64, arm64e) = (
            (0x0100_0007, 3, 12),
            (0x0100_000c, 0, 14),
            (0x0100_000c, 0x8000_0002, 14),
        );
        let fat = |slices: &[((u32, u32, u32), &str, usize)]| {
            let mut data = 0xcafe_babe_u32.to_be_bytes().to_vec();
            data.extend((slices.len() as u32).to_be_bytes());
            for ((kind, subkind, alignment), image, place) in slices {
                for number in [
                    *kind,
                    *subkind,
                    *place as u32,
                    image.len() as u32,
                    *alignment,
                ] {
                    data.extend(number.to_be_bytes());
                }
            }
            for (_, image, place) in slices {
                data.resize(*place, 0);
                data.extend(image.as_bytes());
            }
            data
        };
        let all = [
            (x86, "intel", 0x1000),
            (arm64, "arm", 0x4000),
            (arm64e, "pointer", 0x8000),
        ];
        fs::write(path("Kit"), fat(&all)).unwrap();
        fs::set_permissions(path("Kit"), fs::Permissions::from_mode(0o751)).unwrap();
        let lipo = |line: &str| {
            let args = line.split(' ').map(|it| match it.starts_with('@') {
                true => path(&it[1..]),
                false => it.to_string(),
            });
            lipo(&args.collect::<Vec<_>>())
        };
        let read = |name: &str| fs::read(path(name)).unwrap();

        // The other slices keep their alignment.
        lipo("-remove x86_64 -output @two @Kit").unwrap();
        assert_eq!(read("two"), fat(&all[1..]));
        let mode = fs::metadata(path("two")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o751);
        // One slice stays a universal file. This is how CocoaPods calls it, with the file itself.
        lipo("@two -remove arm64e -output @two").unwrap();
        assert_eq!(read("two"), fat(&all[1..2]));
        lipo("-remove arm64 -remove x86_64 -output @last @Kit").unwrap();
        assert_eq!(read("last"), fat(&[(arm64e, "pointer", 0x4000)]));

        // An older framework for a watch.
        let watch = [((12, 12, 14), "watch", 0x4000), (arm64, "arm", 0x8000)];
        fs::write(path("Watch"), fat(&watch)).unwrap();
        lipo("-remove armv7k -output @newer @Watch").unwrap();
        assert_eq!(read("newer"), fat(&[(arm64, "arm", 0x4000)]));

        fs::write(path("thin"), "arm").unwrap();
        for line in [
            "-remove i386 -output @no @Kit",
            "-remove x86_64 -output @no @thin",
            "-remove nonsense -output @no @Kit",
            "-remove arm64 -output @no @two",
            "-remove x86_64 @Kit",
            "-remove x86_64 -output @no @Kit @Kit",
            "-remove x86_64 -thin arm64 -output @no @Kit",
            "-remove x86_64 -output @no @none",
        ] {
            lipo(line).expect_err(line);
        }
        assert!(!out.join("no").exists());
    }

    #[test]
    fn a_script_copies_a_file_with_the_folders_for_it() {
        let out = folder("ditto");
        let path = |name: &str| out.join(name).to_str().unwrap().to_string();
        let ditto = |from: &str, to: &str| copy_with_folders(&[path(from), path(to)]);
        let read = |name: &str| fs::read_to_string(path(name)).unwrap();
        fs::write(path("Pod-Swift.h"), "new").unwrap();
        ditto("Pod-Swift.h", "Compatibility Header/Pod.h").unwrap();
        assert_eq!(read("Compatibility Header/Pod.h"), "new");
        // Into a folder that is there, in the place of an old one.
        fs::write(path("Compatibility Header/Pod-Swift.h"), "old").unwrap();
        ditto("Pod-Swift.h", "Compatibility Header").unwrap();
        assert_eq!(read("Compatibility Header/Pod-Swift.h"), "new");
        ditto("Compatibility Header", "all/Headers").unwrap();
        assert_eq!(read("all/Headers/Pod.h"), "new");
        // Again, with a link that is there now.
        for original in ["Pod.h", "Pod-Swift.h"] {
            let link = path("Compatibility Header/Link.h");
            let _ = fs::remove_file(&link);
            crate::package::symlink(Path::new(original), Path::new(&link)).unwrap();
            ditto("Compatibility Header", "all/Headers").unwrap();
            let copy = fs::read_link(path("all/Headers/Link.h")).unwrap();
            assert_eq!(copy, Path::new(original));
        }

        let error = ditto("none", "copy").unwrap_err().to_string();
        assert!(error.contains(&path("none")), "{error}");
        copy_with_folders(&strings(&["-V", "a", "b"])).unwrap_err();
        copy_with_folders(&strings(&["-V", "a"])).unwrap_err();
    }
}
