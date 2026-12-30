//! Writing a whole `Assets.car`.
//!
//! The blocks, their order and their contents follow what `actool` writes for
//! the same catalogue; `docs/CAR.md` has the layout. One thing differs by design:
//! the 16-bit identifier that ties a name to its renditions. `actool` hashes the
//! name for it, and nothing needs that hash, because a reader only follows the
//! identifier from one table to the other. Here the assets are numbered, so no two
//! names can share one.

use std::collections::BTreeMap;

use unicode_normalization::UnicodeNormalization;

use super::catalog;

/// An asset an app can ask for by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    /// An image set, a data set, a sprite atlas, a symbol set and a colour set of the same
    /// name are one asset. The first [`Part`] of it says what the asset is.
    pub renditions: Vec<(Variant, Vec<u8>)>,
}

impl Asset {
    /// Whether there is one for this case.
    pub fn has(&self, variant: Variant) -> bool {
        self.renditions.iter().any(|(own, _)| *own == variant)
    }
}

/// What a rendition is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    /// Also the file of a data set.
    #[default]
    Image,
    /// The file of a drawing that the system may draw itself.
    Vector,
    Icon,
    /// The sizes an icon has, beside its images.
    IconSizes,
    /// The images of a sprite atlas in one picture.
    Atlas,
    /// The names of the images in a sprite atlas.
    AtlasNames,
    /// One drawing of a symbol, for one weight and size.
    Glyph,
    Color,
}

impl Part {
    /// The numbers of the element and the part that it is filed under.
    fn numbers(self) -> [u16; 2] {
        match self {
            Self::Image => [85, 181],
            Self::Vector => [85, 42],
            Self::Icon => [85, 220],
            Self::IconSizes => [85, 218],
            Self::Atlas => [9, 181],
            Self::AtlasNames => [9, 127],
            Self::Glyph => [85, 59],
            Self::Color => [85, 217],
        }
    }
}

/// The look of the system that a rendition is for, as the format numbers it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Appearance {
    #[default]
    Any = 0,
    Dark = 1,
    HighContrast = 2,
    HighContrastDark = 3,
    Light = 4,
    HighContrastLight = 5,
    /// Only for an app icon.
    Tinted = 10,
}

impl Appearance {
    const ALL: [(Self, &str); 7] = [
        (Self::Any, "UIAppearanceAny"),
        (Self::Dark, "UIAppearanceDark"),
        (Self::HighContrast, "UIAppearanceHighContrastAny"),
        (Self::HighContrastDark, "UIAppearanceHighContrastDark"),
        (Self::Light, "UIAppearanceLight"),
        (Self::HighContrastLight, "UIAppearanceHighContrastLight"),
        (Self::Tinted, "ISAppearanceTintable"),
    ];
}

/// The direction of the language that a drawing is for, as the format numbers it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Direction {
    #[default]
    Any = 0,
    RightToLeft = 4,
    LeftToRight = 5,
}

/// Which case a rendition is for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Variant {
    pub part: Part,
    pub appearance: Appearance,
    /// Only for a screen that shows Display P3.
    pub display_p3: bool,
    pub scale: u16,
    /// 0 for any device, then iPhone, iPad, and on as `actool` numbers them.
    pub idiom: u16,
    /// Which of an icon's sizes this is, from 1. 0 in anything else.
    pub icon_index: u16,
    /// Which of the pictures of a sprite atlas this is, from 0.
    pub page: u16,
    /// The weight and the size of a symbol, from 1. 0 in anything else.
    pub glyph_weight: u16,
    pub glyph_size: u16,
    pub direction: Direction,
}

const APPEARANCE: u32 = 7;
const LOCALIZATION: u32 = 13;
const SCALE: u32 = 12;
const IDIOM: u32 = 15;
const SUBTYPE: u32 = 16;
const ICON_INDEX: u32 = 9;
const PAGE: u32 = 8;
const GAMUT: u32 = 24;
const DEPLOYMENT_TARGET: u32 = 25;
const GLYPH_WEIGHT: u32 = 26;
const GLYPH_SIZE: u32 = 27;
const DIRECTION: u32 = 4;
const IDENTIFIER: u32 = 17;
const ELEMENT: u32 = 1;
const PART: u32 = 2;

/// The oldest system that a symbol is for, which `actool` numbers the same for each one.
const GLYPH_TARGET: u16 = 5;

