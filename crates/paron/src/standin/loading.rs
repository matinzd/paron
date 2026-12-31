//! Which files of static libraries Apple's linker takes.
//!
//! It goes in rounds. For each name that something needs and nothing has, sorted by name, it takes the
//! first file in the command that has it. The names that these files need are for the next round. The
//! linker of LLVM takes a file as soon as it reads such a name, so when two files have the same symbol,
//! it can take one that Apple's does not.
//!
//! The comparison was made with Apple's linker of Xcode 27.2, its option `-why_load`, and libraries that
//! a script filled at random.

use std::collections::{BTreeSet, HashMap};
use std::io::Result;
use std::path::PathBuf;
use std::{fs, mem};

use super::binaries::{llvm, number};
use super::duplicates::{after, is_always_there, own_slices, symbols_for_all};
use crate::sign::{is_archive, members};

/// An object file, one in a static library, or a dynamic library, with the names of its symbols.
#[derive(Debug)]
struct File {
    kind: Kind,
    defines: Vec<String>,
    uses: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// The linker takes it in any case.
    Object,
    /// The linker takes it when something needs it.
    InLibrary,
    /// The linker does not look for its names in the libraries after it.
    Dynamic,
}

/// The files of libraries that are in the program: the path of the library, and the number of the file
/// in it. `paths` are all files that the linker reads, in the order of the command.
///
/// What a dynamic library passes on from another one does not count here.
pub(super) fn loaded(options: &[String], paths: &[PathBuf]) -> Result<BTreeSet<(String, usize)>> {
    let mut places = Vec::new();
    let mut files = Vec::new();
    for path in paths {
        let data = fs::read(path)?;
        let path = path.to_string_lossy();
        let mut codes = Vec::new();
        for slice in own_slices(&data, options)? {
            let image = &data[slice];
            if is_archive(image) {
                codes.extend(members(image).map(|it| {
                    let code = &image[it.place];
                    let kind = match is_always_there(&path, true, code, options) {
                        true => Kind::Object,
                        false => Kind::InLibrary,
                    };
                    (kind, it.index, Some(it.name), code)
                }));
            } else {
                let kind = if is_dynamic(image) {
                    Kind::Dynamic
                } else {
                    Kind::Object
                };
                codes.push((kind, 0, None, image));
            }
        }

        // Only LLVM reads code for its optimizer, and the list of the symbols in an SDK.
        let is_for_llvm = |code: &[u8]| is_bitcode(code) || is_list(code);
        let text = match codes.iter().any(|it| is_for_llvm(it.3)) {
            true => symbols(&path, options)?,
            false => String::new(),
        };
        let mut lines = text.lines().filter(|it| !it.is_empty()).peekable();
        for (kind, index, member, code) in codes {
            let mut file = File {
                kind,
                defines: Vec::new(),
                uses: Vec::new(),
            };
            // A line with the name comes before the symbols of each file in a library, and of a list.
            let titles = member.map(|name| {
                let name = String::from_utf8_lossy(name);
                [format!("{name}:"), format!("{path}({name}):")]
            });
            let is_title = |line: &&str| match &titles {
                Some(titles) => titles.iter().any(|it| it == line),
                None => line.ends_with(':'),
            };
            let is_next = lines.next_if(is_title).is_some() || member.is_none();
            let mut found = false;
            while is_next && let Some(line) = lines.next_if(|it| !it.ends_with(':')) {
                found = true;
                if is_for_llvm(code) {
                    file.read(line);
                }
            }
            if is_bitcode(code) && !found {
                // A newer LLVM can have made it. The linker of LLVM cannot read it either, so it stays.
                file.kind = Kind::Object;
            } else if is_macho(code) {
                for (name, is_defined) in symbols_for_all(code).unwrap_or_default() {
                    file.add(&String::from_utf8_lossy(name), is_defined);
                }
            }
            files.push(file);
            places.push((path.to_string(), index));
        }
    }

    let needed = needed(options)?;
    let taken = order(&files, needed.iter().map(String::as_str).collect());
    let always = (0..files.len()).filter(|it| files[*it].kind == Kind::Object);
    Ok(always.chain(taken).map(|it| places[it].clone()).collect())
}

impl File {
    fn add(&mut self, name: &str, is_defined: bool) {
        match is_defined {
            true => self.defines.push(name.to_string()),
            false => self.uses.push(name.to_string()),
        }
    }

    /// Read a line of `llvm-nm`: the name, the kind, the address and the size.
    fn read(&mut self, line: &str) {
        let mut parts = line.rsplitn(4, ' ').skip(2);
        if let (Some(kind), Some(name)) = (parts.next(), parts.next()) {
            self.add(name, !["U", "w"].contains(&kind));
        }
    }
}

