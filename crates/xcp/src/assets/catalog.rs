//! The images of an asset catalogue, copied as loose files.
//!
//! Without `actool` there is no `Assets.car`, but `imageNamed:` also looks for a
//! file of the requested name in the bundle, so an image set can still reach the
//! app: `Sample.imageset/sample.png` ships as `Sample.png`, and a 2x or 3x entry
//! as `Sample@2x.png` / `Sample@3x.png`. The rest of a catalogue — colours,
//! symbols, app icons, rendering intents — needs the compiled form and is not
//! carried here.

use std::fs;
use std::io;
use std::path::Path;

/// What a catalogue put in the bundle.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CatalogExpansion {
    /// Images copied out of image sets.
    pub images: usize,
    /// Icon names an app can list in `CFBundleIconFiles`: the size-named base,
    /// for which the 2x and 3x files sit beside it.
    pub icons: Vec<String>,
}

/// Copy the images of `catalog` into `destination`, under the names an app asks for.
pub fn expand_asset_catalog(catalog: &Path, destination: &Path) -> io::Result<CatalogExpansion> {
    let mut expansion = CatalogExpansion::default();
    for entry in fs::read_dir(catalog)? {
        let entry = entry?;
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let Some(set) = name.strip_suffix(".imageset") else {
            if let Some(base) = expand_app_icon_set(&path, destination)? {
                expansion.icons.push(base);
            }
            continue;
        };
        let contents = match fs::read_to_string(path.join("Contents.json")) {
            Ok(text) => text,
            Err(_) => continue,
        };
        let Ok(json) = crate::formats::json::parse(&contents) else {
            continue;
        };
        let Some(crate::formats::json::Json::Array(images)) = json.get("images") else {
            continue;
        };
        for image in images {
            let Some(filename) = image.get("filename").and_then(|f| f.as_str()) else {
                continue;
            };
            let from = path.join(filename);
            if !from.is_file() {
                continue;
            }
            // The scale decides the suffix, not the file name: a catalogue may
            // call its 2x image anything.
            let suffix = match image.get("scale").and_then(|s| s.as_str()) {
                Some("2x") => "@2x",
                Some("3x") => "@3x",
                _ => "",
            };
            let extension = from.extension().and_then(|e| e.to_str()).unwrap_or("png");
            let to = destination.join(format!("{set}{suffix}.{extension}"));
            fs::copy(&from, &to)?;
            expansion.images += 1;
        }
    }
    Ok(expansion)
}

/// Copy an `*.appiconset`'s images out as `AppIcon<size>[@2x|@3x].png`.
///
/// A device without a compiled catalogue falls back to `CFBundleIcons`, which
/// names a file base such as `AppIcon60x60` and then looks for `@2x` and `@3x`
/// beside it. Returns that base name when the set held anything.
fn expand_app_icon_set(set: &Path, destination: &Path) -> io::Result<Option<String>> {
    let Ok(contents) = fs::read_to_string(set.join("Contents.json")) else {
        return Ok(None);
    };
    let Ok(json) = crate::formats::json::parse(&contents) else {
        return Ok(None);
    };
    let Some(crate::formats::json::Json::Array(images)) = json.get("images") else {
        return Ok(None);
    };
    let mut named: Option<String> = None;
    for image in images {
        let (Some(filename), Some(size)) = (
            image.get("filename").and_then(|f| f.as_str()),
            image.get("size").and_then(|s| s.as_str()),
        ) else {
            continue;
        };
        let from = set.join(filename);
        if !from.is_file() {
            continue;
        }
        let suffix = match image.get("scale").and_then(|s| s.as_str()) {
            Some("2x") => "@2x",
            Some("3x") => "@3x",
            _ => "",
        };
        let extension = from.extension().and_then(|e| e.to_str()).unwrap_or("png");
        let base = format!("AppIcon{size}");
        let to = destination.join(format!("{base}{suffix}.{extension}"));
        fs::copy(&from, &to)?;
        named.get_or_insert(base);
    }
    Ok(named)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("xcp_catalog_{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn an_asset_catalogue_ships_its_images_as_loose_files() {
        // Without a compiler the images still reach the app: `imageNamed:` falls
        // back to a file of the requested name in the bundle.
        let catalogue = crate::test_fixtures::fixture("AssetsSample/Sources/Assets.xcassets");
        let out = temp_dir("assets_loose");
        let expansion = expand_asset_catalog(&catalogue, &out).expect("expands");
        assert_eq!(expansion.images, 1, "one image in the sample catalogue");
        assert!(expansion.icons.is_empty(), "the sample has no app icon");

        let shipped = out.join("Sample.png");
        assert!(shipped.is_file(), "the set name names the file");
        let source = catalogue.join("Sample.imageset/sample.png");
        assert_eq!(
            fs::read(&shipped).unwrap(),
            fs::read(&source).unwrap(),
            "the image is copied unchanged"
        );
    }

    #[test]
    fn a_scale_names_the_file_the_way_ios_looks_it_up() {
        let dir = temp_dir("assets_scale");
        let catalogue = dir.join("Assets.xcassets");
        let set = catalogue.join("Icon.imageset");
        fs::create_dir_all(&set).unwrap();
        fs::write(
            set.join("Contents.json"),
            r#"{"images":[
                 {"filename":"one.png","idiom":"universal","scale":"1x"},
                 {"filename":"two.png","idiom":"universal","scale":"2x"},
                 {"filename":"three.png","idiom":"universal","scale":"3x"}],
                 "info":{"version":1}}"#,
        )
        .unwrap();
        for name in ["one.png", "two.png", "three.png"] {
            fs::write(set.join(name), name.as_bytes()).unwrap();
        }
        let out = dir.join("bundle");
        fs::create_dir_all(&out).unwrap();
        assert_eq!(expand_asset_catalog(&catalogue, &out).unwrap().images, 3);

        for expected in ["Icon.png", "Icon@2x.png", "Icon@3x.png"] {
            assert!(out.join(expected).is_file(), "missing {expected}");
        }
        assert_eq!(fs::read(out.join("Icon@2x.png")).unwrap(), b"two.png");
    }
}
