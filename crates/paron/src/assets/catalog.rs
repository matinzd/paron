//! Compiling asset catalogues, `.xcassets`, into an `Assets.car`.
//!
//! Image sets, sprite atlases, data sets, symbol sets, colour sets and the app icon compile. An
//! image this cannot encode ships as a loose file instead, because `imageNamed:` also looks for a
//! file of the requested name in the bundle: `Photo.imageset` with a 2x image becomes
//! `Photo@2x.png`. Content that cannot reach the app either way, such as a texture set, is named
//! in a warning.

use std::collections::{BTreeMap, BTreeSet, btree_map};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::assets::atlas::{self, Sprite};
use crate::assets::car_writer::{self, Appearance, Asset, Direction, Part, Variant};
use crate::assets::color;
use crate::assets::file_types;
use crate::assets::icon_composer;
use crate::assets::launch;
use crate::assets::rendition::{
    self, ImageFile, ImageKind, Intent, Origin, Picture, SymbolRendering, VectorKind,
};
use crate::assets::stickers;
use crate::formats::json::{self, Json};
use crate::formats::plist::Plist;
use crate::formats::{heif, jpeg, png};
use unicode_normalization::UnicodeNormalization;
use vector::symbol::{self, Symbol};
use vector::{Bitmap, Drawing};

/// A kind of set in a catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Set {
    AppIcon,
    Color,
    Data,
    Image,
    /// Only the one that the target names is in the app, as with `actool`.
    LaunchImage,
    SpriteAtlas,
    /// A sticker, or a few that become an animated one. Only a sticker pack has them.
    Sticker,
    StickerIcon,
    StickerPack,
    Symbol,
    /// Left out, with a warning.
    Unsupported,
}

/// Every kind of set that Paron has a name for.
pub const SETS: [(&str, Set); 33] = [
    ("appiconset", Set::AppIcon),
    ("colorset", Set::Color),
    ("dataset", Set::Data),
    ("imageset", Set::Image),
    ("spriteatlas", Set::SpriteAtlas),
    ("symbolset", Set::Symbol),
    ("launchimage", Set::LaunchImage),
    ("brandassets", Set::Unsupported),
    ("stickerpack", Set::StickerPack),
    ("stickersequence", Set::Sticker),
    ("sticker", Set::Sticker),
    ("stickersiconset", Set::StickerIcon),
    ("imagestack", Set::Unsupported),
    ("imagestacklayer", Set::Unsupported),
    ("cubetextureset", Set::Unsupported),
    ("textureset", Set::Unsupported),
    ("mipmapset", Set::Unsupported),
    ("arresourcegroup", Set::Unsupported),
    ("arimageset", Set::Unsupported),
    ("arobjectset", Set::Unsupported),
    ("complicationset", Set::Unsupported),
    ("gcdashboardimage", Set::Unsupported),
    ("gcleaderboard", Set::Unsupported),
    ("gcleaderboardset", Set::Unsupported),
    ("iconset", Set::Unsupported),
    ("solidimagestack", Set::Unsupported),
    ("solidimagestacklayer", Set::Unsupported),
    ("glyphset", Set::Unsupported),
    ("iconbadgeset", Set::Unsupported),
    ("iconstack", Set::Unsupported),
    ("iconstackgroup", Set::Unsupported),
    ("modelset", Set::Unsupported),
    ("sidebariconset", Set::Unsupported),
];

/// The kind of set that a folder is, or nothing for a plain folder.
pub(super) fn set_of(extension: &str) -> Option<Set> {
    let set = SETS.iter().find(|(name, _)| *name == extension);
    set.map(|(_, set)| *set)
}

/// The files of the app icon that are beside `Assets.car`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum IconFiles {
    None,
    /// The ones for the home screen of an iPhone and an iPad, at 2x.
    #[default]
    HomeScreen,
    All,
}

impl IconFiles {
    /// Read the value of the setting, which is also the one of the option of `actool`.
    pub fn read(value: Option<&str>) -> Option<IconFiles> {
        match value {
            None | Some("default") => Some(IconFiles::HomeScreen),
            Some("none") => Some(IconFiles::None),
            Some("all") => Some(IconFiles::All),
            Some(_) => None,
        }
    }
}

/// What a target asks of its catalogues.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options<'a> {
    /// `ASSETCATALOG_COMPILER_APPICON_NAME`.
    pub app_icon: Option<&'a str>,
    /// `ASSETCATALOG_COMPILER_ALTERNATE_APPICON_NAMES`: the icons that the app can change to.
    pub alternate_icons: &'a [&'a str],
    /// `ASSETCATALOG_COMPILER_INCLUDE_ALL_APPICON_ASSETS`: each other icon is an alternate one.
    pub has_all_icons: bool,
    pub launch_image: Option<launch::Options<'a>>,
    /// `ASSETCATALOG_COMPILER_GLOBAL_ACCENT_COLOR_NAME`.
    pub accent_color: Option<&'a str>,
    /// `ASSETCATALOG_COMPILER_WIDGET_BACKGROUND_COLOR_NAME`.
    pub widget_background_color: Option<&'a str>,
    /// `ASSETCATALOG_COMPILER_STANDALONE_ICON_BEHAVIOR`.
    pub icon_files: IconFiles,
    /// The deployment target.
    pub minimum_os: Option<&'a str>,
    /// The catalogues whose `Assets.car` a Mac compiled. They only give the app the names and
    /// the files that belong to it. An app has one `Assets.car`, so the other catalogues ship
    /// as loose files.
    pub in_car: &'a [PathBuf],
    /// The options of an extension for Messages.
    pub messages: stickers::Options<'a>,
}

/// What the catalogues of a target put in its bundle.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Compiled {
    /// The `Assets.car`, unless nothing went into it.
    pub car: Option<Vec<u8>>,
    /// Files to copy: the path in the bundle, and the file.
    pub loose: BTreeMap<String, PathBuf>,
    /// The files of the icon that are made here: the path in the bundle, and the bytes.
    pub drawn: BTreeMap<String, Vec<u8>>,
    pub icon: Option<AppIcon>,
    /// The icons that the app can change to, by name.
    pub alternate_icons: BTreeMap<String, AppIcon>,
    /// The entries of the `Info.plist` for the launch images.
    pub launch_info: Vec<(String, Plist)>,
    /// The icon of an extension for Messages.
    pub messages_icon: Option<stickers::Icon>,
    /// The folder of the sticker pack.
    pub sticker_pack: Option<String>,
    /// The colour set that gives the app's tint, when it has a colour.
    pub accent_color: Option<String>,
    /// The colour set behind a widget, when it has a colour.
    pub widget_background_color: Option<String>,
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
    /// The ones of pictures for `universal`.
    pub files_for_all: Vec<String>,
    /// Whether it has a picture that is only for an iPhone.
    pub is_for_phone: bool,
    /// Whether it has a picture that is only for an iPad.
    pub is_for_pad: bool,
}

impl AppIcon {
    /// What the name of a file for a device ends with, and the files for it.
    fn files_for(&mut self, is_pad: bool) -> (&'static str, &mut Vec<String>) {
        if is_pad {
            ("~ipad", &mut self.pad_files)
        } else {
            ("", &mut self.files)
        }
    }
}

/// A file for the home screen, which has the scale 2.
#[derive(Debug, Clone, Copy)]
struct HomeScreen {
    size: &'static str,
    pixels: u32,
    is_pad: bool,
}

/// An app has both, also when it is only for one of the devices.
const HOME_SCREEN: [HomeScreen; 2] = [
    HomeScreen {
        size: "60x60",
        pixels: 120,
        is_pad: false,
    },
    HomeScreen {
        size: "76x76",
        pixels: 152,
        is_pad: true,
    },
];

/// Compile `catalogs`, all those of one target, which share one `Assets.car`. An Icon
/// Composer file can be one of them.
pub fn compile(catalogs: &[PathBuf], options: Options<'_>) -> Result<Compiled, String> {
    let mut compiler = Compiler {
        options,
        assets: BTreeMap::new(),
        names: BTreeSet::new(),
        atlases: BTreeMap::new(),
        data_sets: BTreeMap::new(),
        symbol_sets: BTreeMap::new(),
        color_sets: BTreeMap::new(),
        icon_sets: Vec::new(),
        launch_sets: Vec::new(),
        sticker_icons: Vec::new(),
        sticker_packs: Vec::new(),
        out: Compiled::default(),
    };
    // An icon of Icon Composer comes before an icon set of the same name.
    let (icons, catalogs): (Vec<&PathBuf>, Vec<&PathBuf>) =
        catalogs.iter().partition(|path| is_composed(path));
    compiler.icon_sets.extend(icons.into_iter().cloned());
    for catalog in &catalogs {
        compiler.folder(catalog, "")?;
    }
    // The first one counts, by its place in its catalogue.
    compiler.sticker_packs.sort_by_key(|pack| {
        let mut places = catalogs.iter().map(|catalog| pack.strip_prefix(catalog));
        places.find_map(Result::ok).map(Path::to_path_buf)
    });
    if !compiler.messages_icon()? {
        compiler.app_icons()?;
    }
    compiler.launch_images()?;
    compiler.sticker_pack()?;
    if !catalogs.is_empty() {
        compiler.missing_colors();
    }
    compiler.data_sets()?;
    compiler.symbol_sets()?;
    compiler.color_sets()?;
    compiler.sprite_atlases()?;
    if !compiler.assets.is_empty() {
        let assets: Vec<Asset> = compiler.assets.into_values().collect();
        let minimum_os = options.minimum_os.unwrap_or_default();
        compiler.out.car = Some(car_writer::write(&assets, minimum_os)?);
    }
    Ok(compiler.out)
}

struct Compiler<'a> {
    options: Options<'a>,
    /// What goes into the catalogue, by name.
    assets: BTreeMap<String, Asset>,
    /// The image sets seen so far, compiled or loose.
    names: BTreeSet<String>,
    /// The sprite atlases, by name.
    atlases: BTreeMap<String, Atlas>,
    /// The data sets, by name.
    data_sets: BTreeMap<String, PathBuf>,
    /// The symbol sets, by name.
    symbol_sets: BTreeMap<String, PathBuf>,
    /// The colour sets, by name.
    color_sets: BTreeMap<String, PathBuf>,
    icon_sets: Vec<PathBuf>,
    /// The sets of launch images, with the namespace that they are in.
    launch_sets: Vec<(String, PathBuf)>,
    /// The icons for an extension of Messages.
    sticker_icons: Vec<PathBuf>,
    sticker_packs: Vec<PathBuf>,
    out: Compiled,
}

/// What a sprite atlas has.
#[derive(Default)]
struct Atlas {
    /// The images that share a picture.
    sprites: Vec<Sprite>,
    /// The names of the images that are by themselves.
    others: Vec<String>,
}

/// One image a set lists.
struct Entry<'a> {
    file: &'a str,
    path: PathBuf,
    variant: Variant,
    json: &'a Json,
}

/// The name of a set, which is that of its folder.
fn name_of(set: &Path) -> String {
    let stem = set.file_stem().and_then(|stem| stem.to_str());
    stem.unwrap_or_default().to_string()
}

/// Whether it is a file of Icon Composer.
fn is_composed(path: &Path) -> bool {
    extension(path) == "icon"
}

/// The idioms of an iOS app, as `actool` numbers them.
const PHONE: u16 = 1;
const PAD: u16 = 2;
pub(super) const MARKETING: u16 = 6;

