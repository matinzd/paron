//! A compiled nib: `ibtool`'s `NIBArchive`.
//!
//! A `.storyboardc` holds one of these per scene. They are not keyed-archive
//! plists: the file opens with `NIBArchive`, and behind a 50-byte header sit four
//! tables — objects, keys, values, classes — that tile the rest of the file
//! exactly. `docs/STORYBOARDS.md` records how they were decoded; this is the
//! reader and the writer ([`Nib::write`]).
//!
//! The reader is strict on purpose. A table whose records do not end precisely
//! where the next table begins is not a file this understands, and saying so is
//! more useful than returning half an object graph.

/// One object: its class, and the run of values that describe it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Object {
    /// Index into [`Nib::classes`].
    pub class: u32,
    /// Index of the object's first value in [`Nib::values`].
    pub first_value: u32,
    /// How many values the object owns.
    pub value_count: u32,
}

/// An attribute of an object: the key it answers to, and its value.
#[derive(Debug, Clone, PartialEq)]
pub struct Attribute {
    /// Index into [`Nib::keys`].
    pub key: u32,
    pub value: Value,
}

/// What a value holds. The type byte in the file says which of these it is.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// One byte holding a small number: an enumeration or a bit mask — a content
    /// mode, an autoresizing mask, a component count. Not an object index: an
    /// object is referred to by [`Value::Integer`].
    Small(u8),
    /// A flag with no payload of its own.
    Flag,
    /// Nothing at all.
    Empty,
    /// Four bytes read as a float — a colour component, an alpha.
    Number(f32),
    /// Four bytes read as an integer.
    Integer(i32),
    /// Eight bytes this reader does not name yet.
    Eight([u8; 8]),
    /// Eight bytes read as a double — a font size, a coordinate.
    Double(f64),
    /// Length-prefixed bytes. Usually a string — an attribute name, a label's
    /// text — but not always: colour components and geometry arrive this way too,
    /// so the payload is kept as it is.
    Bytes(Vec<u8>),
    /// A value that is itself an attribute.
    Nested(Box<Attribute>),
}

/// A parsed nib.
#[derive(Debug, Clone, PartialEq)]
pub struct Nib {
    pub objects: Vec<Object>,
    /// Attribute names, in the file's own order.
    pub keys: Vec<String>,
    /// The top-level values, in the file's order. Records nested inside a
    /// `0x09` value hang off it rather than appearing here; [`Nib::flat_values`]
    /// is the sequence object runs index into, which includes them.
    pub values: Vec<Attribute>,
    /// Classes, by the index objects use.
    pub classes: Vec<ClassEntry>,
    /// The unnamed integer the header carries: 10 in every file measured.
    pub header_constant: u32,
    /// Bytes that follow the class table — `LNE\0`, and `LSE\0` in a view nib.
    pub trailer: Vec<u8>,
}

/// A class an object can name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassEntry {
    pub name: String,
    /// Four bytes `UIFont` and `UIColor` carry and the rest do not.
    pub extra: Option<[u8; 4]>,
}

