//! The `.pbxproj` object model and build-settings resolution.
//!
//! A pbxproj is a single top-level dictionary with an `objects` table mapping
//! 24-char hex object IDs to objects (each tagged by an `isa` type). We model
//! it generically, then provide typed views for the pieces `xcp` cares about:
//! targets, build configurations, and build phases.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::formats::plist::{Plist, PlistDict, PlistError};

/// A parsed pbxproj document.
#[derive(Debug, Clone)]
pub struct PbxProject {
    /// The ID of the root `PBXProject` object.
    pub root_object_id: String,
    /// All objects, keyed by their 24-char hex ID.
    pub objects: BTreeMap<String, PbxObject>,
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
            Plist::String(s) => Some(s.clone()),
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    /// The file on disk.
    pub source: PathBuf,
    /// Where it belongs inside the bundle, relative to its root, when that is
    /// not simply its file name (a localised resource goes in `<lang>.lproj/`).
    pub destination: Option<String>,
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
    /// Whether it runs before the sources phase rather than after it.
    pub before_sources: bool,
    pub input_paths: Vec<String>,
    pub output_paths: Vec<String>,
    /// `.xcfilelist` files: one path per line, `#` for comments.
    pub input_file_lists: Vec<String>,
    pub output_file_lists: Vec<String>,
}

/// A file a copy-files phase places inside the bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyFile {
    /// The file on disk.
    pub source: PathBuf,
    /// The bundle subdirectory it belongs in (`Frameworks`, `PlugIns`, or empty
    /// for the bundle root).
    pub destination: String,
}

/// A source file belonging to a target, with its resolved absolute path.
#[derive(Debug, Clone)]
pub struct SourceFile {
    /// Absolute filesystem path.
    pub path: PathBuf,
    /// The file type recorded on the file reference, e.g. `sourcecode.swift`.
    pub file_type: Option<String>,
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

    /// All `PBXNativeTarget` objects.
    /// Files and directories a target's "Copy Bundle Resources" phase names,
    /// resolved to absolute paths. These are copied into the `.app` bundle.
    pub fn resolve_resources(&self, base_dir: &Path, target_name: &str) -> Vec<Resource> {
        let Some(target) = self.target(target_name) else {
            return Vec::new();
        };
        let all_paths = self.resolve_all_file_paths(base_dir);
        let mut resources = Vec::new();

        for phase_id in target.strings("buildPhases").unwrap_or_default() {
            let Some(phase) = self.objects.get(&phase_id) else {
                continue;
            };
            if phase.isa != "PBXResourcesBuildPhase" {
                continue;
            }
            for build_file_id in phase.strings("files").unwrap_or_default() {
                let Some(build_file) = self.objects.get(&build_file_id) else {
                    continue;
                };
                let Some(file_ref) = build_file.string("fileRef") else {
                    continue;
                };

                // A localised resource is a variant group: one file per
                // language, each belonging in `<language>.lproj/`.
                if let Some(variant) = self.objects.get(&file_ref) {
                    if variant.isa == "PBXVariantGroup" {
                        let file_name = variant.string("name").unwrap_or_default();
                        for child_id in variant.strings("children").unwrap_or_default() {
                            let Some(child) = self.objects.get(&child_id) else {
                                continue;
                            };
                            let Some(path) = all_paths.get(&child_id) else {
                                continue;
                            };
                            let language = child.string("name").unwrap_or_default();
                            let destination = if language.is_empty() {
                                file_name.clone()
                            } else {
                                // The base may be a storyboard and its
                                // translations `.strings`, so the name is the
                                // file's own.
                                let name =
                                    path.file_name().map_or(file_name.as_str().into(), |name| {
                                        name.to_string_lossy()
                                    });
                                format!("{language}.lproj/{name}")
                            };
                            resources.push(Resource {
                                source: path.clone(),
                                destination: Some(destination),
                            });
                        }
                        continue;
                    }
                }

                if let Some(path) = all_paths.get(&file_ref) {
                    resources.push(Resource {
                        source: path.clone(),
                        destination: None,
                    });
                }
            }
        }
        resources
    }

