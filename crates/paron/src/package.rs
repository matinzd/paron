//! Assembling an installable `.app` bundle.
//!
//! A linked executable is not an app. A device looks for a directory named
//! `<Name>.app` containing an `Info.plist` whose `CFBundleExecutable` names a
//! Mach-O binary, plus the resources the app expects at known paths. This module
//! builds that directory from a build's outputs, so an app build ends with
//! something that can be installed rather than a bare binary.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::assets::catalog::{self, AppIcon, Compiled};
use crate::filetype::{self, Rule};
use crate::formats::plist::{Plist, PlistDict};
use crate::formats::xmlplist::to_xml;
use crate::ib::storyboard;
use crate::settings::ResolvedSettings;

/// A finished bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppBundle {
    /// The `.app` directory.
    pub path: PathBuf,
    /// The executable inside it.
    pub executable: PathBuf,
    /// The `Info.plist` inside it.
    pub info_plist: PathBuf,
}

/// Everything needed to assemble a bundle.
#[derive(Debug)]
pub struct BundleSpec<'a> {
    /// The linked executable.
    pub executable: &'a Path,
    /// Files and directories to place in the bundle.
    pub resources: &'a [crate::pbxproj::Resource],
    /// The build settings, with the name of the bundle and what its `Info.plist` has.
    pub settings: &'a ResolvedSettings,
    /// Directory to create the bundle in (normally the products directory).
    pub destination: &'a Path,
    /// The deployment target, which becomes `MinimumOSVersion`.
    pub minimum_os: Option<&'a str>,
    /// Files a copy-files phase embeds (frameworks, plug-ins).
    pub copy_files: &'a [crate::pbxproj::CopyFile],
}

/// Assemble the bundle and return what was written.
pub fn assemble(spec: &BundleSpec<'_>) -> io::Result<AppBundle> {
    let app_path = spec.destination.join(spec.settings.text("WRAPPER_NAME"));
    // Start clean: a stale bundle from an earlier build would otherwise keep
    // resources this build no longer produces.
    if app_path.exists() {
        clear(&app_path, crate::framework::is_framework(spec.settings))?;
    }
    fs::create_dir_all(&app_path)?;

    let executable = app_path.join(spec.settings.text("EXECUTABLE_NAME"));
    fs::copy(spec.executable, &executable)?;
    make_executable(&executable)?;

    let info_source = spec.settings.non_empty("INFOPLIST_FILE");
    let info_source = info_source.map(|it| Path::new(spec.settings.text("SRCROOT")).join(it));
    let module = spec.settings.non_empty("PRODUCT_MODULE_NAME");
    let (catalogs, others): (Vec<_>, Vec<_>) = spec
        .resources
        .iter()
        .partition(|resource| is_catalogue_compiled_here(resource));
    check_string_catalogues(spec.resources)?;
    let mut info = crate::infoplist::contents(spec.settings, spec.minimum_os)?;
    let mut taken: BTreeMap<PathBuf, &Path> = BTreeMap::new();
    for resource in others {
        let path = bundled_path(resource);
        let source = resource.source.as_path();
        if info_source.as_deref() == Some(source) || kind_of(source) == "swift" {
            eprintln!(
                "paron: warning: {}: this file is listed as a resource, and is not copied",
                source.display()
            );
            continue;
        }
        if let Some(other) = taken
            .insert(path.clone(), source)
            .filter(|it| *it != source)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "multiple files produce '{}' in the bundle: {} and {}",
                    path.display(),
                    other.display(),
                    source.display()
                ),
            ));
        }
        let copied = copy_resource(resource, &app_path, module, spec.minimum_os);
        let stem = path.file_stem().and_then(|stem| stem.to_str());
        match copied {
            // The app starts without it: see `set_launch_screen`.
            Err(error)
                if error.kind() == io::ErrorKind::Unsupported
                    && stem.is_some_and(|name| is_only_launch_screen(&info, name)) =>
            {
                eprintln!(
                    "paron: warning: {error}: the launch screen is left out, and code of the app \
                     that loads it by name fails"
                );
            }
            copied => copied?,
        }
    }
    let has_interface = spec.resources.iter().any(is_compiled_here);
    if let Some(warning) = storyboard::target_warning(spec.minimum_os).filter(|_| has_interface) {
        eprintln!("paron: warning: {warning}");
    }
    let catalogs: Vec<PathBuf> = catalogs
        .into_iter()
        .map(|resource| resource.source.clone())
        .collect();
    let assets = compile_asset_catalogs(&catalogs, spec, &app_path)?;

    copy_files(spec.copy_files, &app_path)?;
    check_uncompiled_resources(spec.resources)?;
    for source in icon_composer_files(spec.resources) {
        eprintln!(
            "paron: warning: {}: an Icon Composer file does not compile: the app has no icon from it",
            source.display()
        );
    }
    if !app_path.join("Assets.car").exists() {
        for warning in catalogue_colour_warnings(spec.resources)? {
            eprintln!("paron: warning: {warning}");
        }
    }

    let storyboards = shipped_storyboards(spec.resources);
    set_assets(&mut info, &assets);
    set_launch_screen(&mut info, &storyboards);
    if spec.settings.is_yes("GENERATE_PKGINFO_FILE") {
        let text = crate::infoplist::package_info(&info);
        fs::write(app_path.join("PkgInfo"), text)?;
    }
    let info_plist = app_path.join("Info.plist");
    fs::write(&info_plist, to_xml(&Plist::Dict(info)))?;

    Ok(AppBundle {
        path: app_path,
        executable,
        info_plist,
    })
}

/// Empty a bundle of an earlier build. The headers and the modules of a framework are new
/// already: its code was compiled with them.
fn clear(bundle: &Path, is_framework: bool) -> io::Result<()> {
    let is_new = |name: &std::ffi::OsStr| {
        let mut folders = crate::framework::FOR_COMPILERS.iter();
        is_framework && folders.any(|folder| name == *folder)
    };
    for entry in fs::read_dir(bundle)? {
        let entry = entry?;
        if is_new(&entry.file_name()) {
            continue;
        }
        if entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        } else {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// Do what the copy-files phases of a target ask. `root` is its bundle, or the folder of
/// a product that is not one.
pub fn copy_files(copies: &[crate::pbxproj::CopyFile], root: &Path) -> io::Result<()> {
    for copy in copies {
        let target = copy.target(root);
        fs::create_dir_all(root.join(&copy.destination))?;
        let copied = if copy.source.is_dir() {
            let is_left_out = |name: &std::ffi::OsStr| {
                let mut folders = crate::framework::FOR_COMPILERS.iter();
                NOT_COPIED.iter().any(|it| name == *it)
                    || copy.is_without_headers
                        && (folders.any(|folder| name == *folder)
                            || Path::new(name).extension().is_some_and(|it| it == "tbd"))
            };
            copy_tree_without(&copy.source, &target, &is_left_out)
        } else {
            fs::copy(&copy.source, &target).map(|_| ())
        };
        copied.map_err(|error| {
            io::Error::new(error.kind(), format!("{}: {error}", copy.source.display()))
        })?;
    }
    Ok(())
}

/// Seal a bundle the way a device expects: `_CodeSignature/CodeResources`, then
/// a code directory that also covers `Info.plist` and those resources.
///
/// Only ad-hoc signing is implemented, which is what a development install
/// accepts; a real identity needs the CMS blob, which comes later.
pub fn sign_bundle(
    bundle: &AppBundle,
    options: &crate::sign::SignOptions,
) -> io::Result<crate::sign::SignResult> {
    let executable_name = bundle
        .executable
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "bundle has no executable"))?;
    let identifier = crate::sign::bundle_identifier(&bundle.info_plist)
        .unwrap_or_else(|| format!("com.example.{}", executable_name.to_lowercase()));
    crate::sign::sign_bundle(&bundle.path, executable_name, &identifier, options)
}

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

