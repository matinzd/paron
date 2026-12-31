//! What a build would stop at, and what it would leave out, without a build.
//!
//! This reads the files of the project with the code that a build uses. It needs no SDK and no
//! Swift Build, and it writes nothing.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{EmptyPods, Request, contents, empty_pods, mac_programs};
use crate::assets::{catalog, launch, stickers};
use crate::core_data;
use crate::filetype;
use crate::ib::storyboard;
use crate::package::{self, kind_of};
use crate::settings::{ResolvedSettings, matches_pattern, standardized};
use crate::standin;
use crate::xcproj;

/// What a look at a project finds.
#[derive(Debug, Default)]
pub struct Report {
    /// What stops a build.
    pub errors: Vec<String>,
    /// What a build leaves out or does in another way, and goes on.
    pub warnings: Vec<String>,
    /// What this did not look at.
    pub not_checked: Vec<String>,
}

impl Report {
    fn add(&mut self, (errors, warnings): (Vec<String>, Vec<String>)) {
        self.errors.extend(errors);
        self.warnings.extend(warnings);
    }

    /// Say everything once, and without the folder that the project is in, which is of no use to
    /// another person who reads this.
    fn tidy(&mut self, folder: &Path) {
        let home = std::env::var("HOME").unwrap_or_default();
        let above = folder.parent().unwrap_or(folder);
        let [folder, above] = [folder, above].map(|it| it.display().to_string());
        let folders = [(folder, ""), (above, "../"), (home, "~/")];
        for list in [&mut self.errors, &mut self.warnings] {
            let mut seen = BTreeSet::new();
            list.retain_mut(|it| {
                for (folder, short) in folders.iter().filter(|(it, _)| it.len() > 1) {
                    *it = it.replace(&format!("{folder}/"), short);
                }
                seen.insert(it.clone())
            });
        }
    }
}

/// Look at the targets of `request` and at everything that they need.
pub fn examine(request: &Request) -> Report {
    let mut report = Report::default();
    if let Err(error) = look(request, &mut report) {
        report.errors.push(error);
        report
            .not_checked
            .push("the rest of the project, because of the error".to_string());
    }
    report.tidy(&xcproj::base_dir(&request.project.join("document")));
    report
}

/// An error is a reason not to go on with the rest.
fn look(request: &Request, report: &mut Report) -> Result<(), String> {
    let scope = super::scope_of(request, "");
    match crate::pif::needs_packages(request.project) {
        Ok(true) => report
            .not_checked
            .push("the Swift packages, which a build downloads".to_string()),
        Ok(false) => {}
        Err(error) => report.errors.push(error),
    }
    let description = crate::pif::read_without_packages(request.project, &scope)?;
    report.warnings.extend(description.warnings);
    let objects = &description.objects;
    let guids = super::guids(objects, request)?;
    let mut targets = super::settings_of_targets(objects, request.named_configuration, &scope);
    let settings = super::not_possible(&targets).into_iter();
    let settings = settings.map(|(name, reason)| super::left_out_setting(name, reason));
    report.warnings.extend(settings);

    let used = super::with_makers(objects, &guids);
    targets.retain(|(target, _)| used.iter().any(|it| it["guid"] == target["guid"]));
    let pods = targets.iter().map(|(_, settings)| settings);
    let pods = EmptyPods::find(pods, empty_pods::cache().as_deref());
    report.errors.extend(pods.error());
    report.warnings.extend(pods.warning());
    let scripts = mac_programs::scripts(&targets, request.archive.is_some());
    report.warnings.extend(mac_programs::warning(&scripts));

    report.errors.extend(too_old(&targets));

    let places = places(objects);
    for (target, settings) in &targets {
        let target = Target {
            object: target,
            settings,
            minimum_os: settings.non_empty("IPHONEOS_DEPLOYMENT_TARGET"),
        };
        target.check(&places, report);
    }
    Ok(())
}

/// The first iOS that an app can be for, as the SDK of Xcode 27 says.
const OLDEST_SYSTEM: (u32, u32) = (15, 0);

