//! Compiling asset catalogues, `.xcassets`, into an `Assets.car`.
//!
//! Image sets and the app icon compile. An image this cannot encode ships as a
//! loose file instead, because `imageNamed:` also looks for a file of the requested
//! name in the bundle: `Photo.imageset` with a 2x image becomes `Photo@2x.png`.
//! Content that cannot reach the app either way, such as a colour set, is named in a
//! warning.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::assets::car_writer::{self, Asset, Kind, Variant};
use crate::assets::rendition::{self, Intent};
use crate::formats::json::{self, Json};
use crate::formats::{jpeg, png};

/// What a target asks of its catalogues.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options<'a> {
    /// `ASSETCATALOG_COMPILER_APPICON_NAME`.
    pub app_icon: Option<&'a str>,
    /// The deployment target.
    pub minimum_os: Option<&'a str>,
    /// Write no `Assets.car`, because the app already has one: ship loose files.
    pub loose: bool,
}

/// What the catalogues of a target put in its bundle.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Compiled {
    /// The `Assets.car`, unless nothing went into it.
    pub car: Option<Vec<u8>>,
    /// Files to copy: the path in the bundle, and the file.
    pub loose: BTreeMap<String, PathBuf>,
    pub icon: Option<AppIcon>,
    /// What did not make it, each one line.
    pub warnings: Vec<String>,
}

/// How the app's `Info.plist` names its icon.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct AppIcon {
    /// The name in `Assets.car`, when it is there.
    pub name: Option<String>,
    /// The loose files, without scale and extension: `AppIcon60x60`.
    pub files: Vec<String>,
    /// The ones only an iPad uses.
    pub pad_files: Vec<String>,
}

/// Compile `catalogs`, all those of one target, which share one `Assets.car`.
pub fn compile(catalogs: &[PathBuf], options: Options<'_>) -> Result<Compiled, String> {
    let mut compiler = Compiler {
        options,
        images: BTreeMap::new(),
        names: BTreeSet::new(),
        icon_sets: Vec::new(),
        out: Compiled::default(),
    };
    for catalog in catalogs {
        compiler.folder(catalog, "")?;
    }
    compiler.app_icon()?;
    if !compiler.images.is_empty() {
        let assets: Vec<Asset> = compiler.images.into_values().collect();
        let minimum_os = options.minimum_os.unwrap_or_default();
        compiler.out.car = Some(car_writer::write(&assets, minimum_os)?);
    }
    Ok(compiler.out)
}

struct Compiler<'a> {
    options: Options<'a>,
    /// What goes into the catalogue, by name.
    images: BTreeMap<String, Asset>,
    /// The image sets seen so far, compiled or loose.
    names: BTreeSet<String>,
    icon_sets: Vec<PathBuf>,
    out: Compiled,
}

/// One image a set lists.
struct Entry<'a> {
    file: &'a str,
    path: PathBuf,
    variant: Variant,
    json: &'a Json,
}

/// The idioms of an iOS app, as `actool` numbers them.
const PHONE: u16 = 1;
const PAD: u16 = 2;
const MARKETING: u16 = 6;

