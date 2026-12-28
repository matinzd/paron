//! The two forms of a letter with an accent in the name of a file.
//!
//! `é` is one character, or an `e` and an accent of its own. A Mac takes both for the same name, and
//! its libraries write the second form. Linux keeps them apart.

use std::path::Path;

use unicode_normalization::UnicodeNormalization;

/// The name with accents of their own, as a Mac writes it. It leaves out the characters that a Mac
/// leaves out: symbols such as `≠`, the Chinese characters that are there twice, and two letters of
/// Todhri. Xcode 27.2 gave a name to every other character that has two forms, and they are the same.
pub(crate) fn decomposed(name: &str) -> String {
    let stays = |it: &char| {
        matches!(it, '\u{2000}'..='\u{2fff}' | '\u{f900}'..='\u{faff}' | '\u{2f800}'..='\u{2faff}')
            || matches!(it, '\u{105c9}' | '\u{105e4}')
    };
    let mut all = String::with_capacity(name.len());
    for part in name.split_inclusive(|it| stays(&it)) {
        let (rest, last) = match part.chars().next_back().filter(stays) {
            Some(last) => (&part[..part.len() - last.len_utf8()], Some(last)),
            None => (part, None),
        };
        all.extend(rest.nfd().chain(last));
    }
    all
}

/// Whether the names of two files differ, and only in the form of their accents.
pub(crate) fn differ(one: &Path, other: &Path) -> bool {
    let name = |path: &Path| Some(decomposed(path.file_name()?.to_str()?));
    one.file_name() != other.file_name() && name(one).is_some_and(|it| Some(it) == name(other))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_decomposed_as_xcode_does_it() {
        // The names in an app of Xcode 27.2, for files in a folder of its project.
        for (name, from_xcode) in [
            ("a.txt", "a.txt"),
            ("Caf\u{e9}.txt", "Cafe\u{301}.txt"),
            ("Cafe\u{301}.txt", "Cafe\u{301}.txt"),
            ("\u{ac01}.txt", "\u{1100}\u{1161}\u{11a8}.txt"),
            ("a\u{2260}b.txt", "a\u{2260}b.txt"),
            ("\u{212b}ngstrom.txt", "\u{212b}ngstrom.txt"),
            ("\u{f900}.txt", "\u{f900}.txt"),
            ("\u{105c9}\u{105e4}.txt", "\u{105c9}\u{105e4}.txt"),
            ("\u{16d68}.txt", "\u{16d67}\u{16d67}.txt"),
        ] {
            assert_eq!(decomposed(name), from_xcode);
        }
        assert_eq!(
            decomposed("\u{e9}\u{2260}\u{e9}"),
            "e\u{301}\u{2260}e\u{301}"
        );
    }

    #[test]
    fn only_the_form_of_an_accent_can_differ() {
        let differ = |one: &str, other: &str| differ(Path::new(one), Path::new(other));
        assert!(differ("a/\u{e9}", "b/e\u{301}"));
        assert!(!differ("\u{e9}", "\u{e9}"));
        assert!(!differ("\u{e9}", "e"));
        assert!(!differ("a", "A"));
    }
}
