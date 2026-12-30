//! The renditions of `Assets.car`: one image, colour or file, at one scale, for one device.
//!
//! A rendition is an `ISTC` chunk: a 184-byte prologue that says what it is, an
//! attribute table, and a payload. Everything in it is little-endian.
//! `docs/CAR.md` records how each part was decoded from `actool`'s output.

use crate::assets::color::Color;
use crate::assets::lzvn;
use vector::symbol::{Glyph, Symbol};

/// How a control may recolour an image, `template-rendering-intent` in a
/// catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    /// Always as drawn.
    Original = 0,
    /// Only the shape counts; the control gives the colour.
    Template = 8,
    /// The control decides.
    Automatic = 16,
}

/// Where the pixels of an image come from, as a flag beside its [`Intent`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Origin {
    /// They were drawn from a vector.
    pub is_drawn: bool,
    /// The system can draw a vector of the same image itself, `preserves-vector-representation`
    /// in a catalogue.
    pub keeps_vector: bool,
    /// The image is for one direction of the language, and the system turns it around for the
    /// other one.
    pub is_mirrored: bool,
}

impl Origin {
    fn flags(self) -> u32 {
        u32::from(self.is_drawn) << 2
            | u32::from(self.is_mirrored) << 6
            | u32::from(self.keeps_vector) << 8
    }
}

/// The attribute that repeats an image's scale and says it is drawn whole.
const OPACITY: (u32, [u32; 2]) = (1004, [0, 1.0f32.to_bits()]);

/// An image with all that its rendition says about it.
#[derive(Debug)]
pub struct Picture {
    pub bitmap: vector::Bitmap,
    pub intent: Intent,
    pub origin: Origin,
    pub scale: u32,
    /// The name of its file.
    pub source: String,
}

impl Picture {
    pub fn chunk(&self) -> Vec<u8> {
        bitmap(
            self.bitmap.width,
            self.bitmap.height,
            &self.bitmap.pixels,
            self.intent,
            self.origin,
            self.scale,
            &self.source,
        )
    }
}

/// Encode a bitmap whose `pixels` are row-major BGRA, alpha premultiplied.
pub fn bitmap(
    width: u32,
    height: u32,
    pixels: &[[u8; 4]],
    intent: Intent,
    origin: Origin,
    scale: u32,
    source: &str,
) -> Vec<u8> {
    let stride = (width * 4).next_multiple_of(32);
    let mut table = size_records(width, height);
    record(&mut table, 1006, &[1]);
    record(&mut table, 1007, &[stride]);
    chunk(
        &Prologue {
            flags: intent as u32 | origin.flags(),
            width,
            height,
            scale: scale * 100,
            format: *b"BGRA",
            color_space: 1,
            layout: 12,
            name: source,
        },
        &table,
        &pixel_payload(width, height, stride as usize, pixels),
    )
}

/// A picture that holds the images of a sprite atlas. For each of them, `keys` leads to its
/// rendition.
pub fn atlas(bitmap: &vector::Bitmap, scale: u32, keys: &[Vec<u16>]) -> Vec<u8> {
    let count = keys.len() as u32;
    let stride = (bitmap.width * 4).next_multiple_of(32);
    let mut table = Vec::new();
    record(&mut table, 1001, &[1, 0, 0, 0, 0]);
    let mut links = [count, 0].map(u32::to_le_bytes).concat();
    for key in keys {
        for number in [0, 0, 0, 0, 0, 0, 1.0f32.to_bits(), key.len() as u32 * 2] {
            links.extend_from_slice(&number.to_le_bytes());
        }
        links.extend(key.iter().flat_map(|number| number.to_le_bytes()));
    }
    byte_record(&mut table, 1012, &links);
    // What `actool` writes for each image, the same in every catalogue.
    let mut kinds = [count, 0].map(u32::to_le_bytes).concat();
    kinds.extend([0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0].repeat(keys.len()));
    byte_record(&mut table, 1020, &kinds);
    for (id, numbers) in [(1021, 5), (1022, 3)] {
        let mut values = vec![0; 2 + numbers * keys.len()];
        values[0] = count;
        record(&mut table, id, &values);
    }
    record(&mut table, OPACITY.0, &OPACITY.1);
    record(&mut table, 1006, &[1]);
    record(&mut table, 1007, &[stride]);
    chunk(
        &Prologue {
            flags: 0,
            width: bitmap.width,
            height: bitmap.height,
            scale: scale * 100,
            format: *b"BGRA",
            color_space: 1,
            layout: 1004,
            name: &format!("ZZZZExplicitlyPackedAsset-{scale}.0.0-gamut0"),
        },
        &table,
        &pixel_payload(bitmap.width, bitmap.height, stride as usize, &bitmap.pixels),
    )
}

