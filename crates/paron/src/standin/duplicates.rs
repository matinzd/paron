//! Symbols that two files of a program define.
//!
//! For the linker of LLVM, this is always an error. The one of Apple only prints a warning when it
//! removes code that nothing uses (`-dead_strip`) and takes all but one of the files out of static
//! libraries because something needs them. Everything then uses the definition that comes first in
//! the command, also the code beside the other ones. A weak symbol gives the same result, so this
//! marks the symbol as weak in a copy of each other file, and links again.
//!
//! The linker of LLVM can also find a duplicate in a file of a library that Apple's linker does not take.
//! `loading` says which ones, and the copy of the library does not have them.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::{Error, Result, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::slice;

use super::binaries::{listed, llvm, number, value};
use super::loading;
use crate::sign::{has_symbol_list, is_archive, members, places_of_slices};

const MESSAGE: &str = "duplicate symbol: ";

/// The content of files, by path.
type Contents = BTreeMap<String, Vec<u8>>;

#[derive(Debug, PartialEq)]
struct Duplicate {
    symbol: String,
    /// In the order in which the linker read them. Files with the same name in a library are here
    /// more than once.
    files: Vec<Place>,
}

/// An object file, or one in a library.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    path: String,
    member: Option<String>,
    /// The number of the file in its library.
    index: Option<usize>,
}

impl Place {
    fn read(text: &str) -> Place {
        let member = text
            .strip_suffix(')')
            .and_then(|it| it.rsplit_once('('))
            .filter(|(path, _)| Path::new(path).is_file());
        match member {
            Some((path, member)) => Place {
                path: path.to_string(),
                member: Some(member.to_string()),
                index: None,
            },
            None => Place {
                path: text.to_string(),
                member: None,
                index: None,
            },
        }
    }

    /// The object files with this name that define a symbol for all.
    fn objects(&self, data: &[u8], symbol: &str, options: &[String]) -> Result<Vec<Object<'_>>> {
        let mut objects = Vec::new();
        for slice in own_slices(data, options)? {
            let (start, image) = (slice.start, &data[slice]);
            match &self.member {
                Some(name) if is_archive(image) => {
                    let members = members(image).filter(|it| {
                        it.name == name.as_bytes()
                            && self.index.is_none_or(|index| index == it.index)
                    });
                    objects.extend(members.map(|it| (start + it.place.start, it.index)));
                }
                _ => objects.push((start, 0)),
            }
        }
        let objects = objects.into_iter();
        let objects = objects.filter(|(start, _)| defines(&data[*start..], symbol));
        let objects = objects.map(|(start, index)| Object {
            place: self,
            start,
            index,
        });
        Ok(objects.collect())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Object<'a> {
    place: &'a Place,
    /// Where it starts in the file.
    start: usize,
    /// Its number in the library.
    index: usize,
}

impl Object<'_> {
    fn is_always_there(&self, data: &[u8], options: &[String]) -> bool {
        let Place { path, member, .. } = self.place;
        is_always_there(path, member.is_some(), &data[self.start..], options)
    }

    /// The words of Apple's linker, which counts the files in a library.
    fn text(&self, options: &[String]) -> String {
        let Place { path, member, .. } = self.place;
        let Some(member) = member.as_ref().filter(|_| !path.ends_with(".o")) else {
            return path.clone();
        };
        // Only a file for several processors starts with something else than a library.
        let is_universal = fs::read(path).is_ok_and(|it| !is_archive(&it));
        let architecture = match after("-arch", options).filter(|_| is_universal) {
            Some(name) => format!("[{name}]"),
            None => String::new(),
        };
        format!("{path}{architecture}[{}]({member})", self.index)
    }
}

/// Whether the linker takes an object file in any case: one that is not in a library, or one in a library
/// that is loaded whole, which is also what our `ld -r` makes.
pub(super) fn is_always_there(
    path: &str,
    is_member: bool,
    object: &[u8],
    options: &[String],
) -> bool {
    let has = |option: &str| options.iter().any(|it| it == option);
    let mut pairs = options.windows(2);
    !is_member
        || has("-all_load")
        || pairs.any(|it| it[0] == "-force_load" && it[1] == path)
        || has("-ObjC") && has_objective_c(object)
}

/// Whether `-ObjC` loads this file of a library.
fn has_objective_c(object: &[u8]) -> bool {
    let is_reason = |(segment, section): (&[u8], &[u8])| {
        section == b"__objc_classlist"
            || section == b"__objc_catlist"
            || segment == b"__TEXT" && section.starts_with(b"__swift")
    };
    sections(object).is_some_and(|it| it.into_iter().any(is_reason))
}

/// The part of a file that the linker reads: all of it, or the part for its processor.
pub(super) fn own_slices(data: &[u8], options: &[String]) -> Result<Vec<Range<usize>>> {
    let mut slices = places_of_slices(data)?;
    if slices.iter().any(|it| it.start != 0) {
        let architecture = after("-arch", options).unwrap_or_default();
        slices.retain(|it| {
            let image = &data[it.clone()];
            match is_archive(image) {
                true => members(image).any(|it| is_for(&image[it.place], architecture)),
                false => is_for(image, architecture),
            }
        });
    }
    Ok(slices)
}

/// Whether an object file in a file for several processors is for this one.
fn is_for(object: &[u8], architecture: &str) -> bool {
    const ARM64: usize = 0x0100_000c;
    const X86_64: usize = 0x0100_0007;
    const ARM64E: usize = 2;
    let is_new = number(object, 8).is_some_and(|it| it & 0xff_ffff == ARM64E);
    match number(object, 4) {
        Some(ARM64) => architecture == if is_new { "arm64e" } else { "arm64" },
        Some(X86_64) => architecture == "x86_64",
        _ => false,
    }
}

/// Link with `-dead_strip`.
pub(super) fn link(options: &[String]) -> Result<i32> {
    let first = run(options)?;
    let repaired = match has_duplicates(&first) {
        true => link_again(options)?,
        false => None,
    };
    let (status, said) =
        repaired.unwrap_or_else(|| (first.status.code().unwrap_or(1), first.stderr));
    std::io::stderr().write_all(&said)?;
    Ok(status)
}

fn run(options: &[String]) -> Result<Output> {
    llvm("ld64.lld")?
        .args(options)
        .stdout(Stdio::inherit())
        .output()
}

fn has_duplicates(output: &Output) -> bool {
    !output.status.success() && String::from_utf8_lossy(&output.stderr).contains(MESSAGE)
}

