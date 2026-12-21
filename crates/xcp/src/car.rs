//! `Assets.car`: the compiled asset catalogue.
//!
//! `actool` compiles `.xcassets` into a `BOMStore` — Apple's binary object
//! archive — holding a block table, a variable tree that names the archive's
//! chunks, and the chunks themselves (see `docs/CAR.md` for the decoded layout).
//!
//! This reads a catalogue, encodes a rendition ([`encode_rendition`]) and writes
//! an archive back out ([`Car::rewrite`]). Writing a whole catalogue still needs
//! the 16-bit key an image set is looked up by, which is not decoded.

use std::collections::BTreeMap;

/// The BOMStore header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub version: u32,
    /// Blocks in use.
    pub blocks: u32,
    pub index_offset: u32,
    pub index_length: u32,
    pub vars_offset: u32,
    pub vars_length: u32,
}

/// A pointer into the archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    pub address: u32,
    pub length: u32,
}

/// A BOM tree: the root of a named index into the archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tree {
    pub version: u32,
    /// Index of the tree's first leaf in the block table.
    pub child: u32,
    pub block_size: u32,
    /// Paths across all leaves, as the root records them.
    pub paths: u32,
}

/// A leaf of a tree: the classic BOM path block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leaf {
    pub is_leaf: bool,
    pub count: u32,
    pub forward: u32,
    pub backward: u32,
    /// `(index0, index1)` pairs, one per path.
    pub indices: Vec<(u32, u32)>,
    /// Everything after the path header, which the catalogue interprets itself.
    pub payload_offset: usize,
}

/// A parsed catalogue.
#[derive(Debug, Clone)]
pub struct Car {
    pub header: Header,
    /// The block table, index 0 always empty.
    pub blocks: Vec<Block>,
    /// Chunk names, as the variable tree lists them.
    pub variables: BTreeMap<String, Block>,
}

impl Car {
    /// Parse a catalogue.
    pub fn parse(data: &[u8]) -> Result<Car, String> {
        if data.len() < 32 || &data[..8] != b"BOMStore" {
            return Err("not a BOMStore".to_string());
        }
        let header = Header {
            version: be32(data, 8)?,
            blocks: be32(data, 12)?,
            index_offset: be32(data, 16)?,
            index_length: be32(data, 20)?,
            vars_offset: be32(data, 24)?,
            vars_length: be32(data, 28)?,
        };
        if header.index_offset as usize + header.index_length as usize != data.len() {
            return Err(format!(
                "index ({} + {}) does not reach the end of a {} byte file",
                header.index_offset,
                header.index_length,
                data.len()
            ));
        }

        // The block table: a capacity, then that many pointers, then the free
        // list. Entry 0 is the null block the archive always starts with, and the
        // variable tree refers to entries by their index.
        let capacity = be32(data, header.index_offset as usize)? as usize;
        if capacity > data.len() / 8 {
            return Err(format!(
                "a table of {capacity} blocks does not fit the file"
            ));
        }
        let mut blocks = Vec::with_capacity(capacity);
        for index in 0..capacity {
            let offset = header.index_offset as usize + 4 + index * 8;
            blocks.push(Block {
                address: be32(data, offset)?,
                length: be32(data, offset + 4)?,
            });
        }

        // The variable tree: names, and the block each names.
        let mut variables = BTreeMap::new();
        let vars = header.vars_offset as usize;
        let count = be32(data, vars)? as usize;
        let mut offset = vars + 4;
        for _ in 0..count {
            let block_index = be32(data, offset)? as usize;
            let name_length = *data.get(offset + 4).ok_or("truncated variable name")? as usize;
            let start = offset + 5;
            let name = data
                .get(start..start + name_length)
                .ok_or("truncated variable name")?;
            let name = String::from_utf8_lossy(name).into_owned();
            let block = *blocks
                .get(block_index)
                .ok_or_else(|| format!("{name} names block {block_index}, which is not there"))?;
            variables.insert(name, block);
            offset = start + name_length;
        }

        Ok(Car {
            header,
            blocks,
            variables,
        })
    }