/// The names of the images in a sprite atlas.
pub fn atlas_names(names: &[String]) -> Vec<u8> {
    let mut list = [names.len() as u32, 0].map(u32::to_le_bytes).concat();
    for name in names {
        list.extend_from_slice(&(name.len() as u32).to_le_bytes());
        list.extend_from_slice(name.as_bytes());
    }
    let mut table = Vec::new();
    record(&mut table, OPACITY.0, &[0, 0]);
    record(&mut table, 1006, &[1]);
    byte_record(&mut table, 1013, &list);
    chunk(
        &Prologue {
            flags: 0,
            width: 0,
            height: 0,
            scale: 100,
            format: [0; 4],
            color_space: 0,
            layout: 1005,
            name: "CoreStructuredImage",
        },
        &table,
        &[],
    )
}

/// Where an image is in the picture of a sprite atlas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// The columns and the rows without any color around the image, which are not in the atlas.
    pub cut: [u32; 2],
    pub size: [u32; 2],
    /// The number of columns to the left of it in the atlas, and of the rows below it.
    pub at: [u32; 2],
}

/// An image that is a part of a sprite atlas, to which `atlas` leads.
pub fn sprite(picture: &Picture, place: Place, atlas: &[u16]) -> Vec<u8> {
    let [x, y] = place.at;
    let [width, height] = place.size;
    let whole = [picture.bitmap.width, picture.bitmap.height];
    let mut table = Vec::new();
    record(&mut table, 1001, &[1, 0, 0, whole[0], whole[1]]);
    record(&mut table, 1003, &[1, 0, 0, 0, 0, width, height]);
    let mut link = b"KLNI".to_vec();
    for number in [0, x, y, width, height] {
        link.extend_from_slice(&number.to_le_bytes());
    }
    // The layout of an image, and the length of the key.
    link.extend_from_slice(&12u16.to_le_bytes());
    link.extend_from_slice(&(atlas.len() as u32 * 2).to_le_bytes());
    link.extend(atlas.iter().flat_map(|number| number.to_le_bytes()));
    byte_record(&mut table, 1010, &link);
    record(&mut table, OPACITY.0, &OPACITY.1);
    record(&mut table, 1006, &[1]);
    if place.size != whole {
        let [left, top] = place.cut;
        let cut = [1011, 0, whole[0], whole[1], left, top, width, height];
        record(&mut table, 1011, &cut);
    }
    chunk(
        &Prologue {
            flags: picture.intent as u32 | picture.origin.flags(),
            width,
            height,
            scale: picture.scale * 100,
            format: *b"BGRA",
            color_space: 1,
            layout: 1003,
            name: &picture.source,
        },
        &table,
        &[],
    )
}

/// An image file that the system decodes itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageFile<'a> {
    pub kind: ImageKind,
    pub width: u32,
    pub height: u32,
    /// The EXIF one, 1 for an image stored the way up it is shown.
    pub orientation: u32,
    pub bytes: &'a [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageKind {
    Jpeg,
    Heic,
}

/// Wrap an image file as it is.
pub fn image_file(
    file: &ImageFile<'_>,
    intent: Intent,
    origin: Origin,
    scale: u32,
    source: &str,
) -> Vec<u8> {
    let mut table = size_records(file.width, file.height);
    record(&mut table, 1006, &[file.orientation]);
    chunk(
        &Prologue {
            flags: intent as u32 | origin.flags(),
            width: 0,
            height: 0,
            scale: scale * 100,
            format: match file.kind {
                ImageKind::Jpeg => *b"GEPJ",
                ImageKind::Heic => *b"FIEH",
            },
            color_space: 0,
            layout: 12,
            name: source,
        },
        &table,
        &file_payload(file.bytes),
    )
}

/// The formats a drawing comes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VectorKind {
    Svg,
    Pdf,
}

