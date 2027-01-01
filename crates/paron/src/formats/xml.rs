//! A minimal XML reader, for interface files.
//!
//! A storyboard is XML with no schema: elements, attributes and text, all of
//! which matter. This reads that much — comments, the XML declaration and the
//! doctype are skipped, entities are decoded, and nesting is preserved. It is not
//! a validating parser and does not pretend to be: it is enough to read what
//! Interface Builder writes.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::formats::plist::MAX_DEPTH;

/// An element: its name, attributes, children and text.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Element {
    pub name: String,
    pub attributes: BTreeMap<String, String>,
    pub children: Vec<Element>,
    /// The element's own text, with entities decoded.
    pub text: String,
    pub(crate) asked: Asked,
}

/// The names that a program asked for, by the name of the element.
type Names = BTreeMap<String, BTreeSet<String>>;

/// What a program asked the elements of a document for. They and their copies share this, so that
/// the program can say in the end what it never looked at.
#[derive(Debug, Default, Clone)]
pub(crate) struct Asked {
    attributes: Rc<RefCell<Names>>,
    keys: Rc<RefCell<Names>>,
}

/// It says nothing about the document.
impl PartialEq for Asked {
    fn eq(&self, _: &Asked) -> bool {
        true
    }
}

fn note(names: &RefCell<Names>, element: &str, name: &str) {
    if !has(names, element, name) {
        let mut names = names.borrow_mut();
        let names = names.entry(element.to_string()).or_default();
        names.insert(name.to_string());
    }
}

fn has(names: &RefCell<Names>, element: &str, name: &str) -> bool {
    let names = names.borrow();
    names.get(element).is_some_and(|names| names.contains(name))
}

impl Element {
    /// Whether the element is what its parent has for a key.
    pub fn is_for(&self, key: &str) -> bool {
        note(&self.asked.keys, &self.name, key);
        self.attribute("key") == Some(key)
    }

    /// The attributes that nobody asked an element with this name for.
    pub fn unasked(&self) -> impl Iterator<Item = &str> {
        let names = self.attributes.keys().map(String::as_str);
        names.filter(|name| !has(&self.asked.attributes, &self.name, name))
    }

    /// Whether nobody looked for an element with this name and this key.
    pub fn is_unasked_for(&self, key: &str) -> bool {
        !has(&self.asked.keys, &self.name, key)
    }

    /// An attribute, if the element has it.
    pub fn attribute(&self, name: &str) -> Option<&str> {
        note(&self.asked.attributes, &self.name, name);
        self.attributes.get(name).map(|value| value.as_str())
    }

    /// Whether a setting of Interface Builder is on, or `stock` if the element does not have it.
    pub fn flag(&self, name: &str, stock: bool) -> bool {
        self.attribute(name).map_or(stock, is_yes)
    }

    /// The first child with this name.
    pub fn child(&self, name: &str) -> Option<&Element> {
        self.children.iter().find(|child| child.name == name)
    }

    /// Every child with this name.
    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> {
        self.children.iter().filter(move |child| child.name == name)
    }
}

/// What `boolValue` of Foundation says. Xcode writes `YES` and `NO`, and Expo `true` and `false`.
/// Only a rare character before the value, such as a line separator, can give another answer.
pub fn is_yes(text: &str) -> bool {
    let text = text.trim_start();
    let number = text.strip_prefix(['+', '-']).unwrap_or(text);
    let number = number.trim_start_matches('0');
    text.starts_with(['Y', 'y', 'T', 't']) || number.starts_with(|it| matches!(it, '1'..='9'))
}

/// Parse a document and return its root element.
pub fn parse(text: &str) -> Result<Element, String> {
    // The mark that some editors write at the start of a file.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut parser = Parser {
        bytes: text.as_bytes(),
        text,
        pos: 0,
        asked: Asked::default(),
    };
    parser.skip_misc()?;
    let root = parser.element(0)?;
    parser.skip_misc()?;
    if !parser.rest().is_empty() {
        return Err("there is content after the root element".to_string());
    }
    Ok(root)
}

struct Parser<'a> {
    bytes: &'a [u8],
    text: &'a str,
    pos: usize,
    asked: Asked,
}

