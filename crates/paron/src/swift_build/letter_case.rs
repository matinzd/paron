//! Frameworks that code names in other upper and lower case letters: `<openssl/ssl.h>` is in
//! `OpenSSL.framework`.
//!
//! A Mac finds the folder in any case. On Linux, clang gets a list of these folders that it reads
//! without the case. The frameworks of the targets themselves need none of this: Swift Build tells
//! clang about their headers, and that list has no case.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Value, json};

use crate::settings::ResolvedSettings;

/// Whether a file of a project is a framework outside the SDK, which code names in the right case
/// already. CocoaPods writes the whole path of a framework of the SDK.
pub(super) fn is_framework(path: &str) -> bool {
    path.ends_with(".xcframework")
        || path.ends_with(".framework")
            && !path.contains("/System/Library/")
            && !path.starts_with("System/Library/")
}

/// The list for clang, or nothing for a build without frameworks. Each of them can be in `products`,
/// where Swift Build puts the ones of a link phase and of packages, or in a search path of a
/// target, as the ones of CocoaPods. The list can also name folders that are not there.
pub(super) fn list<'a>(
    frameworks: impl IntoIterator<Item = &'a str>,
    targets: impl IntoIterator<Item = &'a ResolvedSettings>,
    products: &Path,
) -> Option<Value> {
    let names: BTreeSet<_> = frameworks
        .into_iter()
        .filter_map(|it| Path::new(it).file_stem()?.to_str())
        .collect();
    let mut folders = BTreeSet::from([products.to_path_buf()]);
    for settings in targets {
        let project = Path::new(settings.text("SRCROOT"));
        let paths = settings.list("FRAMEWORK_SEARCH_PATHS");
        folders.extend(paths.iter().map(|it| project.join(it)));
    }
    let roots = folders.iter().flat_map(|folder| {
        names.iter().map(move |name| {
            let folder = folder.join(format!("{name}.framework"));
            json!({"type": "directory-remap", "name": folder, "external-contents": folder})
        })
    });
    (!names.is_empty()).then(
        || json!({"version": 0, "case-sensitive": "false", "roots": roots.collect::<Value>()}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_framework_is_looked_for_in_the_products_and_in_the_search_paths() {
        let paths = "\"/dd/Pods/Open SSL\" Frameworks".to_string();
        let settings = ResolvedSettings {
            target: "App".to_string(),
            configuration: "Debug".to_string(),
            settings: [
                ("FRAMEWORK_SEARCH_PATHS".to_string(), paths),
                ("SRCROOT".to_string(), "/app".to_string()),
            ]
            .into(),
        };
        let files = ["Pods/OpenSSL.xcframework", "/a/Kit.framework"];
        let files = files.into_iter().filter(|it| is_framework(it));
        let list = list(files, [&settings], Path::new("/dd/Products")).unwrap();
        let folders = list["roots"].as_array().unwrap().iter();
        let folders: Vec<_> = folders.map(|it| it["name"].as_str().unwrap()).collect();
        let expected = [
            "/app/Frameworks/Kit.framework",
            "/app/Frameworks/OpenSSL.framework",
            "/dd/Pods/Open SSL/Kit.framework",
            "/dd/Pods/Open SSL/OpenSSL.framework",
            "/dd/Products/Kit.framework",
            "/dd/Products/OpenSSL.framework",
        ];
        assert_eq!(folders, expected);
    }

    #[test]
    fn a_build_without_frameworks_has_no_list() {
        let files = [
            "App.swift",
            "System/Library/Frameworks/UIKit.framework",
            "Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS26.0.sdk/System/Library/Frameworks/UIKit.framework",
        ];
        let files = files.into_iter().filter(|it| is_framework(it));
        assert_eq!(list(files, [], Path::new("/dd/Products")), None);
    }
}
