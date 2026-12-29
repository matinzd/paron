//! `Assets.car`: the compiled asset catalogue.
//!
//! `actool` compiles `.xcassets` into a `BOMStore` — Apple's binary object
//! archive — holding a block table, a variable tree that names the archive's
//! chunks, and the chunks themselves (see `docs/CAR.md` for the decoded layout).
//!
//! This reads a catalogue and writes an archive back out ([`Car::rewrite`]).
//! [`car_writer`](super::car_writer) writes a new one.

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
    pub fn rewrite(
        &self,
        data: &[u8],
        replacements: &BTreeMap<usize, Vec<u8>>,
    ) -> Result<Vec<u8>, String> {
        // The header does not count the null block the table starts with.
        let used = (self.header.blocks as usize + 1).min(self.blocks.len());
        if used < self.header.blocks as usize {
            return Err("the block table is shorter than the header says".to_string());
        }
        let mut contents: Vec<&[u8]> = Vec::with_capacity(used);
        for (index, block) in self.blocks[..used].iter().enumerate() {
            let start = block.address as usize;
            contents.push(match replacements.get(&index) {
                Some(replacement) => replacement,
                None if block.length == 0 => &[],
                None => data
                    .get(start..start + block.length as usize)
                    .ok_or_else(|| format!("block {index} runs past the file"))?,
            });
        }
        let start = self.header.vars_offset as usize;
        let names = data
            .get(start..start + self.header.vars_length as usize)
            .ok_or("the variable table runs past the file")?;
        Ok(lay_out(&contents, names))
    }
}

/// Lay an archive out from its blocks, the null one first, and its variable table.
///
/// The layout follows the compiler's: a 32-byte header, the first block at 512,
/// every block on a 16-byte boundary, then the variable table, then the block
/// index.
pub(super) fn lay_out(contents: &[&[u8]], names: &[u8]) -> Vec<u8> {
    const FIRST_BLOCK: usize = 512;
    const ALIGN: usize = 16;

    // The compiler makes room for 256 blocks, and for more when it needs it.
    let capacity = contents.len().max(256);
    let mut out = vec![0; FIRST_BLOCK];
    let mut index = (capacity as u32).to_be_bytes().to_vec();
    for bytes in contents {
        out.resize(out.len().next_multiple_of(ALIGN), 0);
        let address = if bytes.is_empty() { 0 } else { out.len() };
        index.extend_from_slice(&(address as u32).to_be_bytes());
        index.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
        out.extend_from_slice(bytes);
    }
    // The rest of the table, the free list, which is empty, and what the compiler
    // leaves after it.
    index.resize(4 + capacity * 8 + 4 + 16, 0);

    out.resize(out.len().next_multiple_of(ALIGN), 0);
    let names_offset = out.len();
    out.extend_from_slice(names);
    out.resize(out.len().next_multiple_of(ALIGN), 0);
    let index_offset = out.len();
    out.extend_from_slice(&index);

    out[..8].copy_from_slice(b"BOMStore");
    let header = [
        1,
        contents.len() - 1,
        index_offset,
        index.len(),
        names_offset,
        names.len(),
    ];
    for (field, number) in out[8..32].as_chunks_mut().0.iter_mut().zip(header) {
        *field = (number as u32).to_be_bytes();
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
    frame
        .get(12..12 + needed)
        .map(|pixels| (width, height, pixels))
}

fn be32(data: &[u8], offset: usize) -> Result<u32, String> {
    let bytes = data
        .get(offset..offset + 4)
        .ok_or_else(|| format!("truncated at {offset}"))?;
    Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// The names of what is in a catalogue.
#[cfg(test)]
pub(crate) fn names(data: &[u8]) -> Vec<String> {
    let car = Car::parse(data).unwrap();
    let names = car.tree_of(data, "FACETKEYS").unwrap();
    let leaf = car.leaf(data, names.child as usize).unwrap();
    let names = leaf.indices.iter().map(|(_, key)| {
        let name = car.block_of(data, *key as usize).to_vec();
        String::from_utf8(name).unwrap()
    });
    names.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::rendition::{Intent, Origin, bitmap};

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
        // variant (`03`).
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
        for index in 0..=car.header.blocks as usize {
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
        let chunk = bitmap(
            4,
            4,
            &[green; 16],
            Intent::Automatic,
            Origin::default(),
            1,
            "sample.png",
        );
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
            bitmap(
                4,
                4,
                &[green; 16],
                Intent::Automatic,
                Origin::default(),
                1,
                "sample.png",
            ),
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
