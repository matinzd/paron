//! The few facts about a HEIC file that can be read without decoding it.
//!
//! The file is a tree of boxes: a size, a four-letter type, and a body. `meta` holds
//! the items, and `iprp` their properties: a list of them (`ipco`), and which ones
//! each item has (`ipma`).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heif {
    /// The size the pixels are stored at, before `orientation` turns them.
    pub width: u32,
    pub height: u32,
    /// Which way up to show the image, as EXIF numbers it: 1 is as stored.
    pub orientation: u32,
}

/// Whether `file` is of this family, which an AVIF image is too.
pub fn is_heif(file: &[u8]) -> bool {
    file.get(4..8) == Some(b"ftyp")
}

/// Read the size and the orientation of the main image of a HEIC `file`.
pub fn inspect(file: &[u8]) -> Result<Heif, String> {
    read(file).ok_or_else(|| "this is not a HEIC image, or it is damaged".to_string())
}

fn read(file: &[u8]) -> Option<Heif> {
    let meta = child(file, *b"meta")?.get(4..)?;
    let main = child(meta, *b"pitm")?;
    let long = *main.first()? > 0;
    let main = Numbers(main.get(4..)?).read(if long { 4 } else { 2 })?;
    let properties = child(meta, *b"iprp")?;
    let list = Boxes(child(properties, *b"ipco")?).collect::<Vec<_>>();
    // Another codec, such as the one of AVIF, has its settings in another box.
    list.iter().find(|(kind, _)| kind == b"hvcC")?;

    let mut size = None;
    // Quarter turns to the left, and the axis of a mirror image after them.
    let (mut turns, mut mirror) = (0, None);
    for index in properties_of(child(properties, *b"ipma")?, main)? {
        let (kind, body) = list.get(index.checked_sub(1)?)?;
        match kind {
            b"ispe" => {
                let mut numbers = Numbers(body.get(4..)?);
                size = Some((numbers.read(4)?, numbers.read(4)?));
            }
            // What is left of the pixels after a crop: two fractions, and then where.
            b"clap" => {
                let mut numbers = Numbers(body);
                let mut fraction = || numbers.read(4)?.checked_div(numbers.read(4)?);
                size = Some((fraction()?, fraction()?));
            }
            b"irot" => {
                let angle = usize::from(body.first()? & 3);
                // To mirror and then turn left is to turn right and then mirror.
                turns = if mirror.is_some() { 4 - angle } else { angle } % 4;
            }
            b"imir" => mirror = Some(body.first()? & 1),
            _ => {}
        }
    }
    let (width, height) = size.filter(|&(width, height)| width > 0 && height > 0)?;
    let orientation = match mirror {
        None => [1, 8, 3, 6],
        Some(0) => [4, 5, 2, 7],
        Some(_) => [2, 7, 4, 5],
    }[turns];
    Some(Heif {
        width,
        height,
        orientation,
    })
}

/// The places in the list, from 1, of the properties `item` has. 0 is none.
fn properties_of(table: &[u8], item: u32) -> Option<Vec<usize>> {
    let (long_items, long_places) = (*table.first()? > 0, table.get(3)? & 1 == 1);
    let mut numbers = Numbers(table.get(4..)?);
    for _ in 0..numbers.read(4)? {
        let id = numbers.read(if long_items { 4 } else { 2 })?;
        let count = numbers.read(1)?;
        // The highest bit says that a reader has to know the property.
        let places = (0..count)
            .map(|_| {
                Some(if long_places {
                    numbers.read(2)? & 0x7fff
                } else {
                    numbers.read(1)? & 0x7f
                })
            })
            .collect::<Option<Vec<_>>>()?;
        if id == item {
            let places = places.into_iter().filter(|&place| place > 0);
            return Some(places.map(|place| place as usize).collect());
        }
    }
    None
}

/// The body of the first box of a `kind`.
fn child(parent: &[u8], kind: [u8; 4]) -> Option<&[u8]> {
    Boxes(parent)
        .find(|(found, _)| *found == kind)
        .map(|(_, body)| body)
}

/// The boxes in a file or in the body of another box, up to the first damaged one.
struct Boxes<'a>(&'a [u8]);

