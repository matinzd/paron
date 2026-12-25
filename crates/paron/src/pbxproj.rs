//! The `.pbxproj` object model and build-settings resolution.
//!
//! A pbxproj is a single top-level dictionary with an `objects` table mapping
//! 24-char hex object IDs to objects (each tagged by an `isa` type). We model
//! it generically, then provide typed views for the pieces `paron` cares about:
//! targets, build configurations, and build phases.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::filetype::{self, Lang, Rule};
use crate::formats::plist::{Plist, PlistDict, PlistError};
use crate::settings::{Assignments, ResolvedSettings, Scope, on_disk};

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

/// A resource in a target's resources build phase.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Resource {
    /// The file on disk.
    pub source: PathBuf,
    /// Where it belongs inside the bundle, relative to its root, when that is
    /// not simply its file name (a localised resource goes in `<lang>.lproj/`).
    pub destination: Option<String>,
}

impl Resource {
    fn on_disk(self) -> Self {
        let source = on_disk(&self.source);
        let destination = self
            .destination
            .or_else(|| other_name(&self.source, &source));
        Self {
            source,
            destination,
        }
    }
}

/// A package the project fetches, and how it is pinned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemotePackage {
    pub url: String,
    /// `upToNextMajorVersion`, `upToNextMinorVersion`, `exactVersion`, `branch`,
    /// `revision` or `range`.
    pub kind: String,
    pub version: Option<String>,
    pub branch: Option<String>,
    pub revision: Option<String>,
}

/// A shell script phase, and what it declares it reads and writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptPhase {
    pub name: String,
    pub script: String,
    /// What runs the script, with its arguments: `/bin/sh`.
    pub shell: String,
    /// Whether it is for install builds only, such as an archive.
    pub is_for_install: bool,
    /// Whether it runs before the sources phase rather than after it.
    pub before_sources: bool,
    pub input_paths: Vec<String>,
    pub output_paths: Vec<String>,
    /// `.xcfilelist` files: one path per line, `#` for comments.
    pub input_file_lists: Vec<String>,
    pub output_file_lists: Vec<String>,
}

/// A file that a copy-files phase places.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyFile {
    /// The file on disk.
    pub source: PathBuf,
    /// The folder it belongs in, relative to the bundle (`Frameworks`, `PlugIns`, or
    /// empty for its root) or absolute.
    pub destination: PathBuf,
    /// The name of the copy, when the project writes it in another case than the disk.
    pub name: Option<String>,
    /// Whether the copy gets a signature of its own (`CodeSignOnCopy`).
    pub is_signed: bool,
    /// Whether the copy is without what only a compiler reads (`RemoveHeadersOnCopy`).
    pub is_without_headers: bool,
}

impl CopyFile {
    /// Where the copy is, in the bundle or the folder `root`.
    pub fn target(&self, root: &Path) -> PathBuf {
        let folder = root.join(&self.destination);
        match &self.name {
            Some(name) => folder.join(name),
            None => folder.join(self.source.file_name().unwrap_or_default()),
        }
    }
}

/// The headers that a framework gives to the code that uses it, with the paths that the
/// project writes: their names are the ones in the framework.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Headers {
    pub public: Vec<PathBuf>,
    pub private: Vec<PathBuf>,
}

/// The product of each target that is built already, by the name of the target.
pub type ProductPaths = BTreeMap<String, PathBuf>;

/// A source file belonging to a target, with its resolved absolute path.
#[derive(Debug, Clone)]
pub struct SourceFile {
    /// Absolute filesystem path.
    pub path: PathBuf,
    /// The type that the project records, or else the one of the extension, e.g.
    /// `sourcecode.swift`.
    pub file_type: String,
    /// The compiler flags that the project gives this file only, as they are written.
    pub flags: String,
}

impl SourceFile {
    fn on_disk(self) -> Self {
        let path = on_disk(&self.path);
        Self { path, ..self }
    }

    /// The language to compile the file as, if a compiler here takes it.
    pub fn language(&self) -> Option<Lang> {
        match filetype::rule(&self.file_type) {
            Rule::Compile(language) => Some(language),
            _ => None,
        }
    }
}

/// A file of a folder that Xcode keeps in step with the disk
/// (`PBXFileSystemSynchronizedRootGroup`): the project names only the folder.
struct SynchronizedFile {
    /// Where it is, with the folder as the project writes it.
    path: PathBuf,
    /// Its place in the bundle, when that is not its file name.
    destination: Option<String>,
    file_type: String,
    flags: String,
    /// Whether the app starts when this library is not there.
    is_weak: bool,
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
    fn locate(&self, object: &PbxObject, group_dir: &Path, path: &str) -> PathBuf {
        match object.string("sourceTree").as_deref() {
            Some("<absolute>") => PathBuf::from(path),
            Some("SOURCE_ROOT") => self.base_dir.join(path),
            _ => group_dir.join(path),
        }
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
    /// formats end up here: `.pbxproj` from a property list, `.xcproj` from JSON
    /// converted to the same shape.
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

    /// Look an object up by its identifier.
    pub fn object(&self, id: &str) -> Option<&PbxObject> {
        self.objects.get(id)
    }

    /// All objects of a given `isa`.
    pub fn objects_of_type(&self, isa: &str) -> Vec<&PbxObject> {
        self.objects.values().filter(|o| o.isa == isa).collect()
    }

    /// The build phases of a target.
    pub(crate) fn phases(&self, target_name: &str) -> Vec<&PbxObject> {
        let phases = self
            .target(target_name)
            .map_or_else(Vec::new, |target| target.ids("buildPhases"));
        phases
            .into_iter()
            .filter_map(|id| self.objects.get(id))
            .collect()
    }

    /// The files of a build phase, each with its build file: the object that holds what
    /// the target wants for this file only. A file that is for other platforms than iOS
    /// is left out.
    pub(crate) fn files_of(&self, phase: &PbxObject) -> Vec<(&PbxObject, &PbxObject)> {
        phase
            .ids("files")
            .into_iter()
            .filter_map(|id| self.objects.get(id))
            .filter(|file| is_object_for_ios(file))
            .filter_map(|file| {
                let reference = self.objects.get(&file.string("fileRef")?)?;
                Some((file, reference))
            })
            .collect()
    }

    /// The files of a target's build phases of one kind, without the products that
    /// [`crate::left_out`] reports.
    fn phase_files(&self, target_name: &str, phase_isa: &str) -> Vec<(&PbxObject, &PbxObject)> {
        self.phases(target_name)
            .into_iter()
            .filter(|phase| phase.isa == phase_isa)
            .flat_map(|phase| self.files_of(phase))
            .filter(|(_, reference)| !self.is_unbuilt_product(reference))
            .collect()
    }

    /// The target of this project that makes the file `reference`.
    pub(crate) fn target_making(&self, reference: &PbxObject) -> Option<&PbxObject> {
        self.targets()
            .into_iter()
            .find(|target| target.string("productReference").as_ref() == Some(&reference.id))
    }

    /// Whether a target of this project makes the file, and a build of another target
    /// does not make it first.
    fn is_unbuilt_product(&self, reference: &PbxObject) -> bool {
        self.target_making(reference)
            .and_then(|target| target.string("name"))
            .is_some_and(|name| !self.is_library(&name))
    }

    /// The files of a variant group, one for each language: the reference, its path, and
    /// where it goes, such as `en.lproj/Main.strings`.
    fn variants<'a>(
        &'a self,
        group: &PbxObject,
        all_paths: &'a BTreeMap<String, PathBuf>,
    ) -> Vec<(&'a PbxObject, &'a Path, String)> {
        let group_name = group.string("name").unwrap_or_default();
        group
            .ids("children")
            .into_iter()
            .filter_map(|id| Some((self.objects.get(id)?, all_paths.get(id)?)))
            .map(|(child, path)| {
                let language = child.string("name").unwrap_or_default();
                // The base may be a storyboard and its translations `.strings`, so the
                // name is the file's own.
                let name = path
                    .file_name()
                    .map_or(group_name.as_str().into(), |name| name.to_string_lossy());
                let destination = if language.is_empty() {
                    group_name.clone()
                } else {
                    format!("{language}.lproj/{name}")
                };
                (child, path.as_path(), destination)
            })
            .collect()
    }

    /// The type of a file reference: the one the project records, or the one of its
    /// extension.
    fn type_of(reference: &PbxObject, path: &Path) -> String {
        reference
            .string("explicitFileType")
            .or_else(|| reference.string("lastKnownFileType"))
            .unwrap_or_else(|| filetype::type_of(path).to_string())
    }

    /// Files and directories a target's "Copy Bundle Resources" phase names,
    /// resolved to absolute paths, with the resources that are listed with the sources
    /// and those of synchronized folders. These go into the `.app` bundle.
    pub fn resolve_resources(&self, base_dir: &Path, target_name: &str) -> Vec<Resource> {
        let resources = self.written_resources(base_dir, target_name).into_iter();
        resources.map(Resource::on_disk).collect()
    }

    /// The resources of a target that its settings do not leave out.
    pub fn resources_to_build(
        &self,
        base_dir: &Path,
        settings: &ResolvedSettings,
    ) -> Vec<Resource> {
        let mut resources = self.written_resources(base_dir, &settings.target);
        resources.retain(|resource| !settings.leaves_out(&resource.source));
        resources.into_iter().map(Resource::on_disk).collect()
    }