/// Wrap the file of a drawing, which belongs to the bitmaps that were made of it.
pub fn vector_file(kind: VectorKind, bytes: &[u8], is_mirrored: bool, source: &str) -> Vec<u8> {
    let mut table = Vec::new();
    record(&mut table, OPACITY.0, &OPACITY.1);
    record(&mut table, 1006, &[1]);
    let origin = Origin {
        is_drawn: true,
        keeps_vector: false,
        is_mirrored,
    };
    chunk(
        &Prologue {
            flags: origin.flags(),
            width: 0,
            height: 0,
            scale: 0,
            format: match kind {
                VectorKind::Svg => *b" GVS",
                VectorKind::Pdf => *b" FDP",
            },
            color_space: 0,
            layout: 9,
            name: source,
        },
        &table,
        &file_payload(bytes),
    )
}

/// How a symbol gets its colours, `symbol-rendering-intent` in a catalogue.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SymbolRendering {
    /// The system chooses, or draws it in one colour.
    #[default]
    Automatic = 0,
    Template = 1,
    Multicolor = 2,
    Hierarchical = 3,
    Palette = 4,
}

/// One drawing of a symbol. With `is_mirrored`, the system turns it around for a language of
/// the other direction.
///
/// `actool` also adds pictures of the most used drawing, in a few sizes. Without them the
/// system draws each size itself, as it does for any other size.
pub fn glyph(
    symbol: &Symbol,
    glyph: &Glyph,
    rendering: SymbolRendering,
    is_mirrored: bool,
    source: &str,
) -> Vec<u8> {
    /// Twice in the record of a glyph, beside the margins. `actool` writes the same number
    /// for each symbol.
    const VERTICAL_MARGIN: f32 = 1.162_109_4;
    let mut table = Vec::new();
    record(&mut table, OPACITY.0, &OPACITY.1);
    record(&mut table, 1006, &[1]);
    record(
        &mut table,
        1018,
        &[
            3 | u32::from(symbol.is_interpolatable) << 2,
            Glyph::POINT_SIZE,
            glyph.baseline.to_bits(),
            glyph.capline.to_bits(),
            symbol.version.to_bits(),
            glyph.left_margin.to_bits(),
            VERTICAL_MARGIN.to_bits(),
            glyph.right_margin.to_bits(),
            VERTICAL_MARGIN.to_bits(),
            // How many pictures there are.
            0,
        ],
    );
    let layers =
        u32::from(symbol.has_multicolor_layers) | u32::from(symbol.has_hierarchical_layers) << 1;
    record(&mut table, 1019, &[1, rendering as u32, layers]);
    let origin = Origin {
        is_drawn: true,
        keeps_vector: false,
        is_mirrored,
    };
    chunk(
        &Prologue {
            flags: origin.flags(),
            width: 0,
            height: 0,
            scale: 100,
            format: *b" GVS",
            color_space: 0,
            layout: 1017,
            name: source,
        },
        &table,
        &file_payload(glyph.svg.as_bytes()),
    )
}

/// The file of a data set, of a type such as `public.json`.
pub fn data(type_identifier: &str, bytes: &[u8]) -> Vec<u8> {
    let mut table = Vec::new();
    record(&mut table, OPACITY.0, &OPACITY.1);
    // The type with the zero that ends it, after its length.
    let mut kind = [type_identifier.len() as u32 + 1, 0]
        .map(u32::to_le_bytes)
        .concat();
    kind.extend_from_slice(type_identifier.as_bytes());
    kind.push(0);
    byte_record(&mut table, 1005, &kind);
    record(&mut table, 1006, &[1]);
    chunk(
        &Prologue {
            flags: 0,
            width: 0,
            height: 0,
            scale: 100,
            format: *b"ATAD",
            color_space: 0,
            layout: 1000,
            // The same for each one.
            name: "CoreStructuredImage",
        },
        &table,
        &file_payload(bytes),
    )
}

/// A whole file, not compressed.
fn file_payload(bytes: &[u8]) -> Vec<u8> {
    let mut payload = b"DWAR".to_vec();
    payload.extend_from_slice(&0u32.to_le_bytes());
    payload.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    payload.extend_from_slice(bytes);
    payload
}

/// The list of the sizes an app icon comes in: width, height, and the index the
/// renditions of that size are filed under.
pub fn icon_sizes(name: &str, sizes: &[[u32; 3]]) -> Vec<u8> {
    let mut payload = b"SISM".to_vec();
    payload.extend_from_slice(&1u32.to_le_bytes());
    payload.extend_from_slice(&(sizes.len() as u32).to_le_bytes());
    for number in sizes.as_flattened() {
        payload.extend_from_slice(&number.to_le_bytes());
    }
    without_pixels(1010, name, &payload)
}

