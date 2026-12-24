//! What a framework gives to a compiler: its headers, its module map and its Swift module.
//!
//! The headers and the module map are in the framework before its own code compiles, because
//! that code imports them too. The Swift module follows when it exists.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::command::ExtraArguments;
use crate::pbxproj::Headers;
use crate::settings::{ResolvedSettings, on_disk};

/// The folders of a framework that only a compiler reads.
pub const FOR_COMPILERS: &[&str] = &["Headers", "PrivateHeaders", "Modules"];

/// A header in a framework, and the file of the project that it is a copy of.
pub type HeaderSource = (PathBuf, PathBuf);

/// What the code of a framework and the code that uses it need to compile.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Interface {
    /// The arguments for the code of the framework itself.
    pub arguments: ExtraArguments,
    pub headers: Vec<HeaderSource>,
}

/// Whether the settings are those of a framework.
pub fn is_framework(settings: &ResolvedSettings) -> bool {
    let kind = settings.text("PRODUCT_TYPE").rsplit_once("product-type.");
    matches!(kind, Some((_, "framework" | "framework.static")))
}

/// Whether the product of the settings is code that other code links into itself.
pub fn is_static(settings: &ResolvedSettings) -> bool {
    settings.text("MACH_O_TYPE") == "staticlib"
}

/// Put the headers and the module maps of a framework where compilers look for them.
/// A file that did not change keeps its time, or everything compiles again.
pub fn prepare(
    headers: &Headers,
    settings: &ResolvedSettings,
    has_swift: bool,
) -> io::Result<Interface> {
    let products = Path::new(settings.text("BUILT_PRODUCTS_DIR"));
    let module = settings.text("PRODUCT_MODULE_NAME");
    let gives_header = has_swift && settings.text("SWIFT_INSTALL_OBJC_HEADER") != "NO";
    let swift_header = settings.non_empty("SWIFT_OBJC_INTERFACE_HEADER_NAME");
    let swift_header = swift_header.filter(|_| gives_header);
    let public = products.join(settings.text("PUBLIC_HEADERS_FOLDER_PATH"));
    let private = products.join(settings.text("PRIVATE_HEADERS_FOLDER_PATH"));
    let modules = products.join(settings.text("MODULES_FOLDER_PATH"));

    let mut interface = Interface::default();
    for (folder, files) in [(&public, &headers.public), (&private, &headers.private)] {
        let named = files.iter().filter_map(|file| {
            let name = file.file_name()?;
            Some((folder.join(name), on_disk(file)))
        });
        interface.headers.extend(named);
    }
    for (path, source) in &interface.headers {
        copy_if_changed(source, path)?;
    }
    if let Some(name) = swift_header {
        // The one that `swiftc` writes, so that both paths to it are one file. It is not
        // there yet.
        let source = Path::new(settings.text("DERIVED_FILE_DIR")).join(name);
        interface.headers.push((public.join(name), source));
    }
    remove_old_headers(products, &interface.headers)?;
    for folder in [&public, &private] {
        // This fails when the folder has something.
        let _ = fs::remove_dir(folder);
    }

    // Xcode has the paths that the settings name, from the folder of the project.
    let read = |setting: &str| {
        let path = settings.non_empty(setting);
        let path = path.map(|path| Path::new(settings.text("SRCROOT")).join(path));
        path.map(|path| fs::read_to_string(&path).map_err(|error| in_file(&path, &error)))
            .transpose()
    };
    let swift_module = modules.join(format!("{module}.swiftmodule"));
    let gives_module = has_swift && settings.text("SWIFT_INSTALL_MODULE") != "NO";
    if !gives_module && swift_module.is_dir() {
        fs::remove_dir_all(&swift_module)?;
    }
    let has_module = settings.is_yes("DEFINES_MODULE");
    let own_map = match read("MODULEMAP_FILE")? {
        _ if !has_module => None,
        Some(map) => Some(map),
        None => umbrella_map(module, headers),
    };
    if has_module && own_map.is_none() && swift_header.is_none() {
        eprintln!(
            "paron: warning: DEFINES_MODULE was set, but no umbrella header could be found to \
             generate the module map (in target '{}')",
            settings.target
        );
    }
    let map = match (&own_map, swift_header) {
        _ if !has_module => None,
        (Some(own), Some(header)) => Some(format!(
            "{own}\nmodule {module}.Swift {{\n  header \"{header}\"\n}}\n"
        )),
        (None, Some(header)) => Some(format!(
            "framework module {module} {{\n  header \"{header}\"\n}}\n"
        )),
        (own, None) => own.clone(),
    };
    put(&modules.join("module.modulemap"), map.as_deref())?;
    let private_map = read("MODULEMAP_PRIVATE_FILE")?.filter(|_| has_module);
    let private_map_file = modules.join("module.private.modulemap");
    put(&private_map_file, private_map.as_deref())?;

    let folder = format!("-F{}", products.display());
    interface.arguments.swift.push(folder.clone());
    interface.arguments.clang.push(folder);
    if has_module {
        let name = format!("-fmodule-name={module}");
        interface.arguments.clang.push(name);
    }
    if let Some(own) = own_map.filter(|_| has_swift) {
        // The Swift files use the Objective-C of their own framework.
        let arguments = &mut interface.arguments.swift;
        arguments.push("-import-underlying-module".to_string());
        if let Some(header) = swift_header {
            // The header with their own classes is not there at that time. They get a module
            // map without it.
            let map = products.join("unextended-module.modulemap");
            let text =
                format!("{own}\nmodule {module}.__Swift {{\n  exclude header \"{header}\"\n}}\n");
            put(&map, Some(&text))?;
            let missing = products.join("unextended-interface-header.h");
            let files = [
                (modules.join("module.modulemap"), map),
                (public.join(header), missing),
            ];
            let overlay = products.join("unextended-module-overlay.yaml");
            put(&overlay, Some(&overlay_text(&files)))?;
            let overlay = overlay.to_string_lossy();
            arguments.extend(["-Xcc", "-ivfsoverlay", "-Xcc", &overlay].map(String::from));
        }
    }
    Ok(interface)
}