/// Swift Build stops at each target for an older one, also at those of pods.
fn too_old(targets: &[(&Value, ResolvedSettings)]) -> Option<String> {
    let old = targets.iter().filter_map(|(target, settings)| {
        let version = settings.non_empty("IPHONEOS_DEPLOYMENT_TARGET")?;
        let name = target["name"].as_str().unwrap_or_default();
        let is_old = crate::swift::is_before(version, OLDEST_SYSTEM);
        is_old.then(|| format!("\n  {version} (in target '{name}')"))
    });
    let old: String = old.collect();
    let (major, minor) = OLDEST_SYSTEM;
    (!old.is_empty()).then(|| {
        format!(
            "these deployment targets are too old. The SDK of Xcode 27 is for iOS {major}.{minor} \
             and newer:{old}"
        )
    })
}

/// The files of the projects, by the name that a target has for each. A file with languages has
/// one for each language.
type Places<'a> = HashMap<&'a Value, Vec<PathBuf>>;

fn places(objects: &Value) -> Places<'_> {
    let mut places = Places::new();
    for project in contents(objects, "project").map(|it| &it["contents"]) {
        let folder = Path::new(project["projectDirectory"].as_str().unwrap_or_default());
        let mut waiting = vec![(&project["groupTree"], folder.to_path_buf(), None)];
        while let Some((node, above, languages)) = waiting.pop() {
            let path = node["path"].as_str().unwrap_or_default();
            let path = match node["sourceTree"].as_str() {
                Some("<group>") => above.join(path),
                Some("SOURCE_ROOT") => folder.join(path),
                Some("<absolute>") => PathBuf::from(path),
                // A file that a build makes.
                _ => continue,
            };
            let path = PathBuf::from(standardized(&path.to_string_lossy()));
            let guid = &node["guid"];
            let languages = match node["type"] == "variantGroup" {
                true => Some(guid),
                false => {
                    let guid = languages.unwrap_or(guid);
                    places.entry(guid).or_default().push(path.clone());
                    None
                }
            };
            let children = node["children"].as_array().into_iter().flatten();
            waiting.extend(children.map(|it| (it, path.clone(), languages)));
        }
    }
    places
}

/// A target of the build.
struct Target<'a> {
    object: &'a Value,
    settings: &'a ResolvedSettings,
    minimum_os: Option<&'a str>,
}

/// The name of an SDK in lower case. It can also be a folder, such as `/SDKs/MacOSX.sdk`.
pub fn sdk_name(sdk: &str) -> String {
    let name = Path::new(sdk).file_name().unwrap_or_default();
    name.to_string_lossy().to_ascii_lowercase()
}

/// The system in the `SDKROOT` of a target that is not for iOS.
pub fn other_system(settings: &ResolvedSettings) -> Option<&'static str> {
    let sdk = sdk_name(settings.text("SDKROOT"));
    let others = [
        ("macosx", "macOS"),
        ("watch", "watchOS"),
        ("appletv", "tvOS"),
        ("xr", "visionOS"),
    ];
    let other = others.into_iter().find(|(start, _)| sdk.starts_with(start));
    other.map(|(_, system)| system)
}