/// Link with copies of the files that lose, and return the status and the messages. `None` when that is
/// not possible. A duplicate that is not in the program, because nothing uses it, does not count.
fn link_again(options: &[String]) -> Result<Option<(i32, Vec<u8>)>> {
    let folder = folder_for_copies(options);
    let _ = fs::remove_dir_all(&folder);
    let command = files_in(options)?;
    let (duplicates, smaller) = find(options, &command, &folder.join("names"))?;
    let mut contents = smaller.clone();
    for Place { path, .. } in duplicates.iter().flat_map(|it| &it.files) {
        if !contents.contains_key(path) {
            contents.insert(path.clone(), fs::read(path)?);
        }
    }
    let smaller: Vec<_> = smaller.keys().map(String::as_str).collect();
    let mut messages = Vec::new();
    let mut lost = Vec::new();
    for Duplicate { symbol, files } in &duplicates {
        let (mut always, mut others) = (Vec::new(), Vec::new());
        for file in files {
            let data = &contents[file.path.as_str()];
            let [object] = file.objects(data, symbol, options)?[..] else {
                return Ok(None);
            };
            match object.is_always_there(data, options) {
                true => always.push(object),
                false => others.push(object),
            }
        }
        let is_error = always.len() > 1;
        always.append(&mut others);
        let mut all = always.clone();
        messages.push((symbol.as_str(), always, is_error));

        all.sort_by_key(|it| {
            // One that only another file names is not in the command.
            let path = Path::new(&it.place.path);
            let place = command.iter().position(|file| file == path);
            (place.unwrap_or(command.len()), it.start)
        });
        lost.extend(all[1..].iter().map(|it| (symbol.as_str(), *it)));
    }
    let Some(copies) = weak_copies(&lost, &smaller, &contents, &folder)? else {
        return Ok(None);
    };
    // With `-x`, a program does not have the names that only it uses.
    let with_names: Vec<_> = options.iter().filter(|it| *it != "-x").cloned().collect();
    let (mut status, mut errors) = run_with(&with_names, &copies, &folder)?;
    if errors.contains(MESSAGE) {
        return Ok(None);
    }
    if status != 0 {
        return Ok(Some((status, errors.into_bytes())));
    }
    let program = after("-o", options).unwrap_or("a.out");
    if let Some(names) = symbols(&fs::read(program)?) {
        messages.retain(|(symbol, ..)| names.contains(symbol.as_bytes()));
    }
    if messages.iter().any(|(.., is_error)| *is_error) {
        // The linker says it for these symbols, when they are not weak.
        fs::remove_file(program)?;
        let is_error = |symbol: &str| messages.iter().any(|it| it.0 == symbol && it.2);
        lost.retain(|(symbol, _)| !is_error(symbol));
        let copies = weak_copies(&lost, &smaller, &contents, &folder)?.unwrap_or_default();
        let (status, errors) = run_with(options, &copies, &folder)?;
        return Ok(Some((status, errors.into_bytes())));
    }
    if with_names.len() < options.len() {
        (status, errors) = run_with(options, &copies, &folder)?;
    }
    let mut said = Vec::new();
    if !messages.is_empty() && !options.iter().any(|it| it == "-w") {
        for (symbol, files, _) in messages {
            writeln!(said, "ld: warning: duplicate symbol '{symbol}' in:")?;
            for file in files {
                writeln!(said, "    {}", file.text(options))?;
            }
        }
        if options.iter().any(|it| it == "-fatal_warnings") {
            writeln!(said, "ld: fatal warning(s) induced error (-fatal_warnings)")?;
            status = 1;
        }
    }
    said.extend(errors.into_bytes());
    if status == 0 {
        name_originals(options, &copies)?;
    }
    Ok(Some((status, said)))
}

/// All duplicates in the files that Apple's linker takes, and the content of each library in which the
/// linker of LLVM must not see some files.
///
/// Two files in a library can have the same name. The linker then reads a copy in which these have other
/// names. The copies are in `folder`.
fn find(
    options: &[String],
    command: &[PathBuf],
    folder: &Path,
) -> Result<(Vec<Duplicate>, Contents)> {
    fs::create_dir_all(folder)?;
    let list = folder.join("read").to_string_lossy().into_owned();
    let more = ["--error-limit=0", "-dependency_info", &list].map(str::to_string);
    let options = options.iter().filter(|it| *it != "-demangle").cloned();
    let options: Vec<_> = options.chain(more).collect();
    // By library: the names that more than one file has, and the files that are not in the program.
    let mut names = BTreeMap::<String, BTreeSet<Vec<u8>>>::new();
    let mut unused = BTreeMap::<String, BTreeSet<usize>>::new();
    let mut smaller = BTreeMap::new();
    let mut loaded = None;
    loop {
        let mut copies = Vec::new();
        let paths: BTreeSet<String> = names.keys().chain(unused.keys()).cloned().collect();
        for path in &paths {
            let mut data = match smaller.get(path) {
                Some(data) => Vec::clone(data),
                None => fs::read(path)?,
            };
            if let Some(names) = names.get(path) {
                number_members(&mut data, names, &options)?;
            }
            copies.push(Copy::new(
                path,
                folder.join(copies.len().to_string()),
                &data,
            )?);
        }
        let output = run(&with_copies(&options, &copies, folder)?)?;
        let mut found = read(&String::from_utf8_lossy(&output.stderr));
        let loaded = match &mut loaded {
            Some(loaded) => loaded,
            None => loaded.insert(loading::loaded(&options, &files_read(&list, command)?)?),
        };

        let mut is_done = true;
        let mut changed = BTreeSet::new();
        let mut libraries = HashMap::new();
        for file in found.iter_mut().flat_map(|it| &mut it.files) {
            let Some(name) = file.member.as_ref().map(|it| it.as_bytes().to_vec()) else {
                continue;
            };
            if !libraries.contains_key(&file.path) {
                let mut places = HashMap::<_, Vec<_>>::new();
                for (index, name) in names_in(&file.path, &options)? {
                    places.entry(name).or_default().push(index);
                }
                libraries.insert(file.path.clone(), places);
            }
            let index = match libraries[&file.path].get(&name).map(Vec::as_slice) {
                Some([index]) => Some(*index),
                _ => None,
            };
            if let Some(copy) = copies.iter().find(|it| it.path == Path::new(&file.path)) {
                file.path = copy.original.to_string();
            }
            file.index = index;
            let Some(index) = index else {
                is_done &= !names.entry(file.path.clone()).or_default().insert(name);
                continue;
            };
            let is_unused = !loaded.contains(&(file.path.clone(), index));
            if is_unused && unused.entry(file.path.clone()).or_default().insert(index) {
                changed.insert(file.path.clone());
            }
        }
        if is_done && changed.is_empty() {
            let mut libraries = HashMap::new();
            for file in found.iter_mut().flat_map(|it| &mut it.files) {
                let Some(index) = file.index else {
                    continue;
                };
                if !libraries.contains_key(&file.path) {
                    let names: HashMap<_, _> =
                        names_in(&file.path, &options)?.into_iter().collect();
                    libraries.insert(file.path.clone(), names);
                }
                let name = &libraries[&file.path][&index];
                file.member = Some(String::from_utf8_lossy(name).into_owned());
            }
            fs::remove_dir_all(folder)?;
            return Ok((found, smaller));
        }
        for path in changed {
            let data = without(&fs::read(&path)?, &unused[&path], &options, folder)?;
            smaller.insert(path, data);
        }
    }
}

/// The number and the name of each file in a library.
fn names_in(path: &str, options: &[String]) -> Result<Vec<(usize, Vec<u8>)>> {
    let data = fs::read(path)?;
    let mut names = Vec::new();
    for slice in own_slices(&data, options)? {
        names.extend(members(&data[slice]).map(|it| (it.index, it.name.to_vec())));
    }
    Ok(names)
}

