//! Assembling an installable `.app` bundle.
//!
//! A linked executable is not an app. A device looks for a directory named
//! `<Name>.app` containing an `Info.plist` whose `CFBundleExecutable` names a
//! Mach-O binary, plus the resources the app expects at known paths. This module
//! builds that directory from a build's outputs, so an app build ends with
//! something that can be installed rather than a bare binary.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::assets::catalog::{self, AppIcon, Compiled};
use crate::formats::plist::{Plist, PlistDict};
use crate::formats::xmlplist::to_xml;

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
    /// `PRODUCT_NAME`: the bundle and executable name.
    pub name: &'a str,
    /// The linked executable.
    pub executable: &'a Path,
    /// The project's `Info.plist`, if it has one.
    pub info_plist: Option<&'a Path>,
    /// Files and directories to place in the bundle.
    pub resources: &'a [crate::pbxproj::Resource],
    /// Build settings used to expand `$(VAR)` references in the plist.
    pub settings: &'a [(String, String)],
    /// Directory to create `<name>.app` in (normally the products directory).
    pub destination: &'a Path,
    /// The platform the bundle is for: `iPhoneOS` or `iPhoneSimulator`.
    pub platform: Option<&'a str>,
    /// The deployment target, which becomes `MinimumOSVersion`.
    pub minimum_os: Option<&'a str>,
    /// `UIDeviceFamily` values (1 = iPhone, 2 = iPad).
    pub device_families: &'a [u32],
    /// Files a copy-files phase embeds (frameworks, plug-ins).
    pub copy_files: &'a [crate::pbxproj::CopyFile],
    /// The bundle's extension: `app` for an application, `xctest` for a test
    /// bundle.
    pub bundle_extension: &'a str,
    /// `CFBundlePackageType`: `APPL` or `BNDL`.
    pub package_type: &'a str,
}

/// Assemble `<destination>/<name>.app` and return what was written.
pub fn assemble(spec: &BundleSpec<'_>) -> io::Result<AppBundle> {
    let app_path = spec
        .destination
        .join(format!("{}.{}", spec.name, spec.bundle_extension));
    // Start clean: a stale bundle from an earlier build would otherwise keep
    // resources this build no longer produces.
    if app_path.exists() {
        fs::remove_dir_all(&app_path)?;
    }
    fs::create_dir_all(&app_path)?;

    let executable = app_path.join(spec.name);
    fs::copy(spec.executable, &executable)?;
    make_executable(&executable)?;

    let module = spec
        .settings
        .iter()
        .find(|(key, _)| key == "PRODUCT_MODULE_NAME")
        .map(|(_, module)| module.as_str());
    let (catalogs, others): (Vec<_>, Vec<_>) = spec.resources.iter().partition(|resource| {
        resource.source.extension().is_some_and(|e| e == "xcassets")
            && compiled_counterpart(&resource.source).is_none()
    });
    for resource in others {
        copy_resource(resource, &app_path, module)?;
    }
    let catalogs: Vec<PathBuf> = catalogs
        .into_iter()
        .map(|resource| resource.source.clone())
        .collect();
    let assets = compile_asset_catalogs(&catalogs, spec, &app_path)?;

    // Copy-files phases: frameworks and plug-ins go into their own directory
    // inside the bundle, where the loader looks for them.
    for copy in spec.copy_files {
        let target = if copy.destination.is_empty() {
            app_path.join(copy.source.file_name().unwrap_or_default())
        } else {
            app_path
                .join(&copy.destination)
                .join(copy.source.file_name().unwrap_or_default())
        };
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        if copy.source.is_dir() {
            copy_tree(&copy.source, &target)?;
        } else {
            fs::copy(&copy.source, &target)?;
        }
    }
    check_uncompiled_resources(spec.resources)?;
    for source in icon_composer_files(spec.resources) {
        eprintln!(
            "xcp: warning: {}: an Icon Composer file does not compile: the app has no icon from it",
            source.display()
        );
    }
    if !app_path.join("Assets.car").exists() {
        for warning in catalogue_colour_warnings(spec.resources)? {
            eprintln!("xcp: warning: {warning}");
        }
    }

    let storyboards = shipped_storyboards(spec.resources);
    let info = match spec.info_plist {
        Some(path) if path.exists() => processed_info(path, spec, &assets, &storyboards)?,
        _ => default_info(spec, &assets),
    };
    let info_plist = app_path.join("Info.plist");
    fs::write(&info_plist, info)?;

    Ok(AppBundle {
        path: app_path,
        executable,
        info_plist,
    })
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

/// The module name a Swift build uses for a product, the way Xcode derives it:
/// every character that is not alphanumeric or an underscore becomes one, and a
/// leading digit is prefixed with an underscore.
///
/// `Info.plist` refers to it — `NSPrincipalClass` is
/// `$(PRODUCT_MODULE_NAME).AppDelegate` — so it has to be resolvable, and Xcode
/// computes it rather than storing it in the project.
pub fn product_module_name(product_name: &str) -> String {
    let mut module: String = product_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if module.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        module.insert(0, '_');
    }
    module
}