impl Target<'_> {
    fn check(&self, places: &Places, report: &mut Report) {
        if let Some(platform) = self.other_platform() {
            let name = self.name();
            let error = format!("the target '{name}' is for {platform}, which is not supported");
            // Its files are not for iOS.
            report.errors.push(error);
            return;
        }
        report.errors.extend(super::unsupported_kind(self.object));
        let files = self.files(places);
        let mut catalogs = Vec::new();
        for file in &files {
            match kind_of(file).as_str() {
                "storyboard" | "xib" => self.interface(file, report),
                "xcassets" | "icon" | "xcstickers" => catalogs.push(file.as_path()),
                "xcstrings" => self.strings(file, report),
                "xcdatamodeld" | "xcdatamodel" => self.data_model(file, report),
                "xcmappingmodel" => {
                    let result = core_data::check_mapping(file);
                    report.errors.extend(result.err().map(|it| it.to_string()));
                }
                _ => {}
            }
            if let Some(compiler) = super::missing_compiler(&file.to_string_lossy())
                && !self.has_rule_for(file)
            {
                let (file, name) = (file.display(), self.name());
                let error = format!("{file} needs {compiler} (in target '{name}')");
                report.errors.push(error);
            }
        }
        self.catalogs(&catalogs, report);
        // As in a build, one file is enough to say it.
        if let Some(file) = files.iter().find(|it| standin::imports_app_intents(it)) {
            let warning = format!("{}: {}", file.display(), standin::APP_INTENTS);
            report.warnings.push(warning);
        }
    }

    fn name(&self) -> &str {
        self.object["name"].as_str().unwrap_or_default()
    }

    /// The platform of a target that is not for iOS.
    fn other_platform(&self) -> Option<&str> {
        let kind = self.object["productTypeIdentifier"].as_str();
        if kind == Some("com.apple.product-type.tool") {
            return Some("the command line");
        }
        other_system(self.settings)
    }

    /// The files that a tool reads, or that are copied.
    fn files(&self, places: &Places) -> Vec<PathBuf> {
        let kinds = ["sources", "resources"].map(|it| format!("com.apple.buildphase.{it}"));
        let phases = self.object["buildPhases"].as_array().into_iter().flatten();
        let phases = phases.filter(|phase| kinds.iter().any(|it| phase["type"] == **it));
        let files = phases.flat_map(|it| it["buildFiles"].as_array().into_iter().flatten());
        let files = files.filter(|it| is_for_ios(&it["platformFilters"]));
        let files = files.filter_map(|it| places.get(&it["fileReference"]));
        let names = |setting| self.settings.list(setting);
        let left_out = names("EXCLUDED_SOURCE_FILE_NAMES");
        // The exceptions of the first setting. It does nothing alone.
        let kept = names("INCLUDED_SOURCE_FILE_NAMES");
        let is_left_out = |file: &Path| {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            let is_in = |list: &[String]| list.iter().any(|it| matches_pattern(it, &name));
            is_in(&left_out) && !is_in(&kept)
        };
        files
            .flatten()
            .filter(|it| !is_left_out(it))
            .cloned()
            .collect()
    }

    /// Whether the project says itself what makes something of a file.
    fn has_rule_for(&self, file: &Path) -> bool {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let mut rules = self.object["buildRules"].as_array().into_iter().flatten();
        rules.any(|rule| {
            let patterns = rule["filePatterns"].as_str().unwrap_or_default();
            let mut patterns = patterns.split_whitespace();
            rule["fileTypeIdentifier"] == filetype::type_of(file)
                || patterns.any(|it| matches_pattern(it, &name))
        })
    }

    fn interface(&self, file: &Path, report: &mut Report) {
        // This one has everything.
        if package::compiled_counterpart(file).is_some() {
            return;
        }
        let options = storyboard::Options {
            module: self.settings.non_empty("PRODUCT_MODULE_NAME"),
            is_base: false,
            minimum_os: self.minimum_os,
        };
        match package::check_storyboard(file, options) {
            Ok((errors, warnings)) if package::is_launch_storyboard(file) => {
                let errors = errors.into_iter();
                let errors = errors.map(|it| format!("{it}: {}", package::EMPTY_LAUNCH_SCREEN));
                report.add((Vec::new(), errors.chain(warnings).collect()));
            }
            Ok(found) => report.add(found),
            Err(error) => report.errors.push(with_path(file, &error.to_string())),
        }
    }

    fn catalogs(&self, files: &[&Path], report: &mut Report) {
        if files.is_empty() {
            return;
        }
        let setting = |name: &str| {
            let name = format!("ASSETCATALOG_COMPILER_{name}");
            self.settings.non_empty(&name)
        };
        let behavior = setting("STANDALONE_ICON_BEHAVIOR");
        let Some(icon_files) = catalog::IconFiles::read(behavior) else {
            report.errors.push(standin::unknown_icon_behavior(behavior));
            return;
        };
        // Swift Build has these settings by the kind of the target.
        let kind = self.object["productTypeIdentifier"].as_str();
        let is_messages = kind.is_some_and(|it| it.starts_with(super::MESSAGES_EXTENSION));
        let messages = stickers::Options {
            has_icon: is_messages,
            pack_prefix: is_messages.then_some("sticker-pack."),
            strings: &[],
        };
        let families = self.settings.text("TARGETED_DEVICE_FAMILY");
        let alternates = setting("ALTERNATE_APPICON_NAMES").unwrap_or_default();
        let alternates: Vec<&str> = alternates.split_whitespace().collect();
        let options = catalog::Options {
            app_icon: setting("APPICON_NAME"),
            alternate_icons: &alternates,
            has_all_icons: setting("INCLUDE_ALL_APPICON_ASSETS") == Some("YES"),
            launch_image: setting("LAUNCHIMAGE_NAME").map(|name| launch::Options {
                name,
                is_for_phone: families.contains('1'),
                is_for_pad: families.contains('2'),
            }),
            accent_color: setting("GLOBAL_ACCENT_COLOR_NAME"),
            widget_background_color: setting("WIDGET_BACKGROUND_COLOR_NAME"),
            icon_files,
            minimum_os: self.minimum_os,
            in_car: &[],
            messages,
        };
        match standin::compile_catalogs(files, options) {
            Ok(catalogs) => report.warnings.extend(catalogs.compiled.warnings),
            Err(error) => report.errors.push(error.to_string()),
        }
    }

    fn data_model(&self, file: &Path, report: &mut Report) {
        let is_set = |name: &str| self.settings.text(&format!("MOMC_{name}")) == "YES";
        let quiet = core_data::Quiet {
            all: is_set("NO_WARNINGS"),
            inverse_relationships: is_set("NO_INVERSE_RELATIONSHIP_WARNINGS"),
            delete_rules: is_set("NO_DELETE_RULE_WARNINGS"),
        };
        let module = self.settings.text("PRODUCT_MODULE_NAME");
        match core_data::check(file, module, quiet) {
            Ok(warnings) => report.warnings.extend(warnings),
            Err(error) => report.errors.push(error.to_string()),
        }
    }

    fn strings(&self, file: &Path, report: &mut Report) {
        let table = file.file_stem().unwrap_or_default().to_string_lossy();
        let compiled = std::fs::read_to_string(file)
            .map_err(|error| error.to_string())
            .and_then(|text| crate::xcstrings::compile(&text, &table, &[]));
        match compiled {
            Ok(compiled) => {
                let warnings = compiled.warnings.iter();
                report
                    .warnings
                    .extend(warnings.map(|it| with_path(file, it)));
            }
            Err(error) => report.errors.push(with_path(file, &error)),
        }
    }
}

fn with_path(file: &Path, message: &str) -> String {
    let path = file.display().to_string();
    match message.starts_with(&path) {
        true => message.to_string(),
        false => format!("{path}: {message}"),
    }
}

/// Whether a file with these filters is in an app for iOS. One without a filter is in all.
fn is_for_ios(filters: &Value) -> bool {
    let is_ios = |it: &Value| it["platform"] == "ios" && it["environment"].is_null();
    filters.as_array().is_none_or(|it| it.iter().any(is_ios))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_or_the_folder_of_an_sdk_says_the_system() {
        for (sdk, expected) in [
            ("macosx", Some("macOS")),
            ("MacOSX", Some("macOS")),
            ("/SDKs/MacOSX27.2.sdk", Some("macOS")),
            ("/SDKs/MacOSX.sdk/", Some("macOS")),
            ("appletvsimulator", Some("tvOS")),
            ("/macosx/iPhoneOS.sdk", None),
            ("iphoneos", None),
            ("auto", None),
            ("", None),
        ] {
            let mut settings = ResolvedSettings::default();
            settings.settings.insert("SDKROOT".into(), sdk.into());
            assert_eq!(other_system(&settings), expected, "{sdk}");
        }
    }
}
