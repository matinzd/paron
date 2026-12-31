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
use super::duplicates::{after, is_always_there, own_slices};
use crate::sign::{is_archive, members};

/// An object file, or one in a library, with the names of its symbols.
#[derive(Debug, Default)]
struct File<'a> {
    defines: Vec<&'a str>,
    uses: Vec<&'a str>,
    is_always_there: bool,
}

/// The files of libraries that are in the program: the path of the library, and the number of the file
/// in it. `paths` are all files that the linker reads, in the order of the command.
pub(super) fn loaded(options: &[String], paths: &[PathBuf]) -> Result<BTreeSet<(String, usize)>> {
    let mut places = Vec::new();
    let mut read = Vec::new();
    for path in paths {
        let (data, path) = (fs::read(path)?, path.to_string_lossy().into_owned());
        let count = places.len();
        for slice in own_slices(&data, options)? {
            let image = &data[slice];
            if is_archive(image) {
                places.extend(members(image).map(|it| {
                    let is_there = is_always_there(&path, true, &image[it.place], options);
                    let name = String::from_utf8_lossy(it.name).into_owned();
                    (path.clone(), Some(name), it.index, is_there)
                }));
            } else if is_object(image) {
                places.push((path.clone(), None, 0, true));
            }
        }
        if places.len() > count {
            read.push(path);
        }
    }

    let mut command = llvm("llvm-nm")?;
    command.args(["-g", "--format=posix", "--quiet"]);
    command.args(after("-arch", options).map(|it| format!("--arch={it}")));
    let symbols = command.args(&read).output()?.stdout;
    let symbols = String::from_utf8_lossy(&symbols);
    let mut lines = symbols.lines().filter(|it| !it.is_empty()).peekable();
    let mut files = Vec::new();
    for (path, member, _, is_always_there) in &places {
        let mut file = File {
            is_always_there: *is_always_there,
            ..File::default()
        };
        let is_title = |line: &str| {
            let title = line.strip_suffix(':');
            title.is_some_and(|it| match member {
                Some(name) => it == name || it.ends_with(&format!("({name})")),
                None => it == path,
            })
        };
        // A file that is not an object has no title.
        if lines.next_if(|it| is_title(it)).is_some() {
            // The name, the kind, the address and the size.
            while let Some(line) = lines.next_if(|it| !it.ends_with(':')) {
                let mut parts = line.rsplitn(4, ' ').skip(2);
                match (parts.next(), parts.next()) {
                    (Some("U" | "w"), Some(name)) => file.uses.push(name),
                    (Some(_), Some(name)) => file.defines.push(name),
                    _ => {}
                }
            }
        }
        files.push(file);
    }

    let needed = needed(options)?;
    let mut all: BTreeSet<_> = order(&files, needed.iter().map(String::as_str).collect())
        .into_iter()
        .collect();
    all.extend((0..files.len()).filter(|it| files[*it].is_always_there));
    let all = all.into_iter().map(|it| &places[it]);
    Ok(all
        .map(|(path, _, index, _)| (path.clone(), *index))
        .collect())
}

/// Whether this is an object file, also one for the optimizer of LLVM (`-flto`).
fn is_object(data: &[u8]) -> bool {
    const MH_OBJECT: usize = 1;
    data.starts_with(b"BC\xc0\xde")
        || data.starts_with(&0x0b17_c0de_u32.to_le_bytes())
        || number(data, 0) == Some(0xfeed_facf) && number(data, 12) == Some(MH_OBJECT)
}

/// The names that the options need.
fn needed(options: &[String]) -> Result<Vec<String>> {
    let has = |option: &str| options.iter().any(|it| it == option);
    let mut names = Vec::new();
    for pair in options.windows(2) {
        match pair[0].as_str() {
            "-u" | "-e" | "-exported_symbol" | "-alias" => names.push(pair[1].clone()),
            "-exported_symbols_list" => {
                let list = fs::read_to_string(&pair[1])?;
                names.extend(list.lines().map(|it| it.trim().to_string()));
            }
            _ => {}
        }
    }
    if !has("-dylib") && !has("-bundle") {
        names.push("_main".to_string());
    }
    Ok(names)
}

/// The places of the files that the linker takes because something needs them, in its order.
fn order<'a>(files: &[File<'a>], mut needed: BTreeSet<&'a str>) -> Vec<usize> {
    let mut first = HashMap::new();
    let mut defined = BTreeSet::<&str>::new();
    for (index, file) in files.iter().enumerate() {
        if file.is_always_there {
            defined.extend(&file.defines);
            needed.extend(&file.uses);
        } else {
            for name in &file.defines {
                first.entry(*name).or_insert(index);
            }
        }
    }
    let mut order = Vec::new();
    while !needed.is_empty() {
        for name in mem::take(&mut needed) {
            if defined.contains(name) {
                continue;
            }
            if let Some(index) = first.get(name) {
                order.push(*index);
                defined.extend(&files[*index].defines);
                needed.extend(&files[*index].uses);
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
        fn file<'a>((defines, uses): &(&'a str, &'a str)) -> File<'a> {
            File {
                defines: defines.split_whitespace().collect(),
                uses: uses.split_whitespace().collect(),
                is_always_there: false,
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
            // Nothing has it.
            ("a b", &[("b", "")], &[0]),
        ] {
            let mut files = vec![File {
                is_always_there: true,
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
