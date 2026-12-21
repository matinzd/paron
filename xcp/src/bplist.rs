//! A minimal reader for Apple's binary property lists (`bplist00`).
//!
//! `SDKSettings.plist` ships in this format, so reading an SDK's version means
//! parsing it. Only the types needed for that are supported: dictionaries,
//! arrays, strings, integers, reals, and booleans.

use crate::plist::Plist;

const HEADER: &[u8] = b"bplist00";
const TRAILER_LEN: usize = 32;

#[derive(Debug)]
pub enum BPlistError {
    NotBinary,
    Truncated,
    Unsupported(u8),
}

impl std::fmt::Display for BPlistError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BPlistError::NotBinary => write!(f, "not a binary plist"),
            BPlistError::Truncated => write!(f, "truncated binary plist"),
            BPlistError::Unsupported(marker) => {
                write!(f, "unsupported binary plist object 0x{marker:02x}")
            }
        }
    }
}

/// Whether `bytes` looks like a binary property list.
pub fn is_binary(bytes: &[u8]) -> bool {
    bytes.starts_with(HEADER)
}

struct Reader<'a> {
    bytes: &'a [u8],
    ref_size: usize,
    offsets: Vec<usize>,
}

/// Parse a binary plist into the same `Plist` type the ASCII parser produces.
pub fn parse(bytes: &[u8]) -> Result<Plist, BPlistError> {
    if !is_binary(bytes) {
        return Err(BPlistError::NotBinary);
    }
    if bytes.len() < HEADER.len() + TRAILER_LEN {
        return Err(BPlistError::Truncated);
    }

    let trailer = &bytes[bytes.len() - TRAILER_LEN..];
    let offset_size = trailer[6] as usize;
    let ref_size = trailer[7] as usize;
    let num_objects = read_uint(&trailer[8..16]) as usize;
    let top_object = read_uint(&trailer[16..24]) as usize;
    let table_offset = read_uint(&trailer[24..32]) as usize;

    if offset_size == 0 || ref_size == 0 || num_objects == 0 {
        return Err(BPlistError::Truncated);
    }
    // A truncated file may claim counts that overflow: check with arithmetic
    // that cannot, rather than panicking inside a build.
    let table_length = num_objects
        .checked_mul(offset_size)
        .ok_or(BPlistError::Truncated)?;
    let table_end = table_offset
        .checked_add(table_length)
        .ok_or(BPlistError::Truncated)?;
    if table_end > bytes.len() {
        return Err(BPlistError::Truncated);
    }

    let mut offsets = Vec::with_capacity(num_objects.min(4096));
    for i in 0..num_objects {
        let start = table_offset + i * offset_size;
        let raw = bytes.get(start..start + offset_size).ok_or(BPlistError::Truncated)?;
        offsets.push(read_uint(raw) as usize);
    }

    let reader = Reader {
        bytes,
        ref_size,
        offsets,
    };
    reader.object(top_object)
}

fn read_uint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0u64, |acc, b| (acc << 8) | u64::from(*b))
}

impl<'a> Reader<'a> {
    /// Read an object reference `index` (an object number).
    fn object(&self, index: usize) -> Result<Plist, BPlistError> {
        let offset = *self.offsets.get(index).ok_or(BPlistError::Truncated)?;
        if offset >= self.bytes.len() {
            return Err(BPlistError::Truncated);
        }
        self.value_at(offset)
    }

