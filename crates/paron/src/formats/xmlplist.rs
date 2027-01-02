//! A minimal reader and writer for XML property lists.
//!
//! Xcode's `version.plist` and many `Info.plist` files are XML, so reading
//! build numbers means parsing them. Only the plist-relevant subset is
//! supported: `<dict>`, `<array>`, `<string>`, `<integer>`, `<real>`,
//! `<true/>` and `<false/>`, with `CDATA` sections, and with comments and the doctype ignored.

use crate::formats::plist::{MAX_DEPTH, Plist, Scalar};
use crate::formats::xml::escape;

#[derive(Debug)]
pub enum XmlPlistError {
    NotXml,
    Malformed(String),
}

impl std::fmt::Display for XmlPlistError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            XmlPlistError::NotXml => write!(f, "not an XML plist"),
            XmlPlistError::Malformed(what) => write!(f, "malformed XML plist: {what}"),
        }
    }
}

/// Whether `text` looks like an XML property list.
pub fn is_xml(text: &str) -> bool {
    let head = text.trim_start();
    head.starts_with("<?xml") || head.starts_with("<plist") || head.starts_with("<!DOCTYPE")
}

/// Parse an XML property list. The outermost `<plist>` wrapper is optional.
pub fn parse(text: &str) -> Result<Plist, XmlPlistError> {
    if !is_xml(text) {
        return Err(XmlPlistError::NotXml);
    }
    let mut parser = Parser { text, pos: 0 };
    parser.skip_misc()?;
    let wrapped = parser.expect_open("plist").is_some();
    let value = parser.value(0)?;
    if wrapped && !parser.at_close("plist") {
        return Err(XmlPlistError::Malformed("missing </plist>".into()));
    }
    parser.skip_misc()?;
    if !parser.rest().is_empty() {
        return Err(XmlPlistError::Malformed(
            "content after the document".into(),
        ));
    }
    Ok(value)
}