impl<'a> Iterator for Boxes<'a> {
    type Item = ([u8; 4], &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        let (size, rest) = self.0.split_first_chunk()?;
        let (kind, _) = rest.split_first_chunk()?;
        let (header, size) = match u32::from_be_bytes(*size) {
            // Up to the end.
            0 => (8, self.0.len()),
            1 => {
                let size = u64::from_be_bytes(*self.0.get(8..)?.first_chunk()?);
                (16, usize::try_from(size).ok()?)
            }
            size => (8, size as usize),
        };
        let body = self.0.get(header..size)?;
        self.0 = &self.0[size..];
        Some((*kind, body))
    }
}

/// Big-endian numbers, one after another.
struct Numbers<'a>(&'a [u8]);

impl Numbers<'_> {
    fn read(&mut self, bytes: usize) -> Option<u32> {
        let (number, rest) = self.0.split_at_checked(bytes)?;
        self.0 = rest;
        Some(
            number
                .iter()
                .fold(0, |all, &byte| all << 8 | u32::from(byte)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed(kind: [u8; 4], body: &[u8]) -> Vec<u8> {
        let size = (body.len() as u32 + 8).to_be_bytes();
        [&size, &kind, body].concat()
    }

    /// A file whose main image, number 7, is 62 by 42 and has `properties` too.
    fn file(codec: [u8; 4], properties: &[([u8; 4], &[u8])]) -> Vec<u8> {
        let mut list = boxed(codec, &[]);
        list.extend(boxed(*b"ispe", &[0, 0, 0, 0, 0, 0, 0, 62, 0, 0, 0, 42]));
        // One of another image, which comes first in the table.
        list.extend(boxed(*b"ispe", &[0, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0, 9]));
        let mut table = vec![0, 0, 0, 0, 0, 0, 0, 2, 0, 1, 2, 0x81, 3, 0, 7];
        table.push(properties.len() as u8 + 2);
        table.extend([0x81, 2]);
        for (index, (kind, body)) in (4..).zip(properties) {
            list.extend(boxed(*kind, body));
            table.push(0x80 | index);
        }
        let properties = [boxed(*b"ipco", &list), boxed(*b"ipma", &table)].concat();
        let meta = [
            vec![0; 4],
            boxed(*b"pitm", &[0, 0, 0, 0, 0, 7]),
            boxed(*b"iprp", &properties),
        ]
        .concat();
        [boxed(*b"ftyp", b"heic"), boxed(*b"meta", &meta)].concat()
    }

    #[test]
    fn the_size_and_orientation_are_read() {
        let read = |properties: &[([u8; 4], &[u8])]| {
            let heif = inspect(&file(*b"hvcC", properties)).expect("reads");
            ((heif.width, heif.height), heif.orientation)
        };
        assert_eq!(read(&[]), ((62, 42), 1));
        // What ImageIO writes for each EXIF orientation: a turn, and then a mirror.
        for (orientation, turn, mirror) in [
            (1, 0, None),
            (2, 0, Some(1)),
            (3, 2, None),
            (4, 0, Some(0)),
            (5, 1, Some(0)),
            (6, 3, None),
            (7, 1, Some(1)),
            (8, 1, None),
        ] {
            let turn: ([u8; 4], &[u8]) = (*b"irot", &[turn]);
            let mirror: Option<([u8; 4], &[u8])> = match mirror {
                None => None,
                Some(0) => Some((*b"imir", &[0])),
                Some(_) => Some((*b"imir", &[1])),
            };
            let properties: Vec<_> = std::iter::once(turn).chain(mirror).collect();
            assert_eq!(read(&properties).1, orientation);
        }
        // The other way round, as `actool` reads the two.
        assert_eq!(read(&[(*b"imir", &[1]), (*b"irot", &[1])]).1, 5);
        assert_eq!(read(&[(*b"imir", &[0]), (*b"irot", &[1])]).1, 7);
        // An odd size is a crop of an even one.
        let mut crop = [0; 32];
        (crop[3], crop[7], crop[11], crop[15]) = (61, 1, 82, 2);
        assert_eq!(read(&[(*b"clap", &crop)]).0, (61, 41));
    }

    #[test]
    fn a_real_file_is_read() {
        let path = "HelloAssets/Resources/Assets.xcassets/Turned.imageset/turned.heic";
        let file = std::fs::read(crate::test_fixtures::fixture(path)).unwrap();
        assert!(is_heif(&file));
        let expected = Heif {
            width: 60,
            height: 40,
            orientation: 7,
        };
        assert_eq!(inspect(&file), Ok(expected));
    }

    #[test]
    fn another_codec_is_refused() {
        inspect(&file(*b"av1C", &[])).unwrap_err();
    }
}