/// The version of the format, as the tool that defines it numbers itself.
const CORE_UI: (u32, &str) = (1011, "@(#)PROGRAM:CoreUI  PROJECT:CoreUI-1011.4 [LAR]");

/// Who wrote the file.
const TOOL: &str = concat!("paron ", env!("CARGO_PKG_VERSION"));

/// The identifier of each asset, by its name. The names have to differ.
pub fn identifiers<'a>(
    names: impl ExactSizeIterator<Item = &'a str>,
) -> Result<BTreeMap<&'a str, u16>, String> {
    if names.len() > usize::from(u16::MAX) {
        return Err(format!(
            "{} assets are more than a catalogue can hold",
            names.len()
        ));
    }
    let mut names: Vec<&str> = names.collect();
    names.sort_unstable();
    Ok(names.into_iter().zip(1..).collect())
}

/// The attributes that lead from one rendition to the one of the asset `identifier` for
/// `variant`, in the order `actool` writes them, with a zero after them.
pub fn reference(identifier: u16, variant: Variant) -> Vec<u16> {
    let always = [ELEMENT, PART, SCALE, IDENTIFIER];
    let written = [
        ELEMENT, PART, DIRECTION, PAGE, SCALE, IDENTIFIER, APPEARANCE, IDIOM,
    ];
    let mut out: Vec<u16> = written
        .into_iter()
        .map(|id| (id, attribute(id, variant, identifier)))
        .filter(|(id, value)| *value != 0 || always.contains(id))
        .flat_map(|(id, value)| [id as u16, value])
        .collect();
    out.extend([0, 0]);
    out
}

/// Write a catalogue holding `assets`, whose names have to differ, for an app that
/// runs on `minimum_os` and later.
pub fn write(assets: &[Asset], minimum_os: &str) -> Result<Vec<u8>, String> {
    let identifiers = identifiers(assets.iter().map(|asset| asset.name.as_str()))?;
    let numbered = || {
        let assets = assets.iter();
        assets.map(|asset| (identifiers[asset.name.as_str()], asset))
    };
    let variants: Vec<Variant> = assets
        .iter()
        .flat_map(|asset| asset.renditions.iter().map(|(variant, _)| *variant))
        .collect();

    // The attributes a key is made of, in the order it lists them.
    let has_glyphs = variants.iter().any(|variant| variant.part == Part::Glyph);
    let mut format = vec![APPEARANCE, LOCALIZATION, SCALE, IDIOM, SUBTYPE];
    if has_glyphs {
        format.extend([GLYPH_WEIGHT, GLYPH_SIZE]);
    }
    if variants.iter().any(|variant| variant.icon_index > 0) {
        format.push(ICON_INDEX);
    }
    if variants.iter().any(|variant| variant.page > 0) {
        format.push(PAGE);
    }
    if has_glyphs {
        format.push(DEPLOYMENT_TARGET);
    }
    if variants.iter().any(|variant| variant.display_p3) {
        format.push(GAMUT);
    }
    if variants
        .iter()
        .any(|variant| variant.direction != Direction::Any)
    {
        format.push(DIRECTION);
    }
    format.extend([IDENTIFIER, ELEMENT, PART]);

    let renditions: Vec<Entry> = numbered()
        .flat_map(|(identifier, asset)| {
            let format = &format;
            asset.renditions.iter().map(move |(variant, chunk)| Entry {
                key: format
                    .iter()
                    .flat_map(|&id| attribute(id, *variant, identifier).to_le_bytes())
                    .collect(),
                value: chunk.clone(),
            })
        })
        .collect();
    let names = numbered().map(|(identifier, asset)| {
        let mut parts = asset.renditions.iter().map(|(variant, _)| variant.part);
        let first = parts.clone().min().unwrap_or_default();
        let [element, part] = first.numbers();
        let mut attributes = vec![(ELEMENT, element)];
        // An atlas has parts of two kinds.
        if first != Part::Atlas {
            attributes.push((PART, part));
        }
        attributes.push((IDENTIFIER, identifier));
        if parts.any(|part| part == Part::Glyph) {
            attributes.push((DEPLOYMENT_TARGET, GLYPH_TARGET));
        }
        let mut value = vec![0, 0, attributes.len() as u16];
        value.extend(
            attributes
                .iter()
                .flat_map(|&(id, value)| [id as u16, value]),
        );
        Entry {
            // iOS looks for the name in this form, whatever the app writes.
            key: asset.name.nfd().collect::<String>().into_bytes(),
            value: shorts(&value),
        }
    });
    let appearances = Appearance::ALL
        .into_iter()
        .filter(|(appearance, _)| {
            let used = variants
                .iter()
                .any(|variant| variant.appearance == *appearance);
            used || *appearance == Appearance::Any
        })
        .map(|(appearance, name)| Entry {
            key: name.as_bytes().to_vec(),
            value: shorts(&[appearance as u16]),
        })
        .collect();
    // For each asset, a mask of the values each attribute takes among its
    // renditions, or all ones for an attribute that is not chosen by the device.
    let masks = numbered().map(|(identifier, asset)| {
        let mut words = vec![1, 0, (format.len() as u32 + 1) * 4, format.len() as u32];
        words.extend(format.iter().map(|&id| match id {
            APPEARANCE | IDENTIFIER | ELEMENT | PART => u32::MAX,
            _ => asset.renditions.iter().fold(0, |mask, (variant, _)| {
                let bit = 1u32.checked_shl(attribute(id, *variant, identifier).into());
                bit.map_or(u32::MAX, |bit| mask | bit)
            }),
        }));
        Entry {
            key: u32::from(identifier).to_be_bytes().to_vec(),
            value: longs(&words),
        }
    });

    let mut store = Store::default();
    let header = car_header(renditions.len() as u32);
    store.add_named("CARHEADER", header);
    let renditions_tree = store.reserve_tree("RENDITIONS");
    let names_tree = store.reserve_tree("FACETKEYS");
    // With only the picture that an icon has for the App Store, `actool` does not write the list.
    if variants.iter().any(|it| it.idiom != catalog::MARKETING) {
        let appearances_tree = store.reserve_tree("APPEARANCEKEYS");
        store.fill_tree(appearances_tree, appearances, KeyPlace::Block);
    }
    store.fill_tree(names_tree, names.collect(), KeyPlace::Block);
    let mut key_format = vec![u32::from_le_bytes(*b"tmfk"), 0, format.len() as u32];
    key_format.extend(&format);
    store.add_named("KEYFORMAT", longs(&key_format));
    store.fill_tree(renditions_tree, renditions, KeyPlace::Block);
    store.add_named("EXTENDED_METADATA", metadata(minimum_os));
    let masks_tree = store.reserve_tree("BITMAPKEYS");
    store.fill_tree(masks_tree, masks.collect(), KeyPlace::Inline);
    Ok(store.to_bytes())
}