    /// What a target's frameworks phase links, as linker arguments.
    ///
    /// A `PBXFrameworksBuildPhase` names frameworks and libraries by file
    /// reference; `-framework Name` for a `.framework`, the path itself for a
    /// `.tbd`/`.a`/`.dylib`. Projects that link through this phase rather than
    /// through `OTHER_LDFLAGS` are the common case, so ignoring it means an app
    /// that does not link.
    pub fn resolve_frameworks(&self, base_dir: &Path, target_name: &str) -> Vec<String> {
        self.resolve_frameworks_for(base_dir, target_name, None)
    }

    /// The framework arguments, picking an `.xcframework`'s slice when one is
    /// embedded: a framework bundle holding several platforms cannot be linked
    /// as it is.
    ///
    /// `slice` is the platform and architecture to build for — `("ios", "arm64")`
    /// — plus whether this is a simulator build.
    pub fn resolve_frameworks_for(
        &self,
        base_dir: &Path,
        target_name: &str,
        slice: Option<(&str, &str, bool)>,
    ) -> Vec<String> {
        let Some(target) = self.target(target_name) else {
            return Vec::new();
        };
        let all_paths = self.resolve_all_file_paths(base_dir);
        let mut arguments = Vec::new();

        for phase_id in target.strings("buildPhases").unwrap_or_default() {
            let Some(phase) = self.objects.get(&phase_id) else {
                continue;
            };
            if phase.isa != "PBXFrameworksBuildPhase" {
                continue;
            }
            for build_file_id in phase.strings("files").unwrap_or_default() {
                let Some(build_file) = self.objects.get(&build_file_id) else {
                    continue;
                };
                let Some(file_ref) = build_file.string("fileRef") else {
                    continue;
                };
                let Some(reference) = self.objects.get(&file_ref) else {
                    continue;
                };
                let path = reference.string("path").unwrap_or_default();
                let name = Path::new(&path)
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or(&path)
                    .to_string();

                if path.ends_with(".xcframework") {
                    let chosen = match (slice, all_paths.get(&file_ref)) {
                        (Some((platform, arch, simulator)), Some(resolved)) => {
                            crate::xcframework::select(resolved, platform, arch, simulator).ok()
                        }
                        _ => None,
                    };
                    if let Some(slice) = chosen {
                        if let Some(parent) = slice.framework.parent() {
                            arguments.push(format!("-F{}", parent.to_string_lossy()));
                        }
                        arguments.push("-framework".to_string());
                        arguments.push(slice.name);
                    }
                } else if path.ends_with(".framework") {
                    arguments.push("-framework".to_string());
                    arguments.push(name);
                } else if path.ends_with(".tbd") || path.ends_with(".a") || path.ends_with(".dylib")
                {
                    // A path we can resolve is passed as is; an SDK-relative one
                    // is left to the linker's search paths.
                    match all_paths.get(&file_ref) {
                        Some(resolved) if resolved.exists() => {
                            arguments.push(resolved.to_string_lossy().into_owned())
                        }
                        _ => {
                            if let Some(stem) = path.strip_prefix("lib") {
                                if let Some(stem) = stem.split('.').next() {
                                    arguments.push(format!("-l{stem}"));
                                }
                            }
                        }
                    }
                }
            }
        }
        arguments
    }

