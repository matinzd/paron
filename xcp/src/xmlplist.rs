//! A minimal reader for XML property lists.
//!
//! Xcode's `version.plist` and many `Info.plist` files are XML, so reading
//! build numbers means parsing them. Only the plist-relevant subset is
//! supported: `<dict>`, `<array>`, `<string>`, `<integer>`, `<real>`,
//! `<true/>` and `<false/>`, with comments and the doctype ignored.

use crate::plist::Plist;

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
    let _ = parser.expect_open("plist");
    let value = parser.value()?;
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
        self.skip_misc().ok();
        let closing = format!("</{name}>");
        if self.rest().starts_with(&closing) {
            self.bump(closing.len());
            return true;
        }
        false
    }

    /// Read text up to `</name>`.
    fn text_until(&mut self, name: &str) -> Result<String, XmlPlistError> {
        let rest = self.rest();
        let closing = format!("</{name}>");
        match rest.find(&closing) {
            Some(index) => {
                let text = unescape(rest[..index].trim());
                self.bump(index + closing.len());
                Ok(text)
            }
            None => Err(XmlPlistError::Malformed(format!("missing {closing}"))),
        }
    }

    fn value(&mut self) -> Result<Plist, XmlPlistError> {
        self.skip_misc()?;
        let rest = self.rest();
        if rest.starts_with("<dict>") {
            self.bump("<dict>".len());
            let mut entries = Vec::new();
            loop {
                if self.at_close("dict") {
                    break;
                }
                if self.rest().starts_with("<key>") {
                    self.bump("<key>".len());
                    let key = self.text_until("key")?;
                    let value = self.value()?;
                    entries.push((key, value));
                } else {
                    // Comments or whitespace only.
                    let before = self.pos;
                    self.skip_misc()?;
                    if self.pos == before {
                        return Err(XmlPlistError::Malformed("unexpected content in <dict>".into()));
                    }
                }
            }
            return Ok(Plist::Dict(crate::plist::PlistDict::from_entries(entries)));
        }
        if rest.starts_with("<array>") {
            self.bump("<array>".len());
            let mut items = Vec::new();
            loop {
                if self.at_close("array") {
                    break;
                }
                let before = self.pos;
                self.skip_misc()?;
                if self.at_close("array") {
                    break;
                }
                if self.pos == before && !self.rest().starts_with('<') {
                    return Err(XmlPlistError::Malformed("unexpected content in <array>".into()));
                }
                items.push(self.value()?);
            }
            return Ok(Plist::Array(items));
        }
        if rest.starts_with("<string>") {
            self.bump("<string>".len());
            return Ok(Plist::String(self.text_until("string")?));
        }
        if rest.starts_with("<integer>") {
            self.bump("<integer>".len());
            let text = self.text_until("integer")?;
            return Ok(Plist::String(text));
        }
        if rest.starts_with("<real>") {
            self.bump("<real>".len());
            let text = self.text_until("real")?;
            return Ok(Plist::String(text));
        }
        // Dates and binary data appear in provisioning profiles and in real
        // property lists. They are carried as text: nothing xcp reads them for
        // needs a richer type yet, and rejecting them fails a whole profile.
        if rest.starts_with("<date>") {
            self.bump("<date>".len());
            return Ok(Plist::String(self.text_until("date")?));
        }
        if rest.starts_with("<data>") {
            self.bump("<data>".len());
            let text = self.text_until("data")?;
            return Ok(Plist::String(text.trim().to_string()));
        }
        if rest.starts_with("<true/>") {
            self.bump("<true/>".len());
            return Ok(Plist::Bool(true));
        }
        if rest.starts_with("<false/>") {
            self.bump("<false/>".len());
            return Ok(Plist::Bool(false));
        }
        Err(XmlPlistError::Malformed(format!(
            "unsupported element at: {}",
            &rest[..rest.len().min(24)]
        )))
    }
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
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
            dict.get("ProductBuildVersion").and_then(Plist::as_str_value),
            Some("24B8118")
        );
        let Plist::Dict(nested) = dict.get("Nested").expect("nested") else {
            panic!("expected nested dictionary");
        };
        assert_eq!(nested.get("Flag").and_then(Plist::as_bool_value), Some(true));
        let Plist::Array(list) = nested.get("List").expect("list") else {
            panic!("expected array");
        };
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn rejects_non_xml() {
        assert!(!is_xml("{ a = b; }"));
        assert!(matches!(parse("{ a = b; }"), Err(XmlPlistError::NotXml)));
    }
}
