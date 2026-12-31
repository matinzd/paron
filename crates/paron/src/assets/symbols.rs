//! The names that code uses for the images and colours of catalogues, such as `Image(.photo)`.
//!
//! `actool` writes them as three files: Swift code, a header for Objective-C, and a list for
//! the editor of Xcode. They are compared with what the one of Xcode 27.2 writes.

mod names;
mod swift;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::assets::catalog::{Set, contents, is_unassigned, list, set_of, text};
use crate::formats::json::Json;
use crate::formats::plist::{Plist, PlistDict};
use crate::formats::swift_text;

/// What a target asks for.
#[derive(Debug, Clone, Copy)]
pub struct Options<'a> {
    /// The devices of the target: `iphone` and `ipad`.
    pub devices: &'a [&'a str],
    /// Whether `UIColor`, `Color` and the like get the names too, and not only the resources.
    pub extensions: bool,
    /// The frameworks that get them, or none for all.
    pub frameworks: &'a [&'a str],
    /// Whether the app runs on a system without `ColorResource` and `ImageResource`.
    pub is_for_old_systems: bool,
    /// Whether the code has a `#warning` for an asset without a name.
    pub warnings: bool,
    pub bundle_identifier: &'a str,
}

/// The contents of the three files.
#[derive(Debug, Clone, PartialEq)]
pub struct Symbols {
    pub swift: String,
    pub header: String,
    pub index: Plist,
}

/// Write the names of the assets in `catalogs`, all those of one target.
pub fn generate(catalogs: &[PathBuf], options: Options<'_>) -> Result<Symbols, String> {
    let mut assets = Vec::new();
    for catalog in catalogs {
        let mut found = Found {
            catalog,
            devices: options.devices,
            assets: &mut assets,
        };
        found.folder(catalog, &[])?;
    }
    // The first of two with the same name is the one that has it.
    let mut seen = BTreeSet::new();
    assets.retain(|asset| seen.insert((asset.kind.noun(), asset.path.clone())));
    Ok(Symbols {
        swift: swift::write(&assets, options),
        header: header(&assets, options),
        index: index(&assets),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Color,
    Image,
    /// Code uses it as an image.
    Symbol,
}

impl Kind {
    fn noun(self) -> &'static str {
        match self {
            Kind::Color => "color",
            Kind::Image | Kind::Symbol => "image",
        }
    }
}

struct Asset {
    kind: Kind,
    /// The namespaces it is in, and its own name.
    path: Vec<String>,
    catalog: PathBuf,
    /// The set, from its catalogue.
    folder: PathBuf,
    /// Whether an app on one of the devices can be without it.
    is_thinnable: bool,
}

impl Asset {
    fn name(&self) -> &str {
        self.path.last().map_or("", String::as_str)
    }
}

/// Reads a catalogue.
struct Found<'a> {
    catalog: &'a Path,
    devices: &'a [&'a str],
    assets: &'a mut Vec<Asset>,
}

