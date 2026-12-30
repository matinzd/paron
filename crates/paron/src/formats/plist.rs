//! Parser for the old-style (NeXTSTEP/OpenStep) ASCII property list used by
//! `.pbxproj` files.
//!
//! This is a hand-written recursive-descent parser over the subset Xcode emits:
//! dictionaries `{}`, arrays `()`, strings (bare or quoted), data `<>`, numbers,
//! and `YES`/`NO` booleans, with `//` and `/* */` comments.

#[derive(Debug, Clone, PartialEq)]
pub enum Plist {
    Dict(PlistDict),
    Array(Vec<Plist>),
    String(String),
    Bool(bool),
    /// A value of another type, as the text that an XML property list has for it. Data
    /// is hex between angle brackets, as in the old format.
    Scalar(Scalar, String),
}

/// The types that only the XML and the binary format have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scalar {
    Integer,
    Real,
    Date,
    Data,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlistDict {
    entries: Vec<(String, Plist)>,
}

impl PlistDict {
    /// Build a dictionary from key/value pairs (used by the binary parser).
    pub fn from_entries(entries: Vec<(String, Plist)>) -> Self {
        Self { entries }
    }

    pub fn get(&self, key: &str) -> Option<&Plist> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// Borrow the key/value pairs in insertion order.
    /// Mutable access to the entries, for rewriting values in place (used when
    /// processing `Info.plist`).
    pub fn entries_mut(&mut self) -> &mut Vec<(String, Plist)> {
        &mut self.entries
    }

    /// Set `key`, replacing an existing entry or appending a new one.
    pub fn insert(&mut self, key: &str, value: Plist) {
        if let Some(slot) = self.entries.iter_mut().find(|(k, _)| k == key) {
            slot.1 = value;
        } else {
            self.entries.push((key.to_string(), value));
        }
    }

    pub fn entries(&self) -> &[(String, Plist)] {
        &self.entries
    }

    pub fn keys(&self) -> Vec<&str> {
        self.entries.iter().map(|(k, _)| k.as_str()).collect()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Debug)]
pub enum PlistError {
    UnexpectedEof,
    UnexpectedChar {
        pos: usize,
        ch: char,
    },
    UnterminatedString {
        pos: usize,
    },
    UnterminatedComment {
        pos: usize,
    },
    /// Containers nested deeper than `MAX_DEPTH`.
    TooDeep {
        pos: usize,
    },
    /// A property list that is not a project, and what it lacks.
    NotAProject(&'static str),
}

/// How deeply containers may nest, in every property list and JSON reader here.
///
/// The readers recurse, so without a limit a file of nothing but opening
/// brackets overflows the stack. Real documents stay below twenty.
pub(crate) const MAX_DEPTH: usize = 128;

impl Plist {
    /// The text of a string, a number, a date or data.
    pub fn as_str_value(&self) -> Option<&str> {
        match self {
            Plist::String(s) | Plist::Scalar(_, s) => Some(s),
            _ => None,
        }
    }

    /// Return the value as a boolean if it is `YES`/`NO`.
    pub fn as_bool_value(&self) -> Option<bool> {
        match self {
            Plist::Bool(b) => Some(*b),
            Plist::String(s) if s == "YES" => Some(true),
            Plist::String(s) if s == "NO" => Some(false),
            _ => None,
        }
    }
}

impl From<&str> for Plist {
    fn from(text: &str) -> Self {
        Self::String(text.to_string())
    }
}

impl From<String> for Plist {
    fn from(text: String) -> Self {
        Self::String(text)
    }
}

impl From<Vec<String>> for Plist {
    fn from(texts: Vec<String>) -> Self {
        Self::Array(texts.into_iter().map(Self::String).collect())
    }
}

impl From<Vec<(String, Plist)>> for Plist {
    fn from(entries: Vec<(String, Plist)>) -> Self {
        Self::Dict(PlistDict::from_entries(entries))
    }
}

impl std::fmt::Display for PlistError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlistError::UnexpectedEof => write!(f, "unexpected end of input"),
            PlistError::UnexpectedChar { pos, ch } => write!(f, "unexpected '{ch}' at byte {pos}"),
            PlistError::UnterminatedString { pos } => {
                write!(f, "unterminated string at byte {pos}")
            }
            PlistError::UnterminatedComment { pos } => {
                write!(f, "unterminated comment at byte {pos}")
            }
            PlistError::TooDeep { pos } => write!(f, "nested too deeply at byte {pos}"),
            PlistError::NotAProject(what) => write!(f, "not a project: it has no {what}"),
        }
    }
}