/// The module map that Xcode writes for a framework with a header of its own name, which
/// imports the others.
fn umbrella_map(module: &str, headers: &Headers) -> Option<String> {
    let name = format!("{module}.h");
    let mut public = headers.public.iter();
    public.any(|header| header.ends_with(&name)).then(|| {
        format!(
            "framework module {module} {{\n  umbrella header \"{name}\"\n  export *\n\n  \
             module * {{ export * }}\n}}\n"
        )
    })
}

/// Put the Swift module of a framework into it, and its header for Objective-C.
///
/// The files of the module have the name of the platform in `triple`. The project can keep
/// the header, or both, to itself.
pub fn install_swift_module(settings: &ResolvedSettings, triple: &str) -> io::Result<()> {
    if settings.text("SWIFT_INSTALL_MODULE") == "NO" {
        return Ok(());
    }
    let products = Path::new(settings.text("BUILT_PRODUCTS_DIR"));
    let module = settings.text("PRODUCT_MODULE_NAME");
    let folder = products
        .join(settings.text("MODULES_FOLDER_PATH"))
        .join(format!("{module}.swiftmodule"));
    let platform = module_triple(triple);
    for (extension, place) in [
        ("swiftmodule", ""),
        ("swiftdoc", ""),
        ("swiftsourceinfo", "Project"),
    ] {
        let source = products.join(format!("{module}.{extension}"));
        if source.is_file() {
            let name = format!("{platform}.{extension}");
            copy_if_changed(&source, &folder.join(place).join(name))?;
        }
    }
    let name = settings.non_empty("SWIFT_OBJC_INTERFACE_HEADER_NAME");
    let Some(name) = name.filter(|_| settings.text("SWIFT_INSTALL_OBJC_HEADER") != "NO") else {
        return Ok(());
    };
    let header = Path::new(settings.text("DERIVED_FILE_DIR")).join(name);
    let headers = products.join(settings.text("PUBLIC_HEADERS_FOLDER_PATH"));
    copy_if_changed(&header, &headers.join(name))
}