    fn value_at(&self, offset: usize) -> Result<Plist, BPlistError> {
        let marker = self.bytes[offset];
        let kind = marker >> 4;
        let info = marker & 0x0f;

        match kind {
            0x0 => match info {
                0x8 => Ok(Plist::Bool(false)),
                0x9 => Ok(Plist::Bool(true)),
                0x0 => Ok(Plist::String(String::new())), // null, represented as empty
                _ => Err(BPlistError::Unsupported(marker)),
            },
            0x1 => {
                // Integers are two's complement, so a negative one has to be read
                // as signed: `-7` is eight bytes of `f9` repeated, and reading
                // them unsigned turns it into a very large number.
                let size = 1usize << info;
                let start = offset + 1;
                let raw = self
                    .bytes
                    .get(start..start + size)
                    .ok_or(BPlistError::Truncated)?;
                let value = match size {
                    1 => i8::from_be_bytes([raw[0]]) as i64,
                    2 => i16::from_be_bytes([raw[0], raw[1]]) as i64,
                    4 => i32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]]) as i64,
                    8 => i64::from_be_bytes([
                        raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
                    ]),
                    _ => return Err(BPlistError::Unsupported(marker)),
                };
                Ok(Plist::String(value.to_string()))
            }
            0x2 => {
                let size = 1usize << info;
                let start = offset + 1;
                let raw = self
                    .bytes
                    .get(start..start + size)
                    .ok_or(BPlistError::Truncated)?;
                let value = match size {
                    4 => f32::from_bits(read_uint(raw) as u32) as f64,
                    8 => f64::from_bits(read_uint(raw)),
                    _ => return Err(BPlistError::Unsupported(marker)),
                };
                Ok(Plist::String(value.to_string()))
            }
            0x4 => {
                // Data, written the way the NeXTSTEP format writes it: as hex
                // between angle brackets. A plist carries it for things like a
                // test plan's configuration, and dropping it would silently
                // change what a build reads.
                let (count, start) = self.length(offset, info)?;
                let raw = self
                    .bytes
                    .get(start..start + count)
                    .ok_or(BPlistError::Truncated)?;
                let mut text = String::with_capacity(count * 2 + 2);
                text.push('<');
                for byte in raw {
                    text.push_str(&format!("{byte:02x}"));
                }
                text.push('>');
                Ok(Plist::String(text))
            }
            0x5 | 0x6 => {
                // ASCII or UTF-16 string.
                let (count, start) = self.length(offset, info)?;
                let raw = self
                    .bytes
                    .get(start..)
                    .ok_or(BPlistError::Truncated)?;
                if kind == 0x5 {
                    let text = raw.get(..count).ok_or(BPlistError::Truncated)?;
                    Ok(Plist::String(String::from_utf8_lossy(text).into_owned()))
                } else {
                    let byte_count = count * 2;
                    let text = raw.get(..byte_count).ok_or(BPlistError::Truncated)?;
                    let units: Vec<u16> = text
                        .chunks_exact(2)
                        .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                        .collect();
                    Ok(Plist::String(String::from_utf16_lossy(&units)))
                }
            }
            0xa => {
                let (count, start) = self.length(offset, info)?;
                let mut items = Vec::with_capacity(count);
                for i in 0..count {
                    let ref_start = start + i * self.ref_size;
                    let raw = self
                        .bytes
                        .get(ref_start..ref_start + self.ref_size)
                        .ok_or(BPlistError::Truncated)?;
                    items.push(self.object(read_uint(raw) as usize)?);
                }
                Ok(Plist::Array(items))
            }
            0xd => {
                let (count, start) = self.length(offset, info)?;
                let mut entries = Vec::with_capacity(count);
                for i in 0..count {
                    let key_start = start + i * self.ref_size;
                    let key_raw = self
                        .bytes
                        .get(key_start..key_start + self.ref_size)
                        .ok_or(BPlistError::Truncated)?;
                    let key = match self.object(read_uint(key_raw) as usize)? {
                        Plist::String(text) => text,
                        _ => return Err(BPlistError::Unsupported(marker)),
                    };
                    let value_start = start + (count + i) * self.ref_size;
                    let value_raw = self
                        .bytes
                        .get(value_start..value_start + self.ref_size)
                        .ok_or(BPlistError::Truncated)?;
                    let value = self.object(read_uint(value_raw) as usize)?;
                    entries.push((key, value));
                }
                Ok(Plist::Dict(crate::plist::PlistDict::from_entries(entries)))
            }
            _ => Err(BPlistError::Unsupported(marker)),
        }
    }

    /// Read a length, which may be inline or in a following integer object.
    fn length(&self, offset: usize, info: u8) -> Result<(usize, usize), BPlistError> {
        if info != 0x0f {
            return Ok((info as usize, offset + 1));
        }
        let int_marker = *self.bytes.get(offset + 1).ok_or(BPlistError::Truncated)?;
        if int_marker >> 4 != 0x1 {
            return Err(BPlistError::Unsupported(int_marker));
        }
        let size = 1usize << (int_marker & 0x0f);
        let start = offset + 2;
        let raw = self
            .bytes
            .get(start..start + size)
            .ok_or(BPlistError::Truncated)?;
        Ok((read_uint(raw) as usize, start + size))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_ascii_plists() {
        assert!(!is_binary(b"{ a = b; }"));
        assert!(matches!(parse(b"{ a = b; }"), Err(BPlistError::NotBinary)));
    }

    #[test]
    fn reads_a_binary_plist_fixture() {
        // Generated with Python's plistlib (binary format) and checked in.
        let path = "../fixtures/SDKSample/SDKSettings.plist";
        let bytes = std::fs::read(path).expect("fixture present");
        assert!(is_binary(&bytes));
        let parsed = parse(&bytes).expect("parse");
        let Plist::Dict(dict) = parsed else {
            panic!("expected a dictionary");
        };
        assert_eq!(dict.get("Version").and_then(Plist::as_str_value), Some("99.0"));
        assert_eq!(dict.get("Build").and_then(Plist::as_str_value), Some("99A123"));
        assert_eq!(
            dict.get("CanonicalName").and_then(Plist::as_str_value),
            Some("iphoneos99.0")
        );
    }
}

