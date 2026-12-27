//! Apple's binary property lists (`bplist00`): a reader, and a writer.
//!
//! `SDKSettings.plist` ships in this format, so reading an SDK's version means
//! parsing it. Every type a property list can hold is read: dictionaries,
//! arrays, strings, integers, reals, booleans, dates, data and the places in a keyed archive.

use std::cell::Cell;
use std::collections::HashMap;

use crate::formats::plist::{MAX_DEPTH, Plist, PlistDict, Scalar};

const HEADER: &[u8] = b"bplist00";
const TRAILER_LEN: usize = 32;

#[derive(Debug)]
pub enum BPlistError {
    NotBinary,
    Truncated,
    Unsupported(u8),
    /// Containers that hold themselves, or that nest or repeat far beyond what a
    /// file of this size describes.
    TooLarge,
    /// A value that the writer cannot write.
    NotWritable(String),
}

impl std::fmt::Display for BPlistError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BPlistError::NotBinary => write!(f, "not a binary plist"),
            BPlistError::Truncated => write!(f, "truncated binary plist"),
            BPlistError::Unsupported(marker) => {
                write!(f, "unsupported binary plist object 0x{marker:02x}")
            }
            BPlistError::TooLarge => {
                write!(f, "binary plist nests or repeats its objects without end")
            }
            BPlistError::NotWritable(value) => {
                write!(f, "a binary plist cannot have the value {value}")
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
    /// How many more objects, and bytes of text, may be read. An object may be
    /// referred to any number of times, so a small file can describe a document
    /// that no memory holds.
    objects_left: Cell<usize>,
    text_left: Cell<usize>,
}

/// Take `amount` from what is `left`.
fn spend(left: &Cell<usize>, amount: usize) -> Result<(), BPlistError> {
    left.set(
        left.get()
            .checked_sub(amount)
            .ok_or(BPlistError::TooLarge)?,
    );
    Ok(())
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

    if !(1..=8).contains(&offset_size) || !(1..=8).contains(&ref_size) || num_objects == 0 {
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
        let raw = bytes
            .get(start..start + offset_size)
            .ok_or(BPlistError::Truncated)?;
        offsets.push(read_uint(raw) as usize);
    }

    let reader = Reader {
        bytes,
        ref_size,
        offsets,
        // A reference takes a byte, so only shared containers go past the
        // file's own length.
        objects_left: Cell::new(bytes.len() + (1 << 20)),
        text_left: Cell::new(1 << 28),
    };
    reader.object(top_object, 0)
}

fn read_uint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0u64, |acc, b| (acc << 8) | u64::from(*b))
}

impl<'a> Reader<'a> {
    /// Read an object reference `index` (an object number).
    fn object(&self, index: usize, depth: usize) -> Result<Plist, BPlistError> {
        if depth > MAX_DEPTH {
            return Err(BPlistError::TooLarge);
        }
        spend(&self.objects_left, 1)?;
        let offset = *self.offsets.get(index).ok_or(BPlistError::Truncated)?;
        if offset >= self.bytes.len() {
            return Err(BPlistError::Truncated);
        }
        self.value_at(offset, depth)
    }