/// A colour of the colour set `name`.
pub fn color(name: &str, color: &Color) -> Vec<u8> {
    /// Says that the name of a system colour follows.
    const SYSTEM: u32 = 0x100;
    let mut payload = b"RLOC".to_vec();
    let system = if color.system.is_some() { SYSTEM } else { 0 };
    for number in [
        1,
        color.space as u32 | system,
        color.components.len() as u32,
    ] {
        payload.extend_from_slice(&number.to_le_bytes());
    }
    for component in &color.components {
        payload.extend_from_slice(&component.to_le_bytes());
    }
    if let Some(system) = &color.system {
        payload.extend_from_slice(b"RLOC");
        payload.extend_from_slice(&1u32.to_le_bytes());
        payload.extend_from_slice(&(system.len() as u32).to_le_bytes());
        payload.extend_from_slice(system.as_bytes());
    }
    without_pixels(1009, name, &payload)
}

/// A chunk that is not an image.
fn without_pixels(layout: u32, name: &str, payload: &[u8]) -> Vec<u8> {
    let mut table = Vec::new();
    record(&mut table, OPACITY.0, &[0, 0]);
    record(&mut table, 1006, &[1]);
    chunk(
        &Prologue {
            flags: 0,
            width: 0,
            height: 0,
            scale: 0,
            format: [0; 4],
            color_space: 0,
            layout,
            name,
        },
        &table,
        payload,
    )
}

struct Prologue<'a> {
    flags: u32,
    width: u32,
    height: u32,
    /// In hundredths.
    scale: u32,
    format: [u8; 4],
    color_space: u32,
    layout: u32,
    name: &'a str,
}

fn chunk(prologue: &Prologue<'_>, table: &[u8], payload: &[u8]) -> Vec<u8> {
    /// Room for the name, which ends with a zero.
    const NAME: usize = 128;
    let mut out = Vec::with_capacity(184 + table.len() + payload.len());
    out.extend_from_slice(b"ISTC");
    for number in [
        1,
        prologue.flags,
        prologue.width,
        prologue.height,
        prologue.scale,
        u32::from_le_bytes(prologue.format),
        prologue.color_space,
        0,
        prologue.layout,
    ] {
        out.extend_from_slice(&number.to_le_bytes());
    }
    let name = prologue.name.as_bytes();
    let name_end = out.len() + NAME;
    out.extend_from_slice(&name[..name.len().min(NAME - 1)]);
    out.resize(name_end, 0);
    for number in [table.len() as u32, 1, 0, payload.len() as u32] {
        out.extend_from_slice(&number.to_le_bytes());
    }
    out.extend_from_slice(table);
    out.extend_from_slice(payload);
    out
}

/// Append a record: an identifier, a length in bytes, and the values.
fn record(table: &mut Vec<u8>, id: u32, values: &[u32]) {
    let bytes: Vec<u8> = values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    byte_record(table, id, &bytes);
}

/// Append a record whose values are not all numbers of four bytes.
fn byte_record(table: &mut Vec<u8>, id: u32, values: &[u8]) {
    table.extend_from_slice(&id.to_le_bytes());
    table.extend_from_slice(&(values.len() as u32).to_le_bytes());
    table.extend_from_slice(values);
}

/// The part of the table every image has: one slice, covering all of it.
fn size_records(width: u32, height: u32) -> Vec<u8> {
    let mut table = Vec::new();
    record(&mut table, 1001, &[1, 0, 0, width, height]);
    record(&mut table, 1003, &[1, 0, 0, 0, 0, width, height]);
    record(&mut table, OPACITY.0, &OPACITY.1);
    table
}

