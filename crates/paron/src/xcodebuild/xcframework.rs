//! `xcodebuild -create-xcframework`, which some packages of React Native call when their pods are
//! installed.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

use crate::formats::plist::{Plist, PlistDict};
use crate::formats::xmlplist::to_xml;
use crate::package::{copy_tree, named};
use crate::sign::{Built, built_for};

/// The exit status of Apple's tool when it can't make one.
pub(super) const EXIT_FAILED: i32 = 70;

/// One `-framework` or `-library`.
struct Part<'a> {
    path: &'a Path,
    is_framework: bool,
    headers: Option<&'a Path>,
}

/// Make the XCFramework, and return where it is. The errors have the texts of Apple's tool.
pub(super) fn create(args: &[String]) -> Result<PathBuf> {
    let mut parts: Vec<Part<'_>> = Vec::new();
    let (mut output, mut is_internal) = (None, false);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "-allow-internal-distribution" {
            is_internal = true;
            continue;
        }
        if !["-framework", "-library", "-headers", "-output"].contains(&arg.as_str()) {
            return Err(invalid(format!("invalid argument '{arg}'.")));
        }
        let value = args.next().map(Path::new);
        let value = value.ok_or_else(|| invalid("expected parameter to argument.".into()))?;
        match (arg.as_str(), parts.last_mut()) {
            ("-output", _) => output = Some(value),
            ("-headers", Some(part)) if !part.is_framework => part.headers = Some(value),
            ("-headers", _) => {
                let message = "headers are only allowed with the use of '-library'.";
                return Err(invalid(message.into()));
            }
            (kind, _) => parts.push(Part {
                path: value,
                is_framework: kind == "-framework",
                headers: None,
            }),
        }
    }
    let Some(first) = parts.first() else {
        let message = "at least one framework or library must be specified.";
        return Err(invalid(message.into()));
    };
    if parts.iter().any(|it| it.is_framework != first.is_framework) {
        let message = "an xcframework cannot contain both frameworks and libraries.";
        return Err(invalid(message.into()));
    }
    let output = output.ok_or_else(|| invalid("no output was specified.".into()))?;
    if output.extension().is_none_or(|it| it != "xcframework") {
        let message = "the output path must end with the extension 'xcframework'.";
        return Err(invalid(message.into()));
    }

    // Everything is read before the first file is written. Apple's tool has no fixed order.
    let mut libraries = BTreeMap::new();
    for part in &parts {
        let library = Library::read(part, is_internal)?;
        let identifier = library.identifier();
        if libraries.insert(identifier.clone(), library).is_some() {
            return Err(invalid(format!(
                "two of the frameworks or libraries are for {identifier}."
            )));
        }
    }
    if libraries.keys().any(|it| output.join(it).exists()) {
        return Err(invalid(format!("there is already a {}.", output.display())));
    }
    for (identifier, library) in &libraries {
        library.copy(&output.join(identifier), is_internal)?;
    }
    let descriptions = libraries.iter().map(|(name, it)| it.describe(name));
    let info = dict(vec![
        ("AvailableLibraries", Plist::Array(descriptions.collect())),
        ("CFBundlePackageType", text("XFWK")),
        ("XCFrameworkFormatVersion", text("1.0")),
    ]);
    fs::write(output.join("Info.plist"), to_xml(&info))?;
    fs::canonicalize(output)
}

/// A framework or a library that was read.
struct Library<'a> {
    part: &'a Part<'a>,
    name: &'a str,
    /// The path of the code in the folder of this library.
    binary: String,
    built: Built,
}

impl<'a> Library<'a> {
    fn read(part: &'a Part<'a>, is_internal: bool) -> Result<Self> {
        let kind = if part.is_framework {
            "framework"
        } else {
            "library"
        };
        let is_there = match part.is_framework {
            true => part.path.is_dir() && part.path.extension().is_some_and(|it| it == "framework"),
            false => part.path.is_file(),
        };
        let name = part.path.file_name().and_then(|it| it.to_str());
        let Some(name) = name.filter(|_| is_there) else {
            let path = std::path::absolute(part.path)?;
            let message = format!(
                "the path does not point to a valid {kind}: {}",
                path.display()
            );
            return Err(invalid(message));
        };
        if let Some(headers) = part.headers.filter(|it| !it.is_dir()) {
            let path = std::path::absolute(headers)?;
            let message = "the path does not point to a valid headers location";
            return Err(invalid(format!("{message}: {}", path.display())));
        }
        let code = match part.is_framework {
            true => part.path.join(name.trim_end_matches(".framework")),
            false => part.path.to_path_buf(),
        };
        if !code.is_file() {
            let message = format!("unable to read the file at '{}'", code.display());
            return Err(invalid(message));
        }
        let data = fs::read(&code).map_err(|error| named(&code, &error))?;
        let library = Self {
            part,
            name,
            binary: match part.is_framework {
                // Where a link in the framework goes to, as in one for the Mac.
                true => {
                    let code = fs::canonicalize(&code)?;
                    let inside = code.strip_prefix(fs::canonicalize(part.path)?);
                    let inside = inside.map_err(Error::other)?;
                    format!("{name}/{}", inside.display())
                }
                false => name.to_string(),
            },
            built: built_for(&data).map_err(|error| named(&code, &error))?,
        };
        if !is_internal {
            for module in library.modules()? {
                let has_interface = files_in(&module)?
                    .iter()
                    .any(|it| has(it, "swiftinterface"));
                if !has_interface {
                    let module = std::path::absolute(module)?;
                    return Err(invalid(format!(
                        "No 'swiftinterface' files found within '{}'.",
                        module.display()
                    )));
                }
            }
        }
        Ok(library)
    }

