//! The `.pbxproj` object model and build-settings resolution.
//!
//! A pbxproj is a single top-level dictionary with an `objects` table mapping
//! 24-char hex object IDs to objects (each tagged by an `isa` type). We model
//! it generically, then provide typed views for the pieces `paron` cares about:
//! targets, build configurations, and build phases.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::accents::decomposed;
use crate::filetype;
use crate::formats::plist::{Plist, PlistDict, PlistError};
use crate::settings::{Assignments, ResolvedSettings, Scope, on_disk, standardized};

/// A parsed pbxproj document.
#[derive(Debug, Clone)]
pub struct PbxProject {
    /// The ID of the root `PBXProject` object.
    pub root_object_id: String,
    /// All objects, keyed by their 24-char hex ID.
    pub objects: BTreeMap<String, PbxObject>,
    /// The name of the `.xcodeproj`, or empty for a document read on its own.
    pub name: String,
}

/// A single object in the `objects` table.
#[derive(Debug, Clone)]
pub struct PbxObject {
    /// The object's ID (its key in the `objects` table).
    pub id: String,
    /// The object type, e.g. `PBXNativeTarget`.
    pub isa: String,
    /// All raw fields (including `isa`).
    pub fields: PlistDict,
}

impl PbxObject {
    pub fn get(&self, key: &str) -> Option<&Plist> {
        self.fields.get(key)
    }

    /// Return the value of `key` as an owned string, coerced from any scalar.
    pub fn string(&self, key: &str) -> Option<String> {
        match self.fields.get(key)? {
            Plist::String(s) | Plist::Scalar(_, s) => Some(s.clone()),
            Plist::Bool(b) => Some(if *b { "YES" } else { "NO" }.to_string()),
            _ => None,
        }
    }

    /// Return the value of `key` as a list of strings, if it is an array.
    pub fn strings(&self, key: &str) -> Option<Vec<String>> {
        match self.fields.get(key)? {
            Plist::Array(items) => {
                let mut out = Vec::with_capacity(items.len());
                for it in items {
                    if let Plist::String(s) = it {
                        out.push(s.clone());
                    }
                }
                Some(out)
            }
            Plist::String(s) => Some(vec![s.clone()]),
            _ => None,
        }
    }

