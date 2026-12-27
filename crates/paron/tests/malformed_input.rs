//! Truncated and adversarial input to every reader of an on-disk format.
//!
//! These files come from other tools and other people. A reader may refuse one,
//! but it may not panic, overflow the stack or ask for memory the file does not
//! justify: any of those ends the process in the middle of a build.

use std::path::{Path, PathBuf};

use paron::assets::car::Car;
use paron::formats::json::{self, Json};
use paron::formats::plist::{Plist, PlistDict};
use paron::formats::{bplist, heif, jpeg, plist, png, xml, xmlplist};
use paron::ib::nib::Nib;
use paron::ib::storyboard;
use vector::Drawing;
use vector::symbol::Symbol;

/// Deep enough to overflow a test thread's stack in a reader that recurses
/// without a limit.
const DEEP: usize = 200_000;

fn fixture(relative_path: impl AsRef<Path>) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(relative_path);
    std::fs::read(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("the fixture is UTF-8")
}

/// Every damaged copy of `original` this file tries: each byte replaced by the
/// values that sit on a boundary, then runs of bytes overwritten by a fixed
/// pseudo-random sequence, so a failure is the same failure every time.
fn damaged(original: &[u8], mut check: impl FnMut(&[u8])) {
    let mut copy = original.to_vec();
    // A large fixture is sampled; a small one is covered completely.
    let step = (original.len() / 1024).max(1);
    for index in (0..original.len()).step_by(step) {
        for value in [0x00, 0x01, 0x7f, 0x80, 0xff] {
            copy[index] = value;
            check(&copy);
        }
        copy[index] = original[index];
    }
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state as usize
    };
    for _ in 0..2000 {
        let mut copy = original.to_vec();
        for _ in 0..=next() % 8 {
            let at = next() % copy.len();
            copy[at] = next() as u8;
        }
        check(&copy);
    }
}

fn entry<'a>(value: &'a Plist, key: &str) -> &'a Plist {
    match value {
        Plist::Dict(dict) => dict.get(key).unwrap_or_else(|| panic!("no {key}")),
        other => panic!("not a dictionary: {other:?}"),
    }
}

// ---- Old-style property lists ----

const PROJECT: &str = "HelloFrameworks/HelloFrameworks.xcodeproj/project.pbxproj";

#[test]
fn plist_refuses_every_truncation() {
    let whole = fixture(PROJECT);
    let end = whole.iter().rposition(|byte| *byte == b'}').unwrap();
    plist::parse(&whole).expect("the whole file parses");
    // A comment comes first, whose opening slash alone is a valid bare string.
    let start = whole.iter().position(|byte| *byte == b'{').unwrap();
    for cut in start..=end {
        assert!(plist::parse(&whole[..cut]).is_err(), "accepted {cut} bytes");
    }
}

#[test]
fn plist_survives_damage() {
    damaged(&fixture(PROJECT), |bytes| drop(plist::parse(bytes)));
}

#[test]
fn plist_refuses_nesting_without_end() {
    for open in ["(", "{a=", "{a=("] {
        plist::parse(open.repeat(DEEP).as_bytes()).unwrap_err();
    }
}

#[test]
fn plist_refuses_what_follows_the_document() {
    plist::parse(b"{ a = 1; } trailing").unwrap_err();
    plist::parse(b"{ a = 1; } }").unwrap_err();
    plist::parse(b"{ a = 1; }; // the end\n").expect("a comment may follow");
}

