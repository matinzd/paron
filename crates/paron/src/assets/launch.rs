//! Launch images: the pictures that an app showed while it started, before launch storyboards.
//!
//! Each picture has one of a few fixed places, and becomes a file beside `Assets.car` that the
//! `Info.plist` names. The rules are from the output of `actool` 27.2.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::assets::catalog::{contents, is_unassigned, list, png_size, text};
use crate::formats::json::Json;
use crate::formats::plist::{Plist, PlistDict};
use crate::formats::{heif, jpeg, png};

/// What a target asks of its launch images.
#[derive(Debug, Clone, Copy)]
pub struct Options<'a> {
    /// `ASSETCATALOG_COMPILER_LAUNCHIMAGE_NAME`.
    pub name: &'a str,
    pub is_for_phone: bool,
    pub is_for_pad: bool,
}

/// What a set of launch images puts in the bundle.
#[derive(Debug, Default)]
pub(super) struct Compiled {
    /// The name in the bundle, and the picture.
    pub files: BTreeMap<String, PathBuf>,
    /// The name of a black picture. Without any for an iPhone, the app does not fill its screen.
    pub black: Option<String>,
    /// The entries of the `Info.plist`.
    pub info: Vec<(String, Plist)>,
    pub warnings: Vec<String>,
}

/// The picture for an iPhone of 4 inches, in which nothing is.
pub(super) const BLACK: &[u8] = include_bytes!("black.png");

/// The places before iOS 7 have no version, and an app names them all with one key.
struct Place {
    is_pad: bool,
    subtype: Option<&'static str>,
    version: Option<&'static str>,
    is_landscape: bool,
    scales: &'static [u32],
    /// The width and the height of the screen, which the device holds upright.
    points: (u32, u32),
    /// What comes after the name of the set.
    suffix: &'static str,
}

const PHONE: Place = Place {
    is_pad: false,
    subtype: None,
    version: None,
    is_landscape: false,
    scales: &[1, 2],
    points: (320, 480),
    suffix: "",
};

const PAD: Place = Place {
    is_pad: true,
    points: (768, 1024),
    suffix: "-Portrait",
    ..PHONE
};

/// The one that says that an app fills a screen of 4 inches.
const FOUR_INCHES: Place = Place {
    subtype: Some("retina4"),
    version: Some("7.0"),
    scales: &[2],
    points: (320, 568),
    suffix: "-700-568h",
    ..PHONE
};

/// A place for iOS 8 and later.
const fn newer(
    subtype: &'static str,
    version: &'static str,
    scales: &'static [u32],
    points: (u32, u32),
    is_landscape: bool,
    suffix: &'static str,
) -> Place {
    Place {
        is_pad: false,
        subtype: Some(subtype),
        version: Some(version),
        is_landscape,
        scales,
        points,
        suffix,
    }
}

/// In the order of the `Info.plist`.
#[rustfmt::skip]
const PLACES: [Place; 17] = [
    newer("2688h", "12.0", &[3], (414, 896), false, "-1200-Portrait-2688h"),
    newer("2688h", "12.0", &[3], (414, 896), true, "-1200-Landscape-2688h"),
    newer("1792h", "12.0", &[2], (414, 896), false, "-1200-Portrait-1792h"),
    newer("1792h", "12.0", &[2], (414, 896), true, "-1200-Landscape-1792h"),
    newer("2436h", "11.0", &[3], (375, 812), false, "-1100-Portrait-2436h"),
    newer("2436h", "11.0", &[3], (375, 812), true, "-1100-Landscape-2436h"),
    newer("736h", "8.0", &[3], (414, 736), false, "-800-Portrait-736h"),
    newer("736h", "8.0", &[3], (414, 736), true, "-800-Landscape-736h"),
    newer("667h", "8.0", &[2], (375, 667), false, "-800-667h"),
    Place { version: Some("7.0"), scales: &[2], suffix: "-700", ..PHONE },
    FOUR_INCHES,
    Place { version: Some("7.0"), suffix: "-700-Portrait", ..PAD },
    Place { version: Some("7.0"), is_landscape: true, suffix: "-700-Landscape", ..PAD },
    PHONE,
    Place { version: None, suffix: "-568h", ..FOUR_INCHES },
    PAD,
    Place { is_landscape: true, suffix: "-Landscape", ..PAD },
];