    /// Return the IDs listed under `key` (an array of object references).
    pub fn ids(&self, key: &str) -> Vec<&str> {
        match self.fields.get(key) {
            Some(Plist::Array(items)) => items
                .iter()
                .filter_map(|it| match it {
                    Plist::String(s) => Some(s.as_str()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// What a walk of the group tree has found so far.
struct GroupPaths<'a> {
    /// The directory that holds the project, which `SOURCE_ROOT` names.
    base_dir: &'a Path,
    files: BTreeMap<String, PathBuf>,
    visited: BTreeSet<String>,
}

impl GroupPaths<'_> {
    /// Where `object` is, given the directory of the group that holds it.
    ///
    /// `Link/../a.m` is `a.m`, as in Xcode, also when `Link` is a symbolic link to a folder in another place.
    fn locate(&self, object: &PbxObject, group_dir: &Path, path: &str) -> PathBuf {
        let path = match object.string("sourceTree").as_deref() {
            Some("<absolute>") => PathBuf::from(path),
            Some("SOURCE_ROOT") => self.base_dir.join(path),
            _ => group_dir.join(path),
        };
        PathBuf::from(standardized(&path.to_string_lossy()))
    }
}

impl PbxProject {
    /// Parse a pbxproj document from raw bytes.
    pub fn parse(input: &[u8]) -> Result<Self, PlistError> {
        Self::from_plist(crate::formats::plist::parse(input)?)
    }

    /// The names of the configurations of the project itself, in its order.
    pub fn configuration_names(&self) -> Vec<String> {
        let list = self.configuration_list();
        list.map_or_else(Vec::new, |list| self.names_in(list))
    }

    /// The configuration of a build that names none and has no scheme.
    pub fn default_configuration(&self) -> Option<String> {
        self.default_in(self.configuration_list()?)
    }

    /// The configuration that Xcode takes in this project for a name: the one with the name, or the
    /// default when there is none.
    pub fn configuration_for(&self, name: &str) -> String {
        let is_known = self.configuration_names().iter().any(|it| it == name);
        let default = self.default_configuration().filter(|_| !is_known);
        default.unwrap_or_else(|| name.to_string())
    }

    /// The default of a list of configurations: the one it names, or `Release`, or the first one.
    /// Xcode 27.2 has these rules.
    pub fn default_in(&self, list: &PbxObject) -> Option<String> {
        let names = self.names_in(list);
        let named = list.string("defaultConfigurationName");
        [named, Some("Release".to_string())]
            .into_iter()
            .flatten()
            .find(|name| names.contains(name))
            .or_else(|| names.first().cloned())
    }

    fn names_in(&self, list: &PbxObject) -> Vec<String> {
        let ids = list.ids("buildConfigurations").into_iter();
        ids.filter_map(|id| self.object(id)?.string("name"))
            .collect()
    }

    fn configuration_list(&self) -> Option<&PbxObject> {
        let root = self.object(&self.root_object_id)?;
        self.object(&root.string("buildConfigurationList")?)
    }

    /// Build the object model from an already-parsed document. Both project
    /// formats end up here: `.pbxproj` from a property list, `.xcproj` from the
    /// objects that `xcproj` makes of it.
    pub fn from_plist(root: Plist) -> Result<Self, PlistError> {
        let root_dict = match root {
            Plist::Dict(d) => d,
            _ => return Err(PlistError::NotAProject("top-level dictionary")),
        };

        let root_object_id = root_dict
            .get("rootObject")
            .and_then(|v| v.as_str_value())
            .ok_or(PlistError::NotAProject("rootObject"))?
            .to_string();

        let Some(Plist::Dict(objs)) = root_dict.get("objects") else {
            return Err(PlistError::NotAProject("objects"));
        };
        let mut objects = BTreeMap::new();
        for (id, value) in objs.entries() {
            if let Plist::Dict(fields) = value {
                let isa = fields
                    .get("isa")
                    .and_then(|v| v.as_str_value())
                    .unwrap_or_default()
                    .to_string();
                objects.insert(
                    id.clone(),
                    PbxObject {
                        id: id.clone(),
                        isa,
                        fields: fields.clone(),
                    },
                );
            }
        }

        Ok(Self {
            root_object_id,
            objects,
            name: String::new(),
        })
    }

    /// The root `PBXProject` object.
    pub fn project(&self) -> Option<&PbxObject> {
        self.objects.get(&self.root_object_id)
    }

    /// The folder that the paths of the project start from. `base_dir` holds the `.xcodeproj`.
    pub fn directory(&self, base_dir: &Path) -> PathBuf {
        let folder = self.project().and_then(|it| it.string("projectDirPath"));
        match folder.filter(|it| !it.is_empty()) {
            Some(folder) => base_dir.join(folder),
            None => base_dir.to_path_buf(),
        }
    }

    /// Look an object up by its identifier.
    pub fn object(&self, id: &str) -> Option<&PbxObject> {
        self.objects.get(id)
    }

    /// All objects of a given `isa`.
    pub fn objects_of_type(&self, isa: &str) -> Vec<&PbxObject> {
        self.objects.values().filter(|o| o.isa == isa).collect()
    }

    /// The target of this project that makes the file `reference`.
    pub(crate) fn target_making(&self, reference: &PbxObject) -> Option<&PbxObject> {
        self.targets()
            .into_iter()
            .find(|target| target.string("productReference").as_ref() == Some(&reference.id))
    }

    /// The targets in the order of the project, also the ones that make no file of their own.
    pub fn targets(&self) -> Vec<&PbxObject> {
        let root = self.object(&self.root_object_id);
        let ids = root.map(|it| it.ids("targets")).unwrap_or_default();
        let targets = ids.iter().filter_map(|it| self.object(it));
        targets
            .filter(|it| ["PBXNativeTarget", "PBXAggregateTarget"].contains(&it.isa.as_str()))
            .collect()
    }

    /// Find a target by its `name` field.
    pub fn target(&self, name: &str) -> Option<&PbxObject> {
        self.targets()
            .into_iter()
            .find(|t| t.string("name").as_deref() == Some(name))
    }

    /// Refuse a file or a group that is in two groups, as Xcode does. A tool that changes the project
    /// can make this. Two times in one group is no error. Groups that are not below the main one are
    /// not checked.
    pub(crate) fn check_groups(&self) -> Result<(), String> {
        let main = self.project().and_then(|it| it.string("mainGroup"));
        let main = main.and_then(|id| self.object(&id));
        main.map_or(Ok(()), |main| {
            let mut parents = BTreeMap::from([(main.id.as_str(), "")]);
            self.check_group(main, &mut BTreeSet::from([main.id.as_str()]), &mut parents)
        })
    }

    /// All in the group comes before the group itself, as in Xcode. This decides which group the
    /// message names. `parents` has the group of each object.
    fn check_group<'a>(
        &'a self,
        group: &'a PbxObject,
        seen: &mut BTreeSet<&'a str>,
        parents: &mut BTreeMap<&'a str, &'a str>,
    ) -> Result<(), String> {
        let children = || {
            group
                .ids("children")
                .into_iter()
                .filter_map(|id| self.object(id))
        };
        for child in children() {
            if seen.insert(&child.id) {
                self.check_group(child, seen, parents)?;
            }
        }
        for child in children() {
            let parent = parents.insert(&child.id, &group.id);
            if parent.is_some_and(|it| it != group.id) {
                let name = child.string("name").or_else(|| child.string("path"));
                return Err(format!(
                    "The “{}” with ID “{}” has an invalid value for “children”. The reference \
                     \"{}\" is a member of more than one group, which is not allowed.",
                    group.isa,
                    group.id,
                    name.unwrap_or_default()
                ));
            }
        }
        Ok(())
    }

    /// Resolve every file reference in the project's group tree to an absolute
    /// path, starting from the project's `mainGroup`.
    ///
    /// The names are as the project writes them, because Xcode compares those with the
    /// settings that leave files out. Use [`on_disk`] before you read a file.
    pub(crate) fn resolve_all_file_paths(&self, base_dir: &Path) -> BTreeMap<String, PathBuf> {
        let mut paths = GroupPaths {
            base_dir,
            files: BTreeMap::new(),
            visited: BTreeSet::new(),
        };
        if let Some(id) = self.project().and_then(|p| p.string("mainGroup")) {
            self.walk_group(&id, base_dir, &mut paths);
        }
        // Xcode also finds a settings file that is in no group.
        for configuration in self.objects_of_type("XCBuildConfiguration") {
            let id = configuration.string("baseConfigurationReference");
            if let Some(file) = id.and_then(|id| self.objects.get(&id)) {
                let path = file.string("path").unwrap_or_default();
                let path = paths.locate(file, base_dir, &path);
                paths.files.entry(file.id.clone()).or_insert(path);
            }
        }
        paths.files
    }

    /// Depth-first walk of a group, recording the path of each file it holds.
    fn walk_group(&self, group_id: &str, dir: &Path, paths: &mut GroupPaths) {
        let Some(group) = self.objects.get(group_id) else {
            return;
        };
        // A group that holds itself, which a bad merge can leave behind.
        if !paths.visited.insert(group_id.to_string()) {
            return;
        }
        let group_dir = paths.locate(group, dir, &group.string("path").unwrap_or_default());
        for child_id in group.ids("children") {
            let Some(child) = self.objects.get(child_id) else {
                continue;
            };
            match child.isa.as_str() {
                // A variant group holds one file per language.
                "PBXGroup" | "PBXVariantGroup" => self.walk_group(child_id, &group_dir, paths),
                // A version group is one thing on disk, the `.xcdatamodeld`; its
                // children are the versions inside it.
                "PBXFileReference" | "XCVersionGroup" | "PBXFileSystemSynchronizedRootGroup" => {
                    let name = child
                        .string("path")
                        .or_else(|| child.string("name"))
                        .unwrap_or_default();
                    let path = paths.locate(child, &group_dir, &name);
                    paths.files.insert(child_id.to_string(), path);
                }
                _ => {} // products and other object types are not sources
            }
        }
    }

    /// Resolve the build settings for target `target_name` under configuration
    /// `config_name`, merging project- and target-level settings and expanding
    /// `$(VAR)` / `$(inherited)` references.
    pub fn resolve_settings(
        &self,
        target_name: &str,
        config_name: &str,
    ) -> Result<ResolvedSettings, ResolveError> {
        self.resolve_settings_in(target_name, config_name, &Scope::default())
    }

    /// Resolve the settings for one build: `scope` says what it is for.
    pub fn resolve_settings_in(
        &self,
        target_name: &str,
        config_name: &str,
        scope: &Scope,
    ) -> Result<ResolvedSettings, ResolveError> {
        let mut resolved = self.written_settings(target_name, config_name, scope)?;
        let moved = files_in_other_case(&resolved, &scope.project_dir);
        resolved.settings.extend(moved);
        Ok(resolved)
    }

    /// The settings with the paths as the project writes them, also where the disk has
    /// other upper and lower case letters.
    pub(crate) fn written_settings(
        &self,
        target_name: &str,
        config_name: &str,
        scope: &Scope,
    ) -> Result<ResolvedSettings, ResolveError> {
        let target = self
            .target(target_name)
            .ok_or_else(|| ResolveError::UnknownTarget(target_name.to_string()))?;

        let config_list_id = target
            .string("buildConfigurationList")
            .ok_or(ResolveError::MissingField("buildConfigurationList"))?;
        let config_list = self
            .objects
            .get(&config_list_id)
            .ok_or(ResolveError::MissingObject(config_list_id))?;

        let target_config_id =
            find_config(&self.objects, config_list, config_name).ok_or_else(|| {
                ResolveError::UnknownConfiguration(format!("{target_name}/{config_name}"))
            })?;
        let target_config = self
            .objects
            .get(target_config_id)
            .ok_or_else(|| ResolveError::MissingObject(target_config_id.to_string()))?;

        // Project-level configuration.
        let project = self.project().ok_or(ResolveError::NoProjectObject)?;
        let project_config_list_id = project
            .string("buildConfigurationList")
            .ok_or(ResolveError::MissingField("buildConfigurationList"))?;
        let project_config_list = self
            .objects
            .get(&project_config_list_id)
            .ok_or(ResolveError::MissingObject(project_config_list_id))?;
        let project_config_id = find_config(&self.objects, project_config_list, config_name)
            .ok_or_else(|| ResolveError::UnknownConfiguration(format!("project/{config_name}")))?;
        let project_config = self
            .objects
            .get(project_config_id)
            .ok_or_else(|| ResolveError::MissingObject(project_config_id.to_string()))?;

        let name = target
            .string("name")
            .unwrap_or_else(|| target_name.to_string());
        let product_type = target.string("productType").unwrap_or_default();
        let mut assignments = Assignments::default();
        for (key, value) in crate::settings::defaults(&product_type) {
            assignments.push(key, value, config_name, scope);
        }
        if let Some((key, folder)) = scope.default_folder() {
            assignments.push(key, &folder, config_name, scope);
        }
        if let Some(language) = project.string("developmentRegion") {
            assignments.push("DEVELOPMENT_LANGUAGE", &language, config_name, scope);
        }
        // Each level is stronger than the one before: the project, then the
        // target, and for both the `.xcconfig` file under the settings of its own.
        let paths = self.resolve_all_file_paths(&scope.project_dir);
        for configuration in [project_config, target_config] {
            let reference = configuration.string("baseConfigurationReference");
            // In a synchronized folder, the project names the folder and the file in it.
            let anchor = configuration.string("baseConfigurationReferenceAnchor");
            let relative = configuration.string("baseConfigurationReferenceRelativePath");
            let file = reference
                .and_then(|id| Some(on_disk(paths.get(&id)?)))
                .or_else(|| {
                    let folder = paths.get(&anchor?)?;
                    Some(on_disk(folder).join(relative?))
                });
            if let Some(path) = file {
                let entries = crate::xcconfig::read(&path, &scope.project_dir);
                for (key, value) in entries.map_err(ResolveError::Xcconfig)? {
                    assignments.push(&key, &value, config_name, scope);
                }
            }
            for (key, value) in own_settings(configuration) {
                assignments.push(key, &value, config_name, scope);
            }
        }
        let developer_dir = developer_directory().unwrap_or_default();
        for (key, value) in [
            ("TARGET_NAME", name.as_str()),
            ("PROJECT_NAME", &self.name),
            ("CONFIGURATION", config_name),
            ("PRODUCT_TYPE", &product_type),
            ("DEVELOPER_DIR", &developer_dir),
        ] {
            assignments.push(key, value, config_name, scope);
        }
        for (key, value) in scope.facts() {
            assignments.push(key, &value, config_name, scope);
        }
        for (key, value) in &scope.overrides {
            assignments.push(key, value, config_name, scope);
        }
        let mut settings = assignments.resolve();
        if settings.get("INSTALL_PATH").is_none_or(String::is_empty) {
            if scope.is_for_scheme {
                assignments.change_default("SKIP_INSTALL", "YES");
            } else {
                // For a build, this is stronger than what the project or the command line says.
                assignments.push("SKIP_INSTALL", "YES", config_name, scope);
            }
            settings = assignments.resolve();
        }
        Ok(ResolvedSettings {
            target: target_name.to_string(),
            configuration: config_name.to_string(),
            settings,
        })
    }
}

/// The settings that name one file of the project.
const FILES: [&str; 6] = [
    "CODE_SIGN_ENTITLEMENTS",
    "GCC_PREFIX_HEADER",
    "INFOPLIST_FILE",
    "MODULEMAP_FILE",
    "MODULEMAP_PRIVATE_FILE",
    "SWIFT_OBJC_BRIDGING_HEADER",
];

/// The settings that name a file which the disk has in another case, with its real path.
pub(crate) fn files_in_other_case(
    settings: &ResolvedSettings,
    project_dir: &Path,
) -> Vec<(String, String)> {
    let moved = |name: &&str| {
        let value = settings.text(name);
        let path = project_dir.join(value);
        let found = on_disk(&path);
        let is_moved = !value.is_empty() && found != path;
        is_moved.then(|| (name.to_string(), found.to_string_lossy().into_owned()))
    };
    FILES.iter().filter_map(moved).collect()
}

/// The name that the project gives to a file, when the disk has it in another case. The
/// copy in the app has the name of the project, as with Xcode.
pub(crate) fn other_name(written: &Path, found: &Path) -> Option<String> {
    let name = written.file_name()?;
    (found.file_name() != Some(name)).then(|| name.to_string_lossy().into_owned())
}

/// The Xcode developer directory, from `$DEVELOPER_DIR` or `xcode-select`.
fn developer_directory() -> Option<String> {
    if let Ok(dir) = std::env::var("DEVELOPER_DIR")
        && !dir.is_empty()
    {
        return Some(dir);
    }
    let output = std::process::Command::new("xcode-select")
        .arg("-p")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() { None } else { Some(text) }
}

#[derive(Debug)]
pub enum ResolveError {
    UnknownTarget(String),
    UnknownConfiguration(String),
    MissingField(&'static str),
    MissingObject(String),
    NoProjectObject,
    /// An `.xcconfig` file that cannot be read, or that includes one that cannot.
    Xcconfig(String),
}

impl std::fmt::Display for ResolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ResolveError::UnknownTarget(t) => write!(f, "unknown target '{t}'"),
            ResolveError::UnknownConfiguration(c) => write!(f, "unknown configuration '{c}'"),
            ResolveError::MissingField(field) => write!(f, "missing field '{field}'"),
            ResolveError::MissingObject(id) => write!(f, "missing object {id}"),
            ResolveError::NoProjectObject => write!(f, "no PBXProject root object"),
            ResolveError::Xcconfig(problem) => f.write_str(problem),
        }
    }
}

impl std::error::Error for ResolveError {}

/// Find a configuration ID by name within an `XCConfigurationList`.
fn find_config<'a>(
    objects: &BTreeMap<String, PbxObject>,
    config_list: &'a PbxObject,
    config_name: &str,
) -> Option<&'a str> {
    for id in config_list.ids("buildConfigurations") {
        if let Some(obj) = objects.get(id)
            && obj.string("name").as_deref() == Some(config_name)
        {
            return Some(id);
        }
    }
    None
}

