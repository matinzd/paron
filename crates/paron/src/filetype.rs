//! What a file is to a build: its type, and what Xcode does with a file of that type.
//!
//! The type is the one the project records for the file, or else follows from the
//! extension. The names of the types are Xcode's own, so a message about a file says
//! the same as Xcode's.

use std::path::Path;

/// The language of a source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Swift,
    C,
    ObjC,
    Cpp,
    ObjCpp,
    /// Assembly, which goes through the C preprocessor first.
    Assembly,
}

impl Lang {
    /// What `clang -x` calls the language. Swift has a compiler of its own.
    pub fn clang_name(self) -> Option<&'static str> {
        match self {
            Lang::Swift => None,
            Lang::C => Some("c"),
            Lang::ObjC => Some("objective-c"),
            Lang::Cpp => Some("c++"),
            Lang::ObjCpp => Some("objective-c++"),
            Lang::Assembly => Some("assembler-with-cpp"),
        }
    }

    /// Whether the C++ standard library has to be linked.
    pub fn is_cpp(self) -> bool {
        matches!(self, Lang::Cpp | Lang::ObjCpp)
    }

    pub fn is_objc(self) -> bool {
        matches!(self, Lang::ObjC | Lang::ObjCpp)
    }
}

/// What a build does with a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// A compiler makes an object of it.
    Compile(Lang),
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
    ("swift", "sourcecode.swift", Rule::Compile(Lang::Swift)),
    ("c", "sourcecode.c.c", Rule::Compile(Lang::C)),
    ("i", "sourcecode.c.c.preprocessed", Rule::Compile(Lang::C)),
    ("m", "sourcecode.c.objc", Rule::Compile(Lang::ObjC)),
    (
        "mi",
        "sourcecode.c.objc.preprocessed",
        Rule::Compile(Lang::ObjC),
    ),
    (
        "cp cpp cc cxx c++ C tcc",
        "sourcecode.cpp.cpp",
        Rule::Compile(Lang::Cpp),
    ),
    (
        "ii",
        "sourcecode.cpp.cpp.preprocessed",
        Rule::Compile(Lang::Cpp),
    ),
    ("mm M", "sourcecode.cpp.objcpp", Rule::Compile(Lang::ObjCpp)),
    (
        "mii",
        "sourcecode.cpp.objcpp.preprocessed",
        Rule::Compile(Lang::ObjCpp),
    ),
    ("s", "sourcecode.asm", Rule::Compile(Lang::Assembly)),
    ("asm", "sourcecode.asm.asm", Rule::Compile(Lang::Assembly)),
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
        Rule::Missing("Xcode, which makes a .appextensionpoints"),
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
    ("o", "compiled.mach-o.objfile", Rule::Copy),
    ("txt", "text", Rule::Copy),
    ("json", "text.json", Rule::Copy),
    ("yaml yml", "text.yaml", Rule::Copy),
    ("js jscript javascript", "sourcecode.javascript", Rule::Copy),
    ("htm html", "text.html", Rule::Copy),
    ("css", "text.css", Rule::Copy),
    ("xml", "text.xml", Rule::Copy),
    ("rtf", "text.rtf", Rule::Copy),
    (
        "md mdown markdown",
        "net.daringfireball.markdown",
        Rule::Copy,
    ),
    ("sh", "text.script.sh", Rule::Copy),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn rule_of(name: &str) -> Rule {
        rule(type_of(Path::new(name)))
    }

    #[test]
    fn each_extension_has_the_language_that_xcode_gives_it() {
        for (names, lang) in [
            ("a.swift", Lang::Swift),
            ("a.c a.i", Lang::C),
            ("a.m a.mi", Lang::ObjC),
            (
                "a.cpp a.cc a.cxx a.cp a.c++ a.C a.CPP a.ii a.tcc",
                Lang::Cpp,
            ),
            ("a.mm a.M", Lang::ObjCpp),
            ("a.s a.S a.asm", Lang::Assembly),
        ] {
            for name in names.split(' ') {
                assert_eq!(rule_of(name), Rule::Compile(lang), "{name}");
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
        assert_eq!(rule("sourcecode.c.c.unheard-of"), Rule::Compile(Lang::C));
        assert_eq!(rule("text.unheard-of"), Rule::Copy);
    }
}
