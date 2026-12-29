//! The stickers and the icon of an extension for Messages.
//!
//! A `.stickerpack` becomes a folder in the extension, with the picture of each sticker as it is
//! and an `Info.plist`. The frames of a `.stickersequence` become one animated PNG. The rules are
//! from the output of `actool` 27.2.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::assets::catalog::{contents, extension, list, text};
use crate::assets::texture_atlas::decode_jpeg;
use crate::formats::bplist;
use crate::formats::json::Json;
use crate::formats::plist::{Plist, PlistDict};
use crate::formats::{jpeg, png};

/// What an extension for Messages asks of its catalogues.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options<'a> {
    /// Whether the target is such an extension, which has another kind of icon than an app.
    pub has_icon: bool,
    /// What the identifier of a sticker pack starts with. Without it, there is no pack.
    pub pack_prefix: Option<&'a str>,
    /// Texts for the names of the stickers, each as `Pack:language:path`.
    pub strings: &'a [&'a str],
}

/// The icon of an extension for Messages.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Icon {
    /// The name of the picture for the App Store in `Assets.car`, when it is there.
    pub store_name: Option<String>,
    /// The files, without scale and extension: `iMessage App Icon60x45`.
    pub files: Vec<String>,
}

/// The images that the icon of an extension has: the device, the size, the scales, and whether
/// the image has to name the platform. The last one is for the App Store.
pub(super) const ICON: [(&str, &str, &[&str], bool); 6] = [
    ("iphone", "60x45", &["2x", "3x"], false),
    ("ipad", "67x50", &["2x"], false),
    ("ipad", "74x55", &["2x"], false),
    ("universal", "27x20", &["2x", "3x"], true),
    ("universal", "32x24", &["2x", "3x"], true),
    ("ios-marketing", "1024x768", &["1x"], true),
];

/// A sticker pack, compiled.
#[derive(Debug, Default)]
pub(super) struct Pack {
    /// The name of its folder in the extension.
    pub(super) folder: String,
    /// The files to copy, by their path in the extension.
    pub(super) loose: BTreeMap<String, PathBuf>,
    /// The files that are made here.
    pub(super) made: BTreeMap<String, Vec<u8>>,
    /// What to warn about, each with the set that it is about.
    pub(super) warnings: Vec<(PathBuf, String)>,
}

/// Compile the sticker pack in `folder`. `prefix` is what its identifier starts with.
pub(super) fn compile(folder: &Path, prefix: &str, strings: &[&str]) -> Result<Pack, String> {
    let name = stem(folder);
    let mut pack = Pack {
        folder: format!("{name}.stickerpack"),
        ..Pack::default()
    };
    let description = contents(folder)?;
    let grid = property(&description, "grid-size").and_then(Json::as_str);
    let layout = match grid {
        Some("small") => "Small",
        Some("large") => "Large",
        None | Some("regular") => "Regular",
        Some(other) => {
            let message = format!("the grid size `{other}` is not known: it is `regular`");
            pack.warnings.push((folder.to_path_buf(), message));
            "Regular"
        }
    };

    let mut stickers = Vec::new();
    for set in sets(folder, &description)? {
        let file = match set.extension().and_then(|it| it.to_str()) {
            Some("sticker") => pack.sticker(&set)?,
            Some("stickersequence") => pack.sequence(&set)?,
            _ => {
                let message = "a sticker pack has only stickers, also in Xcode: left out";
                pack.warnings.push((set, message.to_string()));
                continue;
            }
        };
        let Some(file) = file else { continue };
        let mut sticker = vec![("IMStickerIdentifier".to_string(), Plist::String(file))];
        if let Some(label) = property(&contents(&set)?, "accessibility-label") {
            let label = Plist::String(label.as_str().unwrap_or_default().to_string());
            sticker.push(("IMStickerAccessibilityLabel".to_string(), label));
        }
        stickers.push(Plist::Dict(PlistDict::from_entries(sticker)));
    }

    let is_kept = |letter: &char| letter.is_ascii_alphanumeric();
    let identifier: String = name
        .chars()
        .map(|it| if is_kept(&it) { it } else { '-' })
        .collect();
    let entries = [
        ("CFBundleIdentifier", format!("{prefix}{identifier}")),
        ("CFBundleName", name.clone()),
        ("CFBundlePackageType", "BUNDL".to_string()),
        ("CFBundleShortVersionString", "1.0".to_string()),
        ("CFBundleVersion", "1".to_string()),
        ("IMStickerPackLayout", format!("MSStickerSizeClass{layout}")),
    ];
    let entries = entries.map(|(key, value)| (key.to_string(), Plist::String(value)));
    let mut info = PlistDict::from_entries(entries.into());
    if !stickers.is_empty() {
        info.insert("IMStickers", Plist::Array(stickers));
    }
    let info = bplist::write(&Plist::Dict(info)).map_err(|error| error.to_string())?;
    pack.made
        .insert(format!("{}/Info.plist", pack.folder), info);

    for option in strings {
        let mut parts = option.splitn(3, ':');
        let (Some(of), Some(language), Some(path)) = (parts.next(), parts.next(), parts.next())
        else {
            return Err(format!("`{option}` does not name a file with texts"));
        };
        if of == name {
            let target = format!("{}/{language}.lproj/{name}.strings", pack.folder);
            pack.loose.insert(target, file(Path::new(path))?);
        }
    }
    Ok(pack)
}

