//! What a file is to a build: its type, and what Xcode does with a file of that type.
//!
//! The type is the one the project records for the file, or else follows from the
//! extension. The names of the types are Xcode's own, so a message about a file says
//! the same as Xcode's.

use std::fs::File;
use std::io::Read;
use std::path::Path;

/// What a build does with a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// A compiler makes an object of it.
    Compile,
    /// Xcode has a tool for it and `paron` does not. The text names the tool.
    Missing(&'static str),
    /// A resource that is compiled or converted, in whichever phase it is.
    Process,
    /// A resource that is copied as it is.
    Copy,
    /// A framework or a library to link.
    Link,
    /// A file that takes no part in a build of its own, such as a header.
    Nothing,
    /// A source file that Xcode has no rule for either.
    Unknown,
}

const METAL: Rule = Rule::Missing("the Metal compiler, which produces default.metallib");
const DATA_MODEL: Rule = Rule::Missing("`momc`, which produces a .momd");
const MAPPING_MODEL: Rule = Rule::Missing("`mapc`, which produces a .cdm");
const ML_MODEL: Rule = Rule::Missing("`coremlc`, which produces a .mlmodelc");
const INTENTS: Rule =
    Rule::Missing("`intentbuilderc`, which produces code and a .intentdefinition");
const YACC: Rule = Rule::Missing("`yacc`, which produces a source file");
const LEX: Rule = Rule::Missing("`lex`, which produces a source file");
const MIG: Rule = Rule::Missing("`mig`, which produces source files");