    /// Read a tree by chunk name (`RENDITIONS`, `FACETKEYS`, …).
    pub fn tree_of(&self, data: &[u8], name: &str) -> Option<Tree> {
        let bytes = self.chunk(data, name)?;
        if bytes.len() < 16 || &bytes[..4] != b"tree" {
            return None;
        }
        Some(Tree {
            version: u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            child: u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
            block_size: u32::from_be_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]),
            paths: if bytes.len() >= 20 {
                u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]])
            } else {
                0
            },
        })
    }

    /// Read a leaf block by block index.
    pub fn leaf(&self, data: &[u8], block_index: usize) -> Option<Leaf> {
        let block = self.blocks.get(block_index)?;
        if block.length == 0 {
            return None;
        }
        let start = block.address as usize;
        let bytes = data.get(start..start + block.length as usize)?;
        if bytes.len() < 12 {
            return None;
        }
        let is_leaf = u16::from_be_bytes([bytes[0], bytes[1]]) != 0;
        let count = u16::from_be_bytes([bytes[2], bytes[3]]) as u32;
        let forward = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let backward = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let mut indices = Vec::with_capacity(count as usize);
        for index in 0..count as usize {
            let offset = 12 + index * 8;
            let pair = bytes.get(offset..offset + 8)?;
            indices.push((
                u32::from_be_bytes([pair[0], pair[1], pair[2], pair[3]]),
                u32::from_be_bytes([pair[4], pair[5], pair[6], pair[7]]),
            ));
        }
        Some(Leaf {
            is_leaf,
            count,
            forward,
            backward,
            indices,
            payload_offset: 12 + count as usize * 8,
        })
    }

    /// A chunk's bytes, when the catalogue has it.
    pub fn chunk<'a>(&self, data: &'a [u8], name: &str) -> Option<&'a [u8]> {
        let block = self.variables.get(name)?;
        if block.length == 0 {
            return None;
        }
        let start = block.address as usize;
        data.get(start..start + block.length as usize)
    }

    /// The names of the chunks a catalogue carries.
    pub fn chunk_names(&self) -> Vec<&str> {
        self.variables.keys().map(|name| name.as_str()).collect()
    }

    /// A block's bytes, by block index.
    pub fn block_of<'a>(&self, data: &'a [u8], index: usize) -> &'a [u8] {
        match self.blocks.get(index) {
            Some(block) if block.length > 0 => {
                let start = block.address as usize;
                data.get(start..start + block.length as usize)
                    .unwrap_or(&[])
            }
            _ => &[],
        }
    }

    /// Write the archive back, with the given blocks replaced.
    ///
    /// The layout follows the compiler's: a 32-byte header, the first block at
    /// 512, every block on a 16-byte boundary, then the variable table, then the
    /// block index. Replacing a block updates the pointers and lengths that
    /// describe it, which is what makes a rewritten rendition readable.
    pub fn rewrite(
        &self,
        data: &[u8],
        replacements: &BTreeMap<usize, Vec<u8>>,
    ) -> Result<Vec<u8>, String> {
        const HEADER: usize = 32;
        const FIRST_BLOCK: usize = 512;
        const ALIGN: usize = 16;

        let used = self.header.blocks as usize;
        // The compiler makes room for 256 blocks, and for more when it needs it.
        let capacity = used.max(256);
        let mut contents = Vec::with_capacity(used.min(self.blocks.len()));
        for index in 0..used {
            let block = self
                .blocks
                .get(index)
                .ok_or("the block table is shorter than the header says")?;
            let bytes = match replacements.get(&index) {
                Some(replacement) => replacement.clone(),
                None if block.length == 0 => Vec::new(),
                None => {
                    let start = block.address as usize;
                    let end = start + block.length as usize;
                    data.get(start..end)
                        .ok_or_else(|| format!("block {index} runs past the file"))?
                        .to_vec()
                }
            };
            contents.push(bytes);
        }

        let aligned = |value: usize| value.div_ceil(ALIGN) * ALIGN;
        let mut offsets = Vec::with_capacity(used);
        let mut position = FIRST_BLOCK;
        for bytes in &contents {
            if bytes.is_empty() {
                offsets.push(0);
                continue;
            }
            position = aligned(position);
            offsets.push(position);
            position += bytes.len();
        }

        let vars_start = self.header.vars_offset as usize;
        let vars_length = self.header.vars_length as usize;
        let vars = data
            .get(vars_start..vars_start + vars_length)
            .ok_or("the variable table runs past the file")?
            .to_vec();
        let vars_offset = aligned(position);
        let index_offset = aligned(vars_offset + vars.len());
        let index_length = 4 + capacity * 8 + 4 + 16;

        let mut out = vec![0u8; index_offset + index_length];
        out[..8].copy_from_slice(b"BOMStore");
        out[8..12].copy_from_slice(&1u32.to_be_bytes());
        out[12..16].copy_from_slice(&(used as u32).to_be_bytes());
        out[16..20].copy_from_slice(&(index_offset as u32).to_be_bytes());
        out[20..24].copy_from_slice(&(index_length as u32).to_be_bytes());
        out[24..28].copy_from_slice(&(vars_offset as u32).to_be_bytes());
        out[28..32].copy_from_slice(&(vars.len() as u32).to_be_bytes());
        for (index, bytes) in contents.iter().enumerate() {
            let offset = offsets[index];
            out[offset..offset + bytes.len()].copy_from_slice(bytes);
        }
        out[vars_offset..vars_offset + vars.len()].copy_from_slice(&vars);

        out[index_offset..index_offset + 4].copy_from_slice(&(capacity as u32).to_be_bytes());
        for index in 0..used {
            let at = index_offset + 4 + index * 8;
            out[at..at + 4].copy_from_slice(&(offsets[index] as u32).to_be_bytes());
            out[at + 4..at + 8].copy_from_slice(&(contents[index].len() as u32).to_be_bytes());
        }
        let _ = HEADER;
        Ok(out)
    }
}