/// The `buildSettings` of a configuration. Xcode applies them in the order of their
/// names, so that `A[sdk=iphoneos*]` comes after `A` and inherits from it.
fn own_settings(config: &PbxObject) -> BTreeMap<&String, String> {
    let Some(Plist::Dict(settings)) = config.get("buildSettings") else {
        return BTreeMap::new();
    };
    settings
        .entries()
        .iter()
        .map(|(key, value)| (key, plist_to_setting_string(value)))
        .collect()
}

/// The number of the folder that a copy-files phase fills. A project of Xcode 27 can have a
/// word in its place.
pub(crate) fn subfolder(phase: &PbxObject) -> Option<String> {
    let Some(word) = phase.string("dstSubfolder") else {
        return phase.string("dstSubfolderSpec");
    };
    let number = match word.as_str() {
        "None" => "0",
        "Wrapper" => "1",
        "Executables" => "6",
        "Resources" => "7",
        "Frameworks" => "10",
        "SharedFrameworks" => "11",
        "SharedSupport" => "12",
        "PlugIns" => "13",
        "Java" => "15",
        "Product" => "16",
        // Xcode does not open a project with another word.
        _ => return Some(word),
    };
    Some(number.to_string())
}

/// What the project says about a file in one phase, such as its `ATTRIBUTES`.
pub(crate) fn settings_of(file: &PbxObject, name: &str) -> Vec<String> {
    let Some(Plist::Dict(settings)) = file.get("settings") else {
        return Vec::new();
    };
    settings.get(name).map(strings_of).unwrap_or_default()
}