impl Compiler<'_> {
    /// Whether the asset is in an `Assets.car` that a Mac compiled.
    fn is_in_car(&self, path: &Path) -> bool {
        self.options.in_car.iter().any(|it| path.starts_with(it))
    }

    fn warn(&mut self, path: &Path, message: &str) {
        // Nothing of it is lost.
        if self.is_in_car(path) {
            return;
        }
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
            // A set that is left out can have a damaged description.
            let description = contents(&path);
            let property = |name| description.as_ref().ok()?.get("properties")?.get(name);
            if property("on-demand-resource-tags").is_some_and(|tags| *tags != Json::Array(vec![]))
            {
                self.warn(
                    &path,
                    "on-demand resources are not supported: it is in the app itself, without \
                     its tags",
                );
            }
            match set_of(&extension) {
                Some(Set::Image) => {
                    self.image_set(&path, format!("{prefix}{stem}"), None)?;
                }
                Some(Set::SpriteAtlas) => self.sprite_atlas(&path, prefix, &stem)?,
                Some(Set::AppIcon) => self.icon_sets.push(path),
                Some(Set::LaunchImage) => self.launch_sets.push((prefix.to_string(), path)),
                Some(set @ (Set::Data | Set::Symbol | Set::Color)) => {
                    let (kind, sets) = match set {
                        Set::Data => ("data", &mut self.data_sets),
                        Set::Symbol => ("symbol", &mut self.symbol_sets),
                        _ => ("colour", &mut self.color_sets),
                    };
                    match sets.entry(format!("{prefix}{stem}")) {
                        btree_map::Entry::Vacant(place) => {
                            place.insert(path);
                        }
                        btree_map::Entry::Occupied(other) => {
                            let name = other.key();
                            let message = format!(
                                "another {kind} set is called `{name}`: this one is left out"
                            );
                            self.warn(&path, &message);
                        }
                    }
                }
                Some(Set::StickerIcon) => self.sticker_icons.push(path),
                Some(Set::StickerPack) => self.sticker_packs.push(path),
                Some(Set::Sticker) => {
                    self.warn(
                        &path,
                        "it is not in a sticker pack: left out, also in Xcode",
                    );
                }
                Some(Set::Unsupported) => {
                    self.warn(
                        &path,
                        &format!("a `.{extension}` is not supported: left out"),
                    );
                }
                None => {
                    let namespace = property("provides-namespace") == Some(&Json::Bool(true));
                    description?;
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

    /// Read a sprite atlas, whose images compile together at the end.
    fn sprite_atlas(&mut self, folder: &Path, prefix: &str, stem: &str) -> Result<(), String> {
        let read = |error| format!("{}: {error}", folder.display());
        let name = format!("{prefix}{stem}");
        let contents = contents(folder)?;
        let namespace = contents
            .get("properties")
            .and_then(|properties| properties.get("provides-namespace"));
        let prefix = match namespace {
            Some(Json::Bool(true)) => format!("{name}/"),
            _ => prefix.to_string(),
        };
        let mut atlas = Atlas::default();
        let is_second = self.atlases.contains_key(&name);
        if is_second {
            self.warn(
                folder,
                &format!(
                    "another sprite atlas is called `{name}`: the images of this one are not in \
                     an atlas"
                ),
            );
        }
        let mut paths = fs::read_dir(folder)
            .map_err(read)?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(read)?;
        paths.sort();
        for path in paths.into_iter().filter(|path| path.is_dir()) {
            if extension(&path) != "imageset" {
                self.warn(
                    &path,
                    "a sprite atlas has only image sets, also in Xcode: left out",
                );
                continue;
            }
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            let atlas = (!is_second).then_some(&mut atlas);
            self.image_set(&path, format!("{prefix}{stem}"), atlas)?;
        }
        if !atlas.sprites.is_empty() {
            self.atlases.insert(name, atlas);
        }
        Ok(())
    }

    /// Compile the sprite atlases, once the names of all assets are known.
    fn sprite_atlases(&mut self) -> Result<(), String> {
        let atlases = std::mem::take(&mut self.atlases);
        let sprites = || atlases.values().flat_map(|atlas| &atlas.sprites);
        let images: BTreeSet<&str> = sprites().map(|sprite| sprite.name.as_str()).collect();
        for name in images
            .iter()
            .copied()
            .chain(atlases.keys().map(String::as_str))
        {
            self.asset(name.to_string());
        }
        let identifiers = car_writer::identifiers(self.assets.keys().map(String::as_str))?;
        let mut compiled = Vec::new();
        for (name, Atlas { sprites, others }) in &atlases {
            compiled.extend(atlas::compile(name, sprites, &identifiers));
            // `actool` leaves out this list when an image or a data file has the same name.
            let mut renditions = self.assets[name].renditions.iter();
            if renditions.any(|(variant, _)| variant.part == Part::Image)
                || images.contains(name.as_str())
            {
                continue;
            }
            let names = sprites.iter().map(|sprite| &sprite.name).chain(others);
            let mut names: Vec<String> = names.map(|name| name.nfd().collect()).collect();
            names.sort_by_key(|name| (name.to_lowercase(), name.clone()));
            names.dedup();
            let variant = Variant {
                part: Part::AtlasNames,
                scale: 1,
                ..Variant::default()
            };
            compiled.push((name.clone(), variant, rendition::atlas_names(&names)));
        }
        for (name, variant, chunk) in compiled {
            let asset = self.asset(name);
            if asset.has(variant) {
                return Err(same_case(&asset.name));
            }
            asset.renditions.push((variant, chunk));
        }
        Ok(())
    }

    /// The asset `name`, a new one if there is none.
    fn asset(&mut self, name: String) -> &mut Asset {
        self.assets.entry(name.clone()).or_insert(Asset {
            name,
            renditions: Vec::new(),
        })
    }

    /// Compile an image set, which can be in a sprite atlas.
    fn image_set(
        &mut self,
        set: &Path,
        name: String,
        mut atlas: Option<&mut Atlas>,
    ) -> Result<(), String> {
        let contents = contents(set)?;
        if !self.names.insert(name.clone()) {
            self.warn(
                set,
                &format!("another image set is called `{name}`: this one is left out"),
            );
            return Ok(());
        }
        if self.is_in_car(set) {
            return Ok(());
        }
        let mut entries = self.entries(set, &contents, "images");
        entries.retain(|entry| {
            let catalyst = text(entry.json, "subtype") == Some("mac-catalyst");
            if catalyst {
                let file = entry.file;
                self.warn(set, &format!("{file} is for Mac Catalyst: left out"));
            }
            !catalyst
        });
        let is_mirrored = set_directions(&mut entries, &contents, "images");
        // An entry for a case that a catalogue here cannot tell apart, such as a
        // compact height, only stands in for a general one that is missing. When the directions
        // do not count, `actool` takes an image of any of them, which changes from run to run.
        entries.sort_by_key(|entry| {
            let is_special = special_case(entry.json).is_some();
            (is_special, direction(entry.json) != Direction::Any)
        });
        let mut chosen: BTreeMap<Variant, Entry> = BTreeMap::new();
        for entry in entries {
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

        let property = |name| contents.get("properties")?.get(name);
        let keeps_vector = property("preserves-vector-representation") == Some(&Json::Bool(true));
        let intent = property("template-rendering-intent").and_then(Json::as_str);
        let intent = match intent {
            Some("original") => Intent::Original,
            Some("template") => Intent::Template,
            _ => Intent::Automatic,
        };
        let encoded = if self.options.in_car.is_empty() {
            let origin = Origin {
                is_drawn: false,
                keeps_vector,
                is_mirrored,
            };
            encode_images(&chosen, intent, origin, atlas.is_some())
        } else if chosen.is_empty() {
            return Ok(());
        } else {
            Err("the app has an Assets.car that was compiled elsewhere".to_string())
        };
        match encoded {
            Ok((images, warnings)) => {
                for warning in warnings {
                    self.warn(set, &warning);
                }
                if atlas.is_some() && intent != Intent::Automatic {
                    self.warn(set, "template rendering is not supported in a sprite atlas");
                }
                let mut renditions = Vec::new();
                for (variant, image) in images {
                    match (image, atlas.as_deref_mut()) {
                        (Image::Picture(picture), Some(atlas)) => atlas.sprites.push(Sprite {
                            name: name.clone(),
                            variant,
                            picture,
                        }),
                        (Image::Picture(picture), None) => {
                            renditions.push((variant, picture.chunk()));
                        }
                        (Image::File(chunk), atlas) => {
                            renditions.push((variant, chunk));
                            if let Some(atlas) = atlas {
                                atlas.others.push(name.clone());
                            }
                        }
                    }
                }
                if !renditions.is_empty() {
                    self.asset(name).renditions.extend(renditions);
                }
            }
            Err(error) => self.loose_images(set, &name, &chosen, &error),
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
            &format!("{why}: shipped as loose files, without a rendering intent or variants for an appearance or a direction of the language"),
        );
        // Of two directions, the one for left-to-right comes last and stays.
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
                _ => {
                    self.warn(
                        set,
                        &format!("{} cannot be a loose file: left out", entry.file),
                    );
                    continue;
                }
            };
            if variant.appearance == Appearance::Any {
                self.out.loose.insert(
                    format!("{name}{}{device}.{extension}", suffix(variant.scale)),
                    entry.path.clone(),
                );
            }
        }
    }

    /// The images or the symbols of a set, by `key`, that have a file and are for iOS.
    fn entries<'a>(&mut self, set: &Path, contents: &'a Json, key: &str) -> Vec<Entry<'a>> {
        let mut entries = Vec::new();
        for json in list(contents, key) {
            // An empty well, or a file Xcode found no place for.
            let Some(file) = text(json, "filename").filter(|_| !is_unassigned(json)) else {
                continue;
            };
            let Some(idiom) = idiom(json) else {
                continue;
            };
            let path = set.join(file);
            // `actool` finds only the files directly in the set.
            if file.contains('/') || !path.is_file() {
                self.warn(set, &format!("{file} is missing"));
                continue;
            }
            entries.push(Entry {
                file,
                path,
                variant: Variant {
                    appearance: appearance(json).unwrap_or_default(),
                    scale: match text(json, "scale") {
                        Some("2x") => 2,
                        Some("3x") => 3,
                        _ => 1,
                    },
                    idiom,
                    ..Variant::default()
                },
                json,
            });
        }
        entries
    }

    /// Compile the set that is the icon of an extension for Messages. Returns whether there is one.
    fn messages_icon(&mut self) -> Result<bool, String> {
        let sets = std::mem::take(&mut self.sticker_icons);
        if !self.options.messages.has_icon {
            for set in &sets {
                self.warn(
                    set,
                    "only an extension for Messages has this kind of icon: left out",
                );
            }
            return Ok(false);
        }
        let wanted = self.options.app_icon.unwrap_or_default();
        let name = |set: &Path| set.file_stem().is_some_and(|stem| stem == wanted);
        let found = sets.iter().find(|set| name(set));
        for other in sets.iter().filter(|other| Some(*other) != found) {
            self.warn(other, "this is not the icon of the target: left out");
        }
        let Some(set) = found else {
            // An extension can also have the icon of an app.
            if !wanted.is_empty() && self.icon_sets.is_empty() {
                return Err(format!("no icon set is called `{wanted}`"));
            }
            return Ok(false);
        };

        let contents = contents(set)?;
        let mut places: BTreeMap<_, Entry> = BTreeMap::new();
        for entry in self.entries(set, &contents, "images") {
            let size = size(entry.json).unwrap_or_default();
            if size.split_once('x').is_some_and(|(w, h)| w == h) {
                // It is for the app around the stickers. `actool` says nothing about it either.
                continue;
            }
            let text = |key| text(entry.json, key);
            let mut all = stickers::ICON.iter();
            let place = all.position(|(device, of, scales, has_platform)| {
                (*of == size && text("idiom") == Some(device))
                    && text("scale").is_some_and(|it| scales.contains(&it))
                    && text("platform") == has_platform.then_some("ios")
            });
            let file = entry.file;
            let is = pixels(&entry.path).map(|(w, h)| (f64::from(w), f64::from(h)));
            let problem = match (place, is.zip(pixels_of_icon(&entry))) {
                (None, _) => format!("the icon of an extension has no place for {file}"),
                (_, Some((is, needed))) if is != needed => format!(
                    "{file} is {}x{} but should be {}x{}",
                    is.0, is.1, needed.0, needed.1
                ),
                (Some(place), _) => match places.entry((place, entry.variant.scale)) {
                    btree_map::Entry::Vacant(free) => {
                        free.insert(entry);
                        continue;
                    }
                    btree_map::Entry::Occupied(_) => {
                        format!("{file} is for the same case as another image")
                    }
                },
            };
            self.warn(set, &format!("{problem}: left out"));
        }
        let store = places.remove(&(stickers::ICON.len() - 1, 1));
        if places.is_empty() {
            if list(&contents, "images").any(|image| image.get("filename").is_some()) {
                let set = set.display();
                return Err(format!("{set}: no image is for the icon of an extension"));
            }
            // The one of a new project has no images yet.
            self.warn(set, "the icon has no images: the extension has none");
        }

        let mut icon = stickers::Icon::default();
        for ((place, scale), entry) in places {
            let base = format!("{wanted}{}", stickers::ICON[place].1);
            let file = format!("{base}{}.{}", suffix(scale), extension(&entry.path));
            self.out.loose.insert(file, entry.path);
            if icon.files.last() != Some(&base) {
                icon.files.push(base);
            }
        }
        if self.is_in_car(set) {
            icon.store_name = store.map(|_| wanted.to_string());
        } else if let Some(entry) = store {
            if self.options.in_car.is_empty() {
                let (renditions, warnings) = encode_store_icon(&entry)?;
                for warning in warnings {
                    self.warn(set, &warning);
                }
                self.add_icon(set, wanted.to_string(), renditions);
                icon.store_name = Some(wanted.to_string());
            } else {
                self.warn(
                    set,
                    "the icon for the App Store is left out: the app has an Assets.car that was \
                     compiled elsewhere",
                );
            }
        }
        self.out.messages_icon = Some(icon);
        Ok(true)
    }

    /// Compile the sticker pack of an extension for Messages.
    fn sticker_pack(&mut self) -> Result<(), String> {
        let packs = std::mem::take(&mut self.sticker_packs);
        let options = self.options.messages;
        let Some(prefix) = options.pack_prefix else {
            for pack in &packs {
                self.warn(
                    pack,
                    "only an extension for Messages has stickers, also in Xcode: left out",
                );
            }
            return Ok(());
        };
        let mut packs = packs.into_iter();
        let Some(folder) = packs.next() else {
            return Ok(());
        };
        for other in packs {
            let first = folder.display();
            let message =
                format!("an extension has one sticker pack, and {first} is first: left out");
            self.warn(&other, &message);
        }
        if prefix.is_empty() {
            return Err(format!(
                "{}: ASSETCATALOG_COMPILER_STICKER_PACK_IDENTIFIER_PREFIX is empty, and the \
                 identifier of the sticker pack starts with it",
                folder.display()
            ));
        }
        let pack = stickers::compile(&folder, prefix, options.strings)?;
        for (set, message) in pack.warnings {
            self.warn(&set, &message);
        }
        self.out.loose.extend(pack.loose);
        self.out.drawn.extend(pack.made);
        self.out.sticker_pack = Some(pack.folder);
        Ok(())
    }

    /// Compile the set that is the app's icon, and the ones that the app can change to. As with
    /// `actool`, there is no icon without its name, and then `Assets.car` still has the other ones.
    fn app_icons(&mut self) -> Result<(), String> {
        let wanted = self.options.app_icon.filter(|wanted| !wanted.is_empty());
        let alternates = self.options.alternate_icons;
        if wanted.is_none() && alternates.is_empty() && !self.options.has_all_icons {
            return Ok(());
        }
        let sets = std::mem::take(&mut self.icon_sets);
        // The first one of a name counts.
        let mut by_name = BTreeMap::new();
        for set in &sets {
            by_name.entry(name_of(set)).or_insert(set);
        }
        for missing in alternates.iter().filter(|it| !by_name.contains_key(**it)) {
            let missing = format!("no app icon is called `{missing}`: the app cannot change to it");
            self.out.warnings.push(missing);
        }
        let named = wanted.and_then(|wanted| by_name.get(wanted).copied());
        let main = named.or(sets.first().filter(|_| wanted.is_some()));
        if let (None, Some(first), Some(wanted)) = (named, main, wanted) {
            self.warn(
                first,
                &format!("no app icon is called `{wanted}`: this one is used"),
            );
        }
        by_name.retain(|name, set| {
            let is_wanted = self.options.has_all_icons || alternates.contains(&name.as_str());
            is_wanted && Some(*set) != main
        });
        for set in &sets {
            if Some(set) != main && !by_name.values().any(|it| *it == set) {
                self.warn(set, "this is not the app's icon: left out");
            }
        }
        if let Some(set) = main {
            self.out.icon = self.icon(set, false)?;
        }
        for (name, set) in by_name {
            let icon = self.icon(set, true)?.filter(|_| wanted.is_some());
            let icon = icon.map(|icon| (name, icon));
            self.out.alternate_icons.extend(icon);
        }
        Ok(())
    }

    fn launch_images(&mut self) -> Result<(), String> {
        let Some(options) = self.options.launch_image else {
            return Ok(());
        };
        let name = options.name;
        let mut sets = std::mem::take(&mut self.launch_sets);
        // The order of the options does not count.
        sets.sort_by_cached_key(|(_, set)| {
            let mut folders = set.ancestors();
            let catalog = folders.find(|it| it.extension().is_some_and(|it| it == "xcassets"))?;
            // As one text, and not folder by folder.
            let place = set.strip_prefix(catalog).ok()?.as_os_str().to_owned();
            let name = catalog.file_name()?.to_owned();
            Some((place, name, catalog.to_path_buf()))
        });
        let mut sets = sets.into_iter().filter(|(_, set)| name_of(set) == name);
        let Some((namespace, set)) = sets.next() else {
            return Err(format!("no set of launch images is called `{name}`"));
        };
        if !namespace.is_empty() {
            return Err(format!(
                "{}: launch images cannot be in a folder with a namespace",
                set.display()
            ));
        }
        for (_, other) in sets {
            let message = format!("another set of launch images is called `{name}`: left out");
            self.warn(&other, &message);
        }
        let launch = launch::compile(&set, options)?;
        for warning in launch.warnings {
            self.warn(&set, &warning);
        }
        self.out.loose.extend(launch.files);
        let black = launch.black.map(|name| (name, launch::BLACK.to_vec()));
        self.out.drawn.extend(black);
        self.out.launch_info = launch.info;
        Ok(())
    }

    /// The files beside the catalogue that an icon needs. Measured with `actool`: an alternate icon
    /// has the ones for the home screen before iOS 15, whatever the setting says.
    fn files_beside(&self, is_alternate: bool) -> IconFiles {
        if !is_alternate {
            return self.options.icon_files;
        }
        let version = self.options.minimum_os.unwrap_or_default();
        let major = version.split('.').next().unwrap_or_default().parse();
        match major.is_ok_and(|it: u32| it < 15)
            && self.options.app_icon.is_some_and(|it| !it.is_empty())
        {
            true => IconFiles::HomeScreen,
            false => IconFiles::None,
        }
    }

    /// Compile one icon. There is none when the set has no picture for it.
    fn icon(&mut self, set: &Path, is_alternate: bool) -> Result<Option<AppIcon>, String> {
        let name = name_of(set);
        if is_composed(set) {
            return self.composed_icon(set, name, is_alternate);
        }
        let files = self.files_beside(is_alternate);
        let contents = contents(set)?;
        let mut entries = self.entries(set, &contents, "images");
        // `actool` leaves an icon for another platform out too, and says nothing.
        entries.retain(|entry| {
            matches!(text(entry.json, "platform"), None | Some("ios"))
                && text(entry.json, "subtype") != Some("mac-catalyst")
        });
        entries.retain(|entry| {
            let is_used = entry.json.get("platform").is_some() == (entry.variant.idiom == 0);
            if !is_used {
                self.warn(
                    set,
                    &format!(
                        "an icon for `universal` needs the platform `ios`, and one for a device has \
                         no platform, also in Xcode: {} is left out",
                        entry.file
                    ),
                );
            }
            is_used
        });
        entries.retain(|entry| {
            let is_used = entry.variant.idiom == 0 || entry.json.get("scale").is_some();
            if !is_used {
                self.warn(
                    set,
                    &format!(
                        "an icon for one device needs a scale, also in Xcode: {} is left out",
                        entry.file
                    ),
                );
            }
            is_used
        });
        let mut has_wrong_size = false;
        entries.retain(|entry| {
            let (Some(is), Some(should_be)) = (pixels(&entry.path), pixels_of_icon(entry)) else {
                return true;
            };
            let is = (f64::from(is.0), f64::from(is.1));
            if is != should_be {
                has_wrong_size = true;
                let [is, should_be] =
                    [is, should_be].map(|(width, height)| format!("{width}x{height}"));
                self.warn(
                    set,
                    &format!("{} is {is} but should be {should_be}: left out", entry.file),
                );
            }
            is == should_be
        });
        if entries.is_empty() && has_wrong_size && !is_alternate {
            let set = set.display();
            return Err(format!(
                "{set}: no image of the app icon has the right size"
            ));
        }
        // Of two images for the same case, `actool` takes the first by the decomposed name of the
        // file. When only one has a scale, the image in its catalogue changes from run to run, but
        // the files for the home screen are always made of the one without a scale: take that one.
        // An image for one device goes last: the catalogue has the one for `universal`.
        entries.sort_by_cached_key(|entry| {
            let name: String = entry.file.nfd().collect();
            let has_scale = entry.json.get("scale").is_some();
            (entry.variant.idiom != 0, has_scale, name)
        });
        let mut cases = BTreeSet::new();
        entries.retain_mut(|entry| {
            let file = entry.file;
            let looks = icon_appearance(entry.json);
            let has_direction = direction(entry.json) != Direction::Any;
            let special = (looks.err().or_else(|| special_key(entry.json)))
                .or_else(|| has_direction.then_some("language-direction"));
            if let Some(case) = special {
                self.warn(
                    set,
                    &format!("a `{case}` icon is not supported: {file} is left out"),
                );
                return false;
            }
            entry.variant.appearance = looks.unwrap_or_default();
            if entry.variant.appearance != Appearance::Any && entry.variant.idiom != 0 {
                self.warn(
                    set,
                    &format!(
                        "a dark or a tinted icon is only for `universal`, also in Xcode: {file} is \
                         left out"
                    ),
                );
                return false;
            }
            let is_new = cases.insert((entry.variant, size(entry.json)));
            if !is_new {
                self.warn(
                    set,
                    &format!("{file} is for the same case as another image: left out"),
                );
            }
            is_new
        });
        if entries.is_empty() {
            // The one of a new project has no images yet.
            if list(&contents, "images").any(|image| image.get("filename").is_some()) {
                let result = match is_alternate {
                    true => "left out",
                    false => "the app has no icon",
                };
                self.warn(set, &format!("it has no image that can be used: {result}"));
            }
            return Ok(None);
        }
        if self.is_in_car(set) {
            return self.icon_files(name, &entries, files).map(Some);
        }
        let encoded = if self.options.in_car.is_empty() {
            encode_icon(&name, &entries)
        } else {
            Err("the app has an Assets.car that was compiled elsewhere".to_string())
        };
        let icon = match encoded {
            Ok((renditions, warnings)) => {
                for warning in warnings {
                    self.warn(set, &warning);
                }
                self.add_icon(set, name.clone(), renditions);
                self.icon_files(name, &entries, files)?
            }
            Err(error) => {
                self.warn(set, &format!("{error}: shipped as loose files"));
                for entry in &entries {
                    if entry.variant.appearance != Appearance::Any {
                        let file = entry.file;
                        self.warn(
                            set,
                            &format!("a loose file is not for one appearance: {file} is left out"),
                        );
                    }
                }
                self.loose_icon(&name, &entries)
            }
        };
        Ok(Some(icon))
    }

    fn add_icon(&mut self, set: &Path, name: String, renditions: Renditions) {
        let asset = Asset {
            name: name.clone(),
            renditions,
        };
        if self.assets.insert(name, asset).is_some() {
            self.warn(set, "the image set of the same name is left out");
        }
    }

    /// Compile a picture of an Icon Composer file as an icon of the app.
    fn composed_icon(
        &mut self,
        path: &Path,
        name: String,
        is_alternate: bool,
    ) -> Result<Option<AppIcon>, String> {
        if !self.options.in_car.is_empty() {
            self.warn(
                path,
                "the app has an Assets.car that was compiled elsewhere: this icon is left out",
            );
            return Ok(None);
        }
        let picture = icon_composer::draw(path)?;
        for warning in &picture.warnings {
            self.warn(path, warning);
        }
        self.warn(
            path,
            "the icon is a flat picture, without glass, shadows and a dark and a tinted variant",
        );
        let side = icon_composer::SIDE;
        let bitmap = Bitmap {
            width: side.into(),
            height: side.into(),
            pixels: picture.pixels,
        };
        let chunk = rendition::bitmap(
            bitmap.width,
            bitmap.height,
            &bitmap.pixels,
            Intent::Original,
            Origin::default(),
            1,
            &format!("{name}.png"),
        );
        let image = IconImage {
            half_points: u32::from(side) * 2,
            variant: Variant {
                scale: 1,
                ..Variant::default()
            },
            chunk,
        };
        let renditions = icon_renditions(&name, vec![image]);
        self.add_icon(path, name.clone(), renditions);
        let mut icon = AppIcon::default();
        // `actool` makes no files of an alternate one, also not for an old iOS.
        if !is_alternate && self.options.icon_files != IconFiles::None {
            self.draw_icon_files(&name, &bitmap, &HOME_SCREEN, &mut icon)?;
        }
        icon.name = Some(name);
        Ok(Some(icon))
    }

    /// Warn of a colour that the target names and no catalogue has, in the words of `actool`.
    fn missing_colors(&mut self) {
        for (kind, name) in [
            ("Accent", self.options.accent_color),
            ("Background", self.options.widget_background_color),
        ] {
            let name = name.unwrap_or_default();
            if !name.is_empty() && !self.color_sets.contains_key(name) {
                let missing =
                    format!("{kind} color ‘{name}’ is not present in any asset catalogs.");
                self.out.warnings.push(missing);
            }
        }
    }

    /// Compile the data sets, after the images: a set of the same name as an image set becomes
    /// a part of that asset.
    fn data_sets(&mut self) -> Result<(), String> {
        for (name, set) in std::mem::take(&mut self.data_sets) {
            if self.is_in_car(&set) {
                continue;
            }
            let contents = contents(&set)?;
            let chosen = self.data_files(&set, &contents);
            if chosen.is_empty() {
                self.unlisted(&set, &contents, "data")?;
                continue;
            }
            if !self.options.in_car.is_empty() {
                self.warn(
                    &set,
                    "the app has an Assets.car that was compiled elsewhere: left out",
                );
                continue;
            }
            let asset = self.asset(name);
            for (variant, entry) in chosen {
                if asset.has(variant) {
                    return Err(same_case(&asset.name));
                }
                let bytes = fs::read(&entry.path)
                    .map_err(|error| format!("{}: {error}", entry.path.display()))?;
                let own = text(entry.json, "universal-type-identifier").filter(|it| !it.is_empty());
                let identifier =
                    own.map_or_else(|| file_types::identifier(entry.file), str::to_string);
                asset
                    .renditions
                    .push((variant, rendition::data(&identifier, &bytes)));
            }
        }
        Ok(())
    }

    /// The files of a data set, by the case that each is for.
    fn data_files<'a>(&mut self, set: &Path, contents: &'a Json) -> BTreeMap<Variant, Entry<'a>> {
        let mut chosen = BTreeMap::new();
        for entry in self.entries(set, contents, "data") {
            let file = entry.file;
            let idiom = entry.variant.idiom;
            if idiom > PAD {
                self.warn(
                    set,
                    &format!("a data set has no files for the device of {file}: left out"),
                );
                continue;
            }
            // `actool` does not look at the others, such as a language or an appearance.
            let case = special_case(entry.json).filter(|case| {
                matches!(
                    *case,
                    "memory" | "graphics-feature-set" | "display-gamut" | "subtype"
                )
            });
            if let Some(case) = case {
                self.warn(
                    set,
                    &format!("`{case}` is not supported: {file} is left out"),
                );
                continue;
            }
            let variant = Variant {
                scale: 1,
                idiom,
                ..Variant::default()
            };
            match chosen.entry(variant) {
                btree_map::Entry::Vacant(place) => {
                    place.insert(entry);
                }
                btree_map::Entry::Occupied(_) => self.warn(
                    set,
                    &format!("{file} is for the same case as another file: left out"),
                ),
            }
        }
        chosen
    }

    /// Warn about a set that has files, when its description lists none.
    fn unlisted(&mut self, set: &Path, contents: &Json, key: &str) -> Result<(), String> {
        let read = |error| format!("{}: {error}", set.display());
        if list(contents, key).any(|json| json.get("filename").is_some()) {
            return Ok(());
        }
        for entry in fs::read_dir(set).map_err(read)? {
            let name = entry.map_err(read)?.file_name();
            if name != "Contents.json" && !name.to_string_lossy().starts_with('.') {
                self.warn(set, "its Contents.json lists no file: left out");
                break;
            }
        }
        Ok(())
    }

    /// Compile the symbol sets, after the images and the data and before the colours: a set of
    /// the same name as an image set becomes a part of that asset.
    fn symbol_sets(&mut self) -> Result<(), String> {
        for (name, set) in std::mem::take(&mut self.symbol_sets) {
            if self.is_in_car(&set) {
                continue;
            }
            let contents = contents(&set)?;
            let (chosen, is_mirrored) = self.symbols(&set, &contents)?;
            if chosen.is_empty() {
                self.unlisted(&set, &contents, "symbols")?;
                continue;
            }
            if !self.options.in_car.is_empty() {
                self.warn(
                    &set,
                    "the app has an Assets.car that was compiled elsewhere: left out",
                );
                continue;
            }
            let rendering = contents.get("properties");
            let rendering = rendering.and_then(|it| text(it, "symbol-rendering-intent"));
            let rendering = match rendering {
                Some("template") => SymbolRendering::Template,
                Some("multicolor") => SymbolRendering::Multicolor,
                Some("hierarchical") => SymbolRendering::Hierarchical,
                Some("palette") => SymbolRendering::Palette,
                _ => SymbolRendering::Automatic,
            };
            let mut renditions = Vec::new();
            for (variant, entry) in chosen {
                let file = entry.file;
                let bytes = fs::read(&entry.path)
                    .map_err(|error| format!("{}: {error}", entry.path.display()))?;
                let symbol = match Symbol::read(&bytes) {
                    Ok(symbol) => symbol,
                    Err(symbol::Error::Invalid(why)) => {
                        return Err(format!("{}: {file} {why}", set.display()));
                    }
                    Err(symbol::Error::Unsupported(why)) => {
                        self.warn(&set, &format!("{file} is left out: {why}"));
                        continue;
                    }
                };
                renditions.extend(symbol.glyphs.iter().map(|glyph| {
                    let variant = Variant {
                        glyph_weight: glyph.weight as u16,
                        glyph_size: glyph.size as u16,
                        ..variant
                    };
                    (
                        variant,
                        rendition::glyph(&symbol, glyph, rendering, is_mirrored, file),
                    )
                }));
            }
            if !renditions.is_empty() {
                self.asset(name).renditions.extend(renditions);
            }
        }
        Ok(())
    }

    /// The templates of a symbol set, by the case that each is for, and whether the system turns
    /// them around for the other direction of the language.
    fn symbols<'a>(
        &mut self,
        set: &Path,
        contents: &'a Json,
    ) -> Result<(BTreeMap<Variant, Entry<'a>>, bool), String> {
        let mut entries = self.entries(set, contents, "symbols");
        entries.retain(|entry| {
            let case = special_case(entry.json);
            if let Some(case) = case {
                let file = entry.file;
                self.warn(
                    set,
                    &format!("`{case}` is not supported: {file} is left out"),
                );
            }
            case.is_none()
        });
        let is_mirrored = set_directions(&mut entries, contents, "symbols");
        let mut chosen: BTreeMap<Variant, Entry> = BTreeMap::new();
        for entry in entries {
            let variant = Variant {
                part: Part::Glyph,
                scale: 1,
                ..entry.variant
            };
            let own_direction = direction(entry.json);
            let file = entry.file;
            // `actool` uses the last one.
            let Some(other) = chosen.insert(variant, entry) else {
                continue;
            };
            if direction(other.json) != own_direction {
                return Err(format!(
                    "{}: {} and {file} are for the same case, because one of the symbols has no \
                     direction",
                    set.display(),
                    other.file
                ));
            }
            self.warn(
                set,
                &format!(
                    "{} is for the same case as another symbol: left out",
                    other.file
                ),
            );
        }
        Ok((chosen, is_mirrored))
    }

    /// Compile the colour sets, after the images: a set of the same name as an image set
    /// becomes a part of that asset.
    fn color_sets(&mut self) -> Result<(), String> {
        let sets = std::mem::take(&mut self.color_sets);
        let accent = self.options.accent_color.filter(|name| !name.is_empty());
        let background = self.options.widget_background_color;
        for (name, set) in sets {
            let contents = contents(&set)?;
            let mut colors: BTreeMap<Variant, Vec<u8>> = BTreeMap::new();
            // Also the ones that only `actool` compiles.
            let mut has_color = false;
            for json in list(&contents, "colors") {
                // A new project has an accent colour with no colour in it.
                let (Some(color), Some(idiom)) = (json.get("color"), idiom(json)) else {
                    continue;
                };
                has_color = true;
                if let Some(case) = special_case(json).filter(|key| *key != "display-gamut") {
                    self.warn(
                        &set,
                        &format!("`{case}` is not supported: its colour is left out"),
                    );
                    continue;
                }
                let variant = Variant {
                    part: Part::Color,
                    appearance: appearance(json).unwrap_or_default(),
                    display_p3: text(json, "display-gamut") == Some("display-P3"),
                    scale: 1,
                    idiom,
                    ..Variant::default()
                };
                match color::read(color) {
                    _ if colors.contains_key(&variant) => {
                        self.warn(&set, "two colours are for the same case: one is left out");
                    }
                    Ok(color) => {
                        colors.insert(variant, rendition::color(&name, &color));
                    }
                    Err(error) => self.warn(&set, &format!("a colour is left out: {error}")),
                }
            }
            let is_in_car = self.is_in_car(&set);
            if colors.is_empty() && !(is_in_car && has_color) {
                continue;
            }
            if !is_in_car && !self.options.in_car.is_empty() {
                self.warn(
                    &set,
                    "the app has an Assets.car that was compiled elsewhere: left out",
                );
                continue;
            }
            if accent == Some(name.as_str()) {
                self.out.accent_color = Some(name.clone());
            }
            if background == Some(name.as_str()) {
                self.out.widget_background_color = Some(name.clone());
            }
            if is_in_car {
                continue;
            }
            self.asset(name).renditions.extend(colors);
        }
        Ok(())
    }

    /// Ship the files `actool` leaves beside the catalogue.
    fn icon_files(
        &mut self,
        name: String,
        entries: &[Entry<'_>],
        wanted: IconFiles,
    ) -> Result<AppIcon, String> {
        let mut icon = AppIcon::default();
        let large = large(entries);
        let mut missing = HOME_SCREEN.to_vec();
        for entry in without_appearance(entries) {
            let Some(size) = size(entry.json) else {
                continue;
            };
            let is_pad = match entry.variant.idiom {
                0 if entry.json.get("scale").is_none() && size == "1024x1024" => continue,
                0 | PHONE => false,
                PAD => true,
                _ => continue,
            };
            let home_screen = HOME_SCREEN.iter().find(|it| it.is_pad == is_pad);
            let is_home_screen =
                entry.variant.scale == 2 && home_screen.is_some_and(|it| it.size == size);
            match wanted {
                IconFiles::None => continue,
                IconFiles::HomeScreen if !is_home_screen => continue,
                // `actool` makes the files of the large picture, and none without it.
                IconFiles::HomeScreen if entry.variant.idiom == 0 => continue,
                _ => {}
            }
            let is_for_all = entry.variant.idiom == 0;
            if is_home_screen && !is_for_all {
                missing.retain(|it| it.is_pad != is_pad);
            }
            let (device, files) = icon.files_for(is_pad);
            let base = format!("{name}{size}");
            let file = format!("{base}{}{device}", suffix(entry.variant.scale));
            let file = format!("{file}.{}", extension(&entry.path));
            self.out.loose.insert(file, entry.path.clone());
            if is_for_all {
                icon.files_for_all.push(base);
            } else {
                files.push(base);
            }
        }
        if let Some(large) = large
            && wanted != IconFiles::None
            && !missing.is_empty()
        {
            let bytes = fs::read(&large.path).map_err(|error| error.to_string());
            match bytes.and_then(|bytes| decode_as_srgb(&bytes)) {
                Ok((picture, _)) => {
                    self.draw_icon_files(&name, &bitmap(&picture), &missing, &mut icon)?;
                }
                // Only a catalogue that a Mac compiled can have such an icon.
                Err(error) => self.warn(
                    &large.path,
                    &format!("{error}: no smaller files are made of it"),
                ),
            }
        }
        for files in [&mut icon.files, &mut icon.pad_files] {
            files.sort();
            files.dedup();
        }
        icon.name = Some(name);
        let is_for = |idiom| entries.iter().any(|entry| entry.variant.idiom == idiom);
        icon.is_for_phone = is_for(PHONE) || is_for(MARKETING);
        icon.is_for_pad = is_for(PAD);
        Ok(icon)
    }

    /// Make files for the home screen of the large picture.
    fn draw_icon_files(
        &mut self,
        name: &str,
        large: &Bitmap,
        files: &[HomeScreen],
        icon: &mut AppIcon,
    ) -> Result<(), String> {
        for file in files {
            let (device, names) = icon.files_for(file.is_pad);
            let base = format!("{name}{}", file.size);
            let path = format!("{base}@2x{device}.png");
            // With the setting for all files, this can be the one for `universal`.
            if !self.out.loose.contains_key(&path) {
                let bytes = vector::png(&large.resized(file.pixels, file.pixels))?;
                self.out.drawn.insert(path, bytes);
            }
            names.push(base);
        }
        Ok(())
    }

    fn loose_icon(&mut self, name: &str, entries: &[Entry<'_>]) -> AppIcon {
        let mut icon = AppIcon::default();
        for entry in without_appearance(entries) {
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
pub(super) fn contents(folder: &Path) -> Result<Json, String> {
    let path = folder.join("Contents.json");
    if !path.exists() {
        return Ok(Json::Null);
    }
    let text = fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    json::parse(&text).map_err(|error| format!("{}: {error}", path.display()))
}

pub(super) fn list<'a>(contents: &'a Json, key: &str) -> impl Iterator<Item = &'a Json> {
    let items = match contents.get(key) {
        Some(Json::Array(items)) => items.as_slice(),
        _ => &[],
    };
    items.iter()
}

/// `actool` makes the files for the home screen of this picture, which has no scale.
fn large<'a, 'b>(entries: &'a [Entry<'b>]) -> Option<&'a Entry<'b>> {
    without_appearance(entries).find(|entry| {
        entry.variant.idiom == 0
            && size(entry.json) == Some("1024x1024")
            && entry.json.get("scale").is_none()
    })
}

/// The size of a PNG file. A file of another kind is an error later.
pub(super) fn pixels(path: &Path) -> Option<(u32, u32)> {
    let mut start = [0; 24];
    fs::File::open(path).ok()?.read_exact(&mut start).ok()?;
    png_size(&start)
}

pub(super) fn png_size(file: &[u8]) -> Option<(u32, u32)> {
    let number = |at: usize| Some(u32::from_be_bytes(*file.get(at..)?.first_chunk()?));
    file.starts_with(png::SIGNATURE)
        .then_some((number(16)?, number(20)?))
}

/// The size that the image of an app icon has to have. No image fits half a pixel.
fn pixels_of_icon(entry: &Entry<'_>) -> Option<(f64, f64)> {
    let (width, height) = size(entry.json)?.split_once('x')?;
    let side = |points: &str| {
        let points = points.parse::<f64>().ok()?;
        Some(points * f64::from(entry.variant.scale))
    };
    Some((side(width)?, side(height)?))
}

fn size(json: &Json) -> Option<&str> {
    let size = json.get("size").and_then(Json::as_str)?;
    // It becomes a part of the name of a file.
    let mut sides = size.split('x').map(str::parse::<f32>);
    sides.all(|side| side.is_ok()).then_some(size)
}

/// The scale as it is in the name of a loose file.
fn suffix(scale: u16) -> &'static str {
    match scale {
        2 => "@2x",
        3 => "@3x",
        _ => "",
    }
}

