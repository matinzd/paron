//! Frameworks and headers that code names in other upper and lower case letters: `<openssl/ssl.h>` is
//! in `OpenSSL.framework`, and `<endian.h>` is `Endian.h` in the SDK.
//!
//! A Mac finds them in any case. On Linux, clang gets a list of them that it reads without the case.
//! The frameworks of the targets themselves need none of this: Swift Build tells clang about their
//! headers, and that list has no case.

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
///
/// The `headers` of the SDK are in `folder`, which is only in this list. In their own folder, they
/// would give the modules of the SDK other names, and a cache from an earlier build has the old ones.
pub(super) fn list<'a>(
    frameworks: impl IntoIterator<Item = &'a str>,
    targets: impl IntoIterator<Item = &'a ResolvedSettings>,
    products: &Path,
    headers: &[PathBuf],
    folder: &Path,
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
    let headers = headers.iter().map(|it| {
        let name = folder.join(it.file_name().unwrap_or_default());
        json!({"type": "file", "name": name, "external-contents": it})
    });
    let frameworks = folders.iter().flat_map(|folder| {
        names.iter().map(move |name| {
            let folder = folder.join(format!("{name}.framework"));
            json!({"type": "directory-remap", "name": folder, "external-contents": folder})
        })
    });
    let roots: Value = frameworks.chain(headers).collect();
    json!({"version": 0, "case-sensitive": "false", "roots": roots})
}

/// The options with which clang reads the list in `file`. It looks into `folder` last.
pub(super) fn options(file: &Path, folder: &Path) -> [String; 4] {
    let [file, folder] = [file, folder].map(|it| it.display().to_string());
    ["-ivfsoverlay".into(), file, "-idirafter".into(), folder]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::swift::programs_and_libraries;
    use std::process::Command;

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
        let list = list(
            files,
            [&settings],
            Path::new("/dd/Products"),
            &[],
            Path::new("/h"),
        );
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
        let list = list(files, [], Path::new("/dd/Products"), &[], Path::new("/h"));
        assert_eq!(list["roots"], json!([]));
    }

    /// With the clang of the Swift toolchain. A Mac finds the files without the list too.
    #[test]
    fn clang_finds_the_files_and_keeps_the_modules_of_the_sdk() {
        let folder = std::env::temp_dir().join(format!("paron_letters_{}", std::process::id()));
        let (sdk, link) = (folder.join("sdk"), folder.join("link"));
        let motor = folder.join("Products/Motor.framework/Headers");
        std::fs::create_dir_all(sdk.join("usr/include/CommonCrypto")).unwrap();
        std::fs::create_dir_all(&motor).unwrap();
        // The SDK is behind a link in a build too.
        std::os::unix::fs::symlink(&sdk, &link).unwrap();
        let module = "module Darwin { header \"Endian.h\" header \"stdio.h\" }";
        for (file, text) in [
            (sdk.join("usr/include/module.modulemap"), module),
            (sdk.join("usr/include/Endian.h"), "typedef int order;"),
            (sdk.join("usr/include/stdio.h"), "typedef int file;"),
            (motor.join("Motor.h"), "typedef int motor;"),
            (folder.join("first.c"), "#include <stdio.h>\nfile a;"),
            (
                folder.join("second.c"),
                "#include <stdio.h>\n#include <endian.h>\n#include <motor/Motor.h>\n\
                 file a; order b; motor c;",
            ),
        ] {
            std::fs::write(file, text).unwrap();
        }
        let headers = headers_of(&link).unwrap();
        assert_eq!(headers, [link.join("usr/include/Endian.h")]);
        let (own, products) = (folder.join("own"), folder.join("Products"));
        let list = list(["/a/Motor.framework"], [], &products, &headers, &own);
        let file = folder.join("list.json");
        std::fs::write(&file, list.to_string()).unwrap();

        let (programs, _) = programs_and_libraries(&["swiftc".to_string()]).unwrap();
        let modules = folder.join("modules");
        for (code, options) in [
            ("first.c", vec![]),
            ("second.c", options(&file, &own).to_vec()),
        ] {
            let output = Command::new(programs.join("clang"))
                .args(["-target", "arm64-apple-ios15.0", "-fsyntax-only", "-Werror"])
                .arg("-isysroot")
                .arg(&link)
                .arg("-F")
                .arg(&products)
                .arg("-fmodules")
                .arg(format!("-fmodules-cache-path={}", modules.display()))
                .args(options)
                .arg(folder.join(code))
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
        }
        let names = files_in(&modules);
        let names = names.iter().filter(|it| it.ends_with(".pcm"));
        assert_eq!(names.count(), 1);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    fn files_in(folder: &Path) -> Vec<String> {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                files.extend(files_in(&path));
            } else {
                files.push(path.display().to_string());
            }
        }
        files
    }
}