/// Read the project's `Info.plist`, expand `$(VAR)` references, and make sure
/// the keys the device requires are present.
fn processed_info(
    path: &Path,
    spec: &BundleSpec<'_>,
    assets: &Compiled,
    storyboards: &[String],
) -> io::Result<String> {
    let mut plist = crate::formats::plist::parse_any(&fs::read(path)?).map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{}: {e}", path.display()),
        )
    })?;

    expand_variables(&mut plist, spec.settings);

    let Plist::Dict(mut dict) = plist else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{path:?}: Info.plist is not a dictionary"),
        ));
    };

    // The device reads the executable name from the plist, so it must match what
    // was just written rather than whatever the project claimed.
    set_string(&mut dict, "CFBundleExecutable", spec.name);
    set_string(&mut dict, "CFBundleName", spec.name);
    set_string(&mut dict, "CFBundlePackageType", spec.package_type);
    if dict.get("CFBundleIdentifier").is_none() {
        let identifier = format!("com.example.{}", spec.name.to_lowercase());
        set_string(&mut dict, "CFBundleIdentifier", &identifier);
    }

    // Keys the system reads to decide whether it can run the bundle at all. A
    // bundle without them installs and then refuses to launch.
    if let Some(platform) = spec.platform {
        if dict.get("CFBundleSupportedPlatforms").is_none() {
            dict.insert(
                "CFBundleSupportedPlatforms",
                Plist::Array(vec![Plist::String(platform.to_string())]),
            );
        }
    }
    if let Some(minimum) = spec.minimum_os {
        set_string(&mut dict, "MinimumOSVersion", minimum);
    }
    if !spec.device_families.is_empty() && dict.get("UIDeviceFamily").is_none() {
        dict.insert(
            "UIDeviceFamily",
            Plist::Array(
                spec.device_families
                    .iter()
                    .map(|family| Plist::String(family.to_string()))
                    .collect(),
            ),
        );
    }

    set_assets(&mut dict, assets);
    set_launch_screen(&mut dict, storyboards);
    Ok(to_xml(&Plist::Dict(dict)))
}

