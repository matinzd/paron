//! Texture atlases, `.atlas`: folders of PNG and JPEG images that SpriteKit reads from a few large ones.
//!
//! `TextureAtlas` makes a `.atlasc` of one: the large pictures, and a property list with the place
//! of each image. Where it puts an image is its own choice, and the one here is another.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use super::atlas::{GAP, Page, copy, pack, visible};
use super::catalog;
use crate::formats::plist::{Plist, PlistDict, Scalar};
use crate::formats::xmlplist::to_xml;
use crate::formats::{jpeg, png};
use vector::Bitmap;

/// The longest side of a picture, by the option `-s` of `TextureAtlas`.
pub const SIZES: [u32; 2] = [2048, 4096];

/// What the names of the images for one kind of device end with, and those of their pictures. An
/// image with another ending, such as `@3x~ipad`, goes to the last one here that fits.
const ENDINGS: [&str; 7] = [
    "@2x",
    "@3x",
    "~ipad",
    "~iphone",
    "@2x~ipad",
    "@2x~iphone",
    "@3x~iphone",
];

/// A compiled atlas.
#[derive(Debug)]
pub struct TextureAtlas {
    /// The name of the folder, `<name>.atlasc`.
    pub folder: String,
    /// The files in it.
    pub files: Vec<(String, Vec<u8>)>,
    pub warnings: Vec<String>,
}

/// An image, and the part of it that shows.
struct Texture {
    name: String,
    bitmap: Bitmap,
    cut: [u32; 2],
    size: [u32; 2],
}

/// Compile the folder `source` with pictures of at most `longest` pixels.
pub fn compile(source: &Path, longest: u32) -> Result<TextureAtlas, String> {
    let atlas = encoded(&source.file_stem().unwrap_or_default().to_string_lossy());
    let mut warnings = Vec::new();
    let mut groups: BTreeMap<&str, Vec<Texture>> = BTreeMap::new();
    let mut names = BTreeSet::new();
    for path in files_in(source)? {
        let shown = path.strip_prefix(source).unwrap_or(&path).display();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let small = name.to_ascii_lowercase();
        let stem = small.strip_suffix(".png");
        let Some(stem) = stem.or_else(|| small.strip_suffix(".jpg")) else {
            warnings.push(format!(
                "{shown} is not in the texture atlas, which has only .png and .jpg files, also in Xcode"
            ));
            continue;
        };
        let bytes = fs::read(&path).map_err(|error| format!("{shown}: {error}"))?;
        let (bitmap, is_srgb) = decode(&bytes).map_err(|error| format!("{shown}: {error}"))?;
        if !is_srgb {
            warnings.push(format!("the colours of {shown} are read as sRGB"));
        }
        if !names.insert(name.to_string()) {
            warnings.push(format!(
                "{shown} has the name of another image in the texture atlas, and an app finds only one of them"
            ));
        }
        let [cut, size] = visible(&bitmap);
        let largest = size[0].max(size[1]);
        if largest > longest {
            return Err(format!(
                "{shown} is {largest} pixels long without its empty edges, and a picture of a texture atlas has at \
                 most {longest} (TEXTURE_ATLAS_MAXIMUM_SIZE)"
            ));
        }
        let fitting = ENDINGS.into_iter().rfind(|ending| stem.ends_with(ending));
        let name = encoded(&name);
        let group = groups.entry(fitting.unwrap_or_default()).or_default();
        group.push(Texture {
            name,
            bitmap,
            cut,
            size,
        });
    }

    let mut files = Vec::new();
    let mut images = Vec::new();
    for (ending, textures) in groups {
        let sizes: Vec<[u32; 2]> = textures.iter().map(|it| it.size).collect();
        for page in pages(&sizes, longest) {
            let [width, height] = page.size;
            let pixels = vec![[0; 4]; width as usize * height as usize];
            let mut picture = Bitmap {
                width,
                height,
                pixels,
            };
            let mut places = Vec::new();
            for (index, at) in page.places {
                let texture = &textures[index];
                copy(&texture.bitmap, texture.cut, texture.size, &mut picture, at);
                let is_whole = texture.size == [texture.bitmap.width, texture.bitmap.height];
                if is_whole && at != [0, 0] {
                    repeat_edges(&mut picture, at, texture.size);
                }
                places.push(place(texture, at));
            }
            // Xcode counts for each ending. Then iOS takes the picture for 2x in the place of the
            // one for 1x, also for an image that is only in the latter.
            let path = format!("{atlas}.{}{ending}.png", images.len() + 1);
            images.push(dictionary(vec![
                ("path", string(&path)),
                ("size", string(&pair(page.size))),
                ("subimages", Plist::Array(places)),
            ]));
            files.push((path, vector::png(&picture)?));
        }
    }
    let list = dictionary(vec![
        ("format", string("APPL")),
        ("images", Plist::Array(images)),
        ("version", Plist::Scalar(Scalar::Integer, "1".to_string())),
    ]);
    files.push((format!("{atlas}.plist"), to_xml(&list).into_bytes()));
    Ok(TextureAtlas {
        folder: format!("{atlas}.atlasc"),
        files,
        warnings,
    })
}

