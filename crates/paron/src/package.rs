//! What goes into a bundle: compiled interface files, copies of folders, and signed code.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::formats::plist::Plist;
use crate::formats::xml::Element;
use crate::ib::storyboard;

/// The file with the code of something that a target copies, when it is a framework or a
/// dynamic library.
///
/// # Errors
///
/// When the code of a framework is not in it: signing would change another file.
pub fn code_in(copy: &Path) -> io::Result<Option<PathBuf>> {
    Ok(match kind_of(copy).as_str() {
        "dylib" => Some(copy.to_path_buf()),
        "framework" => {
            let bytes = fs::read(copy.join("Info.plist")).ok();
            let name =
                bytes.and_then(
                    |bytes| match crate::formats::plist::parse_any(&bytes).ok()? {
                        Plist::Dict(dict) => dict
                            .get("CFBundleExecutable")?
                            .as_str_value()
                            .map(PathBuf::from),
                        _ => None,
                    },
                );
            let code = copy.join(name.unwrap_or_else(|| copy.file_stem().into_iter().collect()));
            if !code.is_file() {
                return Ok(None);
            }
            if !code.canonicalize()?.starts_with(copy.canonicalize()?) {
                let message = format!("{}: its code is in another folder", copy.display());
                return Err(io::Error::new(io::ErrorKind::InvalidData, message));
            }
            Some(code)
        }
        _ => None,
    })
}

/// Sign a framework or a dynamic library, whose code is in the file `code`.
pub fn sign_code(copy: &Path, code: &Path, options: &crate::sign::SignOptions) -> io::Result<()> {
    if copy == code {
        crate::sign::sign_library(code, options)?;
        return Ok(());
    }
    let name = code.file_name().unwrap_or_default().to_string_lossy();
    let identifier = crate::sign::bundle_identifier(&copy.join("Info.plist"));
    let identifier = identifier.unwrap_or_else(|| name.to_string());
    crate::sign::sign_framework(copy, &name, &identifier, options)?;
    Ok(())
}

/// The ending of a file name in small letters: the disk can have it in another case than
/// the project, and the type of the file is the same.
pub(crate) fn kind_of(path: &Path) -> String {
    let extension = path.extension().unwrap_or_default();
    extension.to_string_lossy().to_ascii_lowercase()
}

/// Compile a `.storyboard` or a `.xib` into `target`. The place of the two can also say that the
/// texts have translations.
pub(crate) fn compile_storyboard(
    source: &Path,
    target: &Path,
    options: storyboard::Options,
) -> io::Result<()> {
    let document = read_interface(source, options)?;
    let is_base = options.is_base || storyboard::is_base(source, target);
    let options = storyboard::Options { is_base, ..options };
    let compiled =
        storyboard::compile_for(&document, stem_of(source), options).map_err(|error| {
            io::Error::new(
                io::ErrorKind::Unsupported,
                format!("{}: {error}", source.display()),
            )
        })?;
    for warning in storyboard::warnings_after_compiling(&document, is_base) {
        eprintln!("paron: warning: {}: {warning}", source.display());
    }
    write_interface(&compiled, target)
}

fn read_interface(source: &Path, options: storyboard::Options) -> io::Result<Element> {
    let text = fs::read_to_string(source)?;
    let invalid = |error: String| {
        let message = format!("{}: {error}", source.display());
        io::Error::new(io::ErrorKind::InvalidData, message)
    };
    storyboard::check_target(options.minimum_os).map_err(invalid)?;
    crate::formats::xml::parse(&text).map_err(invalid)
}

/// The files with the fonts that a document lists as its own. The app has to name them in its
/// `Info.plist`, or the system does not find them.
pub(crate) fn custom_fonts(source: &Path) -> io::Result<Vec<String>> {
    let document = read_interface(source, storyboard::Options::default())?;
    let fonts = document.child("customFonts").into_iter();
    let fonts = fonts.flat_map(|fonts| fonts.children_named("array"));
    Ok(fonts
        .filter_map(|font| font.attribute("key").map(str::to_string))
        .collect())
}