/// The compiled storyboards a build actually ships, by stem.
fn shipped_storyboards(resources: &[crate::pbxproj::Resource]) -> Vec<String> {
    let mut names = Vec::new();
    for resource in resources {
        let shipped =
            compiled_counterpart(&resource.source).unwrap_or_else(|| resource.source.clone());
        let name = shipped
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        if let Some(stem) = name.strip_suffix(".storyboardc") {
            names.push(stem.to_string());
        }
    }
    names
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
    for key in ["UILaunchStoryboardName", "UILaunchStoryboardFile"] {
        let Some(Plist::String(name)) = dict.get(key).cloned() else {
            continue;
        };
        if storyboards.iter().any(|stem| stem == &name) {
            continue;
        }
        dict.entries_mut().retain(|(k, _)| k != key);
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
    let setting = |name: &str| {
        let mut settings = spec.settings.iter();
        settings
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    };
    let car = app.join("Assets.car");
    let options = catalog::Options {
        app_icon: setting("ASSETCATALOG_COMPILER_APPICON_NAME"),
        accent_color: setting("ASSETCATALOG_COMPILER_GLOBAL_ACCENT_COLOR_NAME"),
        minimum_os: spec.minimum_os,
        // One that a Mac compiled is already in place, and an app reads only one.
        loose: car.exists(),
    };
    let compiled = catalog::compile(catalogs, options)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    for warning in &compiled.warnings {
        eprintln!("xcp: warning: {warning}");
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

/// Name the app's icon and its accent colour, unless the plist already does.
fn set_assets(dict: &mut PlistDict, assets: &Compiled) {
    if let Some(icon) = &assets.icon {
        set_icon(dict, icon);
    }
    if let Some(color) = &assets.accent_color {
        if dict.get("NSAccentColorName").is_none() {
            set_string(dict, "NSAccentColorName", color);
        }
    }
}

/// `CFBundleIconName` is the icon in `Assets.car`. `CFBundleIconFiles` are loose
/// files by the start of their names: `AppIcon60x60` finds `AppIcon60x60@2x.png`.
fn set_icon(dict: &mut PlistDict, icon: &AppIcon) {
    let pad_files = [icon.files.as_slice(), &icon.pad_files].concat();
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

/// The smallest plist a device will launch: used when a target has none.
fn default_info(spec: &BundleSpec<'_>, assets: &Compiled) -> String {
    let identifier = format!("com.example.{}", spec.name.to_lowercase());
    let mut dict = PlistDict::from_entries(vec![
        (
            "CFBundleExecutable".to_string(),
            Plist::String(spec.name.to_string()),
        ),
        ("CFBundleIdentifier".to_string(), Plist::String(identifier)),
        (
            "CFBundleName".to_string(),
            Plist::String(spec.name.to_string()),
        ),
        (
            "CFBundlePackageType".to_string(),
            Plist::String(spec.package_type.to_string()),
        ),
        (
            "CFBundleInfoDictionaryVersion".to_string(),
            Plist::String("6.0".to_string()),
        ),
    ]);
    set_assets(&mut dict, assets);
    if let Some(platform) = spec.platform {
        dict.insert(
            "CFBundleSupportedPlatforms",
            Plist::Array(vec![Plist::String(platform.to_string())]),
        );
    }
    if let Some(minimum) = spec.minimum_os {
        set_string(&mut dict, "MinimumOSVersion", minimum);
    }
    if !spec.device_families.is_empty() {
        dict.insert(
            "UIDeviceFamily",
            Plist::Array(
                spec.device_families
                    .iter()
                    .map(|family| Plist::String(family.to_string()))
                    .collect(),
            ),
        );
    }
    to_xml(&Plist::Dict(dict))
}

/// Replace every `$(NAME)` reference in string values with the setting of that
/// name. Unknown references are left as they are, so a missing setting is
/// visible in the bundle instead of silently becoming an empty string.
fn expand_variables(plist: &mut Plist, settings: &[(String, String)]) {
    match plist {
        Plist::String(text) => {
            let mut out = String::with_capacity(text.len());
            let mut rest = text.as_str();
            while let Some(start) = rest.find("$(") {
                out.push_str(&rest[..start]);
                let after = &rest[start + 2..];
                match after.find(')') {
                    Some(end) => {
                        let name = &after[..end];
                        let value = settings
                            .iter()
                            .find(|(key, _)| key == name)
                            .map(|(_, value)| value.clone());
                        match value {
                            Some(value) => out.push_str(&value),
                            None => {
                                out.push_str("$(");
                                out.push_str(name);
                                out.push(')');
                            }
                        }
                        rest = &after[end + 1..];
                    }
                    None => {
                        out.push_str(&rest[start..]);
                        rest = "";
                    }
                }
            }
            out.push_str(rest);
            *text = out;
        }
        Plist::Array(items) => {
            for item in items {
                expand_variables(item, settings);
            }
        }
        Plist::Dict(dict) => {
            for (_, value) in dict.entries_mut() {
                expand_variables(value, settings);
            }
        }
        Plist::Bool(_) => {}
    }
}

fn set_string(dict: &mut PlistDict, key: &str, value: &str) {
    dict.insert(key, Plist::String(value.to_string()));
}

/// Where a resource lands in the bundle, relative to its root.
///
/// An interface file ships under its compiled name, in the `.lproj` the source
/// belongs to. The two kinds that become several files, `.xcassets` and
/// `.xcstrings`, are not covered: they have no one path.
pub(crate) fn bundled_path(resource: &crate::pbxproj::Resource) -> PathBuf {
    let mut path = match &resource.destination {
        Some(relative) => PathBuf::from(relative),
        None => PathBuf::from(resource.source.file_name().unwrap_or_default()),
    };
    if let Some(name) = compiled_counterpart(&resource.source)
        .as_deref()
        .and_then(Path::file_name)
    {
        path.set_file_name(name);
        return path;
    }
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("storyboard") => path.with_extension("storyboardc"),
        Some("xib") => path.with_extension("nib"),
        _ => path,
    }
}

fn copy_resource(
    resource: &crate::pbxproj::Resource,
    destination: &Path,
    module: Option<&str>,
) -> io::Result<()> {
    // Ship the compiled form when the build host produced one beside the source:
    // the source catalogue is not what an app reads.
    let source = compiled_counterpart(&resource.source).unwrap_or_else(|| resource.source.clone());
    let source = source.as_path();
    // A storyboard compiles into a `.storyboardc` — an `Info.plist` and a nib per
    // scene — which is what the system loads. A compiled one beside the source
    // wins, since that is where a Mac-built artefact lands.
    let storyboard = resource
        .source
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| name.ends_with(".storyboard") || name.ends_with(".xib"));
    if storyboard && compiled_counterpart(&resource.source).is_none() {
        let target = destination.join(bundled_path(resource));
        compile_storyboard(&resource.source, &target, module)?;
        return Ok(());
    }
    // A string catalogue compiles: one `.strings` per language, in that
    // language's `.lproj`.
    if resource
        .source
        .extension()
        .and_then(|extension| extension.to_str())
        == Some("xcstrings")
    {
        compile_string_catalogue(&resource.source, destination)?;
        return Ok(());
    }
    let target = destination.join(bundled_path(resource));
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    if source.is_dir() {
        copy_tree(source, &target)?;
    } else {
        fs::copy(source, &target)?;
    }
    Ok(())
}

/// Compile a `.storyboard` or a `.xib` into `target`. `module` is the Swift module
/// of the target the document belongs to.
fn compile_storyboard(source: &Path, target: &Path, module: Option<&str>) -> io::Result<()> {
    let text = fs::read_to_string(source)?;
    let document = crate::formats::xml::parse(&text).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{}: {error}", source.display()),
        )
    })?;
    let stem = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Main");
    let compiled = crate::ib::storyboard::compile(&document, stem, module).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{}: {error}", source.display()),
        )
    })?;
    // A storyboard compiles to a directory of nibs; a xib to one `.nib` file.
    if compiled.files.len() == 1 && compiled.files[0].name.ends_with(".nib") {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        return fs::write(target, &compiled.files[0].bytes);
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
        .filter(|source| {
            source.extension().is_some_and(|e| e == "icon") && source.join("icon.json").is_file()
        })
        .collect()
}