impl Found<'_> {
    fn folder(&mut self, folder: &Path, namespace: &[String]) -> Result<(), String> {
        let read = |error| format!("{}: {error}", folder.display());
        let entries = fs::read_dir(folder).map_err(read)?;
        let entries = entries.map(|entry| Ok(entry?.path()));
        let mut entries: Vec<PathBuf> = entries.collect::<Result<_, _>>().map_err(read)?;
        entries.sort();
        for path in entries.into_iter().filter(|path| path.is_dir()) {
            let part = |part: Option<&std::ffi::OsStr>| {
                part.unwrap_or_default().to_string_lossy().into_owned()
            };
            let extension = part(path.extension());
            let (kind, name) = match set_of(&extension) {
                Some(Set::Color) => (Some(Kind::Color), part(path.file_stem())),
                Some(Set::Image) => (Some(Kind::Image), part(path.file_stem())),
                Some(Set::Symbol) => (Some(Kind::Symbol), part(path.file_stem())),
                Some(Set::SpriteAtlas) => (None, part(path.file_stem())),
                Some(
                    Set::AppIcon
                    | Set::LaunchImage
                    | Set::Sticker
                    | Set::StickerIcon
                    | Set::StickerPack
                    | Set::Unsupported,
                ) => continue,
                Some(Set::Data) | None => (None, part(path.file_name())),
            };
            let contents = contents(&path)?;
            let property = |name| contents.get("properties").and_then(|it| it.get(name));
            let mut names = namespace.to_vec();
            let Some(kind) = kind else {
                if property("provides-namespace") == Some(&Json::Bool(true)) {
                    names.push(name);
                }
                self.folder(&path, &names)?;
                continue;
            };
            let idioms = idioms(&path, kind, &contents);
            let is_for = |device: &&str| idioms.contains("universal") || idioms.contains(device);
            // The app on the screen of a car is the one of the iPhone.
            let is_in_car = idioms.contains("car") && self.devices.contains(&"iphone");
            if !is_in_car && !self.devices.iter().any(is_for) {
                continue;
            }
            let has_tags = property("on-demand-resource-tags")
                .is_some_and(|tags| *tags != Json::Array(Vec::new()));
            names.push(name);
            self.assets.push(Asset {
                kind,
                path: names,
                catalog: self.catalog.to_path_buf(),
                folder: path
                    .strip_prefix(self.catalog)
                    .unwrap_or(&path)
                    .to_path_buf(),
                is_thinnable: has_tags || !self.devices.iter().all(is_for),
            });
        }
        Ok(())
    }
}

/// What the set has something for, such as `universal` or `iphone`.
fn idioms<'a>(set: &Path, kind: Kind, contents: &'a Json) -> BTreeSet<&'a str> {
    let (key, has_value): (_, fn(&Path, &Json) -> bool) = match kind {
        Kind::Color => ("colors", |_, entry| entry.get("color").is_some()),
        Kind::Image => ("images", has_file),
        Kind::Symbol => ("symbols", has_file),
    };
    let entries = list(contents, key).filter(|entry| has_value(set, entry));
    entries
        .map(|entry| text(entry, "idiom").unwrap_or("universal"))
        .collect()
}

fn has_file(set: &Path, entry: &Json) -> bool {
    let file = text(entry, "filename").filter(|_| !is_unassigned(entry));
    file.is_some_and(|file| !file.contains('/') && set.join(file).is_file())
}

/// Why the name of an asset can't be used, as Xcode says it.
fn asset_problem(path: &str, kind: Kind, problem: &str) -> String {
    let noun = kind.noun();
    format!("The \"{path}\" {noun} asset name resolves to {problem}. Try renaming the asset.")
}

/// The constants for Objective-C.
fn header(assets: &[Asset], options: Options<'_>) -> String {
    let mut out = String::from(
        "#import <Foundation/Foundation.h>\n\n\
         #if __has_attribute(swift_private)\n\
         #define AC_SWIFT_PRIVATE __attribute__((swift_private))\n\
         #else\n\
         #define AC_SWIFT_PRIVATE\n\
         #endif\n\n",
    );
    if assets.iter().any(|asset| asset.kind == Kind::Color) {
        out += &format!(
            "/// The resource bundle ID.\n\
             static NSString * const ACBundleID AC_SWIFT_PRIVATE = @\"{}\";\n\n",
            swift_text::escape_c(options.bundle_identifier)
        );
    }
    let mut taken = BTreeSet::new();
    for asset in sorted(assets) {
        let name = constant(asset.kind, &asset.path.join("/"));
        let path = swift_text::escape_c(&asset.path.join("/"));
        let noun = asset.kind.noun();
        let warning = match name {
            None => asset_problem(&path, asset.kind, "an empty symbol"),
            Some(symbol) if !taken.insert(symbol.clone()) => {
                let why = format!("the symbol \"{symbol}\" which already exists");
                asset_problem(&path, asset.kind, &why)
            }
            Some(symbol) if symbol.ends_with("NameAll") => asset_problem(
                &path,
                asset.kind,
                &format!("a disallowed symbol \"{symbol}\""),
            ),
            Some(symbol) => {
                out += &format!(
                    "/// The \"{path}\" asset catalog {noun} resource.\n\
                     static NSString * const {symbol} AC_SWIFT_PRIVATE = @\"{path}\";\n\n"
                );
                continue;
            }
        };
        if options.warnings {
            out += &format!("#warning {warning}\n\n");
        }
    }
    out + "#undef AC_SWIFT_PRIVATE\n"
}