fn stem_of(source: &Path) -> &str {
    let stem = source.file_stem().and_then(|stem| stem.to_str());
    stem.unwrap_or("Main")
}

/// What [`compile_storyboard`] would say about a document: all the errors, and the warnings.
pub(crate) fn check_storyboard(
    source: &Path,
    options: storyboard::Options,
) -> io::Result<(Vec<String>, Vec<String>)> {
    let document = read_interface(source, options)?;
    let is_base = options.is_base || storyboard::is_base(source, source);
    let options = storyboard::Options { is_base, ..options };
    let errors = storyboard::refusals(&document, stem_of(source), options);
    let warnings = match errors.is_empty() {
        true => storyboard::warnings_after_compiling(&document, is_base),
        false => storyboard::warnings(&document, is_base),
    };
    let with_path = |it: Vec<String>| {
        let lines = it.iter().map(|it| format!("{}: {it}", source.display()));
        lines.collect()
    };
    Ok((with_path(errors), with_path(warnings)))
}

/// What to say about a launch screen that [`write_empty_launch_screen`] replaces.
pub(crate) const EMPTY_LAUNCH_SCREEN: &str = "the launch screen is empty, and also what code of \
                                              the app loads from this storyboard";

/// Whether a file is a storyboard that Interface Builder made for the launch screen, with
/// the scene that it starts at.
pub(crate) fn is_launch_storyboard(source: &Path) -> bool {
    let document = fs::read_to_string(source).map(|text| crate::formats::xml::parse(&text));
    let (true, Ok(Ok(document))) = (kind_of(source) == "storyboard", document) else {
        return false;
    };
    let first = document.attribute("initialViewController");
    let scenes = document.child("scenes").into_iter();
    let mut controllers = scenes
        .flat_map(|scenes| scenes.children_named("scene"))
        .filter_map(|scene| scene.child("objects"))
        .flat_map(|objects| &objects.children);
    document.attribute("launchScreen") == Some("YES")
        && controllers.any(|it| first.is_none() || it.attribute("id") == first)
}

/// Write a storyboard with one empty screen, in the place of a launch screen that cannot be
/// compiled.
pub(crate) fn write_empty_launch_screen(target: &Path, minimum_os: Option<&str>) -> io::Result<()> {
    let failed = |error: String| io::Error::new(io::ErrorKind::InvalidData, error);
    let text = include_str!("ib/empty_launch_screen.storyboard");
    let document = crate::formats::xml::parse(text).map_err(failed)?;
    let options = storyboard::Options {
        module: None,
        is_base: false,
        minimum_os,
    };
    let compiled = storyboard::compile_for(&document, "LaunchScreen", options)
        .map_err(|error| failed(error.to_string()))?;
    write_interface(&compiled, target)
}

fn write_interface(compiled: &storyboard::CompiledStoryboard, target: &Path) -> io::Result<()> {
    // A storyboard compiles to a directory of nibs; a xib to one `.nib` file.
    if compiled.files.len() == 1 && compiled.files[0].name.ends_with(".nib") {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        return fs::write(target, &compiled.files[0].bytes);
    }
    // As `ibtool` does: a scene that is no longer there must not stay in the app.
    if target.is_dir() {
        fs::remove_dir_all(target)?;
    }
    fs::create_dir_all(target)?;
    for file in &compiled.files {
        fs::write(target.join(&file.name), &file.bytes)?;
    }
    Ok(())
}

/// The compiled form of an uncompiled resource, when a build host produced it
/// next to the source: `Assets.car` beside `Assets.xcassets`, `Main.storyboardc`
/// beside `Main.storyboard`, `View.nib` beside `View.xib`.
pub fn compiled_counterpart(source: &Path) -> Option<PathBuf> {
    match kind_of(source).as_str() {
        "xcassets" => Some(source.with_file_name("Assets.car")).filter(|it| it.is_file()),
        "storyboard" => Some(source.with_extension("storyboardc")).filter(|it| it.is_dir()),
        // `ibtool` writes a file, or a directory when the nib has variants.
        "xib" => Some(source.with_extension("nib")).filter(|it| it.exists()),
        _ => None,
    }
}

