//! `.xcconfig` files: build settings kept in a text file and referenced by a
//! configuration.
//!
//! A configuration points at one with `baseConfigurationReference`; the file holds
//! `KEY = value` lines, may `#include` another file, and may use
//! `$(inherited)` to extend a value from further up the chain. Projects use them
//! to keep per-environment settings (signing, endpoints, flags) out of the
//! project file, so a build that ignores them silently uses defaults.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One `KEY = value` pair from a file, in file order.
pub type Entry = (String, String);

/// Read an `.xcconfig` file, following `#include` directives.
///
/// Includes are expanded where they appear, which is what makes `$(inherited)`
/// behave: a value set before an include is inherited by it.
pub fn read(path: &Path) -> Vec<Entry> {
    let mut entries = Vec::new();
    read_into(path, &mut entries, 0);
    entries
}

fn read_into(path: &Path, entries: &mut Vec<Entry>, depth: usize) {
    if depth > 16 {
        return; // an include cycle, or a pathological chain
    }
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    for line in text.lines() {
        let line = strip_comment(line).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#include") {
            let rest = rest.trim().trim_matches('"');
            if let Some(included) = find_include(path, rest) {
                read_into(&included, entries, depth + 1);
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() {
            continue;
        }
        entries.push((key.to_string(), value.trim().to_string()));
    }
}

/// `//` starts a comment, but not inside a value that legitimately contains it
/// (a URL, for instance) — so only a comment that begins a token is removed.
fn strip_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut index = 0;
    while index + 1 < bytes.len() {
        if bytes[index] == b'/' && bytes[index + 1] == b'/' {
            let before_is_space = index == 0 || bytes[index - 1].is_ascii_whitespace();
            if before_is_space {
                return &line[..index];
            }
        }
        index += 1;
    }
    line
}

fn find_include(from: &Path, name: &str) -> Option<PathBuf> {
    let candidate = if Path::new(name).is_absolute() {
        PathBuf::from(name)
    } else {
        from.parent()?.join(name)
    };
    if candidate.is_file() {
        return Some(candidate);
    }
    // `<DEVELOPER_DIR>/...` style includes cannot be resolved here; a relative
    // path that does not exist is simply skipped.
    None
}

/// Apply entries to a settings map, resolving `$(inherited)` against what is
/// already there.
pub fn apply(entries: &[Entry], settings: &mut BTreeMap<String, String>) {
    for (key, value) in entries {
        let resolved = if value.contains("$(inherited)") {
            match settings.get(key) {
                Some(existing) if !existing.is_empty() => {
                    value.replace("$(inherited)", existing)
                }
                _ => value.replace("$(inherited)", "").trim().to_string(),
            }
        } else {
            value.clone()
        };
        settings.insert(key.clone(), resolved);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(name: &str, text: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("xcp_xcconfig");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn reads_key_value_pairs() {
        let path = write(
            "base.xcconfig",
            "// a comment\nPRODUCT_NAME = App\nOTHER_LDFLAGS = -ObjC -lz\n\nEMPTY =\n",
        );
        let entries = read(&path);
        assert_eq!(entries[0], ("PRODUCT_NAME".to_string(), "App".to_string()));
        assert_eq!(
            entries[1],
            ("OTHER_LDFLAGS".to_string(), "-ObjC -lz".to_string())
        );
        assert_eq!(entries[2], ("EMPTY".to_string(), String::new()));
    }

    #[test]
    fn follows_includes_in_place() {
        write("included.xcconfig", "FROM_INCLUDE = yes\n");
        let path = write(
            "outer.xcconfig",
            "BEFORE = 1\n#include \"included.xcconfig\"\nAFTER = 2\n",
        );
        let entries = read(&path);
        let keys: Vec<&str> = entries.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, vec!["BEFORE", "FROM_INCLUDE", "AFTER"]);
    }

    #[test]
    fn inherited_extends_the_value_from_above() {
        let mut settings = BTreeMap::new();
        settings.insert("OTHER_LDFLAGS".to_string(), "-ObjC".to_string());
        apply(
            &[("OTHER_LDFLAGS".to_string(), "$(inherited) -lz".to_string())],
            &mut settings,
        );
        assert_eq!(settings["OTHER_LDFLAGS"], "-ObjC -lz");
    }

    #[test]
    fn inherited_with_nothing_above_leaves_the_rest() {
        let mut settings = BTreeMap::new();
        apply(
            &[("OTHER_LDFLAGS".to_string(), "$(inherited) -lz".to_string())],
            &mut settings,
        );
        assert_eq!(settings["OTHER_LDFLAGS"], "-lz");
    }

    #[test]
    fn a_url_is_not_a_comment() {
        let path = write("url.xcconfig", "ENDPOINT = https://example.com/api\n");
        let entries = read(&path);
        assert_eq!(entries[0].1, "https://example.com/api");
    }

    #[test]
    fn an_include_cycle_stops() {
        write("a.xcconfig", "#include \"b.xcconfig\"\nA = 1\n");
        write("b.xcconfig", "#include \"a.xcconfig\"\nB = 2\n");
        let entries = read(&std::env::temp_dir().join("xcp_xcconfig/a.xcconfig"));
        assert!(entries.len() < 100);
    }
}