/// The compiled storyboards a build actually ships, by stem.
fn shipped_storyboards(resources: &[crate::pbxproj::Resource]) -> Vec<String> {
    let shipped = resources.iter().filter(|it| !is_compiled_here(it));
    shipped
        .map(bundled_path)
        .filter(|path| kind_of(path) == "storyboardc")
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_string()))
        .collect()
}

/// Whether a key of an `Info.plist` names the launch screen, for all devices or for one
/// platform or kind of device, as in `UILaunchStoryboardName-iphoneos~ipad`.
fn is_launch_key(key: &str) -> bool {
    let (key, _) = key.split_once(['-', '~']).unwrap_or((key, ""));
    key == "UILaunchStoryboardName" || key == "UILaunchStoryboardFile"
}

/// Whether an app shows the storyboard or xib `name` while it starts, and does not name it
/// as its interface too, or in `UILaunchStoryboards`, which has a launch screen for each URL.
fn is_only_launch_screen(info: &PlistDict, name: &str) -> bool {
    fn is_interface(name: &str, key: &str, value: &Plist) -> bool {
        match value {
            Plist::Dict(dict) => {
                let mut entries = dict.entries().iter();
                entries.any(|(key, value)| is_interface(name, key, value))
            }
            Plist::Array(items) => items.iter().any(|item| is_interface(name, key, item)),
            // `UIMainStoryboardFile`, `NSMainNibFile` or `UISceneStoryboardFile`.
            value => {
                (key.contains("StoryboardFile") || key.contains("NibFile"))
                    && value.as_str_value() == Some(name)
            }
        }
    }
    let mut entries = info.entries().iter();
    let is_launch =
        entries.any(|(key, value)| is_launch_key(key) && value.as_str_value() == Some(name));
    let mut entries = info.entries().iter();
    is_launch && !entries.any(|(key, value)| !is_launch_key(key) && is_interface(name, key, value))
}

/// Point the launch at something that exists.
///
/// `UILaunchStoryboardName` names a compiled storyboard, and a plist naming a
/// missing one is a launch that fails. The modern, file-free form is a
/// `UILaunchScreen` dictionary, so that is what the bundle gets instead unless a
/// `.storyboardc` built elsewhere is among the resources. A launch storyboard
/// compiled here is not relied on: the system draws it outside the app, and that
/// has not been checked.
fn set_launch_screen(dict: &mut PlistDict, storyboards: &[String]) {
    let mut named = Vec::from_iter(dict.entries().iter().cloned());
    named.retain(|(key, _)| is_launch_key(key));
    for (key, value) in named {
        let Plist::String(name) = value else {
            continue;
        };
        if storyboards.iter().any(|stem| stem == &name) {
            continue;
        }
        if !name.is_empty() {
            eprintln!(
                "paron: warning: the launch screen '{name}' is not used: the app starts with an \
                 empty one"
            );
        }
        dict.entries_mut().retain(|(k, _)| *k != key);
        if dict.get("UILaunchScreen").is_none() {
            dict.insert(
                "UILaunchScreen",
                Plist::Dict(PlistDict::from_entries(Vec::new())),
            );
        }
    }
}

/// Compile the asset catalogues of a target into `app`.
fn compile_asset_catalogs(
    catalogs: &[PathBuf],
    spec: &BundleSpec<'_>,
    app: &Path,
) -> io::Result<Compiled> {
    let car = app.join("Assets.car");
    let options = catalog::Options {
        app_icon: spec
            .settings
            .non_empty("ASSETCATALOG_COMPILER_APPICON_NAME"),
        accent_color: spec
            .settings
            .non_empty("ASSETCATALOG_COMPILER_GLOBAL_ACCENT_COLOR_NAME"),
        widget_background_color: spec
            .settings
            .non_empty("ASSETCATALOG_COMPILER_WIDGET_BACKGROUND_COLOR_NAME"),
        // The check of the settings warned of another value.
        icon_files: catalog::IconFiles::read(
            spec.settings
                .non_empty("ASSETCATALOG_COMPILER_STANDALONE_ICON_BEHAVIOR"),
        )
        .unwrap_or_default(),
        minimum_os: spec.minimum_os,
        // One that a Mac compiled is already in place, and an app reads only one.
        loose: car.exists(),
    };
    let compiled = catalog::compile(catalogs, options)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    for warning in &compiled.warnings {
        eprintln!("paron: warning: {warning}");
    }
    if let Some(bytes) = &compiled.car {
        fs::write(car, bytes)?;
    }
    for (name, source) in &compiled.loose {
        let target = app.join(name);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(source, target)?;
    }
    Ok(compiled)
}

/// Name the app's icon and its colours, unless the plist already does.
pub(crate) fn set_assets(dict: &mut PlistDict, assets: &Compiled) {
    if let Some(icon) = &assets.icon {
        set_icon(dict, icon);
    }
    for (key, color) in [
        ("NSAccentColorName", &assets.accent_color),
        (
            "NSWidgetBackgroundColorName",
            &assets.widget_background_color,
        ),
    ] {
        if let Some(color) = color.as_ref().filter(|_| dict.get(key).is_none()) {
            set_string(dict, key, color);
        }
    }
}

/// `CFBundleIconName` is the icon in `Assets.car`. `CFBundleIconFiles` are loose
/// files by the start of their names: `AppIcon60x60` finds `AppIcon60x60@2x.png`.
fn set_icon(dict: &mut PlistDict, icon: &AppIcon) {
    let mut pad_files = [icon.files.as_slice(), &icon.pad_files].concat();
    pad_files.sort();
    pad_files.dedup();
    for (key, files) in [
        ("CFBundleIcons", &icon.files),
        ("CFBundleIcons~ipad", &pad_files),
    ] {
        let mut primary = PlistDict::from_entries(Vec::new());
        if !files.is_empty() {
            let files = files.iter().cloned().map(Plist::String).collect();
            primary.insert("CFBundleIconFiles", Plist::Array(files));
        }
        if let Some(name) = &icon.name {
            set_string(&mut primary, "CFBundleIconName", name);
        }
        // The plist may have only alternate icons.
        let mut icons = match dict.get(key) {
            Some(Plist::Dict(icons)) => icons.clone(),
            _ => PlistDict::from_entries(Vec::new()),
        };
        if icons.get("CFBundlePrimaryIcon").is_none() {
            icons.insert("CFBundlePrimaryIcon", Plist::Dict(primary));
            dict.insert(key, Plist::Dict(icons));
        }
    }
}

fn set_string(dict: &mut PlistDict, key: &str, value: &str) {
    dict.insert(key, Plist::String(value.to_string()));
}

/// The ending of a file name in small letters: the disk can have it in another case than
/// the project, and the type of the file is the same.
pub(crate) fn kind_of(path: &Path) -> String {
    let extension = path.extension().unwrap_or_default();
    extension.to_string_lossy().to_ascii_lowercase()
}

/// Where a resource lands in the bundle, relative to its root.
///
/// An interface file ships under its compiled name, in the `.lproj` the source
/// belongs to. The two kinds that become several files, `.xcassets` and
/// `.xcstrings`, are not covered: they have no one path.
pub(crate) fn bundled_path(resource: &crate::pbxproj::Resource) -> PathBuf {
    let path = match &resource.destination {
        Some(relative) => PathBuf::from(relative),
        None => PathBuf::from(resource.source.file_name().unwrap_or_default()),
    };
    match kind_of(&path).as_str() {
        "storyboard" => path.with_extension("storyboardc"),
        "xib" => path.with_extension("nib"),
        "xcassets" if compiled_counterpart(&resource.source).is_some() => {
            path.with_file_name("Assets.car")
        }
        _ => path,
    }
}