/// Copy a directory, keeping the symbolic links inside it as links. A file or a link that is there
/// is replaced.
pub(crate) fn copy_tree(source: &Path, destination: &Path) -> io::Result<()> {
    copy_tree_with(source, destination, &mut |from, to| {
        fs::copy(from, to).map(|_| ())
    })
}

/// [`copy_tree`], with `copy_file` for each file that is not a link.
pub(crate) fn copy_tree_with(
    source: &Path,
    destination: &Path,
    copy_file: &mut dyn FnMut(&Path, &Path) -> io::Result<()>,
) -> io::Result<()> {
    fs::create_dir_all(destination).map_err(|it| named(destination, &it))?;
    for entry in fs::read_dir(source).map_err(|it| named(source, &it))? {
        let entry = entry.map_err(|it| named(source, &it))?;
        let path = entry.path();
        let target = destination.join(entry.file_name());
        let kind = entry.file_type().map_err(|it| named(&path, &it))?;
        if kind.is_dir() {
            copy_tree_with(&path, &target, copy_file)?;
            continue;
        }
        match fs::remove_file(&target) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(named(&target, &error));
            }
            _ => {}
        }
        let copied = if kind.is_symlink() {
            fs::read_link(&path).and_then(|to| symlink(&to, &target))
        } else {
            copy_file(&path, &target)
        };
        copied.map_err(|error| {
            let message = format!(
                "cannot copy {} to {}: {error}",
                path.display(),
                target.display()
            );
            io::Error::new(error.kind(), message)
        })?;
    }
    Ok(())
}

/// The error with the path of the file or folder that it is about.
pub(crate) fn named(path: &Path, error: &io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}

#[cfg(unix)]
pub(crate) fn symlink(original: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(original, link)
}