/// The files that the linker read, in the order of the command. After these come the static libraries that
/// only another file names.
fn files_read(list: &str, command: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let list = fs::read(list)?;
    let read = list.split(|it| *it == 0);
    let read = read.filter_map(|it| {
        Some(PathBuf::from(
            str::from_utf8(it.strip_prefix(b"\x10")?).ok()?,
        ))
    });
    let read: BTreeSet<_> = read.collect();
    let mut files: Vec<PathBuf> = Vec::new();
    for file in command {
        if read.contains(file) && !files.contains(file) {
            files.push(file.clone());
        }
    }
    // The list also has the names of files in libraries, without the library.
    for file in read.difference(&files.iter().cloned().collect()) {
        let Ok(data) = fs::read(file) else {
            continue;
        };
        let mut slices = places_of_slices(&data)?.into_iter();
        if slices.any(|it| is_archive(&data[it])) {
            files.push(file.clone());
        }
    }
    Ok(files)
}

/// The library for this processor, in which the linker does not see some files. They keep their places,
/// because the messages have the numbers of the files.
fn without(
    data: &[u8],
    unused: &BTreeSet<usize>,
    options: &[String],
    folder: &Path,
) -> Result<Vec<u8>> {
    let mut library = Vec::new();
    for slice in own_slices(data, options)? {
        library.extend(&data[slice]);
    }
    if !has_symbol_list(&library) {
        // `llvm-ar` would add a list, and the files would get other numbers. A library has one, unless
        // somebody asked for none.
        return Ok(library);
    }
    let files = members(&library).filter(|it| unused.contains(&it.index));
    for place in files.map(|it| it.place).collect::<Vec<_>>() {
        // With other bytes at its start, it is not an object file.
        library[place][..4].fill(b' ');
    }
    // The first file is the list of the symbols, which `llvm-ar` only makes when there is none.
    let size = str::from_utf8(&library[56..66])
        .ok()
        .and_then(|it| it.trim().parse().ok());
    let end: usize = 68 + size.unwrap_or(0);
    library.drain(8..end.next_multiple_of(2));
    let path = folder.join("library.a");
    fs::write(&path, library)?;
    if !llvm("llvm-ar")?.arg("s").arg(&path).status()?.success() {
        return Err(Error::other("llvm-ar cannot list the symbols of a library"));
    }
    let library = fs::read(path)?;
    // Without a list there is no symbol left, and the linker would load each file.
    Ok(if has_symbol_list(&library) {
        library
    } else {
        b"!<arch>\n".to_vec()
    })
}

/// Write a number in the place of each of these names in a library.
fn number_members(data: &mut [u8], names: &BTreeSet<Vec<u8>>, options: &[String]) -> Result<()> {
    let mut places = Vec::new();
    for slice in own_slices(data, options)? {
        let image = &data[slice.clone()];
        if !is_archive(image) {
            continue;
        }
        let many = members(image).filter(|it| names.contains(it.name));
        places.extend(many.map(|it| {
            // Files in a library of GNU can share a long name, so the number goes into the header.
            let (start, length) = match image[it.header] {
                b'/' => (it.header, 16),
                _ => {
                    let start = it.name.as_ptr().addr() - image.as_ptr().addr();
                    (start, it.name.len())
                }
            };
            let start = slice.start + start;
            (start..start + length, it.index)
        }));
    }
    for (place, index) in &places {
        let mut number = *index;
        for byte in data[place.clone()].iter_mut().rev() {
            *byte = b"0123456789abcdefghijklmnopqrstuvwxyz"[number % 36];
            number /= 36;
        }
    }
    Ok(())
}

/// Copies of the files, in which these symbols are weak, and of the libraries that are smaller. `None` when
/// a file has none that can be weak, such as code for the optimizer of LLVM (`-flto`).
fn weak_copies<'a>(
    lost: &[(&str, Object<'a>)],
    smaller: &[&'a str],
    contents: &Contents,
    folder: &Path,
) -> Result<Option<Vec<Copy<'a>>>> {
    let mut files = BTreeMap::<&str, BTreeMap<usize, BTreeSet<&str>>>::new();
    files.extend(smaller.iter().map(|it| (*it, BTreeMap::new())));
    for (symbol, object) in lost {
        let objects = files.entry(&object.place.path).or_default();
        objects.entry(object.start).or_default().insert(symbol);
    }
    let mut copies = Vec::new();
    for (path, objects) in files {
        let mut data = contents[path].clone();
        for (start, symbols) in objects {
            if weaken(&mut data[start..], &symbols).is_none() {
                return Ok(None);
            }
        }
        let folder = folder.join(copies.len().to_string());
        copies.push(Copy::new(path, folder, &data)?);
    }
    Ok(Some(copies))
}

/// Link with these copies. The messages have the names of the real files.
fn run_with(options: &[String], copies: &[Copy], folder: &Path) -> Result<(i32, String)> {
    let output = run(&with_copies(options, copies, folder)?)?;
    let mut errors = String::from_utf8_lossy(&output.stderr).into_owned();
    for copy in copies {
        errors = errors.replace(&*copy.path.to_string_lossy(), copy.original);
    }
    Ok((output.status.code().unwrap_or(1), errors))
}

/// Read the messages of the linker, sorted by symbol as the ones of Apple's.
fn read(errors: &str) -> Vec<Duplicate> {
    let mut found = BTreeMap::<&str, Vec<Place>>::new();
    let mut lines = errors.lines().peekable();
    while let Some(line) = lines.next() {
        let Some((_, symbol)) = line.split_once(MESSAGE) else {
            continue;
        };
        // The first file is in the message for each other one.
        let mut is_first = true;
        let files = found.entry(symbol).or_default();
        while let Some(line) = lines.next_if(|it| it.starts_with(">>> ")) {
            let Some(place) = line.strip_prefix(">>> defined in ") else {
                continue;
            };
            // With debug information, this is the line of the source, and the file comes after it.
            let file = lines.next_if(|it| it.starts_with(">>>  "));
            let file = Place::read(file.map_or(place, |it| it[3..].trim_start()));
            if !is_first || files.is_empty() {
                files.push(file);
            }
            is_first = false;
        }
    }
    let found = found.into_iter().map(|(symbol, files)| Duplicate {
        symbol: symbol.to_string(),
        files,
    });
    found.filter(|it| it.files.len() > 1).collect()
}

/// The place for the copies, which `dsymutil` reads later. Xcode names a file in the folder for what
/// is made on the way.
fn folder_for_copies(options: &[String]) -> PathBuf {
    let near = after("-dependency_info", options).or_else(|| after("-o", options));
    PathBuf::from(near.unwrap_or("a.out").to_string() + ".duplicates")
}

/// The value of an option.
pub(super) fn after<'a>(name: &str, options: &'a [String]) -> Option<&'a str> {
    let mut pairs = options.windows(2);
    pairs.find(|it| it[0] == name).map(|it| it[1].as_str())
}

/// A copy of a file, with the folder to search for it.
#[derive(Debug)]
struct Copy<'a> {
    original: &'a str,
    folder: PathBuf,
    path: PathBuf,
}