    fn value_at(&self, offset: usize, depth: usize) -> Result<Plist, BPlistError> {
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
                // Only an integer of eight bytes has a sign: `-7` is `f9` after seven
                // bytes of `ff`, and one byte of `f9` is 249.
                let size = 1usize << info;
                let start = offset + 1;
                let raw = self
                    .bytes
                    .get(start..start + size)
                    .ok_or(BPlistError::Truncated)?;
                let value = match size {
                    1 | 2 | 4 | 8 => read_uint(raw) as i64,
                    // An unsigned integer too large for the row above.
                    16 if read_uint(&raw[..8]) == 0 => {
                        return Ok(Plist::Scalar(
                            Scalar::Integer,
                            read_uint(&raw[8..]).to_string(),
                        ));
                    }
                    _ => return Err(BPlistError::Unsupported(marker)),
                };
                Ok(Plist::Scalar(Scalar::Integer, value.to_string()))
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
                Ok(Plist::Scalar(Scalar::Real, value.to_string()))
            }
            0x3 => {
                let raw = self
                    .bytes
                    .get(offset + 1..offset + 9)
                    .ok_or(BPlistError::Truncated)?;
                date_text(f64::from_bits(read_uint(raw)))
                    .filter(|_| info == 0x3)
                    .map(|text| Plist::Scalar(Scalar::Date, text))
                    .ok_or(BPlistError::Unsupported(marker))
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
                spend(&self.text_left, count * 2)?;
                let mut text = String::with_capacity(count * 2 + 2);
                text.push('<');
                for byte in raw {
                    text.push_str(&format!("{byte:02x}"));
                }
                text.push('>');
                Ok(Plist::Scalar(Scalar::Data, text))
            }
            0x5 | 0x6 => {
                // ASCII or UTF-16 string.
                let (count, start) = self.length(offset, info)?;
                let raw = self.bytes.get(start..).ok_or(BPlistError::Truncated)?;
                spend(&self.text_left, count)?;
                if kind == 0x5 {
                    let text = raw.get(..count).ok_or(BPlistError::Truncated)?;
                    Ok(Plist::String(String::from_utf8_lossy(text).into_owned()))
                } else {
                    let byte_count = count * 2;
                    let text = raw.get(..byte_count).ok_or(BPlistError::Truncated)?;
                    let units: Vec<u16> = text
                        .as_chunks()
                        .0
                        .iter()
                        .map(|pair| u16::from_be_bytes(*pair))
                        .collect();
                    Ok(Plist::String(String::from_utf16_lossy(&units)))
                }
            }
            0x8 => {
                // The place of an object in a keyed archive, as an XML property list writes it.
                let end = offset + 2 + info as usize;
                let raw = self.bytes.get(offset + 1..end);
                let place = read_uint(raw.ok_or(BPlistError::Truncated)?).to_string();
                Ok(Plist::Dict(PlistDict::from_entries(vec![(
                    "CF$UID".to_string(),
                    Plist::Scalar(Scalar::Integer, place),
                )])))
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
                    items.push(self.object(read_uint(raw) as usize, depth + 1)?);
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
                    let key = match self.object(read_uint(key_raw) as usize, depth + 1)? {
                        Plist::String(text) => text,
                        _ => return Err(BPlistError::Unsupported(marker)),
                    };
                    let value_start = start + (count + i) * self.ref_size;
                    let value_raw = self
                        .bytes
                        .get(value_start..value_start + self.ref_size)
                        .ok_or(BPlistError::Truncated)?;
                    let value = self.object(read_uint(value_raw) as usize, depth + 1)?;
                    entries.push((key, value));
                }
                Ok(Plist::Dict(PlistDict::from_entries(entries)))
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
        if size > 8 {
            return Err(BPlistError::Unsupported(int_marker));
        }
        let start = offset + 2;
        let raw = self
            .bytes
            .get(start..start + size)
            .ok_or(BPlistError::Truncated)?;
        // Whatever is counted takes at least a byte each. A larger number is
        // wrong, and would overflow the arithmetic done with it.
        let count = read_uint(raw) as usize;
        if count > self.bytes.len() {
            return Err(BPlistError::Truncated);
        }
        Ok((count, start + size))
    }
}

/// Write a property list. As in the files of Apple, equal texts and numbers are there only once.
/// It has no dates, because nothing that Paron writes has one.
pub fn write(plist: &Plist) -> Result<Vec<u8>, BPlistError> {
    let mut writer = Writer::default();
    writer.add(plist)?;
    let ref_size = bytes_for(writer.objects.len());
    let mut file = HEADER.to_vec();
    let mut offsets = Vec::new();
    for Object { start, places } in &writer.objects {
        offsets.push(file.len());
        file.extend(start);
        for place in places {
            file.extend(last_bytes(*place, ref_size));
        }
    }
    let table = file.len();
    let offset_size = bytes_for(table);
    for offset in &offsets {
        file.extend(last_bytes(*offset, offset_size));
    }
    file.extend([0, 0, 0, 0, 0, 0, offset_size as u8, ref_size as u8]);
    for number in [offsets.len(), 0, table] {
        file.extend((number as u64).to_be_bytes());
    }
    Ok(file)
}

struct Object {
    /// The kind of the object, and its value or how many others it holds.
    start: Vec<u8>,
    /// The others that it holds.
    places: Vec<usize>,
}

#[derive(Default)]
struct Writer {
    objects: Vec<Object>,
    values: HashMap<Vec<u8>, usize>,
}

