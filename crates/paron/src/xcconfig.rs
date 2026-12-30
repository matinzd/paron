//! `.xcconfig` files: build settings kept in a text file and referenced by a
//! configuration.
//!
//! A configuration points at one with `baseConfigurationReference`; the file holds
//! `KEY = value` lines, may `#include` another file, and may use
//! `$(inherited)` to extend a value from further up the chain. Projects use them
//! to keep per-environment settings (signing, endpoints, flags) out of the
//! project file, so a build that ignores them silently uses defaults.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::settings::on_disk;

/// One `KEY = value` pair from a file, in file order. The key may carry conditions,
/// as in `KEY[sdk=iphoneos*]`.
pub type Entry = (String, String);

/// Read an `.xcconfig` file of a project in `project_dir`, with the files it includes in
/// their place.
///
/// `#include?` is the optional form and stays silent, which is what it is for; a
/// required one that is missing means the file is not what it claims, and a build
/// that carries on would silently lose every setting in it.
pub fn read(path: &Path, project_dir: &Path) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    read_into(path, project_dir, &mut Vec::new(), &mut entries)?;
    Ok(entries)
}

/// `open` has the files whose includes lead to this one, from the first to the last.
fn read_into(
    path: &Path,
    project_dir: &Path,
    open: &mut Vec<PathBuf>,
    entries: &mut Vec<Entry>,
) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|error| {
        // CocoaPods makes this one, and few projects have it in git.
        let is_of_pods = path.iter().any(|it| it == "Target Support Files");
        let help = match error.kind() == ErrorKind::NotFound && is_of_pods {
            true => ". Run `pod install` first, which makes it",
            false => "",
        };
        format!("{}: {error}{help}", path.display())
    })?;
    open.push(path.to_path_buf());
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let mut line = without_comment(line).to_string();
        // A backslash at the end of a line carries it on.
        while line.ends_with('\\') {
            line.pop();
            line.truncate(line.trim_end().len());
            let Some(next) = lines.next() else { break };
            line.push(' ');
            line.push_str(without_comment(next));
        }
        if let Some(directive) = line.strip_prefix('#') {
            let Some((name, is_optional)) = include(directive.trim_start()) else {
                return Err(format!(
                    "{}: `{line}` is not an #include that Xcode reads",
                    path.display()
                ));
            };
            match find(name, open, project_dir) {
                // Two files that include each other: Xcode leaves the second time out, and
                // Swift Build gives its warning.
                Some(included) if open.iter().any(|it| is_same_file(it, &included)) => {}
                Some(included) => read_into(&included, project_dir, open, entries)?,
                None if is_optional => {}
                None => {
                    return Err(format!(
                        "{}: #include \"{name}\" was not found",
                        path.display()
                    ));
                }
            }
            continue;
        }
        let Some(equals) = end_of_key(&line) else {
            continue;
        };
        let (key, value) = line.split_at(equals);
        let key = key.trim();
        if !key.is_empty() {
            let value = value[1..].trim().trim_end_matches(';').trim_end();
            entries.push((key.to_string(), value.to_string()));
        }
    }
    open.pop();
    Ok(())
}

/// The name in `include "name"`, and if the file may be missing.
fn include(directive: &str) -> Option<(&str, bool)> {
    let (keyword, name) = directive.split_once(char::is_whitespace)?;
    let is_optional = match keyword {
        "include" => false,
        "include?" => true,
        _ => return None,
    };
    let name = name.trim().strip_prefix('"')?.strip_suffix('"')?;
    (!name.is_empty() && !name.contains('"')).then_some((name, is_optional))
}

/// The file with this name, which can be without its ending: next to the file that includes
/// it, then next to each file that led to that one, and at last in the folder of the project.
fn find(name: &str, open: &[PathBuf], project_dir: &Path) -> Option<PathBuf> {
    let next_to = open.iter().rev().filter_map(|file| file.parent());
    let ending = Path::new(name).extension().is_none();
    next_to.chain([project_dir]).find_map(|folder| {
        let path = folder.join(name);
        let with_ending = ending.then(|| path.with_extension("xcconfig"));
        [Some(path), with_ending]
            .into_iter()
            .flatten()
            .map(|path| on_disk(&path))
            .find(|path| path.is_file())
    })
}

fn is_same_file(one: &Path, other: &Path) -> bool {
    matches!((one.canonicalize(), other.canonicalize()), (Ok(one), Ok(other)) if one == other)
}

/// Where the `=` between the key and the value is: one in the brackets of a
/// condition is not it.
fn end_of_key(line: &str) -> Option<usize> {
    let mut is_condition = false;
    line.find(|c| {
        match c {
            '[' => is_condition = true,
            ']' => is_condition = false,
            _ => {}
        }
        c == '=' && !is_condition
    })
}