// ---- Pixel stream ----
//
// The pixels of a rendition are a `dmp2` frame: the tag, four bytes that encode
// the format (8 bits per channel, BGRA, premultiplied alpha), the width and
// height as `u16`, then the pixels row-major as `BGRA`. No predictor and no
// compression: a solid image is its colour repeated.

/// Encode `pixels` (row-major, BGRA) as the frame a rendition carries.
pub fn encode_pixels(width: u16, height: u16, pixels: &[[u8; 4]]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + pixels.len() * 4);
    out.extend_from_slice(b"dmp2");
    // 8 bits per channel, BGRA order, alpha premultiplied — what every
    // catalogue in this project has been compiled with.
    out.extend_from_slice(&[0x01, 0x01, 0x0a, 0x04]);
    // The frame's dimensions are little-endian, unlike the container.
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    for pixel in pixels.iter().take((width as usize) * (height as usize)) {
        out.extend_from_slice(pixel);
    }
    out
}

/// The rendition a catalogue stores: one image's metadata and its pixels.
///
/// A rendition is a single `ISTC` chunk. Its 168-byte prologue names the source
/// image and its size; an attribute table follows, describing the pixel payload
/// that comes after it (`docs/CAR.md` records how the table was decoded from
/// `actool`'s output). Every field in the chunk is little-endian.
///
/// # Panics
///
/// If the prologue and the attribute table do not add up to the fixed layout
/// size, which means `PROLOGUE_LENGTH` and the records disagree.
pub fn encode_rendition(width: u16, height: u16, pixels: &[[u8; 4]], source: &str) -> Vec<u8> {
    let frame = encode_pixels(width, height, pixels);
    let payload_length = frame.len() + 16;

    // The prologue: the tag, a version, how the pixels treat alpha, the image's
    // size, its colour space, and the name of the file it came from.
    let opaque = pixels.iter().all(|pixel| pixel[3] == 0xff);
    let mut out = Vec::with_capacity(PROLOGUE_LENGTH + 104 + 32 + frame.len());
    out.extend_from_slice(b"ISTC");
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&if opaque { 16u32 } else { 8 }.to_le_bytes());
    out.extend_from_slice(&(width as u32).to_le_bytes());
    out.extend_from_slice(&(height as u32).to_le_bytes());
    out.extend_from_slice(&100u32.to_le_bytes());
    out.extend_from_slice(b"BGRA");
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    let padded = source.len().div_ceil(4) * 4;
    out.extend_from_slice(&(padded as u32).to_le_bytes());
    out.extend_from_slice(source.as_bytes());
    out.resize(PROLOGUE_LENGTH, 0);

    // The attribute table. Each record is an identifier, a payload length in
    // bytes, and the payload itself; the five records below describe one image.
    let stride = (width as u32 * 4).div_ceil(32) * 32;
    let mut table = Vec::with_capacity(104);
    let mut record = |id: u32, values: &[u32]| {
        table.extend_from_slice(&id.to_le_bytes());
        table.extend_from_slice(&((values.len() * 4) as u32).to_le_bytes());
        for value in values {
            table.extend_from_slice(&value.to_le_bytes());
        }
    };
    record(1001, &[1, 0, 0, width as u32, height as u32]);
    record(1003, &[1, 0, 0, 0, 0, width as u32, height as u32]);
    record(1004, &[0, 1.0f32.to_bits()]);
    record(1006, &[1]);
    record(1007, &[stride]);

    out.extend_from_slice(&(table.len() as u32).to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&((32 + frame.len()) as u32).to_le_bytes());
    out.extend_from_slice(&table);
    assert_eq!(out.len(), 0xb8 + table.len());

    // The pixel payload, `MLEC`: a header describing one frame, then the frame.
    out.extend_from_slice(b"MLEC");
    out.extend_from_slice(&if opaque { 2u32 } else { 0 }.to_le_bytes());
    out.extend_from_slice(&11u32.to_le_bytes());
    out.extend_from_slice(&(payload_length as u32).to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&(frame.len() as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&frame);
    out
}