impl Compiler<'_> {
    fn warn(&mut self, path: &Path, message: &str) {
        self.out
            .warnings
            .push(format!("{}: {message}", path.display()));
    }

    /// Read a catalogue, or a folder in one, whose assets are named after `prefix`.
    fn folder(&mut self, folder: &Path, prefix: &str) -> Result<(), String> {
        let read = |error| format!("{}: {error}", folder.display());
        let mut entries = fs::read_dir(folder)
            .map_err(read)?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(read)?;
        entries.sort();
        for path in entries.into_iter().filter(|path| path.is_dir()) {
            let text = |part: Option<&std::ffi::OsStr>| {
                part.and_then(|part| part.to_str())
                    .unwrap_or("")
                    .to_string()
            };
            let (stem, extension) = (text(path.file_stem()), text(path.extension()));
            match extension.as_str() {
                "imageset" => self.image_set(&path, format!("{prefix}{stem}"))?,
                "appiconset" => self.icon_sets.push(path),
                "colorset" => {
                    // A new project has one with no colour in it.
                    let contents = contents(&path)?;
                    if list(&contents, "colors").any(|color| color.get("color").is_some()) {
                        self.warn(&path, "colour sets are not supported: left out");
                    }
                }
                "symbolset"
                | "dataset"
                | "spriteatlas"
                | "launchimage"
                | "brandassets"
                | "stickerpack"
                | "stickersequence"
                | "sticker"
                | "stickersiconset"
                | "imagestack"
                | "imagestacklayer"
                | "cubetextureset"
                | "textureset"
                | "mipmapset"
                | "arresourcegroup"
                | "arimageset"
                | "arobjectset"
                | "complicationset"
                | "gcdashboardimage"
                | "gcleaderboard"
                | "gcleaderboardset"
                | "iconset"
                | "solidimagestack"
                | "solidimagestacklayer" => {
                    self.warn(
                        &path,
                        &format!("a `.{extension}` is not supported: left out"),
                    );
                }
                _ => {
                    let namespace = contents(&path)?
                        .get("properties")
                        .and_then(|properties| properties.get("provides-namespace"))
                        == Some(&Json::Bool(true));
                    let name = text(path.file_name());
                    let prefix = if namespace {
                        format!("{prefix}{name}/")
                    } else {
                        prefix.to_string()
                    };
                    self.folder(&path, &prefix)?;
                }
            }
        }
        Ok(())
    }

    fn image_set(&mut self, set: &Path, name: String) -> Result<(), String> {
        let contents = contents(set)?;
        if !self.names.insert(name.clone()) {
            self.warn(
                set,
                &format!("another image set is called `{name}`: this one is left out"),
            );
            return Ok(());
        }
        // An entry for a case that a catalogue here cannot tell apart, such as a
        // compact height, only stands in for a general one that is missing.
        let (special, general): (Vec<Entry>, Vec<Entry>) = self
            .entries(set, &contents)
            .into_iter()
            .partition(|entry| special_case(entry.json).is_some());
        let mut chosen: BTreeMap<Variant, Entry> = BTreeMap::new();
        for entry in general.into_iter().chain(special) {
            let why = special_case(entry.json);
            if let Some(key) = why {
                self.warn(
                    set,
                    &format!(
                        "`{key}` is not supported: {} is not used for it",
                        entry.file
                    ),
                );
            } else if chosen.contains_key(&entry.variant) {
                self.warn(
                    set,
                    &format!(
                        "{} is for the same case as another image: left out",
                        entry.file
                    ),
                );
            }
            chosen.entry(entry.variant).or_insert(entry);
        }
        for key in ["resizing", "alignment-insets"] {
            if chosen.values().any(|entry| entry.json.get(key).is_some()) {
                self.warn(
                    set,
                    &format!("`{key}` is not supported: the image has none"),
                );
            }
        }

        let intent = contents
            .get("properties")
            .and_then(|properties| properties.get("template-rendering-intent"))
            .and_then(Json::as_str);
        let intent = match intent {
            Some("original") => Intent::Original,
            Some("template") => Intent::Template,
            _ => Intent::Automatic,
        };
        let mut renditions = Vec::new();
        for (variant, entry) in &chosen {
            let encoded = if self.options.loose {
                Err("the app has an Assets.car that was compiled elsewhere".to_string())
            } else {
                encode_image(entry, intent).map_err(|error| format!("{}: {error}", entry.file))
            };
            match encoded {
                Ok(rendition) => renditions.push((*variant, rendition)),
                Err(error) => {
                    self.loose_images(set, &name, &chosen, &error);
                    return Ok(());
                }
            }
        }
        if !renditions.is_empty() {
            let kind = Kind::Image;
            self.images.insert(
                name.clone(),
                Asset {
                    name,
                    kind,
                    renditions,
                },
            );
        }
        Ok(())
    }

    /// Ship a set as files, under the names `imageNamed:` tries.
    fn loose_images(
        &mut self,
        set: &Path,
        name: &str,
        images: &BTreeMap<Variant, Entry<'_>>,
        why: &str,
    ) {
        self.warn(
            set,
            &format!("{why}: shipped as loose files, without any dark variant or rendering intent"),
        );
        for (variant, entry) in images {
            let extension = extension(&entry.path);
            if !matches!(extension, "png" | "PNG") {
                self.warn(
                    set,
                    &format!("the app finds {} only as `{name}.{extension}`", entry.file),
                );
            }
            let device = match variant.idiom {
                0 => "",
                PHONE => "~iphone",
                PAD => "~ipad",
                _ => continue,
            };
            if !variant.dark {
                self.out.loose.insert(
                    format!("{name}{}{device}.{extension}", suffix(variant.scale)),
                    entry.path.clone(),
                );
            }
        }
    }

    /// The images of a set that have a file and are for iOS.
    fn entries<'a>(&mut self, set: &Path, contents: &'a Json) -> Vec<Entry<'a>> {
        let mut entries = Vec::new();
        for json in list(contents, "images") {
            let text = |key: &str| json.get(key).and_then(Json::as_str);
            // An empty well, or a file Xcode found no place for.
            let Some(file) = text("filename").filter(|_| json.get("unassigned").is_none()) else {
                continue;
            };
            let idiom = match text("idiom") {
                None | Some("universal") if matches!(text("platform"), None | Some("ios")) => 0,
                Some("iphone") => PHONE,
                Some("ipad") => PAD,
                Some("car") => 4,
                Some("ios-marketing") => MARKETING,
                // Another platform's, which `actool` leaves out too.
                _ => continue,
            };
            let path = set.join(file);
            if !path.is_file() {
                self.warn(set, &format!("{file} is missing"));
                continue;
            }
            entries.push(Entry {
                file,
                path,
                variant: Variant {
                    dark: appearance(json) == Some("dark"),
                    scale: match text("scale") {
                        Some("2x") => 2,
                        Some("3x") => 3,
                        _ => 1,
                    },
                    idiom,
                    icon_index: 0,
                },
                json,
            });
        }
        entries
    }

    /// Compile the set that is the app's icon.
    fn app_icon(&mut self) -> Result<(), String> {
        let sets = std::mem::take(&mut self.icon_sets);
        let Some(first) = sets.first() else {
            return Ok(());
        };
        let name = |set: &Path| {
            let stem = set.file_stem().and_then(|stem| stem.to_str());
            stem.unwrap_or_default().to_string()
        };
        let wanted = self.options.app_icon.filter(|wanted| !wanted.is_empty());
        let named = sets
            .iter()
            .find(|set| wanted.is_some_and(|wanted| name(set) == wanted));
        if let (Some(wanted), None) = (wanted, named) {
            self.warn(
                first,
                &format!("no app icon is called `{wanted}`: this one is used"),
            );
        }
        let set = named.unwrap_or(first);
        for other in sets.iter().filter(|other| *other != set) {
            self.warn(other, "this is not the app's icon: left out");
        }

        let contents = contents(set)?;
        let mut entries = self.entries(set, &contents);
        entries.retain(|entry| {
            let special = special_case(entry.json).or_else(|| appearance(entry.json));
            if let Some(case) = special {
                let file = entry.file;
                self.warn(
                    set,
                    &format!("a `{case}` icon is not supported: {file} is left out"),
                );
            }
            special.is_none()
        });
        if entries.is_empty() {
            return Ok(());
        }
        let encoded = if self.options.loose {
            Err("the app has an Assets.car that was compiled elsewhere".to_string())
        } else {
            encode_icon(&name(set), &entries)
        };
        let icon = match encoded {
            Ok((renditions, warnings)) => {
                for warning in warnings {
                    self.warn(set, &warning);
                }
                let name = name(set);
                let asset = Asset {
                    name: name.clone(),
                    kind: Kind::Icon,
                    renditions,
                };
                if self.images.insert(name.clone(), asset).is_some() {
                    self.warn(set, "the image set of the same name is left out");
                }
                self.home_screen_files(name, &entries)
            }
            Err(error) => {
                self.warn(set, &format!("{error}: shipped as loose files"));
                self.loose_icon(&name(set), &entries)
            }
        };
        self.out.icon = Some(icon);
        Ok(())
    }

    /// Ship the two files `actool` leaves beside the catalogue: the iPhone and iPad
    /// home screen icons at 2x.
    fn home_screen_files(&mut self, name: String, entries: &[Entry<'_>]) -> AppIcon {
        let mut icon = AppIcon::default();
        for entry in entries.iter().filter(|entry| entry.variant.scale == 2) {
            let extension = extension(&entry.path);
            let (base, device) = match (size(entry.json), entry.variant.idiom) {
                (Some("60x60"), 0 | PHONE) => (format!("{name}60x60"), ""),
                (Some("76x76"), 0 | PAD) => (format!("{name}76x76"), "~ipad"),
                _ => continue,
            };
            self.out
                .loose
                .insert(format!("{base}@2x{device}.{extension}"), entry.path.clone());
            if device.is_empty() {
                icon.files.push(base);
            } else {
                icon.pad_files.push(base);
            }
        }
        icon.name = Some(name);
        icon
    }

    fn loose_icon(&mut self, name: &str, entries: &[Entry<'_>]) -> AppIcon {
        let mut icon = AppIcon::default();
        for entry in entries {
            let Some(size) = size(entry.json) else {
                continue;
            };
            let base = format!("{name}{size}");
            let (device, files) = match entry.variant.idiom {
                0 | PHONE => ("", &mut icon.files),
                PAD => ("~ipad", &mut icon.pad_files),
                _ => continue,
            };
            if !files.contains(&base) {
                files.push(base.clone());
            }
            let extension = extension(&entry.path);
            self.out.loose.insert(
                format!("{base}{}{device}.{extension}", suffix(entry.variant.scale)),
                entry.path.clone(),
            );
        }
        icon
    }
}

/// The `Contents.json` of a set or a folder, which a folder may do without.
fn contents(folder: &Path) -> Result<Json, String> {
    let path = folder.join("Contents.json");
    if !path.exists() {
        return Ok(Json::Null);
    }
    let text = fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    json::parse(&text).map_err(|error| format!("{}: {error}", path.display()))
}

fn list<'a>(contents: &'a Json, key: &str) -> impl Iterator<Item = &'a Json> {
    let items = match contents.get(key) {
        Some(Json::Array(items)) => items.as_slice(),
        _ => &[],
    };
    items.iter()
}