impl Parser<'_> {
    fn rest(&self) -> &str {
        &self.text[self.pos..]
    }

    /// Skip whitespace, comments, the declaration and the doctype.
    fn skip_misc(&mut self) -> Result<(), String> {
        loop {
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }
            let rest = self.rest();
            if rest.starts_with("<?") {
                self.pos += rest.find("?>").ok_or("unterminated declaration")? + 2;
            } else if rest.starts_with("<!--") {
                self.pos += rest.find("-->").ok_or("unterminated comment")? + 3;
            } else if rest.starts_with("<!DOCTYPE") {
                self.pos += rest.find('>').ok_or("unterminated doctype")? + 1;
            } else {
                return Ok(());
            }
        }
    }

    /// Read an element inside `depth` others. A limit on that stops a damaged file
    /// from using up the stack.
    fn element(&mut self, depth: usize) -> Result<Element, String> {
        if depth == MAX_DEPTH {
            return Err(format!("nested too deeply at {}", self.pos));
        }
        if !self.rest().starts_with('<') {
            return Err(format!("expected an element at {}", self.pos));
        }
        self.pos += 1;
        let name = self.name()?;
        let mut attributes = BTreeMap::new();
        loop {
            self.skip_space();
            let rest = self.rest();
            if rest.starts_with("/>") {
                self.pos += 2;
                return Ok(Element {
                    name,
                    attributes,
                    children: Vec::new(),
                    text: String::new(),
                    asked: self.asked.clone(),
                });
            }
            if rest.starts_with('>') {
                self.pos += 1;
                break;
            }
            let key = self.name()?;
            self.skip_space();
            if !self.rest().starts_with('=') {
                return Err(format!("attribute {key} has no value at {}", self.pos));
            }
            self.pos += 1;
            self.skip_space();
            let value = self.quoted()?;
            attributes.insert(key, value);
        }

        let mut children = Vec::new();
        let mut text = String::new();
        loop {
            if self.rest().starts_with("</") {
                self.pos += 2;
                let closing = self.name()?;
                if closing != name {
                    return Err(format!("<{name}> closed by </{closing}>"));
                }
                self.skip_space();
                if !self.rest().starts_with('>') {
                    return Err("unterminated closing tag".to_string());
                }
                self.pos += 1;
                break;
            }
            if self.rest().starts_with("<!--") {
                // The spaces after it are a part of the text.
                self.pos += self.rest().find("-->").ok_or("unterminated comment")? + 3;
                continue;
            }
            if let Some(rest) = self.rest().strip_prefix("<![CDATA[") {
                let end = rest.find("]]>").ok_or("unterminated CDATA section")?;
                text.push_str(&rest[..end].replace("\r\n", "\n").replace('\r', "\n"));
                self.pos += "<![CDATA[".len() + end + "]]>".len();
                continue;
            }
            if self.rest().starts_with('<') {
                children.push(self.element(depth + 1)?);
                continue;
            }
            if self.pos >= self.bytes.len() {
                return Err(format!("<{name}> is not closed"));
            }
            // Text: collect up to the next tag.
            let start = self.pos;
            while self.pos < self.bytes.len() && self.bytes[self.pos] != b'<' {
                self.pos += 1;
            }
            let read = self.text[start..self.pos].replace("\r\n", "\n");
            text.push_str(&decode_entities(&read.replace('\r', "\n")));
        }
        Ok(Element {
            name,
            attributes,
            children,
            text,
            asked: self.asked.clone(),
        })
    }

    fn name(&mut self) -> Result<String, String> {
        let start = self.pos;
        while self.pos < self.bytes.len() {
            let byte = self.bytes[self.pos];
            if byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b':') {
                self.pos += 1;
            } else {
                break;
            }
        }
        if start == self.pos {
            return Err(format!("expected a name at {start}"));
        }
        Ok(self.text[start..self.pos].to_string())
    }

    fn quoted(&mut self) -> Result<String, String> {
        let quote = *self.bytes.get(self.pos).ok_or("expected a quoted value")?;
        if quote != b'"' && quote != b'\'' {
            return Err(format!("expected a quote at {}", self.pos));
        }
        self.pos += 1;
        let start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos] != quote {
            self.pos += 1;
        }
        if self.pos >= self.bytes.len() {
            return Err("unterminated attribute value".to_string());
        }
        if self.text[start..self.pos].contains('<') {
            return Err(format!("a '<' in the attribute value at {start}"));
        }
        // A line break or a tab in the file counts as a space here. One that is meant has
        // its number, such as `&#10;`.
        let value = self.text[start..self.pos].replace("\r\n", " ");
        let value = decode_entities(&value.replace(['\r', '\n', '\t'], " "));
        self.pos += 1;
        Ok(value)
    }

    fn skip_space(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }
}

