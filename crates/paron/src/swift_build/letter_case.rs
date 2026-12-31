//! Frameworks and headers that code names in other upper and lower case letters: `<openssl/ssl.h>` is
//! in `OpenSSL.framework`, and `<endian.h>` is `Endian.h` in the SDK.
//!
//! A Mac finds them in any case. On Linux, clang gets a list of them that it reads without the case.
//! Of the headers in the folders of a project, only the ones that its code names in another case are
//! in the list.
//! The frameworks of the targets themselves need none of this: Swift Build tells clang about their
//! headers, and that list has no case.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Component, Path, PathBuf};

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
    for entry in fs::read_dir(sdk.join("usr/include"))? {
        let path = entry?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.ends_with(".h") && name.contains(|it: char| it.is_ascii_uppercase()) {
            headers.push(path);
        }
    }
    headers.sort();
    Ok(headers)
}

/// The folders in which a target looks for headers, but not the ones that the build fills.
pub(super) fn header_folders(settings: &ResolvedSettings, build: &[&PathBuf]) -> Vec<PathBuf> {
    let project = Path::new(settings.text("SRCROOT"));
    let names = ["HEADER_SEARCH_PATHS", "USER_HEADER_SEARCH_PATHS"];
    let mut folders = Vec::new();
    for path in names.into_iter().flat_map(|it| settings.list(it)) {
        let (path, is_recursive) = match path.strip_suffix("/**") {
            Some(path) => (path, true),
            None => (path.as_str(), false),
        };
        let folder = project.join(path);
        if build.iter().any(|it| folder.starts_with(it)) {
            continue;
        }
        let mut open = vec![folder];
        while let Some(folder) = open.pop() {
            if is_recursive {
                let entries = fs::read_dir(&folder).into_iter().flatten().flatten();
                let inner = entries.filter(|it| it.file_type().is_ok_and(|it| it.is_dir()));
                open.extend(inner.map(|it| it.path()));
            }
            folders.push(folder);
        }
    }
    folders
}

/// The headers that these files of a project name in another case. They are next to the file, or in
/// one of the folders.
pub(super) fn headers_in_other_case(files: &[PathBuf], folders: &[PathBuf]) -> BTreeSet<PathBuf> {
    let mut contents = Contents::default();
    let mut in_folders = HashMap::<String, Vec<Header>>::new();
    let mut found = BTreeSet::new();
    for file in files {
        // Swift Build says when a file is missing.
        let code = fs::read(file).unwrap_or_default();
        for (is_quoted, name) in String::from_utf8_lossy(&code).lines().filter_map(include) {
            let mut headers = Vec::new();
            if let Some(folder) = file.parent().filter(|_| is_quoted) {
                headers.extend(contents.find(folder, name));
            }
            if !in_folders.contains_key(name) {
                let all = folders.iter().filter_map(|it| contents.find(it, name));
                in_folders.insert(name.to_string(), all.collect());
            }
            headers.extend(in_folders[name].iter().cloned());
            if !headers.iter().any(|it| it.is_exact) {
                found.extend(headers.into_iter().map(|it| it.path));
            }
        }
    }
    found
}

/// The name in a line such as `#import "View.h"`, and whether it is in quotes.
fn include(line: &str) -> Option<(bool, &str)> {
    let line = line.trim_start().strip_prefix('#')?.trim_start();
    let mut words = ["import", "include"].into_iter();
    let name = words.find_map(|it| line.strip_prefix(it))?.trim_start();
    match name.strip_prefix('"') {
        Some(name) => Some((true, name.split_once('"')?.0)),
        None => Some((false, name.strip_prefix('<')?.split_once('>')?.0)),
    }
}

#[derive(Debug, Clone)]
struct Header {
    path: PathBuf,
    /// Whether the code names it in the right case.
    is_exact: bool,
}

/// The names in the folders that were read, by their small letters.
#[derive(Debug, Default)]
struct Contents(HashMap<PathBuf, HashMap<String, Vec<String>>>);

impl Contents {
    /// Find a file below a folder in any case. One with the right case comes first.
    fn find(&mut self, folder: &Path, name: &str) -> Option<Header> {
        let mut path = folder.to_path_buf();
        let mut is_exact = true;
        for part in Path::new(name).components() {
            let Component::Normal(part) = part else {
                path.push(part);
                continue;
            };
            let part = part.to_str()?;
            let names = self.names(&path).get(&part.to_lowercase())?;
            let exact = names.iter().find(|it| *it == part);
            is_exact &= exact.is_some();
            path.push(exact.or(names.first())?);
        }
        path.is_file().then_some(Header { path, is_exact })
    }

    fn names(&mut self, folder: &Path) -> &HashMap<String, Vec<String>> {
        if !self.0.contains_key(folder) {
            let mut names = HashMap::<_, Vec<_>>::new();
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                if let Ok(name) = entry.file_name().into_string() {
                    names.entry(name.to_lowercase()).or_default().push(name);
                }
            }
            self.0.insert(folder.to_path_buf(), names);
        }
        &self.0[folder]
    }
}