impl std::error::Error for PlistError {}

pub fn parse(input: &[u8]) -> Result<Plist, PlistError> {
    parse_text(input, false)
}

/// Read the old-style text form, with or without the types that a property list has.
fn parse_text(input: &[u8], is_typed: bool) -> Result<Plist, PlistError> {
    let mut p = Parser {
        src: input,
        pos: 0,
        depth: 0,
        is_typed,
    };
    let value = p.parse_value()?;
    // The whole document should be consumed (modulo trailing whitespace/comments).
    p.skip_ws_and_comments();
    if p.peek() == Some(b';') {
        p.pos += 1;
        p.skip_ws_and_comments();
    }
    if p.pos < input.len() {
        return Err(p.unexpected());
    }
    Ok(value)
}

/// The keys and texts of a `.strings` file. A key without a text is its own text, and each one ends
/// with a `;`, also the last one.
pub fn parse_strings(text: &str) -> Result<Vec<(String, String)>, PlistError> {
    let mut p = Parser {
        src: text.strip_prefix('\u{feff}').unwrap_or(text).as_bytes(),
        pos: 0,
        depth: 0,
        is_typed: false,
    };
    let mut entries = Vec::new();
    loop {
        p.skip_ws_and_comments();
        if p.peek().is_none() {
            return Ok(entries);
        }
        let key = p.parse_key()?;
        p.skip_ws_and_comments();
        let value = if p.peek() == Some(b'=') {
            p.pos += 1;
            p.parse_key()?
        } else {
            key.clone()
        };
        p.skip_ws_and_comments();
        if p.peek() != Some(b';') {
            return Err(p.unexpected());
        }
        p.pos += 1;
        entries.push((key, value));
    }
}

