//! Frameworks and headers that code names in other upper and lower case letters: `<openssl/ssl.h>` is
//! in `OpenSSL.framework`, and `<endian.h>` is `Endian.h` in the SDK.
//!
//! A Mac finds them in any case. On Linux, clang gets a list of them that it reads without the case.
//! Of the headers in the folders of a project, only the ones that its code names, and that are there in
//! another case, are in the list.
//! The frameworks of the targets themselves need none of this: Swift Build tells clang about their
//! headers, and that list has no case.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde_json::{Value, json};

use crate::settings::{ResolvedSettings, matches_pattern, standardized};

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

/// The folders in which a target looks for headers, but not the ones that a build makes in the folder
/// for derived data.
pub(super) fn header_folders(settings: &ResolvedSettings, derived_data: &Path) -> Vec<PathBuf> {
    // As in Swift Build, which gives these folders to clang.
    const MOST_FOLDERS: usize = 1024;
    let project = Path::new(settings.text("SRCROOT"));
    let [left_out, wanted] = ["EXCLUDED", "INCLUDED"]
        .map(|it| settings.list(&format!("{it}_RECURSIVE_SEARCH_PATH_SUBDIRECTORIES")));
    let plain = |path: &Path| PathBuf::from(standardized(&path.to_string_lossy()));
    let made = ["Build", "SourcePackages"].map(|it| plain(&derived_data.join(it)));
    let is_made = |folder: &Path| made.iter().any(|it| plain(folder).starts_with(it));
    let is_wanted = |folder: &PathBuf| {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let is_in = |patterns: &[String]| patterns.iter().any(|it| matches_pattern(it, &name));
        !is_made(folder) && (!is_in(&left_out) || is_in(&wanted)) && folder.is_dir()
    };
    let names = ["HEADER_SEARCH_PATHS", "USER_HEADER_SEARCH_PATHS"];
    let mut folders = Vec::new();
    for path in names.into_iter().flat_map(|it| settings.list(it)) {
        let recursive = path.strip_suffix("/**");
        let start = project.join(recursive.unwrap_or(&path));
        if is_made(&start) {
            continue;
        }
        if recursive.is_none() {
            folders.push(start);
            continue;
        }
        let mut open = VecDeque::from([start]);
        for _ in 0..MOST_FOLDERS {
            let Some(folder) = open.pop_front() else {
                break;
            };
            let entries = fs::read_dir(&folder).into_iter().flatten().flatten();
            let mut inner: Vec<_> = entries.map(|it| it.path()).filter(is_wanted).collect();
            inner.sort();
            open.extend(inner);
            folders.push(folder);
        }
    }
    folders
}

