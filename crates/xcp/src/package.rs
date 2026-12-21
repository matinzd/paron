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

use crate::plist::{Plist, PlistDict};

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
    let mut icons: Vec<String> = Vec::new();
    for resource in spec.resources {
        if let Some(expansion) = copy_resource(resource, &app_path, module)? {
            for icon in expansion.icons {
                if !icons.contains(&icon) {
                    icons.push(icon);
                }
            }
        }
    }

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

    let storyboards = shipped_storyboards(spec.resources);
    let info = match spec.info_plist {
        Some(path) if path.exists() => processed_info(path, spec, &icons, &storyboards)?,
        _ => default_info(spec, &icons),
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
    icons: &[String],
    storyboards: &[String],
) -> io::Result<String> {
    let mut plist = crate::plist::parse_any(&fs::read(path)?).map_err(|e| {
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

    set_icons(&mut dict, icons);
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

/// Name the icons a catalogue shipped, when the plist does not already.
///
/// Without `Assets.car` the launcher reads `CFBundleIcons`, whose entries are file
/// base names: `AppIcon60x60` finds `AppIcon60x60@2x.png` and `@3x` beside it.
fn set_icons(dict: &mut PlistDict, icons: &[String]) {
    if icons.is_empty() || dict.get("CFBundleIcons").is_some() {
        return;
    }
    let files = Plist::Array(
        icons
            .iter()
            .map(|icon| Plist::String(icon.clone()))
            .collect(),
    );
    let primary = PlistDict::from_entries(vec![("CFBundleIconFiles".to_string(), files)]);
    dict.insert(
        "CFBundleIcons",
        Plist::Dict(PlistDict::from_entries(vec![(
            "CFBundlePrimaryIcon".to_string(),
            Plist::Dict(primary),
        )])),
    );
    // The name form some systems read first.
    dict.insert("CFBundleIconName", Plist::String(icons[0].clone()));
}

/// The smallest plist a device will launch: used when a target has none.
fn default_info(spec: &BundleSpec<'_>, icons: &[String]) -> String {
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
    set_icons(&mut dict, icons);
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

/// Serialize a plist as XML.
pub fn to_xml(plist: &Plist) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n",
    );
    write_value(&mut out, plist, 0);
    out.push_str("</plist>\n");
    out
}

fn write_value(out: &mut String, plist: &Plist, depth: usize) {
    let pad = "  ".repeat(depth);
    match plist {
        Plist::Dict(dict) => {
            out.push_str(&format!("{pad}<dict>\n"));
            for (key, value) in dict.entries() {
                out.push_str(&format!("{pad}  <key>{}</key>\n", escape(key)));
                write_value(out, value, depth + 1);
            }
            out.push_str(&format!("{pad}</dict>\n"));
        }
        Plist::Array(items) => {
            out.push_str(&format!("{pad}<array>\n"));
            for item in items {
                write_value(out, item, depth + 1);
            }
            out.push_str(&format!("{pad}</array>\n"));
        }
        Plist::String(text) => out.push_str(&format!("{pad}<string>{}</string>\n", escape(text))),
        Plist::Bool(value) => out.push_str(&format!(
            "{pad}<{}/>\n",
            if *value { "true" } else { "false" }
        )),
    }
}

/// Text as it may appear in XML.
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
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
) -> io::Result<Option<CatalogExpansion>> {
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
        return Ok(None);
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
        return Ok(None);
    }
    // An uncompiled catalogue still ships its images: `imageNamed:` looks for a
    // file of that name when the bundle has no catalogue. The images land at the
    // bundle root under the name the app asks for, so `Sample.imageset` becomes
    // `Sample.png`.
    if source.is_dir()
        && resource
            .source
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|name| name.ends_with(".xcassets"))
        && compiled_counterpart(&resource.source).is_none()
    {
        return expand_asset_catalog(&resource.source, destination).map(Some);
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
    Ok(None)
}