impl Writer {
    /// Returns the place of the value.
    fn add(&mut self, plist: &Plist) -> Result<usize, BPlistError> {
        let value = match plist {
            Plist::Dict(dict) => match dict.entries() {
                [(key, Plist::Scalar(Scalar::Integer, place))] if key == "CF$UID" => {
                    let place = place.parse().map_err(|_error| not_writable(place))?;
                    let size = bytes_for(place);
                    let mut value = vec![0x80 | (size - 1) as u8];
                    value.extend(last_bytes(place, size));
                    value
                }
                entries => {
                    let place = self.reserve(start(0xd0, entries.len()));
                    let mut places = Vec::new();
                    for (key, _) in entries {
                        places.push(self.value(text(key)));
                    }
                    for (_, value) in entries {
                        places.push(self.add(value)?);
                    }
                    self.objects[place].places = places;
                    return Ok(place);
                }
            },
            Plist::Array(items) => {
                let place = self.reserve(start(0xa0, items.len()));
                let places = items.iter().map(|it| self.add(it));
                let places = places.collect::<Result<_, _>>()?;
                self.objects[place].places = places;
                return Ok(place);
            }
            Plist::String(value) => text(value),
            Plist::Bool(value) => vec![0x08 | u8::from(*value)],
            Plist::Scalar(kind, value) => {
                scalar(*kind, value).ok_or_else(|| not_writable(value))?
            }
        };
        Ok(self.value(value))
    }

    fn reserve(&mut self, start: Vec<u8>) -> usize {
        let places = Vec::new();
        self.objects.push(Object { start, places });
        self.objects.len() - 1
    }

    fn value(&mut self, value: Vec<u8>) -> usize {
        if let Some(place) = self.values.get(&value) {
            return *place;
        }
        let place = self.reserve(value.clone());
        self.values.insert(value, place);
        place
    }
}

fn not_writable(value: &str) -> BPlistError {
    BPlistError::NotWritable(value.to_string())
}

/// How many bytes hold the number.
fn bytes_for(number: usize) -> usize {
    let bits = usize::BITS - number.leading_zeros();
    (bits.div_ceil(8) as usize).max(1)
}

fn last_bytes(number: usize, count: usize) -> impl Iterator<Item = u8> {
    let bytes = number.to_be_bytes();
    let first = bytes.len() - count;
    bytes.into_iter().skip(first)
}

/// The kind of an object with its length.
fn start(kind: u8, length: usize) -> Vec<u8> {
    if length < 0xf {
        return vec![kind | length as u8];
    }
    let mut start = vec![kind | 0xf];
    start.extend(integer(length as i64));
    start
}

fn integer(value: i64) -> Vec<u8> {
    // Only one of eight bytes has a sign.
    let (kind, size) = match value {
        0..=0xff => (0x10, 1),
        0x100..=0xffff => (0x11, 2),
        0x1_0000..=0xffff_ffff => (0x12, 4),
        _ => (0x13, 8),
    };
    let bytes = value.to_be_bytes();
    [&[kind], &bytes[bytes.len() - size..]].concat()
}

fn text(value: &str) -> Vec<u8> {
    if value.is_ascii() {
        return [&start(0x50, value.len()), value.as_bytes()].concat();
    }
    let units: Vec<u16> = value.encode_utf16().collect();
    let mut text = start(0x60, units.len());
    text.extend(units.iter().flat_map(|it| it.to_be_bytes()));
    text
}

fn scalar(kind: Scalar, value: &str) -> Option<Vec<u8>> {
    match kind {
        Scalar::Integer => value.parse().ok().map(integer),
        Scalar::Real => {
            let value: f64 = value.parse().ok()?;
            Some([&[0x23], &value.to_be_bytes()[..]].concat())
        }
        Scalar::Data => {
            let digits = value.strip_prefix('<')?.strip_suffix('>')?;
            let digits = digits.chars().map(|it| it.to_digit(16));
            let digits: Vec<u32> = digits.collect::<Option<_>>()?;
            let (pairs, []) = digits.as_chunks() else {
                return None;
            };
            let mut data = start(0x40, pairs.len());
            data.extend(pairs.iter().map(|[high, low]| (high * 16 + low) as u8));
            Some(data)
        }
        Scalar::Date => None,
    }
}