/// The headers that these files of a project name and that are there in another case, next to the file
/// or in one of the folders. Also when there is another one with the right case, because a Mac takes
/// the first one.
pub(super) fn headers_in_other_case(files: &[PathBuf], folders: &[PathBuf]) -> Named {
    let mut contents = Contents::default();
    // The folders by the names of what is in them, because most have nothing of what a file names.
    let mut places = HashMap::<String, Vec<&PathBuf>>::new();
    for folder in folders {
        for name in contents.names(folder).keys() {
            places.entry(name.clone()).or_default().push(folder);
        }
    }
    let mut known = HashSet::new();
    let mut found = Named::default();
    for file in files {
        // Swift Build says when a file is missing.
        let code = fs::read(file).unwrap_or_default();
        for (is_quoted, name) in String::from_utf8_lossy(&code).lines().filter_map(include) {
            if let Some(folder) = file.parent().filter(|_| is_quoted) {
                contents.find(folder, name, &mut found);
            }
            if known.insert(name.to_string()) {
                let first = name.split('/').next().unwrap_or_default();
                let folders = match first {
                    "." | ".." => folders.iter().collect(),
                    _ => places
                        .get(&first.to_ascii_lowercase())
                        .cloned()
                        .unwrap_or_default(),
                };
                for folder in folders {
                    contents.find(folder, name, &mut found);
                }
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

/// What code names in another case.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Named {
    headers: BTreeSet<PathBuf>,
    /// The folders of a header that the code names in another case too, and the one above them. Then
    /// clang looks for the other headers in them with that name.
    folders: BTreeSet<PathBuf>,
}

impl Named {
    pub(super) fn extend(&mut self, other: Named) {
        self.headers.extend(other.headers);
        self.folders.extend(other.folders);
    }
}

/// The names in the folders that were read, by their small letters. clang only knows the case of the
/// letters in ASCII.
#[derive(Debug, Default)]
struct Contents(HashMap<PathBuf, HashMap<String, Vec<String>>>);

impl Contents {
    /// Look for a header below a folder, and note it when its name has another case.
    fn find(&mut self, folder: &Path, name: &str, found: &mut Named) {
        let mut path = folder.to_path_buf();
        // The header, and the folders before it, from the first one with another case.
        let mut others = Vec::new();
        for part in Path::new(name).components() {
            let Component::Normal(part) = part else {
                path.push(part);
                continue;
            };
            let part = part.to_string_lossy();
            let Some(names) = self.names(&path).get(&part.to_ascii_lowercase()) else {
                return;
            };
            let exact = names.iter().find(|it| **it == part);
            path.push(exact.unwrap_or(&names[0]));
            if exact.is_none() || !others.is_empty() {
                others.push(path.clone());
            }
        }
        if let Some(header) = others.pop_if(|it| it.is_file()) {
            // The one above too, for a header there that this one names with `..`. clang crashes when
            // the list has the root.
            let above = others.first().and_then(|it| it.parent());
            let above = above.filter(|it| it.parent().is_some());
            found.folders.extend(above.map(Path::to_path_buf));
            found.folders.extend(others);
            found.headers.insert(header);
        }
    }

    fn names(&mut self, folder: &Path) -> &HashMap<String, Vec<String>> {
        if !self.0.contains_key(folder) {
            let mut names = HashMap::<_, Vec<_>>::new();
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                if let Ok(name) = entry.file_name().into_string() {
                    names
                        .entry(name.to_ascii_lowercase())
                        .or_default()
                        .push(name);
                }
            }
            // A Mac cannot have two of them. Take the same one in each build.
            for names in names.values_mut() {
                names.sort();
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
/// The `named` headers and folders are in their own places. The `headers` of the SDK are in `folder`, which is only in this list. In their own folder, they
/// would give the modules of the SDK other names, and a cache from an earlier build has the old ones.
pub(super) fn list<'a>(
    frameworks: impl IntoIterator<Item = &'a str>,
    targets: impl IntoIterator<Item = &'a ResolvedSettings>,
    products: &Path,
    named: &Named,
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
    let entry =
        |kind: &str, path: &Path| json!({"type": kind, "name": path, "external-contents": path});
    // The headers first: in a folder of the list, clang wants the right case.
    let named = named
        .headers
        .iter()
        .map(|it| entry("file", it))
        .chain(named.folders.iter().map(|it| entry("directory-remap", it)));
    let headers = headers.iter().map(|it| {
        let name = folder.join(it.file_name().unwrap_or_default());
        json!({"type": "file", "name": name, "external-contents": it})
    });
    let frameworks = folders.iter().flat_map(|folder| {
        names
            .iter()
            .map(move |name| entry("directory-remap", &folder.join(format!("{name}.framework"))))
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
            &Named::default(),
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
            &Named::default(),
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
            &Named::default(),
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
        let (build, other) = (folder.join(".build"), folder.join("Other"));
        let code = "
            #import \"nearview.h\"
              # include <kit/kitButton.h>
            #import \"Kitview.h\"
            #import \"Right.h\"
            #import \"deep.h\"
            #import \"linked.h\"
            #import <config.h>
            #import \"parts/in/part.h\"
            #if 0
            #import \"both.h\"
            #import \"BOTH.h\"
            #import \"made.h\"
            #import \"got.h\"
            #import \"left.h\"
            #import <onlynear.h>
            #import <Lost.h>
            #endif
            near a; button b; kit c; right d; deep e; linked f; first g; part h; label i; up j; top k;";
        for (file, text) in [
            (app.join("main.m"), code),
            (app.join("NearView.h"), "typedef int near;"),
            (app.join("OnlyNear.h"), ""),
            (app.join("Right.h"), "typedef int right;"),
            (
                app.join("Parts/In/Part.h"),
                "#import \"Label.h\"\n#import \"../Up.h\"\n#import \"../../Top.h\"\ntypedef int part;",
            ),
            (app.join("Parts/In/Label.h"), "typedef int label;"),
            (app.join("Parts/Up.h"), "typedef int up;"),
            (app.join("Top.h"), "typedef int top;"),
            (other.join("deep/er/Deep.h"), "typedef int deep;"),
            (other.join("Left.framework/Left.h"), ""),
            (folder.join("Links/Linked.h"), "typedef int linked;"),
            (folder.join("First/Config.h"), "typedef int first;"),
            (folder.join("Second/config.h"), "typedef int second;"),
            (build.join("Build/Made.h"), ""),
            (build.join("SourcePackages/Got.h"), ""),
            (folder.join("Pods/Kit/KitView.h"), "typedef int kit;"),
            (folder.join("Pods/Kit/KitButton.h"), "typedef int button;"),
        ] {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        if cfg!(target_os = "linux") {
            for name in ["Both.h", "both.h"] {
                fs::write(app.join(name), "").unwrap();
            }
        }
        // CocoaPods makes links.
        fs::create_dir_all(&public).unwrap();
        for (target, link) in [
            (folder.join("Pods/Kit"), public.join("Kit")),
            (folder.join("Links"), other.join("link")),
            (other.clone(), other.join("loop")),
            (other.clone(), other.join("loop2")),
            (build.clone(), other.join("made")),
        ] {
            std::os::unix::fs::symlink(target, link).unwrap();
        }
        let settings = |paths: &[(&str, &str)]| {
            let root = folder.display().to_string();
            let paths = [&[("SRCROOT", root.as_str())], paths].concat();
            let paths = paths.iter().map(|it| (it.0.to_string(), it.1.to_string()));
            ResolvedSettings {
                target: "App".to_string(),
                configuration: "Debug".to_string(),
                settings: paths.collect(),
            }
        };
        let public_paths = "Pods/Headers/Public Pods/Headers/Public/Kit";
        let mut folders = header_folders(
            &settings(&[(
                "HEADER_SEARCH_PATHS",
                &format!(".build/Build Lost {public_paths} First Second"),
            )]),
            &app.join("../.build"),
        );
        folders.extend(header_folders(
            &settings(&[
                ("USER_HEADER_SEARCH_PATHS", "Other/** App/../.build/**"),
                (
                    "EXCLUDED_RECURSIVE_SEARCH_PATH_SUBDIRECTORIES",
                    "*.framework loop* made",
                ),
            ]),
            &build,
        ));
        let named = headers_in_other_case(&[app.join("main.m"), app.join("Lost.m")], &folders);
        let mut headers = vec![
            app.join("NearView.h"),
            app.join("Parts/In/Part.h"),
            folder.join("First/Config.h"),
            other.join("deep/er/Deep.h"),
            other.join("link/Linked.h"),
            public.join("Kit/KitButton.h"),
            public.join("Kit/KitView.h"),
        ];
        if cfg!(target_os = "linux") {
            headers.push(app.join("Both.h"));
        }
        let parts = [
            app.clone(),
            app.join("Parts"),
            app.join("Parts/In"),
            public.clone(),
            public.join("Kit"),
        ];
        let expected = Named {
            headers: BTreeSet::from_iter(headers),
            folders: parts.into(),
        };
        assert_eq!(named, expected);

        // Folders that hold each other come to an end, and what the build makes is not a part of it.
        let all =
            |build: &Path| header_folders(&settings(&[("HEADER_SEARCH_PATHS", "./**")]), build);
        assert_eq!(all(&build).len(), 1024);
        assert!(!all(&build).contains(&build.join("Build")));
        assert!(!all(&build).contains(&build.join("SourcePackages")));
        // The folder of the project can also be the one for derived data.
        assert!(all(&folder).contains(&app));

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
        let count = warnings.matches("non-portable path to file").count();
        assert_eq!(count, 7, "{warnings}");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_root_is_not_in_the_list() {
        let folder = std::env::temp_dir().join(format!("paron_root_{}", std::process::id()));
        let folder = folder.canonicalize().unwrap_or(folder);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("a.h"), "").unwrap();
        let header = folder.join("a.h").display().to_string();
        let (top, rest) = header[1..].split_once('/').unwrap();
        let name = format!("/{}/{rest}", top.to_uppercase());
        let mut found = Named::default();
        Contents::default().find(&folder, &name, &mut found);
        assert_eq!(found.headers, BTreeSet::from([folder.join("a.h")]));
        assert!(found.folders.contains(&folder), "{:?}", found.folders);
        assert!(
            !found.folders.contains(Path::new("/")),
            "{:?}",
            found.folders
        );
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