/// The pixels, `MLEC`: as they are, or compressed when that is shorter.
fn pixel_payload(width: u32, height: u32, stride: usize, pixels: &[[u8; 4]]) -> Vec<u8> {
    let opaque = pixels.iter().all(|pixel| pixel[3] == 0xff);
    let compressed = compressed_payload(stride, opaque, width, height, pixels);
    let raw_length = 32 + 12 + pixels.len() * 4;
    let (Ok(short_width), Ok(short_height)) = (u16::try_from(width), u16::try_from(height)) else {
        return compressed;
    };
    if compressed.len() < raw_length {
        return compressed;
    }
    let frame = frame(short_width, short_height, pixels);
    let mut out = b"MLEC".to_vec();
    for number in [
        if opaque { 2 } else { 0 },
        11,
        frame.len() as u32 + 16,
        1,
        4,
        frame.len() as u32,
        0,
    ] {
        out.extend_from_slice(&number.to_le_bytes());
    }
    out.extend_from_slice(&frame);
    out
}

/// A `dmp2` frame with no predictor and no compression.
fn frame(width: u16, height: u16, pixels: &[[u8; 4]]) -> Vec<u8> {
    let mut out = b"dmp2\x01\x01\x0a\x04".to_vec();
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(pixels.as_flattened());
    out
}

