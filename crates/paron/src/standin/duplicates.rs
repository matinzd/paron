//! Symbols that two files of a program define.
//!
//! For the linker of LLVM, this is always an error. The one of Apple only prints a warning when it
//! removes code that nothing uses (`-dead_strip`) and takes all but one of the files out of static
//! libraries because something needs them. Everything then uses the definition that comes first,
//! also the code beside the other ones. A weak symbol gives the same result, so this marks the
//! symbol as weak in a copy of each later file, and links again.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Error, ErrorKind, Result, Write};
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::slice;

use super::binaries::{listed, llvm, number, value};
use crate::sign::{is_archive, members, places_of_slices};

const MESSAGE: &str = "duplicate symbol: ";

#[derive(Debug, PartialEq)]
struct Duplicate {
    symbol: String,
    /// The first one is what the program uses.
    files: Vec<Place>,
}

/// An object file, or one in a library.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    path: String,
    member: Option<String>,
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
            },
            None => Place {
                path: text.to_string(),
                member: None,
            },
        }
    }

    /// Whether the linker takes it in any case: an object file, or one in a library that is loaded
    /// whole, which is also what our `ld -r` makes.
    fn is_always_there(&self, options: &[String]) -> bool {
        let mut pairs = options.windows(2);
        self.member.is_none()
            || options.iter().any(|it| it == "-all_load")
            || pairs.any(|it| it[0] == "-force_load" && it[1] == self.path)
    }

    /// The words of Apple's linker, which counts the files in a library.
    fn text(&self, options: &[String]) -> Result<String> {
        let is_library = !self.path.ends_with(".o");
        let Some(member) = self.member.as_ref().filter(|_| is_library) else {
            return Ok(self.path.clone());
        };
        let data = fs::read(&self.path)?;
        let places = places_of_slices(&data)?;
        let index = places.iter().find_map(|place| {
            let mut members = members(&data[place.clone()]);
            Some(members.find(|it| it.name == member.as_bytes())?.index)
        });
        let index = index.unwrap_or_default();
        let is_universal = places.iter().any(|it| it.start != 0);
        let architecture = match after("-arch", options).filter(|_| is_universal) {
            Some(name) => format!("[{name}]"),
            None => String::new(),
        };
        Ok(format!("{}{architecture}[{index}]({member})", self.path))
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

/// Link with copies of the files that lose, and return the status and the messages. `None` when the
/// duplicates are errors.
fn link_again(options: &[String]) -> Result<Option<(i32, Vec<u8>)>> {
    // All of them, with the names that the files have.
    let raw = options.iter().filter(|it| *it != "-demangle").cloned();
    let raw = run(&raw
        .chain(["--error-limit=0".to_string()])
        .collect::<Vec<_>>())?;
    let duplicates = read(&String::from_utf8_lossy(&raw.stderr));
    let is_error = |it: &Duplicate| {
        let all = it.files.iter();
        all.filter(|it| it.is_always_there(options)).count() > 1
    };
    if duplicates.iter().any(is_error) {
        return Ok(None);
    }
    let mut lost = BTreeMap::<&str, BTreeMap<Option<&str>, BTreeSet<&str>>>::new();
    for duplicate in &duplicates {
        for file in &duplicate.files[1..] {
            let members = lost.entry(&file.path).or_default();
            let symbols = members.entry(file.member.as_deref()).or_default();
            symbols.insert(&duplicate.symbol);
        }
    }
    let folder = folder_for_copies(options);
    let _ = fs::remove_dir_all(&folder);
    let mut copies = Vec::new();
    for (index, (path, members)) in lost.iter().enumerate() {
        let mut data = fs::read(path)?;
        for (member, symbols) in members {
            weaken(&mut data, *member, symbols).ok_or_else(|| {
                let message = format!("{path}: cannot read the symbols of this file");
                Error::new(ErrorKind::InvalidData, message)
            })?;
        }
        let folder = folder.join(index.to_string());
        let copy = Copy::new(path, folder);
        fs::create_dir_all(copy.path.parent().unwrap_or(&copy.folder))?;
        fs::write(&copy.path, data)?;
        copies.push(copy);
    }
    let output = run(&with_copies(options, &copies, &folder)?)?;
    if has_duplicates(&output) {
        return Ok(None);
    }
    let mut said = Vec::new();
    let mut status = output.status.code().unwrap_or(1);
    if !options.iter().any(|it| it == "-w") {
        for Duplicate { symbol, files } in &duplicates {
            writeln!(said, "ld: warning: duplicate symbol '{symbol}' in:")?;
            let (first, rest): (Vec<_>, Vec<_>) =
                files.iter().partition(|it| it.is_always_there(options));
            for file in first.into_iter().chain(rest) {
                writeln!(said, "    {}", file.text(options)?)?;
            }
        }
        if options.iter().any(|it| it == "-fatal_warnings") {
            writeln!(said, "ld: fatal warning(s) induced error (-fatal_warnings)")?;
            status = 1;
        }
    }
    said.extend(output.stderr);
    if status == 0 {
        name_originals(options, &copies)?;
    }
    Ok(Some((status, said)))
}

/// Read the messages of the linker, sorted by symbol as the ones of Apple's.
fn read(errors: &str) -> Vec<Duplicate> {
    let mut found = BTreeMap::<&str, Vec<Place>>::new();
    let mut lines = errors.lines().peekable();
    while let Some(line) = lines.next() {
        let Some((_, symbol)) = line.split_once(MESSAGE) else {
            continue;
        };
        let files = found.entry(symbol).or_default();
        while let Some(line) = lines.next_if(|it| it.starts_with(">>> ")) {
            let Some(place) = line.strip_prefix(">>> defined in ") else {
                continue;
            };
            // With debug information, this is the line of the source, and the file comes after it.
            let file = lines.next_if(|it| it.starts_with(">>>  "));
            let file = Place::read(file.map_or(place, |it| it[3..].trim_start()));
            if !files.contains(&file) {
                files.push(file);
            }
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
fn after<'a>(name: &str, options: &'a [String]) -> Option<&'a str> {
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
    fn new(original: &'a str, folder: PathBuf) -> Self {
        let original_path = Path::new(original);
        let mut path = folder.clone();
        // The linker finds a framework by the folder that has its name.
        let parent = original_path.parent().and_then(Path::file_name);
        path.extend(parent.filter(|it| it.to_string_lossy().ends_with(".framework")));
        path.extend(original_path.file_name());
        Copy {
            original,
            folder,
            path,
        }
    }
}

/// The options with each copy in the place of its file. The folders of the copies come before all
/// others, for a file that has only a name in an option, or in another file.
fn with_copies(options: &[String], copies: &[Copy], folder: &Path) -> Result<Vec<String>> {
    let replace = |file: &String| {
        let copy = copies.iter().find(|it| it.original == file);
        copy.map_or_else(|| file.clone(), |it| it.path.to_string_lossy().into_owned())
    };
    let mut all: Vec<String> = copies
        .iter()
        .flat_map(|it| ["-L", "-F"].map(|option| format!("{option}{}", it.folder.display())))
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

/// Mark the symbols as weak in an object file, or in the files of a library with this name.
fn weaken(data: &mut [u8], member: Option<&str>, symbols: &BTreeSet<&str>) -> Option<()> {
    let mut count = 0;
    for place in places_of_slices(data).ok()? {
        let image = &data[place.clone()];
        let objects: Vec<usize> = match member {
            Some(name) if is_archive(image) => members(image)
                .filter(|it| it.name == name.as_bytes())
                .map(|it| place.start + it.place.start)
                .collect(),
            _ => vec![place.start],
        };
        for start in objects {
            count += weaken_object(&mut data[start..], symbols)?;
        }
    }
    (count >= symbols.len()).then_some(())
}

/// The number of symbols that are weak now.
fn weaken_object(data: &mut [u8], symbols: &BTreeSet<&str>) -> Option<usize> {
    const DEFINED_FOR_ALL: u8 = 0x0f;
    const WEAK: u8 = 0x80;
    if number(data, 0)? != 0xfeed_facf {
        // For an older processor, in a file for several.
        return Some(0);
    }
    let mut command = 32;
    let mut count = 0;
    for _ in 0..number(data, 16)? {
        if number(data, command)? == 0x2 {
            let (first, names) = (number(data, command + 8)?, number(data, command + 16)?);
            for index in 0..number(data, command + 12)? {
                let symbol = first + index * 16;
                let name = data.get(names + number(data, symbol)?..)?;
                let name = name.split(|it| *it == 0).next()?;
                let is_wanted = str::from_utf8(name).is_ok_and(|it| symbols.contains(it));
                // Without the bit for a symbol that only this program sees.
                if is_wanted && data[symbol + 4] & !0x10 == DEFINED_FOR_ALL {
                    data[symbol + 6] |= WEAK;
                    count += 1;
                }
            }
        }
        command += number(data, command + 4).filter(|size| *size >= 8)?;
    }
    Some(count)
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
>>> defined in m.c:1
>>>            {library}(m.o)
>>> defined in /objects/k.o

ld64.lld: error: undefined symbol: _g
>>> referenced by /objects/a.o:(symbol _main+0x1)
"
        );
        let place = |path: &str, member: Option<&str>| Place {
            path: path.to_string(),
            member: member.map(str::to_string),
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
            [duplicate("_d", &[&a, &m]), duplicate("_f", &[&a, &m, &k])]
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
        fs::write(&list, format!("{main}\n{one}\n{two_library}\n")).unwrap();
        let call = |files: &[&str]| {
            let version = ["-platform_version", "ios-simulator", "17.0", "27.2"];
            let start = ["-arch", "arm64", "-dead_strip", "-demangle", "-o", &program];
            let options = [&start[..], &version, &["-dependency_info", &info], files].concat();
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
        let library_first: &[&str] = &[main, two_library, one];
        for (files, one_wins, first, second) in [
            (&[main, one, two_library][..], true, one, &second),
            (library_first, false, one, &second),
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
            let loser = if one_wins { second } else { first };
            let loser = loser.split('[').next().unwrap();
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

        // Both files are there in any case.
        for files in [
            &[main, one, two][..],
            &[main, one, "-force_load", two_library],
            &[main, "-all_load", one_library, two_library],
        ] {
            assert_eq!(call(files), None, "{files:?}");
        }
    }
}