/// The pixels of an image, and whether its colours are sRGB. What the file is does not depend on
/// its name, and a JPEG that is stored turned stays so, as in Xcode.
fn decode(bytes: &[u8]) -> Result<(Bitmap, bool), String> {
    if bytes.starts_with(jpeg::SIGNATURE) {
        let facts = jpeg::inspect(bytes)?;
        if !matches!(facts.components, 1 | 3) {
            return Err("a JPEG in print colours is not supported".to_string());
        }
        return Ok((vector::jpeg(bytes)?, facts.srgb));
    }
    let image = png::decode(bytes)?;
    Ok((catalog::bitmap(&image), image.srgb))
}

/// The pictures for images of these sizes. One that leaves no room for a border has a picture of
/// its own without it, so that none is larger than `longest`.
fn pages(sizes: &[[u32; 2]], longest: u32) -> Vec<Page> {
    let is_small = |&index: &usize| sizes[index].iter().all(|side| side + 2 * GAP <= longest);
    let (small, large): (Vec<usize>, Vec<usize>) = (0..sizes.len()).partition(is_small);
    let mut pages = Vec::new();
    if !small.is_empty() {
        let own: Vec<[u32; 2]> = small.iter().map(|&index| sizes[index]).collect();
        pages = pack(&own, longest);
    }
    for (index, _) in pages.iter_mut().flat_map(|page| &mut page.places) {
        *index = small[*index];
    }
    pages.extend(large.into_iter().map(|index| Page {
        size: sizes[index],
        places: vec![(index, [0, 0])],
    }));
    pages
}

