//! Frameworks and headers that code names in other upper and lower case letters: `<openssl/ssl.h>` is
//! in `OpenSSL.framework`, and `<endian.h>` is `Endian.h` in the SDK.
//!
//! A Mac finds them in any case. On Linux, clang gets a list of them that it reads without the case.
//! The frameworks of the targets themselves need none of this: Swift Build tells
//! clang about their headers, and that list has no case.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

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

/// The headers of an SDK whose names have a capital letter. The ones in its folders and frameworks
/// are not here, because no app needed them yet.
pub(super) fn headers_of(sdk: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut headers = Vec::new();
    for entry in std::fs::read_dir(sdk.join("usr/include"))? {
        let path = entry?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.ends_with(".h") && name.contains(|it: char| it.is_ascii_uppercase()) {
            headers.push(path);
        }
    }
    headers.sort();
    Ok(headers)
}

/// The list for clang. Each framework can be in `products`, where Swift Build puts the ones of a
/// link phase and of packages, or in a search path of a target, as the ones of CocoaPods. The list
/// can also name folders that are not there.
pub(super) fn list<'a>(
    frameworks: impl IntoIterator<Item = &'a str>,
    targets: impl IntoIterator<Item = &'a ResolvedSettings>,
    products: &Path,
    headers: &[PathBuf],
) -> Value {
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
    let headers = headers
        .iter()
        .map(|it| json!({"type": "file", "name": it, "external-contents": it}));
    let frameworks = folders.iter().flat_map(|folder| {
        names.iter().map(move |name| {
            let folder = folder.join(format!("{name}.framework"));
            json!({"type": "directory-remap", "name": folder, "external-contents": folder})
        })
    });
    let roots: Value = frameworks.chain(headers).collect();
    json!({"version": 0, "case-sensitive": "false", "roots": roots})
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
        let list = list(files, [&settings], Path::new("/dd/Products"), &[]);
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
    fn a_framework_of_the_sdk_is_not_in_the_list() {
        let files = [
            "App.swift",
            "System/Library/Frameworks/UIKit.framework",
            "Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS26.0.sdk/System/Library/Frameworks/UIKit.framework",
        ];
        let files = files.into_iter().filter(|it| is_framework(it));
        let list = list(files, [], Path::new("/dd/Products"), &[]);
        assert_eq!(list["roots"], json!([]));
    }

    #[test]
    fn a_header_of_the_sdk_with_a_capital_is_in_the_list() {
        let sdk = std::env::temp_dir().join(format!("paron_headers_{}", std::process::id()));
        let include = sdk.join("usr/include");
        std::fs::create_dir_all(include.join("CommonCrypto")).unwrap();
        for name in ["Endian.h", "stdio.h", "XPC.apinotes", "AssertMacros.h"] {
            std::fs::write(include.join(name), "").unwrap();
        }
        let headers = headers_of(&sdk).unwrap();
        let expected = ["AssertMacros.h", "Endian.h"].map(|name| include.join(name));
        assert_eq!(headers, expected);
        let list = list([], [], Path::new("/dd/Products"), &headers[1..]);
        let header = json!({
            "type": "file", "name": expected[1], "external-contents": expected[1],
        });
        assert_eq!(list["roots"], json!([header]));
        std::fs::remove_dir_all(&sdk).unwrap();
    }
}