/// By their own names, without the namespaces. For two with the same one, `actool` has no
/// order.
fn sorted(assets: &[Asset]) -> Vec<&Asset> {
    let mut assets: Vec<&Asset> = assets.iter().collect();
    assets.sort_by_key(|asset| (asset.kind, asset.name(), &asset.path));
    assets
}

fn constant(kind: Kind, name: &str) -> Option<String> {
    let prefix = match kind {
        Kind::Color => "ACColorName",
        Kind::Image | Kind::Symbol => "ACImageName",
    };
    names::constant(name).map(|name| format!("{prefix}{name}"))
}

/// The list for the editor of Xcode.
fn index(assets: &[Asset]) -> Plist {
    let mut lists = BTreeMap::from([Kind::Color, Kind::Image, Kind::Symbol].map(|it| (it, vec![])));
    for asset in sorted(assets) {
        let Some(property) = names::property(asset.name()) else {
            continue;
        };
        let entries = [
            ("catalogPath", Some(asset.catalog.display().to_string())),
            ("objcSymbol", constant(asset.kind, asset.name())),
            (
                "relativePath",
                Some(format!("./{}", asset.folder.display())),
            ),
            ("swiftSymbol", Some(property)),
        ];
        let entries = entries
            .into_iter()
            .filter_map(|(key, value)| Some((key.to_string(), Plist::String(value?))));
        let entry = Plist::Dict(PlistDict::from_entries(entries.collect()));
        lists.entry(asset.kind).or_default().push(entry);
    }
    let lists = lists.into_iter().map(|(kind, list)| {
        let key = match kind {
            Kind::Color => "colors",
            Kind::Image => "images",
            Kind::Symbol => "symbols",
        };
        (key.to_string(), Plist::Array(list))
    });
    Plist::Dict(PlistDict::from_entries(lists.collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::xmlplist::to_xml;
    use crate::test_fixtures::fixture;

    /// Its lines in one order: the one of `actool` is different each time.
    fn sorted_lines(text: &str) -> Vec<&str> {
        let mut lines: Vec<_> = text.lines().collect();
        lines.sort_unstable();
        lines
    }

    fn entries(index: &str) -> Vec<String> {
        let entries = index.split("<dict>");
        let entries = entries.filter_map(|it| it.split("</dict>").next());
        let mut entries: Vec<_> = entries.map(|it| it.replace(['\t', ' '], "")).collect();
        entries.sort_unstable();
        entries
    }

    /// The catalogue has each kind of asset, and images for each device.
    #[test]
    fn a_catalogue_has_the_files_of_xcode() {
        let folder = fixture("ResourceNames");
        for (expected, devices, extensions, is_for_old_systems) in [
            ("ios17", &["iphone"][..], true, false),
            ("ios15-ipad", &["iphone", "ipad"], true, true),
            ("ios15-plain", &["iphone", "ipad"], false, true),
        ] {
            let options = Options {
                devices,
                extensions,
                frameworks: &[],
                is_for_old_systems,
                warnings: true,
                bundle_identifier: "com.example.App",
            };
            let made = generate(&[folder.join("Kinds.xcassets")], options).unwrap();
            let text = |name: &str| fs::read_to_string(folder.join(expected).join(name)).unwrap();

            assert_eq!(made.swift, text("Symbols.swift"), "{expected}");
            assert_eq!(
                sorted_lines(&made.header),
                sorted_lines(&text("Symbols.h")),
                "{expected}"
            );
            let index = to_xml(&made.index);
            let index = index.replace(&format!("{}/", folder.display()), "");
            assert_eq!(entries(&index), entries(&text("Index.plist")), "{expected}");
        }
    }
}