/// The extensions of each type, the type, and its rule.
const TYPES: &[(&str, &str, Rule)] = &[
    ("swift", "sourcecode.swift", Rule::Compile),
    ("c", "sourcecode.c.c", Rule::Compile),
    ("i", "sourcecode.c.c.preprocessed", Rule::Compile),
    ("m", "sourcecode.c.objc", Rule::Compile),
    ("mi", "sourcecode.c.objc.preprocessed", Rule::Compile),
    (
        "cp cpp cc cxx c++ C tcc",
        "sourcecode.cpp.cpp",
        Rule::Compile,
    ),
    ("ii", "sourcecode.cpp.cpp.preprocessed", Rule::Compile),
    ("mm M", "sourcecode.cpp.objcpp", Rule::Compile),
    ("mii", "sourcecode.cpp.objcpp.preprocessed", Rule::Compile),
    ("s", "sourcecode.asm", Rule::Compile),
    ("asm", "sourcecode.asm.asm", Rule::Compile),
    ("h pch", "sourcecode.c.h", Rule::Nothing),
    (
        "hp hpp hxx h++ H pch++ hh ipp",
        "sourcecode.cpp.h",
        Rule::Nothing,
    ),
    ("map modulemap", "sourcecode.module-map", Rule::Nothing),
    ("entitlements", "text.plist.entitlements", Rule::Nothing),
    ("apinotes", "text.apinotes", Rule::Nothing),
    ("exp", "sourcecode.exports", Rule::Unknown),
    ("r rez", "sourcecode.rez", Rule::Nothing),
    ("ts tsx", "sourcecode.typescript", Rule::Nothing),
    ("xcodeproj xcode", "wrapper.pb-project", Rule::Nothing),
    ("playground", "wrapper.playground", Rule::Nothing),
    ("metal", "sourcecode.metal", METAL),
    ("air", "compiled.air", METAL),
    ("xcdatamodel", "wrapper.xcdatamodel", DATA_MODEL),
    ("xcdatamodeld", "wrapper.xcdatamodeld", DATA_MODEL),
    ("xcmappingmodel", "wrapper.xcmappingmodel", MAPPING_MODEL),
    ("mlmodel mlkitmodel", "file.mlmodel", ML_MODEL),
    ("mlpackage", "folder.mlpackage", ML_MODEL),
    ("intentdefinition", "file.intentdefinition", INTENTS),
    ("y ym ymm ypp yp yxx yy", "sourcecode.yacc", YACC),
    ("l lm lmm lpp lp lxx", "sourcecode.lex", LEX),
    ("defs mig", "sourcecode.mig", MIG),
    (
        "iig",
        "sourcecode.iig",
        Rule::Missing("`iig`, which produces source files"),
    ),
    (
        "d",
        "sourcecode.dtrace",
        Rule::Missing("`dtrace`, which produces a header"),
    ),
    (
        "cl",
        "sourcecode.opencl",
        Rule::Missing("`openclc`, which produces source files"),
    ),
    (
        "rkassets",
        "folder.rkassets",
        Rule::Missing("`realitytool`, which produces a .reality"),
    ),
    (
        "atlas",
        "folder.skatlas",
        Rule::Missing("`TextureAtlas`, which produces a .atlasc"),
    ),
    (
        "skybox",
        "file.skybox",
        Rule::Missing("`realitytool`, which produces a .skybox"),
    ),
    (
        "referenceobject",
        "file.referenceobject",
        Rule::Missing("`referenceobjectc`, which produces a .referenceobject"),
    ),
    (
        "aimodel",
        "folder.aimodel",
        Rule::Missing("`aimodelc`, which compiles the model"),
    ),
    (
        "dae",
        "text.xml.dae",
        Rule::Missing("`scntool`, which converts the scene"),
    ),
    (
        "xcstickers imagecatalog",
        "folder.stickers",
        Rule::Missing("`actool`, which compiles this kind of catalogue"),
    ),
    (
        "xcappextensionpoints",
        "text.plist.xcappextensionpoints",
        Rule::Process,
    ),
    ("docc", "folder.documentationcatalog", Rule::Nothing),
    ("java", "sourcecode.java", Rule::Unknown),
    ("pas p pp inc", "sourcecode.pascal", Rule::Unknown),
    ("ada adb ads", "sourcecode.ada", Rule::Unknown),
    ("nqc", "sourcecode.nqc", Rule::Unknown),
    ("ll llx", "sourcecode.asm.llvm", Rule::Unknown),
    ("nasm", "sourcecode.nasm", Rule::Unknown),
    ("dylan lid", "sourcecode.dylan", Rule::Unknown),
    ("f for", "sourcecode.fortran", Rule::Unknown),
    ("f77", "sourcecode.fortran.f77", Rule::Unknown),
    ("f90 f95", "sourcecode.fortran.f90", Rule::Unknown),
    ("clp", "sourcecode.clips", Rule::Unknown),
    ("mak make gmk", "sourcecode.make", Rule::Unknown),
    ("proto", "sourcecode.protobuf", Rule::Unknown),
    ("xcassets", "folder.assetcatalog", Rule::Process),
    ("icon", "folder.iconcomposer.icon", Rule::Process),
    ("storyboard", "file.storyboard", Rule::Process),
    ("xib", "file.xib", Rule::Process),
    ("strings", "text.plist.strings", Rule::Process),
    ("stringsdict", "text.plist.stringsdict", Rule::Process),
    ("xcstrings", "text.json.xcstrings", Rule::Process),
    ("plist dict", "text.plist", Rule::Process),
    ("plist", "text.plist.xml", Rule::Process),
    ("png", "image.png", Rule::Process),
    ("tiff tif", "image.tiff", Rule::Process),
    ("framework", "wrapper.framework", Rule::Link),
    ("xcframework", "wrapper.xcframework", Rule::Link),
    ("a", "archive.ar", Rule::Link),
    ("dylib", "compiled.mach-o.dylib", Rule::Link),
    ("tbd", "sourcecode.text-based-dylib-definition", Rule::Link),
    ("o", "compiled.object-library", Rule::Copy),
    ("txt", "text", Rule::Copy),
    ("json", "text.json", Rule::Copy),
    ("yaml yml", "text.yaml", Rule::Copy),
    ("js jscript javascript", "sourcecode.javascript", Rule::Copy),
    ("htm html", "text.html", Rule::Copy),
    ("css", "text.css", Rule::Copy),
    ("xml dtd xhtml xsl xslt", "text.xml", Rule::Copy),
    ("shtml", "text.html.other", Rule::Copy),
    ("rtf", "text.rtf", Rule::Copy),
    (
        "md mdown markdown text",
        "net.daringfireball.markdown",
        Rule::Copy,
    ),
    ("sh", "text.script.sh", Rule::Copy),
    ("csh", "text.script.csh", Rule::Copy),
    ("php", "text.script.php", Rule::Copy),
    ("pl", "text.script.perl", Rule::Copy),
    ("py", "text.script.python", Rule::Copy),
    ("rb", "text.script.ruby", Rule::Copy),
    ("jpg jpeg", "image.jpeg", Rule::Copy),
    ("gif", "image.gif", Rule::Copy),
    ("bmp", "image.bmp", Rule::Copy),
    ("ico", "image.ico", Rule::Copy),
    ("icns", "image.icns", Rule::Copy),
    ("pdf", "image.pdf", Rule::Copy),
    ("aiff", "audio.aiff", Rule::Copy),
    ("au", "audio.au", Rule::Copy),
    ("mid midi", "audio.midi", Rule::Copy),
    ("mp3", "audio.mp3", Rule::Copy),
    ("wav", "audio.wav", Rule::Copy),
    ("avi", "video.avi", Rule::Copy),
    ("mpg mpeg", "video.mpeg", Rule::Copy),
    ("mov", "video.quicktime", Rule::Copy),
    ("bin", "archive.macbinary", Rule::Copy),
    ("ear", "archive.ear", Rule::Copy),
    ("gz", "archive.gzip", Rule::Copy),
    ("jar", "archive.jar", Rule::Copy),
    ("metallib", "archive.metal-library", Rule::Copy),
    ("tar", "archive.tar", Rule::Copy),
    ("war", "archive.war", Rule::Copy),
    ("zip", "archive.zip", Rule::Copy),
    ("class", "compiled.javaclass", Rule::Copy),
    ("xcconfig", "text.xcconfig", Rule::Copy),
    ("bundle", "wrapper.plug-in", Rule::Copy),
    ("app", "wrapper.application", Rule::Copy),
    ("appex", "wrapper.app-extension", Rule::Copy),
    ("xpc", "wrapper.xpc-service", Rule::Copy),
    ("dSYM", "wrapper.dsym", Rule::Copy),
    ("nib nib~", "wrapper.nib", Rule::Copy),
    ("rtfd", "wrapper.rtfd", Rule::Copy),
    ("storyboardc", "wrapper.storyboardc", Rule::Copy),
    ("scnassets", "wrapper.scnassets", Rule::Copy),
    ("scncache", "wrapper.scncache", Rule::Copy),
    ("xcworkspace", "wrapper.workspace", Rule::Copy),
    ("artifactbundle", "wrapper.artifactbundle", Rule::Copy),
    // Folders that Xcode has no type for in its lists, and copies whole.
    ("momd", "wrapper.momd", Rule::Copy),
    ("mlmodelc", "wrapper.mlmodelc", Rule::Copy),
    ("xcresult", "wrapper.xcresult", Rule::Copy),
];