#[cfg(test)]
mod coverage {
    use super::*;

    fn sample() -> Plist {
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../fixtures/Plists/sample-binary.plist"),
        )
        .expect("read the binary fixture, written by Python's plistlib");
        parse(&bytes).expect("parses")
    }

    fn value<'a>(plist: &'a Plist, key: &str) -> &'a Plist {
        match plist {
            Plist::Dict(dict) => dict.get(key).unwrap_or_else(|| panic!("no {key}")),
            other => panic!("not a dictionary: {other:?}"),
        }
    }

    #[test]
    fn every_type_a_binary_plist_carries_is_read() {
        let plist = sample();
        assert_eq!(value(&plist, "String").as_str_value(), Some("a value"));
        assert_eq!(value(&plist, "Integer").as_str_value(), Some("42"));
        assert_eq!(value(&plist, "Negative").as_str_value(), Some("-7"));
        assert_eq!(value(&plist, "Real").as_str_value(), Some("1.5"));
        assert_eq!(value(&plist, "True").as_bool_value(), Some(true));
        assert_eq!(value(&plist, "False").as_bool_value(), Some(false));
        // A binary plist of the same content read as XML must agree with this,
        // which is what the XML reader's test asserts.
        // Data is written as hex between angle brackets, the way the NeXTSTEP
        // format writes it — so both readers agree on the same file's contents.
        assert_eq!(value(&plist, "Data").as_str_value(), Some("<0a0b0c>"));
        assert!(matches!(value(&plist, "Array"), Plist::Array(items) if items.len() == 4));
        assert!(matches!(value(&plist, "EmptyDict"), Plist::Dict(dict) if dict.is_empty()));
        assert!(matches!(value(&plist, "EmptyArray"), Plist::Array(items) if items.is_empty()));
    }

    #[test]
    fn a_nested_dictionary_is_reached() {
        let plist = sample();
        let nested = value(&plist, "Nested");
        let deeper = match nested {
            Plist::Dict(dict) => dict.get("Deeper").expect("Deeper"),
            other => panic!("not a dictionary: {other:?}"),
        };
        assert!(matches!(deeper, Plist::Dict(dict) if dict.get("Leaf").is_some()));
    }

    #[test]
    fn a_truncated_file_is_refused() {
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../fixtures/Plists/sample-binary.plist"),
        )
        .unwrap();
        for cut in [4, 20, bytes.len() / 2] {
            assert!(
                parse(&bytes[..cut]).is_err(),
                "a file truncated to {cut} bytes was accepted"
            );
        }
    }
}
