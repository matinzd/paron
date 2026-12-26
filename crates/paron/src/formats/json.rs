//! A small JSON reader.
//!
//! It reads two dialects. [`parse`] takes JSON as the standard has it, for asset and string
//! catalogues. [`parse_relaxed`] is for `project.xcproj`, where Xcode writes a comma after
//! the last item and also reads the parts of JSON5 that people use: comments, text in single
//! quotes and keys without quotes.
//!
//! Numbers are kept as their source text so they can be handed to the property
//! list model, where every scalar is a string.

use std::collections::BTreeMap;

use crate::formats::plist::MAX_DEPTH;

/// A JSON value.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    /// The number's text, exactly as written.
    Number(String),
    String(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

impl Json {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::String(s) => Some(s),
            Json::Number(n) => Some(n),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(map) => map.get(key),
            _ => None,
        }
    }
}

/// Parse a JSON document.
pub fn parse(text: &str) -> Result<Json, String> {
    Reader::new(text, false).document()
}

/// Parse a JSON document that may have comments, commas after the last item, text in single
/// quotes and keys without quotes. A key that an object has twice is an error.
pub fn parse_relaxed(text: &str) -> Result<Json, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    Reader::new(text, true).document()
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
    is_relaxed: bool,
}

impl<'a> Reader<'a> {
    fn new(text: &'a str, is_relaxed: bool) -> Self {
        Self {
            bytes: text.as_bytes(),
            pos: 0,
            is_relaxed,
        }
    }

    fn error(&self, what: &str) -> String {
        self.error_at(what, self.pos)
    }

    fn error_at(&self, what: &str, pos: usize) -> String {
        let before = &self.bytes[..pos];
        let line = before.split(|byte| *byte == b'\n').count();
        format!("{what} in line {line} (byte {pos})")
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn document(mut self) -> Result<Json, String> {
        let value = self.value(0)?;
        self.skip_space()?;
        if self.pos != self.bytes.len() {
            return Err(self.error("trailing input"));
        }
        Ok(value)
    }

    /// Skip white space, and comments where they are allowed.
    fn skip_space(&mut self) -> Result<(), String> {
        loop {
            while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
                self.pos += 1;
            }
            let rest = &self.bytes[self.pos..];
            if !self.is_relaxed {
                return Ok(());
            } else if rest.starts_with(b"//") {
                let end = rest.iter().position(|byte| *byte == b'\n');
                self.pos += end.unwrap_or(rest.len());
            } else if rest.starts_with(b"/*") {
                let end = rest[2..].windows(2).position(|two| two == b"*/");
                let end = end.ok_or_else(|| self.error("a comment without an end"))?;
                self.pos += end + 4;
            } else {
                return Ok(());
            }
        }
    }

    fn value(&mut self, depth: usize) -> Result<Json, String> {
        self.skip_space()?;
        match self.peek() {
            None => Err("unexpected end of input".to_string()),
            Some(b'{' | b'[') if depth == MAX_DEPTH => Err(self.error("nested too deeply")),
            Some(b'{') => self.object(depth + 1),
            Some(b'[') => self.array(depth + 1),
            Some(b'"' | b'\'') => Ok(Json::String(self.string()?)),
            Some(b't') => self.expect("true").map(|()| Json::Bool(true)),
            Some(b'f') => self.expect("false").map(|()| Json::Bool(false)),
            Some(b'n') => self.expect("null").map(|()| Json::Null),
            Some(_) => self.number(),
        }
    }

    fn expect(&mut self, word: &str) -> Result<(), String> {
        if !self.bytes[self.pos..].starts_with(word.as_bytes()) {
            return Err(self.error(&format!("expected {word}")));
        }
        self.pos += word.len();
        Ok(())
    }