impl<'a> Copy<'a> {
    fn new(original: &'a str, folder: PathBuf, data: &[u8]) -> Result<Self> {
        let original_path = Path::new(original);
        let mut path = folder.clone();
        // The linker finds a framework by the folder that has its name.
        let parent = original_path.parent().and_then(Path::file_name);
        path.extend(parent.filter(|it| it.to_string_lossy().ends_with(".framework")));
        fs::create_dir_all(&path)?;
        path.extend(original_path.file_name());
        fs::write(&path, data)?;
        Ok(Copy {
            original,
            folder,
            path,
        })
    }

    /// The option for the folder, when a search for the name of the file finds the file.
    fn search(&self, options: &[String]) -> Option<&'static str> {
        let original = Path::new(self.original);
        let name = original.file_name()?.to_str()?;
        let is_found = |it: Option<PathBuf>| it.is_some_and(|it| it == original);
        let library_name = name
            .strip_prefix("lib")
            .and_then(|it| it.strip_suffix(".a"));
        if is_found(library_name.and_then(|it| library(it, options))) {
            return Some("-L");
        }
        is_found(framework(name, options)).then_some("-F")
    }
}

/// The options for a library by its name.
const LIBRARIES: [&str; 4] = ["-needed-l", "-weak-l", "-hidden-l", "-l"];
const FRAMEWORKS: [&str; 3] = ["-framework", "-needed_framework", "-weak_framework"];

/// The files of the command, in its order.
fn files_in(options: &[String]) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut all = options.iter();
    while let Some(option) = all.next() {
        let library = LIBRARIES.iter().find_map(|it| option.strip_prefix(it));
        if option == "-filelist" {
            files.extend(listed(value(option, &mut all)?)?.iter().map(PathBuf::from));
        } else if FRAMEWORKS.contains(&option.as_str()) {
            files.extend(framework(value(option, &mut all)?, options));
        } else if let Some(name) = library {
            files.extend(self::library(name, options));
        } else {
            files.push(PathBuf::from(option));
        }
    }
    Ok(files)
}

/// The file that the linker finds for a name, in a folder of the options or in the SDK.
fn library(name: &str, options: &[String]) -> Option<PathBuf> {
    let in_sdk = in_sdk(["usr/lib", "usr/local/lib"], options);
    let mut folders = folders("-L", options).map(PathBuf::from).chain(in_sdk);
    folders.find_map(|folder| {
        let mut kinds = [".tbd", ".dylib", ".a"].iter();
        kinds.find_map(|kind| existing(folder.join(format!("lib{name}{kind}"))))
    })
}

fn framework(name: &str, options: &[String]) -> Option<PathBuf> {
    let in_sdk = in_sdk(["Library/Frameworks", "System/Library/Frameworks"], options);
    let mut folders = folders("-F", options).map(PathBuf::from).chain(in_sdk);
    folders.find_map(|folder| {
        let mut kinds = [".tbd", ""].iter();
        kinds.find_map(|kind| existing(folder.join(format!("{name}.framework/{name}{kind}"))))
    })
}

fn in_sdk(folders: [&str; 2], options: &[String]) -> impl Iterator<Item = PathBuf> {
    let sdk = after("-syslibroot", options).map(Path::new);
    sdk.into_iter()
        .flat_map(move |sdk| folders.map(|it| sdk.join(it)))
}

/// The folders of an option, which are in the same argument or in the next one.
fn folders<'a>(name: &str, options: &'a [String]) -> impl Iterator<Item = &'a str> {
    let mut options = options.iter();
    std::iter::from_fn(move || {
        let folder = options.find_map(|it| it.strip_prefix(name))?;
        match folder {
            "" => options.next().map(String::as_str),
            folder => Some(folder),
        }
    })
}

fn existing(path: PathBuf) -> Option<PathBuf> {
    path.exists().then_some(path)
}

/// The options with each copy in the place of its file. A file that the linker finds by its name, in
/// an option or in another file, has the folder of its copy before all others.
fn with_copies(options: &[String], copies: &[Copy], folder: &Path) -> Result<Vec<String>> {
    let replace = |file: &String| {
        let copy = copies.iter().find(|it| it.original == file);
        copy.map_or_else(|| file.clone(), |it| it.path.to_string_lossy().into_owned())
    };
    let mut all: Vec<String> = copies
        .iter()
        .filter_map(|it| Some(format!("{}{}", it.search(options)?, it.folder.display())))
        .collect();
    let mut options = options.iter();
    while let Some(option) = options.next() {
        all.push(replace(option));
        if option == "-filelist" {
            let files = listed(value(option, &mut options)?)?;
            let files: String = files.iter().map(|file| replace(file) + "\n").collect();
            let copy = folder.join(format!("{}.list", all.len()));
            fs::write(&copy, files)?;
            all.push(copy.to_string_lossy().into_owned());
        }
    }
    Ok(all)
}

/// Name the files again in the list of what the linker read, so that a change of one links again.
fn name_originals(options: &[String], copies: &[Copy]) -> Result<()> {
    let Some(info) = after("-dependency_info", options) else {
        return Ok(());
    };
    let list = fs::read(info)?;
    let names = list.split(|it| *it == 0).map(|name| {
        // The first byte says what the name is for.
        let copy = name.split_first().and_then(|(kind, name)| {
            let name = Path::new(str::from_utf8(name).ok()?);
            let copy = copies.iter().find(|it| it.path == name)?;
            Some([slice::from_ref(kind), copy.original.as_bytes()].concat())
        });
        copy.unwrap_or_else(|| name.to_vec())
    });
    fs::write(info, names.collect::<Vec<_>>().join(&0))
}

/// The names in a program.
fn symbols(data: &[u8]) -> Option<BTreeSet<&[u8]>> {
    let mut all = BTreeSet::new();
    for symbol in places_of_symbols(data)? {
        all.insert(name_of(data, symbol)?);
    }
    Some(all)
}

/// Mark these symbols of an object file as weak.
fn weaken(object: &mut [u8], symbols: &BTreeSet<&str>) -> Option<()> {
    const WEAK: u8 = 0x80;
    for symbol in places_of_symbols(object)? {
        let name = str::from_utf8(name_of(object, symbol)?).ok();
        if name.is_some_and(|it| symbols.contains(it)) && is_for_all(object, symbol) {
            object[symbol.entry + 6] |= WEAK;
        }
    }
    Some(())
}

/// Whether an object file defines a symbol for others. Code for the optimizer of LLVM (`-flto`) does not
/// say it here, and only the linker knows.
fn defines(object: &[u8], symbol: &str) -> bool {
    let Some(places) = places_of_symbols(object) else {
        return true;
    };
    places
        .into_iter()
        .any(|it| name_of(object, it) == Some(symbol.as_bytes()) && is_for_all(object, it))
}

/// Whether an object file defines a symbol for others, also when only this program sees it.
fn is_for_all(object: &[u8], symbol: SymbolPlace) -> bool {
    const DEFINED: u8 = 0x0f;
    object[symbol.entry + 4] & !0x10 == DEFINED
}