pub(super) fn extension(path: &Path) -> &str {
    path.extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("png")
}

pub(super) fn text<'a>(json: &'a Json, key: &str) -> Option<&'a str> {
    json.get(key).and_then(Json::as_str)
}

/// The device an entry is for, or `None` for one of another platform, which `actool`
/// leaves out without a message too. It does not look at the `platform` of an image or
/// a colour for any device.
fn idiom(json: &Json) -> Option<u16> {
    match text(json, "idiom") {
        None | Some("universal") => Some(0),
        Some("iphone") => Some(PHONE),
        Some("ipad") => Some(PAD),
        Some("car") => Some(4),
        Some("ios-marketing") => Some(MARKETING),
        _ => None,
    }
}

/// The appearance an entry is for, or the one there is no number for.
fn appearance(json: &Json) -> Result<Appearance, &str> {
    let (mut style, mut high) = (Appearance::Any, false);
    for appearance in list(json, "appearances") {
        match appearance.get("value").and_then(Json::as_str) {
            Some("dark") => style = Appearance::Dark,
            Some("light") => style = Appearance::Light,
            Some("high") => high = true,
            other => return Err(other.unwrap_or("appearances")),
        }
    }
    Ok(match style {
        _ if !high => style,
        Appearance::Dark => Appearance::HighContrastDark,
        Appearance::Light => Appearance::HighContrastLight,
        _ => Appearance::HighContrast,
    })
}

/// The appearance that an app icon is for, or the one that is not supported. As with `actool`,
/// the last `luminosity` counts, and an unknown one is never ignored. Another kind, such as a high
/// contrast, changes nothing.
fn icon_appearance(json: &Json) -> Result<Appearance, &str> {
    let mut look = Ok(Appearance::Any);
    for value in list(json, "appearances").filter_map(luminosity) {
        look = match value {
            "dark" => Ok(Appearance::Dark),
            "tinted" => Ok(Appearance::Tinted),
            "light" => Err("light"),
            _ => return Err(value),
        };
    }
    look
}

fn luminosity(appearance: &Json) -> Option<&str> {
    let is_luminosity = text(appearance, "appearance") == Some("luminosity");
    text(appearance, "value").filter(|_| is_luminosity)
}

/// The images for a loose file, which the system cannot choose by an appearance.
fn without_appearance<'a, 'b>(entries: &'a [Entry<'b>]) -> impl Iterator<Item = &'a Entry<'b>> {
    entries
        .iter()
        .filter(|entry| entry.variant.appearance == Appearance::Any)
}

/// Whether Xcode found no place for the file of an entry.
pub(super) fn is_unassigned(json: &Json) -> bool {
    json.get("unassigned") == Some(&Json::Bool(true))
}

/// The direction of the language that an entry is for.
fn direction(json: &Json) -> Direction {
    match text(json, "language-direction") {
        Some("left-to-right") => Direction::LeftToRight,
        Some("right-to-left") => Direction::RightToLeft,
        _ => Direction::Any,
    }
}

