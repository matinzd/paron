//! The few facts about a JPEG file that can be read without decoding it.

/// The bytes every JPEG file starts with.
pub const SIGNATURE: &[u8] = b"\xff\xd8\xff";

use crate::formats::png;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Jpeg {
    /// The size the pixels are stored at, before `orientation` turns them.
    pub width: u32,
    pub height: u32,
    /// 1 for grey, 3 for colour, 4 for print.
    pub components: u8,
    /// Which way up to show the image, as EXIF numbers it: 1 is as stored.
    pub orientation: u32,
    /// Whether the colours are sRGB, which is also what an image without a profile has.
    pub srgb: bool,
    /// Whether each part of the file makes the whole image sharper.
    pub is_progressive: bool,
}

/// Read the size and the orientation of a JPEG `file`.
pub fn inspect(file: &[u8]) -> Result<Jpeg, String> {
    let mut rest = file
        .strip_prefix(b"\xff\xd8")
        .ok_or("this is not a JPEG file")?;
    let mut orientation = 1;
    let mut srgb = true;
    loop {
        // Any number of 0xff may come before a marker.
        let [0xff, tail @ ..] = rest else {
            return Err("the file has no image size".to_string());
        };
        let &[marker, ref tail @ ..] = tail else {
            return Err("the file is cut short".to_string());
        };
        if marker == 0xff {
            rest = &rest[1..];
            continue;
        }
        let length = tail
            .first_chunk()
            .map_or(0, |bytes| usize::from(u16::from_be_bytes(*bytes)));
        let body = tail.get(2..length).ok_or("the file is cut short")?;
        match marker {
            0xe1 => orientation = exif_orientation(body).unwrap_or(orientation),
            // The first part of a profile has its name. The number of the part follows the marker.
            0xe2 if body.starts_with(b"ICC_PROFILE\0\x01") => srgb = png::names_srgb(body),
            // A frame header, in any of the ways to code one. The three numbers
            // left out are tables.
            0xc0..=0xcf if !matches!(marker, 0xc4 | 0xc8 | 0xcc) => {
                let &[_, h0, h1, w0, w1, components, ..] = body else {
                    return Err("the file is cut short".to_string());
                };
                let (width, height) = (u16::from_be_bytes([w0, w1]), u16::from_be_bytes([h0, h1]));
                if width == 0 || height == 0 {
                    return Err("the file has no image size".to_string());
                }
                return Ok(Jpeg {
                    width: width.into(),
                    height: height.into(),
                    components,
                    orientation,
                    srgb,
                    is_progressive: matches!(marker, 0xc2 | 0xc6 | 0xca | 0xce),
                });
            }
            _ => {}
        }
        rest = &tail[length..];
    }
}

/// The orientation in an `Exif` segment, which holds a small TIFF file.
fn exif_orientation(segment: &[u8]) -> Option<u32> {
    let tiff = segment.strip_prefix(b"Exif\0\0")?;
    let little = tiff.starts_with(b"II");
    let short = |at: usize| {
        let bytes = *tiff.get(at..)?.first_chunk()?;
        Some(if little {
            u16::from_le_bytes(bytes)
        } else {
            u16::from_be_bytes(bytes)
        })
    };
    let bytes = *tiff.get(4..)?.first_chunk()?;
    let directory = if little {
        u32::from_le_bytes(bytes)
    } else {
        u32::from_be_bytes(bytes)
    } as usize;
    let count = usize::from(short(directory)?);
    let entry = (0..count)
        .map(|index| directory + 2 + index * 12)
        .find(|&entry| short(entry) == Some(0x112))?;
    short(entry + 8)
        .map(u32::from)
        .filter(|orientation| (1..=8).contains(orientation))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(marker: u8, body: &[u8]) -> Vec<u8> {
        let mut out = vec![0xff, marker];
        out.extend_from_slice(&(body.len() as u16 + 2).to_be_bytes());
        out.extend_from_slice(body);
        out
    }

    fn file(exif: &[u8]) -> Vec<u8> {
        let mut out = b"\xff\xd8".to_vec();
        out.extend(segment(0xe1, exif));
        // A table, whose number is among those of the frames.
        out.extend(segment(0xc4, &[0; 20]));
        out.extend(segment(0xc2, &[8, 0, 200, 1, 44, 3, 1, 0x11, 0]));
        out
    }

    #[test]
    fn the_size_and_orientation_are_read() {
        let big = b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        let little = b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x03\0\0\0\0\0\0\0";
        let expected = |orientation| {
            Ok(Jpeg {
                width: 300,
                height: 200,
                components: 3,
                orientation,
                srgb: true,
                is_progressive: true,
            })
        };
        assert_eq!(inspect(&file(big)), expected(6));
        assert_eq!(inspect(&file(little)), expected(3));
        assert_eq!(
            inspect(&file(b"http://ns.adobe.com/xap/1.0/\0")),
            expected(1)
        );
    }

    #[test]
    fn a_profile_says_whether_the_colours_are_srgb() {
        for (profile, srgb) in [("desc sRGB IEC61966-2.1", true), ("desc Display P3", false)] {
            let mut file = b"\xff\xd8".to_vec();
            file.extend(segment(
                0xe2,
                format!("ICC_PROFILE\0\x01\x02{profile}").as_bytes(),
            ));
            // A long profile has more parts, without its name.
            file.extend(segment(0xe2, b"ICC_PROFILE\0\x02\x02table"));
            file.extend(segment(0xc0, &[8, 0, 200, 1, 44, 3, 1, 0x11, 0]));
            let facts = inspect(&file).expect("a header");
            assert_eq!(
                (facts.srgb, facts.is_progressive),
                (srgb, false),
                "{profile}"
            );
        }
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let big = b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        let whole = file(big);
        for cut in 0..whole.len() {
            inspect(&whole[..cut]).unwrap_err();
        }
        // A directory that is not in the file, and a segment of no length.
        inspect(&file(b"Exif\0\0MM\0*\xff\xff\xff\xff")).expect("only the orientation is lost");
        inspect(b"\xff\xd8\xff\xe0\0\0\xff\xc0").unwrap_err();
    }
}