impl Place {
    fn is_of(&self, image: &Json, scale: u32) -> bool {
        let orientation = if self.is_landscape {
            "landscape"
        } else {
            "portrait"
        };
        let is_whole = is_full_screen(image)
            // Before iOS 7, a picture for an iPad could leave out the status bar.
            || (self.is_pad
                && self.version.is_none()
                && text(image, "extent") == Some("to-status-bar"));
        text(image, "idiom") == Some(if self.is_pad { "ipad" } else { "iphone" })
            && self.subtype == text(image, "subtype")
            && self.version == text(image, "minimum-system-version")
            && text(image, "orientation") == Some(orientation)
            && self.scales.contains(&scale)
            && is_whole
    }

    fn pixels(&self, scale: u32, has_status_bar: bool) -> (u32, u32) {
        let (width, height) = match (self.points, self.is_landscape) {
            ((width, height), true) => (height, width),
            (points, false) => points,
        };
        let bar = if has_status_bar { 0 } else { 20 };
        (width * scale, (height - bar) * scale)
    }

    fn info(&self, name: &str, version: &str) -> Plist {
        let (width, height) = self.points;
        let orientation = if self.is_landscape {
            "Landscape"
        } else {
            "Portrait"
        };
        let entries = [
            ("UILaunchImageMinimumOSVersion", version.to_string()),
            ("UILaunchImageName", format!("{name}{}", self.suffix)),
            ("UILaunchImageOrientation", orientation.to_string()),
            ("UILaunchImageSize", format!("{{{width}, {height}}}")),
        ];
        let entries = entries.map(|(key, value)| (key.to_string(), Plist::String(value)));
        Plist::Dict(PlistDict::from_entries(entries.into()))
    }
}

fn is_full_screen(image: &Json) -> bool {
    text(image, "extent") == Some("full-screen")
}

/// The endings of the pictures that `actool` turns into PNG files.
const CONVERTED: [&str; 6] = ["jpg", "jpeg", "jpe", "heic", "heif", "pdf"];

const PDF_SIGNATURE: &[u8] = b"%PDF";

/// How a GIF, a TIFF, a BMP, a JPEG 2000 and a Photoshop file start. `paron` does not read their size.
const OTHER_PICTURES: [&[u8]; 6] = [
    b"GIF8",
    b"II*\0",
    b"MM\0*",
    b"BM",
    b"\0\0\0\x0cjP  ",
    b"8BPS",
];

/// The size of a picture, for which its content counts, and not its name.
fn size_of(file: &[u8]) -> Option<(f64, f64)> {
    if file.starts_with(PDF_SIGNATURE) {
        return vector::pdf_page_size(file.to_vec()).ok();
    }
    let jpeg = || jpeg::inspect(file).ok().map(|it| (it.width, it.height));
    let heif = || heif::inspect(file).ok().map(|it| (it.width, it.height));
    let (width, height) = png_size(file).or_else(jpeg).or_else(heif)?;
    Some((f64::from(width), f64::from(height)))
}

/// Whether a picture has the wanted size. The library for PDF files counts with 32 bits, so a box that
/// does not start at a whole number is not exact.
fn is_size((width, height): (f64, f64), wanted: (u32, u32)) -> bool {
    let is_same = |is: f64, wanted: u32| (is - f64::from(wanted)).abs() < 0.001;
    is_same(width, wanted.0) && is_same(height, wanted.1)
}