fn size(json: &Json) -> Option<&str> {
    json.get("size").and_then(Json::as_str)
}

/// The scale as it is in the name of a loose file.
fn suffix(scale: u16) -> &'static str {
    match scale {
        2 => "@2x",
        3 => "@3x",
        _ => "",
    }
}

fn extension(path: &Path) -> &str {
    path.extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("png")
}

/// The one appearance an image is for, when it is for one.
fn appearance(json: &Json) -> Option<&str> {
    let mut appearances = list(json, "appearances");
    let value = appearances.next()?.get("value").and_then(Json::as_str);
    if appearances.next().is_some() {
        return Some("appearances");
    }
    value
}

/// What an image depends on beyond the device, the scale and dark mode.
fn special_case(json: &Json) -> Option<&str> {
    if let Some(value) = appearance(json).filter(|value| *value != "dark") {
        return Some(value);
    }
    let Json::Object(fields) = json else {
        return None;
    };
    fields.iter().find_map(|(key, value)| match key.as_str() {
        "filename" | "idiom" | "scale" | "size" | "platform" | "appearances" | "resizing"
        | "alignment-insets" | "compression-type" | "color-space" | "folder" | "expected-size" => {
            None
        }
        "display-gamut" if value.as_str() == Some("sRGB") => None,
        _ => Some(key.as_str()),
    })
}