/// The name of the files of a Swift module: the triple without the version of the system.
fn module_triple(triple: &str) -> String {
    let parts = triple.split('-').enumerate().map(|(index, part)| {
        let system = part.trim_end_matches(|it: char| it.is_ascii_digit() || it == '.');
        match (index, system) {
            (0, _) => part,
            (_, "macosx") => "macos",
            _ => system,
        }
    });
    parts.collect::<Vec<_>>().join("-")
}

/// Write the file that gives compilers the headers of the project in the place of their
/// copies in the frameworks. A header that is read by both paths is then read once.
pub fn write_header_overlay(path: &Path, headers: &[HeaderSource]) -> io::Result<()> {
    put(path, Some(&overlay_text(headers)))
}

/// A file of the virtual file system of clang, which has each first path and reads the
/// second one for it.
fn overlay_text(files: &[(PathBuf, PathBuf)]) -> String {
    let mut folders: BTreeMap<&Path, Vec<serde_json::Value>> = BTreeMap::new();
    for (path, source) in files {
        let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
            continue;
        };
        folders.entry(folder).or_default().push(serde_json::json!({
            "type": "file",
            "name": name.to_string_lossy(),
            "external-contents": source.to_string_lossy(),
        }));
    }
    let folders = folders.into_iter().map(|(folder, contents)| {
        serde_json::json!({
            "type": "directory",
            "name": folder.to_string_lossy(),
            "contents": contents,
        })
    });
    let roots: Vec<_> = folders.collect();
    serde_json::json!({"version": 0, "case-sensitive": "false", "roots": roots}).to_string()
}

/// Remove the headers that an earlier build put into a framework and that are not `headers`
/// now. A script of the project can put others there, which stay. The list of them has paths
/// from `products`, because the folder of the build can move.
fn remove_old_headers(products: &Path, headers: &[HeaderSource]) -> io::Result<()> {
    let list = products.join("installed-headers.txt");
    let old = fs::read_to_string(&list).unwrap_or_default();
    for old in old.lines().map(|old| products.join(old)) {
        if old.is_file() && !headers.iter().any(|(path, _)| *path == old) {
            fs::remove_file(old)?;
        }
    }
    let paths = headers.iter().map(|(path, _)| {
        let path = path.strip_prefix(products).unwrap_or(path);
        format!("{}\n", path.display())
    });
    put(&list, Some(&paths.collect::<String>()))
}

fn copy_if_changed(source: &Path, target: &Path) -> io::Result<()> {
    let bytes = fs::read(source).map_err(|error| in_file(source, &error))?;
    write_if_changed(target, &bytes)
}

/// Write a text file, or remove the one that an earlier build made.
fn put(path: &Path, text: Option<&str>) -> io::Result<()> {
    match text {
        Some(text) => write_if_changed(path, text.as_bytes()),
        None if path.exists() => fs::remove_file(path),
        None => Ok(()),
    }
}

/// Write a file, and leave one alone that has these bytes already: its time says whether
/// what is made from it is still new.
fn write_if_changed(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if fs::read(path).is_ok_and(|old| old == bytes) {
        return Ok(());
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, bytes)
}