struct Parser<'a> {
    text: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.pos..]
    }

    fn bump(&mut self, n: usize) {
        self.pos = (self.pos + n).min(self.text.len());
    }

    /// Skip whitespace, comments, the XML declaration, and the doctype.
    fn skip_misc(&mut self) -> Result<(), XmlPlistError> {
        loop {
            let rest = self.rest().trim_start();
            self.pos = self.text.len() - rest.len();
            if rest.starts_with("<?") {
                self.skip_past("?>")?;
            } else if rest.starts_with("<!--") {
                self.skip_past("-->")?;
            } else if rest.starts_with("<!DOCTYPE") {
                self.skip_past(">")?;
            } else {
                return Ok(());
            }
        }
    }

    fn skip_past(&mut self, needle: &str) -> Result<(), XmlPlistError> {
        match self.rest().find(needle) {
            Some(index) => {
                self.bump(index + needle.len());
                Ok(())
            }
            None => Err(XmlPlistError::Malformed(format!("missing {needle}"))),
        }
    }

    /// Consume `<name ...>` if present, returning its inner text attributes.
    fn expect_open(&mut self, name: &str) -> Option<String> {
        self.skip_misc().ok()?;
        let rest = self.rest();
        let start = format!("<{name}");
        if !rest.starts_with(&start) {
            return None;
        }
        let end = rest.find('>')?;
        let inner = rest[start.len()..end].to_string();
        self.bump(end + 1);
        Some(inner)
    }

    fn at_close(&mut self, name: &str) -> bool {
        let _ = self.skip_misc();
        let closing = format!("</{name}>");
        if self.rest().starts_with(&closing) {
            self.bump(closing.len());
            return true;
        }
        false
    }

    /// Consume `<name>` or `<name/>`, returning the name and whether it was the
    /// second form, which has no content.
    fn open(&mut self) -> Option<(&'a str, bool)> {
        self.skip_misc().ok()?;
        let rest = self.rest().strip_prefix('<')?;
        let length = rest.find(|c: char| !c.is_ascii_alphanumeric())?;
        let tail = rest[length..].trim_start();
        let (after, empty) = match tail.strip_prefix("/>") {
            Some(after) => (after, true),
            None => (tail.strip_prefix('>')?, false),
        };
        self.pos = self.text.len() - after.len();
        Some((&rest[..length], empty))
    }

    /// Read text up to `</name>`, as it is written: spaces in a string count. As with Apple's
    /// reader, only a key, a string and a real number can have `CDATA` sections.
    fn text_until(&mut self, name: &str) -> Result<String, XmlPlistError> {
        let has_sections = matches!(name, "key" | "string" | "real");
        let mut text = String::new();
        loop {
            let rest = self.rest();
            let end = rest.find('<').unwrap_or(rest.len());
            text.push_str(&crate::formats::xml::decode_entities(&rest[..end]));
            self.bump(end);
            let Some(section) = self.rest().strip_prefix("<![CDATA[") else {
                break;
            };
            if !has_sections {
                break;
            }
            self.skip_past("]]>")?;
            text.push_str(&section[..section.len() - self.rest().len() - "]]>".len()]);
        }
        let closing = format!("</{name}>");
        if !self.rest().starts_with(&closing) {
            return Err(XmlPlistError::Malformed(format!("missing {closing}")));
        }
        self.bump(closing.len());
        Ok(text)
    }

    fn value(&mut self, depth: usize) -> Result<Plist, XmlPlistError> {
        self.skip_misc()?;
        let rest = self.rest();
        let unsupported = || {
            let start: String = rest.chars().take(24).collect();
            XmlPlistError::Malformed(format!("unsupported element at: {start}"))
        };
        let (name, empty) = self.open().ok_or_else(unsupported)?;
        if matches!(name, "dict" | "array") && depth == MAX_DEPTH {
            return Err(XmlPlistError::Malformed("nested too deeply".into()));
        }
        match name {
            "dict" => {
                let mut entries = Vec::new();
                while !empty && !self.at_close("dict") {
                    let key = match self.open() {
                        Some(("key", false)) => self.text_until("key")?,
                        Some(("key", true)) => String::new(),
                        _ => {
                            return Err(XmlPlistError::Malformed(
                                "unexpected content in <dict>".into(),
                            ));
                        }
                    };
                    entries.push((key, self.value(depth + 1)?));
                }
                Ok(Plist::Dict(crate::formats::plist::PlistDict::from_entries(
                    entries,
                )))
            }
            "array" => {
                let mut items = Vec::new();
                while !empty && !self.at_close("array") {
                    items.push(self.value(depth + 1)?);
                }
                Ok(Plist::Array(items))
            }
            "true" | "false" => {
                if !empty {
                    self.text_until(name)?;
                }
                Ok(Plist::Bool(name == "true"))
            }
            "string" | "integer" | "real" | "date" | "data" => {
                let text = if empty {
                    String::new()
                } else {
                    self.text_until(name)?
                };
                let kind = match name {
                    "string" => return Ok(Plist::String(text)),
                    "data" => return data(&text),
                    "integer" => Scalar::Integer,
                    "real" => Scalar::Real,
                    _ => Scalar::Date,
                };
                Ok(Plist::Scalar(kind, text.trim().to_string()))
            }
            _ => Err(unsupported()),
        }
    }
}

/// XML carries data as base64; the other two formats carry it as hex between
/// angle brackets, and all three should read alike.
fn data(text: &str) -> Result<Plist, XmlPlistError> {
    let bytes = decode_base64(text);
    let bytes = bytes.ok_or_else(|| XmlPlistError::Malformed("<data> is not base64".into()))?;
    Ok(data_of_bytes(&bytes))
}

/// The bytes of data in the form of [`Scalar::Data`].
pub(crate) fn bytes_of_data(text: &str) -> Vec<u8> {
    let digits: Vec<u8> = text
        .chars()
        .filter_map(|c| c.to_digit(16))
        .map(|it| it as u8)
        .collect();
    digits
        .chunks(2)
        .map(|pair| pair.iter().fold(0, |byte, digit| byte << 4 | digit))
        .collect()
}

/// The opposite of [`bytes_of_data`].
pub(crate) fn data_of_bytes(bytes: &[u8]) -> Plist {
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    Plist::Scalar(Scalar::Data, format!("<{hex}>"))
}