    /// The folders of the Swift modules in a framework.
    fn modules(&self) -> Result<Vec<PathBuf>> {
        let folder = self.part.path.join("Modules");
        if !self.part.is_framework || !folder.is_dir() {
            return Ok(Vec::new());
        }
        let mut modules = files_in(&folder)?;
        modules.retain(|it| has(it, "swiftmodule") && it.is_dir());
        Ok(modules)
    }

    /// Such as `ios-arm64_x86_64-simulator`.
    fn identifier(&self) -> String {
        let architectures = self.built.architectures.join("_");
        let mut identifier = format!("{}-{architectures}", self.built.platform);
        if let Some(variant) = self.built.variant {
            identifier = format!("{identifier}-{variant}");
        }
        identifier
    }

    fn copy(&self, folder: &Path, is_internal: bool) -> Result<()> {
        fs::create_dir_all(folder).map_err(|error| named(folder, &error))?;
        let target = folder.join(self.name);
        if self.part.is_framework {
            copy_tree(self.part.path, &target)?;
        } else {
            fs::copy(self.part.path, &target).map_err(|error| named(self.part.path, &error))?;
        }
        if let Some(headers) = self.part.headers {
            copy_tree(headers, &folder.join("Headers"))?;
        }
        // The compiler reads the interface, because the module is only for one version of it.
        if !is_internal {
            for module in self.modules()? {
                let module = target
                    .join("Modules")
                    .join(module.file_name().unwrap_or_default());
                for file in files_in(&module)? {
                    if has(&file, "swiftmodule") {
                        fs::remove_file(file)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn describe(&self, identifier: &str) -> Plist {
        let architectures = self.built.architectures.iter().map(|it| text(it));
        let mut entries = vec![("BinaryPath", text(&self.binary))];
        if self.part.headers.is_some() {
            entries.push(("HeadersPath", text("Headers")));
        }
        entries.extend([
            ("LibraryIdentifier", text(identifier)),
            ("LibraryPath", text(self.name)),
            (
                "SupportedArchitectures",
                Plist::Array(architectures.collect()),
            ),
            ("SupportedPlatform", text(self.built.platform)),
        ]);
        if let Some(variant) = self.built.variant {
            entries.push(("SupportedPlatformVariant", text(variant)));
        }
        dict(entries)
    }
}

fn files_in(folder: &Path) -> Result<Vec<PathBuf>> {
    let files = fs::read_dir(folder).map_err(|error| named(folder, &error))?;
    files.map(|it| Ok(it?.path())).collect()
}

fn has(path: &Path, extension: &str) -> bool {
    path.extension().is_some_and(|it| it == extension)
}

fn text(value: &str) -> Plist {
    Plist::String(value.to_string())
}

fn dict(entries: Vec<(&str, Plist)>) -> Plist {
    let entries = entries.into_iter().map(|(key, it)| (key.to_string(), it));
    Plist::Dict(PlistDict::from_entries(entries.collect()))
}

fn invalid(message: String) -> Error {
    Error::new(ErrorKind::InvalidInput, message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::plist::parse_any;

    const ARM: u32 = 0x0100_000c;
    const INTEL: u32 = 0x0100_0007;
    const IOS: u32 = 2;
    const SIMULATOR: u32 = 7;

    /// The start of a library for a system.
    fn code(processor: u32, system: u32) -> Vec<u8> {
        let subtype = if processor == INTEL { 3 } else { 0 };
        let header = [0xfeed_facf, processor, subtype, 6, 1, 24, 0, 0];
        let command = [0x32, 24, system, 15 << 16, 27 << 16, 0];
        let numbers = header.into_iter().chain(command);
        numbers.flat_map(u32::to_le_bytes).collect()
    }

    fn universal(images: &[Vec<u8>]) -> Vec<u8> {
        let mut file: Vec<u8> = [0xcafe_babe, images.len() as u32]
            .into_iter()
            .flat_map(u32::to_be_bytes)
            .collect();
        let mut start = 8 + 20 * images.len() as u32;
        for image in images {
            let number = |at: usize| u32::from_le_bytes(image[at..at + 4].try_into().unwrap());
            let entry = [number(4), number(8), start, image.len() as u32, 0];
            file.extend(entry.into_iter().flat_map(u32::to_be_bytes));
            start += image.len() as u32;
        }
        file.extend(images.concat());
        file
    }

    /// The same with a 32-bit processor, whose header is shorter, and with the command that names
    /// the system.
    fn code_32(processor: u32, subtype: u32, command: &[u32]) -> Vec<u8> {
        let size = 4 * command.len() as u32;
        let header = [0xfeed_face, processor, subtype, 6, 1, size, 0];
        let numbers = header.iter().chain(command);
        numbers.flat_map(|it| it.to_le_bytes()).collect()
    }

    /// A static library as `libtool` writes it, with the list of symbols in front.
    fn archive(object: &[u8]) -> Vec<u8> {
        archive_of(&[object])
    }

    fn archive_of(objects: &[&[u8]]) -> Vec<u8> {
        let mut file = b"!<arch>\n".to_vec();
        let list = ("__.SYMDEF SORTED", &b"list"[..]);
        let files = objects.iter().map(|it| ("a.o", *it));
        for (name, content) in std::iter::once(list).chain(files) {
            let size = 20 + content.len();
            file.extend(
                format!("#1/20           0           0     0     100644  {size:<10}`\n").bytes(),
            );
            file.extend(format!("{name:\0<20}").bytes());
            file.extend(content);
        }
        file
    }

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("paron_xcframework_{name}"));
            let _ = fs::remove_dir_all(&folder);
            Self(folder)
        }

        fn write(&self, path: &str, content: &[u8]) {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }

        /// Call the tool with paths in this folder.
        fn create(&self, line: &str) -> Result<PathBuf> {
            let args = line.split(' ').map(|it| match it.starts_with('-') {
                true => it.to_string(),
                false => self.0.join(it).display().to_string(),
            });
            create(&args.collect::<Vec<_>>())
        }

        fn error(&self, line: &str) -> String {
            let error = self.create(line).unwrap_err().to_string();
            error.replace(&format!("{}/", self.0.display()), "")
        }
    }

    #[test]
    fn frameworks_are_described_as_by_xcode() {
        let folder = Folder::new("frameworks");
        folder.write("ios/Kit.framework/Kit", &code(ARM, IOS));
        let simulator = [code(INTEL, SIMULATOR), code(ARM, SIMULATOR)];
        folder.write("sim/Kit.framework/Kit", &universal(&simulator));
        let made = folder.create(
            "-framework sim/Kit.framework -framework ios/Kit.framework -output new/Kit.xcframework",
        );
        let made = made.unwrap();
        // The file of `xcodebuild -create-xcframework` of Xcode 27.2.
        let expected = include_str!("../../../../fixtures/XCFramework/Info.plist");
        let info = fs::read(made.join("Info.plist")).unwrap();
        assert_eq!(parse_any(&info), parse_any(expected.as_bytes()));
        let copy = made.join("ios-arm64/Kit.framework/Kit");
        assert_eq!(fs::read(copy).unwrap(), code(ARM, IOS));
    }

    #[test]
    fn static_libraries_have_headers() {
        let folder = Folder::new("libraries");
        folder.write("libkit.a", &archive(&code(ARM, IOS)));
        folder.write("sim/libkit.a", &archive(&code(ARM, SIMULATOR)));
        folder.write("include/kit/kit.h", b"int f(void);");
        let made = folder.create(
            "-library libkit.a -headers include -library sim/libkit.a -output Kit.xcframework",
        );
        let made = made.unwrap();
        let info = fs::read_to_string(made.join("Info.plist")).unwrap();
        assert_eq!(info.matches("<key>HeadersPath</key>").count(), 1);
        assert!(made.join("ios-arm64/Headers/kit/kit.h").is_file());
        assert!(made.join("ios-arm64-simulator/libkit.a").is_file());
        assert!(!made.join("ios-arm64-simulator/Headers").exists());
    }

    /// The names are the ones of `xcodebuild -create-xcframework`.
    #[test]
    fn the_name_of_a_library_has_its_system_and_processors() {
        const WATCH: u32 = 4;
        let folder = Folder::new("names");
        let built_for_watch = [0x32, 24, WATCH, 9 << 16, 27 << 16, 0];
        let watch = [code_32(0x0200_000c, 1, &built_for_watch), code(ARM, WATCH)];
        // For an old iOS, the compiler names only its version, also in code for the simulator.
        let old_ios = [0x25, 16, 9 << 16, 27 << 16];
        // This object does not say its system.
        let mut silent = code(ARM, IOS);
        silent[32] = 0x99;
        for (library, name) in [
            (universal(&watch), "watchos-arm64_arm64_32"),
            (archive(&watch[0]), "watchos-arm64_32"),
            (archive(&code_32(12, 9, &old_ios)), "ios-armv7"),
            (archive(&code_32(7, 3, &old_ios)), "ios-i386-simulator"),
            (archive_of(&[&silent, &code(ARM, IOS)]), "ios-arm64"),
        ] {
            let _ = fs::remove_dir_all(&folder.0);
            folder.write("libkit.a", &library);
            let made = folder.create("-library libkit.a -output Kit.xcframework");
            assert!(made.unwrap().join(name).is_dir(), "{name}");
        }
        let wrong: [([&[u8]; 2], &str); 3] = [
            (
                [&code(ARM, IOS), &code(ARM, SIMULATOR)],
                "binaries with multiple platforms are not supported",
            ),
            ([&code(ARM, IOS), b"text"], "there is no code in it"),
            ([&silent, &silent], "it does not say its system"),
        ];
        for (objects, error) in wrong {
            let _ = fs::remove_dir_all(&folder.0);
            folder.write("libkit.a", &archive_of(&objects));
            let line = "-library libkit.a -output Kit.xcframework";
            assert_eq!(folder.error(line), format!("libkit.a: {error}"));
        }
    }

    #[test]
    fn a_swift_module_needs_an_interface() {
        let folder = Folder::new("swift");
        folder.write("Kit.framework/Kit", &code(ARM, IOS));
        let module = "Kit.framework/Modules/Kit.swiftmodule";
        folder.write(&format!("{module}/arm64-apple-ios.swiftmodule"), b"");
        assert_eq!(
            folder.error("-framework Kit.framework -output A.xcframework"),
            format!("No 'swiftinterface' files found within '{module}'.")
        );
        let files_of = |made: PathBuf| {
            let files = files_in(&made.join("ios-arm64").join(module)).unwrap();
            let mut names: Vec<_> = files
                .iter()
                .map(|it| it.extension().unwrap().to_str().unwrap().to_string())
                .collect();
            names.sort_unstable();
            names
        };
        let internal =
            "-allow-internal-distribution -framework Kit.framework -output B.xcframework";
        assert_eq!(files_of(folder.create(internal).unwrap()), ["swiftmodule"]);
        folder.write(&format!("{module}/arm64-apple-ios.swiftinterface"), b"");
        folder.write(&format!("{module}/arm64-apple-ios.swiftdoc"), b"");
        let made = folder.create("-framework Kit.framework -output C.xcframework");
        assert_eq!(files_of(made.unwrap()), ["swiftdoc", "swiftinterface"]);
    }

    #[test]
    fn a_wrong_call_has_the_error_of_xcode() {
        let folder = Folder::new("errors");
        folder.write("Kit.framework/Kit", &code(ARM, IOS));
        folder.write("Empty.framework/Info.plist", b"");
        folder.write("libkit.a", &archive(&code(ARM, IOS)));
        for (line, expected) in [
            (
                "-output A.xcframework",
                "at least one framework or library must be specified.",
            ),
            ("-framework Kit.framework", "no output was specified."),
            ("-framework", "expected parameter to argument."),
            ("-framework Kit.framework -foo", "invalid argument '-foo'."),
            (
                "-framework Kit.framework -output A",
                "the output path must end with the extension 'xcframework'.",
            ),
            (
                "-framework Kit.framework -library libkit.a -output A.xcframework",
                "an xcframework cannot contain both frameworks and libraries.",
            ),
            (
                "-framework Kit.framework -headers include",
                "headers are only allowed with the use of '-library'.",
            ),
            (
                "-framework No.framework -output A.xcframework",
                "the path does not point to a valid framework: No.framework",
            ),
            (
                "-library no.a -output A.xcframework",
                "the path does not point to a valid library: no.a",
            ),
            (
                "-library libkit.a -headers no -output A.xcframework",
                "the path does not point to a valid headers location: no",
            ),
            (
                "-framework Empty.framework -output A.xcframework",
                "unable to read the file at 'Empty.framework/Empty'",
            ),
        ] {
            assert_eq!(folder.error(line), expected, "{line}");
        }
        assert!(!folder.0.join("A.xcframework").exists());
    }
}