/// The type of a file that the project does not record a type for.
pub fn type_of(path: &Path) -> &'static str {
    known(path).unwrap_or("text")
}

/// The type that the name of a file says, when it says one.
pub fn known(path: &Path) -> Option<&'static str> {
    let extension = path.extension().and_then(|it| it.to_str()).unwrap_or("");
    let find = |extension: &str| {
        TYPES
            .iter()
            .find(|(extensions, ..)| extensions.split(' ').any(|it| it == extension))
    };
    // `.C` is C++ and `.c` is C, but `.CPP` is `.cpp`.
    find(extension)
        .or_else(|| find(&extension.to_lowercase()))
        .map(|(_, name, _)| *name)
}

/// The type of a file by its name, and by its first bytes where Xcode looks at them: for a
/// property list, and where the name says nothing.
pub(crate) fn in_file(name: &Path, there: Option<&Path>) -> Option<&'static str> {
    let known = known(name);
    if !matches!(known, None | Some("text.plist")) {
        return known;
    }
    // Enough for `<?xml` in UTF-16.
    let mut start = there.and_then(|it| start_of(it, 12)).unwrap_or_default();
    if is_utf16(&start) {
        start.drain(..2);
        start.retain(|byte| *byte != 0);
    }
    let text = start.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&start);
    if start.starts_with(b"bplist") {
        Some("file.bplist")
    } else if text.starts_with(b"<?xml") {
        Some(known.map_or("text.xml", |_| "text.plist.xml"))
    } else {
        known
    }
}

/// What a build does with a file of this type.
pub fn rule(file_type: &str) -> Rule {
    // A type without a rule of its own is a kind of the type that it starts with.
    let mut name = file_type;
    loop {
        if let Some((.., rule)) = TYPES.iter().find(|(_, it, _)| *it == name) {
            return *rule;
        }
        match name.rsplit_once('.') {
            Some((parent, _)) => name = parent,
            None => return Rule::Copy,
        }
    }
}

/// Whether a build takes this folder as one thing, and not as the files in it.
pub(crate) fn is_package(folder: &Path) -> bool {
    let name = type_of(folder);
    name.starts_with("wrapper.") || name.starts_with("folder.")
}

/// The type of a file whose name says nothing. For Xcode, a zero in the first 1024 bytes means
/// that it is not text, but not in UTF-16.
#[must_use]
pub fn without_a_name(file: &Path) -> &'static str {
    let start = start_of(file, 1024);
    if start.is_some_and(|it| is_utf16(&it) || !it.contains(&0)) {
        "text"
    } else {
        "file"
    }
}

fn is_utf16(start: &[u8]) -> bool {
    start.starts_with(b"\xFF\xFE") || start.starts_with(b"\xFE\xFF")
}