/// `//` starts a comment wherever it is, also in quotes and in a URL. Projects write
/// `https:/$()/example.com` for that reason.
fn without_comment(line: &str) -> &str {
    line.split_once("//").map_or(line, |(text, _)| text).trim()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("paron_xcconfig_{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The entries of a file with this text.
    fn entries(name: &str, text: &str) -> Vec<Entry> {
        let path = temp_dir(name).join("App.xcconfig");
        std::fs::write(&path, text).unwrap();
        read(&path, Path::new("")).expect("reads")
    }

    fn pairs(entries: &[Entry]) -> Vec<(&str, &str)> {
        entries
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect()
    }

    // What `xcodebuild -showBuildSettings` of Xcode 27.2 makes of the same lines.
    #[test]
    fn a_line_is_read_as_xcode_does() {
        let entries = entries(
            "lines",
            "// a comment\nPRODUCT_NAME = App\nOTHER_LDFLAGS = -ObjC   -lz // more\n\n\
             EMPTY =\nEND = a;\nLONG = a \\\n  b\nURL = https://example.com\n\
             REAL_URL = https:/$()/example.com\nFLAGS[sdk=iphoneos*][arch=arm64] = -DA=1\n",
        );
        assert_eq!(
            pairs(&entries),
            [
                ("PRODUCT_NAME", "App"),
                ("OTHER_LDFLAGS", "-ObjC   -lz"),
                ("EMPTY", ""),
                ("END", "a"),
                ("LONG", "a b"),
                ("URL", "https:"),
                ("REAL_URL", "https:/$()/example.com"),
                ("FLAGS[sdk=iphoneos*][arch=arm64]", "-DA=1"),
            ]
        );
    }

    #[test]
    fn an_include_is_read_in_place_and_next_to_the_file_that_names_it() {
        // A file in `Config/` includes its sibling: resolving against the project
        // instead would silently pick up nothing.
        let dir = temp_dir("include").join("Config");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Base.xcconfig"), "SHARED = base\n").unwrap();
        std::fs::write(
            dir.join("App.xcconfig"),
            "BEFORE = 1\n#include \"Base.xcconfig\"\nAFTER = 2\n",
        )
        .unwrap();
        let entries = read(&dir.join("App.xcconfig"), Path::new("")).expect("reads");
        assert_eq!(
            pairs(&entries),
            [("BEFORE", "1"), ("SHARED", "base"), ("AFTER", "2")]
        );
    }

    /// Writes these files, and reads `Riot/App.xcconfig` of the project in that folder.
    fn read_project(name: &str, files: &[(&str, &str)]) -> Result<Vec<Entry>, String> {
        let dir = temp_dir(name);
        for (path, text) in files {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        read(&dir.join("Riot/App.xcconfig"), &dir)
    }

    // The values of the next three are from `xcodebuild -showBuildSettings` of Xcode 27.2.
    #[test]
    fn an_include_is_searched_from_its_file_to_the_folder_of_the_project() {
        let files = [
            ("Riot/App.xcconfig", "#include \"Deep/A.xcconfig\"\n"),
            (
                "Riot/Deep/A.xcconfig",
                "#include \"One.xcconfig\"\n#include \"Two.xcconfig\"\n\
                 #include \"Config/Three.xcconfig\"\n",
            ),
            ("Riot/Deep/One.xcconfig", "ONE = next to it\n"),
            ("Riot/One.xcconfig", "ONE = next to the first\n"),
            ("One.xcconfig", "ONE = project\n"),
            ("Riot/Two.xcconfig", "TWO = next to the first\n"),
            ("Two.xcconfig", "TWO = project\n"),
            ("Config/Three.xcconfig", "THREE = project\n"),
        ];
        let entries = read_project("search", &files).expect("reads");
        let expected = [
            ("ONE", "next to it"),
            ("TWO", "next to the first"),
            ("THREE", "project"),
        ];
        assert_eq!(pairs(&entries), expected);
    }

    #[test]
    fn an_include_can_leave_out_the_ending() {
        let files = [
            (
                "Riot/App.xcconfig",
                "# include \"A\"\n#include? \"Config/B\" // a comment\n",
            ),
            ("Riot/A", "A = without\n"),
            ("Riot/A.xcconfig", "A = with\n"),
            ("Config/B.xcconfig", "B = with\n"),
        ];
        let entries = read_project("ending", &files).expect("reads");
        assert_eq!(pairs(&entries), [("A", "without"), ("B", "with")]);
    }

    #[test]
    fn a_file_that_leads_to_itself_is_not_read_again() {
        let files = [
            (
                "Riot/App.xcconfig",
                "ONE = 1\n#include \"A.xcconfig\"\n#include \"A.xcconfig\"\nTWO = 2\n",
            ),
            ("Riot/A.xcconfig", "#include \"App.xcconfig\"\nA = 1\n"),
        ];
        let entries = read_project("cycle", &files).expect("reads");
        assert_eq!(
            pairs(&entries),
            [("ONE", "1"), ("A", "1"), ("A", "1"), ("TWO", "2")]
        );
    }

    #[test]
    fn a_line_that_only_looks_like_an_include_is_an_error() {
        for line in [
            "#include\"A.xcconfig\"",
            "#include A.xcconfig",
            "#include \"A.xcconfig\" \"B.xcconfig\"",
            "#define A 1",
        ] {
            let files = [("Riot/App.xcconfig", line), ("Riot/A.xcconfig", "A = 1\n")];
            let error = read_project("directive", &files).expect_err(line);
            assert!(error.contains(line), "{error}");
        }
    }

    #[test]
    fn a_required_include_that_is_missing_is_reported() {
        let dir = temp_dir("required");
        std::fs::write(dir.join("App.xcconfig"), "#include \"Missing.xcconfig\"\n").unwrap();
        let error = read(&dir.join("App.xcconfig"), Path::new(""))
            .expect_err("a missing include is an error");
        assert!(error.contains("Missing.xcconfig"), "unhelpful: {error}");
    }

    #[test]
    fn a_missing_file_of_cocoapods_says_how_to_make_it() {
        let folder = temp_dir("pods");
        let error = |path: &str| {
            read(&folder.join(path), Path::new("")).expect_err("there is no such file")
        };
        let pods = error("Pods/Target Support Files/Pods-App/Pods-App.debug.xcconfig");
        assert!(
            pods.ends_with(". Run `pod install` first, which makes it"),
            "{pods}"
        );
        assert!(!error("App.xcconfig").contains("pod install"));
    }

    #[test]
    fn an_optional_include_that_is_missing_is_not() {
        let entries = entries("optional", "#include? \"Missing.xcconfig\"\nOWN = app\n");
        assert_eq!(pairs(&entries), [("OWN", "app")]);
    }
}