/// The list for clang. Each framework can be in `products`, where Swift Build puts the ones of a
/// link phase and of packages, or in a search path of a target, as the ones of CocoaPods. The list
/// can also name folders that are not there.
///
/// The `named` headers are in their own folders. The `headers` of the SDK are in `folder`, which is only in this list. In their own folder, they
/// would give the modules of the SDK other names, and a cache from an earlier build has the old ones.
pub(super) fn list<'a>(
    frameworks: impl IntoIterator<Item = &'a str>,
    targets: impl IntoIterator<Item = &'a ResolvedSettings>,
    products: &Path,
    named: &BTreeSet<PathBuf>,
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
    let named = named
        .iter()
        .map(|it| json!({"type": "file", "name": it, "external-contents": it}));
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
    let roots: Value = frameworks.chain(named).chain(headers).collect();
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
            &BTreeSet::new(),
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
        let list = list(
            files,
            [],
            Path::new("/dd/Products"),
            &BTreeSet::new(),
            &[],
            Path::new("/h"),
        );
        assert_eq!(list["roots"], json!([]));
    }

    /// With the clang of the Swift toolchain. A Mac finds the files without the list too.
    #[test]
    fn clang_finds_the_files_and_keeps_the_modules_of_the_sdk() {
        let folder = std::env::temp_dir().join(format!("paron_letters_{}", std::process::id()));
        let (sdk, link) = (folder.join("sdk"), folder.join("link"));
        let motor = folder.join("Products/Motor.framework/Headers");
        fs::create_dir_all(sdk.join("usr/include/CommonCrypto")).unwrap();
        fs::create_dir_all(&motor).unwrap();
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
            fs::write(file, text).unwrap();
        }
        let headers = headers_of(&link).unwrap();
        assert_eq!(headers, [link.join("usr/include/Endian.h")]);
        let (own, products) = (folder.join("own"), folder.join("Products"));
        let list = list(
            ["/a/Motor.framework"],
            [],
            &products,
            &BTreeSet::new(),
            &headers,
            &own,
        );
        let file = folder.join("list.json");
        fs::write(&file, list.to_string()).unwrap();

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
        fs::remove_dir_all(&folder).unwrap();
    }

    /// With the clang of the Swift toolchain. A Mac finds the files without the list too.
    #[test]
    fn clang_finds_the_headers_of_a_project() {
        let folder = std::env::temp_dir().join(format!("paron_headers_{}", std::process::id()));
        let (app, public) = (folder.join("App"), folder.join("Pods/Headers/Public"));
        for (file, text) in [
            (app.join("NearView.h"), "typedef int near;"),
            (app.join("Right.h"), "typedef int right;"),
            (app.join("deep/er/Deep.h"), "typedef int deep;"),
            (folder.join("Build/Made.h"), ""),
            (folder.join("Pods/Kit/KitView.h"), "typedef int kit;"),
            (folder.join("Pods/Kit/KitButton.h"), "typedef int button;"),
            (public.join("Other/RIGHT.h"), "error"),
            (
                app.join("main.m"),
                "#import \"nearview.h\"\n  # include <kit/kitButton.h>\n#import \"Kitview.h\"\n\
                 #import \"Right.h\"\n#import \"deep.h\"\n#if 0\n#import \"made.h\"\n\
                 #import <nearview.h>\n#import <Lost.h>\n#endif\n\
                 near a; button b; kit c; right d; deep e;",
            ),
        ] {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        // CocoaPods makes links.
        std::os::unix::fs::symlink(folder.join("Pods/Kit"), public.join("Kit")).unwrap();
        let settings = |name: &str, paths: &str| ResolvedSettings {
            target: "App".to_string(),
            configuration: "Debug".to_string(),
            settings: [
                (name.to_string(), paths.to_string()),
                ("SRCROOT".to_string(), folder.display().to_string()),
            ]
            .into(),
        };
        let public_paths = "Pods/Headers/Public Pods/Headers/Public/Kit Pods/Headers/Public/Other";
        let build = folder.join("Build");
        let folders = [
            settings("HEADER_SEARCH_PATHS", &format!("Build Lost {public_paths}")),
            settings("USER_HEADER_SEARCH_PATHS", "App/deep/**"),
        ];
        let folders: Vec<_> = folders
            .iter()
            .flat_map(|it| header_folders(it, &[&build]))
            .collect();
        let named = headers_in_other_case(&[app.join("main.m"), app.join("Lost.m")], &folders);
        let expected = [
            app.join("NearView.h"),
            app.join("deep/er/Deep.h"),
            public.join("Kit/KitButton.h"),
            public.join("Kit/KitView.h"),
        ];
        assert_eq!(named, expected.into());

        let list = list([], [], &build, &named, &[], &folder);
        let file = folder.join("list.json");
        fs::write(&file, list.to_string()).unwrap();
        let (programs, _) = programs_and_libraries(&["swiftc".to_string()]).unwrap();
        let output = Command::new(programs.join("clang"))
            .args(["-target", "arm64-apple-ios15.0", "-fsyntax-only"])
            .args(folders.iter().map(|it| format!("-I{}", it.display())))
            .args(options(&file, &folder.join("own")))
            .arg(app.join("main.m"))
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        // The same warnings as on a Mac.
        let warnings = String::from_utf8(output.stderr).unwrap();
        assert_eq!(warnings.matches("non-portable path to file").count(), 4);
        fs::remove_dir_all(&folder).unwrap();
    }

    fn files_in(folder: &Path) -> Vec<String> {
        let mut files = Vec::new();
        for entry in fs::read_dir(folder).unwrap() {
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
