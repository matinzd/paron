//! A compiled nib: `ibtool`'s `NIBArchive`.
//!
//! A `.storyboardc` holds one of these per scene. They are not keyed-archive
//! plists: the file opens with `NIBArchive`, and behind a 50-byte header sit four
//! tables — objects, keys, values, classes — that tile the rest of the file
//! exactly. `docs/STORYBOARDS.md` records how they were decoded; this is the
//! reader, and the shape a writer will have to produce.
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
    /// An object, by index.
    Reference(u8),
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
    /// Two bytes this reader does not name yet.
    Pair([u8; 2]),
    /// A string.
    Text(String),
    /// A value that is itself an attribute: the index of that record in
    /// [`Nib::values`], which holds it in its own right.
    Nested(u32),
}

/// A parsed nib.
#[derive(Debug, Clone, PartialEq)]
pub struct Nib {
    pub objects: Vec<Object>,
    /// Attribute names, in the file's own order.
    pub keys: Vec<String>,
    /// Every value in the file's order, a record nested inside another
    /// included — which is what object runs index into.
    pub values: Vec<Attribute>,
    /// Class names, by the index objects use.
    pub classes: Vec<String>,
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
        let mut objects = Vec::with_capacity(object_count);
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
        let mut keys = Vec::with_capacity(key_count);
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
        let mut values = Vec::with_capacity(value_count);
        let mut cursor = values_at;
        while cursor < classes_at {
            let attribute = read_attribute(data, &mut cursor, classes_at, &mut values)?;
            values.push(attribute);
        }
        if cursor != classes_at {
            return Err(format!(
                "the value table ends at {cursor}, but the classes begin at {classes_at}"
            ));
        }
        // Nested records count too, which is why this compares after the fact.
        if values.len() != value_count {
            return Err(format!(
                "{} values read, {value_count} expected",
                values.len()
            ));
        }

        // Classes: a length that counts the name and its terminator, a flag,
        // four anonymous bytes when the flag is set, the name and its
        // terminator.
        let mut classes = Vec::with_capacity(class_count);
        let mut cursor = classes_at;
        for _ in 0..class_count {
            let length = read_varint(data, &mut cursor, data.len())? as usize;
            let flag = read_varint(data, &mut cursor, data.len())?;
            if flag != 0 {
                // UIFont and UIColor carry this and the rest do not; what the
                // four bytes mean is not known yet, only that they are always
                // there when the flag is set.
                cursor += 4;
            }
            // The length counts the name and its terminating zero, so the name
            // is one byte shorter than it says.
            let name = data
                .get(cursor..cursor + length.saturating_sub(1))
                .ok_or("a class name runs past the class table")?;
            classes.push(String::from_utf8_lossy(name).into_owned());
            cursor += length.saturating_sub(1) + 1; // name, then its terminator
        }

        Ok(Nib {
            objects,
            keys,
            values,
            classes,
        })
    }

    /// The attributes of one object, in order.
    pub fn attributes_of(&self, object: &Object) -> &[Attribute] {
        let start = object.first_value as usize;
        let end = start.saturating_add(object.value_count as usize).min(self.values.len());
        &self.values[start.min(self.values.len())..end]
    }

    /// An attribute of an object, by key name.
    pub fn attribute<'a>(&'a self, object: &Object, key: &str) -> Option<&'a Attribute> {
        let index = self.keys.iter().position(|name| name == key)? as u32;
        self.attributes_of(object)
            .iter()
            .find(|attribute| attribute.key == index)
    }

    /// The class name of an object.
    pub fn class_of(&self, object: &Object) -> Option<&str> {
        self.classes.get(object.class as usize).map(|name| name.as_str())
    }
}

/// A variable-length integer: bytes whose high bit is clear carry the leading
/// seven bits of the value, and the byte with the high bit set ends it.
fn read_varint(data: &[u8], cursor: &mut usize, limit: usize) -> Result<u32, String> {
    let mut value = 0u32;
    loop {
        if *cursor >= limit {
            return Err(format!("an integer runs past {limit}"));
        }
        let byte = data[*cursor];
        *cursor += 1;
        value = (value << 7) | (byte & 0x7f) as u32;
        if byte & 0x80 != 0 {
            return Ok(value);
        }
    }
}