/// A line for each kind of resource that compiles here and is not fully supported yet.
/// One that a Mac compiled does not count.
pub fn experimental(resources: &[crate::pbxproj::Resource]) -> Vec<&'static str> {
    let has_interface = resources.iter().any(is_compiled_here);
    let has_catalogue = resources.iter().any(is_catalogue_compiled_here);
    [
        (
            has_interface,
            "support for storyboards and xibs is experimental",
        ),
        (
            has_catalogue,
            "support for asset catalogues is experimental",
        ),
    ]
    .into_iter()
    .filter_map(|(is_used, line)| is_used.then_some(line))
    .collect()
}

/// Whether a resource is an asset catalogue, without its compiled form beside it.
fn is_catalogue_compiled_here(resource: &crate::pbxproj::Resource) -> bool {
    kind_of(&resource.source) == "xcassets" && compiled_counterpart(&resource.source).is_none()
}

/// Whether a resource is a storyboard or a xib, without its compiled form beside it.
fn is_compiled_here(resource: &crate::pbxproj::Resource) -> bool {
    matches!(kind_of(&resource.source).as_str(), "storyboard" | "xib")
        && compiled_counterpart(&resource.source).is_none()
}

fn copy_resource(
    resource: &crate::pbxproj::Resource,
    destination: &Path,
    module: Option<&str>,
    minimum_os: Option<&str>,
) -> io::Result<()> {
    // Ship the compiled form when the build host produced one beside the source:
    // the source catalogue is not what an app reads.
    let source = compiled_counterpart(&resource.source).unwrap_or_else(|| resource.source.clone());
    let source = source.as_path();
    // A storyboard compiles into a `.storyboardc` — an `Info.plist` and a nib per
    // scene — which is what the system loads. A compiled one beside the source
    // wins, since that is where a Mac-built artefact lands.
    if is_compiled_here(resource) {
        let target = destination.join(bundled_path(resource));
        compile_storyboard(&resource.source, &target, module, minimum_os)?;
        return Ok(());
    }
    // A string catalogue compiles: one `.strings` per language, in that
    // language's `.lproj`.
    if kind_of(&resource.source) == "xcstrings" {
        compile_string_catalogue(resource, destination)?;
        return Ok(());
    }
    let target = destination.join(bundled_path(resource));
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    if kind_of(source) == "scnassets" {
        eprintln!(
            "paron: warning: {}: the scenes in it are copied as they are: iOS cannot read a \
             `.dae` file",
            source.display()
        );
    }
    if source.is_dir() {
        copy_tree(source, &target, NOT_COPIED)?;
    } else {
        fs::copy(source, &target)?;
    }
    Ok(())
}

/// Compile a `.storyboard` or a `.xib` into `target`. `module` is the Swift module
/// of the target the document belongs to, and `minimum_os` its deployment target.
pub(crate) fn compile_storyboard(
    source: &Path,
    target: &Path,
    module: Option<&str>,
    minimum_os: Option<&str>,
) -> io::Result<()> {
    let text = fs::read_to_string(source)?;
    let invalid = |error: String| {
        let message = format!("{}: {error}", source.display());
        io::Error::new(io::ErrorKind::InvalidData, message)
    };
    let document = crate::formats::xml::parse(&text).map_err(invalid)?;
    storyboard::check_target(minimum_os).map_err(invalid)?;
    let stem = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Main");
    let is_base = storyboard::is_base(source, target);
    let options = storyboard::Options {
        module,
        is_base,
        minimum_os,
    };
    let compiled = storyboard::compile_for(&document, stem, options).map_err(|error| {
        io::Error::new(
            io::ErrorKind::Unsupported,
            format!("{}: {error}", source.display()),
        )
    })?;
    for warning in storyboard::warnings(&document, is_base) {
        eprintln!("paron: warning: {}: {warning}", source.display());
    }
    write_interface(&compiled, target)
}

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

/// The `.icon` folders of Icon Composer, from which `actool` makes an app icon.
fn icon_composer_files(resources: &[crate::pbxproj::Resource]) -> Vec<&Path> {
    let sources = resources.iter().map(|resource| resource.source.as_path());
    sources
        .filter(|source| kind_of(source) == "icon" && source.join("icon.json").is_file())
        .collect()
}

/// A warning for each interface file that uses colours of an asset catalogue, for an app
/// without an `Assets.car`. The program then takes the copy in the interface file, and
/// that is only the colour for light mode.
fn catalogue_colour_warnings(resources: &[crate::pbxproj::Resource]) -> io::Result<Vec<String>> {
    let mut warnings = Vec::new();
    for resource in resources {
        let source = &resource.source;
        if !source.is_file() || !matches!(kind_of(source).as_str(), "storyboard" | "xib") {
            continue;
        }
        // One that does not parse has stopped the build, or ships compiled.
        let Ok(document) = crate::formats::xml::parse(&fs::read_to_string(source)?) else {
            continue;
        };
        let names: Vec<_> = document
            .child("resources")
            .into_iter()
            .flat_map(|resources| resources.children_named("namedColor"))
            .filter_map(|colour| colour.attribute("name"))
            .collect();
        if !names.is_empty() {
            warnings.push(format!(
                "{}: the app has no Assets.car, so these colours of an asset catalogue have \
                 their light mode look in dark mode too: {}",
                source.display(),
                names.join(", ")
            ));
        }
    }
    Ok(warnings)
}

/// Refuse a string catalogue whose table another file makes too: one would replace the
/// other in the app. Xcode has the same error.
fn check_string_catalogues(resources: &[crate::pbxproj::Resource]) -> io::Result<()> {
    let is = |resource: &crate::pbxproj::Resource, kinds: &[&str]| {
        kinds.contains(&kind_of(&resource.source).as_str())
    };
    let table = |resource| bundled_path(resource).file_stem().map(OsStr::to_os_string);
    for catalogue in resources.iter().filter(|it| is(it, &["xcstrings"])) {
        let mut others = resources.iter().filter(|it| {
            it.source != catalogue.source
                && table(it) == table(catalogue)
                && is(it, &["strings", "stringsdict", "xcstrings"])
        });
        if let Some(other) = others.next() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "{} cannot be in the bundle with another table of the same name: {}",
                    catalogue.source.display(),
                    other.source.display()
                ),
            ));
        }
    }
    Ok(())
}

/// Compile a `.xcstrings` into the `.strings` files the system reads.
///
/// The table is named after the file in the project: `Localizable.xcstrings` becomes
/// `Localizable.strings` in each language's `.lproj`.
fn compile_string_catalogue(
    resource: &crate::pbxproj::Resource,
    destination: &Path,
) -> io::Result<()> {
    let source = &resource.source;
    let text = fs::read_to_string(source)?;
    let table = bundled_path(resource);
    let table = table
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Localizable");
    let compiled = crate::xcstrings::compile(&text, table, &[]).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{}: {error}", source.display()),
        )
    })?;
    for file in compiled {
        let target = destination.join(&file.path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&target, file.contents)?;
    }
    Ok(())
}

/// The tool that a resource needs and that `paron` does not have, with what it produces.
pub fn uncompiled_kind(name: &str) -> Option<&'static str> {
    match filetype::rule(filetype::type_of(Path::new(name))) {
        Rule::Missing(tool) => Some(tool),
        _ => None,
    }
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

