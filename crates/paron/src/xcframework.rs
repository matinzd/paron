//! `.xcframework`: one bundle holding a framework for several platforms.
//!
//! An SDK shipping for device and simulator cannot put both in one `.framework`,
//! so it ships an `.xcframework` whose `Info.plist` lists the slices it holds —
//! which platform, which variant, which architectures, and the directory each
//! lives in. A build picks the one it can use, and that is what this does.
//!
//! The slices are ordinary frameworks: `<name>.xcframework/ios-arm64/<name>.framework`.

use std::path::{Path, PathBuf};

use crate::formats::plist::Plist;

/// The slice a build can use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slice {
    /// The `.framework` inside the bundle.
    pub framework: PathBuf,
    /// Its name, for `-framework` on the link line.
    pub name: String,
}

/// Read an `.xcframework` and pick the slice for `platform` (e.g. `ios`) and
/// `arch` (e.g. `arm64`), preferring a device slice over a simulator one when
/// both would do.
pub fn select(bundle: &Path, platform: &str, arch: &str, simulator: bool) -> Result<Slice, String> {
    let name = bundle
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or_else(|| format!("{} has no name", bundle.display()))?
        .to_string();
    let plist_path = bundle.join("Info.plist");
    let bytes = std::fs::read(&plist_path).map_err(|e| format!("{}: {e}", plist_path.display()))?;
    let plist = match String::from_utf8(bytes.clone()) {
        Ok(text) if crate::formats::xmlplist::is_xml(&text) => {
            crate::formats::xmlplist::parse(&text).map_err(|e| format!("{plist_path:?}: {e:?}"))?
        }
        _ => crate::formats::bplist::parse(&bytes).map_err(|e| format!("{plist_path:?}: {e:?}"))?,
    };
    let Plist::Dict(dict) = plist else {
        return Err(format!("{plist_path:?} is not a dictionary"));
    };
    let Some(Plist::Array(libraries)) = dict.get("AvailableLibraries") else {
        return Err(format!("{plist_path:?} lists no slices"));
    };

    let mut best: Option<&crate::formats::plist::PlistDict> = None;
    let mut best_score = 0;
    for library in libraries {
        let Plist::Dict(library) = library else {
            continue;
        };
        let supported = library
            .get("SupportedPlatform")
            .and_then(|value| value.as_str_value())
            .unwrap_or("");
        if supported != platform {
            continue;
        }
        let is_simulator = library
            .get("SupportedPlatformVariant")
            .and_then(|value| value.as_str_value())
            == Some("simulator");
        if is_simulator != simulator {
            continue;
        }
        let architectures: Vec<&str> = match library.get("SupportedArchitectures") {
            Some(Plist::Array(values)) => values
                .iter()
                .filter_map(|value| value.as_str_value())
                .collect(),
            _ => Vec::new(),
        };
        if !architectures.is_empty() && !architectures.contains(&arch) {
            continue;
        }
        // A slice naming the architecture beats one listing several.
        let score = if architectures == vec![arch] { 2 } else { 1 };
        if score > best_score {
            best = Some(library);
            best_score = score;
        }
    }

    let Some(library) = best else {
        return Err(format!(
            "{} has no {platform} slice for {arch}{}",
            bundle.display(),
            if simulator { " (simulator)" } else { "" }
        ));
    };
    let identifier = library
        .get("LibraryIdentifier")
        .and_then(|value| value.as_str_value())
        .ok_or_else(|| format!("{}: a slice has no LibraryIdentifier", bundle.display()))?;
    let library = library.get("LibraryPath").and_then(Plist::as_str_value);
    let library = library.map_or_else(|| format!("{name}.framework"), str::to_string);
    let Some(name) = library.strip_suffix(".framework").map(str::to_string) else {
        return Err(format!(
            "{} holds {library}, and only a framework can be linked yet",
            bundle.display()
        ));
    };
    let framework = bundle.join(identifier).join(&library);
    if !framework.is_dir() {
        return Err(format!("{} is missing", framework.display()));
    }
    Ok(Slice { framework, name })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build an `.xcframework` the way Xcode lays one out.
    fn make_bundle(dir: &Path, slices: &[(&str, &str, &str, Vec<&str>)]) -> PathBuf {
        let bundle = dir.join("Kit.xcframework");
        let mut libraries = String::new();
        for (identifier, platform, variant, architectures) in slices {
            let framework = bundle.join(identifier).join("Kit.framework");
            std::fs::create_dir_all(&framework).unwrap();
            std::fs::write(framework.join("Kit"), b"\xcf\xfa\xed\xfe").unwrap();
            let variant_element = if variant.is_empty() {
                String::new()
            } else {
                format!("<key>SupportedPlatformVariant</key><string>{variant}</string>")
            };
            let architectures = architectures
                .iter()
                .map(|arch| format!("<string>{arch}</string>"))
                .collect::<String>();
            let entry = format!(
                "<dict><key>LibraryIdentifier</key><string>{identifier}</string>\
                 <key>SupportedPlatform</key><string>{platform}</string>{variant_element}\
                 <key>SupportedArchitectures</key><array>{architectures}</array></dict>"
            );
            libraries.push_str(&entry);
        }
        std::fs::write(
            bundle.join("Info.plist"),
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\
                 <key>AvailableLibraries</key><array>{libraries}</array></dict></plist>"
            ),
        )
        .unwrap();
        bundle
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("paron_xcframework_{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_bundle_with_a_library_is_refused_by_name() {
        let dir = std::env::temp_dir().join("paron_xcframework_library");
        let _ = std::fs::remove_dir_all(&dir);
        let bundle = make_bundle(&dir, &[("ios-arm64", "ios", "", vec!["arm64"])]);
        let plist = bundle.join("Info.plist");
        let text = std::fs::read_to_string(&plist).unwrap().replace(
            "<key>SupportedPlatform</key>",
            "<key>LibraryPath</key><string>libKit.a</string><key>SupportedPlatform</key>",
        );
        std::fs::write(&plist, text).unwrap();
        let error = select(&bundle, "ios", "arm64", false).expect_err("holds a library");
        assert!(error.contains("libKit.a"), "{error}");
    }

    #[test]
    fn the_device_slice_is_chosen_for_a_device_build() {
        let dir = temp_dir("device");
        let bundle = make_bundle(
            &dir,
            &[
                ("ios-arm64", "ios", "", vec!["arm64"]),
                (
                    "ios-arm64_x86_64-simulator",
                    "ios",
                    "simulator",
                    vec!["arm64", "x86_64"],
                ),
            ],
        );
        let slice = select(&bundle, "ios", "arm64", false).expect("a device slice");
        assert_eq!(slice.name, "Kit");
        assert!(slice.framework.ends_with("ios-arm64/Kit.framework"));
        assert!(slice.framework.is_dir());
    }

    #[test]
    fn the_simulator_slice_is_chosen_for_a_simulator_build() {
        let dir = temp_dir("simulator");
        let bundle = make_bundle(
            &dir,
            &[
                ("ios-arm64", "ios", "", vec!["arm64"]),
                (
                    "ios-arm64_x86_64-simulator",
                    "ios",
                    "simulator",
                    vec!["arm64", "x86_64"],
                ),
            ],
        );
        let slice = select(&bundle, "ios", "x86_64", true).expect("a simulator slice");
        assert!(
            slice
                .framework
                .ends_with("ios-arm64_x86_64-simulator/Kit.framework")
        );
    }

    #[test]
    fn a_bundle_without_the_platform_is_an_error_that_says_so() {
        let dir = temp_dir("missing");
        let bundle = make_bundle(&dir, &[("macos-arm64", "macos", "", vec!["arm64"])]);
        let error = select(&bundle, "ios", "arm64", false).expect_err("no ios slice");
        assert!(
            error.contains("no ios slice for arm64"),
            "unhelpful: {error}"
        );
    }

    #[test]
    fn a_slice_naming_the_architecture_beats_one_listing_several() {
        let dir = temp_dir("preference");
        let bundle = make_bundle(
            &dir,
            &[
                ("ios-arm64_x86_64", "ios", "", vec!["arm64", "x86_64"]),
                ("ios-arm64", "ios", "", vec!["arm64"]),
            ],
        );
        let slice = select(&bundle, "ios", "arm64", false).expect("a slice");
        assert!(slice.framework.ends_with("ios-arm64/Kit.framework"));
    }
}