/// Where the rendition's own attributes begin.
const PROLOGUE_LENGTH: usize = 0xa8;

/// The `dmp2` frame inside an `ISTC` chunk, when there is one.
pub fn pixels_of(istc: &[u8]) -> Option<(u16, u16, &[u8])> {
    let start = istc.windows(4).position(|window| window == b"dmp2")?;
    let frame = &istc[start..];
    if frame.len() < 12 {
        return None;
    }
    let width = u16::from_le_bytes([frame[8], frame[9]]);
    let height = u16::from_le_bytes([frame[10], frame[11]]);
    let needed = (width as usize) * (height as usize) * 4;
    frame
        .get(12..12 + needed)
        .map(|pixels| (width, height, pixels))
}

/// Decode a hex string, ignoring spaces, for test data.
#[cfg(test)]
fn hex_bytes(text: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_digit(16).map(|d| d as u8))
        .collect::<Option<Vec<u8>>>()?;
    if digits.len() % 2 != 0 {
        return None;
    }
    Some(
        digits
            .chunks(2)
            .map(|pair| (pair[0] << 4) | pair[1])
            .collect(),
    )
}

fn be32(data: &[u8], offset: usize) -> Result<u32, String> {
    let bytes = data
        .get(offset..offset + 4)
        .ok_or_else(|| format!("truncated at {offset}"))?;
    Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        std::fs::read(crate::test_fixtures::fixture("AssetsSample/Assets.car"))
            .expect("read the sample catalogue, compiled by actool")
    }

    #[test]
    fn parses_a_catalogue_actool_produced() {
        let data = sample();
        let car = Car::parse(&data).expect("parses");
        assert_eq!(car.header.version, 1);
        assert!(car.header.blocks > 0);
        // The chunks a catalogue is made of.
        for name in [
            "CARHEADER",
            "RENDITIONS",
            "FACETKEYS",
            "APPEARANCEKEYS",
            "KEYFORMAT",
            "EXTENDED_METADATA",
            "BITMAPKEYS",
        ] {
            assert!(
                car.variables.contains_key(name),
                "missing variable {name}, have {:?}",
                car.chunk_names()
            );
        }
    }

    #[test]
    fn a_chunk_can_be_read_by_name() {
        let data = sample();
        let car = Car::parse(&data).expect("parses");
        let header = car.chunk(&data, "CARHEADER").expect("CARHEADER");
        assert!(!header.is_empty());
        // A chunk is a tagged block: a four-byte tag, then the payload. Even the
        // metadata is tagged (`META`), and for a catalogue without extended
        // attributes its payload is empty.
        let meta = car.chunk(&data, "EXTENDED_METADATA").expect("metadata");
        assert_eq!(&meta[..4], b"META");
        assert!(
            meta.len() >= 8,
            "a chunk carries at least its tag and length"
        );
        // The rendition archive is tagged `RATC` and is what CARHEADER names.
        let renditions = car.chunk(&data, "CARHEADER").expect("header");
        assert_eq!(&renditions[..4], b"RATC");
    }

    #[test]
    fn the_rendition_index_is_a_tree_with_one_leaf() {
        let data = sample();
        let car = Car::parse(&data).expect("parses");
        let tree = car
            .tree_of(&data, "RENDITIONS")
            .expect("RENDITIONS is a tree");
        assert_eq!(tree.version, 1);
        assert_eq!(tree.block_size, 4096);
        assert_eq!(tree.paths, 1, "one rendition in the sample catalogue");

        let leaf = car.leaf(&data, tree.child as usize).expect("leaf");
        assert!(leaf.is_leaf);
        assert_eq!(leaf.count, 1);
        assert_eq!(leaf.indices.len(), 1);
        assert_eq!(leaf.indices[0], (14, 13), "the descriptor's key pair");
        // What follows the path header is the catalogue's own structure.
        assert!(leaf.payload_offset < 4096);
    }

    #[test]
    fn the_pixel_frame_reproduces_what_the_compiler_emitted() {
        // The suffixes `actool` produced for three catalogues, captured from its
        // output; our encoder has to agree with them byte for byte.
        let red = [0x00, 0x00, 0xff, 0xff];
        let green = [0x00, 0xff, 0x00, 0xff];
        let blue = [0xff, 0x00, 0x00, 0xff];
        let white = [0xff, 0xff, 0xff, 0xff];

        assert_eq!(
            encode_pixels(1, 1, &[red]),
            hex_bytes("646d703201010a0401000100 0000ffff").expect("hex")
        );
        assert_eq!(
            encode_pixels(2, 1, &[red, green]),
            hex_bytes("646d703201010a0402000100 0000ffff 00ff00ff").expect("hex")
        );
        assert_eq!(
            encode_pixels(2, 2, &[red, green, blue, white]),
            hex_bytes("646d703201010a0402000200 0000ffff 00ff00ff ff0000ff ffffffff").expect("hex")
        );
    }

    #[test]
    fn the_pixel_frame_is_readable_back() {
        let pixels = [[0x00u8, 0x00, 0xff, 0xff], [0x00, 0xff, 0x00, 0xff]];
        let frame = encode_pixels(2, 1, &pixels);
        let (width, height, decoded) = pixels_of(&frame).expect("decodes");
        assert_eq!((width, height), (2, 1));
        assert_eq!(&decoded[..4], &pixels[0]);
        assert_eq!(&decoded[4..8], &pixels[1]);
    }

    #[test]
    fn the_sample_catalogue_carries_one_small_rendition() {
        let data = sample();
        let car = Car::parse(&data).expect("parses");
        let chunk = car.chunk(&data, "EXTENDED_METADATA").expect("metadata");
        assert!(chunk.len() >= 8);

        // Find the image chunk by its tag and read its pixels: the sample is a
        // 4x4 solid image.
        let istc = car
            .blocks
            .iter()
            .filter(|block| block.length > 4)
            .map(|block| &data[block.address as usize..(block.address + block.length) as usize])
            .find(|bytes| bytes.starts_with(b"ISTC"));
        let istc = istc.expect("an ISTC chunk");
        let start = istc
            .windows(4)
            .position(|window| window == b"dmp2")
            .expect("a pixel frame");
        let frame = &istc[start..];
        // A 4x4 image is large enough for the compiler to use the predicted
        // variant (`03`); an encoder here emits the uncompressed one (`01`),
        // which the same tag introduces.
        assert_eq!(frame[4], 0x03, "the sample uses the predicted variant");
        assert_eq!((frame[8], frame[9]), (0x04, 0x00), "width 4, little-endian");
        assert_eq!(
            (frame[10], frame[11]),
            (0x04, 0x00),
            "height 4, little-endian"
        );
    }

    #[test]
    fn a_file_that_is_not_a_bom_is_rejected() {
        Car::parse(b"not a bom").unwrap_err();
        Car::parse(&[]).unwrap_err();
    }

    fn compiled(name: &str) -> Vec<u8> {
        std::fs::read(crate::test_fixtures::fixture("AssetsSample/actool").join(name))
            .unwrap_or_else(|error| panic!("read {name}: {error}"))
    }

    #[test]
    fn an_encoded_rendition_is_the_one_the_compiler_wrote() {
        // `actool` stores a 1x1 and a 2x2 image uncompressed; for those two its
        // chunk and ours have to be the same bytes, not merely similar ones.
        let red = [0x00u8, 0x00, 0xff, 0xff];
        assert_eq!(
            encode_rendition(1, 1, &[red], "sample.png"),
            compiled("1x1.istc")
        );
        assert_eq!(
            encode_rendition(2, 2, &[red; 4], "sample.png"),
            compiled("2x2.istc")
        );
    }

    #[test]
    fn an_encoded_rendition_says_what_it_holds() {
        let green = [0x00u8, 0xff, 0x00, 0xff];
        let chunk = encode_rendition(4, 4, &[green; 16], "sample.png");
        assert_eq!(&chunk[..4], b"ISTC");
        // Little-endian throughout, the prologue included.
        assert_eq!(u32::from_le_bytes(chunk[4..8].try_into().unwrap()), 1);
        assert_eq!(u32::from_le_bytes(chunk[0x0c..0x10].try_into().unwrap()), 4);
        assert_eq!(u32::from_le_bytes(chunk[0x10..0x14].try_into().unwrap()), 4);
        assert!(chunk.windows(4).any(|window| window == b"MLEC"));
        let (width, height, pixels) = pixels_of(&chunk).expect("a frame");
        assert_eq!((width, height), (4, 4));
        assert_eq!(pixels, &[green[0], green[1], green[2], green[3]].repeat(16));
        // The attribute table describes the payload that follows it.
        let table_length = u32::from_le_bytes(chunk[0xa8..0xac].try_into().unwrap()) as usize;
        assert_eq!(table_length, 104);
        assert_eq!(
            0xb8 + table_length,
            chunk.windows(4).position(|w| w == b"MLEC").unwrap()
        );
        let mlec_length = u32::from_le_bytes(chunk[0xb4..0xb8].try_into().unwrap()) as usize;
        assert_eq!(mlec_length, chunk.len() - 0xb8 - table_length);
    }

    #[test]
    fn a_rewritten_archive_still_reads_as_the_same_archive() {
        let data = sample();
        let car = Car::parse(&data).expect("parses");
        let rewritten = car.rewrite(&data, &BTreeMap::new()).expect("rewrites");

        // Every block keeps its bytes, and the table that names the chunks still
        // points at the same ones.
        let again = Car::parse(&rewritten).expect("the rewrite parses");
        assert_eq!(again.header.version, car.header.version);
        assert_eq!(again.header.blocks, car.header.blocks);
        assert_eq!(
            again.header.index_offset as usize + again.header.index_length as usize,
            rewritten.len(),
            "the index reaches the end of the file"
        );
        for index in 0..car.header.blocks as usize {
            let before = car.blocks[index];
            let after = car.block_of(&rewritten, index);
            assert_eq!(
                &data[before.address as usize..(before.address + before.length) as usize],
                after,
                "block {index} changed"
            );
        }
        for (name, block) in &car.variables {
            assert_eq!(
                &data[block.address as usize..(block.address + block.length) as usize],
                again.chunk(&rewritten, name).expect(name),
                "variable {name}"
            );
        }
    }

    #[test]
    fn a_replaced_block_is_the_length_the_table_says() {
        let data = sample();
        let car = Car::parse(&data).expect("parses");
        let rendition = car
            .blocks
            .iter()
            .enumerate()
            .take(car.header.blocks as usize)
            .filter(|(_, block)| {
                block.length > 4 && data[block.address as usize..].starts_with(b"ISTC")
            })
            .map(|(index, _)| index)
            .next()
            .expect("a rendition block");

        let green = [0x00u8, 0xff, 0x00, 0xff];
        let chunk = encode_rendition(4, 4, &[green; 16], "sample.png");
        let mut replacements = BTreeMap::new();
        replacements.insert(rendition, chunk.clone());
        let rewritten = car.rewrite(&data, &replacements).expect("rewrites");

        let again = Car::parse(&rewritten).expect("the rewrite parses");
        assert_eq!(again.block_of(&rewritten, rendition), &*chunk);
        // The table records the new length, so a reader gets the whole chunk.
        assert_eq!(again.blocks[rendition].length as usize, chunk.len());
        assert_eq!(
            again.header.index_offset as usize + again.header.index_length as usize,
            rewritten.len()
        );
    }

    #[test]
    fn the_layout_keeps_its_invariants() {
        let data = sample();
        let car = Car::parse(&data).expect("parses");
        let green = [0x00u8, 0xff, 0x00, 0xff];
        let mut replacements = BTreeMap::new();
        let rendition = car
            .blocks
            .iter()
            .enumerate()
            .take(car.header.blocks as usize)
            .filter(|(_, block)| {
                block.length > 4 && data[block.address as usize..].starts_with(b"ISTC")
            })
            .map(|(index, _)| index)
            .next()
            .expect("a rendition block");
        replacements.insert(
            rendition,
            encode_rendition(4, 4, &[green; 16], "sample.png"),
        );
        let rewritten = car.rewrite(&data, &replacements).expect("rewrites");
        let again = Car::parse(&rewritten).expect("parses");

        let mut previous_end = 0usize;
        for (index, block) in again
            .blocks
            .iter()
            .enumerate()
            .take(again.header.blocks as usize)
            .skip(1)
        {
            let block = *block;
            if block.length == 0 {
                continue;
            }
            assert_eq!(block.address as usize % 16, 0, "block {index} is unaligned");
            assert!(
                block.address as usize >= previous_end,
                "block {index} overlaps the one before it"
            );
            previous_end = (block.address + block.length) as usize;
        }
        assert!((again.header.vars_offset as usize) >= previous_end);
    }
}