#[cfg(not(unix))]
pub(crate) fn symlink(_original: &Path, link: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        format!("cannot make the symbolic link {}", link.display()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ib::nib::{Nib, Value};
    use crate::test_fixtures::fixture;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("paron_package_{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_storyboard_finds_its_classes_in_the_module_being_built() {
        // The document still names the module the target had when it was drawn.
        let bundle = temp_dir("storyboard_module");
        let source = fixture("StoryboardSample/Scenes.storyboard");
        let target = bundle.join("Scenes.storyboardc");
        let options = storyboard::Options {
            module: Some("SceneApp"),
            ..Default::default()
        };
        compile_storyboard(&source, &target, options).expect("compiles");
        let nib = target.join("UIViewController-HOM-01.nib");
        let nib = Nib::parse(&fs::read(nib).unwrap()).expect("a readable nib");
        let class = Value::Bytes(b"_TtC8SceneApp14HomeController".to_vec());
        assert!(nib.values.iter().any(|attribute| attribute.value == class));
    }

    #[test]
    fn a_xib_compiles_into_a_nib_file() {
        let bundle = temp_dir("xib");
        let nib = bundle.join("View.nib");
        let source = fixture("StoryboardSample/View.xib");
        compile_storyboard(&source, &nib, storyboard::Options::default()).expect("compiles");
        assert!(nib.is_file(), "a xib should compile to one .nib file");
        let parsed = Nib::parse(&fs::read(&nib).unwrap()).expect("a readable nib");
        assert!(parsed.classes.iter().any(|entry| entry.name == "UIView"));
    }

    #[test]
    fn a_localised_interface_file_compiles_into_its_language_directory() {
        let bundle = temp_dir("localised_interface");
        for (source, target) in [
            ("Main.storyboard", "Base.lproj/Main.storyboardc"),
            ("Main.storyboard", "nl.lproj/Main.storyboardc"),
            ("View.xib", "Base.lproj/View.nib"),
        ] {
            let source = fixture(format!("StoryboardSample/{source}"));
            compile_storyboard(
                &source,
                &bundle.join(target),
                storyboard::Options::default(),
            )
            .expect("compiles");
        }

        // Only the texts of the base language are looked up in the `.strings` files.
        let can_be_translated = |nib: &str| {
            let nib = Nib::parse(&fs::read(bundle.join(nib)).unwrap()).expect("parses");
            nib.classes
                .iter()
                .any(|class| class.name == "NSLocalizableString")
        };
        let view = "Main.storyboardc/VC-1-view-V-1.nib";
        assert!(can_be_translated(&format!("Base.lproj/{view}")));
        assert!(can_be_translated("Base.lproj/View.nib"));
        assert!(!can_be_translated(&format!("nl.lproj/{view}")));
    }

    #[cfg(unix)]
    #[test]
    fn a_copied_directory_keeps_its_symbolic_links() {
        let dir = temp_dir("copy_links");
        let source = dir.join("source");
        fs::create_dir_all(source.join("Versions/A")).unwrap();
        symlink(Path::new("A"), &source.join("Versions/Current")).unwrap();
        copy_tree(&source, &dir.join("copy")).expect("copies");
        assert_eq!(
            fs::read_link(dir.join("copy/Versions/Current")).unwrap(),
            Path::new("A")
        );
    }

    #[test]
    fn a_storyboard_is_compiled_for_the_deployment_target() {
        let dir = temp_dir("storyboard_target");
        let source = fixture("StoryboardSample/Sizes.storyboard");
        let document = fs::read_to_string(&source).unwrap();
        let document = crate::formats::xml::parse(&document).unwrap();
        let mut nibs = Vec::new();
        for target in ["16.0", "17.0"] {
            let folder = dir.join(target);
            let options = storyboard::Options {
                minimum_os: Some(target),
                ..Default::default()
            };
            compile_storyboard(&source, &folder, options).expect("compiles");
            let name = "Root-C-view-ROO-V.nib";
            let options = storyboard::Options {
                minimum_os: Some(target),
                ..storyboard::Options::default()
            };
            let compiled = storyboard::compile_for(&document, "Sizes", options).unwrap();
            let expected = compiled.files.into_iter().find(|file| file.name == name);
            let nib = fs::read(folder.join(name)).unwrap();
            assert_eq!(nib, expected.unwrap().bytes, "{target}");
            nibs.push(nib);
        }
        assert_ne!(nibs[0], nibs[1]);
    }

    #[test]
    fn the_code_of_a_copy_has_the_name_that_its_info_says() {
        let code = |copy: &Path| code_in(copy).unwrap();
        let dir = temp_dir("code_in");
        let framework = dir.join("Kit.framework");
        fs::create_dir_all(&framework).unwrap();
        assert_eq!(code(&framework), None);
        fs::write(framework.join("Kit"), "x").unwrap();
        assert_eq!(code(&framework), Some(framework.join("Kit")));
        fs::write(framework.join("Other"), "x").unwrap();
        let set_name = |name: &str| {
            let text = format!(
                "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict>\
                 <key>CFBundleExecutable</key><string>{name}</string></dict></plist>"
            );
            fs::write(framework.join("Info.plist"), text).unwrap();
        };
        set_name("Other");
        assert_eq!(code(&framework), Some(framework.join("Other")));
        assert_eq!(code(&dir.join("a.txt")), None);
        let library = dir.join("b.DYLIB");
        assert_eq!(code(&library), Some(library.clone()));
        let library = dir.join("a.dylib");
        assert_eq!(code(&library), Some(library.clone()));
        // A file that is not in the framework: signing would change it.
        fs::write(&library, "x").unwrap();
        for name in [&*library.to_string_lossy(), "../a.dylib"] {
            set_name(name);
            code_in(&framework).unwrap_err();
        }
    }
}