pub(super) fn compile(set: &Path, options: Options<'_>) -> Result<Compiled, String> {
    let mut out = Compiled::default();
    let contents = contents(set)?;
    let name = options.name;
    let mut used = [false; PLACES.len()];
    let mut taken = BTreeSet::new();
    // A picture that is there, but not for this app.
    let mut has_other = false;
    let mut has_unsupported = false;
    let mut images: Vec<&Json> = list(&contents, "images").collect();
    // One for the full screen replaces one without the bar. Of two for the same place, the name of
    // the file decides, also when the first one cannot be used.
    images.sort_by_key(|it| (is_full_screen(it), text(it, "filename")));
    for image in images {
        let Some(file) = text(image, "filename") else {
            continue;
        };
        let scale = match text(image, "scale") {
            Some("1x") => 1,
            Some("2x") => 2,
            Some("3x") => 3,
            _ => 0,
        };
        let index = PLACES.iter().position(|it| it.is_of(image, scale));
        let Some(index) = index.filter(|_| !is_unassigned(image)) else {
            let message = format!("{file} has no place in a set of launch images: left out");
            out.warnings.push(message);
            continue;
        };
        if !taken.insert((index, scale, is_full_screen(image))) {
            let message = format!("{file} is for the place of another picture: left out");
            out.warnings.push(message);
            continue;
        }
        let place = &PLACES[index];
        let is_wanted = if place.is_pad {
            options.is_for_pad
        } else {
            options.is_for_phone
        };
        let path = set.join(file);
        if file.contains('/') || !path.is_file() {
            if is_wanted {
                out.warnings.push(format!("{file} is missing"));
            }
            continue;
        }
        if !is_wanted {
            has_other = true;
            continue;
        }
        let content = fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let kind = path.extension().unwrap_or_default().to_ascii_lowercase();
        let is_named_png = kind == "png";
        let is_known = is_named_png || CONVERTED.iter().any(|it| kind == *it);
        let unsupported =
            format!("{file} is not a PNG file, which is not supported here: left out");
        let Some((width, height)) = size_of(&content).filter(|_| is_known) else {
            if is_named_png && OTHER_PICTURES.iter().any(|it| content.starts_with(it)) {
                has_unsupported = true;
                out.warnings.push(unsupported);
            } else {
                has_other = true;
                out.warnings
                    .push(format!("{file} is not an image for this: left out"));
            }
            continue;
        };
        let wanted = place.pixels(scale, is_full_screen(image));
        if !is_size((width, height), wanted) {
            has_other = true;
            out.warnings.push(format!(
                "{file} is {width}x{height} but should be {}x{}: left out",
                wanted.0, wanted.1
            ));
            continue;
        }
        // `actool` does not look into a file with the name of a PNG.
        let is_copied = content.starts_with(png::SIGNATURE)
            || is_named_png && !content.starts_with(PDF_SIGNATURE);
        if !is_copied {
            has_unsupported = true;
            out.warnings.push(unsupported);
            continue;
        }
        used[index] = true;
        let scale = match scale {
            1 => String::new(),
            scale => format!("@{scale}x"),
        };
        let device = if place.is_pad { "~ipad" } else { "" };
        let target = format!("{name}{}{scale}{device}.png", place.suffix);
        out.files.insert(target, path);
    }
    let four_inches = PLACES.iter().position(|it| it.suffix == FOUR_INCHES.suffix);
    let four_inches = four_inches.unwrap_or_default();
    if out.files.is_empty() {
        if has_other && !has_unsupported {
            let reasons = out.warnings.iter().map(|it| format!("\n    {it}"));
            return Err(format!(
                "{}: no launch image is for this app{}",
                set.display(),
                reasons.collect::<String>()
            ));
        }
        if options.is_for_phone {
            used[four_inches] = true;
            out.black = Some(format!("{name}{}@2x.png", FOUR_INCHES.suffix));
        }
    } else {
        let message = "launch images are deprecated since iOS 13: use a launch storyboard";
        out.warnings.push(message.to_string());
        if options.is_for_phone && !used[four_inches] {
            let message = "an iPhone of 4 inches needs a launch image for iOS 7 and later";
            out.warnings.push(message.to_string());
        }
    }
    let used: Vec<&Place> = PLACES
        .iter()
        .zip(used)
        .filter_map(|(it, is_used)| is_used.then_some(it))
        .collect();
    if used.iter().any(|it| it.version.is_none()) {
        out.info.push((
            "UILaunchImageFile".to_string(),
            Plist::String(name.to_string()),
        ));
    }
    let images: Vec<Plist> = used
        .iter()
        .filter_map(|it| Some(it.info(name, it.version?)))
        .collect();
    if !images.is_empty() {
        out.info
            .push(("UILaunchImages".to_string(), Plist::Array(images)));
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::assets::catalog;

    /// The start of a PNG file of this size.
    pub(crate) fn picture((width, height): (u32, u32)) -> Vec<u8> {
        let (width, height) = (width.to_be_bytes(), height.to_be_bytes());
        [png::SIGNATURE, b"\0\0\0\x0dIHDR", &width, &height].concat()
    }

    /// The start of a JPEG file of this size.
    fn jpeg((width, height): (u32, u32)) -> Vec<u8> {
        let (width, height) = ((width as u16).to_be_bytes(), (height as u16).to_be_bytes());
        [
            &jpeg::SIGNATURE[..2],
            b"\xff\xc0\0\x09\x08",
            &height,
            &width,
            b"\x03\0",
        ]
        .concat()
    }

    fn pdf(boxes: &str) -> Vec<u8> {
        let mut file = b"%PDF-1.4\n".to_vec();
        let page = format!("/Type /Page /Parent 2 0 R {boxes}");
        let objects = [
            "/Type /Catalog /Pages 2 0 R",
            "/Type /Pages /Kids [3 0 R] /Count 1",
            &page,
        ];
        let mut places = String::new();
        for (index, object) in objects.iter().enumerate() {
            places += &format!("{:010} 00000 n \n", file.len());
            file.extend(format!("{} 0 obj << {object} >> endobj\n", index + 1).bytes());
        }
        let start = file.len();
        let end = format!(
            "xref\n0 4\n0000000000 65535 f \n{places}trailer << /Size 4 /Root 1 0 R >>\n\
             startxref\n{start}\n%%EOF\n"
        );
        file.extend(end.bytes());
        file
    }

    const BOTH: Options<'_> = Options {
        name: "Launch",
        is_for_phone: true,
        is_for_pad: true,
    };

    /// A picture for an iPhone X and one for an iPhone of 4 inches, in this order.
    const IMAGES: &str = r#"
        {"idiom": "iphone", "subtype": "2436h", "scale": "3x", "orientation": "portrait",
         "extent": "full-screen", "minimum-system-version": "11.0", "filename": "x.png"},
        {"idiom": "iphone", "subtype": "retina4", "scale": "2x", "orientation": "portrait",
         "extent": "full-screen", "minimum-system-version": "7.0", "filename": "four.png"}"#;

    /// Compile the pictures with a set in this folder of a catalogue.
    fn compile_in(
        name: &str,
        place: &str,
        images: &str,
        files: &[(&str, (u32, u32))],
        options: Options<'_>,
    ) -> Result<catalog::Compiled, String> {
        let root = std::env::temp_dir().join(format!("paron_launch_{name}"));
        let _ = fs::remove_dir_all(&root);
        let catalog = root.join("A.xcassets");
        let set = catalog.join(place).join("Launch.launchimage");
        fs::create_dir_all(&set).unwrap();
        let space = r#"{"properties": {"provides-namespace": true}}"#;
        fs::write(set.parent().unwrap().join("Contents.json"), space).unwrap();
        fs::write(
            set.join("Contents.json"),
            format!(r#"{{"images": [{images}]}}"#),
        )
        .unwrap();
        for (file, size) in files {
            let content = match *size {
                (0, 0) => b"not a picture".to_vec(),
                (0, _) => b"GIF89a".to_vec(),
                size if file.starts_with("jpeg") || file.ends_with(".jpg") => jpeg(size),
                (width, height) if file.ends_with(".pdf") => {
                    pdf(&format!("/MediaBox [0 0 {width} {height}]"))
                }
                size => picture(size),
            };
            fs::write(set.join(file), content).unwrap();
        }
        let options = catalog::Options {
            launch_image: Some(options),
            ..catalog::Options::default()
        };
        let compiled = catalog::compile(&[catalog], options);
        fs::remove_dir_all(&root).unwrap();
        compiled
    }

    /// The files, and what the warnings say.
    fn outcome(compiled: &catalog::Compiled) -> (Vec<&str>, Vec<&str>) {
        let files = compiled.loose.keys().chain(compiled.drawn.keys());
        let warnings = compiled
            .warnings
            .iter()
            .map(|it| it.split_once(": ").unwrap().1);
        (files.map(String::as_str).collect(), warnings.collect())
    }

    const OLD: &str = "launch images are deprecated since iOS 13: use a launch storyboard";
    const FOUR_NEEDED: &str = "an iPhone of 4 inches needs a launch image for iOS 7 and later";
    const X: &str = "Launch-1100-Portrait-2436h@3x.png";
    const FOUR: &str = "Launch-700-568h@2x.png";

    #[test]
    fn a_picture_that_does_not_fit_is_left_out() {
        let four = ("four.png", (640, 1136));
        let compiled = |name: &str, files: &[_]| compile_in(name, "", IMAGES, files, BOTH);
        let both = compiled("both", &[("x.png", (1125, 2436)), four]).unwrap();
        assert_eq!(outcome(&both), (vec![X, FOUR], vec![OLD]));
        let wrong = compiled("wrong", &[("x.png", (100, 100)), four]).unwrap();
        let message = "x.png is 100x100 but should be 1125x2436: left out";
        assert_eq!(outcome(&wrong), (vec![FOUR], vec![message, OLD]));
        let missing = compiled("missing", &[("x.png", (1125, 2436))]).unwrap();
        let messages = vec!["four.png is missing", OLD, FOUR_NEEDED];
        assert_eq!(outcome(&missing), (vec![X], messages));
        let error = compiled("no_size", &[("x.png", (100, 100))]).unwrap_err();
        let reasons =
            "no launch image is for this app\n    four.png is missing\n    x.png is 100x100";
        assert!(error.contains(reasons), "{error}");

        // No device has this size.
        let images = IMAGES.replace("2436h", "2796h");
        let files = [("x.png", (1290, 2796)), four];
        let unknown = compile_in("unknown", "", &images, &files, BOTH).unwrap();
        let message = "x.png has no place in a set of launch images: left out";
        assert_eq!(outcome(&unknown), (vec![FOUR], vec![message, OLD]));
        let images = IMAGES
            .replacen('{', r#"{"unassigned": true, "#, 2)
            .replacen(r#""unassigned": true"#, r#""unassigned": false"#, 1);
        let files = [("x.png", (1125, 2436)), four];
        let unassigned = compile_in("unassigned", "", &images, &files, BOTH).unwrap();
        let message = "four.png has no place in a set of launch images: left out";
        assert_eq!(
            outcome(&unassigned),
            (vec![X], vec![message, OLD, FOUR_NEEDED])
        );
    }

    #[test]
    fn one_picture_is_in_a_place() {
        let image = |file: &str, extent: &str| {
            format!(
                r#"{{"idiom": "ipad", "scale": "1x", "orientation": "portrait", "extent": "{extent}",
                     "filename": "{file}"}}"#
            )
        };
        let whole = |file: &str| image(file, "full-screen");
        let pad = Options {
            is_for_phone: false,
            ..BOTH
        };
        let screen = (768, 1024);
        let compiled = |images: &[String], files: &[_]| {
            compile_in("place", "", &images.join(","), files, pad).unwrap()
        };
        let source = |it: &catalog::Compiled| {
            let path = &it.loose["Launch-Portrait~ipad.png"];
            path.file_name().unwrap().to_str().unwrap().to_string()
        };
        // The one for the full screen, in both orders.
        let mut images = [whole("z.png"), image("a.png", "to-status-bar")];
        for _ in 0..2 {
            let both = compiled(&images, &[("z.png", screen), ("a.png", (768, 1004))]);
            assert_eq!(source(&both), "z.png");
            assert_eq!(outcome(&both).1, [OLD]);
            images.reverse();
        }
        // The one with the first name, in both orders.
        let mut images = [whole("b.png"), whole("a.png")];
        let left_out = "b.png is for the place of another picture: left out";
        for _ in 0..2 {
            let both = compiled(&images, &[("a.png", screen), ("b.png", screen)]);
            assert_eq!(source(&both), "a.png");
            assert_eq!(outcome(&both).1, [left_out, OLD]);
            let second = compiled(&images, &[("b.png", screen)]);
            let messages = vec!["a.png is missing", left_out];
            assert_eq!(outcome(&second), (vec![], messages));
            images.reverse();
        }
    }

    #[test]
    fn the_name_of_the_catalogue_decides_between_two_sets() {
        let root = std::env::temp_dir().join("paron_launch_two");
        let _ = fs::remove_dir_all(&root);
        let catalogs = [
            ("z/A", ""),
            ("a/B", ""),
            ("a/a", ""),
            ("y/A", ""),
            ("x/B", "Alpha"),
            ("x/A", "Zed"),
            ("w/A", "a/b"),
            ("w/B", "a-c"),
        ];
        let catalogs = catalogs.map(|(name, folder)| {
            let catalog = root.join(format!("{name}.xcassets"));
            let set = catalog.join(folder).join("Launch.launchimage");
            fs::create_dir_all(&set).unwrap();
            fs::write(
                set.join("Contents.json"),
                format!(r#"{{"images": [{IMAGES}]}}"#),
            )
            .unwrap();
            fs::write(set.join("x.png"), picture((1125, 2436))).unwrap();
            catalog
        });
        let [last, second, third, first, alpha, zed, slash, dash] = &catalogs;
        for (order, wanted) in [
            (vec![last, second, third, first], first),
            (vec![third, second, last], last),
            (vec![third, second], second),
            // The place in the catalogue counts more, as one text: `L` is after `Alpha`.
            (vec![zed, alpha], alpha),
            (vec![zed, third], third),
            (vec![first, alpha], alpha),
            (vec![slash, dash], dash),
        ] {
            let options = catalog::Options {
                launch_image: Some(BOTH),
                ..catalog::Options::default()
            };
            let order: Vec<PathBuf> = order.into_iter().cloned().collect();
            let compiled = catalog::compile(&order, options).unwrap();
            assert!(compiled.loose[X].starts_with(wanted), "{order:?}");
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn an_app_for_an_iphone_fills_its_screen_without_a_picture() {
        let compiled = compile_in("black", "", "", &[], BOTH).unwrap();
        assert_eq!(outcome(&compiled), (vec![FOUR], vec![]));
        let image = png::decode(&compiled.drawn[FOUR]).unwrap();
        assert_eq!((image.width, image.height), (640, 1136));
        assert_eq!(compiled.launch_info.len(), 1);
        let options = Options {
            is_for_phone: false,
            ..BOTH
        };
        let files = [("x.png", (1125, 2436))];
        let error = compile_in("pad", "", IMAGES, &files, options).unwrap_err();
        assert!(
            error.ends_with("no launch image is for this app"),
            "{error}"
        );
        // `actool` makes a PNG of the JPEG, so this set is not an error.
        let images = format!(
            r#"{IMAGES}, {{"idiom": "ipad", "scale": "1x", "orientation": "portrait",
                "extent": "full-screen", "filename": "pad.jpg"}}"#
        );
        let compile_pad = |file: &str, size: (u32, u32)| {
            let files = [("x.png", (1125, 2436)), (file, size)];
            compile_in(
                "jpeg",
                "",
                &images.replace("pad.jpg", file),
                &files,
                options,
            )
        };
        for file in ["pad.jpg", "pad.pdf"] {
            let compiled = compile_pad(file, (768, 1024)).unwrap();
            let message =
                format!("{file} is not a PNG file, which is not supported here: left out");
            assert_eq!(outcome(&compiled), (vec![], vec![&*message]));
        }
        // With the name of a PNG, it takes the file as it is, and it knows a PNG by its content.
        for file in ["jpeg.png", "picture.heic", "picture.jpe", "picture.heif"] {
            let compiled = compile_pad(file, (768, 1024)).unwrap();
            let expected = (vec!["Launch-Portrait~ipad.png"], vec![OLD]);
            assert_eq!(outcome(&compiled), expected, "{file}");
        }
        // The part that is cut off counts too, and nothing is rounded.
        let cropped = pdf("/MediaBox [0 0 768.5 1024] /CropBox [0 0 100 100]");
        assert_eq!(size_of(&cropped), Some((768.5, 1024.0)));
        let moved = pdf("/MediaBox [100.2 0 868.2 1024]");
        assert!(is_size(size_of(&moved).unwrap(), (768, 1024)));
        assert!(!is_size((768.5, 1024.0), (768, 1024)));
        let gif = compile_pad("gif.png", (0, 1)).unwrap();
        let message = "gif.png is not a PNG file, which is not supported here: left out";
        assert_eq!(outcome(&gif), (vec![], vec![message]));
        // It refuses these.
        for (file, size, reason) in [
            ("pad.jpg", (100, 100), "is 100x100 but should be 768x1024"),
            ("pad.jpg", (0, 0), "is not an image for this"),
            ("pad.png", (0, 0), "is not an image for this"),
            ("pad.pdf", (384, 512), "is 384x512 but should be 768x1024"),
            ("pad.pdf", (0, 0), "is not an image for this"),
            ("pad.tiff", (768, 1024), "is not an image for this"),
        ] {
            let error = compile_pad(file, size).unwrap_err();
            assert!(error.contains(&format!("{file} {reason}")), "{error}");
        }
        let compiled = compile_in("pad", "", IMAGES, &[], options).unwrap();
        assert_eq!(outcome(&compiled), (vec![], vec![]));
        assert_eq!(compiled.launch_info, []);
    }

    #[test]
    fn a_set_that_the_app_cannot_find_is_an_error() {
        let options = Options {
            name: "Other",
            ..BOTH
        };
        let error = compile_in("other", "", IMAGES, &[], options).unwrap_err();
        assert_eq!(error, "no set of launch images is called `Other`");
        let error = compile_in("space", "Space", IMAGES, &[], BOTH).unwrap_err();
        assert!(error.contains("a folder with a namespace"), "{error}");
    }
}