/// A warning for each interface file that uses colours of an asset catalogue, for an app
/// without an `Assets.car`. The program then takes the copy in the interface file, and
/// that is only the colour for light mode.
fn catalogue_colour_warnings(resources: &[crate::pbxproj::Resource]) -> io::Result<Vec<String>> {
    let mut warnings = Vec::new();
    for resource in resources {
        let source = &resource.source;
        if !source.is_file()
            || !source
                .extension()
                .is_some_and(|extension| extension == "storyboard" || extension == "xib")
        {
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

/// Compile a `.xcstrings` into the `.strings` files the system reads.
///
/// The table is named after the file: `Localizable.xcstrings` becomes
/// `Localizable.strings` in each language's `.lproj`.
fn compile_string_catalogue(source: &Path, destination: &Path) -> io::Result<()> {
    let text = fs::read_to_string(source)?;
    let table = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Localizable");
    let compiled = crate::xcstrings::compile(&text, table).map_err(|error| {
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

/// The resource kinds that need a compiler of their own, and what compiling
/// them would produce.
pub fn uncompiled_kind(name: &str) -> Option<&'static str> {
    if name.ends_with(".xcdatamodeld") {
        Some("a data model: `momc` compiles it into .momd")
    } else if name.ends_with(".mlmodel") || name.ends_with(".mlpackage") {
        Some("a Core ML model: `coremlc` compiles it into .mlmodelc")
    } else if name.ends_with(".intentdefinition") {
        Some("an intents file: `ibtool` compiles it into .intentdefinitionc")
    } else {
        None
    }
}

/// The compiled form of an uncompiled resource, when a build host produced it
/// next to the source: `Assets.car` beside `Assets.xcassets`, `Main.storyboardc`
/// beside `Main.storyboard`, `View.nib` beside `View.xib`.
pub fn compiled_counterpart(source: &Path) -> Option<PathBuf> {
    let parent = source.parent()?;
    let name = source.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name.ends_with(".xcassets") {
        let candidate = parent.join("Assets.car");
        if candidate.is_file() {
            return Some(candidate);
        }
        return None;
    }
    if let Some(stem) = name.strip_suffix(".storyboard") {
        let candidate = parent.join(format!("{stem}.storyboardc"));
        return candidate.is_dir().then_some(candidate);
    }
    if let Some(stem) = name.strip_suffix(".xib") {
        // `ibtool` writes a file, or a directory when the nib has variants.
        let candidate = parent.join(format!("{stem}.nib"));
        return candidate.exists().then_some(candidate);
    }
    None
}

/// Refuse to ship resources that need a compiler we do not have.
///
/// Copying them produces a bundle that installs and then finds nothing — a
/// controller asked for by name has no nib to load. (A launch storyboard no longer
/// stops a launch: `set_launch_screen` gives the plist the file-free form.) The
/// build stops with the file named; `XCP_COPY_UNCOMPILED_RESOURCES=1` copies them
/// anyway.
fn check_uncompiled_resources(resources: &[crate::pbxproj::Resource]) -> io::Result<()> {
    let copy_anyway = std::env::var_os("XCP_COPY_UNCOMPILED_RESOURCES").is_some();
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
            offenders.push(format!("  {} — {}", resource.source.display(), what));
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
             set XCP_COPY_UNCOMPILED_RESOURCES=1 to copy them uncompiled",
            offenders.join(
                "
"
            )
        ),
    ))
}

/// Copy a directory, keeping the symbolic links inside it as links.
pub(crate) fn copy_tree(source: &Path, destination: &Path) -> io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let target = destination.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&path, &target)?;
        } else if kind.is_symlink() {
            symlink(&fs::read_link(&path)?, &target)?;
        } else {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn symlink(original: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(original, link)
}

#[cfg(not(unix))]
fn symlink(_original: &Path, link: &Path) -> io::Result<()> {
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
        let dir = std::env::temp_dir().join(format!("xcp_package_{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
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
            name: "Launching",
            executable: &exe,
            info_plist: Some(&info),
            resources: &[],
            settings: &[],
            destination: &products,
            platform: Some("iPhoneOS"),
            minimum_os: Some("17.0"),
            device_families: &[1],
            copy_files: &[],
            bundle_extension: "app",
            package_type: "APPL",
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
            )
            .unwrap();
        }
        assert!(out.join("Base.lproj/Main.storyboardc/Info.plist").is_file());
        assert!(out.join("Base.lproj/View.nib").is_file());
        assert!(!out.join("Base.lproj/Main.storyboard").exists());
    }

    #[test]
    fn a_binary_info_plist_is_read() {
        let dir = temp_dir("binary_info");
        let source = crate::test_fixtures::fixture("Plists/sample-binary.plist");
        let bundle = assemble(&BundleSpec {
            name: "Binary",
            executable: &fake_executable(&dir),
            info_plist: Some(&source),
            resources: &[],
            settings: &[],
            destination: &dir,
            platform: Some("iPhoneOS"),
            minimum_os: Some("17.0"),
            device_families: &[1],
            copy_files: &[],
            bundle_extension: "app",
            package_type: "APPL",
        })
        .expect("assembles");
        let plist = fs::read_to_string(&bundle.info_plist).unwrap();
        assert!(plist.contains("a value"), "got {plist}");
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
            name: "Kept",
            executable: &exe,
            info_plist: Some(&info),
            resources: &[crate::pbxproj::Resource {
                source: storyboardc,
                destination: None,
            }],
            settings: &[],
            destination: &products,
            platform: Some("iPhoneOS"),
            minimum_os: Some("17.0"),
            device_families: &[1],
            copy_files: &[],
            bundle_extension: "app",
            package_type: "APPL",
        })
        .unwrap();
        let plist = fs::read_to_string(&bundle.info_plist).unwrap();
        assert!(plist.contains("UILaunchStoryboardName"), "got {plist}");
        assert!(!plist.contains("UILaunchScreen"));
    }

    #[test]
    fn the_module_name_is_derived_from_the_product_name() {
        // What a Swift app's Info.plist asks for: `$(PRODUCT_MODULE_NAME)`.
        assert_eq!(product_module_name("HelloiOS"), "HelloiOS");
        assert_eq!(product_module_name("My App"), "My_App");
        assert_eq!(product_module_name("app-name"), "app_name");
        assert_eq!(product_module_name("2Things"), "_2Things");
        assert_eq!(product_module_name("Ünicode"), "_nicode");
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
        let module = (
            "PRODUCT_MODULE_NAME".to_string(),
            product_module_name("My App"),
        );
        let bundle = assemble(&BundleSpec {
            name: "My App",
            executable: &exe,
            info_plist: Some(&info),
            resources: &[],
            settings: std::slice::from_ref(&module),
            destination: &products,
            platform: Some("iPhoneOS"),
            minimum_os: Some("17.0"),
            device_families: &[1],
            copy_files: &[],
            bundle_extension: "app",
            package_type: "APPL",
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
        let bundle = assemble(&BundleSpec {
            name: "Icons",
            executable: &fake_executable(dir),
            info_plist: Some(&plist),
            resources: &resources,
            settings: &[],
            destination: &dir.join("products"),
            platform: Some("iPhoneOS"),
            minimum_os: Some("17.0"),
            device_families: &[1],
            copy_files: &[],
            bundle_extension: "app",
            package_type: "APPL",
        })
        .unwrap();
        let plist = fs::read(&bundle.info_plist).unwrap();
        match crate::formats::plist::parse_any(&plist).unwrap() {
            Plist::Dict(dict) => (bundle.path, dict),
            other => panic!("{other:?}"),
        }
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
    fn the_accent_colour_is_in_the_plist() {
        let assets = Compiled {
            accent_color: Some("AccentColor".to_string()),
            ..Compiled::default()
        };
        let mut dict = PlistDict::from_entries(Vec::new());
        set_assets(&mut dict, &assets);
        let name = |name: &str| Some(Plist::String(name.to_string()));
        assert_eq!(dict.get("NSAccentColorName").cloned(), name("AccentColor"));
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
            name: "Hello",
            executable: &exe,
            info_plist: None,
            resources: &[],
            settings: &[],
            destination: &products,
            platform: None,
            minimum_os: None,
            device_families: &[],
            copy_files: &[],
            bundle_extension: "app",
            package_type: "APPL",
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
                name: "App",
                executable: &exe,
                info_plist: None,
                resources: &[],
                settings: &[],
                destination: &dir,
                platform: None,
                minimum_os: None,
                device_families: &[],
                copy_files: &[],
                bundle_extension: "app",
                package_type: "APPL",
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

        let settings = vec![
            (
                "PRODUCT_BUNDLE_IDENTIFIER".to_string(),
                "com.acme.app".to_string(),
            ),
            ("MARKETING_VERSION".to_string(), "2.1".to_string()),
            ("CURRENT_PROJECT_VERSION".to_string(), "42".to_string()),
            ("EXECUTABLE_NAME".to_string(), "Ignored".to_string()),
        ];
        let bundle = assemble(&BundleSpec {
            name: "Acme",
            executable: &exe,
            info_plist: Some(&plist_path),
            resources: &[],
            settings: &settings,
            destination: &dir,
            platform: None,
            minimum_os: None,
            device_families: &[],
            copy_files: &[],
            bundle_extension: "app",
            package_type: "APPL",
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
    fn unknown_settings_are_left_visible() {
        let dir = temp_dir("unknown");
        let exe = fake_executable(&dir);
        let plist_path = dir.join("Info.plist");
        fs::write(
            &plist_path,
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n<key>CFBundleIdentifier</key>\n<string>$(NOT_SET)</string>\n</dict>\n</plist>\n",
        )
        .unwrap();
        let bundle = assemble(&BundleSpec {
            name: "App",
            executable: &exe,
            info_plist: Some(&plist_path),
            resources: &[],
            settings: &[],
            destination: &dir,
            platform: None,
            minimum_os: None,
            device_families: &[],
            copy_files: &[],
            bundle_extension: "app",
            package_type: "APPL",
        })
        .unwrap();
        let info = fs::read_to_string(&bundle.info_plist).unwrap();
        assert!(info.contains("$(NOT_SET)"));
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
            name: "App",
            executable: &exe,
            info_plist: None,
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
            settings: &[],
            destination: &dir.join("out"),
            platform: None,
            minimum_os: None,
            device_families: &[],
            copy_files: &[],
            bundle_extension: "app",
            package_type: "APPL",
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
            name: "App",
            executable: &exe,
            info_plist: None,
            resources: &[],
            settings: &[],
            destination: &dir,
            platform: Some("iPhoneSimulator"),
            minimum_os: Some("17.0"),
            device_families: &[1],
            copy_files: &[],
            bundle_extension: "app",
            package_type: "APPL",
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
            name: "App",
            executable: &exe,
            info_plist: None,
            resources: &[crate::pbxproj::Resource {
                source: strings.clone(),
                destination: Some("en.lproj/Localizable.strings".to_string()),
            }],
            settings: &[],
            destination: &dir.join("out"),
            platform: None,
            minimum_os: None,
            device_families: &[],
            copy_files: &[],
            bundle_extension: "app",
            package_type: "APPL",
        })
        .unwrap();
        assert!(bundle.path.join("en.lproj/Localizable.strings").exists());
    }

    #[test]
    fn a_rebuild_replaces_the_previous_bundle() {
        let dir = temp_dir("rebuild");
        let exe = fake_executable(&dir);
        let spec = BundleSpec {
            name: "App",
            executable: &exe,
            info_plist: None,
            resources: &[],
            settings: &[],
            destination: &dir,
            platform: None,
            minimum_os: None,
            device_families: &[],
            copy_files: &[],
            bundle_extension: "app",
            package_type: "APPL",
        };
        let first = assemble(&spec).unwrap();
        fs::write(first.path.join("stale.txt"), b"old").unwrap();
        let second = assemble(&spec).unwrap();
        assert_eq!(first.path, second.path);
        assert!(!second.path.join("stale.txt").exists());
    }
}