impl Pack {
    /// Add a sticker with one picture, which the system reads as it is. Returns its name in the
    /// pack.
    fn sticker(&mut self, set: &Path) -> Result<Option<String>, String> {
        let description = contents(set)?;
        let Some(picture) = property(&description, "filename").and_then(Json::as_str) else {
            let message = "the sticker has no picture: left out".to_string();
            self.warnings.push((set.to_path_buf(), message));
            return Ok(None);
        };
        // `actool` makes a pack without an `Info.plist` when the picture is not there.
        let picture = file(&set.join(picture))?;
        let name = format!("{}.{}", stem(set), extension(&picture));
        self.loose
            .insert(format!("{}/{name}", self.folder), picture);
        Ok(Some(name))
    }

    /// Make one animated picture of the frames. Returns its name in the pack.
    fn sequence(&mut self, set: &Path) -> Result<Option<String>, String> {
        let description = contents(set)?;
        let mut frames: Vec<vector::Frame> = Vec::new();
        for frame in list(&description, "frames").filter_map(|it| text(it, "filename")) {
            let path = file(&set.join(frame))?;
            let failed = |error: String| format!("{}: {error}", path.display());
            let bytes = fs::read(&path).map_err(|error| failed(error.to_string()))?;
            let (picture, is_srgb) = decode(&bytes).map_err(failed)?;
            if !is_srgb {
                let message = format!("the colours of {frame} are read as sRGB");
                self.warnings.push((set.to_path_buf(), message));
            }
            let size = (picture.width, picture.height);
            if let Some(first) = frames.first().filter(|it| (it.width, it.height) != size) {
                let message = format!(
                    "the frames need the same size, and {frame} is {}x{} and not {}x{}: it and \
                     the ones after it are left out",
                    size.0, size.1, first.width, first.height
                );
                self.warnings.push((set.to_path_buf(), message));
                break;
            }
            frames.push(picture);
        }
        if frames.is_empty() {
            let message = "the sequence has no frames: left out".to_string();
            self.warnings.push((set.to_path_buf(), message));
            return Ok(None);
        }

        let failed = |error: String| format!("{}: {error}", set.display());
        let number = |name: &str, default: f64| {
            let number = match property(&description, name) {
                None => Some(default),
                Some(Json::Number(number)) => number.parse().ok(),
                Some(_) => None,
            };
            let number = number.filter(|it: &f64| *it >= 0.0);
            number.ok_or_else(|| failed(format!("`{name}` has to be a number")))
        };
        // Of a sequence that says nothing at all, `actool` shows each frame as short as it can.
        let default = if description.get("properties").is_some() {
            5.0
        } else {
            0.0
        };
        let duration = number("duration", default)?;
        let plays = number("repetitions", 0.0)? as u32;
        let unit = property(&description, "duration-type").and_then(Json::as_str);
        if let Some(other) = unit.filter(|it| !["fps", "fixed"].contains(it)) {
            let message = format!("the duration type `{other}` is not known: it is `fixed`");
            self.warnings.push((set.to_path_buf(), message));
        }
        let milliseconds = if unit == Some("fps") {
            1000.0 / duration
        } else {
            duration * 1000.0 / f64::from(frames.len() as u32)
        };
        // `actool` keeps the lower half of a number that is too large.
        let milliseconds = milliseconds as u32 as u16;
        let picture = vector::animation(&frames, milliseconds, plays).map_err(failed)?;
        let name = format!("{}.png", stem(set));
        self.made.insert(format!("{}/{name}", self.folder), picture);
        Ok(Some(name))
    }
}