struct Parser<'a> {
    src: &'a [u8],
    pos: usize,
    /// How many containers are open around the current position.
    depth: usize,
    /// Whether data is no text, and a bare `YES` is one. In a project it is the other way round,
    /// where all are settings.
    is_typed: bool,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn skip_ws_and_comments(&mut self) {
        loop {
            match self.peek() {
                Some(b) if b.is_ascii_whitespace() => self.pos += 1,
                Some(b'/') if self.src.get(self.pos + 1) == Some(&b'/') => {
                    // line comment
                    while let Some(b) = self.peek() {
                        if b == b'\n' {
                            break;
                        }
                        self.pos += 1;
                    }
                }
                Some(b'/') if self.src.get(self.pos + 1) == Some(&b'*') => {
                    self.pos += 2;
                    loop {
                        if self.pos >= self.src.len() {
                            break; // tolerate an unterminated comment
                        }
                        if self.src[self.pos] == b'*' && self.src.get(self.pos + 1) == Some(&b'/') {
                            self.pos += 2;
                            break;
                        }
                        self.pos += 1;
                    }
                }
                _ => return,
            }
        }
    }

    /// The error for whatever is at the current position.
    fn unexpected(&self) -> PlistError {
        let rest = &self.src[self.pos..];
        let character = String::from_utf8_lossy(&rest[..rest.len().min(4)])
            .chars()
            .next();
        match character {
            Some(ch) => PlistError::UnexpectedChar { pos: self.pos, ch },
            None => PlistError::UnexpectedEof,
        }
    }

    fn fail<T>(&self, e: PlistError) -> Result<T, PlistError> {
        Err(e)
    }

    /// Parse a single value (dictionary, array, string, number, or boolean).
    pub fn parse_value(&mut self) -> Result<Plist, PlistError> {
        self.skip_ws_and_comments();
        let Some(b) = self.peek() else {
            return self.fail(PlistError::UnexpectedEof);
        };
        match b {
            b'{' | b'(' => {
                if self.depth == MAX_DEPTH {
                    return self.fail(PlistError::TooDeep { pos: self.pos });
                }
                self.depth += 1;
                let value = if b == b'{' {
                    self.parse_dict()
                } else {
                    self.parse_array()
                };
                self.depth -= 1;
                value
            }
            b'<' => self.parse_data(),
            b'"' => Ok(Plist::String(self.parse_quoted_string()?)),
            _ => self.parse_bare_token(),
        }
    }

    fn parse_dict(&mut self) -> Result<Plist, PlistError> {
        self.pos += 1; // consume '{'
        let mut entries = Vec::new();
        loop {
            self.skip_ws_and_comments();
            match self.peek() {
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Plist::Dict(PlistDict { entries }));
                }
                None => return self.fail(PlistError::UnexpectedEof),
                _ => {
                    let key = self.parse_key()?;
                    self.skip_ws_and_comments();
                    let Some(b'=') = self.peek() else {
                        return Err(self.unexpected());
                    };
                    self.pos += 1; // consume '='
                    let value = self.parse_value()?;
                    entries.push((key, value));
                    // optional trailing ';'
                    self.skip_ws_and_comments();
                    if self.peek() == Some(b';') {
                        self.pos += 1;
                    }
                    // optional trailing comma ( tolerated )
                    self.skip_ws_and_comments();
                    if self.peek() == Some(b',') {
                        self.pos += 1;
                    }
                }
            }
        }
    }

    fn parse_key(&mut self) -> Result<String, PlistError> {
        self.skip_ws_and_comments();
        match self.peek() {
            Some(b'"') => self.parse_quoted_string(),
            _ => self.parse_bare_token_as_string(),
        }
    }

    fn parse_array(&mut self) -> Result<Plist, PlistError> {
        self.pos += 1; // consume '('
        let mut items = Vec::new();
        loop {
            self.skip_ws_and_comments();
            match self.peek() {
                Some(b')') => {
                    self.pos += 1;
                    return Ok(Plist::Array(items));
                }
                None => return self.fail(PlistError::UnexpectedEof),
                _ => {
                    items.push(self.parse_value()?);
                    // optional trailing ';' or ','
                    self.skip_ws_and_comments();
                    if self.peek() == Some(b';') {
                        self.pos += 1;
                    }
                    self.skip_ws_and_comments();
                    if self.peek() == Some(b',') {
                        self.pos += 1;
                    }
                }
            }
        }
    }

    fn parse_quoted_string(&mut self) -> Result<String, PlistError> {
        let start = self.pos;
        self.pos += 1; // consume opening '"'
        // The file is UTF-8, so its text is copied as bytes: a character may be
        // several of them.
        let mut out = Vec::new();
        loop {
            let Some(b) = self.peek() else {
                return self.fail(PlistError::UnterminatedString { pos: start });
            };
            self.pos += 1;
            match b {
                b'"' => return Ok(String::from_utf8_lossy(&out).into_owned()),
                b'\\' => {
                    let Some(esc) = self.peek() else {
                        return self.fail(PlistError::UnterminatedString { pos: start });
                    };
                    let decoded = match esc {
                        b'a' => '\x07',
                        b'b' => '\x08',
                        b'f' => '\x0c',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'v' => '\x0b',
                        b'U' => {
                            self.pos += 1;
                            out.extend_from_slice(self.code(4, 16)?.to_string().as_bytes());
                            continue;
                        }
                        b'0'..=b'7' => {
                            out.extend_from_slice(self.code(3, 8)?.to_string().as_bytes());
                            continue;
                        }
                        other => {
                            out.push(other);
                            self.pos += 1;
                            continue;
                        }
                    };
                    self.pos += 1;
                    out.push(decoded as u8);
                }
                _ => out.push(b),
            }
        }
    }

    /// The character an escape gives by number: up to `digits` digits in `radix`.
    fn code(&mut self, digits: usize, radix: u32) -> Result<char, PlistError> {
        let start = self.pos;
        let mut code = 0;
        while self.pos < start + digits {
            let Some(digit) = self.peek().and_then(|b| (b as char).to_digit(radix)) else {
                break;
            };
            code = code * radix + digit;
            self.pos += 1;
        }
        // Past ASCII an octal escape is in the NeXTSTEP character set, which
        // nothing written this century uses.
        let known = self.pos > start && (radix == 16 || code < 0x80);
        match char::from_u32(code).filter(|_| known) {
            Some(character) => Ok(character),
            None => {
                self.pos = start;
                Err(self.unexpected())
            }
        }
    }

    /// Data, `<0a0b0c0d 0e0f>`, kept as one string without the spaces that group
    /// its digits.
    fn parse_data(&mut self) -> Result<Plist, PlistError> {
        self.pos += 1; // consume '<'
        let mut out = String::from("<");
        loop {
            match self.peek() {
                Some(b'>') if out.len() % 2 == 1 => {
                    self.pos += 1;
                    out.push('>');
                    return Ok(match self.is_typed {
                        true => Plist::Scalar(Scalar::Data, out),
                        false => Plist::String(out),
                    });
                }
                Some(b) if b.is_ascii_hexdigit() => out.push(b.to_ascii_lowercase() as char),
                Some(b) if b.is_ascii_whitespace() => {}
                _ => return Err(self.unexpected()),
            }
            self.pos += 1;
        }
    }

    /// Read a bare token (unquoted string / number / boolean) up to a delimiter.
    fn parse_bare_token(&mut self) -> Result<Plist, PlistError> {
        let tok = self.parse_bare_token_as_string()?;
        if self.is_typed {
            return Ok(Plist::String(tok));
        }
        if tok == "YES" {
            return Ok(Plist::Bool(true));
        }
        if tok == "NO" {
            return Ok(Plist::Bool(false));
        }
        // Numeric tokens are kept verbatim (e.g. "17.0" stays "17.0", not "17")
        // because build settings are semantically strings and fidelity matters.
        Ok(Plist::String(tok))
    }

    fn parse_bare_token_as_string(&mut self) -> Result<String, PlistError> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_whitespace()
                || matches!(b, b';' | b',' | b'{' | b'}' | b'(' | b')' | b'=')
                || (b == b'/'
                    && self
                        .src
                        .get(self.pos + 1)
                        .is_some_and(|c| c == &b'/' || c == &b'*'))
            {
                break;
            }
            self.pos += 1;
        }
        if self.pos == start {
            return Err(self.unexpected());
        }
        Ok(String::from_utf8_lossy(&self.src[start..self.pos]).into_owned())
    }
}