/// Compile a `.storyboard` or a `.xib` into `target`. `module` is the Swift module
/// of the target the document belongs to.
fn compile_storyboard(source: &Path, target: &Path, module: Option<&str>) -> io::Result<()> {
    let text = fs::read_to_string(source)?;
    let document = crate::xml::parse(&text).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{}: {error}", source.display()),
        )
    })?;
    let stem = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Main");
    let compiled = crate::storyboard::compile(&document, stem, module).map_err(|error| {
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

/// The images of an asset catalogue, copied as loose files.
///
/// Without `actool` there is no `Assets.car`, but `imageNamed:` also looks for a
/// file of the requested name in the bundle, so an image set can still reach the
/// app: `Sample.imageset/sample.png` ships as `Sample.png`, and a 2x or 3x entry
/// as `Sample@2x.png` / `Sample@3x.png`. The rest of a catalogue — colours,
/// symbols, app icons, rendering intents — needs the compiled form and is not
/// carried here.
/// What a catalogue put in the bundle.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CatalogExpansion {
    /// Images copied out of image sets.
    pub images: usize,
    /// Icon names an app can list in `CFBundleIconFiles`: the size-named base,
    /// for which the 2x and 3x files sit beside it.
    pub icons: Vec<String>,
}

pub fn expand_asset_catalog(catalog: &Path, destination: &Path) -> io::Result<CatalogExpansion> {
    let mut expansion = CatalogExpansion::default();
    for entry in fs::read_dir(catalog)? {
        let entry = entry?;
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let Some(set) = name.strip_suffix(".imageset") else {
            if let Some(base) = expand_app_icon_set(&path, destination)? {
                expansion.icons.push(base);
            }
            continue;
        };
        let contents = match fs::read_to_string(path.join("Contents.json")) {
            Ok(text) => text,
            Err(_) => continue,
        };
        let Ok(json) = crate::json::parse(&contents) else {
            continue;
        };
        let Some(crate::json::Json::Array(images)) = json.get("images") else {
            continue;
        };
        for image in images {
            let Some(filename) = image.get("filename").and_then(|f| f.as_str()) else {
                continue;
            };
            let from = path.join(filename);
            if !from.is_file() {
                continue;
            }
            // The scale decides the suffix, not the file name: a catalogue may
            // call its 2x image anything.
            let suffix = match image.get("scale").and_then(|s| s.as_str()) {
                Some("2x") => "@2x",
                Some("3x") => "@3x",
                _ => "",
            };
            let extension = from.extension().and_then(|e| e.to_str()).unwrap_or("png");
            let to = destination.join(format!("{set}{suffix}.{extension}"));
            fs::copy(&from, &to)?;
            expansion.images += 1;
        }
    }
    Ok(expansion)
}

/// Copy an `*.appiconset`'s images out as `AppIcon<size>[@2x|@3x].png`.
///
/// A device without a compiled catalogue falls back to `CFBundleIcons`, which
/// names a file base such as `AppIcon60x60` and then looks for `@2x` and `@3x`
/// beside it. Returns that base name when the set held anything.
fn expand_app_icon_set(set: &Path, destination: &Path) -> io::Result<Option<String>> {
    let Ok(contents) = fs::read_to_string(set.join("Contents.json")) else {
        return Ok(None);
    };
    let Ok(json) = crate::json::parse(&contents) else {
        return Ok(None);
    };
    let Some(crate::json::Json::Array(images)) = json.get("images") else {
        return Ok(None);
    };
    let mut named: Option<String> = None;
    for image in images {
        let (Some(filename), Some(size)) = (
            image.get("filename").and_then(|f| f.as_str()),
            image.get("size").and_then(|s| s.as_str()),
        ) else {
            continue;
        };
        let from = set.join(filename);
        if !from.is_file() {
            continue;
        }
        let suffix = match image.get("scale").and_then(|s| s.as_str()) {
            Some("2x") => "@2x",
            Some("3x") => "@3x",
            _ => "",
        };
        let extension = from.extension().and_then(|e| e.to_str()).unwrap_or("png");
        let base = format!("AppIcon{size}");
        let to = destination.join(format!("{base}{suffix}.{extension}"));
        fs::copy(&from, &to)?;
        named.get_or_insert(base);
    }
    Ok(named)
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
    fn an_asset_catalogue_ships_its_images_as_loose_files() {
        // Without a compiler the images still reach the app: `imageNamed:` falls
        // back to a file of the requested name in the bundle.
        let catalogue = crate::test_fixtures::fixture("AssetsSample/Sources/Assets.xcassets");
        let out = temp_dir("assets_loose");
        let expansion = expand_asset_catalog(&catalogue, &out).expect("expands");
        assert_eq!(expansion.images, 1, "one image in the sample catalogue");
        assert!(expansion.icons.is_empty(), "the sample has no app icon");

        let shipped = out.join("Sample.png");
        assert!(shipped.is_file(), "the set name names the file");
        let source = catalogue.join("Sample.imageset/sample.png");
        assert_eq!(
            fs::read(&shipped).unwrap(),
            fs::read(&source).unwrap(),
            "the image is copied unchanged"
        );
    }

    #[test]
    fn copying_a_catalogue_without_a_compiled_form_ships_its_images() {
        // The packaging path, not just the expansion: a catalogue resource with no
        // `Assets.car` beside it lands as loose images in the bundle root.
        let source = crate::test_fixtures::fixture("AssetsSample/Sources/Assets.xcassets");
        let bundle = temp_dir("catalogue_copy");
        copy_resource(
            &crate::pbxproj::Resource {
                source: source.clone(),
                destination: None,
            },
            &bundle,
            None,
        )
        .expect("copies");
        assert!(bundle.join("Sample.png").is_file());
        // The catalogue itself is not shipped: an app cannot read it.
        assert!(!bundle.join("Assets.xcassets").exists());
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
        let nib = crate::nib::Nib::parse(&std::fs::read(nib).unwrap()).expect("a readable nib");
        let class = crate::nib::Value::Bytes(b"_TtC8SceneApp14HomeController".to_vec());
        assert!(nib.values.iter().any(|attribute| attribute.value == class));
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
        let parsed = crate::nib::Nib::parse(&std::fs::read(&nib).unwrap()).expect("a readable nib");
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
    fn a_scale_names_the_file_the_way_ios_looks_it_up() {
        let dir = temp_dir("assets_scale");
        let catalogue = dir.join("Assets.xcassets");
        let set = catalogue.join("Icon.imageset");
        fs::create_dir_all(&set).unwrap();
        fs::write(
            set.join("Contents.json"),
            r#"{"images":[
                 {"filename":"one.png","idiom":"universal","scale":"1x"},
                 {"filename":"two.png","idiom":"universal","scale":"2x"},
                 {"filename":"three.png","idiom":"universal","scale":"3x"}],
                 "info":{"version":1}}"#,
        )
        .unwrap();
        for name in ["one.png", "two.png", "three.png"] {
            fs::write(set.join(name), name.as_bytes()).unwrap();
        }
        let out = dir.join("bundle");
        fs::create_dir_all(&out).unwrap();
        assert_eq!(expand_asset_catalog(&catalogue, &out).unwrap().images, 3);

        for expected in ["Icon.png", "Icon@2x.png", "Icon@3x.png"] {
            assert!(out.join(expected).is_file(), "missing {expected}");
        }
        assert_eq!(fs::read(out.join("Icon@2x.png")).unwrap(), b"two.png");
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

    #[test]
    fn an_app_icon_set_becomes_a_named_icon_and_a_plist_entry() {
        // Without a compiled catalogue the launcher reads `CFBundleIcons`, whose
        // entries are file base names.
        let dir = temp_dir("app_icon");
        let catalogue = dir.join("Assets.xcassets");
        let set = catalogue.join("AppIcon.appiconset");
        fs::create_dir_all(&set).unwrap();
        fs::write(
            set.join("Contents.json"),
            r#"{"images":[
                 {"filename":"icon2x.png","idiom":"iphone","scale":"2x","size":"60x60"},
                 {"filename":"icon3x.png","idiom":"iphone","scale":"3x","size":"60x60"}],
                 "info":{"version":1}}"#,
        )
        .unwrap();
        fs::write(set.join("icon2x.png"), b"two").unwrap();
        fs::write(set.join("icon3x.png"), b"three").unwrap();

        let out = dir.join("bundle");
        fs::create_dir_all(&out).unwrap();
        let expansion = expand_asset_catalog(&catalogue, &out).unwrap();
        assert_eq!(expansion.icons, vec!["AppIcon60x60".to_string()]);
        assert!(out.join("AppIcon60x60@2x.png").is_file());
        assert!(out.join("AppIcon60x60@3x.png").is_file());

        // And a bundle assembled from it names the icon in its plist.
        let exe = fake_executable(&dir);
        let info = dir.join("Info.plist");
        fs::write(&info, "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>com.example.icons</string></dict></plist>").unwrap();
        let products = dir.join("products");
        fs::create_dir_all(&products).unwrap();
        let bundle = assemble(&BundleSpec {
            name: "Icons",
            executable: &exe,
            info_plist: Some(&info),
            resources: &[crate::pbxproj::Resource {
                source: catalogue.clone(),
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
        assert!(
            plist.contains("CFBundleIcons"),
            "no CFBundleIcons in {plist}"
        );
        assert!(
            plist.contains("AppIcon60x60"),
            "the icon base name is missing"
        );
        assert!(bundle.path.join("AppIcon60x60@2x.png").is_file());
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
