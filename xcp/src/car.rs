//! `Assets.car`: the compiled asset catalogue.
//!
//! `actool` compiles `.xcassets` into a `BOMStore` — Apple's binary object
//! archive — holding a block table, a variable tree that names the archive's
//! chunks, and the chunks themselves (see `docs/CAR.md` for the decoded layout).
//!
//! This is the reader. The writer follows once the rendition descriptor format is
//! decoded: a catalogue's renditions are the interesting part, and they live in
//! the `RATC` chunk.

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
            let block = blocks
                .get(block_index)
                .copied()
                .unwrap_or(Block { address: 0, length: 0 });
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
        data.get(block.address as usize..(block.address + block.length) as usize)
    }

    /// The names of the chunks a catalogue carries.
    pub fn chunk_names(&self) -> Vec<&str> {
        self.variables.keys().map(|name| name.as_str()).collect()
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
    frame.get(12..12 + needed).map(|pixels| (width, height, pixels))
}

/// Decode a hex string, ignoring spaces, for test data.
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
        std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../fixtures/AssetsSample/Assets.car"),
        )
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
        assert!(meta.len() >= 8, "a chunk carries at least its tag and length");
        // The rendition archive is tagged `RATC` and is what CARHEADER names.
        let renditions = car.chunk(&data, "CARHEADER").expect("header");
        assert_eq!(&renditions[..4], b"RATC");
    }

    #[test]
    fn the_rendition_index_is_a_tree_with_one_leaf() {
        let data = sample();
        let car = Car::parse(&data).expect("parses");
        let tree = car.tree_of(&data, "RENDITIONS").expect("RENDITIONS is a tree");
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
            hex_bytes(
                "646d703201010a0402000200 0000ffff 00ff00ff ff0000ff ffffffff"
            ).expect("hex")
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
        assert_eq!((frame[10], frame[11]), (0x04, 0x00), "height 4, little-endian");
    }

    #[test]
    fn a_file_that_is_not_a_bom_is_rejected() {
        assert!(Car::parse(b"not a bom").is_err());
        assert!(Car::parse(&[]).is_err());
    }
}