/// Decode the entities XML defines, and numeric character references.
pub(crate) fn decode_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        match tail.find(';') {
            Some(end) => {
                let entity = &tail[1..end];
                let decoded = match entity {
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "amp" => Some('&'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    other => other
                        .strip_prefix("#x")
                        .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                        .or_else(|| {
                            other
                                .strip_prefix('#')
                                .and_then(|dec| dec.parse::<u32>().ok())
                        })
                        .and_then(char::from_u32),
                };
                match decoded {
                    Some(character) => {
                        out.push(character);
                        rest = &tail[end + 1..];
                    }
                    None => {
                        out.push('&');
                        rest = &tail[1..];
                    }
                }
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Text as it may appear in XML.
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> String {
        std::fs::read_to_string(crate::test_fixtures::fixture(
            "StoryboardSample/Main.storyboard",
        ))
        .expect("read the sample storyboard")
    }

    #[test]
    fn a_flag_is_what_ibtool_reads() {
        for text in ["YES", "true", "1", "yes", "TRUE", "y", "t", "2", " YES"] {
            assert!(is_yes(text), "{text:?}");
        }
        for text in ["+1", "-1", "01", "-01", " +1", "-9"] {
            assert!(is_yes(text), "{text:?}");
        }
        for text in ["NO", "false", "0", "no", "FALSE", "n", "f", "x", "", "on"] {
            assert!(!is_yes(text), "{text:?}");
        }
        for text in ["+YES", "-true", "0true", "00y", "+0", "+ 1", "0 1", "--1"] {
            assert!(!is_yes(text), "{text:?}");
        }
    }

    #[test]
    fn a_document_nested_too_deeply_is_refused() {
        let nested = |depth: usize| "<a>".repeat(depth) + &"</a>".repeat(depth);
        parse(&nested(MAX_DEPTH)).expect("is not too deep");
        for depth in [MAX_DEPTH + 1, 100_000] {
            let error = parse(&nested(depth)).expect_err("is refused");
            assert!(error.contains("nested too deeply"), "{error}");
        }
    }

    #[test]
    fn a_storyboard_reads_as_a_tree() {
        let root = parse(&sample()).expect("parses");
        assert_eq!(root.name, "document");
        assert_eq!(root.attribute("initialViewController"), Some("VC-1"));
        assert_eq!(root.attribute("targetRuntime"), Some("iOS.CocoaTouch"));

        let scenes = root.child("scenes").expect("scenes");
        assert_eq!(scenes.children_named("scene").count(), 1);
        let objects = scenes
            .child("scene")
            .unwrap()
            .child("objects")
            .expect("objects");
        let controller = objects.child("viewController").expect("a view controller");
        assert_eq!(controller.attribute("id"), Some("VC-1"));

        let view = controller.child("view").expect("its view");
        assert_eq!(view.attribute("id"), Some("V-1"));
        let label = view
            .child("subviews")
            .and_then(|subviews| subviews.child("label"))
            .expect("a label");
        assert_eq!(label.attribute("text"), Some("From a storyboard"));
    }

    #[test]
    fn entities_and_text_are_decoded() {
        let root = parse("<a b=\"x &amp; y\">left &lt; right</a>").expect("parses");
        assert_eq!(root.attribute("b"), Some("x & y"));
        assert_eq!(root.text, "left < right");
        assert_eq!(parse("<a>caf&#233; &#x41;</a>").unwrap().text, "café A");
    }

    #[test]
    fn line_breaks_and_cdata_are_read_as_xml_says() {
        let root =
            parse("<a b=\"1\r\n2\t3&#10;4&#13;\">1\r\n2\r3&#13;<![CDATA[<b> &amp;\r]]>.</a>");
        let root = root.expect("parses");
        assert_eq!(root.attribute("b"), Some("1 2 3\n4\r"));
        assert_eq!(root.text, "1\n2\n3\r<b> &amp;\n.");
        assert_eq!(parse("<a><!--b-->  c</a>").expect("parses").text, "  c");
        assert!(
            parse("<a><![CDATA[b</a>").is_err(),
            "an open section accepted"
        );
    }

    #[test]
    fn self_closing_and_empty_elements_parse() {
        let root = parse("<point x=\"1\" y=\"2\"/>").expect("parses");
        assert_eq!(root.attribute("x"), Some("1"));
        assert!(root.children.is_empty());
        let nested = parse("<a><b/></a>").expect("parses");
        assert_eq!(nested.child("b").map(|e| e.name.as_str()), Some("b"));
    }

    #[test]
    fn a_malformed_document_is_rejected() {
        assert!(parse("<a><b></a>").is_err(), "mismatched close accepted");
        assert!(parse("<a").is_err(), "unterminated tag accepted");
        assert!(parse("<a b=x/>").is_err(), "unquoted attribute accepted");
        assert!(parse("<a/><b/>").is_err(), "a second root accepted");
        assert!(parse("<a/>\n<!-- end -->\n").is_ok(), "a comment refused");
    }

    #[test]
    fn declarations_and_comments_are_skipped() {
        let text = "<?xml version=\"1.0\"?>\n<!-- a comment -->\n<!DOCTYPE x>\n<root><!-- inner --><a/></root>";
        let root = parse(text).expect("parses");
        assert_eq!(root.name, "root");
        assert_eq!(root.children.len(), 1);
    }
}