/// The first bytes of a file. A folder has none, and a device or a pipe can wait without end.
fn start_of(file: &Path, count: u64) -> Option<Vec<u8>> {
    if !file.is_file() {
        return None;
    }
    let mut start = Vec::new();
    let file = File::open(file).ok()?;
    file.take(count).read_to_end(&mut start).ok()?;
    Some(start)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule_of(name: &str) -> Rule {
        rule(type_of(Path::new(name)))
    }

    #[test]
    fn each_extension_has_the_language_that_xcode_gives_it() {
        for (names, kind) in [
            ("a.swift", "sourcecode.swift"),
            ("a.c a.i", "sourcecode.c.c"),
            ("a.m a.mi", "sourcecode.c.objc"),
            (
                "a.cpp a.cc a.cxx a.cp a.c++ a.C a.CPP a.ii a.tcc",
                "sourcecode.cpp.cpp",
            ),
            ("a.mm a.M", "sourcecode.cpp.objcpp"),
            ("a.s a.S a.asm", "sourcecode.asm"),
        ] {
            for name in names.split(' ') {
                assert!(type_of(Path::new(name)).starts_with(kind), "{name}");
                assert_eq!(rule_of(name), Rule::Compile, "{name}");
            }
        }
    }

    #[test]
    fn source_kinds_that_nothing_compiles_are_named() {
        for name in [
            "Blur.metal",
            "Model.xcdatamodeld",
            "Classifier.mlmodel",
            "Intents.intentdefinition",
            "Parser.y",
        ] {
            assert!(matches!(rule_of(name), Rule::Missing(_)), "{name}");
        }
    }

    #[test]
    fn a_header_is_nothing_and_a_text_file_is_a_resource() {
        assert_eq!(rule_of("Header.h"), Rule::Nothing);
        assert_eq!(rule_of("Header.hpp"), Rule::Nothing);
        assert_eq!(rule_of("README.md"), Rule::Copy);
        assert_eq!(rule_of("data"), Rule::Copy);
        assert_eq!(rule_of("Main.storyboard"), Rule::Process);
        assert_eq!(rule_of("Old.pas"), Rule::Unknown);
    }

    #[test]
    fn a_type_without_a_rule_takes_the_one_of_its_parent() {
        assert_eq!(rule("sourcecode.c.c.unheard-of"), Rule::Compile);
        assert_eq!(rule("text.unheard-of"), Rule::Copy);
    }

    #[test]
    fn the_first_bytes_say_which_property_list_a_file_is() {
        let folder = std::env::temp_dir().join("paron_filetype");
        std::fs::create_dir_all(&folder).unwrap();
        for (name, contents, expected) in [
            ("a.plist", "<?xml version=\"1.0\"?>", Some("text.plist.xml")),
            ("b.plist", "\u{FEFF}<?xml", Some("text.plist.xml")),
            ("c.plist", "bplist00", Some("file.bplist")),
            ("d.plist", "{ a = b; }", Some("text.plist")),
            ("a.xcprivacy", "<?xml", Some("text.xml")),
            ("b.xcprivacy", "bplist00", Some("file.bplist")),
            ("c.xcprivacy", "{}", None),
            // The name says enough.
            ("a.strings", "bplist00", Some("text.plist.strings")),
        ] {
            let file = folder.join(name);
            std::fs::write(&file, contents).unwrap();
            assert_eq!(in_file(Path::new(name), Some(&file)), expected, "{name}");
        }
        for start in [b"\xFF\xFE<\0?\0x\0m\0l\0", b"\xFE\xFF\0<\0?\0x\0m\0l"] {
            let file = folder.join("wide.plist");
            std::fs::write(&file, start).unwrap();
            assert_eq!(in_file(&file, Some(&file)), Some("text.plist.xml"));
        }
        let lost = in_file(Path::new("a.plist"), None);
        assert_eq!(lost, Some("text.plist"));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_zero_near_the_start_makes_a_file_binary() {
        let file = std::env::temp_dir().join("paron_filetype_binary");
        let late = [vec![b'a'; 1024], vec![0]].concat();
        for (contents, expected) in [
            (&b""[..], "text"),
            (b"caf\xE9 \x01", "text"),
            (b"\xFF\xFEh\0i\0", "text"),
            (b"caff\0\x01", "file"),
            (&late[1..], "file"),
            (&late, "text"),
        ] {
            std::fs::write(&file, contents).unwrap();
            assert_eq!(without_a_name(&file), expected, "{contents:?}");
        }
        std::fs::remove_file(&file).unwrap();
        assert_eq!(without_a_name(&file), "file");
    }
}