fn encode_image(entry: &Entry<'_>, intent: Intent) -> Result<Vec<u8>, String> {
    let scale = entry.variant.scale.into();
    let bytes = fs::read(&entry.path).map_err(|error| error.to_string())?;
    if bytes.starts_with(jpeg::SIGNATURE) {
        let jpeg = jpeg::inspect(&bytes)?;
        if !matches!(jpeg.components, 1 | 3) {
            return Err("a JPEG in print colours is not supported".to_string());
        }
        return Ok(rendition::jpeg(
            jpeg.width,
            jpeg.height,
            jpeg.orientation,
            &bytes,
            intent,
            scale,
            entry.file,
        ));
    }
    let image = decode(&bytes)?;
    if !image.srgb {
        return Err("colours other than sRGB are not supported".to_string());
    }
    Ok(bitmap(&image, intent, scale, entry.file))
}

fn decode(bytes: &[u8]) -> Result<png::Png, String> {
    if !bytes.starts_with(png::SIGNATURE) {
        return Err("only PNG and JPEG images are supported".to_string());
    }
    png::decode(bytes)
}

fn bitmap(image: &png::Png, intent: Intent, scale: u32, source: &str) -> Vec<u8> {
    let pixels: Vec<[u8; 4]> = image
        .pixels
        .iter()
        .map(|&[red, green, blue, alpha]| {
            let premultiply = |color: u8| ((u16::from(color) * u16::from(alpha) + 127) / 255) as u8;
            [
                premultiply(blue),
                premultiply(green),
                premultiply(red),
                alpha,
            ]
        })
        .collect();
    rendition::bitmap(image.width, image.height, &pixels, intent, scale, source)
}