/// The names in an object file or a dynamic library that others can see, and whether it defines them.
pub(super) fn symbols_for_all(data: &[u8]) -> Option<Vec<(&[u8], bool)>> {
    // `N_STAB`, `N_TYPE` and `N_EXT` of `mach-o/nlist.h`.
    const FOR_DEBUGGERS: u8 = 0xe0;
    const KIND: u8 = 0x0e;
    const FOR_ALL: u8 = 0x01;
    let mut all = Vec::new();
    for symbol in places_of_symbols(data)? {
        let kind = data[symbol.entry + 4];
        if kind & (FOR_DEBUGGERS | FOR_ALL) == FOR_ALL {
            // `int a;` in C with `-fcommon` has no place yet, only a size.
            let value = &data[symbol.entry + 8..symbol.entry + 16];
            let is_defined = kind & KIND != 0 || value.iter().any(|it| *it != 0);
            all.push((name_of(data, symbol)?, is_defined));
        }
    }
    Some(all)
}

/// Where a symbol is, and where the names of all start.
#[derive(Clone, Copy)]
struct SymbolPlace {
    entry: usize,
    names: usize,
}

fn name_of(data: &[u8], symbol: SymbolPlace) -> Option<&[u8]> {
    let name = data.get(symbol.names + number(data, symbol.entry)?..)?;
    name.split(|it| *it == 0).next()
}

fn places_of_symbols(data: &[u8]) -> Option<Vec<SymbolPlace>> {
    const LC_SYMTAB: usize = 0x2;
    if number(data, 0)? != 0xfeed_facf {
        return None;
    }
    let mut all = Vec::new();
    for command in load_commands(data)? {
        if number(data, command)? == LC_SYMTAB {
            let (first, names) = (number(data, command + 8)?, number(data, command + 16)?);
            let count = number(data, command + 12)?;
            data.get(first..first + count * 16)?;
            all.extend((0..count).map(|index| SymbolPlace {
                entry: first + index * 16,
                names,
            }));
        }
    }
    Some(all)
}

/// Where the load commands of an object file start.
fn load_commands(data: &[u8]) -> Option<Vec<usize>> {
    let mut command = 32;
    let count = number(data, 16)?;
    let mut all = Vec::new();
    for _ in 0..count {
        all.push(command);
        command += number(data, command + 4).filter(|size| *size >= 8)?;
    }
    Some(all)
}