/// A frame of a sequence, and whether its colours are sRGB.
fn decode(bytes: &[u8]) -> Result<(vector::Frame, bool), String> {
    if bytes.starts_with(jpeg::SIGNATURE) {
        let (picture, is_srgb) = decode_jpeg(bytes)?;
        // It has no alpha, so only the order of the colours is another one.
        let pixels = picture.pixels.iter().map(|&[b, g, r, a]| [r, g, b, a]);
        let frame = vector::Frame {
            width: picture.width,
            height: picture.height,
            pixels: pixels.collect(),
        };
        return Ok((frame, is_srgb));
    }
    if !bytes.starts_with(png::SIGNATURE) {
        return Err("the frames of a sequence can only be PNG and JPEG images".to_string());
    }
    let picture = png::decode(bytes)?;
    let frame = vector::Frame {
        width: picture.width,
        height: picture.height,
        pixels: picture.pixels,
    };
    Ok((frame, picture.srgb))
}

/// The sets of a pack in the order of its list, and then the ones that are not in it. `actool`
/// has no fixed order for these, so they are by name.
fn sets(folder: &Path, description: &Json) -> Result<Vec<PathBuf>, String> {
    let failed = |error| format!("{}: {error}", folder.display());
    let mut there = fs::read_dir(folder)
        .and_then(|entries| {
            entries
                .map(|entry| entry.map(|entry| entry.path()))
                .collect::<Result<Vec<_>, _>>()
        })
        .map_err(failed)?;
    there.retain(|path| path.is_dir());
    there.sort();
    let named = list(description, "stickers").filter_map(|it| text(it, "filename"));
    let mut all: Vec<PathBuf> = named.map(|name| folder.join(name)).collect();
    there.retain(|path| !all.contains(path));
    all.append(&mut there);
    Ok(all)
}

fn property<'a>(description: &'a Json, name: &str) -> Option<&'a Json> {
    description.get("properties")?.get(name)
}

fn stem(set: &Path) -> String {
    let stem = set.file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}