#[test]
fn plist_reads_text_that_is_not_ascii() {
    let value = plist::parse("{ \"Café ☕\" = 日本.swift; }".as_bytes()).unwrap();
    assert_eq!(entry(&value, "Café ☕").as_str_value(), Some("日本.swift"));
    // The escapes Xcode's older writers used for the same thing.
    let value = plist::parse(br#"{ a = "caf\U00e9 \U2615 \101"; }"#).unwrap();
    assert_eq!(entry(&value, "a").as_str_value(), Some("café ☕ A"));
}

#[test]
fn plist_reads_data_written_in_groups() {
    // `<0a0b0c0d 0e0f>`: the space is part of how data is written, not the end
    // of the value.
    let value = plist::parse(b"{ a = <0a0b0c0d 0e0f>; b = (<01 02>, x); }").unwrap();
    assert_eq!(entry(&value, "a").as_str_value(), Some("<0a0b0c0d0e0f>"));
    assert!(matches!(entry(&value, "b"), Plist::Array(items) if items.len() == 2));
    plist::parse(b"{ a = <0a0b").unwrap_err();
    plist::parse(b"{ a = <0a0b; }").unwrap_err();
}

#[test]
fn plist_says_what_is_wrong_and_where() {
    let error = plist::parse(b"{ a 1; }").unwrap_err().to_string();
    assert_eq!(error, "unexpected '1' at byte 4");
    let error = plist::parse(b"{ a = ; }").unwrap_err().to_string();
    assert_eq!(error, "unexpected ';' at byte 6");
}

// ---- Binary property lists ----

const BINARY: &str = "Plists/sample-binary.plist";

/// A binary plist holding `objects`, the first of which is the root. Offsets
/// and references are one byte each.
fn binary(objects: &[&[u8]]) -> Vec<u8> {
    let mut out = b"bplist00".to_vec();
    let mut offsets = Vec::new();
    for object in objects {
        offsets.push(out.len() as u8);
        out.extend_from_slice(object);
    }
    let table = out.len() as u64;
    out.extend_from_slice(&offsets);
    out.extend_from_slice(&[0, 0, 0, 0, 0, 0, 1, 1]);
    out.extend_from_slice(&(objects.len() as u64).to_be_bytes());
    out.extend_from_slice(&0u64.to_be_bytes());
    out.extend_from_slice(&table.to_be_bytes());
    out
}

#[test]
fn bplist_refuses_every_truncation() {
    let whole = fixture(BINARY);
    for cut in 0..whole.len() {
        assert!(
            bplist::parse(&whole[..cut]).is_err(),
            "accepted {cut} bytes"
        );
    }
}

#[test]
fn bplist_survives_damage() {
    damaged(&fixture(BINARY), |bytes| drop(bplist::parse(bytes)));
    damaged(&fixture("StoryboardSample/compiled/Info.plist"), |bytes| {
        drop(bplist::parse(bytes))
    });
}

#[test]
fn bplist_refuses_a_container_that_holds_itself() {
    bplist::parse(&binary(&[&[0xa1, 0]])).unwrap_err();
    bplist::parse(&binary(&[&[0xa1, 1], &[0xa1, 0]])).unwrap_err();
    bplist::parse(&binary(&[&[0xd1, 1, 0], b"\x51k"])).unwrap_err();
}

#[test]
fn bplist_refuses_lengths_no_file_has() {
    // A length may be an eight-byte integer, so it can be any number at all.
    for marker in [0x4f, 0x5f, 0x6f, 0xaf, 0xdf] {
        for length in [u64::MAX, u64::MAX / 2, 1 << 62, 1 << 40] {
            let mut object = vec![marker, 0x13];
            object.extend_from_slice(&length.to_be_bytes());
            assert!(
                bplist::parse(&binary(&[&object])).is_err(),
                "{marker:#04x} accepted a length of {length}"
            );
        }
    }
}

#[test]
fn bplist_refuses_a_small_file_that_expands_without_end() {
    // Twenty arrays, each holding the next one eight times: 8^20 values.
    let objects: Vec<Vec<u8>> = (0..20u8)
        .map(|index| {
            let mut object = vec![0xa8];
            object.extend_from_slice(&[index + 1; 8]);
            object
        })
        .chain([vec![0x09]])
        .collect();
    let objects: Vec<&[u8]> = objects.iter().map(Vec::as_slice).collect();
    bplist::parse(&binary(&objects)).unwrap_err();

    // Few values but much text: one long string, 14^4 times.
    let mut objects: Vec<Vec<u8>> = (1..=4u8)
        .map(|next| [vec![0xae], vec![next; 14]].concat())
        .collect();
    objects.push([vec![0x5f, 0x11, 0xff, 0xff], vec![b'x'; 0xffff]].concat());
    let objects: Vec<&[u8]> = objects.iter().map(Vec::as_slice).collect();
    bplist::parse(&binary(&objects)).unwrap_err();
}

#[test]
fn bplist_reads_dates_and_wide_integers() {
    // The XML reader hands a date over as its text, and a file read either way
    // has to mean the same thing. 2027-11-22T16:16:20Z, in seconds since 2001.
    let mut date = vec![0x33];
    date.extend_from_slice(&848_592_980.0f64.to_be_bytes());
    let value = bplist::parse(&binary(&[&date])).expect("a date");
    assert_eq!(value.as_str_value(), Some("2027-11-22T16:16:20Z"));
    date[1..].copy_from_slice(&f64::NAN.to_be_bytes());
    bplist::parse(&binary(&[&date])).unwrap_err();

    // An unsigned integer past `i64::MAX` is written in sixteen bytes.
    let mut wide = vec![0x14];
    wide.extend_from_slice(&u128::from(u64::MAX).to_be_bytes());
    let value = bplist::parse(&binary(&[&wide])).expect("a wide integer");
    assert_eq!(value.as_str_value(), Some("18446744073709551615"));
}

// ---- XML property lists ----

const XML: &str = "Plists/sample-xml.plist";

fn xml(body: &str) -> Result<Plist, xmlplist::XmlPlistError> {
    xmlplist::parse(&format!("<plist version=\"1.0\">{body}</plist>"))
}

#[test]
fn xmlplist_refuses_every_truncation() {
    let whole = text(fixture(XML));
    let end = whole.trim_end().len();
    for (cut, _) in whole.char_indices().filter(|(cut, _)| *cut < end) {
        assert!(
            xmlplist::parse(&whole[..cut]).is_err(),
            "accepted {cut} bytes"
        );
    }
}

#[test]
fn xmlplist_survives_damage() {
    damaged(&fixture(XML), |bytes| {
        drop(xmlplist::parse(&String::from_utf8_lossy(bytes)));
    });
}

#[test]
fn xmlplist_refuses_nesting_without_end() {
    for open in ["<array>", "<dict><key>a</key>"] {
        xmlplist::parse(&format!("<plist>{}", open.repeat(DEEP))).unwrap_err();
    }
}

#[test]
fn xmlplist_names_an_unknown_element_whatever_it_holds() {
    // The message quotes the document, which must not cut a character in half.
    for padding in 0..4 {
        let element = format!("<{}é日本語日本語日本語/>", "x".repeat(padding));
        xml(&element).unwrap_err();
    }
}

#[test]
fn xmlplist_reads_empty_elements_and_every_entity() {
    let value = xml("<dict><key>a</key><string/><key>b</key><data/></dict>").unwrap();
    assert_eq!(entry(&value, "a").as_str_value(), Some(""));
    assert_eq!(entry(&value, "b").as_str_value(), Some("<>"));
    let value = xml("<string>caf&#233; &#x2615; &amp;lt;</string>").unwrap();
    assert_eq!(value.as_str_value(), Some("café ☕ &lt;"));
}

#[test]
fn xmlplist_keeps_the_spaces_in_a_string() {
    let value = xml("<dict><key>separator</key><string>, </string></dict>").unwrap();
    assert_eq!(entry(&value, "separator").as_str_value(), Some(", "));
    // Around a number they are only layout.
    let value = xml("<integer> 42\n</integer>").unwrap();
    assert_eq!(value.as_str_value(), Some("42"));
}

#[test]
fn xmlplist_refuses_data_that_is_not_base64() {
    assert_eq!(
        xml("<data>\n\tCgsM\n</data>").unwrap().as_str_value(),
        Some("<0a0b0c>")
    );
    xml("<data>not base64!</data>").unwrap_err();
}

// ---- JSON ----

#[test]
fn json_refuses_every_truncation() {
    let whole = text(fixture(
        "AssetsSample/Sources/Assets.xcassets/Contents.json",
    ));
    let whole = whole.trim_end();
    json::parse(whole).expect("the whole file parses");
    for (cut, _) in whole.char_indices() {
        assert!(json::parse(&whole[..cut]).is_err(), "accepted {cut} bytes");
    }
}

#[test]
fn json_accepts_what_serde_json_accepts() {
    // An independent reader of the same grammar says which documents are valid.
    let sample = r#"{"a": [1, -0.5e10, true, null], "é": "\u00e9 \ud83d\ude00 \"", "z": {"n": 0}}"#;
    let mut accepted = 0;
    damaged(sample.as_bytes(), |bytes| {
        let Ok(text) = std::str::from_utf8(bytes) else {
            return;
        };
        let theirs = serde_json::from_str::<serde_json::Value>(text);
        // A number too large for a float is refused there; here it stays text.
        if theirs
            .as_ref()
            .is_err_and(|e| e.to_string().contains("out of range"))
        {
            return;
        }
        assert_eq!(json::parse(text).is_ok(), theirs.is_ok(), "{text}");
        accepted += usize::from(theirs.is_ok());
    });
    assert!(accepted > 10, "only {accepted} valid documents were tried");
}

#[test]
fn json_refuses_nesting_without_end() {
    for open in ["[", "{\"a\":", "[{\"a\":"] {
        json::parse(&open.repeat(DEEP)).unwrap_err();
    }
}

#[test]
fn json_refuses_half_a_surrogate_pair() {
    for text in [
        r#""\ud83d\u0041""#,
        r#""\ud83d\ud83d""#,
        r#""\ud83d""#,
        r#""\ude00""#,
        r#""\ud83d\u00""#,
        r#""\u+123""#,
    ] {
        assert!(json::parse(text).is_err(), "accepted {text}");
    }
}

#[test]
fn json_reads_text_that_is_not_ascii() {
    let value = json::parse("{\"Größe\": \"日本 ☕\"}").unwrap();
    assert_eq!(value.get("Größe").and_then(Json::as_str), Some("日本 ☕"));
}

// ---- Compiled nibs ----

const NIBS: [&str; 3] = [
    "UIViewController-VC-1.nib",
    "VC-1-view-V-1.nib",
    "Labels-view.nib",
];

fn nib(name: &str) -> Vec<u8> {
    fixture(Path::new("StoryboardSample/compiled").join(name))
}

/// Everything a caller can ask of a nib that parsed.
fn use_nib(nib: &Nib) {
    for object in &nib.objects {
        nib.class_of(object);
        nib.attributes_of(object);
    }
    nib.write();
}

#[test]
fn nib_refuses_every_truncation() {
    for name in NIBS {
        let whole = nib(name);
        // What follows the class table is optional, so the tables end here.
        let end = whole.len() - Nib::parse(&whole).expect(name).trailer.len();
        for cut in 0..end {
            assert!(
                Nib::parse(&whole[..cut]).is_err(),
                "{name}: accepted {cut} bytes"
            );
        }
    }
}

#[test]
fn nib_survives_damage() {
    for name in NIBS {
        damaged(&nib(name), |bytes| {
            if let Ok(nib) = Nib::parse(bytes) {
                use_nib(&nib);
            }
        });
    }
}

#[test]
fn nib_refuses_counts_and_offsets_no_file_has() {
    let whole = nib(NIBS[0]);
    // The four (count, offset) pairs of the header.
    for field in (18..50).step_by(4) {
        for value in [u32::MAX, u32::MAX / 2, whole.len() as u32 + 1] {
            let mut damaged = whole.clone();
            damaged[field..field + 4].copy_from_slice(&value.to_le_bytes());
            assert!(
                Nib::parse(&damaged).is_err(),
                "accepted {value} at byte {field}"
            );
        }
    }
}

#[test]
fn nib_refuses_references_to_what_it_does_not_hold() {
    // One object of a class that is not there, and one that owns values that
    // are not.
    for object in [[0x85, 0x80, 0x80], [0x80, 0x80, 0x85]] {
        let mut data = b"NIBArchive".to_vec();
        for number in [1u32, 10, 1, 50, 0, 53, 0, 53, 1, 53] {
            data.extend_from_slice(&number.to_le_bytes());
        }
        data.extend_from_slice(&object);
        data.extend_from_slice(&[0x82, 0x80, b'A', 0]);
        assert!(Nib::parse(&data).is_err(), "accepted {object:02x?}");
    }
}

// ---- Asset catalogues ----

const CATALOGUE: &str = "AssetsSample/Assets.car";

/// Everything a caller can ask of a catalogue that parsed.
fn use_car(car: &Car, data: &[u8]) {
    for name in car.chunk_names() {
        car.chunk(data, name);
        if let Some(tree) = car.tree_of(data, name) {
            car.leaf(data, tree.child as usize);
        }
    }
    for index in 0..car.blocks.len() {
        car.leaf(data, index);
        paron::assets::car::pixels_of(car.block_of(data, index));
    }
}

#[test]
fn car_refuses_every_truncation() {
    let whole = fixture(CATALOGUE);
    for cut in 0..whole.len() {
        assert!(Car::parse(&whole[..cut]).is_err(), "accepted {cut} bytes");
    }
}

#[test]
fn car_survives_damage() {
    let whole = fixture(CATALOGUE);
    damaged(&whole, |bytes| {
        if let Ok(car) = Car::parse(bytes) {
            use_car(&car, bytes);
        }
    });
    // The header and the two tables are where a reader takes numbers from, so
    // they get every byte rather than a sample.
    let car = Car::parse(&whole).unwrap();
    let tables = [
        8..32,
        car.header.vars_offset as usize..whole.len().min(car.header.vars_offset as usize + 400),
        car.header.index_offset as usize..whole.len().min(car.header.index_offset as usize + 400),
    ];
    let mut copy = whole.clone();
    for index in tables.into_iter().flatten() {
        for value in [0x00, 0x7f, 0x80, 0xff] {
            copy[index] = value;
            if let Ok(car) = Car::parse(&copy) {
                use_car(&car, &copy);
                drop(car.rewrite(&copy, &std::collections::BTreeMap::new()));
            }
        }
        copy[index] = whole[index];
    }
}

/// A `BOMStore` holding `blocks` in its table and the given variables.
fn store(blocks: &[(u32, u32)], capacity: u32, variables: &[(u32, &str)]) -> Vec<u8> {
    let mut vars = (variables.len() as u32).to_be_bytes().to_vec();
    for (block, name) in variables {
        vars.extend_from_slice(&block.to_be_bytes());
        vars.push(name.len() as u8);
        vars.extend_from_slice(name.as_bytes());
    }
    let mut index = capacity.to_be_bytes().to_vec();
    for (address, length) in blocks {
        index.extend_from_slice(&address.to_be_bytes());
        index.extend_from_slice(&length.to_be_bytes());
    }
    let mut out = b"BOMStore".to_vec();
    for number in [
        1,
        // The null block at the start is not counted.
        blocks.len() as u32 - 1,
        32 + vars.len() as u32,
        index.len() as u32,
        32,
        vars.len() as u32,
    ] {
        out.extend_from_slice(&number.to_be_bytes());
    }
    out.extend_from_slice(&vars);
    out.extend_from_slice(&index);
    out
}

#[test]
fn car_refuses_a_block_table_no_file_has() {
    Car::parse(&store(&[(0, 0)], 1, &[])).expect("a small store parses");
    Car::parse(&store(&[(0, 0)], u32::MAX, &[])).unwrap_err();
}

#[test]
fn car_refuses_a_variable_that_names_no_block() {
    Car::parse(&store(&[(0, 0)], 1, &[(7, "RENDITIONS")])).unwrap_err();
}

#[test]
fn car_block_past_the_address_space_is_not_there() {
    let data = store(&[(0, 0), (u32::MAX, 2)], 2, &[(1, "RENDITIONS")]);
    let car = Car::parse(&data).unwrap();
    assert_eq!(car.chunk(&data, "RENDITIONS"), None);
    assert!(car.block_of(&data, 1).is_empty());
    assert_eq!(car.leaf(&data, 1), None);
}

#[test]
fn car_rewrites_an_archive_of_more_than_256_blocks() {
    // `actool` starts with room for 256 blocks; a real catalogue has more.
    let mut blocks = vec![(0, 0)];
    blocks.extend([(0, 8); 300]);
    let data = store(&blocks, blocks.len() as u32, &[(300, "LAST")]);
    let car = Car::parse(&data).unwrap();
    let rewritten = car
        .rewrite(&data, &std::collections::BTreeMap::new())
        .expect("rewrites");
    let again = Car::parse(&rewritten).expect("the rewrite parses");
    assert_eq!(again.header.blocks, 300);
    assert_eq!(again.chunk(&rewritten, "LAST"), Some(&b"BOMStore"[..]));
}

// ---- Images ----

#[test]
fn png_survives_damage() {
    let whole = fixture("HelloAssets/Resources/Assets.xcassets/Sample.imageset/sample.png");
    png::decode(&whole).expect("the whole file decodes");
    damaged(&whole, |bytes| {
        if let Ok(image) = png::decode(bytes) {
            let area = image.width as usize * image.height as usize;
            assert_eq!(image.pixels.len(), area);
        }
    });
}

#[test]
fn jpeg_survives_damage() {
    let whole =
        b"\xff\xd8\xff\xe1\0\x22Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\
        \0\0\0\0\0\0\xff\xc0\0\x0b\x08\0\x02\0\x03\x01\x01\x11\0";
    let read = jpeg::inspect(whole).expect("the whole file is read");
    assert_eq!((read.width, read.height, read.orientation), (3, 2, 6));
    damaged(whole, |bytes| {
        let _ = jpeg::inspect(bytes);
    });
}

#[test]
fn heic_survives_damage() {
    let whole = fixture("HelloAssets/Resources/Assets.xcassets/Turned.imageset/turned.heic");
    heif::inspect(&whole).expect("the whole file is read");
    damaged(&whole, |bytes| {
        let _ = heif::inspect(bytes);
    });
}

// ---- Storyboards ----

/// Give elements a name that nobody knows: every one whose number is `first` more than a multiple of
/// `step`.
fn rename(element: &mut xml::Element, first: usize, step: usize, index: &mut usize) {
    for child in &mut element.children {
        *index += 1;
        if *index % step == first {
            child.name = "unknownThing".to_string();
        }
        rename(child, first, step, index);
    }
}

/// To find all problems, the compiler goes on after the first one. What it works with then is not
/// complete.
#[test]
fn a_storyboard_with_several_problems_is_refused_without_a_crash() {
    let folder = Path::new("StoryboardSample");
    for name in ["Main", "Effects", "Bars", "SizeClasses", "Tables"] {
        let path = folder.join(name).with_extension("storyboard");
        let document = xml::parse(&text(fixture(path))).expect("parses");
        for step in [3, 10] {
            for first in 0..step {
                let mut damaged = document.clone();
                rename(&mut damaged, first, step, &mut 0);
                let options = storyboard::Options::default();
                let refusals = storyboard::refusals(&damaged, name, options);
                let error = storyboard::compile_for(&damaged, name, options).err();
                // A build shows the first one of the list.
                assert_eq!(refusals.first(), error.as_ref(), "{name} {first} {step}");
            }
        }
    }
}

// ---- Projects ----

#[test]
fn a_document_that_is_not_a_project_is_refused() {
    for text in ["{ }", "( )", "{ rootObject = A; }", "{ objects = { }; }"] {
        assert!(
            paron::pbxproj::PbxProject::parse(text.as_bytes()).is_err(),
            "accepted {text}"
        );
    }
    let empty = Plist::Dict(PlistDict::from_entries(Vec::new()));
    paron::pbxproj::PbxProject::from_plist(empty).unwrap_err();
}

#[test]
fn svg_drawings_survive_damage() {
    for file in ["heart.svg", "gradient.svg", "stroke.svg"] {
        damaged(&fixture(Path::new("VectorImages").join(file)), |bytes| {
            let _ = Drawing::svg(bytes).and_then(|drawing| drawing.draw(1));
        });
    }
}

#[test]
fn pdf_drawings_survive_damage() {
    for file in ["circle.pdf", "gradient.pdf"] {
        damaged(&fixture(Path::new("VectorImages").join(file)), |bytes| {
            let _ = Drawing::pdf(bytes.to_vec()).and_then(|drawing| drawing.draw(1));
        });
    }
}

#[test]
fn a_deep_svg_drawing_is_refused() {
    let (open, close) = ("<g>".repeat(DEEP), "</g>".repeat(DEEP));
    let text = format!(r#"<svg xmlns="http://www.w3.org/2000/svg">{open}{close}</svg>"#);
    Drawing::svg(text.as_bytes()).unwrap_err();
}

#[test]
fn symbol_templates_survive_damage() {
    for file in ["variable.svg", "fixed.svg", "boxes.svg"] {
        let whole = fixture(Path::new("Symbols").join(file));
        Symbol::read(&whole).expect("the whole file is read");
        damaged(&whole, |bytes| {
            let _ = Symbol::read(bytes);
        });
    }
}

#[test]
fn a_deep_symbol_template_is_refused() {
    let whole = text(fixture("Symbols/variable.svg"));
    let (open, close) = ("<g>".repeat(DEEP), "</g>".repeat(DEEP));
    let deep = whole.replacen("<path", &format!("{open}{close}<path"), 1);
    assert_ne!(deep, whole);
    Symbol::read(deep.as_bytes()).unwrap_err();
}