/// Refuse to ship resources that need a compiler we do not have.
///
/// Copying them produces a bundle that installs and then finds nothing — a
/// controller asked for by name has no nib to load. (A launch storyboard no longer
/// stops a launch: `set_launch_screen` gives the plist the file-free form.) The
/// build stops with the file named; `PARON_COPY_UNCOMPILED_RESOURCES=1` copies them
/// anyway.
fn check_uncompiled_resources(resources: &[crate::pbxproj::Resource]) -> io::Result<()> {
    let copy_anyway = std::env::var_os("PARON_COPY_UNCOMPILED_RESOURCES").is_some();
    let mut offenders: Vec<String> = Vec::new();
    for resource in resources {
        let name = resource
            .source
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if let Some(what) = uncompiled_kind(name) {
            // A compiled artefact beside the source means someone already ran the
            // compiler — on a Mac, or in CI. That is the workflow this project
            // supports, so it is not an error.
            if compiled_counterpart(&resource.source).is_some() {
                continue;
            }
            offenders.push(format!("  {} — needs {what}", resource.source.display()));
        }
    }
    if offenders.is_empty() || copy_anyway {
        return Ok(());
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        format!(
            "these resources need a compiler that is not implemented:
{}
\
             set PARON_COPY_UNCOMPILED_RESOURCES=1 to copy them uncompiled",
            offenders.join(
                "
"
            )
        ),
    ))
}

/// Files of Finder and of version control, which Xcode leaves out of a folder that it
/// copies.
const NOT_COPIED: &[&str] = &[".DS_Store", ".git", ".hg", ".svn", "CVS"];

/// Copy a directory without the files of some names, keeping the symbolic links inside it
/// as links.
pub(crate) fn copy_tree(source: &Path, destination: &Path, left_out: &[&str]) -> io::Result<()> {
    copy_tree_without(source, destination, &|name| {
        left_out.iter().any(|it| name == *it)
    })
}

