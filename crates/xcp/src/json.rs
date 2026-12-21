//! A small JSON reader.
//!
//! `.xcproj` is Xcode's newer project format: the same object model as
//! `.pbxproj` (`objects`, `rootObject`, `buildSettings`, … — the key names are
//! identical) written as JSON instead of a NeXTSTEP property list. Reading it
//! therefore needs a parser for the syntax, not a second model.
//!
//! Numbers are kept as their source text so they can be handed to the property
//! list model, where every scalar is a string.

use std::collections::BTreeMap;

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
    let bytes = text.as_bytes();
    let mut pos = 0usize;
    let value = parse_value(bytes, &mut pos)?;
    skip_whitespace(bytes, &mut pos);
    if pos != bytes.len() {
        return Err(format!("trailing input at byte {pos}"));
    }
    Ok(value)
}

fn skip_whitespace(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && matches!(bytes[*pos], b' ' | b'\t' | b'\n' | b'\r') {
        *pos += 1;
    }
}

fn parse_value(bytes: &[u8], pos: &mut usize) -> Result<Json, String> {
    skip_whitespace(bytes, pos);
    let Some(&byte) = bytes.get(*pos) else {
        return Err("unexpected end of input".to_string());
    };
    match byte {
        b'{' => parse_object(bytes, pos),
        b'[' => parse_array(bytes, pos),
        b'"' => Ok(Json::String(parse_string(bytes, pos)?)),
        b't' => expect(bytes, pos, "true").map(|_| Json::Bool(true)),
        b'f' => expect(bytes, pos, "false").map(|_| Json::Bool(false)),
        b'n' => expect(bytes, pos, "null").map(|_| Json::Null),
        _ => parse_number(bytes, pos),
    }
}

fn expect(bytes: &[u8], pos: &mut usize, word: &str) -> Result<(), String> {
    if bytes[*pos..].starts_with(word.as_bytes()) {
        *pos += word.len();
        Ok(())
    } else {
        Err(format!("expected {word} at byte {pos}"))
    }
}

fn parse_object(bytes: &[u8], pos: &mut usize) -> Result<Json, String> {
    *pos += 1; // {
    let mut map = BTreeMap::new();
    skip_whitespace(bytes, pos);
    if bytes.get(*pos) == Some(&b'}') {
        *pos += 1;
        return Ok(Json::Object(map));
    }
    loop {
        skip_whitespace(bytes, pos);
        let key = parse_string(bytes, pos)?;
        skip_whitespace(bytes, pos);
        if bytes.get(*pos) != Some(&b':') {
            return Err(format!("expected ':' at byte {pos}"));
        }
        *pos += 1;
        let value = parse_value(bytes, pos)?;
        map.insert(key, value);
        skip_whitespace(bytes, pos);
        match bytes.get(*pos) {
            Some(b',') => {
                *pos += 1;
            }
            Some(b'}') => {
                *pos += 1;
                return Ok(Json::Object(map));
            }
            _ => return Err(format!("expected ',' or '}}' at byte {pos}")),
        }
    }
}

fn parse_array(bytes: &[u8], pos: &mut usize) -> Result<Json, String> {
    *pos += 1; // [
    let mut items = Vec::new();
    skip_whitespace(bytes, pos);
    if bytes.get(*pos) == Some(&b']') {
        *pos += 1;
        return Ok(Json::Array(items));
    }
    loop {
        items.push(parse_value(bytes, pos)?);
        skip_whitespace(bytes, pos);
        match bytes.get(*pos) {
            Some(b',') => {
                *pos += 1;
            }
            Some(b']') => {
                *pos += 1;
                return Ok(Json::Array(items));
            }
            _ => return Err(format!("expected ',' or ']' at byte {pos}")),
        }
    }
}

fn parse_string(bytes: &[u8], pos: &mut usize) -> Result<String, String> {
    if bytes.get(*pos) != Some(&b'"') {
        return Err(format!("expected a string at byte {pos}"));
    }
    *pos += 1;
    let mut out = String::new();
    while let Some(&byte) = bytes.get(*pos) {
        *pos += 1;
        match byte {
            b'"' => return Ok(out),
            b'\\' => {
                let Some(&escape) = bytes.get(*pos) else {
                    return Err("unterminated escape".to_string());
                };
                *pos += 1;
                match escape {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{8}'),
                    b'f' => out.push('\u{c}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let hex = bytes
                            .get(*pos..*pos + 4)
                            .ok_or_else(|| "truncated \\u escape".to_string())?;
                        let code = u32::from_str_radix(
                            std::str::from_utf8(hex).map_err(|e| e.to_string())?,
                            16,
                        )
                        .map_err(|e| e.to_string())?;
                        *pos += 4;
                        // Surrogate pairs: a high surrogate is followed by one
                        // more \u escape.
                        if (0xd800..0xdc00).contains(&code)
                            && bytes.get(*pos) == Some(&b'\\')
                            && bytes.get(*pos + 1) == Some(&b'u')
                        {
                            let low_hex = bytes
                                .get(*pos + 2..*pos + 6)
                                .ok_or_else(|| "truncated \\u escape".to_string())?;
                            let low = u32::from_str_radix(
                                std::str::from_utf8(low_hex).map_err(|e| e.to_string())?,
                                16,
                            )
                            .map_err(|e| e.to_string())?;
                            *pos += 6;
                            let combined = 0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00);
                            out.push(char::from_u32(combined).unwrap_or('\u{fffd}'));
                            continue;
                        }
                        out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                    }
                    other => out.push(other as char),
                }
            }
            _ => out.push(byte as char),
        }
    }
    Err("unterminated string".to_string())
}

fn parse_number(bytes: &[u8], pos: &mut usize) -> Result<Json, String> {
    let start = *pos;
    if bytes.get(*pos) == Some(&b'-') {
        *pos += 1;
    }
    while let Some(&byte) = bytes.get(*pos) {
        if byte.is_ascii_digit() || matches!(byte, b'.' | b'e' | b'E' | b'+' | b'-') {
            *pos += 1;
        } else {
            break;
        }
    }
    if start == *pos {
        return Err(format!("unexpected character at byte {pos}"));
    }
    Ok(Json::Number(
        String::from_utf8_lossy(&bytes[start..*pos]).into_owned(),
    ))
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