/// Decode base64, ignoring whitespace. `None` when it holds anything else.
pub(crate) fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buffer: u32 = 0;
    let mut bits = 0u32;
    for character in text.chars().filter(|c| !c.is_whitespace()) {
        let value = match character {
            'A'..='Z' => character as u32 - 'A' as u32,
            'a'..='z' => character as u32 - 'a' as u32 + 26,
            '0'..='9' => character as u32 - '0' as u32 + 52,
            '+' => 62,
            '/' => 63,
            '=' => break,
            _ => return None,
        };
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

/// Serialize a plist as XML.
pub fn to_xml(plist: &Plist) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n",
    );
    write_value(&mut out, plist, 0);
    out.push_str("</plist>\n");
    out
}

/// The form of Apple: with tabs, and lines of data that end before column 76.
fn write_value(out: &mut String, plist: &Plist, depth: usize) {
    let pad = "\t".repeat(depth);
    match plist {
        Plist::Dict(dict) if dict.is_empty() => out.push_str(&format!("{pad}<dict/>\n")),
        Plist::Dict(dict) => {
            out.push_str(&format!("{pad}<dict>\n"));
            for (key, value) in dict.entries() {
                out.push_str(&format!("{pad}\t<key>{}</key>\n", escape(key)));
                write_value(out, value, depth + 1);
            }
            out.push_str(&format!("{pad}</dict>\n"));
        }
        Plist::Array(items) if items.is_empty() => out.push_str(&format!("{pad}<array/>\n")),
        Plist::Array(items) => {
            out.push_str(&format!("{pad}<array>\n"));
            for item in items {
                write_value(out, item, depth + 1);
            }
            out.push_str(&format!("{pad}</array>\n"));
        }
        Plist::String(text) => out.push_str(&format!("{pad}<string>{}</string>\n", escape(text))),
        Plist::Bool(value) => out.push_str(&format!(
            "{pad}<{}/>\n",
            if *value { "true" } else { "false" }
        )),
        Plist::Scalar(Scalar::Data, text) => {
            out.push_str(&format!("{pad}<data>\n"));
            // A tab is as wide as eight letters, but only the first eight count.
            let width = 76 - 8 * depth.min(8);
            for line in bytes_of_data(text).chunks(width / 4 * 3) {
                let pad = "\t".repeat(depth.min(8));
                out.push_str(&format!("{pad}{}\n", crate::sign::base64(line)));
            }
            out.push_str(&format!("{pad}</data>\n"));
        }
        Plist::Scalar(kind, text) => {
            let name = match kind {
                Scalar::Integer => "integer",
                Scalar::Real => "real",
                Scalar::Date => "date",
                Scalar::Data => unreachable!("written above"),
            };
            out.push_str(&format!("{pad}<{name}>{}</{name}>\n", escape(text)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_version_plist_shape() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>BuildVersion</key>
    <string>12263</string>
    <key>ProductBuildVersion</key>
    <string>24B8118</string>
    <key>Nested</key>
    <dict>
        <key>Flag</key>
        <true/>
        <key>List</key>
        <array>
            <string>a</string>
            <integer>2</integer>
        </array>
    </dict>
</dict>
</plist>
"#;
        let Plist::Dict(dict) = parse(xml).expect("parse") else {
            panic!("expected dictionary");
        };
        assert_eq!(
            dict.get("ProductBuildVersion")
                .and_then(Plist::as_str_value),
            Some("24B8118")
        );
        let Plist::Dict(nested) = dict.get("Nested").expect("nested") else {
            panic!("expected nested dictionary");
        };
        assert_eq!(
            nested.get("Flag").and_then(Plist::as_bool_value),
            Some(true)
        );
        let Plist::Array(list) = nested.get("List").expect("list") else {
            panic!("expected array");
        };
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn a_cdata_section_is_text() {
        // What `plutil` reads and refuses.
        let read = |element: &str| parse(&format!("<plist>{element}</plist>"));
        for (element, text) in [
            (
                "<string><![CDATA[a &amp; b <c>]]></string>",
                "a &amp; b <c>",
            ),
            (
                "<string> x &amp; <![CDATA[<b>]]> y </string>",
                " x & <b> y ",
            ),
            ("<string><![CDATA[a]]><![CDATA[b]]></string>", "ab"),
            ("<string><![CDATA[]]></string>", ""),
            (
                "<string><![CDATA[a<!-- c -->]]]]></string>",
                "a<!-- c -->]]",
            ),
            ("<real><![CDATA[1.5]]></real>", "1.5"),
        ] {
            let value = read(element).expect(element);
            assert_eq!(value.as_str_value(), Some(text), "{element}");
        }
        let Ok(Plist::Dict(keys)) = read("<dict><key><![CDATA[K&]]>z</key><true/></dict>") else {
            panic!("expected a dictionary");
        };
        assert_eq!(keys.keys(), ["K&z"]);
        for element in [
            "<integer><![CDATA[42]]></integer>",
            "<data><![CDATA[AAEC]]></data>",
            "<date><![CDATA[2020-01-01T00:00:00Z]]></date>",
            "<string><![CDATA[a</string>",
            "<![CDATA[a]]><string>b</string>",
        ] {
            read(element).expect_err(element);
        }
    }

    #[test]
    fn rejects_non_xml() {
        assert!(!is_xml("{ a = b; }"));
        assert!(matches!(parse("{ a = b; }"), Err(XmlPlistError::NotXml)));
    }
}

#[cfg(test)]
mod coverage {
    use super::*;

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(crate::test_fixtures::fixture("Plists").join(name))
            .unwrap_or_else(|error| panic!("read {name}: {error}"))
    }

    fn value<'a>(plist: &'a Plist, key: &str) -> &'a Plist {
        match plist {
            Plist::Dict(dict) => dict.get(key).unwrap_or_else(|| panic!("no {key}")),
            other => panic!("not a dictionary: {other:?}"),
        }
    }

    #[test]
    fn every_type_an_xml_plist_carries_is_read() {
        let text = String::from_utf8(fixture("sample-xml.plist")).unwrap();
        let plist = parse(&text).expect("parses");
        assert_eq!(value(&plist, "String").as_str_value(), Some("a value"));
        assert_eq!(value(&plist, "Integer").as_str_value(), Some("42"));
        assert_eq!(value(&plist, "Negative").as_str_value(), Some("-7"));
        assert_eq!(value(&plist, "Real").as_str_value(), Some("1.5"));
        assert_eq!(value(&plist, "True").as_bool_value(), Some(true));
        assert_eq!(value(&plist, "False").as_bool_value(), Some(false));
        assert_eq!(value(&plist, "Unicode").as_str_value(), Some("café ☕"));
        assert!(matches!(value(&plist, "Array"), Plist::Array(items) if items.len() == 4));
    }

    #[test]
    fn the_two_readers_agree_on_the_same_file() {
        // One document, two encodings: what each reader produces has to match, or
        // a project means something different depending on how it was saved.
        let xml = parse(&String::from_utf8(fixture("sample-xml.plist")).unwrap()).expect("xml");
        let binary =
            crate::formats::bplist::parse(&fixture("sample-binary.plist")).expect("binary");

        let (Plist::Dict(xml), Plist::Dict(binary)) = (xml, binary) else {
            panic!("both are dictionaries");
        };
        assert_eq!(xml.len(), binary.len());
        for key in xml.keys() {
            assert_eq!(
                xml.get(key),
                binary.get(key),
                "the readers disagree about '{key}'"
            );
        }
    }

    #[test]
    fn what_is_read_is_written_with_the_same_types() {
        let text = "<plist><array><integer>42</integer><real>1.5</real>\
            <date>2026-01-02T03:04:05Z</date><data> AQID\nBA== </data></array></plist>";
        let plist = parse(text).expect("parses");
        let written = to_xml(&plist);
        assert_eq!(parse(&written).expect("parses again"), plist);
        for element in [
            "<integer>42</integer>",
            "<real>1.5</real>",
            "<date>2026-01-02T03:04:05Z</date>",
            "\t<data>\n\tAQIDBA==\n\t</data>",
        ] {
            assert!(written.contains(element), "no {element} in {written}");
        }
    }

    #[test]
    fn a_document_that_is_not_a_plist_is_refused() {
        parse("<document><a/></document>").unwrap_err();
    }
}