/// Read a property list in whichever format it was written: binary, XML, or the
/// old-style text one.
pub fn parse_any(bytes: &[u8]) -> Result<Plist, String> {
    if crate::formats::bplist::is_binary(bytes) {
        return crate::formats::bplist::parse(bytes).map_err(|e| e.to_string());
    }
    if let Ok(text) = std::str::from_utf8(bytes)
        && crate::formats::xmlplist::is_xml(text)
    {
        return crate::formats::xmlplist::parse(text).map_err(|e| e.to_string());
    }
    parse_text(bytes, true).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_simple_dict() {
        let input = b"{ isa = PBXBuildFile; fileRef = ABC123; };";
        let plist = parse(input).unwrap();
        let dict = match plist {
            Plist::Dict(d) => d,
            other => panic!("expected dict, got {other:?}"),
        };
        assert_eq!(
            dict.get("isa").unwrap(),
            &Plist::String("PBXBuildFile".into())
        );
        assert_eq!(
            dict.get("fileRef").unwrap(),
            &Plist::String("ABC123".into())
        );
    }

    #[test]
    fn parses_the_texts_of_a_strings_file() {
        let text = "\u{feff}/* a */ \"a b\" = \"\\\"c\\\"\"; // d\n e = f;\"g\" ;";
        let pairs = [("a b", "\"c\""), ("e", "f"), ("g", "g")];
        let pairs = pairs.map(|(key, value)| (key.to_string(), value.to_string()));
        assert_eq!(parse_strings(text).unwrap(), pairs);
        assert_eq!(parse_strings("// only this").unwrap(), []);
        for wrong in [
            "a = b",
            "a = ;",
            "a = b c;",
            "a = (b);",
            "\"a\" \"b\";",
            "= b;",
        ] {
            parse_strings(wrong).unwrap_err();
        }
    }

    #[test]
    fn parses_array_with_trailing_semicolons() {
        // wrap in a dict to have a top-level value
        let plist = parse(b"{ children = ( AAA; BBB; CCC; ); };").unwrap();
        let dict = match plist {
            Plist::Dict(d) => d,
            _ => panic!(),
        };
        match dict.get("children").unwrap() {
            Plist::Array(items) => {
                assert_eq!(items.len(), 3);
                assert_eq!(items[0], Plist::String("AAA".into()));
                assert_eq!(items[2], Plist::String("CCC".into()));
            }
            other => panic!("expected array, got {other:?}"),
        }
    }

    #[test]
    fn parses_comments_and_numeric_tokens_verbatim() {
        let input = b"{ buildActionMask = 2147483647; /* comment */ target = 17.0; name = Debug; }";
        let dict = match parse(input).unwrap() {
            Plist::Dict(d) => d,
            _ => panic!(),
        };
        // Numeric tokens are preserved exactly as written.
        assert_eq!(
            dict.get("buildActionMask").unwrap(),
            &Plist::String("2147483647".into())
        );
        assert_eq!(dict.get("target").unwrap(), &Plist::String("17.0".into()));
        assert_eq!(dict.get("name").unwrap(), &Plist::String("Debug".into()));
    }

    #[test]
    fn parses_bools() {
        let dict = match parse(b"{ ONLY_ACTIVE_ARCH = YES; GCC_DYNAMIC_NO_PIC = NO; }").unwrap() {
            Plist::Dict(d) => d,
            _ => panic!(),
        };
        assert_eq!(dict.get("ONLY_ACTIVE_ARCH").unwrap(), &Plist::Bool(true));
        assert_eq!(dict.get("GCC_DYNAMIC_NO_PIC").unwrap(), &Plist::Bool(false));
    }

    #[test]
    fn parses_nested() {
        let input = b"{ objects = { A = { isa = X; }; B = { isa = Y; }; }; };";
        let dict = match parse(input).unwrap() {
            Plist::Dict(d) => d,
            _ => panic!(),
        };
        match dict.get("objects").unwrap() {
            Plist::Dict(objs) => {
                assert_eq!(objs.len(), 2);
                let a = match objs.get("A").unwrap() {
                    Plist::Dict(d) => d,
                    _ => panic!(),
                };
                assert_eq!(a.get("isa").unwrap(), &Plist::String("X".into()));
            }
            other => panic!("expected dict, got {other:?}"),
        }
    }
}
#[cfg(test)]
mod edge_cases {
    use super::*;