/// A date the way an XML property list writes it. The file holds seconds since
/// the start of 2001; `None` when that is not a date with a four-digit year.
fn date_text(seconds: f64) -> Option<String> {
    // The first second of year 1, and the last of year 9999.
    if !(-63_113_904_000.0..252_423_993_600.0).contains(&seconds) {
        return None;
    }
    let seconds = seconds.floor() as i64;
    let time = seconds.rem_euclid(86_400);
    let mut days = seconds.div_euclid(86_400);
    let mut year = 2001;
    let leap = |year: i64| year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let year_length = |year: i64| if leap(year) { 366 } else { 365 };
    while days < 0 {
        year -= 1;
        days += year_length(year);
    }
    while days >= year_length(year) {
        days -= year_length(year);
        year += 1;
    }
    let february = if leap(year) { 29 } else { 28 };
    let mut month = 1;
    for length in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30] {
        if days < length {
            break;
        }
        days -= length;
        month += 1;
    }
    Some(format!(
        "{year:04}-{month:02}-{:02}T{:02}:{:02}:{:02}Z",
        days + 1,
        time / 3600,
        time / 60 % 60,
        time % 60
    ))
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
        let path = crate::test_fixtures::fixture("SDKSample/SDKSettings.plist");
        let bytes = std::fs::read(path).expect("fixture present");
        assert!(is_binary(&bytes));
        let parsed = parse(&bytes).expect("parse");
        let Plist::Dict(dict) = parsed else {
            panic!("expected a dictionary");
        };
        assert_eq!(
            dict.get("Version").and_then(Plist::as_str_value),
            Some("99.0")
        );
        assert_eq!(
            dict.get("Build").and_then(Plist::as_str_value),
            Some("99A123")
        );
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
        let bytes = std::fs::read(crate::test_fixtures::fixture("Plists/sample-binary.plist"))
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
    fn the_places_of_a_keyed_archive_are_as_in_xml() {
        let path = crate::test_fixtures::fixture("CoreData/xcode/Journal.momd/Journal.mom");
        let archive = parse(&std::fs::read(path).unwrap()).unwrap();
        let root = match value(&archive, "$top") {
            Plist::Dict(top) => top.get("root").unwrap(),
            other => panic!("not a dictionary: {other:?}"),
        };
        assert_eq!(value(root, "CF$UID").as_str_value(), Some("1"));
    }

    #[test]
    fn what_is_written_is_read_again() {
        let number = |value: &str| Plist::Scalar(Scalar::Integer, value.to_string());
        let place = |value: &str| {
            Plist::Dict(PlistDict::from_entries(vec![(
                "CF$UID".to_string(),
                number(value),
            )]))
        };
        let numbers = ["0", "255", "256", "65536", "4294967296", "-1"];
        let mut items: Vec<Plist> = numbers.iter().map(|it| number(it)).collect();
        items.extend(["0", "255", "256", "70000"].map(place));
        items.extend(
            ["", "a", "a", "é 🍐", &"long ".repeat(300)].map(|it| Plist::String(it.into())),
        );
        items.extend([true, false].map(Plist::Bool));
        items.push(Plist::Scalar(Scalar::Real, "-1.5".to_string()));
        items.push(Plist::Scalar(Scalar::Data, "<00ff10>".to_string()));
        // So many that a place needs two bytes.
        items.extend((300..700).map(|it| number(&it.to_string())));
        let list = Plist::Dict(PlistDict::from_entries(vec![
            ("items".to_string(), Plist::Array(items)),
            ("none".to_string(), Plist::Array(Vec::new())),
        ]));
        assert_eq!(parse(&write(&list).unwrap()).unwrap(), list);
    }

    #[test]
    fn a_value_that_cannot_be_written_is_refused() {
        for (kind, value) in [
            (Scalar::Date, "2001-01-01T00:00:00Z"),
            (Scalar::Integer, "many"),
            (Scalar::Data, "<0>"),
        ] {
            let error = write(&Plist::Scalar(kind, value.to_string())).unwrap_err();
            assert!(error.to_string().contains(value), "{error}");
        }
    }

    /// A file with one integer, of these bytes.
    fn integer(marker: u8, bytes: &[u8]) -> Plist {
        let mut file = HEADER.to_vec();
        file.push(marker);
        file.extend(bytes);
        let table = file.len();
        file.push(HEADER.len() as u8);
        file.extend([0, 0, 0, 0, 0, 0, 1, 1]);
        for number in [1, 0, table as u64] {
            file.extend(number.to_be_bytes());
        }
        parse(&file).unwrap()
    }

    #[test]
    fn only_an_integer_of_eight_bytes_has_a_sign() {
        for (marker, value, expected) in [
            (0x10, &[0xf3][..], "243"),
            (0x11, &[0xff, 0xfe], "65534"),
            (0x12, &[0xff, 0xff, 0xff, 0xff], "4294967295"),
            (0x13, &[0xff; 8], "-1"),
        ] {
            assert_eq!(integer(marker, value).as_str_value(), Some(expected));
        }
    }

    #[test]
    fn a_truncated_file_is_refused() {
        let bytes =
            std::fs::read(crate::test_fixtures::fixture("Plists/sample-binary.plist")).unwrap();
        for cut in [4, 20, bytes.len() / 2] {
            assert!(
                parse(&bytes[..cut]).is_err(),
                "a file truncated to {cut} bytes was accepted"
            );
        }
    }
}