    /// The resources of a target, with the paths that the project writes.
    fn written_resources(&self, base_dir: &Path, target_name: &str) -> Vec<Resource> {
        let all_paths = self.resolve_all_file_paths(base_dir);
        let mut resources = Vec::new();
        for phase in ["PBXResourcesBuildPhase", "PBXSourcesBuildPhase"] {
            // Of the files between the sources, a build takes the ones that a tool
            // makes a resource of, such as a storyboard.
            let is_wanted = |reference: &PbxObject, path: &Path| {
                phase == "PBXResourcesBuildPhase"
                    || filetype::rule(&Self::type_of(reference, path)) == Rule::Process
            };
            for (_, reference) in self.phase_files(target_name, phase) {
                if reference.isa == "PBXVariantGroup" {
                    let variants = self.variants(reference, &all_paths);
                    resources.extend(
                        variants
                            .into_iter()
                            .filter(|(child, path, _)| is_wanted(child, path))
                            .map(|(_, path, destination)| Resource {
                                source: path.to_path_buf(),
                                destination: Some(destination),
                            }),
                    );
                } else if let Some(path) = all_paths.get(&reference.id) {
                    if is_wanted(reference, path) {
                        resources.push(Resource {
                            source: path.clone(),
                            destination: None,
                        });
                    }
                }
            }
        }
        // A file may be listed in both phases.
        let mut seen = BTreeSet::new();
        resources.retain(|resource| seen.insert(resource.clone()));
        let synchronized = self.synchronized_files(&all_paths, target_name);
        resources.extend(
            synchronized
                .into_iter()
                .filter(|file| {
                    matches!(filetype::rule(&file.file_type), Rule::Process | Rule::Copy)
                })
                .map(|file| Resource {
                    source: file.path,
                    destination: file.destination,
                }),
        );
        resources
    }

    /// The files that a target gets from synchronized folders, in the order of their
    /// paths.
    ///
    /// A target has the files of its own folders without the ones that the project
    /// lists as exceptions. Of a folder that is not its own, it has only those.
    fn synchronized_files(
        &self,
        all_paths: &BTreeMap<String, PathBuf>,
        target_name: &str,
    ) -> Vec<SynchronizedFile> {
        let Some(target) = self.target(target_name) else {
            return Vec::new();
        };
        let own = target.ids("fileSystemSynchronizedGroups");
        let mut files = Vec::new();
        for group in self.objects_of_type("PBXFileSystemSynchronizedRootGroup") {
            let Some(written) = all_paths.get(&group.id) else {
                continue;
            };
            let folder = on_disk(written);
            let sets: Vec<&PbxObject> = group
                .ids("exceptions")
                .into_iter()
                .filter_map(|id| self.objects.get(id))
                .filter(|set| {
                    set.isa == "PBXFileSystemSynchronizedBuildFileExceptionSet"
                        && set.string("target").as_ref() == Some(&target.id)
                })
                .collect();
            let exceptions: BTreeSet<String> = sets
                .iter()
                .flat_map(|set| set.strings("membershipExceptions").unwrap_or_default())
                .collect();
            let is_own = own.contains(&group.id.as_str());
            if !is_own && exceptions.is_empty() {
                continue;
            }
            // What the project says about one file, from a table by relative path.
            let of_file = |objects: &[&PbxObject], table: &str, relative: &str| {
                objects.iter().find_map(|object| match object.get(table)? {
                    Plist::Dict(table) => table.get(relative).cloned(),
                    _ => None,
                })
            };
            let whole = group.strings("explicitFolders").unwrap_or_default();
            let mut found = Vec::new();
            list_folder(&folder, "", &whole, &mut found);
            for relative in found {
                let is_exception = exceptions.contains(&relative)
                    || exceptions.contains(&format!("/Localized: {}", unlocalised(&relative)));
                if is_own == is_exception {
                    continue;
                }
                let platforms = of_file(&sets, "platformFiltersByRelativePath", &relative);
                if !is_for_ios(&platforms.map_or_else(Vec::new, |value| strings_of(&value))) {
                    continue;
                }
                let path = folder.join(&relative);
                if is_swift_package(&path) {
                    continue;
                }
                let text = |value: Plist| value.as_str_value().map(str::to_string);
                let is_linked_folder = path.is_symlink() && path.is_dir();
                let is_whole =
                    whole.contains(&relative) || (is_linked_folder && !filetype::is_package(&path));
                let file_type = if is_whole {
                    "folder".to_string()
                } else {
                    of_file(&[group], "explicitFileTypes", &relative)
                        .and_then(text)
                        .unwrap_or_else(|| filetype::type_of(&path).to_string())
                };
                let flags = of_file(&sets, "additionalCompilerFlagsByRelativePath", &relative)
                    .and_then(text)
                    .unwrap_or_default();
                let is_weak = of_file(&sets, "attributesByRelativePath", &relative)
                    .is_some_and(|value| strings_of(&value).iter().any(|it| it == "Weak"));
                let language = Path::new(&relative)
                    .parent()
                    .filter(|parent| parent.extension().is_some_and(|it| it == "lproj"))
                    .and_then(Path::file_name);
                let destination = language.map(|language| {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    format!("{}/{name}", language.to_string_lossy())
                });
                files.push(SynchronizedFile {
                    path: written.join(&relative),
                    destination,
                    file_type,
                    flags,
                    is_weak,
                });
            }
        }
        files
    }

    /// What a target's frameworks phase links, as linker arguments.
    ///
    /// A `PBXFrameworksBuildPhase` names frameworks and libraries by file
    /// reference; `-framework Name` for a `.framework`, the path itself for a
    /// `.tbd`/`.a`/`.dylib`. Projects that link through this phase rather than
    /// through `OTHER_LDFLAGS` are the common case, so ignoring it means an app
    /// that does not link.
    pub fn resolve_frameworks(&self, base_dir: &Path, target_name: &str) -> Vec<String> {
        self.resolve_frameworks_for(base_dir, target_name, None, &ProductPaths::new())
    }

    /// The framework arguments, picking an `.xcframework`'s slice when one is
    /// embedded: a framework bundle holding several platforms cannot be linked
    /// as it is.
    ///
    /// `slice` is the platform and architecture to build for — `("ios", "arm64")`
    /// — plus whether this is a simulator build. A product of the project is taken from
    /// `products`, without the static libraries: the build links those itself.
    pub fn resolve_frameworks_for(
        &self,
        base_dir: &Path,
        target_name: &str,
        slice: Option<(&str, &str, bool)>,
        products: &ProductPaths,
    ) -> Vec<String> {
        let all_paths = self.resolve_all_file_paths(base_dir);
        let mut arguments = Vec::new();
        for (file, reference) in self.phase_files(target_name, "PBXFrameworksBuildPhase") {
            let is_weak = settings_of(file, "ATTRIBUTES")
                .iter()
                .any(|it| it == "Weak");
            if let Some(product) = self.product_of(reference, products) {
                if product.extension().is_none_or(|it| it != "a") {
                    arguments.extend(link_file(product, Some(product), is_weak, slice));
                }
                continue;
            }
            let path = reference.string("path").unwrap_or_default();
            let resolved = all_paths.get(&reference.id).map(|path| on_disk(path));
            arguments.extend(link_file(
                Path::new(&path),
                resolved.as_deref(),
                is_weak,
                slice,
            ));
        }
        for file in self.synchronized_files(&all_paths, target_name) {
            if filetype::rule(&file.file_type) == Rule::Link {
                let path = on_disk(&file.path);
                if let Some(folder) = path.parent() {
                    arguments.push(format!("-F{}", folder.display()));
                }
                arguments.extend(link_file(&path, Some(&path), file.is_weak, slice));
            }
        }
        arguments
    }