/// The path of a file that has to be there.
fn file(path: &Path) -> Result<PathBuf, String> {
    if path.is_file() {
        Ok(path.to_path_buf())
    } else {
        Err(format!("{} is missing", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::plist;

    /// A pack called after the test, with `contents` and the sets, each with its description.
    fn pack(name: &str, contents: &str, sets: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join("paron_stickers").join(name);
        let _ = fs::remove_dir_all(&root);
        let folder = root.join("Red fruit.stickerpack");
        let picture = |side: u32, red: u8| {
            let pixels = vec![[red, 0, 0, 128]; (side * side) as usize];
            let (width, height) = (side, side);
            let frame = vector::Frame {
                width,
                height,
                pixels,
            };
            vector::animation(&[frame], 0, 0).unwrap()
        };
        for (set, contents) in sets {
            let set = folder.join(set);
            fs::create_dir_all(&set).unwrap();
            fs::write(set.join("Contents.json"), contents).unwrap();
            for (file, side, red) in [("a.png", 4, 10), ("b.png", 4, 20), ("large.png", 5, 30)] {
                fs::write(set.join(file), picture(side, red)).unwrap();
            }
        }
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("Contents.json"), contents).unwrap();
        folder
    }

    /// The `Info.plist` of a pack as text.
    fn info(pack: &Pack) -> String {
        let info = &pack.made["Red fruit.stickerpack/Info.plist"];
        format!("{:?}", plist::parse_any(info).unwrap())
    }

    fn messages(pack: &Pack) -> Vec<&str> {
        pack.warnings.iter().map(|(_, it)| it.as_str()).collect()
    }

    const APPLE: (&str, &str) = (
        "Apple.sticker",
        r#"{"properties": {"filename": "a.png", "accessibility-label": "An apple"}}"#,
    );

    #[test]
    fn a_pack_has_its_stickers_in_the_order_of_its_list() {
        let contents = r#"{"properties": {"grid-size": "small"},
            "stickers": [{"filename": "Pear.sticker"}, {"filename": "Apple.sticker"}]}"#;
        let pear = ("Pear.sticker", r#"{"properties": {"filename": "b.png"}}"#);
        let fig = ("Fig.sticker", r#"{"properties": {}}"#);
        let folder = pack("order", contents, &[APPLE, pear, fig]);
        let texts = folder.join("Red fruit.strings");
        fs::write(&texts, "").unwrap();
        let texts = |name: &str| format!("{name}:de:{}", texts.display());
        let texts = [texts("Red fruit"), texts("Other")];
        let texts = texts.each_ref().map(String::as_str);

        let pack = compile(&folder, "com.example.", &texts).unwrap();
        let files: Vec<_> = pack.loose.keys().collect();
        assert_eq!(
            files,
            [
                "Red fruit.stickerpack/Apple.png",
                "Red fruit.stickerpack/Pear.png",
                "Red fruit.stickerpack/de.lproj/Red fruit.strings",
            ]
        );
        let info = info(&pack);
        for part in [
            "com.example.Red-fruit",
            "\"Red fruit\"",
            "SizeClassSmall",
            "An apple",
        ] {
            assert!(info.contains(part), "{part} is not in {info}");
        }
        assert!(info.find("Pear.png") < info.find("Apple.png"));
        assert_eq!(messages(&pack), ["the sticker has no picture: left out"]);
    }

    /// The numbers that say how a picture moves: the plays, and the milliseconds of each frame.
    fn movement(picture: &[u8]) -> (u32, Vec<u16>) {
        let mut reader = ::png::Decoder::new(std::io::Cursor::new(picture))
            .read_info()
            .unwrap();
        let Some(animation) = reader.info().animation_control else {
            return (0, Vec::new());
        };
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let times = (0..animation.num_frames).map(|_| {
            reader.next_frame(&mut pixels).unwrap();
            let frame = reader.info().frame_control.unwrap();
            assert_eq!(frame.delay_den, 1000);
            frame.delay_num
        });
        (animation.num_plays, times.collect())
    }

    /// Each number is the one of `actool`.
    #[test]
    fn a_sequence_moves_as_with_actool() {
        for (properties, plays, time) in [
            (
                r#""properties": {"duration": 7, "duration-type": "fps", "repetitions": 3}"#,
                3,
                142,
            ),
            (
                r#""properties": {"duration": 2, "duration-type": "fixed"}"#,
                0,
                1000,
            ),
            (
                r#""properties": {"duration": 0, "duration-type": "fps"}"#,
                0,
                0xffff,
            ),
            (r#""properties": {"duration": 600}"#, 0, 0x93e0),
            (r#""properties": {}"#, 0, 2500),
            (r#""other": 1"#, 0, 0),
        ] {
            let frames = r#""frames": [{"filename": "a.png"}, {"filename": "b.png"}]"#;
            let set = format!("{{{properties}, {frames}}}");
            let folder = pack("times", "{}", &[("Run.stickersequence", &set)]);
            let pack = compile(&folder, "a.", &[]).unwrap();
            let picture = &pack.made["Red fruit.stickerpack/Run.png"];
            assert_eq!(movement(picture), (plays, vec![time; 2]), "{properties}");
            // Nothing is lost at the edges, where a picture is half transparent.
            let (first, _) = decode(picture).unwrap();
            assert_eq!(first.pixels[0], [10, 0, 0, 128]);
        }
    }

    #[test]
    fn a_sequence_leaves_out_frames_of_another_size() {
        let set = r#"{"frames": [{"filename": "a.png"}, {"filename": "large.png"},
            {"filename": "b.png"}]}"#;
        let empty = ("Stop.stickersequence", "{}");
        let folder = pack("sizes", "{}", &[("Run.stickersequence", set), empty]);
        let pack = compile(&folder, "a.", &[]).unwrap();
        let picture = &pack.made["Red fruit.stickerpack/Run.png"];
        assert_eq!(movement(picture), (0, vec![]));
        assert_eq!(
            messages(&pack),
            [
                "the frames need the same size, and large.png is 5x5 and not 4x4: it and the \
                 ones after it are left out",
                "the sequence has no frames: left out",
            ]
        );
    }

    #[test]
    fn a_frame_can_be_a_jpeg() {
        let set = r#"{"frames": [{"filename": "photo.jpg"}, {"filename": "photo.png"}]}"#;
        let folder = pack("jpeg", "{}", &[("Run.stickersequence", set)]);
        let photo = fs::read(crate::test_fixtures::fixture("AssetsSample/photo.jpg")).unwrap();
        // The name of a file does not say what it is.
        for name in ["photo.jpg", "photo.png"] {
            fs::write(folder.join("Run.stickersequence").join(name), &photo).unwrap();
        }
        let pack = compile(&folder, "a.", &[]).unwrap();
        assert_eq!(messages(&pack), [""; 0]);
        let picture = &pack.made["Red fruit.stickerpack/Run.png"];
        assert_eq!(movement(picture).1.len(), 2);
        let (first, _) = decode(picture).unwrap();
        let (expected, _) = decode_jpeg(&photo).unwrap();
        assert_eq!(
            (first.width, first.height),
            (expected.width, expected.height)
        );
        let [blue, green, red, _] = expected.pixels[0];
        assert_eq!(first.pixels[0], [red, green, blue, 255]);
    }

    #[test]
    fn what_a_pack_cannot_have_is_an_error() {
        for (set, contents, wanted) in [
            (
                "A.sticker",
                r#"{"properties": {"filename": "no.png"}}"#,
                "no.png is missing",
            ),
            (
                "A.stickersequence",
                r#"{"frames": [{"filename": "no.png"}]}"#,
                "no.png is missing",
            ),
            (
                "A.stickersequence",
                r#"{"frames": [{"filename": "a.png"}], "properties": {"duration": "5"}}"#,
                "`duration` has to be a number",
            ),
        ] {
            let folder = pack("errors", "{}", &[(set, contents)]);
            let error = compile(&folder, "a.", &[]).unwrap_err();
            assert!(error.contains(wanted), "{error}");
        }
        let frames = r#"{"frames": [{"filename": "a.png"}]}"#;
        let folder = pack("gif", "{}", &[("A.stickersequence", frames)]);
        fs::write(folder.join("A.stickersequence/a.png"), "GIF89a").unwrap();
        let error = compile(&folder, "a.", &[]).unwrap_err();
        assert!(error.contains("only be PNG and JPEG"), "{error}");
        let folder = pack("strings", "{}", &[]);
        let error = compile(&folder, "a.", &["Red fruit:de:/no.strings"]).unwrap_err();
        assert!(error.contains("/no.strings is missing"), "{error}");
        // A pack without stickers is fine.
        let pack = compile(&folder, "a.", &[]).unwrap();
        assert!(!info(&pack).contains("IMStickers\""));
    }
}