/// The strings of a value that is a list or one string.
pub(crate) fn strings_of(value: &Plist) -> Vec<String> {
    match value {
        Plist::Array(items) => items
            .iter()
            .filter_map(|item| item.as_str_value().map(str::to_string))
            .collect(),
        other => other
            .as_str_value()
            .map(str::to_string)
            .into_iter()
            .collect(),
    }
}

/// Whether this is the folder of a Swift package.
pub(crate) fn is_swift_package(folder: &Path) -> bool {
    folder.join("Package.swift").is_file()
}

/// The paths in a synchronized folder, relative to it: its files, the folders that a
/// build takes as one thing, among them Swift packages, and the ones in `whole`, which
/// the project wants copied as they are and which have accents of their own. As in Xcode, a link to a folder is one thing too.
pub(crate) fn list_folder(folder: &Path, prefix: &str, whole: &[String], found: &mut Vec<String>) {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| !matches!(name.as_str(), ".DS_Store" | ".git" | ".svn" | "CVS"))
        .filter(|name| !name.ends_with('~'))
        .collect();
    names.sort();
    for name in names {
        let path = folder.join(&name);
        let relative = format!("{prefix}{name}");
        let is_one = path.is_symlink() || filetype::is_package(&path) || is_swift_package(&path);
        if path.is_dir() && !is_one && !whole.contains(&decomposed(&relative)) {
            list_folder(&path, &format!("{relative}/"), whole, found);
        } else {
            found.push(relative);
        }
    }
}