fn in_file(path: &Path, error: &io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Part {
        dir: PathBuf,
        settings: ResolvedSettings,
        headers: Headers,
    }

    impl Part {
        /// A framework with these public headers and other settings, in a new folder.
        fn new(name: &str, public: &[&str], more: &[(&str, &str)]) -> Part {
            let dir = std::env::temp_dir().join(format!("paron_framework_{name}"));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("b/DerivedSources")).expect("makes a folder");
            let text = |path: PathBuf| path.to_string_lossy().into_owned();
            let mut settings: BTreeMap<String, String> = [
                ("PRODUCT_TYPE", "com.apple.product-type.framework"),
                ("PRODUCT_MODULE_NAME", "Part"),
                ("SWIFT_OBJC_INTERFACE_HEADER_NAME", "Part-Swift.h"),
                ("PUBLIC_HEADERS_FOLDER_PATH", "Part.framework/Headers"),
                (
                    "PRIVATE_HEADERS_FOLDER_PATH",
                    "Part.framework/PrivateHeaders",
                ),
                ("MODULES_FOLDER_PATH", "Part.framework/Modules"),
                ("DEFINES_MODULE", "YES"),
            ]
            .iter()
            .chain(more)
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
            settings.insert("SRCROOT".to_string(), text(dir.clone()));
            settings.insert("BUILT_PRODUCTS_DIR".to_string(), text(dir.join("b")));
            let derived = text(dir.join("b/DerivedSources"));
            settings.insert("DERIVED_FILE_DIR".to_string(), derived);
            let public = public.iter().map(|name| {
                let path = dir.join(name);
                fs::write(&path, format!("// {name}\n")).expect("writes");
                path
            });
            let headers = Headers {
                public: public.collect(),
                private: Vec::new(),
            };
            let settings = ResolvedSettings {
                target: "Part".to_string(),
                settings,
                ..ResolvedSettings::default()
            };
            Part {
                dir,
                settings,
                headers,
            }
        }

        fn prepare(&self, has_swift: bool) -> Interface {
            prepare(&self.headers, &self.settings, has_swift).expect("prepares")
        }

        fn read(&self, path: &str) -> Option<String> {
            fs::read_to_string(self.dir.join("b").join(path)).ok()
        }

        fn map(&self) -> Option<String> {
            self.read("Part.framework/Modules/module.modulemap")
        }
    }

    // The maps are those that Xcode 27.2 writes.
    const UMBRELLA: &str = "framework module Part {\n  umbrella header \"Part.h\"\n  \
                            export *\n\n  module * { export * }\n}\n";
    const EXTENSION: &str = "\nmodule Part.Swift {\n  header \"Part-Swift.h\"\n}\n";

    #[test]
    fn the_module_map_follows_from_the_headers_and_the_languages() {
        let part = Part::new("umbrella", &["Part.h", "More.h"], &[]);
        let interface = part.prepare(false);
        assert_eq!(part.map().as_deref(), Some(UMBRELLA));
        assert!(part.read("Part.framework/Headers/More.h").is_some());
        assert!(
            interface
                .arguments
                .clang
                .contains(&"-fmodule-name=Part".to_string())
        );

        let interface = part.prepare(true);
        assert_eq!(part.map(), Some(format!("{UMBRELLA}{EXTENSION}")));
        // Its own Swift files get the map without the header that they make.
        let swift = &interface.arguments.swift;
        assert!(swift.contains(&"-import-underlying-module".to_string()));
        let own = part.read("unextended-module.modulemap").expect("a map");
        assert!(own.starts_with(UMBRELLA));
        assert!(own.ends_with("\nmodule Part.__Swift {\n  exclude header \"Part-Swift.h\"\n}\n"));

        let part = Part::new("only_swift", &[], &[]);
        let interface = part.prepare(true);
        assert_eq!(
            part.map().as_deref(),
            Some("framework module Part {\n  header \"Part-Swift.h\"\n}\n")
        );
        assert_eq!(interface.arguments.swift.len(), 1, "{interface:?}");
    }

    #[test]
    fn the_header_of_swift_can_have_another_name() {
        let name = [("SWIFT_OBJC_INTERFACE_HEADER_NAME", "PartSwift.h")];
        let part = Part::new("other_name", &["Part.h"], &name);
        part.prepare(true);
        let extension = EXTENSION.replace("Part-Swift.h", "PartSwift.h");
        assert_eq!(part.map(), Some(format!("{UMBRELLA}{extension}")));
        fs::write(part.dir.join("b/DerivedSources/PartSwift.h"), "x").expect("writes");
        install_swift_module(&part.settings, "arm64-apple-ios27.2").expect("installs");
        assert!(part.read("Part.framework/Headers/PartSwift.h").is_some());
        // It is not a header of the framework any more.
        part.prepare(false);
        assert_eq!(part.read("Part.framework/Headers/PartSwift.h"), None);
    }

    #[test]
    fn an_old_header_goes_away_after_the_build_folder_moved() {
        let mut part = Part::new("moved", &["Part.h", "Old.h"], &[]);
        part.prepare(false);
        let moved = part.dir.join("moved");
        fs::rename(part.dir.join("b"), &moved).expect("moves");
        let products = moved.to_string_lossy().into_owned();
        let settings = &mut part.settings.settings;
        settings.insert("BUILT_PRODUCTS_DIR".to_string(), products);
        part.headers.public.pop();
        part.prepare(false);
        let headers = moved.join("Part.framework/Headers");
        assert!(headers.join("Part.h").is_file());
        assert!(!headers.join("Old.h").exists());
    }

    /// As with Xcode, also when the framework has no header of its own.
    #[test]
    fn the_headers_of_a_script_stay() {
        for public in [&["Part.h"][..], &[]] {
            let part = Part::new("script", public, &[]);
            let headers = part.dir.join("b/Part.framework/Headers");
            fs::create_dir_all(headers.join("Sub")).expect("makes a folder");
            for name in ["made.h", "Sub/made.h"] {
                fs::write(headers.join(name), "x").expect("writes");
            }
            for _ in 0..2 {
                part.prepare(false);
                assert!(headers.join("made.h").is_file());
                assert!(headers.join("Sub/made.h").is_file());
            }
        }
    }

    #[test]
    fn a_framework_can_keep_its_swift_to_itself() {
        let off = [("SWIFT_INSTALL_OBJC_HEADER", "NO")];
        let part = Part::new("kept", &["Part.h"], &off);
        let interface = part.prepare(true);
        assert_eq!(part.map().as_deref(), Some(UMBRELLA));
        let swift = &interface.arguments.swift;
        assert_eq!(swift[1..], ["-import-underlying-module"]);
        fs::write(part.dir.join("b/Part.swiftmodule"), "x").expect("writes");
        install_swift_module(&part.settings, "arm64-apple-ios27.2").expect("installs");
        assert_eq!(part.read("Part.framework/Headers/Part-Swift.h"), None);
        let module = "b/Part.framework/Modules/Part.swiftmodule";
        assert!(part.dir.join(module).exists());
        // It is not a module of the framework any more.
        part.prepare(false);
        assert!(!part.dir.join(module).exists());

        let part = Part::new("kept_only_swift", &[], &off);
        part.prepare(true);
        assert_eq!(part.map(), None);

        let no_name = [("SWIFT_OBJC_INTERFACE_HEADER_NAME", "")];
        let part = Part::new("no_header", &["Part.h"], &no_name);
        part.prepare(true);
        assert_eq!(part.map().as_deref(), Some(UMBRELLA));
        install_swift_module(&part.settings, "arm64-apple-ios27.2").expect("installs");

        let part = Part::new("kept_module", &[], &[("SWIFT_INSTALL_MODULE", "NO")]);
        fs::write(part.dir.join("b/Part.swiftmodule"), "x").expect("writes");
        install_swift_module(&part.settings, "arm64-apple-ios27.2").expect("installs");
        assert!(!part.dir.join("b/Part.framework").exists());
    }

    #[test]
    fn a_framework_without_a_module_has_no_map() {
        let part = Part::new("none", &["Other.h"], &[]);
        part.prepare(false);
        assert_eq!(part.map(), None);
        let part = Part::new("off", &["Part.h"], &[("DEFINES_MODULE", "NO")]);
        let interface = part.prepare(false);
        assert_eq!(part.map(), None);
        assert_eq!(interface.arguments.clang.len(), 1, "{interface:?}");
    }

    #[test]
    fn a_map_of_the_project_is_used_as_it_is() {
        let more = [
            ("MODULEMAP_FILE", "own.modulemap"),
            ("MODULEMAP_PRIVATE_FILE", "private.modulemap"),
        ];
        let part = Part::new("own", &["Other.h"], &more);
        let own = "framework module Part { header \"Other.h\" }\n";
        fs::write(part.dir.join("own.modulemap"), own).expect("writes");
        let missing = prepare(&part.headers, &part.settings, true).expect_err("a file is gone");
        assert!(
            missing.to_string().contains("private.modulemap"),
            "{missing}"
        );
        fs::write(part.dir.join("private.modulemap"), "x").expect("writes");
        part.prepare(true);
        assert_eq!(part.map(), Some(format!("{own}{EXTENSION}")));
        let private = part.read("Part.framework/Modules/module.private.modulemap");
        assert_eq!(private.as_deref(), Some("x"));
    }

    #[test]
    fn a_header_that_is_gone_leaves_the_framework() {
        let mut part = Part::new("gone", &["Part.h", "Old.h"], &[]);
        part.prepare(false);
        let header = part.dir.join("b/Part.framework/Headers/Part.h");
        let time = |path: &Path| {
            fs::metadata(path)
                .and_then(|it| it.modified())
                .expect("a time")
        };
        let before = time(&header);
        part.headers.public.pop();
        part.prepare(false);
        assert!(part.read("Part.framework/Headers/Old.h").is_none());
        assert_eq!(time(&header), before);
        part.headers.public.clear();
        part.prepare(false);
        assert!(!part.dir.join("b/Part.framework/Headers").exists());
        assert_eq!(part.map(), None);
    }

    #[test]
    fn a_header_has_the_name_of_the_project() {
        let mut part = Part::new("header_case", &["part.h"], &[]);
        part.headers.public = vec![part.dir.join("Part.h")];
        let interface = part.prepare(false);
        assert_eq!(part.map().as_deref(), Some(UMBRELLA));
        let folder = part.dir.join("b/Part.framework/Headers");
        let mut copies = fs::read_dir(folder).expect("a folder");
        assert_eq!(copies.next().unwrap().unwrap().file_name(), "Part.h");
        assert!(interface.headers[0].1.is_file());
    }

    #[test]
    fn a_swift_module_is_named_for_the_platform() {
        for (triple, name) in [
            ("arm64-apple-ios27.2", "arm64-apple-ios"),
            ("arm64-apple-ios17.0-simulator", "arm64-apple-ios-simulator"),
            ("x86_64-apple-macosx14.0", "x86_64-apple-macos"),
        ] {
            assert_eq!(module_triple(triple), name);
        }
        let part = Part::new("swiftmodule", &[], &[]);
        for file in [
            "Part.swiftmodule",
            "Part.swiftsourceinfo",
            "DerivedSources/Part-Swift.h",
        ] {
            fs::write(part.dir.join("b").join(file), file).expect("writes");
        }
        install_swift_module(&part.settings, "arm64-apple-ios27.2").expect("installs");
        let folder = "Part.framework/Modules/Part.swiftmodule";
        for file in [
            &format!("{folder}/arm64-apple-ios.swiftmodule"),
            &format!("{folder}/Project/arm64-apple-ios.swiftsourceinfo"),
            "Part.framework/Headers/Part-Swift.h",
        ] {
            assert!(part.read(file).is_some(), "{file}");
        }
    }

    #[test]
    fn an_overlay_puts_the_headers_of_the_project_in_the_frameworks() {
        let headers = [
            ("/b/P.framework/Headers/P.h".into(), "/p/P.h".into()),
            ("/b/P.framework/Headers/Q.h".into(), "/p/sub/Q.h".into()),
            ("/b/R.framework/Headers/R.h".into(), "/p/R.h".into()),
        ];
        let overlay: serde_json::Value =
            serde_json::from_str(&overlay_text(&headers)).expect("JSON");
        let roots = overlay["roots"].as_array().expect("a list");
        assert_eq!(roots.len(), 2);
        assert_eq!(roots[0]["name"], "/b/P.framework/Headers");
        assert_eq!(roots[0]["contents"][1]["name"], "Q.h");
        assert_eq!(roots[0]["contents"][1]["external-contents"], "/p/sub/Q.h");
    }
}