type Renditions = Vec<(Variant, Vec<u8>)>;

/// The renditions of an app icon, and what to warn about: each image, filed under
/// the place of its size among all of them, and for each device a list of its sizes.
fn encode_icon(name: &str, entries: &[Entry<'_>]) -> Result<(Renditions, Vec<String>), String> {
    let mut sized = Vec::new();
    for entry in entries {
        // Points, of which an iPad icon has 83.5: in halves.
        let points = size(entry.json)
            .and_then(|size| size.split('x').next())
            .and_then(|points| points.parse::<f32>().ok())
            .filter(|points| (1.0..=4096.0).contains(points))
            .ok_or_else(|| format!("{} has no size", entry.file))?;
        sized.push(((points * 2.0) as u32, entry));
    }
    let sizes: BTreeSet<u32> = sized.iter().map(|(size, _)| *size).collect();
    let sizes: Vec<u32> = sizes.into_iter().collect();

    let mut renditions: BTreeMap<Variant, Vec<u8>> = BTreeMap::new();
    let mut lists: BTreeMap<u16, BTreeSet<[u32; 3]>> = BTreeMap::new();
    let mut warnings = Vec::new();
    for (size, entry) in sized {
        let bytes = fs::read(&entry.path).map_err(|error| format!("{}: {error}", entry.file))?;
        let image = decode(&bytes).map_err(|error| format!("{}: {error}", entry.file))?;
        if !image.srgb {
            warnings.push(format!("the colours of {} are read as sRGB", entry.file));
        }
        let encoded = bitmap(
            &image,
            Intent::Original,
            entry.variant.scale.into(),
            entry.file,
        );
        let index = sizes.partition_point(|other| *other < size) as u16 + 1;
        // An icon for any device is there once for each.
        let idioms = match entry.variant.idiom {
            0 => [PHONE, PAD].as_slice(),
            _ => std::slice::from_ref(&entry.variant.idiom),
        };
        for &idiom in idioms {
            let variant = Variant {
                idiom,
                icon_index: index,
                ..entry.variant
            };
            renditions.entry(variant).or_insert_with(|| encoded.clone());
            let list = lists.entry(idiom).or_default();
            list.insert([u32::from(index), size / 2, size / 2]);
        }
    }
    let lists = lists.into_iter().map(|(idiom, list)| {
        let sizes: Vec<[u32; 3]> = list.into_iter().map(|[i, w, h]| [w, h, i]).collect();
        let variant = Variant {
            scale: 1,
            idiom,
            ..Variant::default()
        };
        (variant, rendition::icon_sizes(name, &sizes))
    });
    Ok((renditions.into_iter().chain(lists).collect(), warnings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::car::Car;

    const PNG: &str = "AssetsSample/Sources/Assets.xcassets/Sample.imageset/sample.png";

    /// A catalogue called after the test, empty.
    fn catalog(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("xcp_catalog_{name}"));
        let _ = fs::remove_dir_all(&root);
        let catalog = root.join("Assets.xcassets");
        fs::create_dir_all(&catalog).unwrap();
        catalog
    }

    /// Add a set with `contents`, and an image under each of the names in `files`:
    /// a real one for a `.png`.
    fn add(catalog: &Path, set: &str, contents: &str, files: &[&str]) {
        let set = catalog.join(set);
        fs::create_dir_all(&set).unwrap();
        fs::write(set.join("Contents.json"), contents).unwrap();
        for file in files {
            if extension(Path::new(file)) == "png" {
                fs::copy(crate::test_fixtures::fixture(PNG), set.join(file)).unwrap();
            } else {
                fs::write(set.join(file), b"%PDF-1.7").unwrap();
            }
        }
    }

    fn compile_one(catalog: &Path, options: Options<'_>) -> Compiled {
        compile(&[catalog.to_path_buf()], options).expect("compiles")
    }

    /// The names in a catalogue, and how many renditions they have in all.
    fn summary(compiled: &Compiled) -> (Vec<String>, u32) {
        let data = compiled.car.as_deref().expect("a catalogue");
        let car = Car::parse(data).unwrap();
        let names = car.tree_of(data, "FACETKEYS").unwrap();
        let leaf = car.leaf(data, names.child as usize).unwrap();
        let names = leaf
            .indices
            .iter()
            .map(|(_, key)| String::from_utf8(car.block_of(data, *key as usize).to_vec()).unwrap());
        (
            names.collect(),
            car.tree_of(data, "RENDITIONS").unwrap().paths,
        )
    }

    /// The warnings, without the folder the catalogue is in.
    fn warnings(compiled: &Compiled) -> Vec<&str> {
        compiled
            .warnings
            .iter()
            .map(|warning| warning.split_once("Assets.xcassets/").unwrap().1)
            .collect()
    }

    fn loose(compiled: &Compiled) -> Vec<&str> {
        compiled.loose.keys().map(String::as_str).collect()
    }

    #[test]
    fn image_sets_compile_by_scale_device_and_appearance() {
        let catalog = catalog("image_sets");
        add(
            &catalog,
            "Photo.imageset",
            r#"{"images":[
                 {"filename":"a.png","idiom":"universal","scale":"1x"},
                 {"filename":"b.png","idiom":"universal","scale":"2x"},
                 {"filename":"c.png","idiom":"ipad","scale":"2x"},
                 {"filename":"d.png","idiom":"universal","scale":"2x",
                  "appearances":[{"appearance":"luminosity","value":"dark"}]},
                 {"filename":"e.png","idiom":"watch","scale":"2x"},
                 {"idiom":"universal","scale":"3x"}]}"#,
            &["a.png", "b.png", "c.png", "d.png", "e.png"],
        );
        let one = r#"{"images":[{"filename":"a.png","idiom":"universal"}]}"#;
        add(&catalog, "Group/Plain.imageset", one, &["a.png"]);
        let namespace = r#"{"properties":{"provides-namespace":true}}"#;
        add(&catalog, "Icons", namespace, &[]);
        add(&catalog, "Icons/Plain.imageset", one, &["a.png"]);

        let compiled = compile_one(&catalog, Options::default());
        let names = ["Icons/Plain", "Photo", "Plain"].map(str::to_string);
        assert_eq!(summary(&compiled), (names.to_vec(), 6));
        assert_eq!(compiled.warnings, Vec::<String>::new());
        assert!(compiled.loose.is_empty());
        assert_eq!(compiled.icon, None);
    }

    #[test]
    fn an_image_that_does_not_compile_ships_as_files() {
        let catalog = catalog("loose");
        add(
            &catalog,
            "Vector.imageset",
            r#"{"images":[
                 {"filename":"a.png","idiom":"universal","scale":"2x"},
                 {"filename":"b.png","idiom":"ipad","scale":"3x"},
                 {"filename":"v.pdf","idiom":"universal"}]}"#,
            &["a.png", "b.png", "v.pdf"],
        );
        let compiled = compile_one(&catalog, Options::default());
        assert_eq!(compiled.car, None);
        assert_eq!(
            loose(&compiled),
            ["Vector.pdf", "Vector@2x.png", "Vector@3x~ipad.png"]
        );
        assert_eq!(
            warnings(&compiled),
            [
                "Vector.imageset: v.pdf: only PNG and JPEG images are supported: shipped as \
                 loose files, without any dark variant or rendering intent",
                "Vector.imageset: the app finds v.pdf only as `Vector.pdf`",
            ]
        );
    }

    #[test]
    fn what_is_left_out_is_named() {
        let catalog = catalog("left_out");
        let none = r#"{"colors":[{"idiom":"universal"}]}"#;
        add(&catalog, "AccentColor.colorset", none, &[]);
        let red = r#"{"colors":[{"idiom":"universal","color":{}}]}"#;
        add(&catalog, "Red.colorset", red, &[]);
        add(&catalog, "Star.symbolset", "{}", &[]);
        add(
            &catalog,
            "Wide.imageset",
            r#"{"images":[
                 {"filename":"w.png","idiom":"universal","scale":"2x","width-class":"regular"},
                 {"filename":"a.png","idiom":"universal","scale":"2x","resizing":{}},
                 {"filename":"b.png","idiom":"universal","scale":"2x"},
                 {"filename":"gone.png","idiom":"universal","scale":"3x"}]}"#,
            &["a.png", "b.png", "w.png"],
        );
        let compiled = compile_one(&catalog, Options::default());
        assert_eq!(summary(&compiled), (vec!["Wide".to_string()], 1));
        assert_eq!(
            warnings(&compiled),
            [
                "Red.colorset: colour sets are not supported: left out",
                "Star.symbolset: a `.symbolset` is not supported: left out",
                "Wide.imageset: gone.png is missing",
                "Wide.imageset: b.png is for the same case as another image: left out",
                "Wide.imageset: `width-class` is not supported: w.png is not used for it",
                "Wide.imageset: `resizing` is not supported: the image has none",
            ]
        );
    }

    #[test]
    fn the_catalogues_of_a_target_become_one() {
        let first = catalog("first");
        let second = catalog("second");
        let one = r#"{"images":[{"filename":"a.png","idiom":"universal"}]}"#;
        add(&first, "A.imageset", one, &["a.png"]);
        add(&second, "A.imageset", one, &["a.png"]);
        add(&second, "B.imageset", one, &["a.png"]);
        let compiled = compile(&[first, second], Options::default()).unwrap();
        let names = ["A", "B"].map(str::to_string);
        assert_eq!(summary(&compiled), (names.to_vec(), 2));
        assert_eq!(
            warnings(&compiled),
            ["A.imageset: another image set is called `A`: this one is left out"]
        );
    }

    #[test]
    fn a_damaged_description_stops_the_build() {
        let catalog = catalog("damaged");
        add(&catalog, "A.imageset", r#"{"images":["#, &[]);
        let error = compile(&[catalog], Options::default()).unwrap_err();
        assert!(error.contains("A.imageset/Contents.json"), "got {error}");
    }

    #[test]
    fn the_icon_the_target_names_compiles() {
        let catalog = catalog("icon");
        let one = r#"{"images":[
             {"filename":"i.png","idiom":"universal","platform":"ios","size":"1024x1024"},
             {"filename":"i.png","idiom":"universal","platform":"ios","size":"1024x1024",
              "appearances":[{"appearance":"luminosity","value":"tinted"}]}]}"#;
        add(&catalog, "AppIcon.appiconset", one, &["i.png"]);
        add(&catalog, "Beta.appiconset", one, &["i.png"]);
        let options = Options {
            app_icon: Some("Beta"),
            ..Options::default()
        };
        let compiled = compile_one(&catalog, options);
        // The image and the list of sizes, for iPhone and for iPad.
        assert_eq!(summary(&compiled), (vec!["Beta".to_string()], 4));
        assert_eq!(
            compiled.icon,
            Some(AppIcon {
                name: Some("Beta".to_string()),
                ..AppIcon::default()
            })
        );
        assert_eq!(
            warnings(&compiled),
            [
                "AppIcon.appiconset: this is not the app's icon: left out",
                "Beta.appiconset: a `tinted` icon is not supported: i.png is left out",
            ]
        );
    }

    #[test]
    fn an_icon_lists_its_sizes_for_each_device() {
        let catalog = catalog("icon_sizes");
        let sizes = r#"{"images":[
             {"filename":"i.png","idiom":"iphone","scale":"2x","size":"60x60"},
             {"filename":"i.png","idiom":"iphone","scale":"3x","size":"60x60"},
             {"filename":"i.png","idiom":"iphone","scale":"2x","size":"20x20"},
             {"filename":"i.png","idiom":"ipad","scale":"2x","size":"83.5x83.5"}]}"#;
        add(&catalog, "AppIcon.appiconset", sizes, &["i.png"]);
        let compiled = compile_one(&catalog, Options::default());
        let data = compiled.car.as_deref().unwrap();
        // Width, height, and the place of the size among 20, 60 and 83.5.
        let list = |numbers: &[u32]| -> Vec<u8> {
            let bytes = numbers.iter().flat_map(|number| number.to_le_bytes());
            b"SISM".iter().copied().chain(bytes).collect()
        };
        for expected in [
            list(&[1, 2, 20, 20, 1, 60, 60, 2]),
            list(&[1, 1, 83, 83, 3]),
        ] {
            assert!(data.windows(expected.len()).any(|bytes| bytes == expected));
        }
        assert_eq!(loose(&compiled), ["AppIcon60x60@2x.png"]);
    }

    #[test]
    fn beside_another_catalogue_everything_is_loose() {
        let catalog = catalog("all_loose");
        let image = r#"{"images":[{"filename":"a.png","idiom":"iphone","scale":"3x"}]}"#;
        add(&catalog, "A.imageset", image, &["a.png"]);
        let icon = r#"{"images":[
             {"filename":"i.png","idiom":"iphone","scale":"2x","size":"60x60"},
             {"filename":"i.png","idiom":"iphone","scale":"3x","size":"60x60"},
             {"filename":"i.png","idiom":"ipad","scale":"2x","size":"76x76"}]}"#;
        add(&catalog, "AppIcon.appiconset", icon, &["i.png"]);
        let options = Options {
            loose: true,
            ..Options::default()
        };
        let compiled = compile_one(&catalog, options);
        assert_eq!(compiled.car, None);
        assert_eq!(compiled.warnings.len(), 2);
        assert_eq!(
            loose(&compiled),
            [
                "A@3x~iphone.png",
                "AppIcon60x60@2x.png",
                "AppIcon60x60@3x.png",
                "AppIcon76x76@2x~ipad.png",
            ]
        );
        assert_eq!(
            compiled.icon,
            Some(AppIcon {
                name: None,
                files: vec!["AppIcon60x60".to_string()],
                pad_files: vec!["AppIcon76x76".to_string()],
            })
        );
    }
}