fn attribute(id: u32, variant: Variant, identifier: u16) -> u16 {
    match id {
        APPEARANCE => variant.appearance as u16,
        SCALE => variant.scale,
        IDIOM => variant.idiom,
        ICON_INDEX => variant.icon_index,
        IDENTIFIER => identifier,
        ELEMENT => variant.part.numbers()[0],
        PART => variant.part.numbers()[1],
        PAGE => variant.page,
        GAMUT => variant.display_p3.into(),
        GLYPH_WEIGHT => variant.glyph_weight,
        GLYPH_SIZE => variant.glyph_size,
        DEPLOYMENT_TARGET if variant.part == Part::Glyph => GLYPH_TARGET,
        DIRECTION => variant.direction as u16,
        // Language and screen size, which nothing here depends on.
        _ => 0,
    }
}

fn car_header(renditions: u32) -> Vec<u8> {
    let mut out = b"RATC".to_vec();
    // The format's version, the storage version, no timestamp, the count.
    out.extend(longs(&[CORE_UI.0, 17, 0, renditions]));
    put_text(&mut out, CORE_UI.1, 128);
    put_text(&mut out, TOOL, 256);
    // No unique identifier and no checksum; then the versions of the schema, the
    // colour space, and the way keys are read.
    out.extend(longs(&[0, 0, 0, 0, 0, 2, 1, 2]));
    out
}

fn metadata(minimum_os: &str) -> Vec<u8> {
    let mut out = b"META".to_vec();
    for text in ["", minimum_os, "ios", TOOL] {
        put_text(&mut out, text, 256);
    }
    out
}