/// The symbols of a file for the processor, in the words of `llvm-nm`.
fn symbols(path: &str, options: &[String]) -> Result<String> {
    let mut command = llvm("llvm-nm")?;
    command.args(["-g", "--format=posix", "--quiet"]);
    command.args(after("-arch", options).map(|it| format!("--arch={it}")));
    // It ends with an error when it cannot read one of many files, and the others are right.
    let output = command.arg(path).output()?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Whether this is a dynamic library, or the list of its symbols in an SDK. The app that a bundle with
/// tests gives with `-bundle_loader` is the same for the linker.
fn is_dynamic(data: &[u8]) -> bool {
    const MH_OBJECT: usize = 1;
    is_list(data) || is_macho(data) && number(data, 12) != Some(MH_OBJECT)
}

fn is_list(data: &[u8]) -> bool {
    data.starts_with(b"--- !tapi-tbd") || data.starts_with(b"{")
}

fn is_macho(data: &[u8]) -> bool {
    number(data, 0) == Some(0xfeed_facf)
}

fn is_bitcode(data: &[u8]) -> bool {
    data.starts_with(b"BC\xc0\xde") || data.starts_with(&0x0b17_c0de_u32.to_le_bytes())
}

/// The names that the options need.
fn needed(options: &[String]) -> Result<Vec<String>> {
    let has = |option: &str| options.iter().any(|it| it == option);
    let mut names = Vec::new();
    for pair in options.windows(2) {
        match pair[0].as_str() {
            "-u" | "-e" | "-init" | "-exported_symbol" | "-alias" => names.push(pair[1].clone()),
            "-exported_symbols_list" | "-reexported_symbols_list" => {
                let list = fs::read_to_string(&pair[1])?;
                let list = list.lines().filter_map(|it| it.split('#').next());
                names.extend(list.map(|it| it.trim().to_string()));
            }
            _ => {}
        }
    }
    if !has("-dylib") && !has("-bundle") && !has("-e") {
        names.push("_main".to_string());
    }
    Ok(names)
}

/// The places of the files that the linker takes because something needs them, in its order.
fn order<'a>(files: &'a [File], mut needed: BTreeSet<&'a str>) -> Vec<usize> {
    let mut first = HashMap::new();
    let mut defined = BTreeSet::<&str>::new();
    for (index, file) in files.iter().enumerate() {
        if file.kind == Kind::Object {
            defined.extend(file.defines.iter().map(String::as_str));
            needed.extend(file.uses.iter().map(String::as_str));
        } else {
            for name in &file.defines {
                first.entry(name.as_str()).or_insert(index);
            }
        }
    }
    let mut order = Vec::new();
    while !needed.is_empty() {
        for name in mem::take(&mut needed) {
            if defined.contains(name) {
                continue;
            }
            let Some(index) = first.get(name) else {
                continue;
            };
            if files[*index].kind == Kind::Dynamic {
                defined.insert(name);
            } else {
                order.push(*index);
                defined.extend(files[*index].defines.iter().map(String::as_str));
                needed.extend(files[*index].uses.iter().map(String::as_str));
            }
        }
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Apple's linker says with `-why_load`.
    #[test]
    fn a_library_gives_the_files_that_apples_linker_takes() {
        fn file((defines, uses): &(&str, &str)) -> File {
            // A dynamic library is `dynamic` in the place of what a file uses.
            let is_dynamic = *uses == "dynamic";
            let kind = if is_dynamic {
                Kind::Dynamic
            } else {
                Kind::InLibrary
            };
            File {
                kind,
                defines: defines.split_whitespace().map(str::to_string).collect(),
                uses: uses.split_whitespace().map(str::to_string).collect(),
            }
        }
        for (needed, library, expected) in [
            // `a` comes first, and brings only itself.
            ("a z", &[("a", ""), ("a z", "")][..], &[0, 1][..]),
            // `a` comes first, and brings `z`.
            ("a z", &[("z", ""), ("a z", "")], &[1]),
            ("a m z", &[("m", ""), ("a m z", "")], &[1]),
            // The order in the program does not matter.
            ("z a", &[("a", ""), ("a z", "")], &[0, 1]),
            (
                "a b c",
                &[("a", ""), ("a b", ""), ("a b c", "")],
                &[0, 1, 2],
            ),
            ("a c", &[("a", ""), ("c", "b"), ("a b", "")], &[0, 1, 2]),
            ("c", &[("a", ""), ("c", "a b"), ("a b", "")], &[1, 0, 2]),
            ("c", &[("b", ""), ("c", "a b"), ("a b", "")], &[1, 2]),
            // What the first one needs waits until `z` has brought it.
            ("a z", &[("a", "k"), ("k", ""), ("z k", "")], &[0, 2]),
            ("a c", &[("a", "b"), ("b", ""), ("c b", "")], &[0, 2]),
            // `a` is in the dynamic library, so nothing looks for it in the library after that.
            (
                "a x y",
                &[("a", "dynamic"), ("x", ""), ("a x y", "")],
                &[1, 2],
            ),
            ("a b", &[("a", "dynamic"), ("b", ""), ("a b", "")], &[1]),
            ("a b", &[("b", ""), ("a b", ""), ("a", "dynamic")], &[1]),
            // Nothing has it.
            ("a b", &[("b", "")], &[0]),
        ] {
            let mut files = vec![File {
                kind: Kind::Object,
                ..file(&("main", needed))
            }];
            files.extend(library.iter().map(file));
            let found: Vec<_> = order(&files, BTreeSet::from(["main"]))
                .iter()
                .map(|it| it - 1)
                .collect();
            assert_eq!(found, expected, "{needed}: {library:?}");
        }
    }
}