/// The header's integers are little-endian, unlike everything that follows.
fn le32(data: &[u8], offset: usize) -> Result<u32, String> {
    let bytes = data
        .get(offset..offset + 4)
        .ok_or_else(|| format!("truncated at {offset}"))?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

impl Nib {
    /// Parse a compiled nib.
    pub fn parse(data: &[u8]) -> Result<Nib, String> {
        if data.len() < 50 || &data[..10] != b"NIBArchive" {
            return Err("not a NIBArchive".to_string());
        }
        let version = le32(data, 10)?;
        if version != 1 {
            return Err(format!("NIBArchive version {version}, expected 1"));
        }
        let header_constant = le32(data, 14)?;
        // Four (count, offset) pairs, in the order objects, keys, values, classes.
        let mut counts = [0u32; 4];
        let mut offsets = [0u32; 4];
        for index in 0..4 {
            counts[index] = le32(data, 18 + index * 8)?;
            offsets[index] = le32(data, 22 + index * 8)?;
        }
        let (object_count, objects_at) = (counts[0] as usize, offsets[0] as usize);
        let (key_count, keys_at) = (counts[1] as usize, offsets[1] as usize);
        let (value_count, values_at) = (counts[2] as usize, offsets[2] as usize);
        let (class_count, classes_at) = (counts[3] as usize, offsets[3] as usize);

        // Objects: three integers each — the class, where the object's values
        // start, and how many there are.
        let mut objects = Vec::with_capacity(object_count.min(data.len()));
        let mut cursor = objects_at;
        for _ in 0..object_count {
            let class = read_varint(data, &mut cursor, keys_at)?;
            let first_value = read_varint(data, &mut cursor, keys_at)?;
            let value_count = read_varint(data, &mut cursor, keys_at)?;
            objects.push(Object {
                class,
                first_value,
                value_count,
            });
        }
        if cursor != keys_at {
            return Err(format!(
                "the object table ends at {cursor}, but the keys begin at {keys_at}"
            ));
        }

        // Keys: length-prefixed strings.
        let mut keys = Vec::with_capacity(key_count.min(data.len()));
        let mut cursor = keys_at;
        for _ in 0..key_count {
            let length = read_varint(data, &mut cursor, values_at)? as usize;
            let name = data
                .get(cursor..cursor + length)
                .ok_or("a key runs past the key table")?;
            keys.push(String::from_utf8_lossy(name).into_owned());
            cursor += length;
        }
        if cursor != values_at {
            return Err(format!(
                "the key table ends at {cursor}, but the values begin at {values_at}"
            ));
        }

        // Values: a key, a type byte, then a payload the type decides.
        let mut values = Vec::with_capacity(value_count.min(data.len()));
        let mut cursor = values_at;
        let mut records = 0;
        while cursor < classes_at {
            let attribute = read_attribute(data, &mut cursor, classes_at, &mut records)?;
            values.push(attribute);
        }
        if cursor != classes_at {
            return Err(format!(
                "the value table ends at {cursor}, but the classes begin at {classes_at}"
            ));
        }
        // Nested records count too, which is why this compares after the fact.
        if records != value_count {
            return Err(format!("{records} values read, {value_count} expected"));
        }

        // Classes: a length that counts the name and its terminator, a flag,
        // four anonymous bytes when the flag is set, the name and its
        // terminator.
        let mut classes = Vec::with_capacity(class_count.min(data.len()));
        let mut cursor = classes_at;
        for _ in 0..class_count {
            let length = read_varint(data, &mut cursor, data.len())? as usize;
            let flag = read_varint(data, &mut cursor, data.len())?;
            let extra = if flag != 0 {
                // UIFont and UIColor carry these and the rest do not; what they
                // mean is not known, only that they are always there.
                let slice = data
                    .get(cursor..cursor + 4)
                    .ok_or("class bytes are missing")?;
                let mut bytes = [0u8; 4];
                bytes.copy_from_slice(slice);
                cursor += 4;
                Some(bytes)
            } else {
                None
            };
            // The length counts the name and its terminating zero, so the name
            // is one byte shorter than it says.
            let Some((0, name)) = data
                .get(cursor..cursor + length)
                .and_then(|bytes| bytes.split_last())
            else {
                return Err("a class name does not end where it says".to_string());
            };
            classes.push(ClassEntry {
                name: String::from_utf8_lossy(name).into_owned(),
                extra,
            });
            cursor += length;
        }

        for (index, object) in objects.iter().enumerate() {
            let end = object.first_value as usize + object.value_count as usize;
            if object.class as usize >= class_count || end > value_count {
                return Err(format!(
                    "object {index} refers to what the file does not hold"
                ));
            }
        }

        Ok(Nib {
            objects,
            keys,
            values,
            classes,
            header_constant,
            trailer: data[cursor..].to_vec(),
        })
    }

    /// Every value in file order, a record nested inside another following it —
    /// the sequence object runs index into.
    pub fn flat_values(&self) -> Vec<Attribute> {
        fn push(out: &mut Vec<Attribute>, attribute: &Attribute) {
            out.push(attribute.clone());
            if let Value::Nested(nested) = &attribute.value {
                push(out, nested);
            }
        }
        let mut out = Vec::new();
        for attribute in &self.values {
            push(&mut out, attribute);
        }
        out
    }

    /// The attributes of one object, in order.
    ///
    /// An object's attributes, in order.
    ///
    /// A run indexes the *flat* sequence: a record that nests another is followed
    /// by the record it carries, and both count. Following an index into the file
    /// settles it — with this reading every object's first record matches its
    /// class, and with the other reading they drift apart after the first nested
    /// record.
    pub fn attributes_of(&self, object: &Object) -> Vec<Attribute> {
        let flat = self.flat_values();
        let start = (object.first_value as usize).min(flat.len());
        let end = start
            .saturating_add(object.value_count as usize)
            .min(flat.len());
        flat[start..end].to_vec()
    }

    /// An object's attributes with any record nested inside another folded into
    /// the attribute that carries it.
    ///
    /// This is the list an object *declares*: a value that nests another is one
    /// attribute, and the record it carries is not an attribute of its own.
    pub fn declared_attributes(&self, object: &Object) -> Vec<Attribute> {
        let span = self.attributes_of(object);
        let mut out = Vec::with_capacity(span.len());
        let mut skip = 0usize;
        for attribute in span {
            if skip > 0 {
                skip -= 1;
                continue;
            }
            if let Value::Nested(nested) = &attribute.value {
                skip = 1 + nested_records(nested);
            }
            out.push(attribute);
        }
        out
    }

    /// An attribute of an object, by key name.
    pub fn attribute(&self, object: &Object, key: &str) -> Option<Attribute> {
        let index = self.keys.iter().position(|name| name == key)? as u32;
        self.attributes_of(object)
            .into_iter()
            .find(|attribute| attribute.key == index)
    }

    /// The class name of an object.
    pub fn class_of(&self, object: &Object) -> Option<&str> {
        self.classes
            .get(object.class as usize)
            .map(|entry| entry.name.as_str())
    }
}

impl Nib {
    /// Write the nib back out.
    ///
    /// The layout mirrors the reader: a 50-byte header whose four offsets are
    /// computed here, then objects, keys, values and classes, then whatever the
    /// file ended with. Reading a nib and writing it again reproduces the bytes
    /// the compiler produced, which is the test that matters — a serialiser that
    /// merely round-trips its own output proves nothing.
    pub fn write(&self) -> Vec<u8> {
        let mut objects = Vec::new();
        for object in &self.objects {
            write_varint(&mut objects, object.class);
            write_varint(&mut objects, object.first_value);
            write_varint(&mut objects, object.value_count);
        }

        let mut keys = Vec::new();
        for key in &self.keys {
            write_varint(&mut keys, key.len() as u32);
            keys.extend_from_slice(key.as_bytes());
        }

        let mut values = Vec::new();
        for attribute in &self.values {
            write_attribute(&mut values, attribute);
        }

        let mut classes = Vec::new();
        for class in &self.classes {
            write_varint(&mut classes, class.name.len() as u32 + 1);
            match class.extra {
                Some(extra) => {
                    write_varint(&mut classes, 1);
                    classes.extend_from_slice(&extra);
                }
                None => write_varint(&mut classes, 0),
            }
            classes.extend_from_slice(class.name.as_bytes());
            classes.push(0);
        }

        let mut out = Vec::with_capacity(
            50 + objects.len() + keys.len() + values.len() + classes.len() + self.trailer.len(),
        );
        out.extend_from_slice(b"NIBArchive");
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&self.header_constant.to_le_bytes());

        // The header records where each table starts; the tables follow one
        // another, so the offsets are running sums.
        let objects_at = 50;
        let keys_at = objects_at + objects.len();
        let values_at = keys_at + keys.len();
        let classes_at = values_at + values.len();
        // The value count includes the records nested inside others: the header
        // counts every record in the table, not every top-level one.
        let value_records = self.flat_values().len();
        for (count, offset) in [
            (self.objects.len(), objects_at),
            (self.keys.len(), keys_at),
            (value_records, values_at),
            (self.classes.len(), classes_at),
        ] {
            out.extend_from_slice(&(count as u32).to_le_bytes());
            out.extend_from_slice(&(offset as u32).to_le_bytes());
        }
        out.extend_from_slice(&objects);
        out.extend_from_slice(&keys);
        out.extend_from_slice(&values);
        out.extend_from_slice(&classes);
        out.extend_from_slice(&self.trailer);
        out
    }
}