/// [`copy_tree`] without the files and folders that `is_left_out` names.
fn copy_tree_without(
    source: &Path,
    destination: &Path,
    is_left_out: &dyn Fn(&std::ffi::OsStr) -> bool,
) -> io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        if is_left_out(&entry.file_name()) {
            continue;
        }
        let path = entry.path();
        let target = destination.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree_without(&path, &target, is_left_out)?;
        } else if kind.is_symlink() {
            symlink(&fs::read_link(&path)?, &target)?;
        } else {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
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

#[cfg(unix)]
fn make_executable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = fs::metadata(path)?.permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions)
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("paron_package_{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn with_settings(pairs: &[(&str, &str)]) -> ResolvedSettings {
        let pairs = pairs
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()));
        ResolvedSettings {
            settings: pairs.collect(),
            ..ResolvedSettings::default()
        }
    }

    /// The settings of an app. Its `Info.plist` is a file, or is made from the settings.
    fn app(name: &str, info: Option<&Path>, more: &[(&str, &str)]) -> ResolvedSettings {
        let info = info.map(|path| path.to_string_lossy().into_owned());
        let wrapper = format!("{name}.app");
        let mut settings = with_settings(&[
            ("PRODUCT_NAME", name),
            ("EXECUTABLE_NAME", name),
            ("WRAPPER_NAME", &wrapper),
            ("PRODUCT_BUNDLE_PACKAGE_TYPE", "APPL"),
            ("PLATFORM_NAME", "iphoneos"),
            ("TARGETED_DEVICE_FAMILY", "1"),
            ("INFOPLIST_FILE", info.as_deref().unwrap_or_default()),
            (
                "GENERATE_INFOPLIST_FILE",
                if info.is_some() { "NO" } else { "YES" },
            ),
        ]);
        settings.settings.extend(with_settings(more).settings);
        settings
    }

    fn fake_executable(dir: &Path) -> PathBuf {
        let path = dir.join("binary");
        fs::write(&path, b"\xcf\xfa\xed\xfe fake mach-o").unwrap();
        path
    }

    #[test]
    fn a_storyboard_finds_its_classes_in_the_module_being_built() {
        // The document still names the module the target had when it was drawn.
        let bundle = temp_dir("storyboard_module");
        copy_resource(
            &crate::pbxproj::Resource {
                source: crate::test_fixtures::fixture("StoryboardSample/Scenes.storyboard"),
                destination: None,
            },
            &bundle,
            Some("SceneApp"),
            None,
        )
        .expect("compiles");
        let nib = bundle.join("Scenes.storyboardc/UIViewController-HOM-01.nib");
        let nib = crate::ib::nib::Nib::parse(&std::fs::read(nib).unwrap()).expect("a readable nib");
        let class = crate::ib::nib::Value::Bytes(b"_TtC8SceneApp14HomeController".to_vec());
        assert!(nib.values.iter().any(|attribute| attribute.value == class));
    }

    #[test]
    fn a_catalogue_colour_without_a_catalogue_gives_a_warning() {
        let warnings = |name: &str| {
            catalogue_colour_warnings(&[crate::pbxproj::Resource {
                source: crate::test_fixtures::fixture(name),
                destination: None,
            }])
            .expect("reads")
        };
        let colours = warnings("StoryboardSample/Colours.storyboard");
        assert_eq!(colours.len(), 1);
        assert!(colours[0].contains("displayP3 steps"), "{colours:?}");
        assert!(warnings("StoryboardSample/Settings.storyboard").is_empty());
        assert!(warnings("AssetsSample/Sources/Assets.xcassets").is_empty());
    }

    #[test]
    fn a_xib_compiles_into_a_nib_file() {
        let bundle = temp_dir("xib");
        copy_resource(
            &crate::pbxproj::Resource {
                source: crate::test_fixtures::fixture("StoryboardSample/View.xib"),
                destination: None,
            },
            &bundle,
            None,
            None,
        )
        .expect("compiles");

        let nib = bundle.join("View.nib");
        assert!(nib.is_file(), "a xib should compile to one .nib file");
        let parsed =
            crate::ib::nib::Nib::parse(&std::fs::read(&nib).unwrap()).expect("a readable nib");
        assert!(parsed.classes.iter().any(|entry| entry.name == "UIView"));
        // The source is not shipped: an app cannot read a xib.
        assert!(!bundle.join("View.xib").exists());
    }

    #[test]
    fn a_string_catalogue_compiles_into_language_directories() {
        let dir = temp_dir("strings");
        let source = dir.join("Localizable.xcstrings");
        fs::write(
            &source,
            r#"{"sourceLanguage":"en","strings":{
                 "Hello":{"localizations":{
                   "en":{"stringUnit":{"state":"translated","value":"Hello"}},
                   "de":{"stringUnit":{"state":"translated","value":"Hallo"}}}}}}"#,
        )
        .unwrap();
        let bundle = dir.join("bundle");
        fs::create_dir_all(&bundle).unwrap();

        copy_resource(
            &crate::pbxproj::Resource {
                source: source.clone(),
                destination: None,
            },
            &bundle,
            None,
            None,
        )
        .expect("compiles");

        for (language, value) in [("en", "Hello"), ("de", "Hallo")] {
            let path = bundle.join(format!("{language}.lproj/Localizable.strings"));
            assert!(path.is_file(), "no {}", path.display());
            let text = fs::read_to_string(&path).unwrap();
            assert!(
                text.contains(&format!("\"Hello\" = \"{value}\";")),
                "{text}"
            );
        }
        // The catalogue itself is not shipped: it is a source, not a resource.
        assert!(!bundle.join("Localizable.xcstrings").exists());
    }

    #[test]
    fn a_compiled_file_has_the_name_of_the_project() {
        // Xcode 27.2 makes `Greeting.strings` of the file `greeting.xcstrings` on the disk.
        let dir = temp_dir("compiled-name");
        let resource = |source: &str, name: &str| crate::pbxproj::Resource {
            source: dir.join(source),
            destination: Some(name.to_string()),
        };
        let text = r#"{"strings": {"Hi": {"localizations": {
            "de": {"stringUnit": {"state": "translated", "value": "Hallo"}}}}}}"#;
        fs::write(dir.join("greeting.xcstrings"), text).unwrap();
        let catalogue = resource("greeting.xcstrings", "Greeting.xcstrings");
        let bundle = dir.join("bundle");
        copy_resource(&catalogue, &bundle, None, None).expect("compiles");
        let tables: Vec<_> = fs::read_dir(bundle.join("de.lproj")).unwrap().collect();
        assert_eq!(tables[0].as_ref().unwrap().file_name(), "Greeting.strings");
        for folder in ["Main.storyboardc", "View.nib"] {
            fs::create_dir_all(dir.join(folder)).unwrap();
        }
        for (source, name, place) in [
            ("Main.storyboard", "main.storyboard", "main.storyboardc"),
            ("Main.STORYBOARD", "main.storyboard", "main.storyboardc"),
            ("View.xib", "View.XIB", "View.nib"),
        ] {
            let compiled = resource(source, name);
            assert_eq!(bundled_path(&compiled), Path::new(place));
            assert!(!is_compiled_here(&compiled));
        }
        let launch = resource("Main.storyboard", "main.storyboard");
        assert_eq!(shipped_storyboards(&[launch]), ["main"]);
        // The ending can be in another case too.
        fs::write(dir.join("other.XCSTRINGS"), text).unwrap();
        let catalogue = resource("other.XCSTRINGS", "Other.xcstrings");
        copy_resource(&catalogue, &bundle, None, None).expect("compiles");
        assert!(bundle.join("de.lproj/Other.strings").is_file());
        assert!(!bundle.join("Other.xcstrings").exists());
    }

    #[test]
    fn a_launch_storyboard_that_does_not_ship_becomes_a_launch_screen() {
        let dir = temp_dir("launch_screen");
        let info = dir.join("Info.plist");
        fs::write(
            &info,
            "<?xml version=\"1.0\"?>\n<plist version=\"1.0\">\n<dict>\n\
             <key>CFBundleIdentifier</key><string>com.example.launch</string>\n\
             <key>UILaunchStoryboardName</key><string>LaunchScreen</string>\n\
             </dict>\n</plist>\n",
        )
        .unwrap();
        let exe = fake_executable(&dir);
        let products = dir.join("products");
        fs::create_dir_all(&products).unwrap();
        let bundle = assemble(&BundleSpec {
            executable: &exe,
            resources: &[],
            settings: &app("Launching", Some(&info), &[]),
            destination: &products,
            minimum_os: Some("17.0"),
            copy_files: &[],
        })
        .unwrap();
        let plist = fs::read_to_string(&bundle.info_plist).unwrap();
        assert!(
            !plist.contains("UILaunchStoryboardName"),
            "the plist still names a storyboard that is not there: {plist}"
        );
        assert!(
            plist.contains("UILaunchScreen"),
            "no launch screen: {plist}"
        );
    }

    #[test]
    fn a_localised_interface_file_compiles_into_its_language_directory() {
        use crate::ib::nib::Nib;

        let bundle = temp_dir("localised_interface");
        for (source, language) in [
            ("Main.storyboard", "Base"),
            ("Main.storyboard", "nl"),
            ("View.xib", "Base"),
        ] {
            copy_resource(
                &crate::pbxproj::Resource {
                    source: crate::test_fixtures::fixture(format!("StoryboardSample/{source}")),
                    destination: Some(format!("{language}.lproj/{source}")),
                },
                &bundle,
                None,
                None,
            )
            .expect("compiles");
        }
        for shipped in [
            "Base.lproj/Main.storyboardc/Info.plist",
            "nl.lproj/Main.storyboardc/Info.plist",
            "Base.lproj/View.nib",
        ] {
            assert!(bundle.join(shipped).is_file(), "{shipped} is missing");
        }
        assert!(!bundle.join("Main.storyboardc").exists());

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
        copy_tree(&source, &dir.join("copy"), &[]).expect("copies");
        assert_eq!(
            fs::read_link(dir.join("copy/Versions/Current")).unwrap(),
            Path::new("A")
        );
    }

    #[test]
    fn a_copied_directory_has_no_files_of_version_control() {
        let dir = temp_dir("copy_git");
        let source = dir.join("source");
        for file in [
            "a.txt",
            ".DS_Store",
            ".git/HEAD",
            "sub/CVS/Root",
            "sub/.hidden",
        ] {
            let path = source.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "x").unwrap();
        }
        let resource = crate::pbxproj::Resource {
            source,
            destination: None,
        };
        copy_resource(&resource, &dir.join("app"), None, None).expect("copies");
        let copy = dir.join("app/source");
        assert!(copy.join("a.txt").is_file() && copy.join("sub/.hidden").is_file());
        for left_out in [".DS_Store", ".git", "sub/CVS"] {
            assert!(!copy.join(left_out).exists(), "{left_out}");
        }
    }

    #[test]
    fn a_compiled_interface_file_ships_under_its_compiled_name() {
        let dir = temp_dir("compiled_counterparts");
        let out = dir.join("out");
        let base = dir.join("Base.lproj");
        fs::create_dir_all(base.join("Main.storyboardc")).unwrap();
        fs::write(base.join("Main.storyboardc/Info.plist"), "x").unwrap();
        fs::write(base.join("View.nib"), "x").unwrap();
        for source in ["Main.storyboard", "View.xib"] {
            copy_resource(
                &crate::pbxproj::Resource {
                    source: base.join(source),
                    destination: Some(format!("Base.lproj/{source}")),
                },
                &out,
                None,
                None,
            )
            .unwrap();
        }
        assert!(out.join("Base.lproj/Main.storyboardc/Info.plist").is_file());
        assert!(out.join("Base.lproj/View.nib").is_file());
        assert!(!out.join("Base.lproj/Main.storyboard").exists());
    }

    #[test]
    fn a_storyboard_is_compiled_for_the_deployment_target() {
        let dir = temp_dir("storyboard_target");
        let source = crate::test_fixtures::fixture("StoryboardSample/Sizes.storyboard");
        let document = fs::read_to_string(&source).unwrap();
        let document = crate::formats::xml::parse(&document).unwrap();
        let mut nibs = Vec::new();
        for target in ["16.0", "17.0"] {
            let bundle = assemble(&BundleSpec {
                executable: &fake_executable(&dir),
                resources: &[crate::pbxproj::Resource {
                    source: source.clone(),
                    destination: None,
                }],
                settings: &app("Sizes", None, &[]),
                destination: &dir.join(target),
                minimum_os: Some(target),
                copy_files: &[],
            })
            .expect("assembles");
            let name = "Root-C-view-ROO-V.nib";
            let options = storyboard::Options {
                minimum_os: Some(target),
                ..storyboard::Options::default()
            };
            let compiled = storyboard::compile_for(&document, "Sizes", options).unwrap();
            let expected = compiled.files.into_iter().find(|file| file.name == name);
            let nib = fs::read(bundle.path.join("Sizes.storyboardc").join(name)).unwrap();
            assert_eq!(nib, expected.unwrap().bytes, "{target}");
            nibs.push(nib);
        }
        assert_ne!(nibs[0], nibs[1]);
    }

    #[test]
    fn a_binary_info_plist_is_read() {
        let dir = temp_dir("binary_info");
        let source = crate::test_fixtures::fixture("Plists/sample-binary.plist");
        let bundle = assemble(&BundleSpec {
            executable: &fake_executable(&dir),
            resources: &[],
            settings: &app("Binary", Some(&source), &[]),
            destination: &dir,
            minimum_os: Some("17.0"),
            copy_files: &[],
        })
        .expect("assembles");
        let plist = fs::read_to_string(&bundle.info_plist).unwrap();
        assert!(plist.contains("a value"), "got {plist}");
    }

    #[test]
    fn a_launch_screen_that_does_not_compile_is_left_out() {
        let dir = temp_dir("launch-refused");
        let launch = dir.join("LaunchScreen.storyboard");
        let refused = "<document initialViewController=\"b\"><scenes><scene sceneID=\"a\">\
                       <objects><viewController id=\"b\"><layoutGuides/></viewController>\
                       </objects></scene></scenes></document>";
        fs::write(&launch, refused).unwrap();
        let resources = [launch.clone()];
        let named = "<key>UILaunchStoryboardName</key><string>LaunchScreen</string>\
                     <key>UILaunchStoryboardName~ipad</key><string>LaunchScreen</string>\
                     <key>UILaunchStoryboardName-iphoneos~ipad</key><string>LaunchScreen</string>";

        let (app, info) = assemble_with(&dir, &resources, named);
        assert!(!app.join("LaunchScreen.storyboardc").exists());
        assert!(!info.keys().iter().any(|key| is_launch_key(key)));
        assert!(info.get("UILaunchScreen").is_some());

        // The app needs one that it also starts with.
        let main = "<key>UIMainStoryboardFile</key><string>LaunchScreen</string>";
        let scene = "<key>UIApplicationSceneManifest</key><dict><key>Any</key><array><dict>\
                     <key>UISceneStoryboardFile</key><string>LaunchScreen</string>\
                     </dict></array></dict>";
        let for_url = "<key>UILaunchStoryboards</key><dict><key>Any</key><array><dict>\
                       <key>UILaunchStoryboardFile</key><string>LaunchScreen</string>\
                       </dict></array></dict>";
        for other in [main, scene, for_url, ""] {
            let used = if other.is_empty() {
                ""
            } else {
                &format!("{named}{other}")
            };
            let error = try_to_assemble(&dir, &resources, used).unwrap_err();
            assert!(
                error.to_string().contains("is not supported yet"),
                "got {error}"
            );
        }
        // The build is wrong here, and not the storyboard.
        let target = dir.join("LaunchScreen.storyboardc");
        let error = compile_storyboard(&launch, &target, None, Some("17.x")).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData, "got {error}");
        // A damaged file stops Xcode too.
        for damaged in ["<document>", "<document/><extra/>", "<document a=\"<\"/>"] {
            fs::write(&launch, damaged).unwrap();
            try_to_assemble(&dir, &resources, named).unwrap_err();
        }
    }

    #[test]
    fn a_shipped_launch_storyboard_keeps_its_plist_entry() {
        // When a compiled storyboard is present the plist is left alone.
        let dir = temp_dir("launch_kept");
        let storyboardc = dir.join("LaunchScreen.storyboardc");
        fs::create_dir_all(&storyboardc).unwrap();
        let info = dir.join("Info.plist");
        fs::write(
            &info,
            "<?xml version=\"1.0\"?>\n<plist version=\"1.0\">\n<dict>\n\
             <key>CFBundleIdentifier</key><string>com.example.launch</string>\n\
             <key>UILaunchStoryboardName</key><string>LaunchScreen</string>\n\
             </dict>\n</plist>\n",
        )
        .unwrap();
        let exe = fake_executable(&dir);
        let products = dir.join("products");
        fs::create_dir_all(&products).unwrap();
        let bundle = assemble(&BundleSpec {
            executable: &exe,
            resources: &[crate::pbxproj::Resource {
                source: storyboardc,
                destination: None,
            }],
            settings: &app("Kept", Some(&info), &[]),
            destination: &products,
            minimum_os: Some("17.0"),
            copy_files: &[],
        })
        .unwrap();
        let plist = fs::read_to_string(&bundle.info_plist).unwrap();
        assert!(plist.contains("UILaunchStoryboardName"), "got {plist}");
        assert!(!plist.contains("UILaunchScreen"));
    }

    #[test]
    fn a_swift_info_plist_gets_a_principal_class_that_exists() {
        // The crash this prevents: the plist names
        // `$(PRODUCT_MODULE_NAME).AppDelegate` and the module name has to
        // resolve, or UIKit cannot instantiate the delegate and the app aborts
        // in UIApplicationMain.
        let dir = temp_dir("principal_class");
        let info = dir.join("Info.plist");
        fs::write(
            &info,
            "<?xml version=\"1.0\"?>\n<plist version=\"1.0\">\n<dict>\n\
             <key>CFBundleIdentifier</key><string>com.example.swift</string>\n\
             <key>NSPrincipalClass</key><string>$(PRODUCT_MODULE_NAME).AppDelegate</string>\n\
             </dict>\n</plist>\n",
        )
        .unwrap();
        let exe = fake_executable(&dir);
        let products = dir.join("products");
        fs::create_dir_all(&products).unwrap();
        let bundle = assemble(&BundleSpec {
            executable: &exe,
            resources: &[],
            settings: &app("My App", Some(&info), &[("PRODUCT_MODULE_NAME", "My_App")]),
            destination: &products,
            minimum_os: Some("17.0"),
            copy_files: &[],
        })
        .unwrap();
        let plist = fs::read_to_string(&bundle.info_plist).unwrap();
        assert!(
            plist.contains("<string>My_App.AppDelegate</string>"),
            "the module name was not expanded: {plist}"
        );
        assert!(
            !plist.contains("$("),
            "something is left unexpanded: {plist}"
        );
    }

    /// Assemble an app from `resources` in `dir`, with `info` in its `Info.plist`.
    fn assemble_with(dir: &Path, resources: &[PathBuf], info: &str) -> (PathBuf, PlistDict) {
        let bundle = try_to_assemble(dir, resources, info).unwrap();
        let plist = fs::read(&bundle.info_plist).unwrap();
        match crate::formats::plist::parse_any(&plist).unwrap() {
            Plist::Dict(dict) => (bundle.path, dict),
            other => panic!("{other:?}"),
        }
    }

    fn try_to_assemble(dir: &Path, resources: &[PathBuf], info: &str) -> io::Result<AppBundle> {
        let plist = dir.join("Info.plist");
        let text = format!("<plist version=\"1.0\"><dict>{info}</dict></plist>");
        fs::write(&plist, text).unwrap();
        let resources: Vec<_> = resources
            .iter()
            .map(|source| crate::pbxproj::Resource {
                source: source.clone(),
                destination: None,
            })
            .collect();
        assemble(&BundleSpec {
            executable: &fake_executable(dir),
            resources: &resources,
            settings: &app(
                "Icons",
                Some(&plist),
                &[("ASSETCATALOG_COMPILER_APPICON_NAME", "AppIcon")],
            ),
            destination: &dir.join("products"),
            minimum_os: Some("17.0"),
            copy_files: &[],
        })
    }

    #[test]
    fn a_string_catalogue_beside_strings_of_its_name_is_refused() {
        let dir = temp_dir("one-table");
        let paths =
            |names: &[&str]| -> Vec<PathBuf> { names.iter().map(|name| dir.join(name)).collect() };
        for path in paths(&["mul.lproj", "nl.lproj"]) {
            fs::create_dir_all(path).unwrap();
        }
        let unit = "{\"stringUnit\": {\"value\": \"Hallo\"}}";
        let catalogue =
            format!("{{\"strings\": {{\"A.text\": {{\"localizations\": {{\"nl\": {unit}}}}}}}}}");
        fs::write(dir.join("mul.lproj/Main.xcstrings"), catalogue).unwrap();
        for name in ["Main.strings", "Other.strings"] {
            fs::write(dir.join("nl.lproj").join(name), "").unwrap();
        }

        let both = paths(&["nl.lproj/Main.strings", "mul.lproj/Main.xcstrings"]);
        let error = try_to_assemble(&dir, &both, "").unwrap_err().to_string();
        assert!(error.contains("another table of the same name"), "{error}");
        let apart = paths(&["nl.lproj/Other.strings", "mul.lproj/Main.xcstrings"]);
        try_to_assemble(&dir, &apart, "").expect("two tables");
    }

    #[test]
    fn two_resources_with_one_place_are_refused() {
        let dir = temp_dir("one-place");
        let paths = ["a/note.txt", "b/note.txt"].map(|name| dir.join(name));
        for path in &paths {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        let error = try_to_assemble(&dir, &paths, "").unwrap_err().to_string();
        assert!(
            error.starts_with("multiple files produce 'note.txt'"),
            "{error}"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn code_and_the_plist_itself_are_not_resources() {
        let dir = temp_dir("not-resources");
        let code = dir.join("App.swift");
        fs::write(&code, "").unwrap();
        let plist = dir.join("Info.plist");
        let (bundle, info) = assemble_with(&dir, &[code, plist], "<key>A</key><string>B</string>");
        assert!(!bundle.join("App.swift").exists());
        assert_eq!(info.get("A").and_then(Plist::as_str_value), Some("B"));
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A catalogue with an icon for the home screens of iPhone and iPad.
    fn icon_catalog(dir: &Path) -> PathBuf {
        let set = dir.join("Assets.xcassets/AppIcon.appiconset");
        fs::create_dir_all(&set).unwrap();
        fs::write(
            set.join("Contents.json"),
            r#"{"images":[
                 {"filename":"i.png","idiom":"iphone","scale":"2x","size":"60x60"},
                 {"filename":"i.png","idiom":"iphone","scale":"3x","size":"60x60"},
                 {"filename":"i.png","idiom":"ipad","scale":"2x","size":"76x76"}]}"#,
        )
        .unwrap();
        let image = "AssetsSample/Sources/Assets.xcassets/Sample.imageset/sample.png";
        fs::copy(crate::test_fixtures::fixture(image), set.join("i.png")).unwrap();
        dir.join("Assets.xcassets")
    }

    fn primary_icon(info: &PlistDict, key: &str) -> Plist {
        info.get(key)
            .and_then(|icons| match icons {
                Plist::Dict(icons) => icons.get("CFBundlePrimaryIcon").cloned(),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no {key} in {info:?}"))
    }

    #[test]
    fn an_app_icon_is_in_the_catalogue_and_in_the_plist() {
        let dir = temp_dir("app_icon");
        let catalog = icon_catalog(&dir);
        let (app, info) = assemble_with(&dir, &[catalog], "");
        for file in [
            "Assets.car",
            "AppIcon60x60@2x.png",
            "AppIcon76x76@2x~ipad.png",
        ] {
            assert!(app.join(file).is_file(), "no {file}");
        }
        assert!(!app.join("Assets.xcassets").exists());
        // The keys `actool` gives for the same catalogue.
        let expected = |files: &[&str]| {
            let files = files.iter().map(|file| Plist::String((*file).to_string()));
            Plist::Dict(PlistDict::from_entries(vec![
                (
                    "CFBundleIconFiles".to_string(),
                    Plist::Array(files.collect()),
                ),
                (
                    "CFBundleIconName".to_string(),
                    Plist::String("AppIcon".to_string()),
                ),
            ]))
        };
        assert_eq!(
            primary_icon(&info, "CFBundleIcons"),
            expected(&["AppIcon60x60"])
        );
        assert_eq!(
            primary_icon(&info, "CFBundleIcons~ipad"),
            expected(&["AppIcon60x60", "AppIcon76x76"])
        );
    }

    #[test]
    fn an_icon_composer_file_is_found() {
        let dir = temp_dir("icon_composer");
        let icon = dir.join("App.icon");
        fs::create_dir_all(&icon).unwrap();
        let resource = |source: &Path| crate::pbxproj::Resource {
            source: source.to_path_buf(),
            destination: None,
        };
        let resources = [resource(&icon), resource(&dir.join("other.icon"))];
        assert!(icon_composer_files(&resources).is_empty());
        fs::write(icon.join("icon.json"), "{}").unwrap();
        assert_eq!(icon_composer_files(&resources), [icon]);
    }

    #[test]
    fn the_colours_are_in_the_plist() {
        let assets = Compiled {
            accent_color: Some("AccentColor".to_string()),
            widget_background_color: Some("Back".to_string()),
            ..Compiled::default()
        };
        let mut dict = PlistDict::from_entries(Vec::new());
        set_assets(&mut dict, &assets);
        let name = |name: &str| Some(Plist::String(name.to_string()));
        assert_eq!(dict.get("NSAccentColorName").cloned(), name("AccentColor"));
        let background = dict.get("NSWidgetBackgroundColorName");
        assert_eq!(background.cloned(), name("Back"));
        set_string(&mut dict, "NSAccentColorName", "Mine");
        set_assets(&mut dict, &assets);
        assert_eq!(dict.get("NSAccentColorName").cloned(), name("Mine"));
    }

    #[test]
    fn an_icon_the_plist_names_is_kept() {
        let dir = temp_dir("app_icon_named");
        let catalog = icon_catalog(&dir);
        let own = "<key>CFBundleIcons</key><dict><key>CFBundlePrimaryIcon</key>\
                   <string>mine</string></dict>";
        let (_, info) = assemble_with(&dir, &[catalog], own);
        assert_eq!(
            primary_icon(&info, "CFBundleIcons"),
            Plist::String("mine".to_string())
        );
    }

    #[test]
    fn a_catalogue_compiled_elsewhere_is_not_replaced() {
        let dir = temp_dir("app_icon_precompiled");
        let catalog = icon_catalog(&dir);
        let mac = dir.join("Mac");
        fs::create_dir_all(mac.join("Media.xcassets")).unwrap();
        fs::write(mac.join("Assets.car"), b"from a Mac").unwrap();
        let (app, info) = assemble_with(&dir, &[catalog, mac.join("Media.xcassets")], "");
        assert_eq!(fs::read(app.join("Assets.car")).unwrap(), b"from a Mac");
        // The other catalogue ships as files, and the plist names no compiled icon.
        assert!(app.join("AppIcon60x60@3x.png").is_file());
        let Plist::Dict(icon) = primary_icon(&info, "CFBundleIcons") else {
            panic!("no icon");
        };
        assert!(icon.get("CFBundleIconName").is_none());
    }

    #[test]
    fn assembles_a_bundle_with_the_executable_and_plist() {
        let dir = temp_dir("basic");
        let exe = fake_executable(&dir);
        let products = dir.join("products");
        let bundle = assemble(&BundleSpec {
            executable: &exe,
            resources: &[],
            settings: &app(
                "Hello",
                None,
                &[("PRODUCT_BUNDLE_IDENTIFIER", "com.example.hello")],
            ),
            destination: &products,
            minimum_os: None,
            copy_files: &[],
        })
        .unwrap();

        assert_eq!(bundle.path, products.join("Hello.app"));
        assert!(bundle.executable.exists());
        assert!(bundle.info_plist.exists());
        let info = fs::read_to_string(&bundle.info_plist).unwrap();
        assert!(info.contains("<key>CFBundleExecutable</key>"));
        assert!(info.contains("<string>Hello</string>"));
        assert!(info.contains("com.example.hello"));
        assert!(info.contains("<string>APPL</string>"));
    }

    #[test]
    fn the_bundled_executable_is_executable() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dir = temp_dir("perms");
            let exe = fake_executable(&dir);
            let bundle = assemble(&BundleSpec {
                executable: &exe,
                resources: &[],
                settings: &app("App", None, &[]),
                destination: &dir,
                minimum_os: None,
                copy_files: &[],
            })
            .unwrap();
            let mode = fs::metadata(&bundle.executable)
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o755);
        }
    }

    #[test]
    fn expands_build_settings_in_the_info_plist() {
        let dir = temp_dir("vars");
        let exe = fake_executable(&dir);
        let plist_path = dir.join("Info.plist");
        fs::write(
            &plist_path,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key>
  <string>$(PRODUCT_BUNDLE_IDENTIFIER)</string>
  <key>CFBundleShortVersionString</key>
  <string>$(MARKETING_VERSION)</string>
  <key>CFBundleVersion</key>
  <string>$(CURRENT_PROJECT_VERSION)</string>
  <key>CFBundleExecutable</key>
  <string>$(EXECUTABLE_NAME)</string>
</dict>
</plist>
"#,
        )
        .unwrap();

        let settings = [
            ("PRODUCT_BUNDLE_IDENTIFIER", "com.acme.app"),
            ("MARKETING_VERSION", "2.1"),
            ("CURRENT_PROJECT_VERSION", "42"),
        ];
        let bundle = assemble(&BundleSpec {
            executable: &exe,
            resources: &[],
            settings: &app("Acme", Some(&plist_path), &settings),
            destination: &dir,
            minimum_os: None,
            copy_files: &[],
        })
        .unwrap();

        let info = fs::read_to_string(&bundle.info_plist).unwrap();
        assert!(info.contains("<string>com.acme.app</string>"));
        assert!(info.contains("<string>2.1</string>"));
        assert!(info.contains("<string>42</string>"));
        // The executable name is set from the bundle, not the project's setting:
        // the device looks up whatever this key says.
        assert!(!info.contains("Ignored"));
        assert!(info.contains("<string>Acme</string>"));
    }

    #[test]
    fn a_setting_that_is_not_there_is_empty() {
        let dir = temp_dir("unknown");
        let exe = fake_executable(&dir);
        let plist_path = dir.join("Info.plist");
        fs::write(
            &plist_path,
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n<key>CFBundleIdentifier</key>\n<string>com.$(NOT_SET)example</string>\n</dict>\n</plist>\n",
        )
        .unwrap();
        let bundle = assemble(&BundleSpec {
            executable: &exe,
            resources: &[],
            settings: &app("App", Some(&plist_path), &[]),
            destination: &dir,
            minimum_os: None,
            copy_files: &[],
        })
        .unwrap();
        let info = fs::read_to_string(&bundle.info_plist).unwrap();
        assert!(info.contains("<string>com.example</string>"), "{info}");
    }

    #[test]
    fn copies_resources_including_directories() {
        let dir = temp_dir("resources");
        let exe = fake_executable(&dir);
        let file = dir.join("config.json");
        fs::write(&file, b"{}").unwrap();
        let assets = dir.join("Assets");
        fs::create_dir_all(assets.join("nested")).unwrap();
        fs::write(assets.join("nested/blob.bin"), b"data").unwrap();

        let bundle = assemble(&BundleSpec {
            executable: &exe,
            resources: &[
                crate::pbxproj::Resource {
                    source: file.clone(),
                    destination: None,
                },
                crate::pbxproj::Resource {
                    source: assets.clone(),
                    destination: None,
                },
            ],
            settings: &app("App", None, &[]),
            destination: &dir.join("out"),
            minimum_os: None,
            copy_files: &[],
        })
        .unwrap();

        assert!(bundle.path.join("config.json").exists());
        assert!(bundle.path.join("Assets/nested/blob.bin").exists());
    }

    #[test]
    fn the_bundle_records_the_platform_a_launcher_checks() {
        let dir = temp_dir("platform");
        let exe = fake_executable(&dir);
        let bundle = assemble(&BundleSpec {
            executable: &exe,
            resources: &[],
            settings: &app("App", None, &[("PLATFORM_NAME", "iphonesimulator")]),
            destination: &dir,
            minimum_os: Some("17.0"),
            copy_files: &[],
        })
        .unwrap();
        let info = fs::read_to_string(&bundle.info_plist).unwrap();
        // Without these a bundle installs and then refuses to launch.
        assert!(info.contains("<string>iPhoneSimulator</string>"));
        assert!(info.contains("<key>MinimumOSVersion</key>"));
        assert!(info.contains("<string>17.0</string>"));
        assert!(info.contains("<key>UIDeviceFamily</key>"));
    }

    #[test]
    fn a_localised_resource_lands_in_its_lproj_directory() {
        let dir = temp_dir("lproj");
        let exe = fake_executable(&dir);
        let strings = dir.join("Localizable.strings");
        fs::write(&strings, b"\"a\" = \"b\";").unwrap();
        let bundle = assemble(&BundleSpec {
            executable: &exe,
            resources: &[crate::pbxproj::Resource {
                source: strings.clone(),
                destination: Some("en.lproj/Localizable.strings".to_string()),
            }],
            settings: &app("App", None, &[]),
            destination: &dir.join("out"),
            minimum_os: None,
            copy_files: &[],
        })
        .unwrap();
        assert!(bundle.path.join("en.lproj/Localizable.strings").exists());
    }

    #[test]
    fn a_rebuild_replaces_the_previous_bundle() {
        let dir = temp_dir("rebuild");
        let exe = fake_executable(&dir);
        let spec = BundleSpec {
            executable: &exe,
            resources: &[],
            settings: &app("App", None, &[]),
            destination: &dir,
            minimum_os: None,
            copy_files: &[],
        };
        let first = assemble(&spec).unwrap();
        fs::write(first.path.join("stale.txt"), b"old").unwrap();
        let second = assemble(&spec).unwrap();
        assert_eq!(first.path, second.path);
        assert!(!second.path.join("stale.txt").exists());
    }

    #[test]
    fn a_framework_is_embedded_without_what_a_compiler_reads() {
        let dir = temp_dir("embed");
        let framework = dir.join("Part.framework");
        for folder in [
            "Headers",
            "PrivateHeaders",
            "Modules/Part.swiftmodule",
            "en.lproj",
        ] {
            fs::create_dir_all(framework.join(folder)).unwrap();
            fs::write(framework.join(folder).join("file"), "x").unwrap();
        }
        for file in ["Part", "Part.tbd", "Info.plist"] {
            fs::write(framework.join(file), "x").unwrap();
        }
        let copy = |is_without_headers: bool| crate::pbxproj::CopyFile {
            source: framework.clone(),
            destination: "Frameworks".into(),
            name: None,
            is_signed: true,
            is_without_headers,
        };
        let names = |root: &Path| {
            let entries = fs::read_dir(root.join("Frameworks/Part.framework")).unwrap();
            let mut names: Vec<_> = entries.map(|it| it.unwrap().file_name()).collect();
            names.sort();
            names
        };
        copy_files(&[copy(true)], &dir.join("a")).expect("copies");
        assert_eq!(names(&dir.join("a")), ["Info.plist", "Part", "en.lproj"]);
        copy_files(&[copy(false)], &dir.join("b")).expect("copies");
        assert_eq!(names(&dir.join("b")).len(), 7);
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

    #[test]
    fn a_framework_that_is_built_again_keeps_its_new_headers() {
        let dir = temp_dir("clear");
        for folder in ["Headers", "Modules", "old.lproj"] {
            fs::create_dir_all(dir.join(folder)).unwrap();
        }
        fs::write(dir.join("old.txt"), "x").unwrap();
        clear(&dir, true).expect("clears");
        let mut names: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|it| it.unwrap().file_name())
            .collect();
        names.sort();
        assert_eq!(names, ["Headers", "Modules"]);
        clear(&dir, false).expect("clears");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    }
}
