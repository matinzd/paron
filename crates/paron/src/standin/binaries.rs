//! The linker and the small tools of Xcode that work on compiled code.
//!
//! LLVM has a program for most of them. What is here is the difference: what Swift Build asks
//! for that LLVM does not know, and the tools that LLVM does not have.

use std::fs;
use std::io::{Error, ErrorKind, Read, Result};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::slice;

use super::{dependencies, refused};
use crate::formats::plist::{Plist, parse_any};
use crate::ios;
use crate::sign::places_of_slices;

/// The tools, by the names that Swift Build calls them.
pub(super) const TOOLS: &[&str] = &[
    "appintentsmetadataprocessor",
    "appintentsnltrainingprocessor",
    "appshortcutstringsprocessor",
    "bitcode_strip",
    "codesign",
    "copypng",
    "derq",
    "ditto",
    "dsymutil",
    "embeddedBinaryValidationUtility",
    "ld",
    "libtool",
    "lipo",
    "strip",
    "xcrun",
];

/// Do what the tool does, and return the exit status.
pub(super) fn run(tool: &str, args: &[String]) -> Result<i32> {
    match tool {
        "appintentsmetadataprocessor" => look_for_intents(args),
        // These two read what the one above writes, so its warning is enough.
        "appintentsnltrainingprocessor" | "appshortcutstringsprocessor" => Ok(0),
        // Swift Build writes the file first, which LLVM does not take.
        "bitcode_strip" => match args {
            [file, remove, option, copy] if remove == "-r" && option == "-o" => {
                let options = slice::from_ref(remove);
                remove_with_llvm("llvm-bitcode-strip", options, file, copy, false)
            }
            _ => Err(refused(format!("this call is not supported: {args:?}"))),
        },
        "codesign" => super::signing::codesign(args),
        "copypng" => copy_picture(args),
        "derq" => super::signing::derq(args),
        "ditto" => copy_with_folders(args),
        "embeddedBinaryValidationUtility" => check_embedded(args),
        "ld" => link(args),
        // Swift Build wants a version in this form, and chooses some options by it.
        "libtool" if args == ["-V"] => {
            println!("Apple Inc. version cctools-1040");
            Ok(0)
        }
        "libtool" => run_llvm("llvm-libtool-darwin", args),
        "lipo" => run_llvm("llvm-lipo", args),
        "strip" => strip(args),
        "xcrun" => run_by_name(args),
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
    let status = Command::new(program).args(args).status()?;
    Ok(status.code().unwrap_or(1))
}

/// `xcrun <tool> <arguments>` or `xcrun --find <tool>`, which only scripts call: a tool of this
/// toolchain, or else a program on the `PATH`.
fn run_by_name(args: &[String]) -> Result<i32> {
    let (is_search, args) = match args {
        [option, args @ ..] if ["--find", "-find", "-f"].contains(&option.as_str()) => (true, args),
        _ => (false, args),
    };
    let [tool, args @ ..] = args else {
        return Err(refused("there is no tool to run".to_string()));
    };
    if tool.starts_with('-') {
        return Err(refused(format!("the option {tool} is not supported")));
    }
    let own = std::env::current_exe()?.with_file_name(tool);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let program = Some(own)
        .filter(|it| it.is_file())
        .or_else(|| crate::doctor::find_program(tool, &path));
    let Some(program) = program else {
        // The text and the status of Apple's.
        eprintln!(
            "xcrun: error: unable to find utility \"{tool}\", not a developer tool or in PATH"
        );
        return Ok(72);
    };
    if is_search {
        println!("{}", program.display());
        return Ok(0);
    }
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

/// What to say about an app with App Intents.
pub(crate) const APP_INTENTS: &str = "App Intents are not supported: Siri, Shortcuts and the \
                                      configuration of a widget do not find the ones of this app";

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
    if let Some(file) = file_with_intents(&fs::read_to_string(list)?) {
        println!("{file}: warning: {APP_INTENTS}");
    }
    Ok(0)
}

/// The first file in a list that imports `AppIntents`. A path in the list can have quotes and
/// backslashes, as in a shell.
fn file_with_intents(list: &str) -> Option<String> {
    let mut files = crate::settings::split_words(list).into_iter();
    files.find(|file| imports_app_intents(Path::new(file)))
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

/// Whether a Swift file imports `AppIntents`. Xcode then writes a description of the intents into
/// the app, which the system reads.
pub(crate) fn imports_app_intents(path: &Path) -> bool {
    path.extension().is_some_and(|it| it == "swift")
        && fs::read_to_string(path).is_ok_and(|text| {
            text.lines().any(|line| {
                let code = line.split("//").next().unwrap_or_default();
                let words = code.split([' ', '\t', ';', '.']);
                let mut words = words.filter(|word| !word.is_empty());
                // `import struct AppIntents.IntentParameter` is one too.
                words.any(|word| word == "import") && words.any(|word| word == "AppIntents")
            })
        })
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
    fn intents_are_found_below_a_folder_with_a_space() {
        let file = folder("my app").join("A.swift");
        fs::write(&file, "import AppIntents\n").unwrap();
        let file = file.to_str().unwrap().to_string();
        let list = format!("/gone/B.swift\n{}\n", file.replace(' ', "\\ "));
        assert_eq!(file_with_intents(&list), Some(file));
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

    #[test]
    fn a_script_finds_and_runs_a_tool_by_its_name() {
        let run = |args: &[&str]| run_by_name(&strings(args));
        assert_eq!(run(&["--find", "sh"]).unwrap(), 0);
        assert_eq!(run(&["sh", "-c", "exit 3"]).unwrap(), 3);
        // As with the one of Apple.
        assert_eq!(run(&["no-such-tool", "a"]).unwrap(), 72);
        assert_eq!(run(&["--find", "no-such-tool"]).unwrap(), 72);
        for args in [&["--sdk", "iphoneos", "sh"][..], &["--find"], &[]] {
            assert_eq!(run(args).unwrap_err().kind(), ErrorKind::Unsupported);
        }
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