    /// Read the items of an object or an array up to `end`, with `item` for each one.
    fn items(
        &mut self,
        end: u8,
        mut item: impl FnMut(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        self.pos += 1;
        self.skip_space()?;
        let mut is_done = self.peek() == Some(end);
        while !is_done {
            item(self)?;
            self.skip_space()?;
            if self.peek() == Some(b',') {
                self.pos += 1;
                self.skip_space()?;
                is_done = self.is_relaxed && self.peek() == Some(end);
            } else if self.peek() == Some(end) {
                is_done = true;
            } else {
                return Err(self.error(&format!("expected ',' or '{}'", end as char)));
            }
        }
        self.pos += 1;
        Ok(())
    }

    fn object(&mut self, depth: usize) -> Result<Json, String> {
        let mut map = BTreeMap::new();
        self.items(b'}', |reader| {
            let start = reader.pos;
            let key = reader.key()?;
            reader.skip_space()?;
            if reader.peek() != Some(b':') {
                return Err(reader.error("expected ':'"));
            }
            reader.pos += 1;
            let value = reader.value(depth)?;
            if reader.is_relaxed && map.contains_key(&key) {
                return Err(reader.error_at(&format!("the key {key:?} is there twice"), start));
            }
            map.insert(key, value);
            Ok(())
        })?;
        Ok(Json::Object(map))
    }

    fn array(&mut self, depth: usize) -> Result<Json, String> {
        let mut items = Vec::new();
        self.items(b']', |reader| {
            items.push(reader.value(depth)?);
            Ok(())
        })?;
        Ok(Json::Array(items))
    }

    fn key(&mut self) -> Result<String, String> {
        let start = self.pos;
        let is_name = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$');
        while self.is_relaxed && self.peek().is_some_and(is_name) {
            self.pos += 1;
        }
        if start == self.pos {
            return self.string();
        }
        Ok(String::from_utf8_lossy(&self.bytes[start..self.pos]).into_owned())
    }

    fn string(&mut self) -> Result<String, String> {
        let quote = match self.peek() {
            Some(b'"') => b'"',
            Some(b'\'') if self.is_relaxed => b'\'',
            _ => return Err(self.error("expected a string")),
        };
        self.pos += 1;
        // The text is UTF-8 and is copied as bytes: a character may be several.
        let mut out = Vec::new();
        while let Some(byte) = self.peek() {
            self.pos += 1;
            match byte {
                _ if byte == quote => return Ok(String::from_utf8_lossy(&out).into_owned()),
                b'\\' => {
                    let Some(escape) = self.peek() else {
                        return Err("unterminated escape".to_string());
                    };
                    self.pos += 1;
                    match escape {
                        b'"' | b'\\' | b'/' => out.push(escape),
                        b'\'' if self.is_relaxed => out.push(escape),
                        b'b' => out.push(0x08),
                        b'f' => out.push(0x0c),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => out.extend_from_slice(self.escaped()?.to_string().as_bytes()),
                        _ => return Err(self.error_at("unknown escape", self.pos - 1)),
                    }
                }
                0..=0x1f => return Err(self.error_at("control character", self.pos - 1)),
                _ => out.push(byte),
            }
        }
        Err("unterminated string".to_string())
    }

    /// The character of a `\u` escape, whose digits are next. One outside the
    /// basic plane is written as two escapes, a surrogate pair.
    fn escaped(&mut self) -> Result<char, String> {
        let start = self.pos;
        let mut units = vec![self.unit()?];
        if (0xd800..0xdc00).contains(&units[0]) && self.bytes[self.pos..].starts_with(b"\\u") {
            self.pos += 2;
            units.push(self.unit()?);
        }
        match char::decode_utf16(units).next() {
            Some(Ok(character)) => Ok(character),
            _ => Err(self.error_at("half a surrogate pair", start)),
        }
    }

    /// Four hexadecimal digits.
    fn unit(&mut self) -> Result<u16, String> {
        let mut value = 0;
        for _ in 0..4 {
            let digit = self
                .peek()
                .and_then(|byte| (byte as char).to_digit(16))
                .ok_or_else(|| self.error("expected four hexadecimal digits"))?;
            value = value << 4 | digit as u16;
            self.pos += 1;
        }
        Ok(value)
    }

    fn digits(&mut self) -> usize {
        let first = self.pos;
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.pos += 1;
        }
        self.pos - first
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let leading_zero = self.peek() == Some(b'0');
        let whole = self.digits();
        if whole == 0 || (leading_zero && whole > 1) {
            return Err(self.error("unexpected character"));
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if self.digits() == 0 {
                return Err(self.error("unexpected character"));
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if self.digits() == 0 {
                return Err(self.error("unexpected character"));
            }
        }
        Ok(Json::Number(
            String::from_utf8_lossy(&self.bytes[start..self.pos]).into_owned(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nested_objects_and_arrays() {
        let text = r#"{"a": 1, "b": [true, null, "x"], "c": {"d": -2.5}}"#;
        let value = parse(text).expect("parses");
        assert_eq!(value.get("a").and_then(Json::as_str), Some("1"));
        let Json::Array(items) = value.get("b").unwrap() else {
            panic!("expected an array");
        };
        assert_eq!(items[0], Json::Bool(true));
        assert_eq!(items[1], Json::Null);
        assert_eq!(items[2], Json::String("x".to_string()));
        assert_eq!(
            value
                .get("c")
                .and_then(|c| c.get("d"))
                .and_then(Json::as_str),
            Some("-2.5")
        );
    }

    #[test]
    fn reads_escapes_and_unicode() {
        let value = parse(r#""a\"b\\c\/d\ne\u0041""#).expect("parses");
        assert_eq!(value, Json::String("a\"b\\c/d\neA".to_string()));
    }

    #[test]
    fn rejects_malformed_input() {
        parse("{").unwrap_err();
        parse("{\"a\" 1}").unwrap_err();
        parse("[1,]").unwrap_err();
        parse("tru").unwrap_err();
        parse("{} extra").unwrap_err();
    }

    #[test]
    fn a_project_file_may_have_comments_and_commas_at_the_end() {
        let text = "\u{feff}// first\n{ /* a */ key: 'it\\'s', \"list\": [1, 2,], } // last";
        let value = parse_relaxed(text).expect("parses");
        assert_eq!(value.get("key").and_then(Json::as_str), Some("it's"));
        let list = ["1", "2"].map(|it| Json::Number(it.to_string()));
        assert_eq!(value.get("list"), Some(&Json::Array(list.into())));
        parse(text).unwrap_err();
    }

    #[test]
    fn a_damaged_project_file_is_refused_with_its_line() {
        for (text, error) in [
            (
                "{\n\"a\": 1,\n\"a\": 2 }",
                "the key \"a\" is there twice in line 3",
            ),
            ("{\n\"a\" 1 }", "expected ':' in line 2"),
            ("[1\n2]", "expected ',' or ']' in line 2"),
            ("[,]", "unexpected character in line 1"),
            ("[1,,]", "unexpected character in line 1"),
            ("{} /* open", "a comment without an end in line 1"),
            ("['open]", "unterminated string"),
        ] {
            let found = parse_relaxed(text).unwrap_err();
            assert!(found.starts_with(error), "{found}");
        }
    }
}

#[cfg(test)]
mod coverage {
    use super::*;

    #[test]
    fn numbers_keep_their_text_even_when_json_would_round_them() {
        // A UUID-like integer or a version in a project file must not come back
        // changed: this reader carries numbers as written.
        let value = parse("{\"a\": 1.0, \"b\": 9007199254740993, \"c\": -0.5e10}").expect("parses");
        assert_eq!(value.get("a").and_then(|v| v.as_str()), Some("1.0"));
        assert_eq!(
            value.get("b").and_then(|v| v.as_str()),
            Some("9007199254740993")
        );
        assert_eq!(value.get("c").and_then(|v| v.as_str()), Some("-0.5e10"));
    }

    #[test]
    fn a_string_with_every_escape_is_decoded() {
        let value =
            parse(r#""tab\there \"quoted\" back\\slash \u00e9 \ud83d\ude00""#).expect("parses");
        assert_eq!(
            value,
            Json::String("tab\there \"quoted\" back\\slash é 😀".to_string())
        );
    }

    #[test]
    fn the_last_of_a_repeated_key_wins() {
        // A project file with a key twice takes the later one, as a dictionary
        // would; the alternative — keeping both — produces a dict that cannot be
        // looked up.
        let value = parse("{\"a\": 1, \"a\": 2}").expect("parses");
        assert_eq!(value.get("a").and_then(|v| v.as_str()), Some("2"));
    }

    #[test]
    fn deep_nesting_is_read_to_the_end() {
        let mut text = String::new();
        for _ in 0..64 {
            text.push_str("{\"a\":");
        }
        text.push('1');
        for _ in 0..64 {
            text.push('}');
        }
        let value = parse(&text).expect("parses");
        let mut current = &value;
        for _ in 0..64 {
            current = current.get("a").expect("a level");
        }
        assert_eq!(current.as_str(), Some("1"));
    }

    #[test]
    fn malformed_documents_are_refused() {
        for text in [
            "{\"a\": }",
            "{\"a\" 1}",
            "[1,]",
            "{\"a\": 1,}",
            "unquoted",
            "{\"a\": \"unterminated}",
            "",
        ] {
            assert!(parse(text).is_err(), "accepted malformed JSON: {text:?}");
        }
    }
}