pub(crate) fn plist_to_setting_string(value: &Plist) -> String {
    match value {
        Plist::String(s) | Plist::Scalar(_, s) => s.clone(),
        Plist::Bool(b) => if *b { "YES" } else { "NO" }.to_string(),
        Plist::Array(items) => items
            .iter()
            .map(plist_to_setting_string)
            .collect::<Vec<_>>()
            .join(" "),
        Plist::Dict(_) => String::new(),
    }
}

#[cfg(test)]
mod resolver_coverage {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("paron_pbxproj_{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A project with a group tree, a target and build settings, as Xcode writes
    /// one.
    fn project(extra_settings: &str) -> PbxProject {
        let text = format!(
            r#"// !$*UTF8*$!
{{
	objects = {{
		A1 = {{isa = PBXProject; mainGroup = G1; targets = (T1); buildConfigurationList = L1; }};
		L1 = {{isa = XCConfigurationList; buildConfigurations = (C1); }};
		C1 = {{isa = XCBuildConfiguration; name = Debug; buildSettings = {{
			PRODUCT_NAME = "$(TARGET_NAME)";
			HEADER_SEARCH_PATHS = ("$(inherited)", "/project/include");
			{extra_settings}
		}}; }};
		G1 = {{isa = PBXGroup; children = (G2, F3); sourceTree = "<group>"; }};
		G2 = {{isa = PBXGroup; children = (F1); path = Sources; sourceTree = "<group>"; }};
		F1 = {{isa = PBXFileReference; path = "main.m"; sourceTree = "<group>"; }};
		F3 = {{isa = PBXFileReference; path = "Top.swift"; sourceTree = SOURCE_ROOT; }};
		T1 = {{isa = PBXNativeTarget; name = App;
		      buildConfigurationList = L2; productType = "com.apple.product-type.application"; }};
		L2 = {{isa = XCConfigurationList; buildConfigurations = (C2); }};
		C2 = {{isa = XCBuildConfiguration; name = Debug; buildSettings = {{
			HEADER_SEARCH_PATHS = ("$(inherited)", "$(SRCROOT)/target");
		}}; }};
	}};
	rootObject = A1;
}}"#
        );
        PbxProject::parse(text.as_bytes()).expect("parse the synthetic project")
    }

    fn in_repo() -> Scope {
        Scope {
            project_dir: PathBuf::from("/repo"),
            ..Scope::default()
        }
    }

    #[test]
    fn a_file_is_below_its_group_or_below_the_project() {
        let paths = project("").resolve_all_file_paths(Path::new("/repo"));
        assert_eq!(paths["F1"], Path::new("/repo/Sources/main.m"));
        assert_eq!(paths["F3"], Path::new("/repo/Top.swift"));
    }

    /// The groups, the order and the words are the ones of Xcode 27.2.
    #[test]
    fn a_file_in_two_groups_is_an_error() {
        let check = |groups: &str| {
            app(
                "",
                &format!("{groups} F = {{isa = PBXFileReference; path = a.swift; }};"),
            )
            .check_groups()
        };
        let group = |id: &str, children: &str| {
            format!("{id} = {{isa = PBXGroup; path = {id}; children = ({children}); }};")
        };
        for (groups, expected) in [
            (
                vec![("G1", "A, B"), ("A", "F"), ("B", "F")],
                Some(("B", "a.swift")),
            ),
            (
                vec![("G1", "B, A"), ("A", "F"), ("B", "F")],
                Some(("A", "a.swift")),
            ),
            (
                vec![("G1", "B, A"), ("A", "C"), ("B", "F"), ("C", "F")],
                Some(("C", "a.swift")),
            ),
            (vec![("G1", "F, A"), ("A", "F")], Some(("G1", "a.swift"))),
            (vec![("G1", "A, F"), ("A", "F")], Some(("G1", "a.swift"))),
            (
                vec![("G1", "A, B"), ("A", "C"), ("B", "C"), ("C", "F")],
                Some(("B", "C")),
            ),
            (vec![("G1", "A"), ("A", "F, A")], Some(("G1", "A"))),
            (vec![("G1", "A, A"), ("A", "F, F")], None),
            // Xcode crashes.
            (vec![("G1", "A"), ("A", "F, G1")], Some(("A", "G1"))),
            // The project does not use the group B.
            (vec![("G1", "A"), ("A", "F"), ("B", "F")], None),
        ] {
            let text: String = groups.iter().map(|(id, all)| group(id, all)).collect();
            let expected = expected.map_or(Ok(()), |(group, child)| {
                Err(format!(
                    "The “PBXGroup” with ID “{group}” has an invalid value for “children”. The \
                     reference \"{child}\" is a member of more than one group, which is not \
                     allowed."
                ))
            });
            assert_eq!(check(&text), expected, "{groups:?}");
        }
    }

    /// A project whose target `App` has these phases and objects.
    fn app(phases: &str, objects: &str) -> PbxProject {
        let text = format!(
            "{{ objects = {{
                A1 = {{isa = PBXProject; mainGroup = G1; targets = (T1); }};
                T1 = {{isa = PBXNativeTarget; name = App; {phases} }};
                {objects}
            }}; rootObject = A1; }}"
        );
        PbxProject::parse(text.as_bytes()).expect("parses")
    }

    #[test]
    fn a_configuration_file_in_a_synchronized_folder_is_read() {
        let dir = temp_dir("synchronized-xcconfig");
        std::fs::create_dir_all(dir.join("App")).unwrap();
        std::fs::write(dir.join("App/Debug.xcconfig"), "FROM_FILE = 1\n").unwrap();
        let project = app(
            "buildConfigurationList = L1;",
            "G1 = {isa = PBXGroup; children = (R1); sourceTree = \"<group>\"; };
             R1 = {isa = PBXFileSystemSynchronizedRootGroup; path = App; sourceTree = \"<group>\"; };
             A1 = {isa = PBXProject; mainGroup = G1; targets = (T1); buildConfigurationList = L1; };
             L1 = {isa = XCConfigurationList; buildConfigurations = (C1); };
             C1 = {isa = XCBuildConfiguration; name = Debug; buildSettings = { };
                baseConfigurationReferenceAnchor = R1;
                baseConfigurationReferenceRelativePath = Debug.xcconfig; };",
        );
        let scope = Scope {
            project_dir: dir.clone(),
            ..Scope::default()
        };
        let settings = project.resolve_settings_in("App", "Debug", &scope);
        assert_eq!(settings.expect("resolves").text("FROM_FILE"), "1");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_configuration_file_in_no_group_is_read() {
        let dir = temp_dir("lost-xcconfig");
        std::fs::write(dir.join("Lost.xcconfig"), "FROM_FILE = 1\n").unwrap();
        let project = app(
            "buildConfigurationList = L1;",
            "G1 = {isa = PBXGroup; children = (); sourceTree = \"<group>\"; };
             F1 = {isa = PBXFileReference; path = Lost.xcconfig; sourceTree = \"<group>\"; };
             A1 = {isa = PBXProject; mainGroup = G1; targets = (T1); buildConfigurationList = L1; };
             L1 = {isa = XCConfigurationList; buildConfigurations = (C1); };
             C1 = {isa = XCBuildConfiguration; name = Debug; buildSettings = { };
                baseConfigurationReference = F1; };",
        );
        let scope = Scope {
            project_dir: dir.clone(),
            ..Scope::default()
        };
        let settings = project.resolve_settings_in("App", "Debug", &scope);
        assert_eq!(settings.expect("resolves").text("FROM_FILE"), "1");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_path_through_a_symbolic_link_goes_back_to_the_folder_of_the_link() {
        // Measured with Xcode 27.2. CocoaPods writes such groups for a package in a workspace of yarn.
        let dir = temp_dir("through-link");
        std::fs::create_dir_all(dir.join("Elsewhere/Package")).unwrap();
        std::os::unix::fs::symlink("Elsewhere/Package", dir.join("Link")).unwrap();
        std::fs::write(dir.join("App.xcconfig"), "FROM = project\n").unwrap();
        std::fs::write(dir.join("Elsewhere/App.xcconfig"), "FROM = elsewhere\n").unwrap();
        let project = app(
            "buildConfigurationList = L1;",
            "G1 = {isa = PBXGroup; children = (G2); sourceTree = \"<group>\"; };
             G2 = {isa = PBXGroup; children = (F1); path = Link; sourceTree = \"<group>\"; };
             F1 = {isa = PBXFileReference; path = \"../App.xcconfig\"; sourceTree = \"<group>\"; };
             A1 = {isa = PBXProject; mainGroup = G1; targets = (T1); buildConfigurationList = L1; };
             L1 = {isa = XCConfigurationList; buildConfigurations = (C1); };
             C1 = {isa = XCBuildConfiguration; name = Debug; buildSettings = { };
                baseConfigurationReference = F1; };",
        );
        let scope = Scope {
            project_dir: dir.clone(),
            ..Scope::default()
        };
        let settings = project.resolve_settings_in("App", "Debug", &scope);
        assert_eq!(settings.expect("resolves").text("FROM"), "project");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_group_can_be_below_the_project_or_hold_itself() {
        let project = app(
            "",
            r#"G1 = {isa = PBXGroup; children = (G2); sourceTree = "<group>"; };
               G2 = {isa = PBXGroup; children = (G2, G1, F1, G3); path = App; sourceTree = "<group>"; };
               F1 = {isa = PBXFileReference; path = "a.m"; sourceTree = "<group>"; };
               G3 = {isa = PBXGroup; path = Other; children = (F2); sourceTree = SOURCE_ROOT; };
               F2 = {isa = PBXFileReference; path = "b.m"; sourceTree = "<group>"; };"#,
        );
        let paths = project.resolve_all_file_paths(Path::new("/repo"));
        assert_eq!(paths["F1"], Path::new("/repo/App/a.m"));
        assert_eq!(paths["F2"], Path::new("/repo/Other/b.m"));
    }

    #[test]
    fn a_settings_file_in_another_case_is_read() {
        // Measured with Xcode 27.2 on a disk that does not see the case.
        let dir = temp_dir("case");
        std::fs::create_dir(dir.join("Config")).unwrap();
        for (file, text) in [
            ("Config/Info.plist", ""),
            ("Config/App.xcconfig", "#include \"base.xcconfig\"\n"),
            ("Config/Base.xcconfig", "LEVEL = base\n"),
        ] {
            std::fs::write(dir.join(file), text).unwrap();
        }
        let project = app(
            "buildConfigurationList = L1;",
            "G1 = {isa = PBXGroup; children = (F1); sourceTree = \"<group>\"; };
             F1 = {isa = PBXFileReference; path = config/app.xcconfig; sourceTree = \"<group>\"; };
             A1 = {isa = PBXProject; mainGroup = G1; targets = (T1); buildConfigurationList = L1; };
             L1 = {isa = XCConfigurationList; buildConfigurations = (C1); };
             C1 = {isa = XCBuildConfiguration; name = Debug; baseConfigurationReference = F1;
                buildSettings = { INFOPLIST_FILE = config/info.plist; }; };",
        );
        let scope = Scope {
            project_dir: dir.clone(),
            ..Scope::default()
        };
        let settings = project.resolve_settings_in("App", "Debug", &scope).unwrap();
        assert_eq!(settings.text("LEVEL"), "base");
        assert!(dir.join(settings.text("INFOPLIST_FILE")).is_file());
    }

    #[test]
    fn a_setting_that_names_itself_inherits() {
        let project = project(r#"OTHER_LDFLAGS = "$(OTHER_LDFLAGS) -lz $(OTHER_LDFLAGS)";"#);
        let settings = project
            .resolve_settings_in("App", "Debug", &in_repo())
            .unwrap();
        assert_eq!(settings.text("OTHER_LDFLAGS"), " -lz ");
    }

    #[test]
    fn a_product_without_a_place_is_not_installed() {
        let fixture = "../../fixtures/HelloTests/HelloTests.xcodeproj/project.pbxproj";
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join(fixture);
        let other = PbxProject::parse(&std::fs::read(fixture).unwrap()).unwrap();
        let app = project("");
        let install = crate::settings::Install::new("/out".into(), "/objects".as_ref(), "it");
        let nowhere = "/objects/UninstalledProducts/it";
        for (project, target, path, skip, expected) in [
            (&app, "App", None, "NO", "/out/Applications"),
            (&app, "App", Some(""), "YES", nowhere),
            (&app, "App", Some("$(NOTHING)"), "YES", nowhere),
            (&other, "HelloTests", None, "YES", nowhere),
            (&other, "HelloTests", Some("/X"), "NO", "/out/X"),
        ] {
            // The scripts of a scheme get the value of the project, if there is one.
            for (is_for_scheme, own, skip) in [
                (false, None, skip),
                (false, Some("NO"), skip),
                (true, None, skip),
                (true, Some("$(inherited)"), skip),
                (true, Some("NO"), "NO"),
                (true, Some("$(NOTHING)"), ""),
            ] {
                let mut scope = in_repo();
                scope.is_for_scheme = is_for_scheme;
                let all = [
                    ("OTHER", Some("$(SKIP_INSTALL)")),
                    ("INSTALL_PATH", path),
                    ("SKIP_INSTALL", own),
                ];
                let set = all.iter().filter_map(|(key, value)| Some((key, (*value)?)));
                let set = set.map(|(key, value)| (key.to_string(), value.to_string()));
                scope.overrides.extend(set);
                let settings = project.resolve_settings_in(target, "Debug", &scope);
                let settings = settings.unwrap();
                let what = format!("{target} {path:?} {own:?} {is_for_scheme}");
                assert_eq!(settings.text("SKIP_INSTALL"), skip, "{what}");
                assert_eq!(settings.text("OTHER"), skip, "{what}");
                let folder = install.clone().for_target(&settings).folder;
                assert_eq!(folder, Path::new(expected), "{what}");
            }
        }
    }

    #[test]
    fn settings_that_double_each_other_stay_small() {
        use std::fmt::Write;
        let mut chain = "S0 = \"0123456789\";".to_string();
        for index in 1..64 {
            let previous = index - 1;
            write!(chain, "S{index} = \"$(S{previous})$(S{previous})\";").unwrap();
        }
        let settings = project(&chain)
            .resolve_settings_in("App", "Debug", &in_repo())
            .unwrap();
        for (key, value) in &settings.settings {
            assert!(value.len() <= 1 << 20, "{key} is {}", value.len());
        }
    }

    #[test]
    fn inherited_paths_are_joined_not_replaced() {
        let project = project("");
        let settings = project
            .resolve_settings_in("App", "Debug", &in_repo())
            .expect("resolves");
        // What the target inherits from the project first, then its own entry.
        assert_eq!(
            settings.list("HEADER_SEARCH_PATHS"),
            ["/project/include", "/repo/target"]
        );
    }

    #[test]
    fn a_setting_with_a_condition_is_only_for_the_builds_it_names() {
        let project = project(
            r#""OTHER_LDFLAGS[sdk=iphoneos*]" = "$(inherited) -lphone"; "OTHER_LDFLAGS" = "-lplain";"#,
        );
        let flags = |sdk: Option<&str>| {
            let scope = Scope {
                sdk: sdk.map(str::to_string),
                ..in_repo()
            };
            let settings = project
                .resolve_settings_in("App", "Debug", &scope)
                .expect("resolves");
            settings.text("OTHER_LDFLAGS").to_string()
        };
        assert_eq!(flags(None), "-lplain");
        assert_eq!(flags(Some("iphonesimulator27.2")), "-lplain");
        assert_eq!(flags(Some("iphoneos27.2")), "-lplain -lphone");
    }

    #[test]
    fn a_target_wins_from_the_project_and_from_its_own_xcconfig() {
        // The order that `xcodebuild -showBuildSettings` of Xcode 27.2 gives.
        let dir = std::env::temp_dir().join("paron_levels");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("P.xcconfig"), "V = $(inherited) pfile\nONLY = p\n").unwrap();
        std::fs::write(dir.join("T.xcconfig"), "V = tfile $(inherited)\n").unwrap();
        let text = r#"{ objects = {
            A1 = {isa = PBXProject; mainGroup = G1; targets = (T1); buildConfigurationList = L1; };
            G1 = {isa = PBXGroup; children = (F1, F2); sourceTree = "<group>"; };
            F1 = {isa = PBXFileReference; path = P.xcconfig; sourceTree = "<group>"; };
            F2 = {isa = PBXFileReference; path = T.xcconfig; sourceTree = "<group>"; };
            L1 = {isa = XCConfigurationList; buildConfigurations = (C1); };
            C1 = {isa = XCBuildConfiguration; name = Debug; baseConfigurationReference = F1;
                  buildSettings = {V = ("$(inherited)", proj); }; };
            T1 = {isa = PBXNativeTarget; name = App; buildConfigurationList = L2; };
            L2 = {isa = XCConfigurationList; buildConfigurations = (C2); };
            C2 = {isa = XCBuildConfiguration; name = Debug; baseConfigurationReference = F2;
                  buildSettings = {V = "targ $(inherited)"; ONLY = "$(inherited)$(TARGET_NAME)"; }; };
        }; rootObject = A1; }"#;
        let project = PbxProject::parse(text.as_bytes()).expect("parses");
        let scope = Scope {
            project_dir: dir.clone(),
            ..Scope::default()
        };
        let settings = project
            .resolve_settings_in("App", "Debug", &scope)
            .expect("resolves");
        assert_eq!(settings.list("V"), ["targ", "tfile", "pfile", "proj"]);
        assert_eq!(settings.text("ONLY"), "pApp");

        // A build without the settings of a file is not the one asked for.
        std::fs::remove_file(dir.join("T.xcconfig")).unwrap();
        let error = project
            .resolve_settings_in("App", "Debug", &scope)
            .expect_err("a missing file is an error");
        assert!(error.to_string().contains("T.xcconfig"), "{error}");
    }

    #[test]
    fn the_names_of_a_product_follow_from_the_target() {
        let settings = project("")
            .resolve_settings_in("App", "Debug", &in_repo())
            .expect("resolves");
        for (name, value) in [
            ("PRODUCT_NAME", "App"),
            ("PRODUCT_MODULE_NAME", "App"),
            ("EXECUTABLE_PATH", "App.app/App"),
            ("FULL_PRODUCT_NAME", "App.app"),
            ("UNLOCALIZED_RESOURCES_FOLDER_PATH", "App.app"),
            ("CONFIGURATION", "Debug"),
            ("SRCROOT", "/repo"),
        ] {
            assert_eq!(settings.text(name), value, "{name}");
        }
    }
}