/// The files in a folder and in the ones below it, without the hidden ones.
fn files_in(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let named = |error: std::io::Error| format!("{}: {error}", folder.display());
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).map_err(named)? {
        let entry = entry.map_err(named)?;
        let path = entry.path();
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        if path.is_dir() {
            files.extend(files_in(&path)?);
        } else {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// The entry of an image that is at the column and the row `at`.
fn place(texture: &Texture, at: [u32; 2]) -> Plist {
    let Texture {
        bitmap, cut, size, ..
    } = texture;
    let below = bitmap.height - cut[1] - size[1];
    let is_opaque = (cut[1]..cut[1] + size[1]).all(|y| {
        let start = y as usize * bitmap.width as usize + cut[0] as usize;
        let row = &bitmap.pixels[start..start + size[0] as usize];
        row.iter().all(|pixel| pixel[3] == 255)
    });
    dictionary(vec![
        ("aliases", Plist::Array(Vec::new())),
        ("isFullyOpaque", Plist::Bool(is_opaque)),
        ("name", string(&texture.name)),
        ("spriteOffset", string(&pair([cut[0], below]))),
        (
            "spriteSourceSize",
            string(&pair([bitmap.width, bitmap.height])),
        ),
        (
            "textureRect",
            string(&format!("{{{}, {}}}", pair(at), pair(*size))),
        ),
        ("textureRotated", Plist::Bool(false)),
    ])
}

/// Draw the pixels at the edges of an image once more around it, so that images without a border
/// have no gap between them when the system draws them larger.
fn repeat_edges(picture: &mut Bitmap, [left, top]: [u32; 2], [width, height]: [u32; 2]) {
    let line = picture.width as usize;
    let (left, width) = (left as usize, width as usize);
    let (first, last) = (top as usize, (top + height - 1) as usize);
    let columns = |row: usize| row * line + left..row * line + left + width;
    picture
        .pixels
        .copy_within(columns(first), columns(first - 1).start);
    picture
        .pixels
        .copy_within(columns(last), columns(last + 1).start);
    for row in first - 1..=last + 1 {
        let columns = columns(row);
        picture.pixels[columns.start - 1] = picture.pixels[columns.start];
        picture.pixels[columns.end] = picture.pixels[columns.end - 1];
    }
}

/// A name as `TextureAtlas` writes it, which is a part of a URL.
fn encoded(name: &str) -> String {
    let mut out = String::new();
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~!$&'()*+,=:@".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn pair([first, second]: [u32; 2]) -> String {
    format!("{{{first}, {second}}}")
}

fn string(text: &str) -> Plist {
    Plist::String(text.to_string())
}

fn dictionary(entries: Vec<(&str, Plist)>) -> Plist {
    let entries = entries.into_iter().map(|(key, it)| (key.to_string(), it));
    Plist::Dict(PlistDict::from_entries(entries.collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::plist::parse_any;
    use crate::test_fixtures::fixture;

    /// A folder for one test, with these images. Each has one colour, and `edge` empty rows below.
    fn atlas(name: &str, images: &[(&str, [u32; 2], u32)]) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("paron_texture_atlas/{name}.atlas"));
        let _ = fs::remove_dir_all(&folder);
        for (name, [width, height], edge) in images {
            let shown = (width * (height - edge)) as usize;
            let mut pixels = vec![[10, 20, 30, 255]; shown];
            pixels.resize((width * height) as usize, [0; 4]);
            let bitmap = Bitmap {
                width: *width,
                height: *height,
                pixels,
            };
            let path = folder.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, vector::png(&bitmap).unwrap()).unwrap();
        }
        folder
    }

    /// The name of each image, and one of its values.
    fn values(compiled: &TextureAtlas, key: &str) -> Vec<(String, String)> {
        let (_, list) = compiled.files.last().unwrap();
        let list = parse_any(list).unwrap();
        let text = |entry: &Plist, key: &str| match entry {
            Plist::Dict(entry) => match entry.get(key).unwrap() {
                Plist::Bool(value) => value.to_string(),
                value => value.as_str_value().unwrap().to_string(),
            },
            _ => panic!("{entry:?} is not a dictionary"),
        };
        let array = |entry: &Plist, key: &str| match entry {
            Plist::Dict(entry) => match entry.get(key) {
                Some(Plist::Array(values)) => values.clone(),
                other => panic!("{other:?} is not an array"),
            },
            _ => panic!("{entry:?} is not a dictionary"),
        };
        let images = array(&list, "images");
        let images = images.iter().flat_map(|it| array(it, "subimages"));
        let images = images.map(|it| (text(&it, "name"), text(&it, key)));
        images.collect()
    }

    fn pairs(values: &[(String, String)]) -> Vec<(&str, &str)> {
        let pairs = values.iter().map(|(a, b)| (a.as_str(), b.as_str()));
        pairs.collect()
    }

    /// The values are the ones that `TextureAtlas` writes for these images.
    #[test]
    fn an_atlas_says_what_was_cut_off() {
        let compiled = compile(&fixture("HelloAssets/Resources/Coins.atlas"), SIZES[0]).unwrap();
        assert_eq!(compiled.folder, "Coins.atlasc");
        assert_eq!(compiled.warnings, [""; 0]);
        let names: Vec<&str> = compiled.files.iter().map(|(name, _)| &**name).collect();
        assert_eq!(names, ["Coins.1@3x.png", "Coins.plist"]);
        assert_eq!(
            pairs(&values(&compiled, "spriteOffset")),
            [("coin@3x.png", "{4, 7}"), ("tile@3x.png", "{0, 0}")]
        );
        assert_eq!(
            pairs(&values(&compiled, "spriteSourceSize")),
            [("coin@3x.png", "{36, 36}"), ("tile@3x.png", "{30, 18}")]
        );
        assert_eq!(
            pairs(&values(&compiled, "isFullyOpaque")),
            [("coin@3x.png", "false"), ("tile@3x.png", "true")]
        );
    }

    #[test]
    fn a_place_leads_to_the_pixels_of_its_image() {
        let folder = atlas("Place", &[("full.png", [5, 4], 0), ("cut.png", [6, 5], 2)]);
        let compiled = compile(&folder, SIZES[0]).unwrap();
        let picture = png::decode(&compiled.files[0].1).unwrap();
        let shows = |x: u32, y: u32| picture.pixels[(y * picture.width + x) as usize][3] == 255;
        let places = values(&compiled, "textureRect");
        assert_eq!(
            pairs(&places),
            [
                ("cut.png", "{{2, 8}, {6, 3}}"),
                ("full.png", "{{2, 2}, {5, 4}}"),
            ]
        );
        // The whole image has its edges once more around it, and the other one has none.
        for y in 0..picture.height {
            for x in 0..picture.width {
                let is_full = (1..8).contains(&x) && (1..7).contains(&y);
                let is_cut = (2..8).contains(&x) && (8..11).contains(&y);
                assert_eq!(shows(x, y), is_full || is_cut, "{x} {y}");
            }
        }
    }

    #[test]
    fn a_color_that_is_half_transparent_is_the_one_of_xcode() {
        let image = png::Png {
            width: 1,
            height: 1,
            pixels: vec![[129, 65, 33, 100]],
            gray: false,
            srgb: true,
        };
        let file = vector::png(&catalog::bitmap(&image)).unwrap();
        assert_eq!(png::decode(&file).unwrap().pixels, [[130, 64, 33, 100]]);
    }

    #[test]
    fn each_device_and_scale_has_its_picture() {
        let size = [4, 4];
        let names = [
            "a.png",
            "a@2x.png",
            "a@3x.png",
            "a~ipad.png",
            "a@2X~iPad.png",
            "a~iphone.png",
            "a@2x~iphone.png",
            "a@3x~iphone.png",
            "a@3x~ipad.png",
            "sub/b c.PNG",
        ];
        let folder = atlas("My game", &names.map(|name| (name, size, 0)));
        fs::write(folder.join("notes.txt"), "").unwrap();
        fs::write(folder.join(".hidden.png"), "").unwrap();
        let compiled = compile(&folder, SIZES[0]).unwrap();
        // `TextureAtlas` writes the folder and the names in this form too.
        assert_eq!(compiled.folder, "My%20game.atlasc");
        let files: Vec<&str> = compiled.files.iter().map(|(name, _)| &**name).collect();
        assert_eq!(
            files,
            [
                "My%20game.1.png",
                "My%20game.2@2x.png",
                "My%20game.3@2x~ipad.png",
                "My%20game.4@2x~iphone.png",
                "My%20game.5@3x.png",
                "My%20game.6@3x~iphone.png",
                "My%20game.7~ipad.png",
                "My%20game.8~iphone.png",
                "My%20game.plist",
            ]
        );
        let names = values(&compiled, "name");
        assert_eq!(names[1].0, "b%20c.PNG");
        let [warning] = compiled.warnings.as_slice() else {
            panic!("{:?}", compiled.warnings);
        };
        assert!(warning.contains("notes.txt"), "{warning}");
    }

    /// `TextureAtlas` takes these files too, and looks at what they are and not at their names.
    #[test]
    fn a_jpeg_is_an_image_of_an_atlas() {
        let photo = fs::read(fixture("AssetsSample/photo.jpg")).unwrap();
        let folder = atlas("Photos", &[("drawn.jpg", [3, 2], 0)]);
        for name in ["photo.JPG", "photo@2x.png", "left out.jpeg"] {
            fs::write(folder.join(name), &photo).unwrap();
        }
        let compiled = compile(&folder, SIZES[0]).unwrap();
        assert_eq!(
            pairs(&values(&compiled, "textureRect")),
            [
                ("drawn.jpg", "{{2, 12}, {3, 2}}"),
                ("photo.JPG", "{{2, 2}, {16, 8}}"),
                ("photo@2x.png", "{{2, 2}, {16, 8}}"),
            ]
        );
        let picture = png::decode(&compiled.files[0].1).unwrap();
        let expected = png::decode(&vector::png(&vector::jpeg(&photo).unwrap()).unwrap()).unwrap();
        let start = (2 * picture.width + 2) as usize;
        assert_eq!(picture.pixels[start..start + 16], expected.pixels[..16]);
        let [warning] = compiled.warnings.as_slice() else {
            panic!("{:?}", compiled.warnings);
        };
        assert!(warning.contains("left out.jpeg"), "{warning}");
    }

    #[test]
    fn two_images_with_one_name_give_a_warning() {
        let folder = atlas("Twice", &[("a.png", [4, 4], 0), ("sub/a.png", [8, 8], 0)]);
        let compiled = compile(&folder, SIZES[0]).unwrap();
        let [warning] = compiled.warnings.as_slice() else {
            panic!("{:?}", compiled.warnings);
        };
        assert!(warning.contains("sub/a.png"), "{warning}");
    }

    #[test]
    fn a_picture_is_not_larger_than_the_maximum() {
        let images = [
            ("fits.png", [2044, 3], 0),
            ("full.png", [2048, 3], 0),
            ("tight.png", [2045, 3], 0),
        ];
        let compiled = compile(&atlas("Full", &images), SIZES[0]).unwrap();
        assert_eq!(
            pairs(&values(&compiled, "textureRect")),
            [
                ("fits.png", "{{2, 2}, {2044, 3}}"),
                ("full.png", "{{0, 0}, {2048, 3}}"),
                ("tight.png", "{{0, 0}, {2045, 3}}"),
            ]
        );
        for (name, file) in &compiled.files[..3] {
            assert!(png::decode(file).unwrap().width <= 2048, "{name}");
        }
    }

    #[test]
    fn an_image_that_does_not_fit_or_is_damaged_is_an_error() {
        let large = atlas("Large", &[("wide.png", [2049, 1], 0)]);
        let error = compile(&large, SIZES[0]).unwrap_err();
        assert!(
            error.contains("wide.png") && error.contains("2048"),
            "{error}"
        );
        compile(&large, SIZES[1]).unwrap();
        // Only the part that shows counts.
        let tall = atlas("Tall", &[("tall.png", [1, 2100], 100)]);
        compile(&tall, SIZES[0]).unwrap();

        fs::write(tall.join("damaged.png"), "no picture").unwrap();
        let error = compile(&tall, SIZES[0]).unwrap_err();
        assert!(error.contains("damaged.png"), "{error}");
    }
}