/// Append `text`, cut to leave room for the zero that ends it.
fn put_text(out: &mut Vec<u8>, text: &str, room: usize) {
    let end = out.len() + room;
    out.extend_from_slice(&text.as_bytes()[..text.len().min(room - 1)]);
    out.resize(end, 0);
}

fn shorts(values: &[u16]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

fn longs(values: &[u32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

// ---- The container ----

struct Entry {
    key: Vec<u8>,
    value: Vec<u8>,
}

/// Where a tree keeps its keys.
#[derive(Clone, Copy, PartialEq, Eq)]
enum KeyPlace {
    /// In blocks of their own.
    Block,
    /// In the entry, as a four-byte number.
    Inline,
}

/// A tree whose place in the block table is taken, but whose content is not known.
#[derive(Clone, Copy)]
struct TreePlace(u32);

/// The blocks of an archive, the null one left out, and the names of some.
#[derive(Default)]
struct Store {
    blocks: Vec<Vec<u8>>,
    names: Vec<(&'static str, u32)>,
}

impl Store {
    /// Add a block and give its index.
    fn add(&mut self, block: Vec<u8>) -> u32 {
        self.blocks.push(block);
        self.blocks.len() as u32
    }

    fn add_named(&mut self, name: &'static str, block: Vec<u8>) {
        let index = self.add(block);
        self.names.push((name, index));
    }

    /// Take the two blocks every tree has, its head and its first leaf.
    fn reserve_tree(&mut self, name: &'static str) -> TreePlace {
        self.add_named(name, Vec::new());
        let head = self.blocks.len() as u32;
        self.add(Vec::new());
        TreePlace(head)
    }

    /// Write a tree of `entries`, in the order of their keys.
    fn fill_tree(&mut self, TreePlace(head): TreePlace, mut entries: Vec<Entry>, place: KeyPlace) {
        entries.sort_by(|a, b| a.key.cmp(&b.key));
        // Half of what fits in a page, which is how full `actool` leaves one.
        let (page, capacity) = match place {
            KeyPlace::Block => (4096, 256),
            KeyPlace::Inline => (1024, 64),
        };
        // Keys of one length are repeated at the end of each page, and the head
        // gives the length. The system reads that copy: a tree without it, or with
        // another key in it, finds nothing.
        let key_length = match entries.as_slice() {
            _ if place == KeyPlace::Inline => Some(0),
            [first, rest @ ..] if rest.iter().all(|e| e.key.len() == first.key.len()) => {
                Some(first.key.len() as u32)
            }
            _ => None,
        };
        let shape = PageShape {
            size: page,
            repeats_keys: place == KeyPlace::Block && key_length.is_some(),
        };

        let count = entries.len() as u32;
        let mut leaf: Vec<Path> = entries
            .into_iter()
            .map(|entry| {
                let reference = match place {
                    KeyPlace::Block => self.add(entry.key.clone()),
                    KeyPlace::Inline => u32::from_be_bytes(
                        *entry.key.first_chunk().expect("an inline key is a number"),
                    ),
                };
                Path {
                    child: self.add(entry.value),
                    reference,
                    key: entry.key,
                }
            })
            .collect();

        // The leaves, linked to each other, then pages of pages until one is left.
        let mut first = Some(head + 1);
        let mut is_leaf = true;
        let root = loop {
            let pages: Vec<&[Path]> = if leaf.is_empty() {
                vec![&[]]
            } else {
                leaf.chunks(capacity).collect()
            };
            let indices: Vec<u32> = pages
                .iter()
                .map(|_| first.take().unwrap_or_else(|| self.add(Vec::new())))
                .collect();
            let mut above = Vec::new();
            for (number, paths) in pages.iter().enumerate() {
                let link = |number: Option<usize>| {
                    let linked = number.filter(|_| is_leaf).and_then(|n| indices.get(n));
                    linked.copied().unwrap_or(0)
                };
                let links = [link(Some(number + 1)), link(number.checked_sub(1))];
                self.blocks[indices[number] as usize - 1] = shape.page(is_leaf, links, paths);
                // The page above names each page by the last key in it.
                if let Some(last) = paths.last() {
                    above.push(Path {
                        child: indices[number],
                        ..last.clone()
                    });
                }
            }
            if let [root] = indices[..] {
                break root;
            }
            leaf = above;
            is_leaf = false;
        };

        let mut block = b"tree".to_vec();
        for number in [1, root, page as u32, count] {
            block.extend_from_slice(&number.to_be_bytes());
        }
        block.push(u8::from(place == KeyPlace::Inline));
        block.extend_from_slice(&key_length.unwrap_or(u32::MAX).to_be_bytes());
        block.extend_from_slice(&[0; 4]);
        self.blocks[head as usize - 1] = block;
    }

    fn to_bytes(&self) -> Vec<u8> {
        let mut names = (self.names.len() as u32).to_be_bytes().to_vec();
        for (name, index) in &self.names {
            names.extend_from_slice(&index.to_be_bytes());
            names.push(name.len() as u8);
            names.extend_from_slice(name.as_bytes());
        }
        let mut contents: Vec<&[u8]> = vec![&[]];
        contents.extend(self.blocks.iter().map(Vec::as_slice));
        super::car::lay_out(&contents, &names)
    }
}

/// An entry of a page: what it leads to, the key as the entry holds it, and the
/// key itself.
#[derive(Clone)]
struct Path {
    child: u32,
    reference: u32,
    key: Vec<u8>,
}

struct PageShape {
    size: usize,
    repeats_keys: bool,
}

impl PageShape {
    fn page(&self, is_leaf: bool, links: [u32; 2], paths: &[Path]) -> Vec<u8> {
        // A page of pages has no key for the last one: everything past the keys
        // before it is there.
        let (keyed, last) = match paths.split_last() {
            Some((last, keyed)) if !is_leaf => (keyed, last.child),
            _ => (paths, 0),
        };
        let mut out = u16::from(is_leaf).to_be_bytes().to_vec();
        out.extend_from_slice(&(keyed.len() as u16).to_be_bytes());
        for link in links {
            out.extend_from_slice(&link.to_be_bytes());
        }
        for path in keyed {
            out.extend_from_slice(&path.child.to_be_bytes());
            out.extend_from_slice(&path.reference.to_be_bytes());
        }
        out.extend_from_slice(&last.to_be_bytes());
        let mut size = self.size;
        if self.repeats_keys {
            for path in keyed {
                out.extend_from_slice(&path.key);
                size += path.key.len();
            }
        }
        out.resize(size, 0);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::car::Car;
    use crate::assets::rendition::{Intent, Origin, bitmap};

    fn image(name: &str, variant: Variant) -> Asset {
        let blue = [255, 0, 0, 255];
        Asset {
            name: name.to_string(),
            renditions: vec![(
                variant,
                bitmap(
                    4,
                    4,
                    &[blue; 16],
                    Intent::Automatic,
                    Origin::default(),
                    1,
                    "sample.png",
                ),
            )],
        }
    }

    const ONCE: Variant = Variant {
        part: Part::Image,
        appearance: Appearance::Any,
        display_p3: false,
        scale: 1,
        idiom: 0,
        icon_index: 0,
        page: 0,
        glyph_weight: 0,
        glyph_size: 0,
        direction: Direction::Any,
    };

    /// The mask of the values an attribute has is a word of 32 bits.
    #[test]
    fn an_atlas_can_have_many_pages() {
        let mut atlas = image("Sprites", ONCE);
        let chunk = atlas.renditions[0].1.clone();
        let page = |page| Variant { page, ..ONCE };
        atlas.renditions = (0..40).map(|it| (page(it), chunk.clone())).collect();
        let data = write(&[atlas], "17.0").unwrap();
        let car = Car::parse(&data).unwrap();
        assert_eq!(entries(&car, &data, "RENDITIONS").len(), 40);
    }

    /// Follow a tree from its head to every entry: the key and value of each, with
    /// an inline key as its four bytes.
    fn entries(car: &Car, data: &[u8], name: &str) -> Vec<(Vec<u8>, Vec<u8>)> {
        let tree = car.tree_of(data, name).expect(name);
        let inline = car.chunk(data, name).unwrap()[20] == 1;
        let mut page = tree.child;
        // Down the last child of each page of pages, then back along the leaves.
        loop {
            let leaf = car.leaf(data, page as usize).expect("a page");
            if leaf.is_leaf {
                assert_eq!(leaf.forward, 0, "the last leaf");
                break;
            }
            let at = leaf.payload_offset;
            let block = car.block_of(data, page as usize);
            page = u32::from_be_bytes(block[at..at + 4].try_into().unwrap());
        }
        let mut out = Vec::new();
        while page != 0 {
            let leaf = car.leaf(data, page as usize).expect("a leaf");
            for (value, key) in leaf.indices.iter().rev() {
                let key = if inline {
                    key.to_be_bytes().to_vec()
                } else {
                    car.block_of(data, *key as usize).to_vec()
                };
                out.push((key, car.block_of(data, *value as usize).to_vec()));
            }
            page = leaf.backward;
        }
        out.reverse();
        assert_eq!(out.len(), tree.paths as usize);
        assert!(out.is_sorted_by(|a, b| a.0 < b.0), "{name} is in key order");
        out
    }

    #[test]
    fn a_catalogue_is_the_one_the_compiler_writes_but_for_the_identifier() {
        let theirs = std::fs::read(crate::test_fixtures::fixture("AssetsSample/Assets.car"))
            .expect("read the catalogue actool compiled");
        let ours = write(&[image("Sample", ONCE)], "17.0").expect("writes");
        let (a, b) = (Car::parse(&theirs).unwrap(), Car::parse(&ours).unwrap());
        assert_eq!(b.header.blocks, a.header.blocks);

        for index in 1..=a.header.blocks as usize {
            let theirs = a.block_of(&theirs, index).to_vec();
            let ours = b.block_of(&ours, index);
            let mut expected = theirs.clone();
            let mut patch = |at: usize, new: &[u8]| {
                expected[at..at + new.len()].copy_from_slice(new);
            };
            match index {
                // The tool's name.
                1 => patch(148, &ours[148..404]),
                15 => patch(772, &ours[772..1028]),
                // `actool` files `Sample` under 0x2048, and here it is asset 1.
                3 => patch(34, &[1, 0]),
                11 => patch(16, &[1, 0]),
                13 => patch(10, &[1, 0]),
                17 => patch(16, &[0, 0, 0, 1]),
                // The pixels, which it predicts: `rendition` has a test for those.
                14 => {
                    assert_eq!(ours[..180], expected[..180]);
                    continue;
                }
                _ => {}
            }
            assert_eq!(ours, expected, "block {index}");
        }
        let names = |car: &Car, data: &[u8]| {
            let start = car.header.vars_offset as usize;
            data[start..start + car.header.vars_length as usize].to_vec()
        };
        assert_eq!(names(&b, &ours), names(&a, &theirs));
    }

    #[test]
    fn a_name_leads_to_its_renditions() {
        let assets = [
            image(
                "Moon",
                Variant {
                    appearance: Appearance::Dark,
                    ..ONCE
                },
            ),
            image("Sun", Variant { idiom: 2, ..ONCE }),
        ];
        let data = write(&assets, "17.0").expect("writes");
        let car = Car::parse(&data).unwrap();
        let names = entries(&car, &data, "FACETKEYS");
        let renditions = entries(&car, &data, "RENDITIONS");
        let masks = entries(&car, &data, "BITMAPKEYS");
        for (name, tokens) in [
            ("Moon", [1, 0, 1, 0, 0, 1, 85, 181]),
            ("Sun", [0, 0, 1, 2, 0, 2, 85, 181]),
        ] {
            let identifier = &tokens[5..6];
            let (_, facet) = names
                .iter()
                .find(|(key, _)| key == name.as_bytes())
                .expect(name);
            assert_eq!(facet[16..18], shorts(identifier));
            assert!(renditions.iter().any(|(key, _)| *key == shorts(&tokens)));
        }
        // The devices each comes for: any, and iPad.
        assert_eq!(masks[0].1[28..32], longs(&[1]));
        assert_eq!(masks[1].1[28..32], longs(&[4]));
        let appearances = entries(&car, &data, "APPEARANCEKEYS");
        assert_eq!(appearances[1].0, b"UIAppearanceDark");
    }

    #[test]
    fn an_atlas_is_found_by_its_element() {
        let page = Variant {
            part: Part::Atlas,
            page: 1,
            ..ONCE
        };
        let dark = Variant {
            appearance: Appearance::Dark,
            idiom: 2,
            ..page
        };
        assert_eq!(
            reference(7, dark),
            [1, 9, 2, 181, 8, 1, 12, 1, 17, 7, 7, 1, 15, 2, 0, 0]
        );
        let left = Variant {
            direction: Direction::LeftToRight,
            ..ONCE
        };
        assert_eq!(
            reference(7, left),
            [1, 85, 2, 181, 4, 5, 12, 1, 17, 7, 0, 0]
        );
        let atlas = Asset {
            name: "Sprites".to_string(),
            renditions: vec![(page, vec![0; 4])],
        };
        let mut both = image("Star", ONCE);
        both.renditions.insert(0, (page, vec![0; 4]));
        let data = write(&[atlas, both], "17.0").expect("writes");
        let car = Car::parse(&data).unwrap();
        let format = [7, 13, 12, 15, 16, 8, 17, 1, 2];
        assert_eq!(car.chunk(&data, "KEYFORMAT").unwrap()[12..], longs(&format));
        let names = entries(&car, &data, "FACETKEYS");
        // An image is stronger than an atlas of the same name.
        assert_eq!(names[0].1, shorts(&[0, 0, 2, 1, 9, 17, 1]));
        assert_eq!(names[1].1, shorts(&[0, 0, 3, 1, 85, 2, 181, 17, 2]));
    }

    #[test]
    fn a_symbol_has_its_weight_and_size_in_its_key() {
        let glyph = Variant {
            part: Part::Glyph,
            glyph_weight: 4,
            glyph_size: 2,
            ..ONCE
        };
        let mut both = image("Star", ONCE);
        both.renditions.push((glyph, vec![0; 4]));
        let turned = Variant {
            direction: Direction::RightToLeft,
            ..glyph
        };
        let assets = [
            Asset {
                name: "Leaf".to_string(),
                renditions: vec![(turned, vec![0; 4])],
            },
            both,
        ];
        let data = write(&assets, "17.0").expect("writes");
        let car = Car::parse(&data).unwrap();
        // The order and the numbers are the ones of `actool`.
        let format = [7, 13, 12, 15, 16, 26, 27, 25, 4, 17, 1, 2];
        assert_eq!(car.chunk(&data, "KEYFORMAT").unwrap()[12..], longs(&format));
        let renditions: Vec<_> = entries(&car, &data, "RENDITIONS")
            .into_iter()
            .map(|(key, _)| key)
            .collect();
        let expected = [
            [0, 0, 1, 0, 0, 0, 0, 0, 0, 2, 85, 181],
            [0, 0, 1, 0, 0, 4, 2, 5, 0, 2, 85, 59],
            [0, 0, 1, 0, 0, 4, 2, 5, 4, 1, 85, 59],
        ];
        for key in expected {
            assert!(renditions.contains(&shorts(&key)), "{key:?}");
        }
        assert_eq!(renditions.len(), expected.len());
        let names: Vec<_> = entries(&car, &data, "FACETKEYS")
            .into_iter()
            .map(|(_, value)| value)
            .collect();
        assert_eq!(
            names,
            [
                shorts(&[0, 0, 4, 1, 85, 2, 59, 17, 1, 25, 5]),
                shorts(&[0, 0, 4, 1, 85, 2, 181, 17, 2, 25, 5]),
            ]
        );
    }

    #[test]
    fn an_accent_in_a_name_is_a_character_of_its_own() {
        let data = write(&[image("caf\u{e9}", ONCE)], "17.0").expect("writes");
        let car = Car::parse(&data).unwrap();
        let names = entries(&car, &data, "FACETKEYS");
        assert_eq!(names[0].0, "cafe\u{301}".as_bytes());
    }

    #[test]
    fn a_large_catalogue_spreads_over_many_pages() {
        // Enough for a page of pages in every tree, and more than one level of
        // them in the one with the smallest pages.
        let assets: Vec<Asset> = (0..5000)
            .map(|number| Asset {
                name: format!("Image {number}"),
                renditions: vec![(ONCE, vec![0; 4])],
            })
            .collect();
        let data = write(&assets, "17.0").expect("writes");
        let car = Car::parse(&data).unwrap();
        for name in ["FACETKEYS", "RENDITIONS", "BITMAPKEYS"] {
            assert_eq!(entries(&car, &data, name).len(), 5000);
        }
    }

    #[test]
    fn a_catalogue_that_cannot_number_its_assets_is_refused() {
        let empty = Asset {
            name: String::new(),
            renditions: Vec::new(),
        };
        write(&vec![empty; 65536], "17.0").unwrap_err();
    }
}