/// `KCBC` blocks, each a run of rows in an LZFSE stream of its own. The rows are
/// padded to the stride the attribute table gives.
fn compressed_payload(
    stride: usize,
    opaque: bool,
    width: u32,
    height: u32,
    pixels: &[[u8; 4]],
) -> Vec<u8> {
    /// The most a block may decode to. iOS showed the end of blocks of 2 MB as
    /// black when they hardly compressed, and those of 1 MB in full.
    const LARGEST: usize = 1 << 19;
    // Thirds, and what is left over, as `actool` divides a smaller image.
    let rows = (height as usize / 3).min(LARGEST / stride).max(1);
    let blocks: Vec<Vec<u8>> = pixels
        .chunks(rows * width as usize)
        .map(|part| {
            let mut padded = Vec::with_capacity(rows * stride);
            for row in part.chunks(width as usize) {
                padded.extend_from_slice(row.as_flattened());
                padded.resize(padded.len().next_multiple_of(stride), 0);
            }
            let mut block = b"KCBC".to_vec();
            block.extend_from_slice(&[0; 8]);
            block.extend_from_slice(&((padded.len() / stride) as u32).to_le_bytes());
            let stream = lzvn::compress(&padded);
            block.extend_from_slice(&(stream.len() as u32).to_le_bytes());
            block.extend_from_slice(&stream);
            block
        })
        .collect();
    let mut out = b"MLEC".to_vec();
    for number in [if opaque { 3 } else { 1 }, 4, blocks.len() as u32] {
        out.extend_from_slice(&number.to_le_bytes());
    }
    out.extend(blocks.into_iter().flatten());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::color::Space;

    const RED: [u8; 4] = [0, 0, 0xff, 0xff];

    fn compiled(name: &str) -> Vec<u8> {
        std::fs::read(crate::test_fixtures::fixture("AssetsSample/actool").join(name))
            .unwrap_or_else(|error| panic!("read {name}: {error}"))
    }

    fn word(bytes: &[u8], at: usize) -> usize {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
    }

    #[test]
    fn an_encoded_rendition_is_the_one_the_compiler_wrote() {
        // `actool` stores a 1x1 and a 2x2 image uncompressed; for those two its
        // chunk and ours have to be the same bytes, not merely similar ones.
        for size in [1, 2] {
            let pixels = vec![RED; (size * size) as usize];
            assert_eq!(
                bitmap(
                    size,
                    size,
                    &pixels,
                    Intent::Automatic,
                    Origin::default(),
                    1,
                    "sample.png"
                ),
                compiled(&format!("{size}x{size}.istc"))
            );
        }
    }

    #[test]
    fn a_vector_is_the_one_the_compiler_wrote() {
        let file = crate::test_fixtures::fixture("VectorImages/even-odd.svg");
        let file = std::fs::read(file).expect("the drawing");
        assert_eq!(
            vector_file(VectorKind::Svg, &file, false, "dark1.svg"),
            compiled("vector.istc")
        );
    }

    #[test]
    fn a_symbol_is_the_one_the_compiler_wrote() {
        // With one more line in this drawing, the system cannot mix the three of them. Then
        // `actool` adds no pictures to them.
        let file = crate::test_fixtures::fixture("Symbols/variable.svg");
        let file = std::fs::read_to_string(file).expect("the template");
        let symbol = Symbol::read(file.replace("M50 -79", "M50 -70L50 -79").as_bytes());
        let symbol = symbol.expect("a symbol");
        let regular = &symbol.glyphs[1];
        let ours = glyph(
            &symbol,
            regular,
            SymbolRendering::Automatic,
            false,
            "box.svg",
        );
        let theirs = compiled("glyph.istc");
        // All but the length of the drawing and the drawing itself, which `actool` compresses.
        let payload = 184 + word(&theirs, 168);
        assert_eq!(ours[..180], theirs[..180]);
        assert_eq!(ours[184..payload], theirs[184..payload]);
        assert_eq!(ours[payload + 12..], *regular.svg.as_bytes());

        let mirrored = glyph(&symbol, regular, SymbolRendering::Palette, true, "box.svg");
        assert_eq!(word(&mirrored, 8), 4 | 64);
        // The last record, 1019.
        assert_eq!(word(&mirrored, payload - 8), 4);
    }

    #[test]
    fn a_data_file_is_the_one_the_compiler_wrote() {
        assert_eq!(data("public.json", b"{\"a\": 1}\n"), compiled("data.istc"));
    }

    #[test]
    fn a_colour_is_the_one_the_compiler_wrote() {
        // The chunks of a grey and of a system colour, from the table on. `actool` has
        // components for the system colour, which the system does not read.
        let table: Vec<u8> = [1004, 8, 0, 0, 1006, 4, 1]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
        let grey = Color {
            space: Space::ExtendedGray,
            components: vec![0.5, 1.0],
            system: None,
        };
        let chunk = color("Grey", &grey);
        assert_eq!(word(&chunk, 36), 1009);
        assert_eq!(&chunk[40..45], b"Grey\0");
        assert_eq!(chunk[184..212], table);
        assert_eq!(
            chunk[212..],
            *b"RLOC\x01\0\0\0\x06\0\0\0\x02\0\0\0\0\0\0\0\0\0\xe0?\0\0\0\0\0\0\xf0?"
        );

        let system = Color {
            space: Space::Srgb,
            components: vec![0.0; 4],
            system: Some("tintColor".to_string()),
        };
        let chunk = color("Tint", &system);
        assert_eq!(chunk[212..228], *b"RLOC\x01\0\0\0\x01\x01\0\0\x04\0\0\0");
        assert_eq!(chunk[260..], *b"RLOC\x01\0\0\0\x09\0\0\0tintColor");
    }

    #[test]
    fn a_frame_is_the_one_the_compiler_wrote() {
        // From catalogues of a 2x1 and a 2x2 image.
        let green = [0, 0xff, 0, 0xff];
        let blue = [0xff, 0, 0, 0xff];
        assert_eq!(
            frame(2, 1, &[RED, green]),
            b"dmp2\x01\x01\x0a\x04\x02\0\x01\0\0\0\xff\xff\0\xff\0\xff"
        );
        assert_eq!(
            frame(2, 2, &[RED, green, blue, [0xff; 4]]),
            b"dmp2\x01\x01\x0a\x04\x02\0\x02\0\0\0\xff\xff\0\xff\0\xff\xff\0\0\xff\xff\xff\xff\xff"
        );
    }

    /// The keys of `actool` for the first image, the second one and the atlas.
    const KEYS: [[u16; 10]; 3] = [
        [1, 85, 2, 181, 12, 1, 17, 12075, 0, 0],
        [1, 85, 2, 181, 12, 1, 17, 41674, 0, 0],
        [1, 9, 2, 181, 12, 1, 17, 62844, 0, 0],
    ];

    #[test]
    fn a_part_of_an_atlas_is_the_one_the_compiler_wrote() {
        let picture = Picture {
            bitmap: vector::Bitmap {
                width: 20,
                height: 20,
                pixels: vec![RED; 400],
            },
            intent: Intent::Automatic,
            origin: Origin::default(),
            scale: 1,
            source: "a.png".to_string(),
        };
        let place = Place {
            cut: [5, 5],
            size: [10, 10],
            at: [2, 2],
        };
        assert_eq!(sprite(&picture, place, &KEYS[2]), compiled("sprite.istc"));
        let names = ["a".to_string(), "b".to_string()];
        assert_eq!(atlas_names(&names), compiled("atlas-names.istc"));
    }

    #[test]
    fn an_atlas_differs_from_the_compiler_s_only_in_its_payload() {
        let bitmap = vector::Bitmap {
            width: 28,
            height: 14,
            pixels: vec![RED; 28 * 14],
        };
        let ours = atlas(&bitmap, 1, &[KEYS[0].to_vec(), KEYS[1].to_vec()]);
        let theirs = compiled("atlas.istc");
        let table_end = 184 + word(&theirs, 168);
        assert_eq!(ours[..180], theirs[..180]);
        assert_eq!(ours[184..table_end], theirs[184..table_end]);
    }

    #[test]
    fn a_larger_image_differs_from_the_compiler_s_only_in_its_payload() {
        // `actool` predicts the pixels of a 4x4 image, which is not done here.
        let ours = bitmap(
            4,
            4,
            &[RED; 16],
            Intent::Automatic,
            Origin::default(),
            1,
            "sample.png",
        );
        let theirs = compiled("4x4-predicted.istc");
        let table_end = 184 + word(&theirs, 168);
        assert_eq!(ours[..180], theirs[..180]);
        assert_eq!(ours[184..table_end], theirs[184..table_end]);
        assert_eq!(word(&ours, 180), ours.len() - table_end);
    }

    #[test]
    fn transparency_is_not_a_rendering_intent() {
        let clear = [[0; 4]; 1];
        let chunk = bitmap(
            1,
            1,
            &clear,
            Intent::Automatic,
            Origin::default(),
            1,
            "a.png",
        );
        assert_eq!(word(&chunk, 8), 16, "drawn as it is");
        let payload = 184 + word(&chunk, 168);
        assert_eq!(word(&chunk, payload + 4), 0, "not opaque");
        let chunk = bitmap(
            1,
            1,
            &clear,
            Intent::Template,
            Origin::default(),
            1,
            "a.png",
        );
        assert_eq!(word(&chunk, 8), 8);
    }

    #[test]
    fn a_compressed_image_holds_every_row() {
        // 7 rows go into blocks of 2, 2, 2 and 1, each row padded to 32 bytes.
        let pixels: Vec<[u8; 4]> = (0..70 * 7).map(|n| [(n / 70) as u8, 0, 0, 255]).collect();
        let chunk = bitmap(
            70,
            7,
            &pixels,
            Intent::Automatic,
            Origin::default(),
            2,
            "rows.png",
        );
        let mut at = 184 + word(&chunk, 168);
        assert_eq!(&chunk[at..at + 4], b"MLEC");
        assert_eq!(word(&chunk, at + 4), 3, "opaque");
        assert_eq!(word(&chunk, at + 8), 4, "LZFSE");
        assert_eq!(word(&chunk, at + 12), 4, "four blocks");
        at += 16;
        let mut rows = Vec::new();
        for expected in [2, 2, 2, 1] {
            assert_eq!(&chunk[at..at + 4], b"KCBC");
            assert_eq!(word(&chunk, at + 12), expected);
            let end = at + 20 + word(&chunk, at + 16);
            rows.extend(lzvn::decompress(&chunk[at + 20..end]));
            at = end;
        }
        assert_eq!(at, chunk.len());
        assert_eq!(rows.len(), 288 * 7);
        for (index, row) in rows.chunks(288).enumerate() {
            assert_eq!(row[..280], *pixels[index * 70..][..70].as_flattened());
            assert_eq!(row[280..], [0; 8]);
        }
    }

    #[test]
    fn a_long_file_name_is_cut_to_the_room_there_is() {
        let chunk = bitmap(
            1,
            1,
            &[RED],
            Intent::Original,
            Origin::default(),
            1,
            &"n".repeat(300),
        );
        assert_eq!(chunk[40 + 126], b'n');
        assert_eq!(chunk[40 + 127], 0);
        assert_eq!(word(&chunk, 168), 104, "the table follows as usual");
    }

    #[test]
    fn a_large_image_is_cut_into_blocks_the_system_reads_whole() {
        let pixels = vec![RED; 1000 * 1200];
        let chunk = bitmap(
            1000,
            1200,
            &pixels,
            Intent::Automatic,
            Origin::default(),
            1,
            "large.png",
        );
        let mut at = 184 + word(&chunk, 168) + 16;
        let mut rows = 0;
        while at < chunk.len() {
            assert_eq!(&chunk[at..at + 4], b"KCBC");
            assert!(word(&chunk, at + 12) * 4000 <= 1 << 19);
            rows += word(&chunk, at + 12);
            at += 20 + word(&chunk, at + 16);
        }
        assert_eq!(rows, 1200);
    }
}