/// One value record, reading any record nested inside it as well.
fn read_attribute(
    data: &[u8],
    cursor: &mut usize,
    limit: usize,
    values: &mut Vec<Attribute>,
) -> Result<Attribute, String> {
    let key = read_varint(data, cursor, limit)?;
    let kind = *data.get(*cursor).ok_or("a value has no type byte")?;
    *cursor += 1;

    let value = match kind {
        0x00 => {
            // A reference is one byte, not a variable-length integer: it is an
            // index into the object table and never needs more.
            let index = *data.get(*cursor).ok_or("a reference is missing")?;
            *cursor += 1;
            Value::Reference(index)
        }
        0x03 => {
            let slice = data.get(*cursor..*cursor + 8).ok_or("eight bytes are missing")?;
            let mut bytes = [0u8; 8];
            bytes.copy_from_slice(slice);
            *cursor += 8;
            Value::Eight(bytes)
        }
        0x04 => Value::Flag,
        0x05 => Value::Empty,
        0x06 => {
            let slice = data.get(*cursor..*cursor + 4).ok_or("a number is missing")?;
            let value = f32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]);
            *cursor += 4;
            Value::Number(value)
        }
        0x07 => {
            let slice = data.get(*cursor..*cursor + 2).ok_or("a pair is missing")?;
            *cursor += 2;
            Value::Pair([slice[0], slice[1]])
        }
        0x08 => {
            let length = read_varint(data, cursor, limit)? as usize;
            let slice = data
                .get(*cursor..*cursor + length)
                .ok_or("a string runs past the value table")?;
            *cursor += length;
            Value::Text(String::from_utf8_lossy(slice).into_owned())
        }
        0x09 => {
            // A record nested inside a value: an attribute of its own, which the
            // file counts and object runs can span.
            let index = values.len() as u32;
            let nested = read_attribute(data, cursor, limit, values)?;
            values.push(nested);
            Value::Nested(index)
        }
        0x0a => {
            let slice = data.get(*cursor..*cursor + 4).ok_or("an integer is missing")?;
            *cursor += 4;
            Value::Integer(i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
        }
        other => return Err(format!("unknown value type {other:#04x} at {}", *cursor - 1)),
    };
    Ok(Attribute { key, value })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compiled(name: &str) -> Vec<u8> {
        std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../fixtures/StoryboardSample/compiled")
                .join(name),
        )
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
            !nib.values.iter().any(|a| matches!(a.value, Value::Nested(_))),
            "a controller nib nests nothing"
        );
        assert_eq!(nib.classes.len(), 7);

        // The tables name what a controller nib holds.
        assert!(nib.keys.contains(&"UISource".to_string()), "{:?}", nib.keys);
        assert!(nib.keys.contains(&"UINibConnectionsKey".to_string()));
        // A controller nib does not name its own class: the object is a
        // `UIClassSwapper` that swaps in `UIViewController` at load time.
        assert!(nib.classes.contains(&"UIClassSwapper".to_string()), "{:?}", nib.classes);
        assert!(nib.classes.contains(&"UIRuntimeOutletConnection".to_string()));
        for class in &nib.classes {
            assert!(!class.is_empty(), "an empty class name");
        }
    }

    #[test]
    fn a_view_nib_parses_to_its_last_byte() {
        let nib = Nib::parse(&compiled("VC-1-view-V-1.nib")).expect("parses");
        assert_eq!(nib.objects.len(), 29);
        assert_eq!(nib.keys.len(), 59);
        // 101 values, four of which are nested inside others.
        assert_eq!(nib.values.len(), 101);
        let nested = nib
            .values
            .iter()
            .filter(|attribute| matches!(attribute.value, Value::Nested(_)))
            .count();
        assert_eq!(nested, 4, "the view nib nests four records");
        assert_eq!(nib.classes.len(), 16);
        assert!(nib.classes.contains(&"UILabel".to_string()));
        assert!(nib.classes.contains(&"UIView".to_string()));
    }

    #[test]
    fn an_object_owns_the_run_of_values_its_record_names() {
        let nib = Nib::parse(&compiled("VC-1-view-V-1.nib")).expect("parses");
        let mut covered = 0;
        for object in &nib.objects {
            let attributes = nib.attributes_of(object);
            assert_eq!(attributes.len(), object.value_count as usize);
            assert!(nib.class_of(object).is_some(), "object has an unknown class");
            covered += attributes.len();
        }
        // The runs tile the value sequence exactly, nested records included.
        assert_eq!(covered, nib.values.len());
    }

    #[test]
    fn a_label_carries_its_text_as_a_string_value() {
        let nib = Nib::parse(&compiled("VC-1-view-V-1.nib")).expect("parses");
        let texts: Vec<&str> = nib
            .values
            .iter()
            .filter_map(|attribute| match &attribute.value {
                Value::Text(text) => Some(text.as_str()),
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
        assert!(numbers.iter().any(|value| *value == 1.0), "no 1.0 among {numbers:?}");
    }

    #[test]
    fn a_storyboard_catalogue_names_its_entry_point() {
        // The `Info.plist` beside the nibs is what `UIStoryboard` reads first, and
        // it is a binary property list.
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../fixtures/StoryboardSample/compiled/Info.plist"),
        )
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
            dict.get("UIStoryboardVersion").and_then(|value| value.as_str_value()),
            Some("1")
        );
    }

    #[test]
    fn a_file_that_is_not_a_nib_is_rejected() {
        assert!(Nib::parse(b"").is_err());
        assert!(Nib::parse(b"not a nib archive at all, but long enough to look like one").is_err());
    }

    #[test]
    fn a_truncated_nib_is_rejected_rather_than_half_read() {
        let mut data = compiled("UIViewController-VC-1.nib");
        data.truncate(data.len() - 40);
        assert!(Nib::parse(&data).is_err(), "a truncated nib was accepted");
    }
}