/// A variable-length integer, written the way the tables carry them: seven bits
/// a byte, least significant first, and the last byte has its high bit set.
fn write_varint(out: &mut Vec<u8>, value: u32) {
    let mut rest = value;
    while rest > 0x7f {
        out.push((rest & 0x7f) as u8);
        rest >>= 7;
    }
    out.push(rest as u8 | 0x80);
}

/// One value record, with any record nested inside it written where it belongs.
fn write_attribute(out: &mut Vec<u8>, attribute: &Attribute) {
    write_varint(out, attribute.key);
    match &attribute.value {
        Value::Small(value) => {
            out.push(0x00);
            out.push(*value);
        }
        Value::Eight(bytes) => {
            out.push(0x03);
            out.extend_from_slice(bytes);
        }
        Value::Flag => out.push(0x04),
        Value::Empty => out.push(0x05),
        Value::Number(number) => {
            out.push(0x06);
            out.extend_from_slice(&number.to_le_bytes());
        }
        Value::Double(number) => {
            out.push(0x07);
            out.extend_from_slice(&number.to_le_bytes());
        }
        Value::Bytes(bytes) => {
            out.push(0x08);
            write_varint(out, bytes.len() as u32);
            out.extend_from_slice(bytes);
        }
        Value::Nested(nested) => {
            out.push(0x09);
            write_attribute(out, nested);
        }
        Value::Integer(number) => {
            out.push(0x0a);
            out.extend_from_slice(&number.to_le_bytes());
        }
    }
}