/// The names of the segments and sections of an object file.
fn sections(data: &[u8]) -> Option<Vec<(&[u8], &[u8])>> {
    const LC_SEGMENT_64: usize = 0x19;
    const SIZE: usize = 80;
    if number(data, 0)? != 0xfeed_facf {
        return None;
    }
    let mut all = Vec::new();
    for command in load_commands(data)? {
        if number(data, command)? != LC_SEGMENT_64 {
            continue;
        }
        for index in 0..number(data, command + 64)? {
            let section = data.get(command + 72 + index * SIZE..)?.get(..SIZE)?;
            let name = |at: usize| section[at..at + 16].split(|it| *it == 0).next();
            all.push((name(16)?, name(0)?));
        }
    }
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_messages_of_the_linker_say_which_files_have_a_symbol() {
        let folder = std::env::temp_dir().join("paron_duplicates_read");
        fs::create_dir_all(&folder).unwrap();
        let library = folder.join("libm (1).a");
        fs::write(&library, "").unwrap();
        let library = library.to_str().unwrap();
        let errors = format!(
            "ld64.lld: error: duplicate symbol: _f
>>> defined in a.c:1 (/source/a.c:1)
>>>            /objects/a.o
>>> defined in m.c:1
>>>            {library}(m.o)

ld64.lld: error: duplicate symbol: _d
>>> defined in /objects/a.o
>>> defined in {library}(m.o)

ld64.lld: error: duplicate symbol: _f
>>> defined in a.c:1 (/source/a.c:1)
>>>            /objects/a.o
>>> defined in /objects/k.o

ld64.lld: error: duplicate symbol: _h
>>> defined in {library}(m.o)
>>> defined in {library}(m.o)

ld64.lld: error: undefined symbol: _g
>>> referenced by /objects/a.o:(symbol _main+0x1)
"
        );
        let place = |path: &str, member: Option<&str>| Place {
            path: path.to_string(),
            member: member.map(str::to_string),
            index: None,
        };
        let a = place("/objects/a.o", None);
        let m = place(library, Some("m.o"));
        let k = place("/objects/k.o", None);
        let duplicate = |symbol: &str, files: &[&Place]| Duplicate {
            symbol: symbol.to_string(),
            files: files.iter().copied().cloned().collect(),
        };
        assert_eq!(
            read(&errors),
            [
                duplicate("_d", &[&a, &m]),
                duplicate("_f", &[&a, &m, &k]),
                duplicate("_h", &[&m, &m]),
            ]
        );
    }

    /// Needs the tools of LLVM, which every machine that builds on Linux has.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_symbol_can_be_in_an_object_and_in_a_library() {
        use super::super::binaries::run as tool;
        use std::process::Command;

        let folder = std::env::temp_dir().join("paron_duplicates_link");
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("Kit.framework")).unwrap();
        let path = |name: &str| folder.join(name).to_str().unwrap().to_string();
        let strings = |all: &[&str]| all.iter().map(|it| it.to_string()).collect::<Vec<_>>();
        let compile = |name: &str, processor: &str, text: &str| {
            let (source, object) = (path(&format!("{name}.c")), path(&format!("{name}.o")));
            fs::write(&source, text).unwrap();
            let target = format!("{processor}-apple-ios17.0-simulator");
            let options = ["-target", &target, "-O1", "-c", &source, "-o", &object];
            assert!(
                Command::new("clang")
                    .args(options)
                    .status()
                    .unwrap()
                    .success()
            );
            object
        };
        let library = |name: &str, objects: &[&str]| {
            let library = path(name);
            let options = [&["qcsD", "--format=darwin", &library], objects].concat();
            let status = llvm("llvm-ar").unwrap().args(options).status();
            assert!(status.unwrap().success());
            library
        };
        let main = "int f(void); int g(void); int h(void); extern int d;
                    int main(void) { return f() + g() + h() + d; }";
        let main = compile("main", "arm64", main);
        // The compiler must not put the number in the place of the call.
        let source = |number: u8, name: &str| {
            format!(
                "int d = {number}; __attribute__((noinline)) int f(void) {{ return {number}{number}; }}
                 int {name}(void) {{ return f() + d; }}"
            )
        };
        let one = compile("one", "arm64", &source(1, "g"));
        let two = compile("two", "arm64", &source(2, "h"));
        let intel = compile("intel", "x86_64", &source(2, "h"));
        let (arm, intel) = (library("arm.a", &[&two]), library("intel.a", &[&intel]));
        let two_library = path("libtwo.a");
        let lipo = ["-create", &arm, &intel, "-output", &two_library];
        assert_eq!(tool("lipo", &strings(&lipo)).unwrap(), 0);
        let one_library = library("libone.a", &[&one]);
        fs::copy(&arm, path("Kit.framework/Kit")).unwrap();

        let (main, one, two) = (main.as_str(), one.as_str(), two.as_str());
        let (one_library, two_library) = (one_library.as_str(), two_library.as_str());
        let (program, info, list) = (path("program"), path("info"), path("list"));
        let lto = path("program_lto.o");
        fs::write(&list, format!("{main}\n{one}\n{two_library}\n")).unwrap();
        let version = ["-platform_version", "ios-simulator", "17.0", "27.2"];
        let call = |files: &[&str]| {
            let start = ["-arch", "arm64", "-dead_strip", "-demangle", "-o", &program];
            let info = ["-dependency_info", &info, "-object_path_lto", &lto];
            let options = [&start[..], &version, &info, files].concat();
            link_again(&strings(&options)).unwrap()
        };
        // Which of the two functions the program has. The linker removes one that nothing calls, so
        // the code of both files calls the same.
        let functions = || {
            let program = fs::read(&program).unwrap();
            // `mov w0, #number`
            let code = |number: u32| (0x5280_0000 | number << 5).to_le_bytes();
            [11, 22].map(|number| program.chunks(4).any(|it| it == code(number)))
        };
        let warnings = |first: &str, second: &str| {
            let one = |symbol: &str| {
                format!("ld: warning: duplicate symbol '{symbol}' in:\n    {first}\n    {second}\n")
            };
            one("_d") + &one("_f")
        };
        let (search, frameworks) = (
            format!("-L{}", folder.display()),
            format!("-F{}", folder.display()),
        );
        let in_library = |library: &str, name: &str| format!("{library}[2]({name})");
        let (first, second) = (
            in_library(one_library, "one.o"),
            in_library(&format!("{two_library}[arm64]"), "two.o"),
        );
        let kit = in_library(&path("Kit.framework/Kit"), "two.o");
        // In every order of the command, the first definition wins. The linker of LLVM reads the
        // objects before the libraries, and `needs` before the library that it needs.
        let only_h = compile(
            "only_h",
            "arm64",
            "int h(void); int main(void) { return h(); }",
        );
        let needs = "int d = 2; int g(void);
                     __attribute__((noinline, optnone)) int f(void) { return 22; }
                     int h(void) { return f() + g() + d; }";
        let needs = library("libneeds.a", &[&compile("needs", "arm64", needs)]);
        let needed = in_library(&needs, "needs.o");
        let library_first: &[&str] = &[main, two_library, one];
        for (files, one_wins, first, second) in [
            (&[main, one, two_library][..], true, one, &second),
            (library_first, false, one, &second),
            (&[two_library, one, main], false, one, &second),
            (&[&only_h, one_library, &needs], true, &needed, &first),
            (&[&only_h, &needs, one_library], false, &needed, &first),
            (&["-filelist", &list], true, one, &second),
            (&[main, one, &search, "-ltwo"], true, one, &second),
            (
                &[main, one, &frameworks, "-framework", "Kit"],
                true,
                one,
                &kit,
            ),
            (&[main, one_library, two_library], true, &first, &second),
            (
                &[main, two_library, "-force_load", one_library],
                false,
                &first,
                &second,
            ),
        ] {
            let _ = fs::remove_file(&program);
            let (status, said) = call(files).expect("no error");
            let said = String::from_utf8(said).unwrap();
            assert_eq!((status, said), (0, warnings(first, second)), "{files:?}");
            assert_eq!(functions(), [one_wins, !one_wins], "{files:?}");
            // A change of the library links again.
            let read = String::from_utf8(fs::read(&info).unwrap()).unwrap();
            let mut both = [first, second].into_iter();
            let loser = both.find(|it| it.contains("one.o") != one_wins).unwrap();
            let loser = loser.split('[').next().unwrap();
            // The one that wins stays as it is.
            let copies = fs::read_dir(format!("{info}.duplicates")).unwrap();
            let copies = copies.filter(|it| it.as_ref().unwrap().path().is_dir());
            assert_eq!(copies.count(), 1, "{files:?}");
            let name = Path::new(loser).file_name().unwrap();
            let parent = if loser.ends_with("/Kit") {
                "Kit.framework"
            } else {
                ""
            };
            let copy = Path::new(&format!("{info}.duplicates/0"))
                .join(parent)
                .join(name);
            assert!(copy.is_file(), "{copy:?}");
            assert!(read.contains(&format!("\0\x10{loser}\0")), "{read:?}");
            assert!(
                !read.contains(&format!("\0\x10{info}.duplicates")),
                "{read:?}"
            );
        }

        let quiet = call(&[main, one, two_library, "-w"]);
        assert_eq!(quiet, Some((0, Vec::new())));
        let (status, said) = call(&[main, one, two_library, "-fatal_warnings"]).unwrap();
        assert_eq!(status, 1);
        assert!(said.ends_with(b"ld: fatal warning(s) induced error (-fatal_warnings)\n"));

        // The message of the linker, in which the files have their own names.
        let error = |files: &[&str]| {
            let _ = fs::remove_file(&program);
            let (status, said) = call(files).expect("an error of the linker");
            let said = String::from_utf8(said).unwrap();
            assert_eq!(status, 1, "{files:?}: {said}");
            assert!(!Path::new(&program).exists());
            assert!(!said.contains(".duplicates"), "{said}");
            said
        };
        let is_error = |files: &[&str]| {
            let said = error(files);
            said.contains("duplicate symbol: f\n")
        };

        // Both files are there in any case.
        for files in [
            &[main, one, two][..],
            &[main, one, "-force_load", two_library],
            &[main, "-all_load", one_library, two_library],
        ] {
            assert!(is_error(files), "{files:?}");
        }

        // `-ObjC` loads a file with one of these in any case.
        let reasons = [
            "__DATA,__objc_classlist",
            "__DATA,__objc_catlist",
            "__TEXT,__swift5_types",
        ];
        for (index, reason) in reasons.into_iter().enumerate() {
            let make = |number: u8, name: &str| {
                let text = format!(
                    "__attribute__((section(\"{reason}\"), used)) const long list_{name} = 0; {}",
                    source(number, name)
                );
                let object = compile(&format!("{name}{index}"), "arm64", &text);
                library(&format!("lib{name}{index}.a"), &[&object])
            };
            let (first, second) = (make(1, "g"), make(2, "h"));
            assert!(call(&[main, &first, &second]).is_some(), "{reason}");
            assert!(is_error(&[main, &first, &second, "-ObjC"]), "{reason}");
            assert!(is_error(&[main, one, &second, "-ObjC"]), "{reason}");
            let one_of_them = call(&[main, &first, two_library, "-ObjC"]);
            assert!(one_of_them.is_some(), "{reason}");
        }

        // Nothing uses the symbol, so it is not in the program.
        let unused = |number: u8, name: &str| {
            let text = format!(
                "int unused(void) {{ return {number}; }} int {name}(void) {{ return {number}; }}"
            );
            compile(&format!("unused_{name}"), "arm64", &text)
        };
        let (first, second) = (unused(1, "g"), unused(2, "h"));
        let only = "int g(void); int h(void); int main(void) { return g() + h(); }";
        let only = compile("only_g_h", "arm64", only);
        for more in [
            &["-fatal_warnings"][..],
            &["-ObjC"],
            &["-all_load"],
            &["-x"],
        ] {
            let options = [&[only.as_str(), &first, &second], more].concat();
            assert_eq!(call(&options), Some((0, Vec::new())), "{more:?}");
        }
        // Other errors do not name it.
        assert!(!error(&[main, &first, &second]).contains("duplicate symbol"));
        let both = |number: u8, name: &str| {
            let text = source(number, name) + "int unused(void) { return 3; }";
            compile(&format!("both_{name}"), "arm64", &text)
        };
        let said = error(&[main, &both(1, "g"), &both(2, "h")]);
        assert!(said.contains("duplicate symbol: f\n"), "{said}");
        assert!(!said.contains("unused"), "{said}");

        // The folder is in the next argument.
        let folder_name = folder.to_str().unwrap();
        for files in [
            &["-L", folder_name, "-ltwo"][..],
            &["-F", folder_name, "-framework", "Kit"],
        ] {
            let (status, _) = call(&[&[main, one], files].concat()).expect("no error");
            assert_eq!(status, 0, "{files:?}");
        }

        // Another library has the name of the one that loses.
        fs::create_dir_all(folder.join("other")).unwrap();
        let other = compile("other", "arm64", "int other(void) { return 5; }");
        library("other/libtwo.a", &[&other]);
        let main = "int other(void); int f(void); int g(void); int h(void); extern int d;
                    int main(void) { return f() + g() + h() + d + other(); }";
        let main = compile("main_other", "arm64", main);
        let search = path("other");
        let (status, _) =
            call(&[&main, one, two_library, &format!("-L{search}"), "-ltwo"]).unwrap();
        assert_eq!(status, 0);

        // Code for the optimizer has no symbols that can be weak here.
        let bitcode = path("bitcode.o");
        let target = "arm64-apple-ios17.0-simulator";
        let options = [
            "-target",
            target,
            "-flto",
            "-c",
            &path("two.c"),
            "-o",
            &bitcode,
        ];
        assert!(
            Command::new("clang")
                .args(options)
                .status()
                .unwrap()
                .success()
        );
        let bitcode = library("libbitcode.a", &[&bitcode]);
        assert_eq!(call(&[&path("main.o"), one, &bitcode]), None);
        let only = "int f(void); int main(void) { return f(); }";
        let only = compile("only_f", "arm64", only);
        let (status, said) = call(&[&only, &bitcode, two]).expect("it comes first");
        assert_eq!(status, 0, "{}", String::from_utf8_lossy(&said));

        // A file that only uses the symbol does not count.
        let mut user = fs::read(path("main.o")).unwrap();
        let before = user.clone();
        assert!(!defines(&user, "_f"));
        weaken(&mut user, &BTreeSet::from(["_f"]));
        assert_eq!(user, before);

        // Two files of a library with the same name: the first one wins.
        fs::create_dir_all(folder.join("same")).unwrap();
        let same = compile("same/two", "arm64", &source(1, "g"));
        for (name, files, expected) in [
            ("libfirst.a", [same.as_str(), two], [true, false]),
            ("libsecond.a", [two, same.as_str()], [false, true]),
        ] {
            let library = library(name, &files);
            let (status, said) = call(&[&path("main.o"), &library]).expect("no error");
            let [first, second] = [2, 3].map(|it| format!("{library}[{it}](two.o)"));
            let said = String::from_utf8(said).unwrap();
            assert_eq!((status, said), (0, warnings(&first, &second)));
            assert_eq!(functions(), expected);
        }

        // The part of the library for another processor has other files.
        fs::create_dir_all(folder.join("intel")).unwrap();
        let intel = compile("intel/two", "x86_64", &source(2, "h"));
        let intel = library("intel_twice.a", &[&path("intel.o"), &intel, &intel]);
        let arm = library("arm_twice.a", &[&same, two]);
        let both = path("libboth.a");
        let lipo = ["-create", &intel, &arm, "-output", &both];
        assert_eq!(tool("lipo", &strings(&lipo)).unwrap(), 0);
        let (status, said) = call(&[&path("main.o"), &both]).expect("no error");
        let [first, second] = [2, 3].map(|it| format!("{both}[arm64][{it}](two.o)"));
        let said = String::from_utf8(said).unwrap();
        assert_eq!((status, said), (0, warnings(&first, &second)));
        assert_eq!(functions(), [true, false]);

        // Only the program sees the symbol, and `-x` leaves its name out.
        let hidden = |number: u8, name: &str| {
            let text = format!(
                "__attribute__((visibility(\"hidden\"), noinline, optnone)) int f(void) {{ return {number}; }}
                 int {name}(void) {{ return f(); }}"
            );
            compile(&format!("hidden_{name}"), "arm64", &text)
        };
        let (first, second) = (hidden(1, "g"), hidden(2, "h"));
        let only = path("only_g_h.o");
        assert!(is_error(&[&only, &first, &second, "-x"]));
        let second = library("libhidden.a", &[&second]);
        let (status, said) = call(&[&only, &first, &second, "-x"]).expect("no error");
        let said = String::from_utf8(said).unwrap();
        let second = in_library(&second, "hidden_h.o");
        let expected =
            format!("ld: warning: duplicate symbol '_f' in:\n    {first}\n    {second}\n");
        assert_eq!((status, said), (0, expected));
        let linked = fs::read(&program).unwrap();
        assert!(!symbols(&linked).unwrap().contains(&b"_f"[..]));

        // The linker reads the second one first, and the first one still wins.
        let needs = "int d = 2; int g(void);
                     __attribute__((noinline, optnone)) int f(void) { return 22; }
                     int h(void) { return f() + g() + d; }";
        let needs = compile("needs_first", "arm64", needs);
        let library_of_both = library("liborder.a", &[one, &needs]);
        let (status, _) = call(&[&only_h, &library_of_both]).expect("no error");
        assert_eq!((status, functions()), (0, [true, false]));

        // Apple's linker sorts the names: with `b` it takes the second file of the library, which has
        // `f` too. The linker of LLVM takes the first file, because it reads `f` before `b`.
        let uses = "int f(void); int b(void); int main(void) { return f() + b(); }";
        let uses = compile("uses_f_b", "arm64", uses);
        let alone = "__attribute__((noinline)) int f(void) { return 11; }";
        let alone = compile("alone", "arm64", alone);
        let with_b =
            "__attribute__((noinline)) int f(void) { return 22; } int b(void) { return 3; }";
        let with_b = compile("with_b", "arm64", with_b);
        let taken = library("libtaken.a", &[&alone, &with_b]);
        let [first, second] = [(2, "alone"), (3, "with_b")]
            .map(|(index, name)| format!("{taken}[{index}]({name}.o)"));
        // Here `b` is only for the second round, so both files are there.
        let uses_e = "int e(void); int f(void); int main(void) { return e() + f(); }";
        let uses_e = compile("uses_e_f", "arm64", uses_e);
        let needs_b = "int b(void); int e(void) { return b(); }";
        let needs_b = library("libneeds_b.a", &[&compile("needs_b", "arm64", needs_b)]);
        // This library is only in an object file, and it needs `b` in the first round.
        let names_library = "__asm__(\".linker_option \\\"-lneeds_b\\\"\");";
        let names_library = format!(
            "{names_library} int e(void); int f(void); int b(void);
                                     int main(void) {{ return e() + f() + b(); }}"
        );
        let names_library = compile("names_library", "arm64", &names_library);
        let in_folder = format!("-L{}", folder.display());
        let one_symbol = |first: &str, second: &str| {
            format!("ld: warning: duplicate symbol '_f' in:\n    {first}\n    {second}\n")
        };
        for (files, expected, said) in [
            (&[uses.as_str(), &taken][..], [false, true], ""),
            (&[&uses, &in_folder, "-ltaken"], [false, true], ""),
            (&[&names_library, &taken, &in_folder], [false, true], ""),
            (
                &[&uses_e, &taken, &needs_b],
                [true, false],
                &one_symbol(&first, &second),
            ),
            (
                &[&uses, &taken, one],
                [false, true],
                &one_symbol(one, &second),
            ),
            (
                &[&taken, &uses, one],
                [false, true],
                &one_symbol(one, &second),
            ),
        ] {
            let (status, messages) = call(files).expect("no error");
            let messages = String::from_utf8(messages).unwrap();
            assert_eq!((status, messages.as_str()), (0, said), "{files:?}");
            assert_eq!(functions(), expected, "{files:?}");
            let read = String::from_utf8(fs::read(&info).unwrap()).unwrap();
            assert!(
                !read.contains(&format!("\0\x10{info}.duplicates")),
                "{read:?}"
            );
        }

        // A dynamic library before the library has `a`, so nothing takes the second file for it.
        let uses_all = "int a(void); int x(void); int y(void);
                        int main(void) { return a() + x() + y(); }";
        let uses_all = compile("uses_all", "arm64", uses_all);
        let only_x = "__attribute__((noinline)) int x(void) { return 11; }";
        let only_x = compile("only_x", "arm64", only_x);
        let with_x = "int a(void) { return 3; } int y(void) { return 4; }
                      __attribute__((noinline)) int x(void) { return 22; }";
        let with_x = compile("with_x", "arm64", with_x);
        let in_dynamic = compile("in_dynamic", "arm64", "int a(void) { return 5; }");
        let dynamic = path("libdynamic.dylib");
        let options = ["-dylib", "-arch", "arm64", "-o", &dynamic, &in_dynamic];
        let linked = llvm("ld64.lld")
            .unwrap()
            .args(options)
            .args(version)
            .status();
        assert!(linked.unwrap().success());
        let list = path("liblist.tbd");
        let text = "--- !tapi-tbd\ntbd-version: 4\ntargets: [ arm64-ios-simulator ]\n\
                    install-name: '/usr/lib/liblist.dylib'\nexports:\n\
                    \x20 - targets: [ arm64-ios-simulator ]\n    symbols: [ _a ]\n...\n";
        fs::write(&list, text).unwrap();
        let both_x = library("libboth_x.a", &[&only_x, &with_x]);
        for (files, expected) in [
            (&[&uses_all, &dynamic, &both_x], [true, false]),
            (&[&uses_all, &list, &both_x], [true, false]),
            (&[&uses_all, &both_x, &dynamic], [false, true]),
        ] {
            let (status, said) = call(&files.map(String::as_str)).expect("no error");
            let said = String::from_utf8(said).unwrap();
            assert_eq!(
                (status, said.is_empty()),
                (0, expected[1]),
                "{files:?}: {said}"
            );
            assert_eq!(functions(), expected, "{files:?}");
        }

        // The app of a bundle with tests uses `a` too, but the bundle does not need it.
        let app = compile(
            "app",
            "arm64",
            "int a(void); int main(void) { return a(); }",
        );
        let loader = path("loader");
        let options = ["-arch", "arm64", "-o", &loader, &app, &dynamic];
        let linked = llvm("ld64.lld")
            .unwrap()
            .args(options)
            .args(version)
            .status();
        assert!(linked.unwrap().success());
        let tests = "int x(void); int y(void); int tests(void) { return x() + y(); }";
        let tests = compile("tests", "arm64", tests);
        let files = ["-bundle", "-bundle_loader", &loader, &tests, &both_x];
        let (status, said) = call(&files).expect("no error");
        assert_eq!((status, said.is_empty()), (0, false));
        assert_eq!(functions(), [true, false]);

        // A library of GNU has long names in a file of its own, and one file here is not an object.
        fs::create_dir_all(folder.join("text")).unwrap();
        let text = path("text/a_long_name_of_a_file.o");
        fs::write(&text, "This is not an object.").unwrap();
        let [alone, with_b] = [
            ("alone", "a_long_name_of_a_file.o"),
            ("with_b", "another_long_name.o"),
        ]
        .map(|(from, to)| {
            fs::copy(path(&format!("{from}.o")), path(to)).unwrap();
            path(to)
        });
        let gnu = path("libgnu.a");
        let options = ["qcsD", "--format=gnu", &gnu, &text, &alone, &with_b];
        assert!(
            llvm("llvm-ar")
                .unwrap()
                .args(options)
                .status()
                .unwrap()
                .success()
        );
        assert_eq!(call(&[&uses, &gnu]), Some((0, Vec::new())));
        assert_eq!(functions(), [false, true]);

        // LLVM cannot read the code for its optimizer that a newer version put into an object.
        let newer = "__attribute__((noinline)) int f(void) { return 11; }
                     asm(\".section __LLVM,__bitcode\\n .ascii \\\"BC\\\\300\\\\336 newer\\\"\");";
        let newer = compile("newer", "arm64", newer);
        let with_newer = library("libwith_newer.a", &[&newer, &with_b]);
        assert_eq!(call(&[&uses, &with_newer]), Some((0, Vec::new())));
        assert_eq!(functions(), [false, true]);

        // A library without a list of symbols keeps all its files.
        let no_list = path("libno_list.a");
        let options = ["qcSD", &no_list, &with_b, &alone];
        assert!(
            llvm("llvm-ar")
                .unwrap()
                .args(options)
                .status()
                .unwrap()
                .success()
        );
        let data = fs::read(&no_list).unwrap();
        let hidden = without(&data, &BTreeSet::from([2]), &[], &folder).unwrap();
        assert_eq!(hidden, data);

        // The linker does not load the first one with the name.
        let lost = "int f(void) { return 33; } int lost(void) { return 3; }";
        let lost = compile("same/two", "arm64", lost);
        let loaded =
            "__attribute__((section(\"__DATA,__objc_classlist\"), used)) const long list = 0;";
        let loaded = compile("two", "arm64", &(source(2, "h") + loaded));
        let twins = library("libtwins.a", &[&lost, &loaded]);
        let files = [&twins, one, &path("main.o")];
        let (status, said) = call(&files).expect("no error");
        let said = String::from_utf8(said).unwrap();
        let expected = warnings(one, &format!("{twins}[3](two.o)"));
        assert_eq!((status, said), (0, expected));
        assert_eq!(functions(), [false, true]);
        assert!(is_error(&[&files[..], &["-ObjC"]].concat()));
    }
}