    /// The directories of the packages that live in the project.
    ///
    /// A local package is referenced by `XCLocalSwiftPackageReference`, whose
    /// `relativePath` is the package's directory — the one holding its
    /// `Package.swift`.
    pub fn local_packages(&self, base_dir: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for object in self.objects.values() {
            if object.isa != "XCLocalSwiftPackageReference" {
                continue;
            }
            let Some(path) = object.string("relativePath") else {
                continue;
            };
            let dir = base_dir.join(path);
            if dir.join("Package.swift").is_file() {
                out.push(dir);
            }
        }
        out.sort();
        out.dedup();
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

    /// Files a target's copy-files phases place inside the bundle, with the
    /// subdirectory each belongs in (`Frameworks`, `PlugIns`, …).
    ///
    /// `dstSubfolderSpec` numbers the destination: 1 is the bundle root, 6 and 7
    /// are plug-ins, 10 is `Frameworks`. `dstPath` overrides it with a path.
    pub fn resolve_copy_files(&self, base_dir: &Path, target_name: &str) -> Vec<CopyFile> {
        self.resolve_copy_files_for(base_dir, target_name, None)
    }

    /// The same, choosing an `.xcframework`'s slice for the platform being built.
    pub fn resolve_copy_files_for(
        &self,
        base_dir: &Path,
        target_name: &str,
        slice: Option<(&str, &str, bool)>,
    ) -> Vec<CopyFile> {
        let Some(target) = self.target(target_name) else {
            return Vec::new();
        };
        let all_paths = self.resolve_all_file_paths(base_dir);
        let mut copies = Vec::new();

        for phase_id in target.strings("buildPhases").unwrap_or_default() {
            let Some(phase) = self.objects.get(&phase_id) else {
                continue;
            };
            if phase.isa != "PBXCopyFilesBuildPhase" {
                continue;
            }
            let destination = phase
                .string("dstPath")
                .filter(|path| !path.is_empty())
                .or_else(|| match phase.string("dstSubfolderSpec").as_deref() {
                    Some("10") => Some("Frameworks".to_string()),
                    Some("6") | Some("7") => Some("PlugIns".to_string()),
                    Some("1") => Some(String::new()),
                    _ => None,
                });
            let Some(destination) = destination else {
                continue;
            };

            for build_file_id in phase.strings("files").unwrap_or_default() {
                let Some(build_file) = self.objects.get(&build_file_id) else {
                    continue;
                };
                let Some(file_ref) = build_file.string("fileRef") else {
                    continue;
                };
                let Some(path) = all_paths.get(&file_ref) else {
                    continue;
                };
                // An `.xcframework` is not embeddable as it stands: take the
                // slice this build can use.
                let path = if path.extension().and_then(|e| e.to_str()) == Some("xcframework") {
                    match slice {
                        Some((platform, arch, simulator))
                            if crate::xcframework::select(path, platform, arch, simulator)
                                .is_ok() =>
                        {
                            crate::xcframework::select(path, platform, arch, simulator)
                                .map(|slice| slice.framework)
                                .unwrap_or_else(|_| path.clone())
                        }
                        _ => continue,
                    }
                } else {
                    path.clone()
                };
                copies.push(CopyFile {
                    source: path,
                    destination: destination.clone(),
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

    /// The targets `name` depends on, in the order the project lists them.
    ///
    /// A target's `dependencies` hold `PBXTargetDependency` objects, each naming
    /// the target it waits for.
    pub fn target_dependencies(&self, name: &str) -> Vec<String> {
        let Some(target) = self.target(name) else {
            return Vec::new();
        };
        let mut names = Vec::new();
        for dependency_id in target.strings("dependencies").unwrap_or_default() {
            let Some(dependency) = self.objects.get(&dependency_id) else {
                continue;
            };
            let Some(target_id) = dependency.string("target") else {
                continue;
            };
            if let Some(dependency_target) = self.objects.get(&target_id) {
                if let Some(dependency_name) = dependency_target.string("name") {
                    names.push(dependency_name);
                }
            }
        }
        names
    }

    /// Every target that has to be built before `name`, dependencies first, with
    /// `name` last. A dependency cycle is broken at the point it is found rather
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
        for dependency in self.target_dependencies(name) {
            self.visit(&dependency, order, visiting);
        }
        visiting.pop();
        if !order.iter().any(|built| built == name) {
            order.push(name.to_string());
        }
    }

    /// Whether a target produces a static library, which dependents link.
    pub fn is_static_library(&self, name: &str) -> bool {
        self.target(name)
            .and_then(|t| t.string("productType"))
            .map(|product_type| product_type.ends_with(".library.static"))
            .unwrap_or(false)
    }

    /// Resolve every file reference in the project's group tree to an absolute
    /// path, starting from the project's `mainGroup`.
    fn resolve_all_file_paths(&self, base_dir: &Path) -> BTreeMap<String, PathBuf> {
        let mut paths = GroupPaths {
            base_dir,
            files: BTreeMap::new(),
            visited: BTreeSet::new(),
        };
        if let Some(id) = self.project().and_then(|p| p.string("mainGroup")) {
            self.walk_group(&id, base_dir, &mut paths);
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
                "PBXFileReference" | "XCVersionGroup" => {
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
        let file_paths = self.resolve_all_file_paths(base_dir);
        let mut out = Vec::new();
        let Some(target) = self.target(target_name) else {
            return out;
        };
        for phase_id in target.ids("buildPhases") {
            let Some(phase) = self.objects.get(phase_id) else {
                continue;
            };
            if phase.isa != "PBXSourcesBuildPhase" {
                continue;
            }
            for build_file_id in phase.ids("files") {
                let Some(build_file) = self.objects.get(build_file_id) else {
                    continue;
                };
                let Some(file_ref_id) = build_file.string("fileRef") else {
                    continue;
                };
                let Some(file_ref) = self.objects.get(&file_ref_id) else {
                    continue;
                };
                // A localised source, such as an `.intentdefinition`, is a
                // variant group with one file per language.
                let ids = if file_ref.isa == "PBXVariantGroup" {
                    file_ref.ids("children")
                } else {
                    vec![file_ref_id.as_str()]
                };
                for id in ids {
                    let Some(path) = file_paths.get(id) else {
                        continue;
                    };
                    out.push(SourceFile {
                        path: path.clone(),
                        file_type: self
                            .objects
                            .get(id)
                            .and_then(|file| file.string("lastKnownFileType")),
                    });
                }
            }
        }
        out
    }

    /// Resolve the build settings for target `target_name` under configuration
    /// `config_name`, merging project- and target-level settings and expanding
    /// `$(VAR)` / `$(inherited)` references.
    pub fn resolve_settings(
        &self,
        target_name: &str,
        config_name: &str,
    ) -> Result<ResolvedSettings, ResolveError> {
        self.resolve_settings_in(target_name, config_name, Path::new("."))
    }

    /// Resolve settings with `base_dir` as the root for `.xcconfig` paths.
    pub fn resolve_settings_in(
        &self,
        target_name: &str,
        config_name: &str,
        base_dir: &Path,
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

        // A configuration may keep its settings in an `.xcconfig` file. Those are
        // the base layer: the configuration's own settings override them, and the
        // target's override the project's.
        let all_paths = self.resolve_all_file_paths(base_dir);
        let project_xcconfig = xcconfig_entries_of(project_config, &all_paths);
        let target_xcconfig = xcconfig_entries_of(target_config, &all_paths);

        let mut project_settings = collect_settings(project_config);
        apply_xcconfig(&project_xcconfig, &mut project_settings);
        let mut target_settings = collect_settings(target_config);
        apply_xcconfig(&target_xcconfig, &mut target_settings);

        let tname = target
            .string("name")
            .unwrap_or_else(|| target_name.to_string());
        let settings = resolve_in(&project_settings, &target_settings, &tname, Some(base_dir));

        Ok(ResolvedSettings {
            target: target_name.to_string(),
            configuration: config_name.to_string(),
            settings,
        })
    }
}

/// The `.xcconfig` entries a configuration names, following its
/// `baseConfigurationReference` and the file's own includes.
fn xcconfig_entries_of(
    config: &PbxObject,
    paths: &BTreeMap<String, PathBuf>,
) -> Vec<crate::xcconfig::Entry> {
    let Some(reference_id) = config.string("baseConfigurationReference") else {
        return Vec::new();
    };
    // The file reference's own `path` is relative to its group, so the resolved
    // path is the one to read. A file that is named but unreadable, or that
    // `#include`s something that is not there, is reported rather than treated as
    // empty — silently losing signing or endpoint settings is the worse outcome.
    match paths.get(&reference_id) {
        Some(path) => match crate::xcconfig::try_read(path) {
            Ok(entries) => entries,
            Err(error) => {
                eprintln!("xcp: {error}");
                Vec::new()
            }
        },
        None => Vec::new(),
    }
}

/// Split a setting's text into list items, honouring quotes.
fn split_list(value: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for ch in value.chars() {
        match ch {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !current.is_empty() {
                    items.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        items.push(current);
    }
    items
}

/// Fold `.xcconfig` entries under a configuration's own settings.
fn apply_xcconfig(entries: &[crate::xcconfig::Entry], settings: &mut BTreeMap<String, RawSetting>) {
    if entries.is_empty() {
        return;
    }
    // The file is the base layer, so its values only fill in what the
    // configuration does not set — except where `$(inherited)` asks for both.
    let mut flat: BTreeMap<String, String> = BTreeMap::new();
    for (key, raw) in settings.iter() {
        flat.insert(key.clone(), raw.items.join(" "));
    }
    crate::xcconfig::apply(entries, &mut flat);
    for (key, value) in flat {
        let existing = settings.get(&key);
        let from_file = entries.iter().any(|(k, _)| k == &key);
        if existing.is_none() || (from_file && existing.map(|r| r.is_list).unwrap_or(false)) {
            settings.insert(
                key,
                RawSetting {
                    items: split_list(&value),
                    is_list: value.contains(' '),
                },
            );
        }
    }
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

/// A fully resolved set of build settings for one target/configuration.
#[derive(Debug, Clone)]
pub struct ResolvedSettings {
    pub target: String,
    pub configuration: String,
    pub settings: BTreeMap<String, SettingValue>,
}

/// A resolved setting value: either a string or a list of strings.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingValue {
    Str(String),
    List(Vec<String>),
}

#[derive(Debug)]
pub enum ResolveError {
    UnknownTarget(String),
    UnknownConfiguration(String),
    MissingField(&'static str),
    MissingObject(String),
    NoProjectObject,
}

impl std::fmt::Display for ResolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ResolveError::UnknownTarget(t) => write!(f, "unknown target '{t}'"),
            ResolveError::UnknownConfiguration(c) => write!(f, "unknown configuration '{c}'"),
            ResolveError::MissingField(field) => write!(f, "missing field '{field}'"),
            ResolveError::MissingObject(id) => write!(f, "missing object {id}"),
            ResolveError::NoProjectObject => write!(f, "no PBXProject root object"),
        }
    }
}

impl std::error::Error for ResolveError {}

/// A raw (unexpanded) setting value, preserving list-ness.
#[derive(Debug, Clone)]
struct RawSetting {
    items: Vec<String>,
    is_list: bool,
}

fn raw_to_setting(rs: &RawSetting) -> SettingValue {
    if rs.is_list {
        SettingValue::List(rs.items.clone())
    } else {
        SettingValue::Str(rs.items.first().cloned().unwrap_or_default())
    }
}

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

/// Collect a configuration's `buildSettings` into raw settings.
fn collect_settings(config: &PbxObject) -> BTreeMap<String, RawSetting> {
    let mut out = BTreeMap::new();
    if let Some(Plist::Dict(settings)) = config.get("buildSettings") {
        for (key, value) in settings.entries() {
            match value {
                Plist::Array(items) => {
                    let list: Vec<String> = items.iter().map(plist_to_setting_string).collect();
                    out.insert(
                        key.clone(),
                        RawSetting {
                            items: list,
                            is_list: true,
                        },
                    );
                }
                other => {
                    out.insert(
                        key.clone(),
                        RawSetting {
                            items: vec![plist_to_setting_string(other)],
                            is_list: false,
                        },
                    );
                }
            }
        }
    }
    out
}

fn plist_to_setting_string(value: &Plist) -> String {
    match value {
        Plist::String(s) => s.clone(),
        Plist::Bool(b) => if *b { "YES" } else { "NO" }.to_string(),
        Plist::Array(items) => items
            .iter()
            .map(plist_to_setting_string)
            .collect::<Vec<_>>()
            .join(" "),
        Plist::Dict(_) => String::new(),
    }
}

/// Merge project + target settings and expand variable references.
#[cfg(test)]
fn resolve(
    project_settings: &BTreeMap<String, RawSetting>,
    target_settings: &BTreeMap<String, RawSetting>,
    target_name: &str,
) -> BTreeMap<String, SettingValue> {
    resolve_in(project_settings, target_settings, target_name, None)
}

/// The same, knowing where the project lives so `$(SRCROOT)` can be expanded.
fn resolve_in(
    project_settings: &BTreeMap<String, RawSetting>,
    target_settings: &BTreeMap<String, RawSetting>,
    target_name: &str,
    base_dir: Option<&Path>,
) -> BTreeMap<String, SettingValue> {
    // The project's own values first, expanded with nothing to inherit: a
    // `$(inherited)` at project level has no parent, and splicing the project's
    // value into itself multiplies the list once per expansion pass — which is
    // how a header search path became thirty copies of itself.
    let mut inherited: BTreeMap<String, SettingValue> = project_settings
        .iter()
        .map(|(key, raw)| (key.clone(), raw_to_setting(raw)))
        .collect();
    for _ in 0..16 {
        let mut changed = false;
        let keys: Vec<String> = inherited.keys().cloned().collect();
        for key in keys {
            let Some(current) = inherited.get(&key).cloned() else {
                continue;
            };
            let expanded = expand_setting(&key, &current, &inherited, &None);
            if expanded != current {
                inherited.insert(key, expanded);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    // Working map starts as the project settings, overlaid by target settings.
    let mut map: BTreeMap<String, SettingValue> = inherited.clone();
    for (k, rs) in target_settings {
        map.insert(k.clone(), raw_to_setting(rs));
    }

    // Seed the settings xcodebuild provides that projects reference: the target
    // name, and the developer directory (test bundles link XCTest from it).
    map.insert(
        "TARGET_NAME".to_string(),
        SettingValue::Str(target_name.to_string()),
    );
    if let Some(developer_dir) = developer_directory() {
        map.insert(
            "DEVELOPER_DIR".to_string(),
            SettingValue::Str(developer_dir),
        );
    }
    // Paths in a project are written relative to these, so they have to resolve
    // for anything that names a directory: header search paths, framework paths,
    // a script's inputs.
    if let Some(base_dir) = base_dir {
        let root = base_dir.to_string_lossy().into_owned();
        map.insert("SRCROOT".to_string(), SettingValue::Str(root.clone()));
        map.insert("PROJECT_DIR".to_string(), SettingValue::Str(root.clone()));
        map.insert("SOURCE_ROOT".to_string(), SettingValue::Str(root));
    }

    // Fixed-point expansion of $(VAR) and $(inherited).
    for _ in 0..32 {
        let mut changed = false;
        let keys: Vec<String> = map.keys().cloned().collect();
        for key in keys {
            let current = map.get(&key).cloned();
            let Some(current) = current else { continue };
            let inherited_value = inherited.get(&key).cloned();
            let expanded = expand_setting(&key, &current, &map, &inherited_value);
            if expanded != current {
                map.insert(key, expanded);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    map
}

/// The longest value a setting expands to. A reference that would pass it is
/// dropped.
const MAX_SETTING_LENGTH: usize = 1 << 20;

/// Expand the value of setting `key`, resolving `$(VAR)` and `$(inherited)`.
fn expand_setting(
    key: &str,
    value: &SettingValue,
    map: &BTreeMap<String, SettingValue>,
    inherited: &Option<SettingValue>,
) -> SettingValue {
    match value {
        SettingValue::Str(s) => SettingValue::Str(expand_string(key, s, map, inherited)),
        SettingValue::List(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                // A literal `$(inherited)` element splices in the inherited
                // list (or is dropped when nothing is inherited). We must not
                // run it through expand_string first, or it collapses to "".
                if item == "$(inherited)" {
                    match inherited {
                        Some(SettingValue::List(inh_list)) => {
                            for s in inh_list {
                                out.push(expand_string(key, s, map, inherited));
                            }
                        }
                        Some(SettingValue::Str(v)) => {
                            out.push(expand_string(key, v, map, inherited))
                        }
                        None => {} // nothing inherited -> drop the element
                    }
                    continue;
                }
                out.push(expand_string(key, item, map, inherited));
            }
            SettingValue::List(out)
        }
    }
}

fn expand_string(
    key: &str,
    s: &str,
    map: &BTreeMap<String, SettingValue>,
    inherited: &Option<SettingValue>,
) -> String {
    if !s.contains("$(") {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '$' && chars.peek() == Some(&'(') {
            chars.next(); // consume '('
            let mut var = String::new();
            let mut closed = false;
            for ch in chars.by_ref() {
                if ch == ')' {
                    closed = true;
                    break;
                }
                var.push(ch);
            }
            if !closed {
                out.push('$');
                out.push('(');
                out.push_str(&var);
                continue;
            }
            // A setting that names itself means the value it inherits.
            let inherits = var == "inherited" || var == key;
            let value = if inherits {
                inherited.as_ref()
            } else {
                map.get(&var)
            };
            let text = match value {
                Some(SettingValue::Str(text)) => text.clone(),
                Some(SettingValue::List(items)) => items.join(" "),
                None if inherits => String::new(),
                // Unknown variable: leave as-is (xcodebuild often leaves it).
                None => format!("$({var})"),
            };
            // Settings that each name another twice double at every step, so a
            // short project could ask for more memory than there is.
            if out.len() + text.len() <= MAX_SETTING_LENGTH {
                out.push_str(&text);
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_variables() {
        let mut target = BTreeMap::new();
        target.insert(
            "PRODUCT_NAME".to_string(),
            RawSetting {
                items: vec!["$(TARGET_NAME)".to_string()],
                is_list: false,
            },
        );
        let result = resolve(&BTreeMap::new(), &target, "MyApp");
        assert_eq!(
            result.get("PRODUCT_NAME"),
            Some(&SettingValue::Str("MyApp".into()))
        );
    }

    #[test]
    fn expands_inherited_in_list() {
        let mut project = BTreeMap::new();
        project.insert(
            "LD_RUNPATH_SEARCH_PATHS".to_string(),
            RawSetting {
                items: vec!["@loader_path".to_string()],
                is_list: true,
            },
        );
        let mut target = BTreeMap::new();
        target.insert(
            "LD_RUNPATH_SEARCH_PATHS".to_string(),
            RawSetting {
                items: vec![
                    "$(inherited)".to_string(),
                    "@executable_path/Frameworks".to_string(),
                ],
                is_list: true,
            },
        );

        let result = resolve(&project, &target, "MyApp");
        assert_eq!(
            result.get("LD_RUNPATH_SEARCH_PATHS"),
            Some(&SettingValue::List(vec![
                "@loader_path".to_string(),
                "@executable_path/Frameworks".to_string(),
            ]))
        );
    }

    #[test]
    fn target_overrides_project() {
        let mut project = BTreeMap::new();
        project.insert(
            "PRODUCT_NAME".to_string(),
            RawSetting {
                items: vec!["ProjectName".to_string()],
                is_list: false,
            },
        );
        let mut target = BTreeMap::new();
        target.insert(
            "PRODUCT_NAME".to_string(),
            RawSetting {
                items: vec!["TargetName".to_string()],
                is_list: false,
            },
        );
        let result = resolve(&project, &target, "MyApp");
        assert_eq!(
            result.get("PRODUCT_NAME"),
            Some(&SettingValue::Str("TargetName".into()))
        );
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

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("xcp_xcfw_project_{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_device_build_links_and_embeds_the_device_slice() {
        let dir = temp_dir("device");
        let project = project_with_a_bundle(&dir);

        let arguments = project.resolve_frameworks_for(&dir, "App", Some(("ios", "arm64", false)));
        let slice_dir = dir.join("Kit.xcframework/ios-arm64");
        assert!(
            arguments.contains(&format!("-F{}", slice_dir.display())),
            "{arguments:?}"
        );
        assert!(arguments.contains(&"-framework".to_string()));
        assert!(arguments.contains(&"Kit".to_string()));

        let copies = project.resolve_copy_files_for(&dir, "App", Some(("ios", "arm64", false)));
        assert_eq!(copies.len(), 1);
        assert_eq!(copies[0].destination, "Frameworks");
        assert!(
            copies[0].source.ends_with("ios-arm64/Kit.framework"),
            "embedded {}",
            copies[0].source.display()
        );
    }

    #[test]
    fn a_simulator_build_takes_the_simulator_slice() {
        let dir = temp_dir("simulator");
        let project = project_with_a_bundle(&dir);
        let copies = project.resolve_copy_files_for(&dir, "App", Some(("ios", "x86_64", true)));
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

    #[test]
    fn a_file_referenced_from_the_project_root_resolves_there() {
        // `sourceTree = SOURCE_ROOT` is how Xcode writes a file that is not
        // inside a group's directory; joining it to the group gives a path that
        // does not exist.
        let dir = std::env::temp_dir().join("xcp_source_root");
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
            .resolve_settings_in("App", "Debug", Path::new("/repo"))
            .unwrap();
        assert_eq!(
            settings.settings["OTHER_LDFLAGS"],
            SettingValue::Str(" -lz ".to_string())
        );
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
            .resolve_settings_in("App", "Debug", Path::new("/repo"))
            .unwrap();
        for (key, value) in &settings.settings {
            if let SettingValue::Str(text) = value {
                assert!(text.len() <= MAX_SETTING_LENGTH, "{key} is {}", text.len());
            }
        }
    }

    #[test]
    fn inherited_paths_are_joined_not_replaced() {
        let project = project("");
        let settings = project
            .resolve_settings_in("App", "Debug", Path::new("/repo"))
            .expect("resolves");
        let paths = match settings.settings.get("HEADER_SEARCH_PATHS") {
            Some(SettingValue::List(items)) => items.clone(),
            other => panic!("expected a list, got {other:?}"),
        };
        // The target's own entry first, then what it inherited from the project.
        assert!(
            paths.iter().any(|path| path.ends_with("/target")),
            "{paths:?}"
        );
        assert!(
            paths.iter().any(|path| path.ends_with("/project/include")),
            "{paths:?}"
        );
        assert!(
            paths.iter().any(|path| path == "/repo/target"),
            "SRCROOT was not expanded: {paths:?}"
        );
    }

    #[test]
    fn a_condition_named_setting_does_not_override_the_plain_one() {
        // Xcode writes `SETTING[sdk=iphoneos*]`; a build that ignores the
        // condition must not let it win, and must not fail on it either.
        let project = project(
            r#""OTHER_LDFLAGS" = "-lplain"; "OTHER_LDFLAGS[sdk=iphoneos*]" = "-licondition";"#,
        );
        let settings = project
            .resolve_settings_in("App", "Debug", Path::new("/repo"))
            .expect("resolves");
        let flags = settings.settings.get("OTHER_LDFLAGS").cloned();
        assert!(
            matches!(&flags, Some(SettingValue::Str(text)) if text.contains("plain")),
            "the unconditional value was lost: {flags:?}"
        );
    }
}