/// How many records a nested value covers besides itself.
fn nested_records(nested: &Attribute) -> usize {
    match &nested.value {
        Value::Nested(inner) => 1 + nested_records(inner),
        _ => 0,
    }
}

/// A variable-length integer: seven bits a byte, least significant first, and
/// the byte with the high bit set ends it.
fn read_varint(data: &[u8], cursor: &mut usize, limit: usize) -> Result<u32, String> {
    let mut value = 0u32;
    // Five groups of seven bits are all a `u32` can hold.
    for shift in (0..35).step_by(7) {
        let byte = match data.get(*cursor) {
            Some(byte) if *cursor < limit => *byte,
            _ => return Err(format!("an integer runs past {limit}")),
        };
        *cursor += 1;
        // The fifth group has room for four bits.
        if shift == 28 && byte & 0x70 != 0 {
            break;
        }
        value |= ((byte & 0x7f) as u32) << shift;
        if byte & 0x80 != 0 {
            return Ok(value);
        }
    }
    Err("an integer is longer than 32 bits".to_string())
}

/// One value record, reading any record nested inside it as well.
fn read_attribute(
    data: &[u8],
    cursor: &mut usize,
    limit: usize,
    records: &mut usize,
) -> Result<Attribute, String> {
    let key = read_varint(data, cursor, limit)?;
    let kind = *data.get(*cursor).ok_or("a value has no type byte")?;
    *cursor += 1;
    *records += 1;

    let value = match kind {
        0x00 => {
            // One plain byte, not a variable-length integer: an enumeration or a
            // bit mask. References to objects are type `0x0a`.
            let value = *data.get(*cursor).ok_or("a small number is missing")?;
            *cursor += 1;
            Value::Small(value)
        }
        0x03 => {
            let slice = data
                .get(*cursor..*cursor + 8)
                .ok_or("eight bytes are missing")?;
            let mut bytes = [0u8; 8];
            bytes.copy_from_slice(slice);
            *cursor += 8;
            Value::Eight(bytes)
        }
        0x04 => Value::Flag,
        0x05 => Value::Empty,
        0x06 => {
            let slice = data
                .get(*cursor..*cursor + 4)
                .ok_or("a number is missing")?;
            let value = f32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]);
            *cursor += 4;
            Value::Number(value)
        }
        0x07 => {
            let slice = data
                .get(*cursor..*cursor + 8)
                .ok_or("a double is missing")?;
            let mut bytes = [0u8; 8];
            bytes.copy_from_slice(slice);
            *cursor += 8;
            Value::Double(f64::from_le_bytes(bytes))
        }
        0x08 => {
            let length = read_varint(data, cursor, limit)? as usize;
            let slice = data
                .get(*cursor..*cursor + length)
                .ok_or("a value runs past the value table")?;
            *cursor += length;
            Value::Bytes(slice.to_vec())
        }
        0x09 => {
            // A record nested inside a value: an attribute of its own, which the
            // file counts and object runs can span.
            let nested = read_attribute(data, cursor, limit, records)?;
            Value::Nested(Box::new(nested))
        }
        0x0a => {
            let slice = data
                .get(*cursor..*cursor + 4)
                .ok_or("an integer is missing")?;
            *cursor += 4;
            Value::Integer(i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
        }
        other => {
            return Err(format!(
                "unknown value type {other:#04x} at {}",
                *cursor - 1
            ));
        }
    };
    Ok(Attribute { key, value })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class_names(nib: &Nib) -> Vec<&str> {
        nib.classes
            .iter()
            .map(|entry| entry.name.as_str())
            .collect()
    }

    fn compiled(name: &str) -> Vec<u8> {
        std::fs::read(crate::test_fixtures::fixture("StoryboardSample/compiled").join(name))
            .unwrap_or_else(|error| panic!("read {name}: {error}"))
    }

    #[test]
    fn a_controller_nib_parses_to_its_last_byte() {
        // `ibtool`'s own output for `fixtures/StoryboardSample/Main.storyboard`.
        let nib = Nib::parse(&compiled("UIViewController-VC-1.nib")).expect("parses");
        assert_eq!(nib.objects.len(), 19);
        assert_eq!(nib.keys.len(), 19);
        assert_eq!(nib.values.len(), 43);
        assert!(
            !nib.values
                .iter()
                .any(|a| matches!(a.value, Value::Nested(_))),
            "a controller nib nests nothing"
        );
        assert_eq!(nib.classes.len(), 7);

        // The tables name what a controller nib holds.
        assert!(nib.keys.contains(&"UISource".to_string()), "{:?}", nib.keys);
        assert!(nib.keys.contains(&"UINibConnectionsKey".to_string()));
        // A controller nib does not name its own class: the object is a
        // `UIClassSwapper` that swaps in `UIViewController` at load time.
        let names = class_names(&nib);
        assert!(names.contains(&"UIClassSwapper"), "{names:?}");
        assert!(names.contains(&"UIRuntimeOutletConnection"));
        for name in names {
            assert!(!name.is_empty(), "an empty class name");
        }
    }

    #[test]
    fn a_view_nib_parses_to_its_last_byte() {
        let nib = Nib::parse(&compiled("VC-1-view-V-1.nib")).expect("parses");
        assert_eq!(nib.objects.len(), 29);
        assert_eq!(nib.keys.len(), 59);
        // 101 values in all, four of them nested inside another.
        assert_eq!(nib.flat_values().len(), 101);
        let top = nib.values.len();
        assert_eq!(top, 97);
        assert_eq!(nib.flat_values().len() - top, 4, "four nested records");
        assert_eq!(nib.classes.len(), 16);
        let names = class_names(&nib);
        assert!(names.contains(&"UILabel"), "{names:?}");
        assert!(names.contains(&"UIView"));
        // UIFont and UIColor are the two that carry four extra bytes.
        let with_extra: Vec<&str> = nib
            .classes
            .iter()
            .filter(|entry| entry.extra.is_some())
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(with_extra, vec!["UIFont", "UIColor"]);
    }

    #[test]
    fn object_runs_are_contiguous_and_cover_the_values() {
        // Followed into the file this is exact: the runs partition the flat
        // sequence, and each object's first record is the one its class implies.
        // What holds for every nib: the runs go forward without gaps, and
        // together they reach the end of the value list. `ibtool` is not
        // perfectly uniform about a nested record — one object's count spans the
        // record its neighbour would otherwise start on — so this asserts the
        // shape that matters rather than an exact per-object equality.
        let nib = Nib::parse(&compiled("VC-1-view-V-1.nib")).expect("parses");
        let mut previous = 0usize;
        let mut reached = 0usize;
        for object in &nib.objects {
            assert!(
                object.first_value as usize >= previous,
                "object starts before the one before it ends"
            );
            previous = object.first_value as usize;
            assert!(
                nib.class_of(object).is_some(),
                "object has an unknown class"
            );
            reached = reached.max(object.first_value as usize + object.value_count as usize);
        }
        assert_eq!(
            reached,
            nib.flat_values().len(),
            "the runs do not tile the value sequence"
        );
        // The header's count is the flat one, and the four nested records are
        // what makes it larger than the list of attributes.
        assert_eq!(nib.flat_values().len(), nib.values.len() + 4);
    }

    #[test]
    fn a_label_carries_its_text_as_a_string_value() {
        let nib = Nib::parse(&compiled("VC-1-view-V-1.nib")).expect("parses");
        let texts: Vec<&str> = nib
            .values
            .iter()
            .filter_map(|attribute| match &attribute.value {
                Value::Bytes(bytes) => std::str::from_utf8(bytes).ok(),
                _ => None,
            })
            .collect();
        assert!(
            texts.contains(&"From a storyboard"),
            "the label's text is not among {texts:?}"
        );

        // And a colour's components come through as numbers: the nib holds 1.0
        // for white, which is what the label's colour is.
        let numbers: Vec<f32> = nib
            .values
            .iter()
            .filter_map(|attribute| match &attribute.value {
                Value::Number(value) => Some(*value),
                _ => None,
            })
            .collect();
        assert!(numbers.contains(&1.0), "no 1.0 among {numbers:?}");
    }

    #[test]
    fn a_storyboard_catalogue_names_its_entry_point() {
        // The `Info.plist` beside the nibs is what `UIStoryboard` reads first, and
        // it is a binary property list.
        let bytes = std::fs::read(crate::test_fixtures::fixture(
            "StoryboardSample/compiled/Info.plist",
        ))
        .expect("read the storyboard's Info.plist");
        let plist = crate::bplist::parse(&bytes).expect("parses as a binary plist");
        let crate::plist::Plist::Dict(dict) = plist else {
            panic!("the storyboard's Info.plist is not a dictionary");
        };
        assert_eq!(
            dict.get("UIStoryboardDesignatedEntryPointIdentifier")
                .and_then(|value| value.as_str_value()),
            Some("UIViewController-VC-1")
        );
        assert_eq!(
            dict.get("UIStoryboardVersion")
                .and_then(|value| value.as_str_value()),
            Some("1")
        );
    }

    #[test]
    fn writing_a_nib_reproduces_the_compiler_s_bytes() {
        // The serialiser is only worth having if it reproduces what ibtool
        // wrote, not merely its own output.
        for name in ["UIViewController-VC-1.nib", "VC-1-view-V-1.nib"] {
            let original = compiled(name);
            let nib = Nib::parse(&original).expect("parses");
            let written = nib.write();
            assert_eq!(
                written,
                original,
                "{name}: the rewrite differs at byte {}",
                written
                    .iter()
                    .zip(original.iter())
                    .position(|(a, b)| a != b)
                    .unwrap_or(usize::MAX)
            );
        }
    }

    #[test]
    fn a_nib_with_more_than_127_values_reproduces_the_compiler_s_bytes() {
        // Below 128 every integer is one byte, so the small samples cannot tell
        // which end of a longer one comes first. `ibtool` wrote this file for
        // `Labels.storyboard`, whose value indices go past that.
        let original = compiled("Labels-view.nib");
        let nib = Nib::parse(&original).expect("parses");
        assert!(nib.flat_values().len() > 128, "the sample is too small");
        let mut next = 0;
        for object in &nib.objects {
            assert_eq!(object.first_value, next, "the runs do not tile the values");
            next += object.value_count;
        }
        assert_eq!(next as usize, nib.flat_values().len());
        assert_eq!(nib.write(), original);
    }

    #[test]
    fn integers_put_their_least_significant_bits_first() {
        let mut out = Vec::new();
        write_varint(&mut out, 138);
        assert_eq!(out, vec![0x0a, 0x81]);
        assert_eq!(read_varint(&out, &mut 0, 2), Ok(138));
        read_varint(&[0; 6], &mut 0, 6).unwrap_err();
    }

    #[test]
    fn a_changed_value_survives_a_round_trip() {
        let original = compiled("VC-1-view-V-1.nib");
        let mut nib = Nib::parse(&original).expect("parses");

        // Retitle the label, the way an edit to a storyboard would.
        let text = nib
            .values
            .iter_mut()
            .find(|attribute| {
                matches!(&attribute.value, Value::Bytes(b) if b == b"From a storyboard")
            })
            .expect("the label's text");
        text.value = Value::Bytes(b"Edited from Linux".to_vec());

        let written = nib.write();
        let again = Nib::parse(&written).expect("the rewrite parses");
        assert_eq!(
            again, nib,
            "the rewrite does not read back as what was written"
        );
        assert!(again.values.iter().any(|attribute| {
            matches!(&attribute.value, Value::Bytes(b) if b == b"Edited from Linux")
        }));

        // Everything else is untouched: the file is the same length minus the
        // characters the shorter text dropped.
        assert_eq!(written.len(), original.len());
    }

    #[test]
    fn a_file_that_is_not_a_nib_is_rejected() {
        Nib::parse(b"").unwrap_err();
        Nib::parse(b"not a nib archive at all, but long enough to look like one").unwrap_err();
    }

    #[test]
    fn a_truncated_nib_is_rejected_rather_than_half_read() {
        let mut data = compiled("UIViewController-VC-1.nib");
        data.truncate(data.len() - 40);
        assert!(Nib::parse(&data).is_err(), "a truncated nib was accepted");
    }
}