    /// The product that `reference` names, when a target of the project has made it.
    fn product_of<'a>(
        &self,
        reference: &PbxObject,
        products: &'a ProductPaths,
    ) -> Option<&'a PathBuf> {
        products.get(&self.target_making(reference)?.string("name")?)
    }

    /// The public and the private headers of a target, from its Headers phases and from
    /// its synchronized folders.
    pub fn headers(&self, base_dir: &Path, settings: &ResolvedSettings) -> Headers {
        let target_name = settings.target.as_str();
        let all_paths = self.resolve_all_file_paths(base_dir);
        let mut headers = Headers::default();
        for (file, reference) in self.phase_files(target_name, "PBXHeadersBuildPhase") {
            let Some(path) = all_paths.get(&reference.id) else {
                continue;
            };
            let attributes = settings_of(file, "ATTRIBUTES");
            if attributes.iter().any(|it| it == "Public") {
                headers.public.push(path.clone());
            } else if attributes.iter().any(|it| it == "Private") {
                headers.private.push(path.clone());
            }
        }
        let target = self.target(target_name).map(|target| &target.id);
        for group in self.objects_of_type("PBXFileSystemSynchronizedRootGroup") {
            let Some(folder) = all_paths.get(&group.id) else {
                continue;
            };
            let sets = group.ids("exceptions").into_iter();
            let sets = sets.filter_map(|id| self.objects.get(id));
            for set in sets.filter(|set| set.string("target").as_ref() == target) {
                let named = |key: &str| {
                    let names = set.strings(key).unwrap_or_default().into_iter();
                    names.map(|name| folder.join(name)).collect::<Vec<_>>()
                };
                headers.public.extend(named("publicHeaders"));
                headers.private.extend(named("privateHeaders"));
            }
        }
        for files in [&mut headers.public, &mut headers.private] {
            files.retain(|file| !settings.leaves_out(file));
        }
        headers
    }

    /// The directories of the packages that live in the project, one for each name.
    ///
    /// An `XCLocalSwiftPackageReference` has the package's directory as its
    /// `relativePath`. A project of an older Xcode has no such object: any folder in it
    /// that holds a `Package.swift` is a package, whatever type its reference has. In a
    /// synchronized folder, those are the folders at any depth, but not the folder itself.
    pub fn local_packages(&self, base_dir: &Path) -> Vec<PathBuf> {
        let references = self.objects_of_type("XCLocalSwiftPackageReference");
        let mut out: Vec<PathBuf> = references
            .into_iter()
            .filter_map(|reference| {
                Some(on_disk(&base_dir.join(reference.string("relativePath")?)))
            })
            .collect();
        let mut folders = Vec::new();
        for (id, path) in self.resolve_all_file_paths(base_dir) {
            let path = on_disk(&path);
            let isa = self.objects.get(&id).map(|object| object.isa.as_str());
            if isa == Some("PBXFileSystemSynchronizedRootGroup") {
                let mut found = Vec::new();
                list_folder(&path, "", &[], &mut found);
                folders.extend(found.iter().map(|relative| path.join(relative)));
            } else {
                folders.push(path);
            }
        }
        folders.retain(|folder| is_swift_package(folder));
        out.sort();
        out.dedup();
        folders.sort();
        // One that the project names as a package is stronger than a folder.
        let name = |root: &PathBuf| root.file_name().map(OsStr::to_ascii_lowercase);
        let mut names: BTreeSet<_> = out.iter().map(name).collect();
        folders.retain(|root| names.insert(name(root)));
        out.extend(folders);
        out
    }

    /// The packages a project fetches, with how they are pinned.
    ///
    /// A remote package is an `XCRemoteSwiftPackageReference`: a repository URL
    /// and a requirement — a version rule, a branch or a revision.
    pub fn remote_packages(&self) -> Vec<RemotePackage> {
        let mut out = Vec::new();
        for object in self.objects.values() {
            if object.isa != "XCRemoteSwiftPackageReference" {
                continue;
            }
            let Some(url) = object.string("repositoryURL") else {
                continue;
            };
            // The requirement is an inline dictionary inside the reference.
            let requirement = match object.get("requirement") {
                Some(crate::formats::plist::Plist::Dict(dict)) => Some(dict.clone()),
                _ => None,
            };
            let field = |key: &str| -> Option<String> {
                requirement
                    .as_ref()
                    .and_then(|requirement| requirement.get(key))
                    .and_then(|value| value.as_str_value())
                    .map(|value| value.to_string())
                    .filter(|value| !value.is_empty())
            };
            out.push(RemotePackage {
                url,
                kind: field("kind").unwrap_or_default(),
                version: field("minimumVersion").or_else(|| field("version")),
                branch: field("branch"),
                revision: field("revision"),
            });
        }
        out.sort_by(|a, b| a.url.cmp(&b.url));
        out.dedup_by(|a, b| a.url == b.url);
        out
    }

    /// A target's shell script phases, as `(name, script)`.
    pub fn script_phases(&self, target_name: &str) -> Vec<(String, String)> {
        self.script_phases_ordered(target_name)
            .into_iter()
            .map(|(name, script, _)| (name, script))
            .collect()
    }

    /// A target's script phases with what they declare.
    ///
    /// A phase may name its inputs and outputs, directly or through
    /// `.xcfilelist` files, which is what lets a build skip it when nothing it
    /// reads has changed.
    pub fn script_phase_details(&self, target_name: &str) -> Vec<ScriptPhase> {
        let Some(target) = self.target(target_name) else {
            return Vec::new();
        };
        let phases = target.strings("buildPhases").unwrap_or_default();
        let sources_at = phases.iter().position(|id| {
            self.objects
                .get(id)
                .map(|phase| phase.isa == "PBXSourcesBuildPhase")
                .unwrap_or(false)
        });
        let mut scripts = Vec::new();
        for (index, phase_id) in phases.iter().enumerate() {
            let Some(phase) = self.objects.get(phase_id) else {
                continue;
            };
            if phase.isa != "PBXShellScriptBuildPhase" {
                continue;
            }
            let Some(script) = phase.string("shellScript") else {
                continue;
            };
            let strings = |key: &str| phase.strings(key).unwrap_or_default();
            scripts.push(ScriptPhase {
                name: phase
                    .string("name")
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| "Run Script".to_string()),
                script,
                shell: phase
                    .string("shellPath")
                    .filter(|shell| !shell.trim().is_empty())
                    .unwrap_or_else(|| "/bin/sh".to_string()),
                is_for_install: is_for_install(phase),
                before_sources: match sources_at {
                    Some(sources) => index < sources,
                    None => true,
                },
                input_paths: strings("inputPaths"),
                output_paths: strings("outputPaths"),
                input_file_lists: strings("inputFileListPaths"),
                output_file_lists: strings("outputFileListPaths"),
            });
        }
        scripts
    }

    /// Script phases with the position that decides when they run: a script
    /// before the sources phase generates code, one after it works on the
    /// bundle — which is why it has to run after packaging, not before.
    pub fn script_phases_ordered(&self, target_name: &str) -> Vec<(String, String, bool)> {
        let Some(target) = self.target(target_name) else {
            return Vec::new();
        };
        let phases = target.strings("buildPhases").unwrap_or_default();
        let sources_at = phases.iter().position(|id| {
            self.objects
                .get(id)
                .map(|phase| phase.isa == "PBXSourcesBuildPhase")
                .unwrap_or(false)
        });
        let mut scripts = Vec::new();
        for (index, phase_id) in phases.iter().enumerate() {
            let Some(phase) = self.objects.get(phase_id) else {
                continue;
            };
            if phase.isa != "PBXShellScriptBuildPhase" {
                continue;
            }
            let Some(script) = phase.string("shellScript") else {
                continue;
            };
            let name = phase
                .string("name")
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| "Run Script".to_string());
            let before_sources = match sources_at {
                Some(sources) => index < sources,
                None => true,
            };
            scripts.push((name, script, before_sources));
        }
        scripts
    }

    /// The files that a target's copy-files phases place, with the folder that each
    /// belongs in, relative to the bundle or absolute.
    ///
    /// `slice` and `products` are for [`PbxProject::resolve_frameworks_for`].
    pub fn resolve_copy_files_for(
        &self,
        base_dir: &Path,
        settings: &ResolvedSettings,
        slice: Option<(&str, &str, bool)>,
        products: &ProductPaths,
    ) -> Vec<CopyFile> {
        let all_paths = self.resolve_all_file_paths(base_dir);
        let mut copies = Vec::new();
        for phase in self.phases(&settings.target) {
            if phase.isa != "PBXCopyFilesBuildPhase" || is_skipped(phase, settings) {
                continue;
            }
            let Some(folder) = copy_destination(phase, settings) else {
                continue; // reported by `left_out`
            };
            // The path as the project writes it, the folder that it goes to, and what the
            // project says about it.
            type File = (PathBuf, PathBuf, Vec<String>);
            let mut files: Vec<File> = Vec::new();
            for (file, reference) in self.files_of(phase) {
                if self.is_unbuilt_product(reference) {
                    continue;
                }
                let attributes = settings_of(file, "ATTRIBUTES");
                if let Some(product) = self.product_of(reference, products) {
                    files.push((product.clone(), folder.clone(), attributes));
                } else if reference.isa == "PBXVariantGroup" {
                    let variants = self.variants(reference, &all_paths).into_iter();
                    files.extend(variants.map(|(_, path, destination)| {
                        let language = Path::new(&destination).parent();
                        (
                            path.to_path_buf(),
                            folder.join(language.unwrap_or(Path::new(""))),
                            attributes.clone(),
                        )
                    }));
                } else if let Some(path) = all_paths.get(&reference.id) {
                    files.push((path.clone(), folder.clone(), attributes));
                }
            }
            // The files that a synchronized folder has for this phase.
            for group in self.objects_of_type("PBXFileSystemSynchronizedRootGroup") {
                let Some(root) = all_paths.get(&group.id) else {
                    continue;
                };
                let sets = group.ids("exceptions").into_iter();
                let sets = sets
                    .filter_map(|id| self.objects.get(id))
                    .filter(|set| set.string("buildPhase").as_ref() == Some(&phase.id));
                for set in sets {
                    let attributes = |name: &str| match set.get("attributesByRelativePath") {
                        Some(Plist::Dict(table)) => table.get(name).map(strings_of),
                        _ => None,
                    };
                    let names = set.strings("membershipExceptions").unwrap_or_default();
                    files.extend(names.iter().map(|name| {
                        let attributes = attributes(name).unwrap_or_default();
                        (root.join(name), folder.clone(), attributes)
                    }));
                }
            }
            files.retain(|(path, ..)| !settings.leaves_out(path));
            for (path, destination, attributes) in files {
                let mut source = on_disk(&path);
                let mut name = other_name(&path, &source);
                // An `.xcframework` is not embeddable as it stands: take the slice this
                // build can use. `left_out` reports one that has none.
                if path.extension().is_some_and(|it| it == "xcframework") {
                    let selected = slice.and_then(|(platform, arch, simulator)| {
                        crate::xcframework::select(&source, platform, arch, simulator).ok()
                    });
                    let Some(selected) = selected else { continue };
                    source = selected.framework;
                    name = None;
                }
                let has = |name: &str| attributes.iter().any(|it| it == name);
                copies.push(CopyFile {
                    source,
                    destination,
                    name,
                    is_signed: has("CodeSignOnCopy"),
                    is_without_headers: has("RemoveHeadersOnCopy")
                        && settings.text("REMOVE_HEADERS_FROM_EMBEDDED_BUNDLES") != "NO",
                });
            }
        }
        copies
    }

    pub fn targets(&self) -> Vec<&PbxObject> {
        self.objects_of_type("PBXNativeTarget")
    }

    /// Find a target by its `name` field.
    pub fn target(&self, name: &str) -> Option<&PbxObject> {
        self.targets()
            .into_iter()
            .find(|t| t.string("name").as_deref() == Some(name))
    }

    /// The dependencies of a target that count for iOS, as `PBXTargetDependency`
    /// objects.
    pub(crate) fn dependencies(&self, name: &str) -> Vec<&PbxObject> {
        let ids = self
            .target(name)
            .map_or_else(Vec::new, |target| target.ids("dependencies"));
        ids.into_iter()
            .filter_map(|id| self.objects.get(id))
            .filter(|dependency| is_object_for_ios(dependency))
            .collect()
    }

    /// The targets `name` depends on, in the order the project lists them.
    pub fn target_dependencies(&self, name: &str) -> Vec<String> {
        self.dependencies(name)
            .into_iter()
            .filter_map(|dependency| self.objects.get(&dependency.string("target")?))
            .filter_map(|target| target.string("name"))
            .collect()
    }

    /// The targets that a build of `name` makes first: the ones that the project lists,
    /// and the ones whose product `name` links or copies. Xcode finds the latter too.
    pub fn built_dependencies(&self, name: &str) -> Vec<String> {
        let mut all = self.target_dependencies(name);
        for phase in ["PBXFrameworksBuildPhase", "PBXCopyFilesBuildPhase"] {
            let files = self.phase_files(name, phase).into_iter();
            let targets = files.filter_map(|(_, reference)| self.target_making(reference));
            all.extend(targets.filter_map(|target| target.string("name")));
        }
        let mut seen = BTreeSet::new();
        all.retain(|dependency| {
            self.builds_dependency(name, dependency) && seen.insert(dependency.clone())
        });
        all
    }

    /// Whether a build of `name` also makes its dependency `dependency`: a library or a
    /// framework, or the app whose module the tests import.
    pub fn builds_dependency(&self, name: &str, dependency: &str) -> bool {
        self.is_library(dependency)
            || (self.has_product_type(name, ".bundle.unit-test")
                && self.has_product_type(dependency, ".application"))
    }

    /// Every target that is built before `name`, dependencies first, with `name` last.
    /// [`crate::left_out`] reports the dependencies that are not built. A dependency cycle is broken at the point it is found rather
    /// than recursing forever.
    pub fn build_order(&self, name: &str) -> Vec<String> {
        let mut order = Vec::new();
        let mut visiting = Vec::new();
        self.visit(name, &mut order, &mut visiting);
        order
    }

    fn visit(&self, name: &str, order: &mut Vec<String>, visiting: &mut Vec<String>) {
        if order.iter().any(|built| built == name) || visiting.iter().any(|seen| seen == name) {
            return;
        }
        visiting.push(name.to_string());
        for dependency in self.built_dependencies(name) {
            self.visit(&dependency, order, visiting);
        }
        visiting.pop();
        if !order.iter().any(|built| built == name) {
            order.push(name.to_string());
        }
    }

    /// Whether a target produces a static library, which dependents link.
    pub fn is_static_library(&self, name: &str) -> bool {
        self.has_product_type(name, ".library.static")
    }

    /// Whether a target produces a framework, whose code can be static too.
    pub fn is_framework(&self, name: &str) -> bool {
        self.has_product_type(name, ".framework")
            || self.has_product_type(name, ".framework.static")
    }

    /// Whether a target produces code for other targets to link.
    pub fn is_library(&self, name: &str) -> bool {
        self.is_static_library(name)
            || self.is_framework(name)
            || self.has_product_type(name, ".library.dynamic")
    }

    /// Whether a target uses products of Swift packages.
    pub(crate) fn uses_packages(&self, name: &str) -> bool {
        self.target(name)
            .is_some_and(|target| !target.ids("packageProductDependencies").is_empty())
    }

    /// Whether the product type of a target ends with `kind`, such as `.application`.
    pub(crate) fn has_product_type(&self, name: &str, kind: &str) -> bool {
        self.target(name)
            .and_then(|target| target.string("productType"))
            .is_some_and(|product_type| product_type.ends_with(kind))
    }

    /// Resolve every file reference in the project's group tree to an absolute
    /// path, starting from the project's `mainGroup`.
    ///
    /// The paths are as the project writes them, because Xcode compares those with the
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

    /// Resolve the source files of `target_name` (from its Sources build
    /// phase) to absolute paths. `base_dir` is the directory that contains the
    /// `.xcodeproj` bundle.
    pub fn resolve_sources(&self, base_dir: &Path, target_name: &str) -> Vec<SourceFile> {
        let sources = self.written_sources(base_dir, target_name).into_iter();
        sources.map(SourceFile::on_disk).collect()
    }

    /// The source files of a target, with the paths that the project writes.
    fn written_sources(&self, base_dir: &Path, target_name: &str) -> Vec<SourceFile> {
        let all_paths = self.resolve_all_file_paths(base_dir);
        let mut sources = Vec::new();
        for (file, reference) in self.phase_files(target_name, "PBXSourcesBuildPhase") {
            let flags = match file.get("settings") {
                Some(Plist::Dict(settings)) => settings.get("COMPILER_FLAGS"),
                _ => None,
            };
            let flags = flags.map_or_else(String::new, plist_to_setting_string);
            // A localised source, such as an `.intentdefinition`, is a
            // variant group with one file per language.
            let ids = if reference.isa == "PBXVariantGroup" {
                reference.ids("children")
            } else {
                vec![reference.id.as_str()]
            };
            for id in ids {
                if let (Some(path), Some(reference)) = (all_paths.get(id), self.objects.get(id)) {
                    sources.push(SourceFile {
                        path: path.clone(),
                        file_type: Self::type_of(reference, path),
                        flags: flags.clone(),
                    });
                }
            }
        }
        for file in self.synchronized_files(&all_paths, target_name) {
            if matches!(
                filetype::rule(&file.file_type),
                Rule::Compile(_) | Rule::Missing(_) | Rule::Unknown
            ) {
                sources.push(SourceFile {
                    path: file.path,
                    file_type: file.file_type,
                    flags: file.flags,
                });
            }
        }
        sources
    }

    /// The sources of a target that its settings do not leave out.
    pub fn sources_to_build(
        &self,
        base_dir: &Path,
        settings: &ResolvedSettings,
    ) -> Vec<SourceFile> {
        let mut sources = self.written_sources(base_dir, &settings.target);
        sources.retain(|source| !settings.leaves_out(&source.path));
        sources.into_iter().map(SourceFile::on_disk).collect()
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
                for (key, value) in crate::xcconfig::read(&path).map_err(ResolveError::Xcconfig)? {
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
        for (key, value) in &scope.overrides {
            assignments.push(key, value, config_name, scope);
        }
        for (key, value) in scope.facts() {
            assignments.push(key, &value, config_name, scope);
        }
        Ok(ResolvedSettings {
            target: target_name.to_string(),
            configuration: config_name.to_string(),
            settings: assignments.resolve(),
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
    if let Ok(dir) = std::env::var("DEVELOPER_DIR") {
        if !dir.is_empty() {
            return Some(dir);
        }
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
        if let Some(obj) = objects.get(id) {
            if obj.string("name").as_deref() == Some(config_name) {
                return Some(id);
            }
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

/// Whether the platform filters of an object let it be part of an iOS build.
fn is_object_for_ios(object: &PbxObject) -> bool {
    let mut platforms = object.strings("platformFilters").unwrap_or_default();
    platforms.extend(object.string("platformFilter"));
    is_for_ios(&platforms)
}

fn is_for_install(phase: &PbxObject) -> bool {
    phase
        .string("runOnlyForDeploymentPostprocessing")
        .as_deref()
        == Some("1")
}

/// Whether a copy-files phase does nothing in this build, because it is for install
/// builds only.
pub(crate) fn is_skipped(phase: &PbxObject, settings: &ResolvedSettings) -> bool {
    is_for_install(phase) && !settings.is_yes("DEPLOYMENT_POSTPROCESSING")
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

/// The folder that a copy-files phase fills, relative to the bundle or absolute. The
/// numbers are those of Xcode, and the folders the ones that it makes in an iOS app.
pub(crate) fn copy_destination(phase: &PbxObject, settings: &ResolvedSettings) -> Option<PathBuf> {
    let path = settings.expand(&phase.string("dstPath").unwrap_or_default());
    let number = subfolder(phase);
    let folder = match number.as_deref() {
        Some("0") if path.is_empty() => return None,
        Some("0") => settings.text("SRCROOT"),
        Some("10") => "Frameworks",
        Some("11") => "SharedFrameworks",
        Some("12") => "SharedSupport",
        Some("13") => "PlugIns",
        Some("15") => "Java",
        Some("16") => settings.text("BUILT_PRODUCTS_DIR"),
        // The bundle, its program and its resources are all in the same folder.
        _ => "",
    };
    // `$(EXTENSIONS_FOLDER_PATH)` can start with a slash that means nothing.
    let is_absolute = number.as_deref() == Some("0");
    let path = if is_absolute {
        &path
    } else {
        path.trim_start_matches('/')
    };
    Some(Path::new(folder).join(path))
}

/// Whether a file with these platform filters is part of an iOS build.
fn is_for_ios(platforms: &[String]) -> bool {
    platforms.is_empty() || platforms.iter().any(|platform| platform == "ios")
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
/// the project wants copied as they are. As in Xcode, a link to a folder is one thing too.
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
        if path.is_dir() && !is_one && !whole.contains(&relative) {
            list_folder(&path, &format!("{relative}/"), whole, found);
        } else {
            found.push(relative);
        }
    }
}

/// A relative path without the `.lproj` folder in it.
fn unlocalised(relative: &str) -> String {
    let parts = relative.split('/').filter(|part| !part.ends_with(".lproj"));
    parts.collect::<Vec<_>>().join("/")
}

/// The linker arguments for a framework or a library. `resolved` is where the group
/// tree has it; `slice` is for [`PbxProject::resolve_frameworks_for`].
fn link_file(
    path: &Path,
    resolved: Option<&Path>,
    is_weak: bool,
    slice: Option<(&str, &str, bool)>,
) -> Vec<String> {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let framework = |name: &str| {
        if is_weak {
            ["-Xlinker", "-weak_framework", "-Xlinker", name]
                .map(str::to_string)
                .to_vec()
        } else {
            vec!["-framework".to_string(), name.to_string()]
        }
    };
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("xcframework") => {
            let Some((platform, arch, simulator)) = slice else {
                return Vec::new();
            };
            let Some(slice) = resolved.and_then(|resolved| {
                crate::xcframework::select(resolved, platform, arch, simulator).ok()
            }) else {
                return Vec::new();
            };
            let folder = slice.framework.parent();
            let mut arguments: Vec<String> = folder
                .iter()
                .map(|it| format!("-F{}", it.display()))
                .collect();
            arguments.extend(framework(&slice.name));
            arguments
        }
        Some("framework") => framework(&name),
        Some("o") => vec![resolved.unwrap_or(path).to_string_lossy().into_owned()],
        Some("tbd" | "a" | "dylib") => {
            // A path we can resolve is passed as is; an SDK-relative one
            // is left to the linker's search paths.
            if let Some(resolved) = resolved.filter(|resolved| resolved.exists()) {
                let resolved = resolved.to_string_lossy();
                return if is_weak {
                    ["-Xlinker", "-weak_library", "-Xlinker", &resolved]
                        .map(str::to_string)
                        .to_vec()
                } else {
                    vec![resolved.into_owned()]
                };
            }
            // `libz.1.tbd` is what the linker wants as `-lz.1`.
            let Some(name) = name.strip_prefix("lib") else {
                return vec![path.to_string_lossy().into_owned()];
            };
            if is_weak {
                vec!["-Xlinker".to_string(), format!("-weak-l{name}")]
            } else {
                vec![format!("-l{name}")]
            }
        }
        _ => Vec::new(),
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
mod xcframework_tests {
    use super::*;

    /// A project that links and embeds an `.xcframework`, with the bundle on disk.
    fn project_with_a_bundle(dir: &Path) -> PbxProject {
        let bundle = dir.join("Kit.xcframework");
        for (identifier, platform, variant) in [
            ("ios-arm64", "ios", ""),
            ("ios-arm64_x86_64-simulator", "ios", "simulator"),
        ] {
            let framework = bundle.join(identifier).join("Kit.framework");
            std::fs::create_dir_all(&framework).unwrap();
            std::fs::write(framework.join("Kit"), b"\xcf\xfa\xed\xfe").unwrap();
            let _ = (platform, variant);
        }
        std::fs::write(
            bundle.join("Info.plist"),
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\
             <key>AvailableLibraries</key><array>\
             <dict><key>LibraryIdentifier</key><string>ios-arm64</string>\
             <key>SupportedPlatform</key><string>ios</string>\
             <key>SupportedArchitectures</key><array><string>arm64</string></array></dict>\
             <dict><key>LibraryIdentifier</key><string>ios-arm64_x86_64-simulator</string>\
             <key>SupportedPlatform</key><string>ios</string>\
             <key>SupportedPlatformVariant</key><string>simulator</string>\
             <key>SupportedArchitectures</key><array><string>arm64</string><string>x86_64</string></array></dict>\
             </array></dict></plist>",
        )
        .unwrap();

        let text = r#"// !$*UTF8*$!
{
	objects = {
		A1 = {isa = PBXProject; mainGroup = G1; targets = (T1); };
		G1 = {isa = PBXGroup; children = (F1); sourceTree = "<group>"; };
		F1 = {isa = PBXFileReference; path = "Kit.xcframework"; sourceTree = "<group>"; };
		B1 = {isa = PBXBuildFile; fileRef = F1; };
		P1 = {isa = PBXFrameworksBuildPhase; files = (B1); };
		C1 = {isa = PBXCopyFilesBuildPhase; dstSubfolderSpec = 10; files = (B1); };
		T1 = {isa = PBXNativeTarget; name = App; buildPhases = (P1, C1);
		      productType = "com.apple.product-type.application"; };
	};
	rootObject = A1;
}"#;
        PbxProject::parse(text.as_bytes()).expect("parse the synthetic project")
    }

    fn settings() -> ResolvedSettings {
        ResolvedSettings {
            target: "App".to_string(),
            ..ResolvedSettings::default()
        }
    }

    pub(super) fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("paron_xcfw_project_{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_device_build_links_and_embeds_the_device_slice() {
        let dir = temp_dir("device");
        let project = project_with_a_bundle(&dir);

        let arguments = project.resolve_frameworks_for(
            &dir,
            "App",
            Some(("ios", "arm64", false)),
            &ProductPaths::new(),
        );
        let slice_dir = dir.join("Kit.xcframework/ios-arm64");
        assert!(
            arguments.contains(&format!("-F{}", slice_dir.display())),
            "{arguments:?}"
        );
        assert!(arguments.contains(&"-framework".to_string()));
        assert!(arguments.contains(&"Kit".to_string()));

        let copies = project.resolve_copy_files_for(
            &dir,
            &settings(),
            Some(("ios", "arm64", false)),
            &ProductPaths::new(),
        );
        assert_eq!(copies.len(), 1);
        assert_eq!(copies[0].destination, Path::new("Frameworks"));
        assert!(
            copies[0].source.ends_with("ios-arm64/Kit.framework"),
            "embedded {}",
            copies[0].source.display()
        );
    }

    #[test]
    fn a_bundle_with_its_ending_in_another_case_is_one_too() {
        let dir = temp_dir("ending");
        let project = project_with_a_bundle(&dir);
        std::fs::rename(dir.join("Kit.xcframework"), dir.join("Kit.XCFRAMEWORK")).unwrap();
        let slice = |platform| Some((platform, "arm64", false));
        let products = ProductPaths::new();
        let copies = project.resolve_copy_files_for(&dir, &settings(), slice("ios"), &products);
        assert!(copies[0].source.ends_with("ios-arm64/Kit.framework"));
        assert!(copies[0].source.is_dir());
        // A platform that it has no slice for stops the build.
        let errors = |platform| {
            crate::left_out::of_target(&project, &dir, &settings(), slice(platform)).errors
        };
        assert!(errors("ios").is_empty());
        assert!(!errors("tvos").is_empty());
    }

    #[test]
    fn a_simulator_build_takes_the_simulator_slice() {
        let dir = temp_dir("simulator");
        let project = project_with_a_bundle(&dir);
        let copies = project.resolve_copy_files_for(
            &dir,
            &settings(),
            Some(("ios", "x86_64", true)),
            &ProductPaths::new(),
        );
        assert!(
            copies[0]
                .source
                .ends_with("ios-arm64_x86_64-simulator/Kit.framework"),
            "embedded {}",
            copies[0].source.display()
        );
    }
}

#[cfg(test)]
mod resolver_coverage {
    use super::xcframework_tests::temp_dir;
    use super::*;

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
		B1 = {{isa = PBXBuildFile; fileRef = F1; }};
		B2 = {{isa = PBXBuildFile; fileRef = F3; }};
		P1 = {{isa = PBXSourcesBuildPhase; files = (B1, B2); }};
		T1 = {{isa = PBXNativeTarget; name = App; buildPhases = (P1);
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
    fn a_file_referenced_from_the_project_root_resolves_there() {
        // `sourceTree = SOURCE_ROOT` is how Xcode writes a file that is not
        // inside a group's directory; joining it to the group gives a path that
        // does not exist.
        let dir = std::env::temp_dir().join("paron_source_root");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let project = project("");
        let sources = project.resolve_sources(&dir, "App");
        let paths: Vec<String> = sources
            .iter()
            .map(|source| source.path.display().to_string())
            .collect();
        assert_eq!(paths.len(), 2, "got {paths:?}");
        assert!(
            paths
                .iter()
                .any(|path| path.ends_with("Top.swift") && path.starts_with(dir.to_str().unwrap())),
            "SOURCE_ROOT file resolved wrong: {paths:?}"
        );
        assert!(
            paths.iter().any(|path| path.ends_with("Sources/main.m")),
            "group file resolved wrong: {paths:?}"
        );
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
    fn a_copy_files_phase_can_name_its_folder_with_a_word() {
        let project = app(
            "buildPhases = (C1, C2);",
            "C1 = {isa = PBXCopyFilesBuildPhase; dstSubfolder = PlugIns; dstPath = Sub; };
             C2 = {isa = PBXCopyFilesBuildPhase; dstSubfolder = None; dstPath = \"/abs\"; };",
        );
        let settings = ResolvedSettings::default();
        let folder = |id| copy_destination(project.object(id).unwrap(), &settings);
        assert_eq!(folder("C1"), Some(PathBuf::from("PlugIns/Sub")));
        assert_eq!(folder("C2"), Some(PathBuf::from("/abs")));
    }

    #[test]
    fn a_copy_files_phase_fills_the_folder_that_xcode_fills() {
        // Measured with Xcode 27.2: the number, the path, and where the file is.
        for (number, path, folder) in [
            (1, "", ""),
            (1, "Sub", "Sub"),
            (6, "", ""),
            (7, "Sub", "Sub"),
            (10, "Sub", "Frameworks/Sub"),
            (11, "", "SharedFrameworks"),
            (12, "", "SharedSupport"),
            (13, "", "PlugIns"),
            (15, "", "Java"),
            (16, "", "/b"),
            (16, "$(CONTENTS_FOLDER_PATH)/Watch", "/b/App.app/Watch"),
            (0, "/abs", "/abs"),
        ] {
            let project = app(
                "buildPhases = (C1);",
                &format!(
                    "G1 = {{isa = PBXGroup; children = (F1, F2, V1); sourceTree = \"<group>\"; }};
                     F1 = {{isa = PBXFileReference; path = a.txt; sourceTree = \"<group>\"; }};
                     F2 = {{isa = PBXFileReference; path = b.txt; sourceTree = \"<group>\"; }};
                     V1 = {{isa = PBXVariantGroup; name = c.strings; children = (L1);
                           sourceTree = \"<group>\"; }};
                     L1 = {{isa = PBXFileReference; name = nl; path = nl.lproj/c.strings;
                           sourceTree = \"<group>\"; }};
                     B1 = {{isa = PBXBuildFile; fileRef = F1; }};
                     B2 = {{isa = PBXBuildFile; fileRef = F2; platformFilter = maccatalyst; }};
                     B3 = {{isa = PBXBuildFile; fileRef = V1; }};
                     C1 = {{isa = PBXCopyFilesBuildPhase; dstSubfolderSpec = {number};
                           dstPath = \"{path}\"; files = (B1, B2, B3); }};"
                ),
            );
            let settings = [
                ("BUILT_PRODUCTS_DIR", "/b"),
                ("CONTENTS_FOLDER_PATH", "App.app"),
                ("SRCROOT", "/p"),
            ];
            let settings = ResolvedSettings {
                target: "App".to_string(),
                settings: settings
                    .map(|(name, value)| (name.to_string(), value.to_string()))
                    .into(),
                ..ResolvedSettings::default()
            };
            let mut copies = project.resolve_copy_files_for(
                Path::new("/p"),
                &settings,
                None,
                &ProductPaths::new(),
            );
            let folder = Path::new(folder);
            assert_eq!(
                copies,
                [
                    CopyFile {
                        source: "/p/a.txt".into(),
                        destination: folder.to_path_buf(),
                        name: None,
                        is_signed: false,
                        is_without_headers: false,
                    },
                    CopyFile {
                        source: "/p/nl.lproj/c.strings".into(),
                        destination: folder.join("nl.lproj"),
                        name: None,
                        is_signed: false,
                        is_without_headers: false,
                    },
                ],
                "{number} {path}"
            );

            let mut settings = settings;
            let excluded = ("EXCLUDED_SOURCE_FILE_NAMES", "a.*");
            let all = &mut settings.settings;
            all.insert(excluded.0.to_string(), excluded.1.to_string());
            copies.remove(0);
            assert_eq!(
                project.resolve_copy_files_for(
                    Path::new("/p"),
                    &settings,
                    None,
                    &ProductPaths::new()
                ),
                copies
            );
        }
    }

    #[test]
    fn a_synchronized_folder_gives_a_target_its_files() {
        let dir = temp_dir("synchronized");
        for name in [
            "a.c",
            "typed.foo",
            "out.c",
            "Blur.metal",
            "notes.txt",
            "Header.h",
            "backup.txt~",
            ".DS_Store",
            "Deep/b.swift",
            "Deep/en.lproj/In.strings",
            "nl.lproj/Out.strings",
            "Whole/c.c",
            "Pack.bundle/d.txt",
        ] {
            let path = dir.join("App").join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        // Xcode copies a folder behind a link, and does not compile what is in it.
        for (original, link) in [("Deep", "Link.c"), ("../App", "Deep/Loop")] {
            crate::package::symlink(Path::new(original), &dir.join("App").join(link)).unwrap();
        }
        let project = app(
            "buildPhases = (); fileSystemSynchronizedGroups = (R1);",
            "G1 = {isa = PBXGroup; children = (R1); sourceTree = \"<group>\"; };
             R1 = {isa = PBXFileSystemSynchronizedRootGroup; path = App; sourceTree = \"<group>\";
                exceptions = (E1, E2); explicitFolders = (Whole);
                explicitFileTypes = { typed.foo = sourcecode.c.objc; }; };
             E1 = {isa = PBXFileSystemSynchronizedBuildFileExceptionSet; target = T1;
                membershipExceptions = (out.c, \"/Localized: Out.strings\");
                additionalCompilerFlagsByRelativePath = { a.c = \"-DA\"; }; };
             E2 = {isa = PBXFileSystemSynchronizedBuildFileExceptionSet; target = T2;
                membershipExceptions = (a.c); };",
        );

        let sources: Vec<(String, String, String)> = project
            .resolve_sources(&dir, "App")
            .into_iter()
            .map(|it| {
                let path = it.path.strip_prefix(dir.join("App")).unwrap();
                (path.display().to_string(), it.file_type, it.flags)
            })
            .collect();
        let source = |path: &str, file_type: &str, flags: &str| {
            (path.to_string(), file_type.to_string(), flags.to_string())
        };
        assert_eq!(
            sources,
            [
                source("Blur.metal", "sourcecode.metal", ""),
                source("Deep/b.swift", "sourcecode.swift", ""),
                source("a.c", "sourcecode.c.c", "-DA"),
                source("typed.foo", "sourcecode.c.objc", ""),
            ]
        );
        let resources: Vec<PathBuf> = project
            .resolve_resources(&dir, "App")
            .iter()
            .map(crate::package::bundled_path)
            .collect();
        assert_eq!(
            resources,
            [
                "Loop",
                "en.lproj/In.strings",
                "Link.c",
                "Pack.bundle",
                "Whole",
                "notes.txt"
            ]
            .map(PathBuf::from)
        );
        std::fs::remove_dir_all(&dir).unwrap();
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
    fn a_file_for_another_platform_is_not_built() {
        let project = app(
            "buildPhases = (P1);",
            "G1 = {isa = PBXGroup; children = (F1, F2, F3); sourceTree = \"<group>\"; };
             F1 = {isa = PBXFileReference; path = all.c; sourceTree = \"<group>\"; };
             F2 = {isa = PBXFileReference; path = mac.c; sourceTree = \"<group>\"; };
             F3 = {isa = PBXFileReference; path = ios.c; sourceTree = \"<group>\"; };
             B1 = {isa = PBXBuildFile; fileRef = F1; };
             B2 = {isa = PBXBuildFile; fileRef = F2; platformFilter = maccatalyst; };
             B3 = {isa = PBXBuildFile; fileRef = F3; platformFilters = (ios, macos); };
             P1 = {isa = PBXSourcesBuildPhase; files = (B1, B2, B3); };",
        );
        let sources = project.resolve_sources(Path::new(""), "App");
        let names: Vec<_> = sources.iter().map(|it| it.path.to_str().unwrap()).collect();
        assert_eq!(names, ["all.c", "ios.c"]);
    }

    #[test]
    fn a_framework_may_be_absent_when_the_project_says_so() {
        let project = app(
            "buildPhases = (P1);",
            "G1 = {isa = PBXGroup; children = (F1, F2, F3); sourceTree = \"<group>\"; };
             F1 = {isa = PBXFileReference; path = MapKit.framework; sourceTree = SDKROOT; };
             F2 = {isa = PBXFileReference; path = usr/lib/libz.1.tbd; sourceTree = SDKROOT; };
             F3 = {isa = PBXFileReference; path = UIKit.framework; sourceTree = SDKROOT; };
             B1 = {isa = PBXBuildFile; fileRef = F1; settings = {ATTRIBUTES = (Weak, ); }; };
             B2 = {isa = PBXBuildFile; fileRef = F2; settings = {ATTRIBUTES = (Weak, ); }; };
             B3 = {isa = PBXBuildFile; fileRef = F3; };
             P1 = {isa = PBXFrameworksBuildPhase; files = (B1, B2, B3); };",
        );
        assert_eq!(
            project
                .resolve_frameworks(Path::new("/repo"), "App")
                .join(" "),
            "-Xlinker -weak_framework -Xlinker MapKit -Xlinker -weak-lz.1 -framework UIKit"
        );
    }

    /// The path of every resource and source of `App`, relative to `/repo`.
    fn paths_of(objects: &str, children: &str, files: &str) -> Vec<(String, Option<String>)> {
        let text = format!(
            "{{ objects = {{
                A1 = {{isa = PBXProject; mainGroup = G1; targets = (T1); }};
                G1 = {{isa = PBXGroup; children = (G2); sourceTree = \"<group>\"; }};
                G2 = {{isa = PBXGroup; children = ({children}); path = App; sourceTree = \"<group>\"; }};
                {objects}
                P1 = {{isa = PBXSourcesBuildPhase; files = ({files}); }};
                P2 = {{isa = PBXResourcesBuildPhase; files = ({files}); }};
                T1 = {{isa = PBXNativeTarget; name = App; buildPhases = (P1, P2); }};
            }}; rootObject = A1; }}"
        );
        let project = PbxProject::parse(text.as_bytes()).expect("parses");
        let root = Path::new("/repo");
        let relative = |path: &Path| {
            path.strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned()
        };
        let sources = project.resolve_sources(root, "App");
        let resources = project.resolve_resources(root, "App");
        assert_eq!(
            sources.iter().map(|s| &s.path).collect::<Vec<_>>(),
            resources.iter().map(|r| &r.source).collect::<Vec<_>>(),
            "a file has one path, whichever phase names it"
        );
        resources
            .into_iter()
            .map(|r| (relative(&r.source), r.destination))
            .collect()
    }

    #[test]
    fn a_source_root_file_in_a_nested_group_is_not_joined_to_the_group() {
        let paths = paths_of(
            r#"F1 = {isa = PBXFileReference; path = "Shared/a.m"; sourceTree = SOURCE_ROOT; };
               G3 = {isa = PBXGroup; path = Other; children = (F2); sourceTree = SOURCE_ROOT; };
               F2 = {isa = PBXFileReference; path = "b.m"; sourceTree = "<group>"; };
               B1 = {isa = PBXBuildFile; fileRef = F1; };
               B2 = {isa = PBXBuildFile; fileRef = F2; };"#,
            "F1, G3",
            "B1, B2",
        );
        assert_eq!(
            paths,
            [
                ("Shared/a.m".to_string(), None),
                ("Other/b.m".to_string(), None)
            ]
        );
    }

    #[test]
    fn a_localised_file_is_found_in_its_variant_group() {
        // The shape Xcode writes: the languages are children of the variant
        // group only, not of the group around it.
        let paths = paths_of(
            r#"V1 = {isa = PBXVariantGroup; name = Main.storyboard; children = (F1, F2); sourceTree = "<group>"; };
               F1 = {isa = PBXFileReference; name = Base; path = Base.lproj/Main.storyboard; sourceTree = "<group>"; };
               F2 = {isa = PBXFileReference; name = nl; path = nl.lproj/Main.strings; sourceTree = "<group>"; };
               B1 = {isa = PBXBuildFile; fileRef = V1; };"#,
            "V1",
            "B1",
        );
        assert_eq!(paths.len(), 2, "got {paths:?}");
        assert_eq!(paths[0].0, "App/Base.lproj/Main.storyboard");
        assert_eq!(paths[1].0, "App/nl.lproj/Main.strings");
        assert_eq!(
            paths[1].1.as_deref(),
            Some("nl.lproj/Main.strings"),
            "translations of a storyboard are a `.strings` file"
        );
    }

    #[test]
    fn a_data_model_is_found_so_the_build_can_refuse_it() {
        let paths = paths_of(
            r#"V1 = {isa = XCVersionGroup; path = Model.xcdatamodeld; children = (F1); currentVersion = F1; sourceTree = "<group>"; };
               F1 = {isa = PBXFileReference; path = Model.xcdatamodel; sourceTree = "<group>"; };
               B1 = {isa = PBXBuildFile; fileRef = V1; };"#,
            "V1",
            "B1",
        );
        assert_eq!(paths, [("App/Model.xcdatamodeld".to_string(), None)]);
    }

    #[test]
    fn a_group_that_holds_itself_is_walked_once() {
        let paths = paths_of(
            r#"F1 = {isa = PBXFileReference; path = a.m; sourceTree = "<group>"; };
               B1 = {isa = PBXBuildFile; fileRef = F1; };"#,
            "G2, G1, F1",
            "B1",
        );
        assert_eq!(paths, [("App/a.m".to_string(), None)]);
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
    fn a_folder_with_a_manifest_is_a_package() {
        // Measured with Xcode 27.2: `xcodebuild -resolvePackageDependencies`.
        let dir = std::env::temp_dir().join("paron_pbxproj_packages");
        let _ = std::fs::remove_dir_all(&dir);
        for package in
            "Named Other/Named Wrap Sub/Plain Group Folder Folder/One Folder/One/In Folder/Deep/Two"
                .split(' ')
        {
            std::fs::create_dir_all(dir.join(package)).unwrap();
            std::fs::write(dir.join(package).join("Package.swift"), "").unwrap();
        }
        std::fs::write(dir.join("Folder/Deep/loose.swift"), "").unwrap();
        let project = PbxProject::parse(
            br#"{ objects = {
            A1 = {isa = PBXProject; mainGroup = G1; targets = (T1); };
            G1 = {isa = PBXGroup; children = (F1, F2, F3, G2, G3, Y1); sourceTree = "<group>"; };
            L1 = {isa = XCLocalSwiftPackageReference; relativePath = Named; };
            L2 = {isa = XCLocalSwiftPackageReference; relativePath = Other/Named; };
            F1 = {isa = PBXFileReference; lastKnownFileType = wrapper; path = Named; sourceTree = "<group>"; };
            F2 = {isa = PBXFileReference; lastKnownFileType = wrapper; path = Wrap; sourceTree = "<group>"; };
            F3 = {isa = PBXFileReference; path = main.swift; sourceTree = "<group>"; };
            G2 = {isa = PBXGroup; children = (F4); path = Sub; sourceTree = "<group>"; };
            F4 = {isa = PBXFileReference; path = Plain; sourceTree = "<group>"; };
            G3 = {isa = PBXGroup; children = (); path = Group; sourceTree = "<group>"; };
            Y1 = {isa = PBXFileSystemSynchronizedRootGroup; path = Folder; sourceTree = "<group>"; };
            T1 = {isa = PBXNativeTarget; name = App; fileSystemSynchronizedGroups = (Y1); };
        }; rootObject = A1; }"#,
        )
        .unwrap();
        let packages = [
            "Named",
            "Other/Named",
            "Folder/Deep/Two",
            "Folder/One",
            "Sub/Plain",
            "Wrap",
        ];
        assert_eq!(
            project.local_packages(&dir),
            packages.map(|package| dir.join(package))
        );
        // The files of a package are not files of the target that has the folder.
        let sources = project.resolve_sources(&dir, "App");
        let sources: Vec<_> = sources.iter().map(|source| &source.path).collect();
        assert_eq!(
            sources,
            [
                &dir.join("Folder/Deep/loose.swift"),
                &dir.join("Folder/Package.swift")
            ]
        );
    }

    #[test]
    fn a_file_in_another_case_is_found_and_keeps_the_name_of_the_project() {
        // Measured with Xcode 27.2 on a disk that does not see the case.
        let dir = std::env::temp_dir().join("paron_pbxproj_case");
        let _ = std::fs::remove_dir_all(&dir);
        for folder in ["Src/en.lproj", "Config", "Folder"] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
        }
        for (file, text) in [
            ("Src/Main.c", ""),
            ("Src/Unused.c", ""),
            ("Src/Greeting.txt", ""),
            ("Folder/Note.txt", ""),
            ("Src/en.lproj/Texts.strings", ""),
            ("Config/Info.plist", ""),
            ("Config/App.xcconfig", "#include \"base.xcconfig\"\n"),
            ("Config/Base.xcconfig", "LEVEL = base\n"),
        ] {
            std::fs::write(dir.join(file), text).unwrap();
        }
        let project = PbxProject::parse(
            br#"{ objects = {
            A1 = {isa = PBXProject; mainGroup = G1; targets = (T1, T2); buildConfigurationList = L1; };
            G1 = {isa = PBXGroup; children = (G3, G2, F4, Y1); sourceTree = "<group>"; };
            G2 = {isa = PBXGroup; children = (F1, F2, F5, V1); path = src; sourceTree = "<group>"; };
            G3 = {isa = PBXGroup; children = (F6, F7); sourceTree = "<group>"; };
            F6 = {isa = PBXFileReference; path = Src/Main.c; sourceTree = "<group>"; };
            F7 = {isa = PBXFileReference; path = Folder/Note.txt; sourceTree = "<group>"; };
            B6 = {isa = PBXBuildFile; fileRef = F6; };
            B7 = {isa = PBXBuildFile; fileRef = F7; };
            S2 = {isa = PBXSourcesBuildPhase; files = (B6); };
            R2 = {isa = PBXResourcesBuildPhase; files = (B7); };
            T2 = {isa = PBXNativeTarget; name = Exact; buildPhases = (S2, R2); buildConfigurationList = L1;
                  productType = "com.apple.product-type.application"; };
            F1 = {isa = PBXFileReference; path = main.c; sourceTree = "<group>"; };
            F2 = {isa = PBXFileReference; name = greeting.txt; sourceTree = "<group>"; };
            F5 = {isa = PBXFileReference; path = unused.c; sourceTree = "<group>"; };
            Y1 = {isa = PBXFileSystemSynchronizedRootGroup; path = folder; exceptions = (E1); sourceTree = "<group>"; };
            E1 = {isa = PBXFileSystemSynchronizedGroupBuildPhaseMembershipExceptionSet; buildPhase = C2;
                  membershipExceptions = (note.txt); };
            V1 = {isa = PBXVariantGroup; children = (F3); name = texts.strings; sourceTree = "<group>"; };
            F3 = {isa = PBXFileReference; name = en; path = EN.lproj/texts.strings; sourceTree = "<group>"; };
            F4 = {isa = PBXFileReference; path = config/app.xcconfig; sourceTree = "<group>"; };
            B1 = {isa = PBXBuildFile; fileRef = F1; };
            B2 = {isa = PBXBuildFile; fileRef = F2; };
            B3 = {isa = PBXBuildFile; fileRef = V1; };
            B5 = {isa = PBXBuildFile; fileRef = F5; };
            S1 = {isa = PBXSourcesBuildPhase; files = (B1, B5); };
            R1 = {isa = PBXResourcesBuildPhase; files = (B2, B3); };
            C2 = {isa = PBXCopyFilesBuildPhase; dstSubfolderSpec = 7; files = (B2, B3); };
            L1 = {isa = XCConfigurationList; buildConfigurations = (C1); };
            C1 = {isa = XCBuildConfiguration; name = Debug; baseConfigurationReference = F4;
                  buildSettings = { INFOPLIST_FILE = config/info.plist; EXCLUDED_SOURCE_FILE_NAMES = "src/unused.c Main.c Folder/Note.txt"; }; };
            T1 = {isa = PBXNativeTarget; name = App; buildPhases = (S1, R1, C2); buildConfigurationList = L1;
                  productType = "com.apple.product-type.application"; };
        }; rootObject = A1; }"#,
        )
        .unwrap();
        let scope = Scope {
            project_dir: dir.clone(),
            ..Scope::default()
        };
        let settings = project.resolve_settings_in("App", "Debug", &scope).unwrap();
        assert_eq!(settings.text("LEVEL"), "base");
        assert!(dir.join(settings.text("INFOPLIST_FILE")).is_file());
        // The names in the project count for the filter: `Main.c` is no file there.
        let sources = project.sources_to_build(&dir, &settings);
        assert!(
            sources.len() == 1 && sources[0].path.is_file(),
            "{sources:?}"
        );
        let name = sources[0].path.file_name().unwrap();
        assert!(name.eq_ignore_ascii_case("main.c"), "{name:?}");
        // Another target names the same files as the disk has them.
        let exact = project.resolve_settings_in("Exact", "Debug", &scope);
        let exact = exact.unwrap();
        assert!(project.sources_to_build(&dir, &exact).is_empty());
        assert!(project.resources_to_build(&dir, &exact).is_empty());
        let names = ["greeting.txt", "en.lproj/texts.strings"];
        let resources = project.resolve_resources(&dir, "App");
        assert!(
            resources.iter().all(|it| it.source.is_file()),
            "{resources:?}"
        );
        let bundled: Vec<_> = resources.iter().map(crate::package::bundled_path).collect();
        assert_eq!(bundled, names.map(PathBuf::from));
        let copies = project.resolve_copy_files_for(&dir, &settings, None, &ProductPaths::new());
        assert!(copies.iter().all(|it| it.source.is_file()), "{copies:?}");
        let copied: Vec<_> = copies.iter().map(|it| it.target(Path::new(""))).collect();
        let folder = &copies[0].destination;
        let names = [names[0], names[1], "note.txt"];
        assert_eq!(copied, names.map(|name| folder.join(name)));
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

#[cfg(test)]
mod products_of_the_project {
    use super::*;

    /// `App` uses the products of `Part` and `Base`, and does not say that it depends on
    /// them. `Part` links `Base`.
    fn project() -> PbxProject {
        let text = r#"{ objects = {
            A1 = {isa = PBXProject; mainGroup = G1; targets = (T1, T2, T3, T4); };
            G1 = {isa = PBXGroup; children = (H1, H2, H3, S1, S2); sourceTree = "<group>"; };
            H1 = {isa = PBXFileReference; path = Part.h; sourceTree = "<group>"; };
            H2 = {isa = PBXFileReference; path = Hidden.h; sourceTree = "<group>"; };
            H3 = {isa = PBXFileReference; path = Own.h; sourceTree = "<group>"; };
            P2 = {isa = PBXFileReference; path = Part.framework; sourceTree = BUILT_PRODUCTS_DIR; };
            P3 = {isa = PBXFileReference; path = libBase.a; sourceTree = BUILT_PRODUCTS_DIR; };
            P4 = {isa = PBXFileReference; path = libOther.dylib; sourceTree = BUILT_PRODUCTS_DIR; };
            B1 = {isa = PBXBuildFile; fileRef = H1; settings = {ATTRIBUTES = (Public); }; };
            B2 = {isa = PBXBuildFile; fileRef = H2; settings = {ATTRIBUTES = (Private); }; };
            B3 = {isa = PBXBuildFile; fileRef = H3; };
            L1 = {isa = PBXBuildFile; fileRef = P2; settings = {ATTRIBUTES = (Weak); }; };
            L2 = {isa = PBXBuildFile; fileRef = P3; };
            L3 = {isa = PBXBuildFile; fileRef = P4; };
            E1 = {isa = PBXBuildFile; fileRef = P2;
                  settings = {ATTRIBUTES = (CodeSignOnCopy, RemoveHeadersOnCopy); }; };
            C1 = {isa = PBXHeadersBuildPhase; files = (B1, B2, B3); };
            C2 = {isa = PBXFrameworksBuildPhase; files = (L1, L2, L3); };
            C3 = {isa = PBXFrameworksBuildPhase; files = (L2); };
            C4 = {isa = PBXCopyFilesBuildPhase; dstSubfolderSpec = 10; files = (E1, L3); };
            S1 = {isa = PBXFileSystemSynchronizedRootGroup; path = Folder; sourceTree = "<group>";
                  exceptions = (X1, X2); };
            X1 = {isa = PBXFileSystemSynchronizedBuildFileExceptionSet; target = T2;
                  publicHeaders = (Sub/A.h); privateHeaders = (B.h); };
            X2 = {isa = PBXFileSystemSynchronizedBuildFileExceptionSet; target = T1;
                  publicHeaders = (C.h); };
            S2 = {isa = PBXFileSystemSynchronizedRootGroup; path = Ready; sourceTree = "<group>";
                  exceptions = (X3); };
            X3 = {isa = PBXFileSystemSynchronizedGroupBuildPhaseMembershipExceptionSet;
                  buildPhase = C4; membershipExceptions = (Kit.framework);
                  attributesByRelativePath = {Kit.framework = (CodeSignOnCopy); }; };
            T1 = {isa = PBXNativeTarget; name = App; buildPhases = (C2, C4);
                  productType = "com.apple.product-type.application"; };
            T2 = {isa = PBXNativeTarget; name = Part; buildPhases = (C1, C3); productReference = P2;
                  productType = "com.apple.product-type.framework"; };
            T3 = {isa = PBXNativeTarget; name = Base; productReference = P3;
                  productType = "com.apple.product-type.library.static"; };
            T4 = {isa = PBXNativeTarget; name = Other; productReference = P4;
                  productType = "com.apple.product-type.library.dynamic"; };
        }; rootObject = A1; }"#;
        PbxProject::parse(text.as_bytes()).expect("parses")
    }

    fn products() -> ProductPaths {
        // A dynamic library has another name than its reference says.
        let paths = [
            ("Part", "/b/Part/Part.framework"),
            ("Base", "/b/Base/libBase.a"),
            ("Other", "/b/Other/Other.dylib"),
        ];
        let paths = paths.map(|(name, path)| (name.to_string(), PathBuf::from(path)));
        paths.into()
    }

    #[test]
    fn a_product_in_a_phase_is_built_first() {
        assert_eq!(
            project().build_order("App"),
            ["Base", "Part", "Other", "App"]
        );
    }

    #[test]
    fn the_products_are_linked_from_where_they_were_built() {
        let arguments = project().resolve_frameworks_for(Path::new("/p"), "App", None, &products());
        // The build itself links the static library, and says where the frameworks are.
        assert_eq!(
            arguments,
            [
                "-Xlinker",
                "-weak_framework",
                "-Xlinker",
                "Part",
                "/b/Other/Other.dylib"
            ]
        );
    }

    #[test]
    fn a_copy_knows_how_to_make_it() {
        let settings = |remove: &str| ResolvedSettings {
            target: "App".to_string(),
            settings: [("REMOVE_HEADERS_FROM_EMBEDDED_BUNDLES", remove)]
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .into(),
            ..ResolvedSettings::default()
        };
        let copy = |source: &str, is_signed: bool, is_without_headers: bool| CopyFile {
            source: source.into(),
            destination: "Frameworks".into(),
            name: None,
            is_signed,
            is_without_headers,
        };
        let copies = |remove: &str| {
            project().resolve_copy_files_for(Path::new("/p"), &settings(remove), None, &products())
        };
        assert_eq!(
            copies("YES"),
            [
                copy("/b/Part/Part.framework", true, true),
                copy("/b/Other/Other.dylib", false, false),
                copy("/p/Ready/Kit.framework", true, false),
            ]
        );
        assert!(!copies("NO")[0].is_without_headers);
        let target = copies("YES")[0].target(Path::new("/b/App.app"));
        assert_eq!(target, Path::new("/b/App.app/Frameworks/Part.framework"));
    }

    #[test]
    fn the_headers_that_a_framework_gives_away_are_known() {
        let project = project();
        let headers = |excluded: &str| {
            let settings = ResolvedSettings {
                target: "Part".to_string(),
                settings: [("EXCLUDED_SOURCE_FILE_NAMES", excluded)]
                    .map(|(name, value)| (name.to_string(), value.to_string()))
                    .into(),
                ..ResolvedSettings::default()
            };
            project.headers(Path::new("/p"), &settings)
        };
        let some = headers("Part.h B.h");
        assert_eq!(some.public, [Path::new("/p/Folder/Sub/A.h")]);
        assert_eq!(some.private, [Path::new("/p/Hidden.h")]);
        assert_eq!(
            headers(""),
            Headers {
                public: vec!["/p/Part.h".into(), "/p/Folder/Sub/A.h".into()],
                private: vec!["/p/Hidden.h".into(), "/p/Folder/B.h".into()],
            }
        );
    }
}