/// Give the entries of a set, by `key`, their directions. Returns whether all are for the same
/// one, and then the system turns them around for the other one.
///
/// As with `actool`, an entry without a file or for a Mac or a watch counts too, and beside an entry
/// without a direction all the others are for any direction.
fn set_directions(entries: &mut [Entry<'_>], contents: &Json, key: &str) -> bool {
    const DEVICES: [&str; 6] = ["universal", "iphone", "ipad", "car", "mac", "watch"];
    let directions: BTreeSet<Direction> = list(contents, key)
        .filter(|json| text(json, "idiom").is_some_and(|it| DEVICES.contains(&it)))
        .filter(|json| !is_unassigned(json) && special_key(json) != Some("language-direction"))
        .map(direction)
        .collect();
    if directions.contains(&Direction::Any) {
        return false;
    }
    for entry in entries {
        entry.variant.direction = direction(entry.json);
    }
    directions.len() == 1
}

/// What an entry depends on beyond the device, the scale, the appearance and the direction of
/// the language.
fn special_case(json: &Json) -> Option<&str> {
    appearance(json).err().or_else(|| special_key(json))
}

fn special_key(json: &Json) -> Option<&str> {
    let Json::Object(fields) = json else {
        return None;
    };
    fields.iter().find_map(|(key, value)| match key.as_str() {
        "filename" | "idiom" | "scale" | "size" | "platform" | "appearances" | "resizing"
        | "alignment-insets" | "compression-type" | "color-space" | "folder" | "expected-size"
        | "color" => None,
        "display-gamut" if value.as_str() == Some("sRGB") => None,
        "language-direction" if direction(json) != Direction::Any => None,
        _ => Some(key.as_str()),
    })
}

/// An image of a set.
enum Image {
    /// It can also be a part of a sprite atlas.
    Picture(Picture),
    /// The rendition of a file that the system decodes.
    File(Vec<u8>),
}

type Images = Vec<(Variant, Image)>;

/// The images of an image set, and what to warn about.
fn encode_images(
    chosen: &BTreeMap<Variant, Entry<'_>>,
    intent: Intent,
    origin: Origin,
    is_for_atlas: bool,
) -> Result<(Images, Vec<String>), String> {
    let mut warnings = Vec::new();
    let mut images: BTreeMap<Variant, Image> = BTreeMap::new();
    let mut drawings: BTreeMap<Variant, (&Entry<'_>, Drawing)> = BTreeMap::new();
    let mut vectors: BTreeMap<Variant, Image> = BTreeMap::new();
    for (&variant, entry) in chosen {
        let named = |error: String| format!("{}: {error}", entry.file);
        let bytes = fs::read(&entry.path).map_err(|error| named(error.to_string()))?;
        let Some(kind) = vector_kind(entry, &bytes) else {
            let image = encode_image(entry, bytes, intent, origin, is_for_atlas, &mut warnings)
                .map_err(named)?;
            if is_for_atlas && matches!(image, Image::File(_)) {
                warnings.push(format!(
                    "{} is an image by itself, not a part of the atlas: only a PNG and a JPEG that \
                     is upright and has sRGB colours can be one",
                    entry.file
                ));
            }
            images.insert(variant, image);
            continue;
        };
        let place = if origin.keeps_vector {
            Variant {
                part: Part::Vector,
                ..variant
            }
        } else {
            // One for all the scales, which is the one for the largest.
            Variant {
                scale: 0,
                ..variant
            }
        };
        let file = rendition::vector_file(kind, &bytes, origin.is_mirrored, entry.file);
        vectors.insert(place, Image::File(file));
        let drawing = match kind {
            VectorKind::Svg => Drawing::svg(&bytes),
            VectorKind::Pdf => Drawing::pdf(bytes),
        };
        drawings.insert(variant, (entry, drawing.map_err(named)?));
    }

    for (&variant, (entry, drawing)) in &drawings {
        let at = |scale| Variant { scale, ..variant };
        // `actool` looks in this order for the drawing of a scale that has no file.
        let stands_in = [1, 3, 2]
            .map(at)
            .iter()
            .find(|it| drawings.contains_key(it))
            == Some(&variant);
        for scale in [1, 2, 3] {
            if scale != variant.scale && (!stands_in || chosen.contains_key(&at(scale))) {
                continue;
            }
            let bitmap = drawing
                .draw(scale)
                .map_err(|error| format!("{}: {error}", entry.file))?;
            let picture = Picture {
                bitmap,
                intent,
                origin: Origin {
                    is_drawn: true,
                    ..origin
                },
                scale: scale.into(),
                source: entry.file.to_string(),
            };
            images.insert(at(scale), Image::Picture(picture));
        }
        let turned = (origin.keeps_vector && drawing.is_turned())
            .then_some("its page has a rotation, which the system adds when it draws the vector");
        let missing = drawing.warnings().into_iter().chain(turned);
        warnings.extend(missing.map(|warning| format!("{}: {warning}", entry.file)));
    }
    Ok((images.into_iter().chain(vectors).collect(), warnings))
}

/// `actool` stops the build here too, because both would have the same key.
fn same_case(name: &str) -> String {
    format!(
        "an image set and a data set are called `{name}`, and both have a file for the same device \
         and the scale 1x: give one of them another name"
    )
}

fn vector_kind(entry: &Entry<'_>, bytes: &[u8]) -> Option<VectorKind> {
    let is_raster = bytes.starts_with(png::SIGNATURE)
        || bytes.starts_with(jpeg::SIGNATURE)
        || heif::is_heif(bytes);
    let is_named_pdf = extension(&entry.path).eq_ignore_ascii_case("pdf");
    // A PDF can have other bytes before its signature. An image with a wrong name is still an image.
    if bytes.starts_with(b"%PDF-") || (is_named_pdf && !is_raster) {
        Some(VectorKind::Pdf)
    } else if extension(&entry.path).eq_ignore_ascii_case("svg") {
        Some(VectorKind::Svg)
    } else {
        None
    }
}

fn encode_image(
    entry: &Entry<'_>,
    bytes: Vec<u8>,
    intent: Intent,
    origin: Origin,
    is_for_atlas: bool,
    warnings: &mut Vec<String>,
) -> Result<Image, String> {
    let scale = entry.variant.scale.into();
    let picture = |bitmap| {
        Image::Picture(Picture {
            bitmap,
            intent,
            origin,
            scale,
            source: entry.file.to_string(),
        })
    };
    let (kind, width, height, orientation) = if bytes.starts_with(jpeg::SIGNATURE) {
        let jpeg = jpeg::inspect(&bytes)?;
        if !matches!(jpeg.components, 1 | 3) {
            return Err("a JPEG in print colours is not supported".to_string());
        }
        if is_for_atlas && jpeg.srgb && jpeg.orientation == 1 {
            return Ok(picture(vector::jpeg(&bytes)?));
        }
        (ImageKind::Jpeg, jpeg.width, jpeg.height, jpeg.orientation)
    } else if heif::is_heif(&bytes) {
        let heic = heif::inspect(&bytes)?;
        (ImageKind::Heic, heic.width, heic.height, heic.orientation)
    } else {
        let (image, warning) = decode_as_srgb(&bytes)?;
        warnings.extend(warning.map(|it| format!("{}: {it}", entry.file)));
        return Ok(picture(bitmap(&image)));
    };
    let file = ImageFile {
        kind,
        width,
        height,
        orientation,
        bytes: &bytes,
    };
    Ok(Image::File(rendition::image_file(
        &file, intent, origin, scale, entry.file,
    )))
}

/// The image in sRGB, and what to warn about.
fn decode_as_srgb(bytes: &[u8]) -> Result<(png::Png, Option<String>), String> {
    if !bytes.starts_with(png::SIGNATURE) {
        return Err("only PNG, JPEG, HEIC, PDF and SVG images are supported".to_string());
    }
    png::decode_as_srgb(bytes)
}

/// The pixels in the order of the catalogue, alpha premultiplied.
pub(super) fn bitmap(image: &png::Png) -> Bitmap {
    let pixels = image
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
    Bitmap {
        width: image.width,
        height: image.height,
        pixels,
    }
}

type Renditions = Vec<(Variant, Vec<u8>)>;

/// One size of an app icon.
struct IconImage {
    /// An iPad icon has 83.5 points.
    half_points: u32,
    variant: Variant,
    chunk: Vec<u8>,
}

/// The renditions of an app icon, and what to warn about.
fn encode_icon(name: &str, entries: &[Entry<'_>]) -> Result<(Renditions, Vec<String>), String> {
    let mut images = Vec::new();
    let mut warnings = Vec::new();
    for entry in entries {
        let points = size(entry.json)
            .and_then(|size| size.split('x').next())
            .and_then(|points| points.parse::<f32>().ok())
            .filter(|points| (1.0..=4096.0).contains(points))
            .ok_or_else(|| format!("{} has no size", entry.file))?;
        let bytes = fs::read(&entry.path).map_err(|error| format!("{}: {error}", entry.file))?;
        let (image, warning) =
            decode_as_srgb(&bytes).map_err(|error| format!("{}: {error}", entry.file))?;
        warnings.extend(warning.map(|it| format!("{}: {it}", entry.file)));
        images.push(IconImage {
            half_points: (points * 2.0) as u32,
            variant: entry.variant,
            chunk: Picture {
                bitmap: bitmap(&image),
                intent: Intent::Original,
                origin: Origin::default(),
                scale: entry.variant.scale.into(),
                source: entry.file.to_string(),
            }
            .chunk(),
        });
    }
    Ok((icon_renditions(name, images), warnings))
}

/// The picture of an extension for the App Store, which is there as an image.
fn encode_store_icon(entry: &Entry<'_>) -> Result<(Renditions, Vec<String>), String> {
    let mut warnings = Vec::new();
    let named = |error: String| format!("{}: {error}", entry.file);
    let bytes = fs::read(&entry.path).map_err(|error| named(error.to_string()))?;
    let intent = Intent::Original;
    let image = encode_image(
        entry,
        bytes,
        intent,
        Origin::default(),
        false,
        &mut warnings,
    )
    .map_err(named)?;
    let chunk = match image {
        Image::Picture(picture) => picture.chunk(),
        Image::File(chunk) => chunk,
    };
    Ok((vec![(entry.variant, chunk)], warnings))
}

/// Each image, filed under the place of its size among all of them, and for each device a
/// list of its sizes.
fn icon_renditions(name: &str, images: Vec<IconImage>) -> Renditions {
    let sizes: BTreeSet<u32> = images.iter().map(|image| image.half_points).collect();
    let sizes: Vec<u32> = sizes.into_iter().collect();

    let mut renditions: BTreeMap<Variant, Vec<u8>> = BTreeMap::new();
    let mut lists: BTreeMap<u16, BTreeSet<[u32; 3]>> = BTreeMap::new();
    for image in images {
        let size = image.half_points;
        let index = sizes.partition_point(|other| *other < size) as u16 + 1;
        // An icon for any device is there once for each.
        let idioms = match image.variant.idiom {
            0 => [PHONE, PAD].as_slice(),
            _ => std::slice::from_ref(&image.variant.idiom),
        };
        for &idiom in idioms {
            let variant = Variant {
                part: Part::Icon,
                idiom,
                icon_index: index,
                ..image.variant
            };
            let place = renditions.entry(variant);
            place.or_insert_with(|| image.chunk.clone());
            let list = lists.entry(idiom).or_default();
            list.insert([u32::from(index), size / 2, size / 2]);
        }
    }
    let lists = lists.into_iter().map(|(idiom, list)| {
        let sizes: Vec<[u32; 3]> = list.into_iter().map(|[i, w, h]| [w, h, i]).collect();
        let variant = Variant {
            part: Part::IconSizes,
            scale: 1,
            idiom,
            ..Variant::default()
        };
        (variant, rendition::icon_sizes(name, &sizes))
    });
    renditions.into_iter().chain(lists).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::car::Car;

    const PNG: &str = "AssetsSample/Sources/Assets.xcassets/Sample.imageset/sample.png";

    /// A catalogue called after the test, empty.
    fn catalog(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("paron_catalog_{name}"));
        let _ = fs::remove_dir_all(&root);
        let catalog = root.join("Assets.xcassets");
        fs::create_dir_all(&catalog).unwrap();
        catalog
    }

    /// Add a set with `contents`, and an image under each of the names in `files`:
    /// a real one for a `.png`.
    /// The pixels on each side that an icon has to have, when `file` is one.
    fn side_of_icon(contents: &str, file: &str) -> Option<u32> {
        let contents = json::parse(contents).unwrap();
        let entry = list(&contents, "images").find(|it| text(it, "filename") == Some(file))?;
        let side: f32 = size(entry)?.split('x').next()?.parse().ok()?;
        let scale = text(entry, "scale").map_or(1.0, |scale| scale[..1].parse().unwrap());
        Some((side * scale) as u32)
    }

    fn add(catalog: &Path, set: &str, contents: &str, files: &[&str]) {
        let set = catalog.join(set);
        fs::create_dir_all(&set).unwrap();
        fs::write(set.join("Contents.json"), contents).unwrap();
        for file in files {
            if let Some(side) = side_of_icon(contents, file) {
                let bitmap = Bitmap {
                    width: side,
                    height: side,
                    pixels: vec![[200, 80, 20, 255]; (side * side) as usize],
                };
                fs::write(set.join(file), vector::png(&bitmap).unwrap()).unwrap();
            } else if extension(Path::new(file)) == "png" {
                fs::copy(crate::test_fixtures::fixture(PNG), set.join(file)).unwrap();
            } else {
                fs::write(set.join(file), b"%PDF-1.7").unwrap();
            }
        }
    }

    const ICON: Options<'_> = Options {
        app_icon: Some("AppIcon"),
        alternate_icons: &[],
        has_all_icons: false,
        launch_image: None,
        accent_color: None,
        widget_background_color: None,
        icon_files: IconFiles::HomeScreen,
        minimum_os: None,
        in_car: &[],
        messages: stickers::Options {
            has_icon: false,
            pack_prefix: None,
            strings: &[],
        },
    };

    fn compile_one(catalog: &Path, options: Options<'_>) -> Compiled {
        compile(&[catalog.to_path_buf()], options).expect("compiles")
    }

    /// The files that `actool` makes of a large icon, without the name of the icon, and their sides.
    const HOME_SCREEN_FILES: [(&str, u32); 2] = [("60x60@2x.png", 120), ("76x76@2x~ipad.png", 152)];

    /// The files that were made, with the pixels of a side.
    fn drawn(compiled: &Compiled) -> Vec<(String, u32)> {
        let files = compiled.drawn.iter().map(|(name, bytes)| {
            let picture = png::decode(bytes).unwrap();
            assert_eq!(picture.width, picture.height);
            (name.clone(), picture.width)
        });
        files.collect()
    }

    /// The names in a catalogue, and how many renditions they have in all.
    fn summary(compiled: &Compiled) -> (Vec<String>, u32) {
        let data = compiled.car.as_deref().expect("a catalogue");
        let car = Car::parse(data).unwrap();
        (
            crate::assets::car::names(data),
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

    /// The renditions in a catalogue of one asset: the scale, the part, the flags, and the
    /// name of the file.
    fn renditions(compiled: &Compiled) -> Vec<(u16, u16, u32, String)> {
        let data = compiled.car.as_deref().expect("a catalogue");
        let car = Car::parse(data).unwrap();
        let tree = car.tree_of(data, "RENDITIONS").unwrap();
        let leaf = car.leaf(data, tree.child as usize).unwrap();
        let mut found: Vec<_> = leaf
            .indices
            .iter()
            .map(|&(value, key)| {
                let key = car.block_of(data, key as usize);
                let short = |index: usize| u16::from_le_bytes([key[index * 2], key[index * 2 + 1]]);
                let chunk = car.block_of(data, value as usize);
                let flags = u32::from_le_bytes(*chunk[8..].first_chunk().unwrap());
                let name = chunk[40..168].split(|&byte| byte == 0).next().unwrap();
                let name = String::from_utf8(name.to_vec()).unwrap();
                (short(2), short(7), flags, name)
            })
            .collect();
        found.sort();
        found
    }

    /// Write a PNG in Display P3.
    fn write_p3(path: &Path, side: u32, color: [u8; 3]) {
        let mut info = ::png::Info::with_size(side, side);
        info.color_type = ::png::ColorType::Rgb;
        info.bit_depth = ::png::BitDepth::Eight;
        let profile = moxcms::ColorProfile::new_display_p3().encode().unwrap();
        info.icc_profile = Some(profile.into());
        let mut out = Vec::new();
        let encoder = ::png::Encoder::with_info(&mut out, info).unwrap();
        let pixels = color.repeat((side * side) as usize);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&pixels).unwrap();
        writer.finish().unwrap();
        fs::write(path, out).unwrap();
    }

    #[test]
    fn an_image_in_display_p3_is_there_in_srgb_with_its_dark_one() {
        let catalog = catalog("display_p3");
        let contents = r#"{"images":[{"filename":"a.png","idiom":"universal"},
            {"filename":"b.png","idiom":"universal",
             "appearances":[{"appearance":"luminosity","value":"dark"}]}]}"#;
        add(&catalog, "Logo.imageset", contents, &[]);
        let file = |name: &str| catalog.join("Logo.imageset").join(name);
        write_p3(&file("a.png"), 1, [128, 96, 80]);
        write_p3(&file("b.png"), 1, [255, 0, 0]);
        let compiled = compile_one(&catalog, Options::default());
        assert_eq!(
            warnings(&compiled),
            [
                "Logo.imageset: b.png: some colours are outside sRGB, and look less bright than \
              with Xcode"
            ]
        );
        assert!(compiled.loose.is_empty(), "{:?}", compiled.loose);
        let found = renditions(&compiled);
        let names: Vec<&str> = found.iter().map(|(_, _, _, name)| name.as_str()).collect();
        assert_eq!(names, ["a.png", "b.png"]);
        let car = compiled.car.unwrap();
        // As `actool` stores them: blue, green, red and alpha.
        let has = |pixel: [u8; 4]| {
            let frame = [b"dmp2\x01\x01\x0a\x04\x01\0\x01\0", &pixel[..]].concat();
            car.windows(frame.len()).any(|bytes| bytes == frame)
        };
        assert!(has([77, 94, 134, 255]) && has([0, 0, 255, 255]));
    }

    #[test]
    fn an_icon_in_display_p3_becomes_srgb() {
        let catalog = catalog("display_p3_icon");
        let contents = r#"{"images":[{"filename":"a.png","idiom":"universal","platform":"ios",
                                      "size":"1024x1024"}]}"#;
        add(&catalog, "AppIcon.appiconset", contents, &[]);
        let file = catalog.join("AppIcon.appiconset/a.png");
        write_p3(&file, 1024, [128, 96, 80]);
        let compiled = compile_one(
            &catalog,
            Options {
                app_icon: Some("AppIcon"),
                ..Options::default()
            },
        );
        assert_eq!(warnings(&compiled), Vec::<&str>::new());
        let (_, small) = compiled.drawn.first_key_value().unwrap();
        assert_eq!(png::decode(small).unwrap().pixels[0], [134, 94, 77, 255]);
    }

    /// Add a set whose files are drawings or a PNG, and compile it.
    fn compile_drawings(name: &str, contents: &str, files: &[(&str, &str)]) -> Compiled {
        let catalog = catalog(name);
        add(&catalog, "Icon.imageset", contents, &[]);
        for (file, fixture) in files {
            let fixture = crate::test_fixtures::fixture(fixture);
            fs::copy(fixture, catalog.join("Icon.imageset").join(file)).unwrap();
        }
        compile_one(&catalog, Options::default())
    }

    const HEART: &str = "VectorImages/heart.svg";

    #[test]
    fn a_drawing_is_there_at_each_scale_and_as_it_is() {
        let compiled = compile_drawings(
            "drawing",
            r#"{"images":[{"filename":"a.svg","idiom":"universal"}]}"#,
            &[("a.svg", HEART)],
        );
        assert_eq!(compiled.warnings, Vec::<String>::new());
        let file = || "a.svg".to_string();
        assert_eq!(
            renditions(&compiled),
            [
                (0, 181, 4, file()),
                (1, 181, 0x14, file()),
                (2, 181, 0x14, file()),
                (3, 181, 0x14, file()),
            ]
        );
    }

    #[test]
    fn a_drawing_can_be_kept_for_the_system_to_draw() {
        let compiled = compile_drawings(
            "kept_drawing",
            r#"{"images":[{"filename":"a.pdf","idiom":"universal"}],
                "properties":{"preserves-vector-representation":true,
                              "template-rendering-intent":"template"}}"#,
            &[("a.pdf", "VectorImages/circle.pdf")],
        );
        assert_eq!(compiled.warnings, Vec::<String>::new());
        let file = || "a.pdf".to_string();
        assert_eq!(
            renditions(&compiled),
            [
                (1, 42, 4, file()),
                (1, 181, 0x10c, file()),
                (2, 181, 0x10c, file()),
                (3, 181, 0x10c, file()),
            ]
        );
    }

    #[test]
    fn a_kept_drawing_with_a_rotation_is_named() {
        let compiled = compile_drawings(
            "turned_drawing",
            r#"{"images":[{"filename":"a.pdf","idiom":"universal"}],
                "properties":{"preserves-vector-representation":true}}"#,
            &[("a.pdf", "VectorImages/rotate.pdf")],
        );
        assert_eq!(
            warnings(&compiled),
            [
                "Icon.imageset: a.pdf: its page has a rotation, which the system adds when it \
                 draws the vector"
            ]
        );
    }

    #[test]
    fn a_pdf_is_known_by_its_name_too() {
        let catalog = catalog("pdf_names");
        let png = fs::read(crate::test_fixtures::fixture(PNG)).unwrap();
        let pdf = crate::test_fixtures::fixture("VectorImages/circle.pdf");
        let pdf = fs::read(pdf).unwrap();
        let late = [&[b'\n'; 1500], pdf.as_slice()].concat();
        for (name, bytes) in [
            ("Late", late.as_slice()),
            ("Image", &png),
            ("Broken", b"not a drawing"),
        ] {
            let set = catalog.join(name).with_extension("imageset");
            fs::create_dir(&set).unwrap();
            let contents = r#"{"images":[{"filename":"a.pdf","idiom":"universal"}]}"#;
            fs::write(set.join("Contents.json"), contents).unwrap();
            fs::write(set.join("a.pdf"), bytes).unwrap();
        }
        let compiled = compile_one(&catalog, Options::default());
        // Three pictures and the drawing of one, and the picture of the other.
        let names = ["Image", "Late"].map(str::to_string).to_vec();
        assert_eq!(summary(&compiled), (names, 5));
        let warnings = warnings(&compiled);
        assert!(
            warnings[0].starts_with("Broken.imageset: a.pdf: invalid PDF: shipped as loose files"),
            "{warnings:?}"
        );
    }

    #[test]
    fn a_drawing_stands_in_for_a_scale_without_a_file() {
        // As `actool` does it: 1x is made of the file for 3x, and 2x keeps its PNG.
        let compiled = compile_drawings(
            "drawing_for_a_scale",
            r#"{"images":[{"filename":"b.png","idiom":"universal","scale":"2x"},
                          {"filename":"c.svg","idiom":"universal","scale":"3x"}]}"#,
            &[("b.png", PNG), ("c.svg", HEART)],
        );
        let found = renditions(&compiled);
        let found: Vec<_> = found.iter().map(|it| (it.0, it.2, it.3.as_str())).collect();
        assert_eq!(
            found,
            [
                (0, 4, "c.svg"),
                (1, 0x14, "c.svg"),
                (2, 0x10, "b.png"),
                (3, 0x14, "c.svg"),
            ]
        );
    }

    #[test]
    fn a_part_of_a_drawing_that_is_left_out_is_named() {
        let catalog = catalog("drawing_with_text");
        let one = r#"{"images":[{"filename":"a.svg","idiom":"universal"}]}"#;
        add(&catalog, "Icon.imageset", one, &[]);
        let svg =
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><text>日</text></svg>"#;
        fs::write(catalog.join("Icon.imageset/a.svg"), svg).unwrap();
        let compiled = compile_one(&catalog, Options::default());
        assert_eq!(renditions(&compiled).len(), 4);
        assert_eq!(
            warnings(&compiled),
            [
                "Icon.imageset: a.svg: a character of its text is not drawn: \
              turn the text into outlines"
            ]
        );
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
                 {"filename":"c.png","idiom":"car","scale":"3x"},
                 {"filename":"v.pdf","idiom":"universal"}]}"#,
            &["a.png", "b.png", "c.png", "v.pdf"],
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
                "Vector.imageset: v.pdf: invalid PDF: shipped as loose files, \
                 without a rendering intent or variants for an appearance or a \
                 direction of the language",
                "Vector.imageset: the app finds v.pdf only as `Vector.pdf`",
                "Vector.imageset: c.png cannot be a loose file: left out",
            ]
        );
    }

    /// Add a symbol set with a template of the fixtures under each of the names in `files`.
    fn add_symbol(catalog: &Path, set: &str, contents: &str, files: &[&str]) {
        add(catalog, set, contents, &[]);
        for file in files {
            let template = crate::test_fixtures::fixture("Symbols/fixed.svg");
            fs::copy(template, catalog.join(set).join(file)).unwrap();
        }
    }

    /// The files in a catalogue with their flags, and the numbers of their keys.
    fn keyed_renditions(compiled: &Compiled) -> Vec<(String, u32, BTreeMap<u16, u16>)> {
        let data = compiled.car.as_deref().expect("a catalogue");
        let car = Car::parse(data).unwrap();
        let short = |bytes: &[u8]| u16::from_le_bytes(*bytes.first_chunk().unwrap());
        let format = car.chunk(data, "KEYFORMAT").unwrap()[12..].chunks(4);
        let format: Vec<u16> = format.map(short).collect();
        let tree = car.tree_of(data, "RENDITIONS").unwrap();
        let leaf = car.leaf(data, tree.child as usize).unwrap();
        leaf.indices
            .iter()
            .map(|&(value, key)| {
                let key = car.block_of(data, key as usize).chunks(2).map(short);
                let chunk = car.block_of(data, value as usize);
                let flags = u32::from_le_bytes(*chunk[8..].first_chunk().unwrap());
                let name = chunk[40..168].split(|&byte| byte == 0).next().unwrap();
                let name = String::from_utf8(name.to_vec()).unwrap();
                (name, flags, format.iter().copied().zip(key).collect())
            })
            .collect()
    }

    /// The files of the symbols in a catalogue, with the numbers of the device, the appearance
    /// and the direction, and with the flags.
    fn symbols(compiled: &Compiled) -> Vec<(String, [u16; 3], u32)> {
        let mut found: Vec<_> = keyed_renditions(compiled)
            .into_iter()
            // One of the four drawings in the template: the regular medium one.
            .filter(|(_, _, key)| (key[&2], key.get(&26), key.get(&27)) == (59, Some(&4), Some(&2)))
            .map(|(name, flags, key)| {
                let case = [15, 7, 4].map(|id| key.get(&id).copied().unwrap_or(0));
                (name, case, flags)
            })
            .collect();
        found.sort();
        found
    }

    #[test]
    fn image_sets_compile_by_direction() {
        let left = r#","language-direction":"left-to-right""#;
        let right = r#","language-direction":"right-to-left""#;
        let dark = r#","appearances":[{"appearance":"luminosity","value":"dark"}]"#;
        let entry = |file: &str, more: &str| {
            format!(r#"{{"filename":"{file}","idiom":"universal","scale":"2x"{more}}}"#)
        };
        let empty = |more: &str| format!(r#"{{"idiom":"universal","scale":"1x"{more}}}"#);
        // The appearance and the direction of each file, and its flags. Each set was compiled with
        // `actool` too, which takes one of the two images by chance when both are for one case.
        type Case<'a> = (Vec<String>, &'a [(&'a str, [u16; 2], u32)], &'a [&'a str]);
        let same_case = "Arrow.imageset: b.png is for the same case as another image: left out";
        let unassigned = r#","unassigned":true"#;
        let cases: [Case; 10] = [
            (
                vec![entry("a.png", left), entry("b.png", right)],
                &[("a.png", [0, 5], 16), ("b.png", [0, 4], 16)],
                &[],
            ),
            // One direction: the system turns it around for the other one.
            (vec![entry("a.png", left)], &[("a.png", [0, 5], 80)], &[]),
            (vec![entry("a.png", right)], &[("a.png", [0, 4], 80)], &[]),
            // An entry without a file counts too.
            (
                vec![entry("a.png", left), empty(right)],
                &[("a.png", [0, 5], 16)],
                &[],
            ),
            (
                vec![entry("a.png", left), empty("")],
                &[("a.png", [0, 0], 16)],
                &[],
            ),
            (
                vec![
                    entry("a.png", left),
                    entry("b.png", &format!("{right}{dark}")),
                ],
                &[("a.png", [0, 5], 16), ("b.png", [1, 4], 16)],
                &[],
            ),
            // But not one that Xcode found no place for.
            (
                vec![
                    entry("a.png", left),
                    entry("b.png", right),
                    entry("c.png", unassigned),
                ],
                &[("a.png", [0, 5], 16), ("b.png", [0, 4], 16)],
                &[],
            ),
            // Beside one for any direction, the direction does not count.
            (
                vec![entry("a.png", dark), entry("b.png", left)],
                &[("a.png", [1, 0], 16), ("b.png", [0, 0], 16)],
                &[],
            ),
            (
                vec![entry("a.png", ""), entry("b.png", left)],
                &[("a.png", [0, 0], 16)],
                &[same_case],
            ),
            (
                vec![entry("b.png", right), entry("a.png", "")],
                &[("a.png", [0, 0], 16)],
                &[same_case],
            ),
        ];
        for (entries, expected, expected_warnings) in cases {
            let catalog = catalog("image_direction");
            let contents = format!(r#"{{"images":[{}]}}"#, entries.join(","));
            add(&catalog, "Arrow.imageset", &contents, &["a.png", "b.png"]);
            let compiled = compile_one(&catalog, Options::default());
            assert_eq!(warnings(&compiled), expected_warnings, "{entries:?}");
            let mut found = keyed_renditions(&compiled);
            found.sort();
            let found: Vec<_> = found
                .iter()
                .map(|(name, flags, key)| {
                    let case = [7, 4].map(|id| key.get(&id).copied().unwrap_or(0));
                    (name.as_str(), case, *flags)
                })
                .collect();
            assert_eq!(found, expected, "{entries:?}");
        }
    }

    #[test]
    fn the_directions_share_the_picture_of_a_sprite_atlas() {
        let catalog = catalog("atlas_direction");
        add(&catalog, "Sprites.spriteatlas", "{}", &[]);
        let contents = r#"{"images":[
            {"filename":"a.png","idiom":"universal","scale":"2x",
             "language-direction":"left-to-right"},
            {"filename":"b.png","idiom":"universal","scale":"2x",
             "language-direction":"right-to-left"}]}"#;
        let files = ["a.png", "b.png"];
        add(
            &catalog,
            "Sprites.spriteatlas/Arrow.imageset",
            contents,
            &files,
        );
        let plain = r#"{"images":[{"filename":"c.png","idiom":"universal","scale":"2x"}]}"#;
        add(
            &catalog,
            "Sprites.spriteatlas/Plain.imageset",
            plain,
            &["c.png"],
        );
        let compiled = compile_one(&catalog, Options::default());
        assert_eq!(compiled.warnings, Vec::<String>::new());
        let mut found: Vec<_> = keyed_renditions(&compiled)
            .into_iter()
            .map(|(name, _, key)| (name, key[&4]))
            .collect();
        found.sort();
        let expected = [
            ("CoreStructuredImage", 0),
            ("ZZZZExplicitlyPackedAsset-2.0.0-gamut0", 0),
            ("a.png", 5),
            ("b.png", 4),
            ("c.png", 0),
        ];
        assert_eq!(
            found,
            expected.map(|(name, direction)| (name.to_string(), direction))
        );
        // The picture lists its images as `actool` does, by direction and then by identifier.
        let keys: [&[u16]; 3] = [
            &[1, 85, 2, 181, 12, 2, 17, 2, 0, 0],
            &[1, 85, 2, 181, 4, 4, 12, 2, 17, 1, 0, 0],
            &[1, 85, 2, 181, 4, 5, 12, 2, 17, 1, 0, 0],
        ];
        let mut list = [3, 0].map(u32::to_le_bytes).concat();
        for key in keys {
            let numbers = [0, 0, 0, 0, 0, 0, 1.0f32.to_bits(), key.len() as u32 * 2];
            list.extend(numbers.iter().flat_map(|it| it.to_le_bytes()));
            list.extend(key.iter().flat_map(|it| it.to_le_bytes()));
        }
        let car = compiled.car.as_deref().unwrap();
        assert!(car.windows(list.len()).any(|it| it == list));
    }

    #[test]
    fn a_drawing_can_be_for_one_direction() {
        let compiled = compile_drawings(
            "drawing_for_one_direction",
            r#"{"images":[{"filename":"a.svg","idiom":"universal",
                           "language-direction":"left-to-right"}]}"#,
            &[("a.svg", HEART)],
        );
        assert_eq!(compiled.warnings, Vec::<String>::new());
        let mut found: Vec<_> = keyed_renditions(&compiled)
            .into_iter()
            .map(|(_, flags, key)| (key[&12], key[&4], flags))
            .collect();
        found.sort_unstable();
        // The file, and the picture for each scale.
        let expected = [(0, 5, 0x44), (1, 5, 0x54), (2, 5, 0x54), (3, 5, 0x54)];
        assert_eq!(found, expected);
    }

    #[test]
    fn symbol_sets_compile_by_device_appearance_and_direction() {
        let entry_for = |device: &str, file: &str, more: &str| {
            format!(r#"{{"filename":"{file}","idiom":"{device}"{more}}}"#)
        };
        let entry = |file: &str, more: &str| entry_for("universal", file, more);
        let left = r#","language-direction":"left-to-right""#;
        let right = r#","language-direction":"right-to-left""#;
        let dark = r#","appearances":[{"appearance":"luminosity","value":"dark"}]"#;
        let compile = |entries: &[String]| {
            let catalog = catalog("symbols");
            let contents = format!(r#"{{"symbols":[{}]}}"#, entries.join(","));
            add_symbol(&catalog, "Star.symbolset", &contents, &["a.svg", "b.svg"]);
            compile(&[catalog], Options::default())
        };
        // Each one was compiled with `actool` too.
        for (entries, expected) in [
            (
                [entry("a.svg", ""), entry("b.svg", dark)],
                [([0, 0, 0], 4), ([0, 1, 0], 4)],
            ),
            // One direction: the system turns it around for the other one.
            (
                [
                    entry("a.svg", left),
                    entry("b.svg", &format!("{left}{dark}")),
                ],
                [([0, 0, 5], 68), ([0, 1, 5], 68)],
            ),
            (
                [entry("a.svg", left), entry("b.svg", right)],
                [([0, 0, 5], 4), ([0, 0, 4], 4)],
            ),
            // Beside one for any direction, the direction does not count.
            (
                [entry("a.svg", ""), entry_for("ipad", "b.svg", left)],
                [([0, 0, 0], 4), ([2, 0, 0], 4)],
            ),
        ] {
            let compiled = compile(&entries).expect("compiles");
            assert_eq!(compiled.warnings, Vec::<String>::new());
            let names = ["a.svg", "b.svg"].map(str::to_string);
            let expected: Vec<_> = (names.into_iter().zip(expected))
                .map(|(name, (case, flags))| (name, case, flags))
                .collect();
            assert_eq!(symbols(&compiled), expected, "{entries:?}");
        }

        // An entry without a file counts too.
        let empty = |more: &str| format!(r#"{{"idiom":"universal"{more}}}"#);
        for (other, expected) in [(empty(""), ([0, 0, 0], 4)), (empty(right), ([0, 0, 5], 4))] {
            let compiled = compile(&[entry("a.svg", left), other]).expect("compiles");
            let (case, flags) = expected;
            assert_eq!(symbols(&compiled), [("a.svg".to_string(), case, flags)]);
        }

        let error = compile(&[entry("a.svg", ""), entry("b.svg", right)]).unwrap_err();
        assert!(error.contains("a.svg and b.svg are for the same case"));
        let compiled = compile(&[entry("a.svg", ""), entry("b.svg", "")]).expect("compiles");
        assert_eq!(symbols(&compiled), [("b.svg".to_string(), [0; 3], 4)]);
        assert_eq!(
            warnings(&compiled),
            ["Star.symbolset: a.svg is for the same case as another symbol: left out"]
        );
    }

    #[test]
    fn only_some_entries_take_the_direction_of_a_set_away() {
        // Whether the entry counts, as for `actool`, for images and for symbols.
        let cases = [
            (r#""idiom":"universal""#, true),
            (r#""idiom":"iphone""#, true),
            (r#""idiom":"ipad""#, true),
            (r#""idiom":"car""#, true),
            (r#""idiom":"mac""#, true),
            (r#""idiom":"watch""#, true),
            (r#""idiom":"universal","unassigned":false"#, true),
            (r#""idiom":"universal","unassigned":true"#, false),
            (r#""idiom":"tv""#, false),
            (r#""idiom":"vision""#, false),
            (r#""idiom":"ios-marketing""#, false),
            (r#""scale":"1x""#, false),
            (r#""idiom":"universal","language-direction":"up""#, false),
        ];
        for (other, counts) in cases {
            let left = r#""idiom":"universal","language-direction":"left-to-right""#;
            let list = |file: &str| format!(r#"[{{"filename":"{file}",{left}}},{{{other}}}]"#);
            let catalog = catalog("direction_entries");
            let images = format!(r#"{{"images":{}}}"#, list("a.png"));
            add(&catalog, "Arrow.imageset", &images, &["a.png"]);
            let symbols = format!(r#"{{"symbols":{}}}"#, list("b.svg"));
            add_symbol(&catalog, "Star.symbolset", &symbols, &["b.svg"]);
            let compiled = compile_one(&catalog, Options::default());
            let found: BTreeSet<_> = keyed_renditions(&compiled)
                .into_iter()
                .filter(|(name, ..)| ["a.png", "b.svg"].contains(&name.as_str()))
                .map(|(name, flags, key)| (name, key.get(&4).copied().unwrap_or(0), flags))
                .collect();
            let expected = match counts {
                true => [("a.png", 0, 16), ("b.svg", 0, 4)],
                false => [("a.png", 5, 80), ("b.svg", 5, 68)],
            };
            let expected = expected.map(|(name, key, flags)| (name.to_string(), key, flags));
            assert_eq!(found, expected.into(), "{other}");
        }
    }

    #[test]
    fn a_symbol_an_image_and_a_colour_can_have_one_name() {
        let catalog = catalog("symbol_names");
        let symbol = r#"{"symbols":[{"filename":"a.svg","idiom":"universal"}]}"#;
        let image = r#"{"images":[{"filename":"a.png","idiom":"universal"}]}"#;
        let color = r#"{"colors":[{"color":{"reference":"systemRedColor"}}]}"#;
        add_symbol(&catalog, "Star.symbolset", symbol, &["a.svg"]);
        add(&catalog, "Star.imageset", image, &["a.png"]);
        add(&catalog, "Star.colorset", color, &[]);
        let namespace = r#"{"properties":{"provides-namespace":true}}"#;
        add(&catalog, "Group", namespace, &[]);
        add_symbol(&catalog, "Group/Star.symbolset", symbol, &["a.svg"]);
        add_symbol(&catalog, "Other/Star.symbolset", symbol, &["a.svg"]);
        let compiled = compile_one(&catalog, Options::default());
        let names = ["Group/Star", "Star"].map(str::to_string);
        assert_eq!(summary(&compiled), (names.to_vec(), 4 + 4 + 2));
        assert_eq!(
            warnings(&compiled),
            ["Star.symbolset: another symbol set is called `Star`: this one is left out"]
        );
    }

    #[test]
    fn a_symbol_that_does_not_compile_is_named() {
        let catalog = catalog("symbols_left_out");
        let symbol = r#"{"symbols":[
            {"filename":"a.svg","idiom":"universal","locale":"de"},
            {"filename":"gone.svg","idiom":"universal"},
            {"idiom":"ipad"}]}"#;
        add_symbol(&catalog, "Language.symbolset", symbol, &["a.svg"]);
        add_symbol(&catalog, "Empty.symbolset", r#"{"symbols":[{}]}"#, &[]);
        add_symbol(&catalog, "Unlisted.symbolset", "{}", &["a.svg"]);
        let one = r#"{"symbols":[{"filename":"a.svg"}]}"#;
        let template = crate::test_fixtures::fixture("Symbols/fixed.svg");
        let template = fs::read_to_string(template).unwrap();
        add(&catalog, "Use.symbolset", one, &[]);
        let use_ = template.replacen("<path", "<use/><path", 1);
        fs::write(catalog.join("Use.symbolset/a.svg"), use_).unwrap();
        let compiled = compile_one(&catalog, Options::default());
        assert_eq!(compiled.car, None);
        assert_eq!(
            warnings(&compiled),
            [
                "Language.symbolset: gone.svg is missing",
                "Language.symbolset: `locale` is not supported: a.svg is left out",
                "Unlisted.symbolset: its Contents.json lists no file: left out",
                "Use.symbolset: a.svg is left out: the element `use` is not supported in a symbol",
            ]
        );

        // `actool` stops the build too.
        fs::write(catalog.join("Use.symbolset/a.svg"), "<svg/>").unwrap();
        let error = compile(&[catalog], Options::default()).unwrap_err();
        let why = "Use.symbolset: a.svg must have a glyph for Regular weight Medium size";
        assert!(error.ends_with(why), "{error}");
    }

    /// The type and the bytes of each file of a data set, by the device.
    fn data_files(compiled: &Compiled) -> Vec<(u16, String, String)> {
        let data = compiled.car.as_deref().expect("a catalogue");
        let car = Car::parse(data).unwrap();
        let tree = car.tree_of(data, "RENDITIONS").unwrap();
        let leaf = car.leaf(data, tree.child as usize).unwrap();
        let number = |bytes: &[u8]| u32::from_le_bytes(*bytes.first_chunk().unwrap()) as usize;
        let text = |bytes: &[u8]| String::from_utf8(bytes.to_vec()).unwrap();
        let files = leaf.indices.iter().filter_map(|&(value, key)| {
            let chunk = car.block_of(data, value as usize);
            if number(&chunk[36..]) != 1000 {
                return None;
            }
            // The type is in the second record of the table, after one of 16 bytes.
            let identifier = &chunk[184 + 16 + 16..][..number(&chunk[184 + 16 + 8..]) - 1];
            let file = &chunk[184 + number(&chunk[168..]) + 12..];
            let idiom = car.block_of(data, key as usize)[6];
            Some((idiom.into(), text(identifier), text(file)))
        });
        files.collect()
    }

    fn add_data(catalog: &Path, set: &str, contents: &str, files: &[(&str, &str)]) {
        add(catalog, set, contents, &[]);
        for (file, text) in files {
            fs::write(catalog.join(set).join(file), text).unwrap();
        }
    }

    #[test]
    fn a_data_set_compiles_by_device() {
        let catalog = catalog("data_sets");
        let levels = r#"{"data":[
            {"filename":"all.json","idiom":"universal","appearances":[{"value":"tinted"}]},
            {"filename":"pad.zzz","idiom":"ipad","scale":"2x",
             "universal-type-identifier":"com.example.levels"},
            {"filename":"all.json","idiom":"tv"},
            {"idiom":"iphone"}]}"#;
        let files = [("all.json", "[1]"), ("pad.zzz", "[2]")];
        add_data(&catalog, "Levels.dataset", levels, &files);
        let compiled = compile_one(&catalog, Options::default());
        assert_eq!(warnings(&compiled), Vec::<&str>::new());
        assert_eq!(summary(&compiled), (vec!["Levels".to_string()], 2));
        let expected = [(0, "public.json", "[1]"), (2, "com.example.levels", "[2]")];
        let expected = expected.map(|(idiom, kind, file)| (idiom, kind.into(), file.into()));
        assert_eq!(data_files(&compiled), expected);
    }

    #[test]
    fn what_is_left_out_of_a_data_set_is_named() {
        let catalog = catalog("data_left_out");
        let data = r#"{"data":[
            {"filename":"a.txt","idiom":"universal"},
            {"filename":"b.txt","idiom":"universal","locale":"de"},
            {"filename":"b.txt","idiom":"universal","memory":"4GB"},
            {"filename":"b.txt","idiom":"car"},
            {"filename":"gone.txt","idiom":"ipad"}]}"#;
        let files = [("a.txt", "a"), ("b.txt", "b")];
        add_data(&catalog, "Text.dataset", data, &files);
        add_data(&catalog, "Unlisted.dataset", "{}", &files);
        add_data(&catalog, "Empty.dataset", r#"{"data":[{}]}"#, &[]);
        let compiled = compile_one(&catalog, Options::default());
        assert_eq!(
            data_files(&compiled),
            [(0, "public.plain-text".to_string(), "a".to_string())]
        );
        assert_eq!(
            warnings(&compiled),
            [
                "Text.dataset: gone.txt is missing",
                "Text.dataset: b.txt is for the same case as another file: left out",
                "Text.dataset: `memory` is not supported: b.txt is left out",
                "Text.dataset: a data set has no files for the device of b.txt: left out",
                "Unlisted.dataset: its Contents.json lists no file: left out",
            ]
        );
    }

    #[test]
    fn a_data_set_can_have_the_name_of_another_set() {
        let catalog = catalog("data_names");
        let data = r#"{"data":[{"filename":"a.txt"}]}"#;
        let color = r#"{"colors":[{"color":{"reference":"systemRedColor"}}]}"#;
        let image = |scale| format!(r#"{{"images":[{{"filename":"a.png","scale":"{scale}"}}]}}"#);
        add_data(&catalog, "Star.dataset", data, &[("a.txt", "a")]);
        add(&catalog, "Star.colorset", color, &[]);
        add(&catalog, "Star.imageset", &image("2x"), &["a.png"]);
        let compiled = compile_one(&catalog, Options::default());
        assert_eq!(warnings(&compiled), Vec::<&str>::new());
        assert_eq!(summary(&compiled), (vec!["Star".to_string()], 3));

        // `actool` stops the build too: both would have the same key.
        fs::write(catalog.join("Star.imageset/Contents.json"), image("1x")).unwrap();
        let error = compile(&[catalog], Options::default()).unwrap_err();
        assert!(
            error.contains("an image set and a data set are called `Star`"),
            "{error}"
        );
    }

    #[test]
    fn a_data_set_and_an_image_of_a_sprite_atlas_cannot_have_one_key() {
        let catalog = catalog("data_name_in_atlas");
        let image = |scale| format!(r#"{{"images":[{{"filename":"a.png","scale":"{scale}"}}]}}"#);
        let data = r#"{"data":[{"filename":"a.txt"}]}"#;
        add_data(&catalog, "Star.dataset", data, &[("a.txt", "a")]);
        add(&catalog, "S.spriteatlas", "{}", &[]);
        let set = "S.spriteatlas/Star.imageset";
        add(&catalog, set, &image("2x"), &["a.png"]);
        let (names, _) = parts(&compile_one(&catalog, Options::default()));
        assert_eq!(names, ["S", "Star"]);

        add(&catalog, set, &image("1x"), &["a.png"]);
        let error = compile(&[catalog], Options::default()).unwrap_err();
        assert!(error.contains("are called `Star`"), "{error}");
    }

    /// The names, and what each rendition is.
    fn parts(compiled: &Compiled) -> (Vec<String>, Vec<(u16, u16)>) {
        let data = compiled.car.as_deref().expect("a catalogue");
        let car = Car::parse(data).unwrap();
        let tree = car.tree_of(data, "RENDITIONS").unwrap();
        let leaf = car.leaf(data, tree.child as usize).unwrap();
        let keys = leaf.indices.iter().map(|(_, key)| {
            let key = car.block_of(data, *key as usize);
            let last = |back: usize| {
                let at = key.len() - back * 2;
                u16::from_le_bytes([key[at], key[at + 1]])
            };
            (last(2), last(1))
        });
        let mut keys: Vec<(u16, u16)> = keys.collect();
        keys.sort_unstable();
        (summary(compiled).0, keys)
    }

    const IMAGE: (u16, u16) = (85, 181);
    const ATLAS: (u16, u16) = (9, 181);
    const ATLAS_NAMES: (u16, u16) = (9, 127);

    #[test]
    fn a_sprite_atlas_has_its_images_and_their_names() {
        let catalog = catalog("sprite_atlas");
        let one = r#"{"images":[{"filename":"a.png","idiom":"universal"}]}"#;
        let named = r#"{"properties":{"provides-namespace":true}}"#;
        add(&catalog, "Sprites.spriteatlas", "{}", &[]);
        let two = r#"{"images":[{"filename":"a.png","idiom":"iphone","scale":"2x"},
                               {"filename":"a.png","idiom":"ipad","scale":"2x"}]}"#;
        add(
            &catalog,
            "Sprites.spriteatlas/Ball.imageset",
            one,
            &["a.png"],
        );
        add(
            &catalog,
            "Sprites.spriteatlas/Flag.imageset",
            two,
            &["a.png"],
        );
        add(&catalog, "World.spriteatlas", named, &[]);
        add(&catalog, "World.spriteatlas/Ball.imageset", one, &["a.png"]);
        let compiled = compile_one(&catalog, Options::default());
        assert!(compiled.warnings.is_empty(), "{:?}", compiled.warnings);
        let (names, parts) = parts(&compiled);
        assert_eq!(names, ["Ball", "Flag", "Sprites", "World", "World/Ball"]);
        // A picture for each device, and one for any of them.
        let expected = [&[ATLAS_NAMES; 2][..], &[ATLAS; 4], &[IMAGE; 4]].concat();
        assert_eq!(parts, expected);
        let car = compiled.car.unwrap();
        let has = |list: &[u8]| car.windows(list.len()).any(|bytes| bytes == list);
        assert!(has(b"\x02\0\0\0\0\0\0\0\x04\0\0\0Ball\x04\0\0\0Flag"));
        assert!(has(b"\x01\0\0\0\0\0\0\0\x0a\0\0\0World/Ball"));
    }

    #[test]
    fn what_is_not_in_a_sprite_atlas_is_named() {
        let catalog = catalog("sprite_atlas_left_out");
        let one = r#"{"images":[{"filename":"a.png","idiom":"universal"}]}"#;
        let template = r#"{"images":[{"filename":"a.png","idiom":"universal"}],
                           "properties":{"template-rendering-intent":"template"}}"#;
        let photo = r#"{"images":[{"filename":"a.jpg","idiom":"universal"}]}"#;
        add(&catalog, "A.spriteatlas", "{}", &[]);
        add(&catalog, "A.spriteatlas/Folder", "{}", &[]);
        add(
            &catalog,
            "A.spriteatlas/Ball.imageset",
            template,
            &["a.png"],
        );
        add(&catalog, "A.spriteatlas/Photo.imageset", photo, &[]);
        add(&catalog, "A.spriteatlas/Turned.imageset", photo, &[]);
        let picture = fs::read(crate::test_fixtures::fixture("AssetsSample/photo.jpg")).unwrap();
        let file = |set: &str| catalog.join("A.spriteatlas").join(set).join("a.jpg");
        fs::write(file("Photo.imageset"), &picture).unwrap();
        let turn = b"\xff\xe1\0\x22Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        let turned = [&picture[..2], turn, &picture[2..]].concat();
        fs::write(file("Turned.imageset"), turned).unwrap();
        add(&catalog, "B/A.spriteatlas", "{}", &[]);
        add(&catalog, "B/A.spriteatlas/Flag.imageset", one, &["a.png"]);
        let compiled = compile_one(&catalog, Options::default());
        assert_eq!(
            warnings(&compiled),
            [
                "A.spriteatlas/Ball.imageset: template rendering is not supported in a sprite atlas",
                "A.spriteatlas/Folder: a sprite atlas has only image sets, also in Xcode: left out",
                "A.spriteatlas/Turned.imageset: a.jpg is an image by itself, not a part of the \
                 atlas: only a PNG and a JPEG that is upright and has sRGB colours can be one",
                "B/A.spriteatlas: another sprite atlas is called `A`: the images of this one are \
                 not in an atlas",
            ]
        );
        let (names, parts) = parts(&compiled);
        assert_eq!(names, ["A", "Ball", "Flag", "Photo", "Turned"]);
        assert_eq!(parts, [ATLAS_NAMES, ATLAS, IMAGE, IMAGE, IMAGE, IMAGE]);
        // The list of names also has the image that is by itself, as with `actool`.
        let car = compiled.car.unwrap();
        let list = b"\x03\0\0\0\0\0\0\0\x04\0\0\0Ball\x05\0\0\0Photo\x06\0\0\0Turned";
        assert!(car.windows(list.len()).any(|bytes| bytes == list));
    }

    #[test]
    fn a_photo_in_a_sprite_atlas_keeps_its_pixels() {
        let catalog = catalog("sprite_atlas_photo");
        let photo = r#"{"images":[{"filename":"a.jpg","idiom":"universal"}]}"#;
        add(&catalog, "A.spriteatlas", "{}", &[]);
        add(&catalog, "A.spriteatlas/Cut.imageset", photo, &[]);
        let picture = fs::read(crate::test_fixtures::fixture("AssetsSample/photo.jpg")).unwrap();
        let whole = vector::jpeg(&picture).unwrap();
        let size = jpeg::inspect(&picture).unwrap();
        assert_eq!((whole.width, whole.height), (size.width, size.height));

        let read = |file: &str| {
            fs::read(crate::test_fixtures::fixture(format!(
                "AssetsSample/{file}"
            )))
            .unwrap()
        };
        for (file, pixel) in [
            ("gray.jpg", [100, 100, 100, 255]),
            ("stored-as-rgb.jpg", [60, 30, 200, 255]),
        ] {
            assert_eq!(vector::jpeg(&read(file)).unwrap().pixels, [pixel; 64]);
        }
        // Each scan of a progressive file has a part of the whole picture.
        let progressive = read("progressive.jpg");
        vector::jpeg(&progressive).unwrap();
        for cut in 0..progressive.len() {
            vector::jpeg(&progressive[..cut]).unwrap_err();
        }

        let half = &picture[..picture.len() / 2];
        fs::write(catalog.join("A.spriteatlas/Cut.imageset/a.jpg"), half).unwrap();
        let compiled = compile_one(&catalog, Options::default());
        let [first, ..] = &*warnings(&compiled) else {
            panic!("a photo that is cut short has a warning");
        };
        assert!(first.contains("invalid JPEG"), "{first}");
        assert!(compiled.car.is_none());
    }

    #[test]
    fn the_names_in_a_sprite_atlas_have_the_form_and_the_order_of_actool() {
        let catalog = catalog("sprite_atlas_order");
        let one = r#"{"images":[{"filename":"a.png","idiom":"universal"}]}"#;
        add(&catalog, "S.spriteatlas", "{}", &[]);
        for name in ["zeta", "\u{e9}", "c2", "c10", "a", "B"] {
            let set = format!("S.spriteatlas/{name}.imageset");
            add(&catalog, &set, one, &["a.png"]);
        }
        let car = compile_one(&catalog, Options::default()).car.unwrap();
        let list = b"\x06\0\0\0\0\0\0\0\x01\0\0\0a\x01\0\0\0B\x03\0\0\0c10\x02\0\0\0c2\x03\0\0\0e\xcc\x81\x04\0\0\0zeta";
        assert!(car.windows(list.len()).any(|bytes| bytes == list));
    }

    #[test]
    fn a_sprite_atlas_can_have_the_name_of_an_image() {
        let catalog = catalog("sprite_atlas_name");
        let one = r#"{"images":[{"filename":"a.png","idiom":"universal"}]}"#;
        for (atlas, sprite) in [("Ball", "Ball"), ("Flag", "Star")] {
            add(&catalog, &format!("{atlas}.spriteatlas"), "{}", &[]);
            let set = format!("{atlas}.spriteatlas/{sprite}.imageset");
            add(&catalog, &set, one, &["a.png"]);
        }
        add(&catalog, "Flag.imageset", one, &["a.png"]);
        // The name of this one is the one of an image in another atlas.
        add(&catalog, "Star.spriteatlas", "{}", &[]);
        add(&catalog, "Star.spriteatlas/Moon.imageset", one, &["a.png"]);
        // As with `actool`, there is no list of the names then.
        let (names, parts) = parts(&compile_one(&catalog, Options::default()));
        assert_eq!(names, ["Ball", "Flag", "Moon", "Star"]);
        assert_eq!(parts, [&[ATLAS; 3][..], &[IMAGE; 4]].concat());
    }

    #[test]
    fn what_is_left_out_is_named() {
        let catalog = catalog("left_out");
        let none = r#"{"colors":[{"idiom":"universal"}]}"#;
        add(&catalog, "AccentColor.colorset", none, &[]);
        let red = r#"{"colors":[
             {"idiom":"universal","color":{"color-space":"lab"}},
             {"idiom":"universal","locale":"de","color":{"reference":"systemRedColor"}},
             {"idiom":"ipad","subtype":"mac-catalyst","color":{"reference":"systemRedColor"}},
             {"idiom":"universal","platform":"watchos","color":{}}]}"#;
        add(&catalog, "Red.colorset", red, &[]);
        let twice = r#"{"colors":[{"color":{"reference":"systemRedColor"}},
                                  {"color":{"reference":"systemBlueColor"}}]}"#;
        add(&catalog, "Twice.colorset", twice, &[]);
        add(&catalog, "Again/Twice.colorset", twice, &[]);
        add(&catalog, "Star.textureset", "{", &[]);
        let tagged = r#"{"properties":{"on-demand-resource-tags":["level"]}}"#;
        add(&catalog, "Tagged", tagged, &[]);
        let untagged = r#"{"properties":{"on-demand-resource-tags":[]}}"#;
        add(&catalog, "Untagged", untagged, &[]);
        add(
            &catalog,
            "Wide.imageset",
            r#"{"images":[
                 {"filename":"w.png","idiom":"universal","scale":"2x","width-class":"regular"},
                 {"filename":"a.png","idiom":"universal","scale":"2x","resizing":{}},
                 {"filename":"b.png","idiom":"universal","scale":"2x"},
                 {"filename":"w.png","idiom":"ipad","scale":"2x","subtype":"mac-catalyst"},
                 {"filename":"../Wide.imageset/a.png","idiom":"universal","scale":"3x"},
                 {"filename":"gone.png","idiom":"universal","scale":"3x"}]}"#,
            &["a.png", "b.png", "w.png"],
        );
        let compiled = compile_one(&catalog, Options::default());
        let names = ["Twice", "Wide"].map(str::to_string);
        assert_eq!(summary(&compiled), (names.to_vec(), 2));
        assert_eq!(
            warnings(&compiled),
            [
                "Star.textureset: a `.textureset` is not supported: left out",
                "Tagged: on-demand resources are not supported: it is in the app itself, without \
                 its tags",
                "Twice.colorset: another colour set is called `Twice`: this one is left out",
                "Wide.imageset: ../Wide.imageset/a.png is missing",
                "Wide.imageset: gone.png is missing",
                "Wide.imageset: w.png is for Mac Catalyst: left out",
                "Wide.imageset: b.png is for the same case as another image: left out",
                "Wide.imageset: `width-class` is not supported: w.png is not used for it",
                "Wide.imageset: `resizing` is not supported: the image has none",
                "Red.colorset: a colour is left out: the colour space `lab` is not supported",
                "Red.colorset: `locale` is not supported: its colour is left out",
                "Red.colorset: `subtype` is not supported: its colour is left out",
                "Red.colorset: a colour is left out: it has no colour space",
                "Again/Twice.colorset: two colours are for the same case: one is left out",
            ]
        );
    }

    #[test]
    fn what_an_extension_for_messages_does_not_get_is_named() {
        let catalog = catalog("messages");
        // The pictures are squares, which only the third entry has to be. It is for another icon.
        let icon = r#"{"images":[
             {"filename":"a.png","idiom":"iphone","size":"60x45","scale":"2x"},
             {"filename":"b.png","idiom":"iphone","size":"67x50","scale":"2x"},
             {"filename":"c.png","idiom":"iphone","size":"29x29","scale":"2x"},
             {"filename":"icon.png","idiom":"universal","platform":"ios","size":"27x20","scale":"2x"},
             {"filename":"icon.png","idiom":"universal","platform":"ios","size":"27x20","scale":"2x"}]}"#;
        add(
            &catalog,
            "Icon.stickersiconset",
            icon,
            &["a.png", "b.png", "c.png"],
        );
        let example = "HelloStickers/Stickers/Stickers.xcassets/iMessage App Icon.stickersiconset";
        let example = crate::test_fixtures::fixture(example).join("icon-27x20@2x.png");
        fs::copy(example, catalog.join("Icon.stickersiconset/icon.png")).unwrap();
        add(&catalog, "Old.stickersiconset", "{}", &[]);
        add(&catalog, "Pear.stickerpack", "{}", &[]);
        add(&catalog, "Fig.stickerpack", "{}", &[]);
        let options = Options {
            app_icon: Some("Icon"),
            messages: stickers::Options {
                has_icon: true,
                pack_prefix: Some("com.example."),
                strings: &[],
            },
            ..ICON
        };
        let compiled = compile_one(&catalog, options);
        assert_eq!(loose(&compiled), ["Icon27x20@2x.png"]);
        assert_eq!(compiled.sticker_pack.as_deref(), Some("Fig.stickerpack"));
        let first = catalog.join("Fig.stickerpack");
        let second_pack = format!(
            "Pear.stickerpack: an extension has one sticker pack, and {} is first: left out",
            first.display()
        );
        let all = warnings(&compiled);
        let (last, icons) = all.split_last().unwrap();
        assert!(second_pack.ends_with(last), "{last}");
        assert_eq!(
            icons,
            [
                "Old.stickersiconset: this is not the icon of the target: left out",
                "Icon.stickersiconset: a.png is 120x120 but should be 120x90: left out",
                "Icon.stickersiconset: the icon of an extension has no place for b.png: left out",
                "Icon.stickersiconset: icon.png is for the same case as another image: left out",
            ]
        );

        // An app has none of them.
        let compiled = compile_one(&catalog, Options::default());
        assert!(compiled.loose.is_empty() && compiled.sticker_pack.is_none());
        assert_eq!(compiled.warnings.len(), 4);

        let missing = Options {
            app_icon: Some("Other"),
            ..options
        };
        let error = compile(std::slice::from_ref(&catalog), missing).unwrap_err();
        assert_eq!(error, "no icon set is called `Other`");
    }

    /// Two colours, for each combination of what a colour can depend on.
    #[test]
    fn a_colour_set_compiles_by_appearance_gamut_and_device() {
        let catalog = catalog("colors");
        let color = r#""color":{"color-space":"srgb","components":{"red":"0x33","alpha":"1.0"}}"#;
        let case = |fields: &str| format!("{{{fields}{color}}}");
        let look = |values: &[&str]| {
            let values = values
                .iter()
                .map(|value| format!(r#"{{"value":"{value}"}}"#));
            let values: Vec<String> = values.collect();
            case(&format!(r#""appearances":[{}],"#, values.join(",")))
        };
        let cases = [
            case(""),
            look(&["dark"]),
            look(&["high"]),
            look(&["dark", "high"]),
            look(&["light"]),
            look(&["high", "light"]),
            case(r#""display-gamut":"sRGB","idiom":"ipad","#),
            case(r#""display-gamut":"display-P3","idiom":"universal","#),
            // Of another platform, which is left out without a word.
            case(r#""idiom":"watch","#),
        ];
        let contents = format!(r#"{{"colors":[{}]}}"#, cases.join(","));
        add(&catalog, "Tint.colorset", &contents, &[]);
        let image = r#"{"images":[{"filename":"a.png","idiom":"universal"}]}"#;
        add(&catalog, "Tint.imageset", image, &["a.png"]);

        let options = Options {
            accent_color: Some("Tint"),
            ..Options::default()
        };
        let compiled = compile_one(&catalog, options);
        assert_eq!(compiled.warnings, Vec::<String>::new());
        assert_eq!(compiled.accent_color.as_deref(), Some("Tint"));
        // The image and eight colours, under one name.
        assert_eq!(summary(&compiled), (vec!["Tint".to_string()], 9));

        let data = compiled.car.as_deref().unwrap();
        let car = Car::parse(data).unwrap();
        let looks = car.tree_of(data, "APPEARANCEKEYS").unwrap();
        assert_eq!(looks.paths, 6);
        // Appearance, language, scale, device, screen, gamut, asset, element, part.
        for key in [
            [0, 0, 1, 0, 0, 0, 1, 85, 181],
            [0, 0, 1, 0, 0, 0, 1, 85, 217],
            [3, 0, 1, 0, 0, 0, 1, 85, 217],
            [5, 0, 1, 0, 0, 0, 1, 85, 217],
            [0, 0, 1, 2, 0, 0, 1, 85, 217],
            [0, 0, 1, 0, 0, 1, 1, 85, 217],
        ] {
            let key: Vec<u8> = key.into_iter().flat_map(u16::to_le_bytes).collect();
            assert!(data.windows(18).any(|bytes| bytes == key), "{key:?}");
        }
    }

    #[test]
    fn a_widget_has_a_background_colour() {
        let catalog = catalog("widget_color");
        let red = r#"{"colors":[{"idiom":"universal","color":{"color-space":"srgb",
            "components":{"red":"1","green":"0","blue":"0","alpha":"1"}}}]}"#;
        add(&catalog, "Back.colorset", red, &[]);
        let options = Options {
            accent_color: Some("Tint"),
            widget_background_color: Some("Back"),
            ..Options::default()
        };
        let compiled = compile_one(&catalog, options);
        assert_eq!(compiled.widget_background_color.as_deref(), Some("Back"));
        assert_eq!(compiled.accent_color, None);
        let missing = "Accent color ‘Tint’ is not present in any asset catalogs.";
        assert_eq!(compiled.warnings, [missing]);
        // Without a catalogue, Xcode does not call `actool`.
        assert_eq!(compile(&[], options).unwrap(), Compiled::default());
    }

    #[test]
    fn a_colour_set_without_a_colour_gives_no_catalogue() {
        let catalog = catalog("no_color");
        let none = r#"{"colors":[{"idiom":"universal"}]}"#;
        add(&catalog, "AccentColor.colorset", none, &[]);
        let options = Options {
            accent_color: Some("AccentColor"),
            ..Options::default()
        };
        assert_eq!(compile_one(&catalog, options), Compiled::default());
    }

    #[test]
    fn a_colour_that_only_a_mac_compiles_has_its_name_in_the_app() {
        let catalog = catalog("mac_color");
        let color = r#"{"colors":[{"idiom":"universal","color":{"color-space":"from-2030",
            "components":{}}}]}"#;
        add(&catalog, "AccentColor.colorset", color, &[]);
        let options = Options {
            accent_color: Some("AccentColor"),
            ..Options::default()
        };
        let compiled = compile_one(&catalog, options);
        assert_eq!(compiled.accent_color, None);
        assert_eq!(compiled.warnings.len(), 1);
        let own = [catalog.clone()];
        let options = Options {
            in_car: &own,
            ..options
        };
        let expected = Compiled {
            accent_color: Some("AccentColor".to_string()),
            ..Compiled::default()
        };
        assert_eq!(compile_one(&catalog, options), expected);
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
              "appearances":[{"appearance":"luminosity","value":"light"}]}]}"#;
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
                files: vec!["Beta60x60".to_string()],
                pad_files: vec!["Beta76x76".to_string()],
                ..AppIcon::default()
            })
        );
        assert_eq!(compiled.loose, BTreeMap::new());
        assert_eq!(
            drawn(&compiled),
            HOME_SCREEN_FILES.map(|it| (format!("Beta{}", it.0), it.1))
        );
        assert_eq!(
            warnings(&compiled),
            [
                "AppIcon.appiconset: this is not the app's icon: left out",
                "Beta.appiconset: a `light` icon is not supported: i.png is left out",
            ]
        );
    }

    #[test]
    fn an_icon_can_have_a_dark_and_a_tinted_picture() {
        let image = |file: &str, size: &str, looks: &str| {
            let looks = looks.split_whitespace().map(|value| {
                let kind = if value == "high" {
                    "contrast"
                } else {
                    "luminosity"
                };
                format!(r#"{{"appearance":"{kind}","value":"{value}"}}"#)
            });
            let looks = looks.collect::<Vec<_>>().join(",");
            format!(
                r#"{{"filename":"{file}","idiom":"universal","platform":"ios","scale":"2x","size":"{size}",
                     "appearances":[{looks}]}}"#
            )
        };
        let images = [
            image("a.png", "60x60", ""),
            image("b.png", "60x60", "dark high"),
            image("c.png", "60x60", "tinted"),
            image("d.png", "40x40", "dark"),
            image("e.png", "60x60", "dark"),
            image("f.png", "60x60", "high"),
        ];
        let contents = format!(r#"{{"images":[{}]}}"#, images.join(","));
        let files = ["a.png", "b.png", "c.png", "d.png", "e.png", "f.png"];
        let catalog = catalog("icon_appearances");
        add(&catalog, "AppIcon.appiconset", &contents, &files);
        let compiled = compile_one(&catalog, ICON);
        assert_eq!(
            warnings(&compiled),
            [
                "AppIcon.appiconset: e.png is for the same case as another image: left out",
                "AppIcon.appiconset: f.png is for the same case as another image: left out",
            ]
        );
        // Measured with `actool`: there is no file for the home screen without a large picture.
        assert_eq!(loose(&compiled), [""; 0]);

        let data = compiled.car.as_deref().unwrap();
        let car = Car::parse(data).unwrap();
        let tree = car.tree_of(data, "RENDITIONS").unwrap();
        let leaf = car.leaf(data, tree.child as usize).unwrap();
        let mut keys = Vec::new();
        for (_, key) in &leaf.indices {
            let key = car.block_of(data, *key as usize);
            let number = |at: usize| u16::from_le_bytes([key[at * 2], key[at * 2 + 1]]);
            // The attributes 7, 15, 9 and 2: the appearance, the device, the size and the part.
            keys.push([number(0), number(3), number(5), number(8)]);
        }
        keys.sort_unstable();
        // The numbers of `actool` for the same set.
        let expected = [
            [0, 1, 0, 218],
            [0, 1, 2, 220],
            [0, 2, 0, 218],
            [0, 2, 2, 220],
            [1, 1, 1, 220],
            [1, 1, 2, 220],
            [1, 2, 1, 220],
            [1, 2, 2, 220],
            [10, 1, 2, 220],
            [10, 2, 2, 220],
        ];
        assert_eq!(keys, expected);
        let has = |name: &[u8]| data.windows(name.len()).any(|bytes| bytes == name);
        assert!(has(b"ISAppearanceTintable") && has(b"UIAppearanceDark"));
    }

    #[test]
    fn a_large_icon_gives_a_file_for_the_home_screen() {
        let catalog = catalog("large_icon");
        let contents = r#"{"images":[
            {"filename":"a.png","idiom":"universal","platform":"ios","size":"1024x1024"},
            {"filename":"b.png","idiom":"universal","platform":"ios","scale":"2x","size":"60x60"},
            {"filename":"c.png","idiom":"universal","platform":"ios","scale":"2x","size":"60x60",
             "appearances":[{"appearance":"luminosity","value":"dark"}]}]}"#;
        add(
            &catalog,
            "AppIcon.appiconset",
            contents,
            &["a.png", "b.png", "c.png"],
        );
        let compiled = compile_one(&catalog, ICON);
        // Measured with `actool`: the one of 60 points is only in the catalogue.
        assert_eq!(loose(&compiled), [""; 0]);
        assert_eq!(
            drawn(&compiled),
            HOME_SCREEN_FILES.map(|it| (format!("AppIcon{}", it.0), it.1))
        );
        let icon = compiled.icon.as_ref().unwrap();
        assert_eq!(
            (&*icon.files, &*icon.pad_files),
            (
                &["AppIcon60x60".to_string()][..],
                &["AppIcon76x76".to_string()][..]
            )
        );
        // With the setting for all files, it is one of them, and not the dark one.
        let all = Options {
            icon_files: IconFiles::All,
            ..ICON
        };
        let compiled = compile_one(&catalog, all);
        assert_eq!(loose(&compiled), ["AppIcon60x60@2x.png"]);
        assert!(compiled.loose["AppIcon60x60@2x.png"].ends_with("b.png"));
        let icon = compiled.icon.as_ref().unwrap();
        assert_eq!(icon.files_for_all, ["AppIcon60x60"]);
        assert_eq!(
            drawn(&compiled),
            [("AppIcon76x76@2x~ipad.png".to_string(), 152)]
        );

        // Measured with `actool`: these large ones give no file.
        for large in [
            r#""idiom":"universal","platform":"ios","scale":"1x""#,
            r#""idiom":"ios-marketing","scale":"1x""#,
            r#""idiom":"universal","platform":"ios",
               "appearances":[{"appearance":"luminosity","value":"dark"}]"#,
        ] {
            let contents = format!(
                r#"{{"images":[
                    {{"filename":"a.png","size":"1024x1024",{large}}},
                    {{"filename":"b.png","idiom":"universal","platform":"ios","scale":"2x","size":"60x60"}}]}}"#
            );
            add(
                &catalog,
                "AppIcon.appiconset",
                &contents,
                &["a.png", "b.png"],
            );
            let compiled = compile_one(&catalog, ICON);
            assert_eq!(loose(&compiled), [""; 0], "{large}");
            assert_eq!(drawn(&compiled), [], "{large}");
            assert_eq!(warnings(&compiled), [""; 0], "{large}");
        }
    }

    /// Measured with `actool`. The image in its catalogue changes from run to run.
    #[test]
    fn an_icon_for_one_device_gives_the_file_for_the_home_screen() {
        let catalog = catalog("icon_for_all_and_one");
        for (all, phone) in [("a.png", "z.png"), ("z.png", "a.png")] {
            let all_entry = format!(
                r#"{{"filename":"{all}","idiom":"universal","platform":"ios","scale":"2x",
                     "size":"60x60"}}"#
            );
            let phone_entry =
                format!(r#"{{"filename":"{phone}","idiom":"iphone","scale":"2x","size":"60x60"}}"#);
            let large = r#"{"filename":"l.png","idiom":"universal","platform":"ios",
                            "size":"1024x1024"}"#;
            for images in [[&*all_entry, &phone_entry], [&phone_entry, &all_entry]] {
                let contents = format!(r#"{{"images":[{},{large}]}}"#, images.join(","));
                let files = [all, phone, "l.png"];
                add(&catalog, "AppIcon.appiconset", &contents, &files);
                let compiled = compile_one(&catalog, ICON);
                let file = &compiled.loose["AppIcon60x60@2x.png"];
                assert!(file.ends_with(phone), "{}", file.display());
                let car = compiled.car.unwrap();
                let has = |name: &str| car.windows(5).any(|bytes| bytes == name.as_bytes());
                assert_eq!((has(all), has(phone)), (true, false), "{contents}");
            }
        }
    }

    /// Measured with `actool`.
    #[test]
    fn the_platform_of_an_icon_fits_its_device() {
        let catalog = catalog("icon_platform");
        let large = r#"{"filename":"l.png","idiom":"universal","platform":"ios",
                        "size":"1024x1024"}"#;
        for (idiom, platform, is_used) in [
            ("universal", "", false),
            ("universal", r#","platform":"ios""#, true),
            ("iphone", "", true),
            ("iphone", r#","platform":"ios""#, false),
        ] {
            let image = format!(
                r#"{{"filename":"a.png","idiom":"{idiom}","scale":"2x","size":"60x60"{platform}}}"#
            );
            let left_out = "AppIcon.appiconset: an icon for `universal` needs the platform `ios`, \
                            and one for a device has no platform, also in Xcode: a.png is left out";
            for images in [image.clone(), format!("{image},{large}")] {
                let contents = format!(r#"{{"images":[{images}]}}"#);
                add(
                    &catalog,
                    "AppIcon.appiconset",
                    &contents,
                    &["a.png", "l.png"],
                );
                let compiled = compile_one(&catalog, ICON);
                let is_named = warnings(&compiled).contains(&left_out);
                assert_eq!(is_named, !is_used, "{contents}");
                let has = |name: &[u8]| {
                    let car = compiled.car.as_deref().unwrap_or_default();
                    car.windows(name.len()).any(|bytes| bytes == name)
                };
                assert_eq!(has(b"a.png"), is_used, "{contents}");
                assert_eq!(has(b"l.png"), images.contains("l.png"), "{contents}");
            }
        }
    }

    #[test]
    fn the_name_of_an_icon_is_compared_in_its_decomposed_form() {
        let catalog = catalog("icon_accent");
        for (first, second) in [("\u{e9}.png", "f.png"), ("ez.png", "\u{e9}.png")] {
            let image = |file: &str| {
                format!(
                    r#"{{"filename":"{file}","idiom":"universal","platform":"ios","size":"1024x1024"}}"#
                )
            };
            let images = [image(second), image(first)].join(",");
            let contents = format!(r#"{{"images":[{images}]}}"#);
            add(&catalog, "AppIcon.appiconset", &contents, &[first, second]);
            let warning = format!(
                "AppIcon.appiconset: {second} is for the same case as another image: left out"
            );
            assert_eq!(warnings(&compile_one(&catalog, ICON))[0], warning);
        }
    }

    /// Measured with `actool`, apart from the image in the catalogue when only one has a scale.
    #[test]
    fn one_of_two_icons_for_the_same_case_is_used() {
        let catalog = catalog("icon_order");
        let high = r#","appearances":[{"appearance":"contrast","value":"high"}]"#;
        let once = r#","scale":"1x""#;
        for (m, a, used, has_files) in [
            ("", "", "a.png", true),
            ("", high, "a.png", true),
            (high, "", "a.png", true),
            (high, high, "a.png", true),
            (once, once, "a.png", false),
            (once, "", "a.png", true),
            ("", once, "m.png", true),
            (high, once, "m.png", true),
        ] {
            let image = |file: &str, more: &str| {
                format!(
                    r#"{{"filename":"{file}","idiom":"universal","platform":"ios",
                         "size":"1024x1024"{more}}}"#
                )
            };
            let small = r#"{"filename":"s.png","idiom":"universal","platform":"ios",
                            "size":"60x60","scale":"2x"}"#;
            let images = [image("m.png", m), image("a.png", a), small.to_string()];
            let contents = format!(r#"{{"images":[{}]}}"#, images.join(","));
            let files = ["m.png", "a.png", "s.png"];
            add(&catalog, "AppIcon.appiconset", &contents, &files);
            let compiled = compile_one(&catalog, ICON);
            let left_out = if used == "a.png" { "m.png" } else { "a.png" };
            let warning = format!(
                "AppIcon.appiconset: {left_out} is for the same case as another image: left out"
            );
            assert_eq!(warnings(&compiled), [warning], "{m} {a}");
            assert_eq!(!drawn(&compiled).is_empty(), has_files, "{m} {a}");
        }
    }

    /// Measured with `actool`, which leaves it out for an iPhone, an iPad and the App Store.
    #[test]
    fn a_dark_icon_is_not_for_one_device() {
        let catalog = catalog("dark_icon_for_one_device");
        let contents = r#"{"images":[
            {"filename":"a.png","idiom":"iphone","scale":"2x","size":"60x60"},
            {"filename":"b.png","idiom":"iphone","scale":"2x","size":"60x60",
             "appearances":[{"appearance":"luminosity","value":"dark"}]}]}"#;
        add(
            &catalog,
            "AppIcon.appiconset",
            contents,
            &["a.png", "b.png"],
        );
        let compiled = compile_one(&catalog, ICON);
        assert_eq!(
            warnings(&compiled),
            [
                "AppIcon.appiconset: a dark or a tinted icon is only for `universal`, also in Xcode: \
              b.png is left out"
            ]
        );
        // The light one and the list of sizes.
        assert_eq!(summary(&compiled), (vec!["AppIcon".to_string()], 2));
    }

    /// Measured with `actool`.
    #[test]
    fn an_icon_has_the_last_luminosity_it_names() {
        let look = |values: &[(&str, &str)]| {
            let values = values
                .iter()
                .map(|(kind, value)| format!(r#"{{"appearance":"{kind}","value":"{value}"}}"#));
            let values = values.collect::<Vec<_>>().join(",");
            let json = json::parse(&format!(r#"{{"appearances":[{values}]}}"#)).unwrap();
            icon_appearance(&json).map_err(str::to_string)
        };
        let [dark, tinted, light, blue] =
            ["dark", "tinted", "light", "blue"].map(|value| ("luminosity", value));
        let high = ("contrast", "high");
        for (values, expected) in [
            (&[][..], Ok(Appearance::Any)),
            (&[dark], Ok(Appearance::Dark)),
            (&[high, dark], Ok(Appearance::Dark)),
            (&[tinted, high], Ok(Appearance::Tinted)),
            (&[dark, tinted], Ok(Appearance::Tinted)),
            (&[tinted, dark], Ok(Appearance::Dark)),
            (&[light, dark], Ok(Appearance::Dark)),
            (&[dark, light], Err("light")),
            (&[dark, blue], Err("blue")),
            (&[blue, dark], Err("blue")),
            (&[high], Ok(Appearance::Any)),
            (&[("contrast", "dark")], Ok(Appearance::Any)),
        ] {
            assert_eq!(look(values), expected.map_err(str::to_string), "{values:?}");
        }
    }

    #[test]
    fn a_loose_icon_has_one_appearance() {
        let catalog = catalog("loose_icon_appearances");
        let contents = r#"{"images":[
            {"filename":"a.png","idiom":"universal","platform":"ios","scale":"2x","size":"60x60"},
            {"filename":"b.png","idiom":"universal","platform":"ios","scale":"2x","size":"60x60",
             "appearances":[{"appearance":"luminosity","value":"dark"}]}]}"#;
        add(&catalog, "AppIcon.appiconset", contents, &["a.png"]);
        fs::write(catalog.join("AppIcon.appiconset/b.png"), "no picture").unwrap();
        let compiled = compile_one(&catalog, ICON);
        assert!(compiled.warnings[0].ends_with("shipped as loose files"));
        assert!(
            compiled.warnings[1]
                .ends_with("a loose file is not for one appearance: b.png is left out")
        );
        let file = compiled.loose.get("AppIcon60x60@2x.png").unwrap();
        assert!(file.ends_with("a.png"), "{}", file.display());
        assert_eq!(compiled.loose.len(), 1);
    }

    /// Measured with `actool`: the icon is not in the catalogue, and there is no message.
    #[test]
    fn an_icon_of_icon_composer_becomes_one_picture() {
        let catalog = catalog("composed");
        let icon = crate::test_fixtures::fixture("IconComposer/AppIcon.icon");
        // An icon set of the same name is not used.
        let set = r#"{"images":[{"filename":"i.png","idiom":"universal","platform":"ios","size":"1024x1024"}]}"#;
        add(&catalog, "AppIcon.appiconset", set, &["i.png"]);
        let both = [catalog, icon.clone()];
        let compiled = compile(&both, ICON).unwrap();
        // One for an iPhone and one for an iPad, each with a list of its sizes.
        assert_eq!(summary(&compiled), (vec!["AppIcon".to_string()], 4));
        assert_eq!(compiled.loose, BTreeMap::new());
        // `actool` makes the files of this icon too.
        assert_eq!(
            drawn(&compiled),
            HOME_SCREEN_FILES.map(|it| (format!("AppIcon{}", it.0), it.1))
        );
        assert_eq!(compiled.icon.unwrap().name.as_deref(), Some("AppIcon"));
        assert!(compiled.warnings[0].ends_with("this is not the app's icon: left out"));
        assert!(compiled.warnings[1].contains("the icon is a flat picture"));
        assert_eq!(compiled.warnings.len(), 2);

        // Without a name for the icon there is none.
        let compiled = compile(&[icon], Options::default()).unwrap();
        assert_eq!(compiled, Compiled::default());
    }

    #[test]
    fn an_alternate_icon_that_is_not_there_is_named() {
        let catalog = catalog("alternate_icons");
        let one =
            r#"{"images":[{"filename":"i.png","idiom":"iphone","scale":"2x","size":"60x60"}]}"#;
        for name in ["AppIcon", "Night", "Spare"] {
            add(&catalog, &format!("{name}.appiconset"), one, &["i.png"]);
        }
        add(
            &catalog,
            "Empty.appiconset",
            r#"{"images":[{"filename":"i.png","idiom":"mac"}]}"#,
            &[],
        );
        let options = Options {
            alternate_icons: &["Night", "Nope", "Empty"],
            ..ICON
        };
        let compiled = compile(&[catalog], options).unwrap();
        let alternates: Vec<&String> = compiled.alternate_icons.keys().collect();
        assert_eq!(alternates, ["Night"]);
        assert_eq!(
            compiled.warnings[0],
            "no app icon is called `Nope`: the app cannot change to it"
        );
        let others = compiled.warnings.iter().skip(1);
        let others = others.map(|it| it.split_once("Assets.xcassets/").unwrap().1);
        assert_eq!(
            others.collect::<Vec<_>>(),
            [
                "Spare.appiconset: this is not the app's icon: left out",
                "Empty.appiconset: it has no image that can be used: left out",
            ]
        );
    }

    #[test]
    fn an_icon_that_is_not_named_is_left_out() {
        let catalog = catalog("icon_not_named");
        let one = r#"{"images":[
             {"filename":"i.png","idiom":"iphone","scale":"2x","size":"60x60"}]}"#;
        add(&catalog, "AppIcon.appiconset", one, &["i.png"]);
        for app_icon in [None, Some("")] {
            let options = Options {
                app_icon,
                ..Options::default()
            };
            assert_eq!(compile_one(&catalog, options), Compiled::default());
        }
    }

    #[test]
    fn an_icon_for_another_platform_is_left_out() {
        let catalog = catalog("icon_platforms");
        let image = |platform: &str| {
            format!(
                r#"{{"filename":"i.png","idiom":"universal","platform":"{platform}","size":"1024x1024"}}"#
            )
        };
        let (ios, watch) = (image("ios"), image("watchos"));
        let contents = format!(r#"{{"images":[{watch},{ios}]}}"#);
        add(&catalog, "AppIcon.appiconset", &contents, &["i.png"]);
        let compiled = compile_one(&catalog, ICON);
        assert_eq!(summary(&compiled), (vec!["AppIcon".to_string()], 4));
        assert_eq!(warnings(&compiled), [""; 0]);

        let contents = format!(r#"{{"images":[{watch}]}}"#);
        add(&catalog, "AppIcon.appiconset", &contents, &["i.png"]);
        let compiled = compile_one(&catalog, ICON);
        assert_eq!(compiled.car, None);
        assert_eq!(
            warnings(&compiled),
            ["AppIcon.appiconset: it has no image that can be used: the app has no icon"]
        );
        // The set of a new project.
        let empty = r#"{"images":[{"idiom":"universal","platform":"ios","size":"1024x1024"}]}"#;
        add(&catalog, "AppIcon.appiconset", empty, &[]);
        assert_eq!(compile_one(&catalog, ICON), Compiled::default());
    }

    #[test]
    fn an_icon_for_a_direction_is_left_out() {
        let catalog = catalog("icon_direction");
        let contents = r#"{"images":[{"filename":"i.png","idiom":"universal","platform":"ios",
            "size":"1024x1024","language-direction":"left-to-right"}]}"#;
        add(&catalog, "AppIcon.appiconset", contents, &["i.png"]);
        let compiled = compile_one(&catalog, ICON);
        assert_eq!(compiled.car, None);
        let warning = "a `language-direction` icon is not supported: i.png is left out";
        assert!(warnings(&compiled)[0].contains(warning));
    }

    #[test]
    fn a_size_that_is_no_number_names_no_file() {
        let catalog = catalog("icon_wrong_size");
        let wrong = r#"{"images":[
             {"filename":"i.png","idiom":"iphone","scale":"2x","size":"bad/../../victim"}]}"#;
        add(&catalog, "AppIcon.appiconset", wrong, &["i.png"]);
        let compiled = compile_one(&catalog, ICON);
        assert!(compiled.loose.is_empty(), "{:?}", compiled.loose);
        assert!(!warnings(&compiled).is_empty());
    }

    /// Measured with `actool`: an icon with no other picture is an error.
    #[test]
    fn an_icon_picture_of_a_wrong_size_is_left_out() {
        let catalog = catalog("icon_wrong_pixels");
        let set = |more: &str| {
            let contents = format!(
                r#"{{"images":[
                    {{"filename":"a.png","idiom":"universal","platform":"ios","size":"1024x1024"}}
                    {more}]}}"#
            );
            add(
                &catalog,
                "AppIcon.appiconset",
                &contents,
                &["a.png", "b.png"],
            );
            let small = Bitmap {
                width: 1024,
                height: 768,
                pixels: vec![[0, 0, 0, 255]; 1024 * 768],
            };
            let file = catalog.join("AppIcon.appiconset/a.png");
            fs::write(file, vector::png(&small).unwrap()).unwrap();
            compile(std::slice::from_ref(&catalog), ICON)
        };
        let error = set("").unwrap_err();
        assert!(error.ends_with("no image of the app icon has the right size"));

        let phone = r#",{"filename":"b.png","idiom":"iphone","scale":"2x","size":"60x60"}"#;
        let compiled = set(phone).unwrap();
        assert_eq!(
            warnings(&compiled),
            ["AppIcon.appiconset: a.png is 1024x768 but should be 1024x1024: left out"]
        );
        assert_eq!(loose(&compiled), ["AppIcon60x60@2x.png"]);
        assert_eq!(drawn(&compiled), []);
    }

    /// Measured with `actool`: no image fits half a pixel, and one for a device needs a scale.
    #[test]
    fn an_icon_picture_without_a_possible_size_is_left_out() {
        let catalog = catalog("icon_no_size");
        let one = |image: &str| {
            let contents = format!(r#"{{"images":[{{"filename":"a.png",{image}}}]}}"#);
            add(&catalog, "AppIcon.appiconset", &contents, &["a.png"]);
            compile(std::slice::from_ref(&catalog), ICON)
        };
        let half = r#""idiom":"universal","platform":"ios","scale":"1x","size":"83.5x83.5""#;
        assert!(one(half).unwrap_err().ends_with("has the right size"));
        let compiled = one(r#""idiom":"iphone","size":"60x60""#).unwrap();
        assert_eq!((&compiled.car, &compiled.icon), (&None, &None));
        assert!(warnings(&compiled)[0].contains("needs a scale"));
    }

    #[test]
    fn an_icon_lists_its_sizes_for_each_device() {
        let catalog = catalog("icon_sizes");
        let sizes = r#"{"images":[
             {"filename":"a.png","idiom":"iphone","scale":"2x","size":"60x60"},
             {"filename":"b.png","idiom":"iphone","scale":"3x","size":"60x60"},
             {"filename":"c.png","idiom":"iphone","scale":"2x","size":"20x20"},
             {"filename":"d.png","idiom":"ipad","scale":"2x","size":"83.5x83.5"}]}"#;
        let files = ["a.png", "b.png", "c.png", "d.png"];
        add(&catalog, "AppIcon.appiconset", sizes, &files);
        let compiled = compile_one(&catalog, ICON);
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
             {"filename":"b.png","idiom":"iphone","scale":"2x","size":"60x60"},
             {"filename":"c.png","idiom":"iphone","scale":"3x","size":"60x60"},
             {"filename":"d.png","idiom":"ipad","scale":"2x","size":"76x76"}]}"#;
        let files = ["b.png", "c.png", "d.png"];
        add(&catalog, "AppIcon.appiconset", icon, &files);
        let color = r#"{"colors":[{"color":{"reference":"systemRedColor"}}]}"#;
        add(&catalog, "AccentColor.colorset", color, &[]);
        let elsewhere = [PathBuf::from("/Other.xcassets")];
        let options = Options {
            accent_color: Some("AccentColor"),
            in_car: &elsewhere,
            ..ICON
        };
        let compiled = compile_one(&catalog, options);
        assert_eq!(compiled.car, None);
        assert_eq!(compiled.warnings.len(), 3);
        assert_eq!(compiled.accent_color, None);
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
                ..AppIcon::default()
            })
        );

        // The one that is in the `Assets.car` gives what `actool` writes next to that.
        let own = [catalog.clone()];
        let options = Options {
            in_car: &own,
            ..options
        };
        let compiled = compile_one(&catalog, options);
        let with_car = compile_one(
            &catalog,
            Options {
                in_car: &[],
                ..options
            },
        );
        assert!(with_car.car.is_some());
        assert_eq!(
            compiled,
            Compiled {
                car: None,
                ..with_car
            }
        );
        assert_eq!(compiled.accent_color.as_deref(), Some("AccentColor"));
        assert_eq!(
            loose(&compiled),
            ["AppIcon60x60@2x.png", "AppIcon76x76@2x~ipad.png"]
        );
    }
}
