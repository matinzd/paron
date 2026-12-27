//! `.xcconfig` files: build settings kept in a text file and referenced by a
//! configuration.
//!
//! A configuration points at one with `baseConfigurationReference`; the file holds
//! `KEY = value` lines, may `#include` another file, and may use
//! `$(inherited)` to extend a value from further up the chain. Projects use them
//! to keep per-environment settings (signing, endpoints, flags) out of the
//! project file, so a build that ignores them silently uses defaults.

use std::io::ErrorKind;
use std::path::Path;

use crate::settings::on_disk;

/// One `KEY = value` pair from a file, in file order. The key may carry conditions,
/// as in `KEY[sdk=iphoneos*]`.
pub type Entry = (String, String);

/// Read an `.xcconfig` file, with the files it includes in their place.
///
/// `#include?` is the optional form and stays silent, which is what it is for; a
/// required one that is missing means the file is not what it claims, and a build
/// that carries on would silently lose every setting in it. Only before the scripts of a scheme can
/// it be missing (`is_before_build`), because one of them can write it.
pub fn read(path: &Path, is_before_build: bool) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    read_into(path, is_before_build, &mut entries, 0)?;
    Ok(entries)
}

fn read_into(
    path: &Path,
    is_before_build: bool,
    entries: &mut Vec<Entry>,
    depth: usize,
) -> Result<(), String> {
    if depth > 16 {
        return Err(format!("{}: includes nest too deeply", path.display()));
    }
    let text = std::fs::read_to_string(path).map_err(|error| {
        // CocoaPods makes this one, and few projects have it in git.
        let is_of_pods = path.iter().any(|it| it == "Target Support Files");
        let help = match error.kind() == ErrorKind::NotFound && is_of_pods {
            true => ". Run `pod install` first, which makes it",
            false => "",
        };
        format!("{}: {error}{help}", path.display())
    })?;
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
        if let Some(rest) = line.strip_prefix("#include") {
            let (rest, optional) = match rest.trim().strip_prefix('?') {
                Some(rest) => (rest, true),
                None => (rest, false),
            };
            let name = rest.trim().trim_matches('"').trim();
            let included = on_disk(&path.with_file_name(name));
            if included.is_file() {
                read_into(&included, is_before_build, entries, depth + 1)?;
            } else if !optional && !is_before_build {
                return Err(format!(
                    "{}: #include \"{name}\" was not found",
                    path.display()
                ));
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
    Ok(())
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
    use std::path::PathBuf;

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
        read(&path, false).expect("reads")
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
        let entries = read(&dir.join("App.xcconfig"), false).expect("reads");
        assert_eq!(
            pairs(&entries),
            [("BEFORE", "1"), ("SHARED", "base"), ("AFTER", "2")]
        );
    }

    #[test]
    fn an_include_cycle_is_an_error() {
        let dir = temp_dir("cycle");
        std::fs::write(dir.join("a.xcconfig"), "#include \"b.xcconfig\"\n").unwrap();
        std::fs::write(dir.join("b.xcconfig"), "#include \"a.xcconfig\"\n").unwrap();
        let error = read(&dir.join("a.xcconfig"), false).expect_err("a cycle has no end");
        assert!(error.contains("nest too deeply"), "{error}");
    }

    #[test]
    fn a_required_include_that_is_missing_is_reported() {
        let dir = temp_dir("required");
        std::fs::write(dir.join("App.xcconfig"), "#include \"Missing.xcconfig\"\n").unwrap();
        let error =
            read(&dir.join("App.xcconfig"), false).expect_err("a missing include is an error");
        read(&dir.join("App.xcconfig"), true).expect("a script can write it");
        assert!(error.contains("Missing.xcconfig"), "unhelpful: {error}");
    }

    #[test]
    fn a_missing_file_of_cocoapods_says_how_to_make_it() {
        let folder = temp_dir("pods");
        let error =
            |path: &str| read(&folder.join(path), false).expect_err("there is no such file");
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