    fn dict_entry<'a>(plist: &'a Plist, key: &str) -> &'a Plist {
        match plist {
            Plist::Dict(dict) => dict.get(key).expect(key),
            other => panic!("not a dictionary: {other:?}"),
        }
    }

    #[test]
    fn escapes_in_quoted_strings_are_decoded() {
        let plist = parse(b"{ a = \"one\\ntwo\\tthree\\\\four\\\"five\"; }").expect("parses");
        assert_eq!(
            dict_entry(&plist, "a").as_str_value(),
            Some("one\ntwo\tthree\\four\"five")
        );
    }

    #[test]
    fn empty_containers_parse() {
        let plist = parse(b"{ a = { }; b = ( ); }").expect("parses");
        assert_eq!(
            dict_entry(&plist, "a"),
            &Plist::Dict(PlistDict::from_entries(vec![]))
        );
        assert_eq!(dict_entry(&plist, "b"), &Plist::Array(vec![]));
    }

    #[test]
    fn numbers_keep_their_text() {
        // A build setting is not a number to us: `1.0` and `1` differ, and so do
        // `010` and `8`.
        let plist = parse(b"{ a = -1; b = 1.5; c = 010; d = 0x10; }").expect("parses");
        for (key, text) in [("a", "-1"), ("b", "1.5"), ("c", "010"), ("d", "0x10")] {
            assert_eq!(dict_entry(&plist, key).as_str_value(), Some(text), "{key}");
        }
    }

    #[test]
    fn comments_are_ignored_inside_containers() {
        let plist = parse(b"{ /* before */ a = 1; // trailing\n b = 2; }").expect("parses");
        assert_eq!(dict_entry(&plist, "a").as_str_value(), Some("1"));
        assert_eq!(dict_entry(&plist, "b").as_str_value(), Some("2"));
    }

    #[test]
    fn an_unterminated_string_is_an_error() {
        parse(b"{ a = \"unfinished; }").unwrap_err();
    }

    #[test]
    fn a_key_without_a_value_is_an_error() {
        assert!(parse(b"{ a = ; }").is_err(), "a missing value was accepted");
        assert!(parse(b"{ a 1; }").is_err(), "a missing '=' was accepted");
    }

    #[test]
    fn data_values_are_read_as_they_are_written() {
        // Xcode writes `<...>` for data. It appears in test plans and in
        // entitlements, and silently dropping it would corrupt a build.
        let plist = parse(b"{ a = <0a0b0c>; }").expect("parses");
        assert_eq!(dict_entry(&plist, "a").as_str_value(), Some("<0a0b0c>"));
    }
}
