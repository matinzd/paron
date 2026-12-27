//! The type of a file by its extension, such as `public.json`, which `Assets.car` has for the
//! file of a data set.

use std::path::Path;

/// What macOS and Xcode say about each extension that they know. `inventory types` writes it.
const TABLE: &str = include_str!("file-types.tsv");

/// The type identifier of a file, as `actool` gives it when `Contents.json` has none.
pub fn identifier(file: &str) -> String {
    let extension = Path::new(file)
        .extension()
        .and_then(|extension| extension.to_str())
        .filter(|extension| !extension.contains(' '))
        .unwrap_or_default()
        .to_lowercase();
    let known = TABLE
        .lines()
        .skip(1)
        .filter_map(|line| line.split_once('\t'))
        .find(|(name, _)| *name == extension);
    known.map_or_else(
        || dynamic_identifier(&extension),
        |(_, identifier)| identifier.to_string(),
    )
}

/// The identifier that macOS makes up for an extension it does not know: the text
/// `1=<extension>`, with five bits in each letter.
fn dynamic_identifier(extension: &str) -> String {
    const LETTERS: &[u8; 32] = b"abcdefghkmnpqrstuvwxyz0123456789";
    let mut text = String::from("1=");
    for c in extension.chars() {
        if matches!(c, ':' | '=' | ',' | '\\') {
            text.push('\\');
        }
        text.push(c);
    }
    let mut identifier = String::from("dyn.a");
    let (mut bits, mut count) = (0u32, 0);
    for byte in text.bytes() {
        bits = bits << 8 | u32::from(byte);
        count += 8;
        while count >= 5 {
            count -= 5;
            identifier.push(char::from(LETTERS[(bits >> count & 31) as usize]));
        }
    }
    if count > 0 {
        identifier.push(char::from(LETTERS[(bits << (5 - count) & 31) as usize]));
    }
    identifier
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_has_the_type_that_actool_gives_it() {
        for (file, expected) in [
            ("a.json", "public.json"),
            ("A.JSON", "public.json"),
            ("a.txt", "public.plain-text"),
            ("a.tar.gz", "org.gnu.gnu-zip-archive"),
            ("a.xcstrings", "com.apple.xcode.xcstrings"),
            // Not known to macOS.
            ("abc", "dyn.age8u"),
            (".hid", "dyn.age8u"),
            ("a.b c", "dyn.age8u"),
            ("a.zzz", "dyn.age81y8x4"),
            ("a.ZzZ", "dyn.age81y8x4"),
            ("a.x", "dyn.age81u"),
            ("a.a+b", "dyn.age80cn5c"),
            ("a.a=b", "dyn.age80c1b7qk"),
            ("a.a:b", "dyn.age80c1b4qk"),
            ("a.a,b", "dyn.age80c1bqqk"),
            ("a.a\\b", "dyn.age80c1c6qk"),
            ("a.日本", "dyn.age88rf7f64sn2"),
            (
                "a.longextensionname",
                "dyn.age80255sq7w1u7dfr330w55sr3u043k",
            ),
        ] {
            assert_eq!(identifier(file), expected, "{file}");
        }
    }
}
