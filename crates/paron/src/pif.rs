//! Projects as the input of Swift Build, the open source engine of Xcode.
//!
//! Swift Build does not read an `.xcodeproj`. Its input is a list of objects in JSON (the
//! "project interchange format"): one workspace, its projects and their targets. They say
//! what the project file says, so the settings, the rules and the order of the build stay
//! the work of Swift Build. `xcodebuild -dumpPIF` writes the same list on a Mac, and the
//! tests compare this one with it.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::Scope;
use crate::accents::{self, decomposed};
use crate::filetype::{self, Rule};
use crate::formats::plist::Plist;
use crate::formats::xml::Element;
use crate::pbxproj::{
    PbxObject, PbxProject, files_in_other_case, is_swift_package, list_folder, other_name,
    plist_to_setting_string, settings_of, strings_of, subfolder,
};
use crate::settings::{on_disk, split_words};
use crate::xcproj;

mod packages;

pub(crate) use packages::uses_packages;

use packages::Packages;

/// A project of the workspace.
#[derive(Debug)]
pub struct Member {
    pub project: PbxProject,
    /// The `.xcodeproj`.
    pub path: PathBuf,
    /// The folder that holds it.
    pub base_dir: PathBuf,
}

/// A file whose name in the app is not the one on this disk, because its accents have another form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherName {
    pub path: PathBuf,
    pub name: String,
}

/// What Swift Build reads, and what is not as the project has it.
#[derive(Debug)]
pub struct Description {
    pub objects: Value,
    pub warnings: Vec<String>,
    /// The files that a Mac compiled and that take the place of their source.
    pub compiled: BTreeSet<PathBuf>,
    /// The files with another name in the app, by their names in `objects`.
    pub names: BTreeMap<String, OtherName>,
}

/// Describe the project or workspace at `path`, with the projects that it refers to.
///
/// The Swift packages that it needs come into the folder `packages`. `scope` says what the build is
/// for, except for the folder of the project.
pub fn read(path: &Path, packages: Option<&Path>, scope: &Scope) -> Result<Description, String> {
    let path = std::path::absolute(path).map_err(|error| error.to_string())?;
    let (members, folders, resolved) = open(&path)?;
    let packages = packages::read(&members, &folders, &resolved, packages)?;
    workspace(&path, &members, packages, scope)
}

/// Describe a project or workspace without its Swift packages, for a look at its own files.
pub fn read_without_packages(path: &Path, scope: &Scope) -> Result<Description, String> {
    let path = std::path::absolute(path).map_err(|error| error.to_string())?;
    let (members, ..) = open(&path)?;
    workspace(&path, &members, Packages::unknown(), scope)
}

/// Whether a project or workspace needs Swift packages. This does not get them.
///
/// # Errors
///
/// When the project asks for a package in a way that is not supported.
pub fn needs_packages(path: &Path) -> Result<bool, String> {
    let path = std::path::absolute(path).map_err(|error| error.to_string())?;
    let (members, folders, _) = open(&path)?;
    let is_needed = packages::are_needed(&members);
    if is_needed {
        packages::manifest(&members, &folders)?;
    }
    Ok(is_needed)
}

/// The projects of a project or workspace, the folders of the Swift packages that a
/// workspace lists, and the file with the versions of all packages.
fn open(path: &Path) -> Result<(Vec<Member>, Vec<PathBuf>, PathBuf), String> {
    let (paths, folders, shared) = if path.extension().is_some_and(|it| it == "xcworkspace") {
        let (projects, folders) = contents_of(path)?;
        (projects, folders, path.to_path_buf())
    } else {
        (
            vec![path.to_path_buf()],
            Vec::new(),
            path.join("project.xcworkspace"),
        )
    };
    let mut members: Vec<Member> = Vec::new();
    let mut seen = BTreeSet::new();
    let mut waiting = VecDeque::from(paths);
    while let Some(path) = waiting.pop_front() {
        if !seen.insert(std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone())) {
            continue;
        }
        let (project, base_dir) = xcproj::open(&path)?;
        let member = Member {
            project,
            path,
            base_dir,
        };
        waiting.extend(member.references());
        members.push(member);
    }
    let resolved = shared.join("xcshareddata/swiftpm/Package.resolved");
    Ok((members, folders, resolved))
}

impl Member {
    /// The folder that the paths of the project start from.
    fn directory(&self) -> PathBuf {
        self.project.directory(&self.base_dir)
    }

    /// The other projects that this one has in it. A lost one is an error only for a
    /// target that needs it.
    fn references(&self) -> Vec<PathBuf> {
        let root = self.project.object(&self.project.root_object_id);
        let Some(Plist::Array(references)) = root.and_then(|it| it.get("projectReferences")) else {
            return Vec::new();
        };
        let paths = self.project.resolve_all_file_paths(&self.directory());
        let path = |reference: &Plist| match reference {
            Plist::Dict(reference) => {
                let id = reference.get("ProjectRef")?.as_str_value()?;
                Some(on_disk(paths.get(id)?)).filter(|it| xcproj::document(it).is_file())
            }
            _ => None,
        };
        references.iter().filter_map(path).collect()
    }
}

/// The projects that a workspace lists, and the folders of its Swift packages.
pub fn contents_of(workspace: &Path) -> Result<(Vec<PathBuf>, Vec<PathBuf>), String> {
    let file = workspace.join("contents.xcworkspacedata");
    let bytes = std::fs::read_to_string(&file)
        .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
    let root = crate::formats::xml::parse(&bytes)
        .map_err(|error| format!("cannot parse {}: {error}", file.display()))?;
    let mut all = Vec::new();
    let folder = workspace.parent().unwrap_or(Path::new("/"));
    add_contents(&root, folder, folder, &mut all)?;
    Ok(all.into_iter().partition(|it| !is_swift_package(it)))
}

fn add_contents(
    element: &Element,
    workspace_folder: &Path,
    folder: &Path,
    all: &mut Vec<PathBuf>,
) -> Result<(), String> {
    for child in &element.children {
        let location = child.attribute("location").unwrap_or_default();
        let (kind, relative) = location.split_once(':').unwrap_or(("group", location));
        let path = match kind {
            "group" => folder.join(relative),
            "container" => workspace_folder.join(relative),
            "absolute" => PathBuf::from(relative),
            other => return Err(format!("the location {other}: is not supported")),
        };
        if child.name == "Group" {
            add_contents(child, workspace_folder, &path, all)?;
        } else if path.extension().is_some_and(|it| it == "xcodeproj") || is_swift_package(&path) {
            all.push(path);
        }
    }
    Ok(())
}

/// The objects of a workspace. `path` is the `.xcworkspace`, or the one project.
fn workspace(
    path: &Path,
    members: &[Member],
    packages: Packages,
    scope: &Scope,
) -> Result<Description, String> {
    let mut objects = Vec::new();
    let mut projects = Vec::new();
    let compiled = RefCell::default();
    let names = RefCell::default();
    let warnings = RefCell::new(packages.warnings.clone());
    let watch = watch_targets(members);
    for (index, member) in members.iter().enumerate() {
        let directory = member.directory();
        let writer = Writer {
            members,
            index,
            paths: member.project.resolve_all_file_paths(&directory),
            directory,
            watch: &watch,
            packages: &packages,
            scope,
            warnings: &warnings,
            compiled: &compiled,
            names: &names,
        };
        let mut targets = Vec::new();
        let root = writer.object(&writer.project().root_object_id)?;
        for target in writer.objects(root, "targets")? {
            targets.push(add(&mut objects, "target", writer.target(target)?));
        }
        let project = writer.root(targets)?;
        projects.push(add(&mut objects, "project", project));
    }
    projects.extend(packages.projects());
    objects.extend(packages.objects);
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let workspace = json!({
        "guid": format!("workspace:{}", path.display()),
        "name": name,
        "path": path,
        "projects": projects,
    });
    add(&mut objects, "workspace", workspace);
    // The workspace has to be the first.
    objects.rotate_right(1);
    Ok(Description {
        objects: Value::Array(objects),
        warnings: warnings.into_inner(),
        compiled: compiled.into_inner(),
        names: names.into_inner(),
    })
}

/// The targets for a watch, by the names that they have in the workspace.
fn watch_targets(members: &[Member]) -> BTreeMap<String, String> {
    let mut all = BTreeMap::new();
    for (index, member) in members.iter().enumerate() {
        let scope = Scope {
            project_dir: member.directory(),
            ..Scope::default()
        };
        for target in member.project.objects_of_type("PBXNativeTarget") {
            let kind = text(target, "productType");
            let name = text(target, "name");
            // A target that is for the phone in one configuration stays.
            let is_for_watch = |configuration: &str| {
                let configuration = member.project.object(configuration);
                let configuration = configuration.map(|it| text(it, "name"));
                let settings = member.project.written_settings(
                    &name,
                    &configuration.unwrap_or_default(),
                    &scope,
                );
                settings.is_ok_and(|it| it.text("SDKROOT").starts_with("watch"))
            };
            let list = text(target, "buildConfigurationList");
            let list = member.project.object(&list);
            let configurations = list.map(|it| it.ids("buildConfigurations"));
            let configurations = configurations.unwrap_or_default();
            // The container is an app for the phone.
            if !kind.ends_with("watchapp2-container")
                && (kind.contains("application.watchapp")
                    || kind.contains("watchkit")
                    || !configurations.is_empty()
                        && configurations.iter().all(|it| is_for_watch(it)))
            {
                all.insert(guid(index, &target.id), name);
            }
        }
    }
    all
}

/// Add an object and return its signature, by which the others name it. Swift Build reads
/// an object again when its signature changes.
fn add(objects: &mut Vec<Value>, kind: &str, contents: Value) -> String {
    let signature = signature(kind, &contents);
    objects.push(json!({ "type": kind, "signature": signature, "contents": contents }));
    signature
}

fn signature(kind: &str, contents: &Value) -> String {
    let hash = crate::sign::sha256(contents.to_string().as_bytes());
    let hash: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{}@v11_hash={hash}", kind.to_uppercase())
}

/// Give each object the signature of its contents after a change. Otherwise Swift Build takes the
/// object of an earlier build.
pub(crate) fn sign_again(objects: &mut Value) {
    let mut changed: HashMap<Value, Value> = HashMap::new();
    // An object names the ones of the kind before it.
    for (kind, list) in [
        ("target", ""),
        ("project", "targets"),
        ("workspace", "projects"),
    ] {
        let all = objects.as_array_mut().into_iter().flatten();
        for object in all.filter(|it| it["type"] == kind) {
            let named = object["contents"].get_mut(list);
            for name in named.and_then(Value::as_array_mut).into_iter().flatten() {
                if let Some(new) = changed.get(name) {
                    *name = new.clone();
                }
            }
            let new = json!(signature(kind, &object["contents"]));
            let old = std::mem::replace(&mut object["signature"], new.clone());
            changed.insert(old, new);
        }
    }
}

struct Writer<'a> {
    members: &'a [Member],
    index: usize,
    /// The folder that the paths of the project start from.
    directory: PathBuf,
    /// The files of the project, as it writes them.
    paths: BTreeMap<String, PathBuf>,
    watch: &'a BTreeMap<String, String>,
    packages: &'a Packages,
    scope: &'a Scope,
    warnings: &'a RefCell<Vec<String>>,
    compiled: &'a RefCell<BTreeSet<PathBuf>>,
    names: &'a RefCell<BTreeMap<String, OtherName>>,
}

impl<'a> Writer<'a> {
    fn project(&self) -> &'a PbxProject {
        &self.members[self.index].project
    }

    fn object(&self, id: &str) -> Result<&'a PbxObject, String> {
        let project = self.project();
        project
            .object(id)
            .ok_or_else(|| format!("{}: there is no object {id}", project.name))
    }

    fn objects(&self, owner: &PbxObject, key: &str) -> Result<Vec<&'a PbxObject>, String> {
        owner
            .ids(key)
            .into_iter()
            .map(|id| self.object(id))
            .collect()
    }

    /// The name of an object that no other object of the workspace has.
    fn guid(&self, id: &str) -> String {
        guid(self.index, id)
    }

    fn warn(&self, message: String) {
        let mut warnings = self.warnings.borrow_mut();
        if !warnings.contains(&message) {
            warnings.push(message);
        }
    }

    /// Whether `target` goes without another target, because that one is for a watch.
    fn leaves_out(&self, other: &str, target: &PbxObject) -> bool {
        let Some(name) = self.watch.get(other) else {
            return false;
        };
        if self.watch.contains_key(&self.guid(&target.id)) {
            return false;
        }
        let target = text(target, "name");
        self.warn(format!(
            "'{name}' is for watchOS, which is not supported, and is left out (in target '{target}')"
        ));
        true
    }

    /// The real path of a file or folder, when the disk has it in another case than the
    /// project, or with another form of its accents.
    fn moved(&self, object: &PbxObject) -> Option<PathBuf> {
        let tree = source_tree(object);
        if !["<group>", "SOURCE_ROOT", "<absolute>"].contains(&tree.as_str()) {
            return None;
        }
        let written = self.paths.get(&object.id)?;
        Some(on_disk(written)).filter(|it| it != written)
    }

    /// Put the real path in the description of a file or folder. Swift Build opens it as
    /// it is written, which only a Mac forgives.
    fn correct_case(&self, object: &PbxObject, value: &mut Value) {
        if let Some(path) = self.moved(object) {
            value["path"] = json!(path);
            value["sourceTree"] = json!("<absolute>");
        }
    }

    /// Remember the name of a resource in the app, when this disk has it with other accents.
    ///
    /// A file has the name of the project there, and so has a texture atlas. What another tool of Xcode
    /// writes, and a folder, has accents of their own in any case.
    fn note_name(&self, object: &PbxObject, value: &Value) {
        let Some(written) = self.paths.get(&object.id) else {
            return;
        };
        let path = on_disk(written);
        let file_type = value["fileType"].as_str().unwrap_or_default();
        let name = written.file_name().unwrap_or_default().to_string_lossy();
        let keeps_name = file_type == "folder.skatlas" || path.is_file();
        let name = if keeps_name && !is_named_by_a_tool(file_type) {
            name.into_owned()
        } else {
            decomposed(&name)
        };
        self.add_name(value, file_type, path, name);
    }

    fn add_name(&self, value: &Value, file_type: &str, path: PathBuf, name: String) {
        let guid = value["guid"].as_str().unwrap_or_default().to_string();
        if has_name_in_app(file_type) && accents::differ(&path, Path::new(&name)) {
            let other = OtherName { path, name };
            self.names.borrow_mut().insert(guid, other);
        }
    }

    fn root(&self, targets: Vec<String>) -> Result<Value, String> {
        let member = &self.members[self.index];
        let root = self.object(&self.project().root_object_id)?;
        let (configurations, default) = self.configurations(root)?;
        let main = self.object(&text(root, "mainGroup"))?;
        let mut tree = self.group(main)?;
        tree["name"] = json!(member.project.name);
        let recovered = self.recovered(main);
        if !recovered.is_empty() {
            let group = json!({
                "guid": self.guid("recovered"),
                "type": "group",
                "name": "Recovered References",
                "path": "",
                "sourceTree": "<group>",
                "children": recovered,
            });
            match &mut tree["children"] {
                Value::Array(children) => children.push(group),
                none => *none = json!([group]),
            }
        }
        Ok(json!({
            "guid": self.guid(&root.id),
            "path": member.path,
            "projectDirectory": self.directory,
            "targets": targets,
            "groupTree": tree,
            "buildConfigurations": configurations,
            "defaultConfigurationName": default,
            "developmentRegion": root.string("developmentRegion").unwrap_or_else(|| "en".into()),
            "knownRegions": root.strings("knownRegions").unwrap_or_default(),
            "classPrefix": self.class_prefix().unwrap_or_default(),
            "appPreferencesBuildSettings": {},
        }))
    }

    /// What the names of the classes start with that a build makes of an intent definition.
    fn class_prefix(&self) -> Option<&str> {
        let Some(Plist::Dict(attributes)) = self.project().project()?.get("attributes") else {
            return None;
        };
        attributes.get("CLASSPREFIX")?.as_str_value()
    }

    /// The files that a phase or a configuration names and no group has.
    fn recovered(&self, main: &PbxObject) -> Vec<Value> {
        let project = self.project();
        let mut groups = vec![main];
        let mut in_groups = BTreeSet::new();
        while let Some(group) = groups.pop() {
            let children = group.ids("children").into_iter();
            let children = children.filter_map(|id| project.object(id));
            groups.extend(children.filter(|child| in_groups.insert(child.id.clone())));
        }
        // They are next to the project, also when the main group has a folder.
        let up = "../".repeat(Path::new(&text(main, "path")).components().count());
        let mut files = BTreeMap::new();
        let named = [
            ("PBXBuildFile", "fileRef"),
            ("XCBuildConfiguration", "baseConfigurationReference"),
        ];
        let named = named.into_iter().flat_map(|(isa, key)| {
            let objects = project.objects_of_type(isa).into_iter();
            objects.filter_map(move |it| it.string(key))
        });
        for id in named {
            let reference = project.object(&id);
            let is_lost = |it: &&PbxObject| {
                it.isa == "PBXFileReference"
                    && !in_groups.contains(&it.id)
                    && self.maker(it).is_none()
            };
            if let Some(reference) = reference.filter(is_lost) {
                let mut file = self.file(reference, "group");
                if file["sourceTree"] == "<group>" {
                    file["path"] = json!(format!("{up}{}", text(reference, "path")));
                }
                files.insert(&reference.id, file);
            }
        }
        files.into_values().collect()
    }

    /// The configurations of a project or a target, and the name of the default one.
    fn configurations(&self, owner: &PbxObject) -> Result<(Vec<Value>, String), String> {
        let list = self.object(&text(owner, "buildConfigurationList"))?;
        let mut all = Vec::new();
        for configuration in self.objects(list, "buildConfigurations")? {
            let mut settings = Map::new();
            if let Some(Plist::Dict(own)) = configuration.get("buildSettings") {
                for (name, value) in own.entries() {
                    settings.insert(name.clone(), json!(plist_to_setting_string(value)));
                }
            }
            let mut item = json!({
                "guid": self.guid(&configuration.id),
                "name": text(configuration, "name"),
                "buildSettings": settings,
            });
            let base = configuration
                .string("baseConfigurationReference")
                .or_else(|| {
                    let folder = configuration.string("baseConfigurationReferenceAnchor")?;
                    let file = configuration.string("baseConfigurationReferenceRelativePath")?;
                    Some(format!("{folder}/{file}"))
                });
            if let Some(base) = base {
                // Such a folder is one thing, and Xcode doesn't open the project.
                if let Some((folder, file)) = base.split_once('/') {
                    let whole = self.object(folder)?.strings("explicitFolders");
                    if whole
                        .iter()
                        .flatten()
                        .any(|it| Path::new(file).starts_with(it))
                    {
                        return Err(format!(
                            "the settings file {file} is in a folder that is copied as a whole"
                        ));
                    }
                }
                item["baseConfigurationFileReference"] = json!(self.guid(&base));
            }
            all.push(item);
        }
        let default = self.project().default_in(list).unwrap_or_default();
        Ok((all, default))
    }

    /// A group with everything in it.
    fn group(&self, group: &PbxObject) -> Result<Value, String> {
        let kind = match group.isa.as_str() {
            "PBXVariantGroup" => "variantGroup",
            "XCVersionGroup" => "versionGroup",
            _ => "group",
        };
        let path = text(group, "path");
        let name = group.string("name").unwrap_or_else(|| path.clone());
        let mut value = json!({
            "guid": self.guid(&group.id),
            "type": kind,
            "name": name,
            "path": path,
            "sourceTree": source_tree(group),
        });
        if kind == "versionGroup" {
            value["fileType"] = json!(filetype::type_of(Path::new(&path)));
            self.note_name(group, &value);
        }
        self.correct_case(group, &mut value);
        let children = if group.isa == "PBXFileSystemSynchronizedRootGroup" {
            self.synchronized_children(group)?
        } else {
            let mut children = Vec::new();
            let mut seen = BTreeSet::new();
            let mut all = self.objects(group, "children")?;
            // Xcode accepts it when a group names something two times, and Swift Build does not.
            all.retain(|it| seen.insert(&it.id));
            for child in all {
                match child.isa.as_str() {
                    // The products are named by the target that makes them.
                    "PBXReferenceProxy" => {}
                    "PBXFileReference" if self.maker(child).is_some() => {}
                    "PBXFileReference" => children.push(self.file(child, kind)),
                    _ => children.push(self.group(child)?),
                }
            }
            children
        };
        if !children.is_empty() {
            value["children"] = json!(children);
        }
        Ok(value)
    }

    fn file(&self, file: &PbxObject, parent: &str) -> Value {
        let path = text(file, "path");
        let mut value = json!({
            "guid": self.guid(&file.id),
            "type": "file",
            "path": path,
            "sourceTree": source_tree(file),
            "fileType": self.type_of(file, &path),
        });
        if parent == "variantGroup" {
            value["regionVariantName"] = json!(text(file, "name"));
        }
        // Without a name, Swift Build finds out the encoding, or stops with an error.
        if let Some(name) = file.string("fileEncoding").as_deref().and_then(encoding) {
            value["fileTextEncoding"] = json!(name);
        }
        // The tool gets the model with all its versions.
        if parent != "versionGroup" {
            self.note_name(file, &value);
        }
        self.correct_case(file, &mut value);
        if let Some(path) = self.paths.get(&file.id) {
            self.note_compiled(&on_disk(path));
        }
        value
    }

    /// Remember what a Mac compiled in the place of a file.
    fn note_compiled(&self, source: &Path) {
        let compiled = crate::package::compiled_counterpart(source);
        self.compiled.borrow_mut().extend(compiled);
    }

    /// The type of a file: the one that the project gives it, or the one of its name and contents.
    fn type_of(&self, file: &PbxObject, path: &str) -> String {
        // Xcode goes on to the next one when it does not know a type. CocoaPods writes the first of
        // these, and the tools of Expo the second.
        let recorded = ["explicitFileType", "lastKnownFileType"]
            .into_iter()
            .filter_map(|key| file.string(key))
            .find(|it| !["sourcecode.module", "undefined"].contains(&it.as_str()));
        if let Some(recorded) = recorded {
            return recorded;
        }
        let there = self.paths.get(&file.id).map(|it| on_disk(it));
        let there = there.as_deref();
        if let Some(name) = filetype::in_file(Path::new(path), there) {
            return name.to_string();
        }
        let name = if there.is_some_and(is_swift_package) {
            "wrapper"
        } else if there.is_some_and(|it| it.is_dir()) {
            "folder"
        } else {
            there.map_or("file", filetype::without_a_name)
        };
        name.to_string()
    }

    /// The files of a folder that the project names as a whole.
    fn synchronized_children(&self, group: &PbxObject) -> Result<Vec<Value>, String> {
        let mut children = Vec::new();
        let mut localised: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        let folder = self.paths.get(&group.id).map(|it| on_disk(it));
        for file in self.synchronized_files(group)? {
            let mut value = json!({
                "guid": self.guid(&format!("{}/{}", group.id, file.path)),
                "type": "file",
                "path": file.path,
                "sourceTree": "<group>",
                "fileType": file.file_type,
            });
            if let Some(folder) = &folder {
                let real = folder.join(&file.on_disk);
                self.note_compiled(&real);
                // Only a Mac finds it by both names.
                if !folder.join(&file.path).exists() {
                    value["path"] = json!(file.on_disk);
                    let name = file.path.rsplit('/').next().unwrap_or_default();
                    self.add_name(&value, &file.file_type, real, name.to_string());
                }
            }
            match file.language {
                Some(language) => {
                    value["regionVariantName"] = json!(language);
                    localised.entry(file.member).or_default().push(value);
                }
                None => children.push(value),
            }
        }
        for (member, variants) in localised {
            children.push(json!({
                "guid": self.guid(&format!("{}/{member}", group.id)),
                "type": "variantGroup",
                "name": member.trim_start_matches(LOCALIZED).rsplit('/').next(),
                "path": "",
                "sourceTree": "<group>",
                "children": variants,
            }));
        }
        Ok(children)
    }

    fn synchronized_files(&self, group: &PbxObject) -> Result<Vec<FolderFile>, String> {
        let whole = group.strings("explicitFolders").unwrap_or_default();
        let mut whole: Vec<String> = whole.iter().map(|it| decomposed(it)).collect();
        let mut found = Vec::new();
        let folder = self.paths.get(&group.id).map(|it| on_disk(it));
        if let Some(folder) = &folder {
            list_folder(folder, "", &whole, &mut found);
            // The targets that need a package name it.
            found.retain(|it| !is_swift_package(&folder.join(it)));
            // A link to a folder is copied as it is.
            whole.extend(found.iter().filter_map(|it| {
                let path = folder.join(it);
                (path.is_symlink() && path.is_dir() && !filetype::is_package(&path))
                    .then(|| decomposed(it))
            }));
        }
        let files = found
            .into_iter()
            .map(|path| FolderFile::new(path, folder.as_deref(), &whole, group));
        let mut files: Vec<FolderFile> = files.collect();
        join_translations(&mut files);
        let mut names = BTreeSet::new();
        // Only a disk of Linux can have both.
        if let Some(file) = files.iter().find(|it| !names.insert(&it.path)) {
            let folder = folder.unwrap_or_default();
            return Err(format!(
                "{} is there twice, with two forms of an accent in its name, and an app can only have one",
                folder.join(&file.path).display()
            ));
        }
        Ok(files)
    }

    /// The target that makes a file, in this project or in another one.
    fn maker(&self, file: &PbxObject) -> Option<String> {
        if file.isa != "PBXReferenceProxy" {
            return Some(self.guid(&self.project().target_making(file)?.id));
        }
        let proxy = self.object(&file.string("remoteRef")?).ok()?;
        self.other_target(proxy).map(|(guid, _)| guid)
    }

    /// The target that a proxy points to, or that makes what it points to, and its name. When the
    /// other project has nothing with this identifier any more, Xcode takes the target with the name.
    fn other_target(&self, proxy: &PbxObject) -> Option<(String, String)> {
        let other = self.other_project(proxy)?;
        let project = &self.members[other].project;
        let targets = || {
            let listed = project.project().map(|it| it.ids("targets"));
            let listed = listed.unwrap_or_default().into_iter();
            listed.filter_map(|it| project.object(it))
        };
        let id = proxy.string("remoteGlobalIDString")?;
        let has_id =
            |it: &&PbxObject| it.id == id || it.string("productReference") == Some(id.clone());
        let name = proxy.string("remoteInfo");
        let has_name = |it: &&PbxObject| name.is_some() && it.string("name") == name;
        let target = targets().find(has_id);
        let target = target.or_else(|| targets().find(has_name))?;
        Some((guid(other, &target.id), text(target, "name")))
    }

    /// The path of the project that a proxy points into.
    fn container(&self, proxy: &PbxObject) -> Option<&Path> {
        let portal = proxy.string("containerPortal")?;
        if portal == self.project().root_object_id {
            return Some(&self.members[self.index].path);
        }
        Some(self.paths.get(&portal)?)
    }

    /// The project of the workspace that a proxy points into.
    fn other_project(&self, proxy: &PbxObject) -> Option<usize> {
        let path = std::fs::canonicalize(on_disk(self.container(proxy)?)).ok()?;
        self.members
            .iter()
            .position(|it| std::fs::canonicalize(&it.path).is_ok_and(|it| it == path))
    }

    fn target(&self, target: &PbxObject) -> Result<Value, String> {
        let name = text(target, "name");
        let kind = match target.isa.as_str() {
            "PBXNativeTarget" => "standard",
            "PBXAggregateTarget" => "aggregate",
            "PBXLegacyTarget" => "external",
            other => {
                return Err(format!(
                    "{name}: targets of the kind {other} are not supported"
                ));
            }
        };
        let (mut configurations, default) = self.configurations(target)?;
        let folder_files = self.folder_files(target)?;
        for configuration in &mut configurations {
            if kind == "standard" {
                self.correct_settings(&name, configuration);
            }
            for (name, folder) in &folder_files.search_paths {
                let setting = &mut configuration["buildSettings"][name];
                let before = setting.as_str().unwrap_or("$(inherited)");
                if !format!(" {before} ").contains(&format!(" {folder} ")) {
                    *setting = json!(format!("{before} {folder}").trim_start());
                }
            }
        }
        let mut value = json!({
            "guid": self.guid(&target.id),
            "name": name,
            "type": kind,
            "buildConfigurations": &configurations,
            "dependencies": self.dependencies(target)?,
        });
        if kind == "external" {
            value["toolPath"] = json!(text(target, "buildToolPath"));
            value["arguments"] = json!(text(target, "buildArgumentsString"));
            value["workingDirectory"] = json!(text(target, "buildWorkingDirectory"));
            let passes = text(target, "passBuildSettingsInEnvironment") == "1";
            value["passBuildSettingsInEnvironment"] = flag(passes);
            return Ok(value);
        }
        // Also when it is empty.
        if let Some(prefix) = self.class_prefix() {
            value["classPrefix"] = json!(prefix);
        }
        let folder_types = folder_files.source_types;
        value["buildPhases"] = json!(self.phases(target, folder_files.phases)?);
        value["buildRules"] = json!(self.rules(target)?);
        if kind == "standard" {
            let kind = text(target, "productType");
            if ["unit-test", "ui-testing"]
                .map(|it| format!("com.apple.product-type.bundle.{it}"))
                .contains(&kind)
            {
                let baselines = format!("xcshareddata/xcbaselines/{}.xcbaseline", target.id);
                let project = &self.members[self.index].path;
                value["performanceTestsBaselinesPath"] = json!(project.join(baselines));
            }
            value["productTypeIdentifier"] = json!(kind);
            if let Some(language) = main_language(&self.source_types(target, folder_types)?) {
                let language = format!("Xcode.SourceCodeLanguage.{language}");
                value["predominantSourceCodeLanguage"] = json!(language);
            }
            // Not the name in the project file: Swift Build chooses `-lName` or a path by it.
            let scope = Scope {
                project_dir: self.directory.clone(),
                ..Scope::default()
            };
            let resolve = |configuration: &str| {
                let project = self.project();
                project.resolve_settings_in(&name, configuration, &scope)
            };
            // A lost file is an error only for a build of the configuration that needs it.
            let others = configurations.iter().filter_map(|it| it["name"].as_str());
            let settings = resolve(&default)
                .or_else(|error| others.map(resolve).find_map(Result::ok).ok_or(error))
                .map_err(|error| format!("{name}: {error}"))?;
            value["productReference"] = json!({
                "guid": self.guid(&format!("{}/product", target.id)),
                "type": "product",
                "name": settings.text("FULL_PRODUCT_NAME"),
            });
        }
        Ok(value)
    }

    /// Correct the settings of a target that name a file or folder which the disk has in
    /// another case. Settings that cannot be read stay as they are: Swift Build reports a
    /// lost file when it builds that configuration. The path can depend on the platform and on
    /// the command line, so this looks for the one of this build.
    fn correct_settings(&self, target: &str, configuration: &mut Value) {
        let scope = Scope {
            project_dir: self.directory.clone(),
            ..self.scope.clone()
        };
        let name = configuration["name"].as_str().unwrap_or_default();
        let Ok(settings) = self.project().written_settings(target, name, &scope) else {
            return;
        };
        let correct = |configuration: &mut Value, name: &str, value: String| {
            let settings = configuration["buildSettings"].as_object_mut();
            let Some(settings) = settings else { return };
            // One with a condition is stronger, and this is already the one of this build.
            if self.scope.sdk.is_some() {
                settings.retain(|key, _| key.split_once('[').is_none_or(|it| it.0 != name));
            }
            settings.insert(name.to_string(), json!(value));
        };
        for (name, path) in files_in_other_case(&settings, &self.directory) {
            correct(configuration, &name, path);
        }
        let mut is_moved = false;
        let folders = settings.list(PREVIEW_FOLDERS).into_iter().map(|folder| {
            let written = self.directory.join(&folder);
            let found = on_disk(&written);
            if found == written {
                return escaped(&folder);
            }
            is_moved = true;
            escaped(&found.to_string_lossy())
        });
        let folders = folders.collect::<Vec<_>>().join(" ");
        if is_moved {
            correct(configuration, PREVIEW_FOLDERS, folders);
        }
    }

    /// Warn about a file that gets another name in the app than from Xcode. A copy in the
    /// app has the name of the project, and Swift Build gives it the one of the disk.
    fn check_names(&self, reference: &PbxObject) {
        let children = self.objects(reference, "children").unwrap_or_default();
        for file in children.into_iter().chain([reference]) {
            let Some(found) = self.moved(file) else {
                continue;
            };
            let written = &self.paths[&file.id];
            if accents::differ(written, &found) {
                continue;
            }
            if let Some(name) = other_name(written, &found) {
                self.warn(format!(
                    "{}: the project calls this file {name}, and the app gets it with the name on the disk",
                    found.display()
                ));
            }
        }
    }

    fn dependencies(&self, target: &PbxObject) -> Result<Vec<Value>, String> {
        let mut all = Vec::new();
        for dependency in self.objects(target, "dependencies")? {
            let proxy = dependency.string("targetProxy");
            let (guid, name) = match (dependency.string("target"), proxy) {
                (Some(own), _) => (self.guid(&own), text(self.object(&own)?, "name")),
                (None, Some(proxy)) => {
                    let proxy = self.object(&proxy)?;
                    let container = self.container(proxy).and_then(Path::file_name);
                    let from = |name: String| match container {
                        Some(container) => format!("{name} (from {})", container.to_string_lossy()),
                        None => name,
                    };
                    let Some((guid, name)) = self.other_target(proxy) else {
                        let name = dependency.string("name");
                        let name = name.unwrap_or_else(|| text(proxy, "remoteInfo"));
                        all.push(json!({ "name": from(name) }));
                        continue;
                    };
                    (guid, from(name))
                }
                (None, None) => {
                    let id = text(dependency, "productRef");
                    let name = text(self.object(&id)?, "productName");
                    if let Some(name) = name.strip_prefix(packages::PLUG_IN) {
                        self.warn(format!(
                            "the plug-in '{name}' of a Swift package does not run, and what it makes is missing (in target '{}')",
                            text(target, "name")
                        ));
                        continue;
                    }
                    (self.package_product(&id)?, name)
                }
            };
            if self.leaves_out(&guid, target) {
                continue;
            }
            let mut value = json!({ "guid": guid, "name": name });
            add_platforms(&mut value, dependency);
            all.push(value);
        }
        for id in self.unlinked_products(target)? {
            let name = text(self.object(id)?, "productName");
            all.push(json!({ "guid": self.package_product(id)?, "name": name }));
        }
        for file in self.linked_files(target)? {
            if let Some(id) = file.string("productRef") {
                let name = text(self.object(&id)?, "productName");
                let mut value = json!({ "guid": self.package_product(&id)?, "name": name });
                add_platforms(&mut value, file);
                all.push(value);
            }
        }
        Ok(all)
    }

    /// The files of the phase that links a target. Xcode takes the first one when there are more.
    fn linked_files(&self, target: &PbxObject) -> Result<Vec<&PbxObject>, String> {
        let phases = self.objects(target, "buildPhases")?;
        let mut phases = phases.iter();
        match phases.find(|it| it.isa == "PBXFrameworksBuildPhase") {
            Some(phase) => self.objects(phase, "files"),
            None => Ok(Vec::new()),
        }
    }

    /// The products of packages that a target names, and that its phase for linking does not have.
    /// Xcode puts each before all files of that phase.
    fn unlinked_products<'t>(&self, target: &'t PbxObject) -> Result<Vec<&'t str>, String> {
        let phases = self.objects(target, "buildPhases")?;
        if !phases.iter().any(|it| it.isa == "PBXFrameworksBuildPhase") {
            return Ok(Vec::new());
        }
        let linked = self.linked_files(target)?;
        let linked: Vec<_> = linked.iter().map(|it| it.string("productRef")).collect();
        let listed = target.ids("packageProductDependencies").into_iter().rev();
        Ok(listed
            .filter(|id| !linked.contains(&Some(id.to_string())))
            .collect())
    }

    fn rules(&self, target: &PbxObject) -> Result<Vec<Value>, String> {
        let mut all = Vec::new();
        for rule in self.objects(target, "buildRules")? {
            let mut value = json!({
                "guid": self.guid(&rule.id),
                "name": text(rule, "name"),
                "compilerSpecificationIdentifier": text(rule, "compilerSpec"),
                "fileTypeIdentifier": text(rule, "fileType"),
                "inputFilePaths": rule.strings("inputFiles").unwrap_or_default(),
                "inputFileListPaths": rule.strings("inputFileLists").unwrap_or_default(),
                "outputFilePaths": rule.strings("outputFiles").unwrap_or_default(),
                "outputFileListPaths": rule.strings("outputFileLists").unwrap_or_default(),
                "runOncePerArchitecture": flag(text(rule, "runOncePerArchitecture") != "0"),
            });
            if let Some(patterns) = rule.string("filePatterns") {
                value["filePatterns"] = json!(patterns);
            }
            if let Some(mut script) = script(rule, "script") {
                let is_list = matches!(rule.get("script"), Some(Plist::Array(_)));
                if is_list && !script.ends_with('\n') {
                    // Xcode ends the last line only here, and not in a phase.
                    script.push('\n');
                }
                value["scriptContents"] = json!(script);
            }
            // One text for each file that the rule makes.
            if let Some(flags) = rule.strings("outputFilesCompilerFlags") {
                let flags = flags.iter().map(|it| split_words(it));
                value["outputFilesCompilerFlags"] = json!(flags.collect::<Vec<_>>());
            }
            add_dependency_file(&mut value, rule);
            all.push(value);
        }
        Ok(all)
    }

    fn phases(
        &self,
        target: &PbxObject,
        mut folder_files: BTreeMap<&'static str, Vec<Value>>,
    ) -> Result<Vec<Value>, String> {
        let mut all = Vec::new();
        let mut unlinked = self.unlinked_products(target)?;
        for phase in self.objects(target, "buildPhases")? {
            let kind = match phase.isa.as_str() {
                "PBXSourcesBuildPhase" => "sources",
                "PBXResourcesBuildPhase" => "resources",
                "PBXFrameworksBuildPhase" => "frameworks",
                "PBXHeadersBuildPhase" => "headers",
                "PBXCopyFilesBuildPhase" => "copy-files",
                "PBXShellScriptBuildPhase" => "shell-script",
                other => {
                    return Err(format!(
                        "build phases of the kind {other} are not supported"
                    ));
                }
            };
            let mut files = Vec::new();
            if kind == "frameworks" {
                for id in unlinked.drain(..) {
                    files.push(json!({
                        "guid": self.guid(&format!("{}:{id}", phase.id)),
                        "targetReference": self.package_product(id)?,
                    }));
                }
            }
            for file in self.objects(phase, "files")? {
                files.extend(self.build_file(file, kind, target)?);
            }
            let of_folders = folder_files.remove(kind).unwrap_or_default();
            // One of the places where Xcode has them. It is not always the same one.
            let at = if kind == "sources" { 0 } else { files.len() };
            files.splice(at..at, of_folders);
            let mut value = json!({
                "guid": self.guid(&phase.id),
                "type": format!("com.apple.buildphase.{kind}"),
                "buildFiles": files,
            });
            if text(phase, "runOnlyForDeploymentPostprocessing") == "1" {
                value["runOnlyForDeploymentPostprocessing"] = flag(true);
            }
            match kind {
                "copy-files" => {
                    value["destinationSubfolder"] = json!(destination(phase)?);
                    value["destinationSubpath"] = json!(text(phase, "dstPath"));
                }
                "shell-script" => add_script(&mut value, phase),
                _ => {}
            }
            all.push(value);
        }
        // An app has no phase for headers, and needs none.
        folder_files.remove("headers");
        if let Some(kind) = folder_files.keys().next() {
            return Err(format!(
                "{}: there is no phase for {kind}",
                text(target, "name")
            ));
        }
        Ok(all)
    }

    /// The type of each file that the target compiles.
    fn source_types(
        &self,
        target: &PbxObject,
        mut types: Vec<String>,
    ) -> Result<Vec<String>, String> {
        for phase in self.objects(target, "buildPhases")? {
            if phase.isa != "PBXSourcesBuildPhase" {
                continue;
            }
            for file in self.objects(phase, "files")? {
                let reference = file.string("fileRef").and_then(|id| self.object(&id).ok());
                if let Some(reference) = reference {
                    types.push(self.type_of(reference, &text(reference, "path")));
                }
            }
        }
        Ok(types)
    }

    /// A file of a phase, or nothing when the project has lost what it names.
    fn build_file(
        &self,
        file: &PbxObject,
        phase: &str,
        target: &PbxObject,
    ) -> Result<Option<Value>, String> {
        if let Some(product) = file.string("productRef") {
            let mut value = json!({
                "guid": self.guid(&file.id),
                "targetReference": self.package_product(&product)?,
            });
            add_attributes(&mut value, &settings_of(file, "ATTRIBUTES"))?;
            add_platforms(&mut value, file);
            return Ok(Some(value));
        }
        let reference = file.string("fileRef").and_then(|id| self.object(&id).ok());
        let Some(reference) = reference else {
            return Ok(None);
        };
        let mut value = json!({ "guid": self.guid(&file.id) });
        match self.maker(reference) {
            Some(other) if self.leaves_out(&other, target) => return Ok(None),
            Some(other) => value["targetReference"] = json!(other),
            // Only the build of this target stops at it.
            None if reference.isa == "PBXReferenceProxy" => {
                value["name"] = json!(text(reference, "path"));
                value["fileType"] = json!(text(reference, "fileType"));
            }
            None => value["fileReference"] = json!(self.guid(&reference.id)),
        }
        if ["resources", "copy-files"].contains(&phase) {
            self.check_names(reference);
        }
        let options = settings_of(file, "COMPILER_FLAGS").join(" ");
        if !options.is_empty() {
            value["additionalCompilerOptions"] = json!(options);
        }
        let mut attributes = settings_of(file, "ATTRIBUTES");
        let name = reference
            .string("path")
            .or_else(|| reference.string("name"));
        if is_intent_definition(&name.unwrap_or_default()) {
            let visibility = take_visibility(&mut attributes).unwrap_or("public");
            // There is no code for a definition that is only a resource.
            if phase == "sources" {
                value["intentsCodegenVisibility"] = json!(visibility);
            }
        }
        add_attributes(&mut value, &attributes)?;
        let tags = settings_of(file, "ASSET_TAGS");
        if !tags.is_empty() {
            value["assetTags"] = json!(tags);
        }
        add_platforms(&mut value, file);
        Ok(Some(value))
    }

    /// The target that makes a product of a Swift package.
    fn package_product(&self, id: &str) -> Result<String, String> {
        let product = self.object(id)?;
        if self.packages.is_unknown {
            return Ok(format!("PACKAGE-PRODUCT:{}", text(product, "productName")));
        }
        let package = product.string("package");
        let package = package.and_then(|it| self.object(&it).ok());
        let package = package.and_then(|it| packages::identity_of(it, &self.directory));
        self.packages
            .product(&text(product, "productName"), package.as_deref())
    }

    /// The files that a target has from folders, by the phase that they belong in.
    fn folder_files(&self, target: &PbxObject) -> Result<FolderFiles, String> {
        let own = target.ids("fileSystemSynchronizedGroups");
        let mut all = FolderFiles::default();
        let directory = &self.directory;
        for group in self
            .project()
            .objects_of_type("PBXFileSystemSynchronizedRootGroup")
        {
            let mut set = None;
            for exceptions in self.objects(group, "exceptions")? {
                if exceptions.isa != "PBXFileSystemSynchronizedBuildFileExceptionSet" {
                    return Err(format!(
                        "a set of the kind {} is not supported",
                        exceptions.isa
                    ));
                }
                if exceptions.string("target").as_ref() == Some(&target.id) {
                    set = Some(exceptions);
                }
            }
            let is_own = own.contains(&group.id.as_str());
            if !is_own && set.is_none() {
                continue;
            }
            let exceptions = set
                .and_then(|set| set.strings("membershipExceptions"))
                .unwrap_or_default();
            let folder = self.paths.get(&group.id).map(|it| on_disk(it));
            let folder = folder.unwrap_or_default();
            let mut files = self.synchronized_files(group)?;
            if !is_own {
                for name in &exceptions {
                    if !files.iter().any(|it| it.is_named(name)) {
                        self.warn(format!(
                            "{}: the project gives '{name}' of this folder to a target, and there is no such file (in target '{}')",
                            folder.display(),
                            text(target, "name")
                        ));
                    }
                }
            }
            files.retain(|file| is_own != exceptions.iter().any(|it| file.is_named(it)));
            // Beside its source, the tools take what a Mac compiled in the place of that.
            let paths = files.iter().map(|it| folder.join(&it.on_disk));
            let compiled = paths.filter_map(|it| crate::package::compiled_counterpart(&it));
            let compiled: Vec<PathBuf> = compiled.collect();
            files.retain(|it| !compiled.contains(&folder.join(&it.on_disk)));
            // A localised file is in the target once, with all its languages.
            let mut seen = Vec::new();
            for file in files {
                let of_file = |table: &str| match set?.get(table)? {
                    Plist::Dict(table) => {
                        let mut entries = table.entries().iter();
                        let entry = entries.find(|(name, _)| file.is_named(name));
                        entry.map(|(_, value)| strings_of(value))
                    }
                    _ => None,
                };
                let mut attributes = of_file("attributesByRelativePath").unwrap_or_default();
                let is_intent_definition = is_intent_definition(&file.path);
                let visibility = is_intent_definition
                    .then(|| take_visibility(&mut attributes).unwrap_or("public"))
                    // Xcode makes no classes from one with languages, whatever its attribute.
                    .filter(|_| file.language.is_none());
                let phase = match filetype::rule(&file.file_type) {
                    _ if is_intent_definition && visibility.is_none() => "resources",
                    Rule::Compile | Rule::Missing(_) | Rule::Unknown => "sources",
                    Rule::Process | Rule::Copy => "resources",
                    Rule::Link => "frameworks",
                    Rule::Nothing => "headers",
                };
                if seen.contains(&file.member) {
                    continue;
                }
                let lists = |table: &str| {
                    set.and_then(|set| set.strings(table))
                        .is_some_and(|files| files.iter().any(|it| file.is_named(it)))
                };
                let id = format!("{}/{}", group.id, file.member);
                let mut value = json!({
                    "guid": self.guid(&format!("{id} in {}", target.id)),
                    "fileReference": self.guid(&id),
                });
                if let Some(options) = of_file("additionalCompilerFlagsByRelativePath") {
                    value["additionalCompilerOptions"] = json!(options.join(" "));
                }
                if let Some(platforms) = of_file("platformFiltersByRelativePath") {
                    value["platformFilters"] = platform_filters(&platforms);
                }
                if let Some(tags) = of_file("assetTagsByRelativePath") {
                    value["assetTags"] = json!(tags);
                }
                if let Some(visibility) = visibility {
                    value["intentsCodegenVisibility"] = json!(visibility);
                }
                add_attributes(&mut value, &attributes)?;
                if lists("publicHeaders") {
                    value["headerVisibility"] = json!("public");
                } else if lists("privateHeaders") {
                    value["headerVisibility"] = json!("private");
                }
                let setting = match file.file_type.as_str() {
                    "wrapper.framework" => Some("FRAMEWORK_SEARCH_PATHS"),
                    "archive.ar" | "compiled.mach-o.dylib" => Some("LIBRARY_SEARCH_PATHS"),
                    _ => None,
                };
                if let (Some(setting), Some(folder)) = (setting, self.paths.get(&group.id)) {
                    let file = on_disk(folder).join(&file.on_disk);
                    let folder = file.parent().unwrap_or(folder);
                    let folder = folder.strip_prefix(directory).unwrap_or(folder);
                    let path = Path::new("$(PROJECT_DIR)").join(folder);
                    let path = (setting, escaped(&path.to_string_lossy()));
                    if !all.search_paths.contains(&path) {
                        all.search_paths.push(path);
                    }
                }
                if phase == "sources" {
                    all.source_types.push(file.file_type);
                }
                seen.push(file.member);
                all.phases.entry(phase).or_default().push(value);
            }
        }
        Ok(all)
    }
}

/// What the synchronized folders give to a target.
#[derive(Default)]
struct FolderFiles {
    phases: BTreeMap<&'static str, Vec<Value>>,
    /// The types of the files in the phase that compiles.
    source_types: Vec<String>,
    /// A setting, and the folder that Xcode adds to it.
    search_paths: Vec<(&'static str, String)>,
}

/// What a type of file starts with, and its language. Of two languages with as many files, Xcode
/// takes the first one here. It has no name for the language of an assembler file, which counts too.
const LANGUAGES: &[(&str, Option<&str>)] = &[
    ("sourcecode.asm", None),
    ("sourcecode.c.c", Some("C")),
    ("sourcecode.cpp.cpp", Some("C-Plus-Plus")),
    ("sourcecode.javascript", Some("JavaScript")),
    ("sourcecode.metal", Some("Metal")),
    ("sourcecode.c.objc", Some("Objective-C")),
    ("sourcecode.cpp.objcpp", Some("Objective-C-Plus-Plus")),
    ("sourcecode.swift", Some("Swift")),
];

/// The language that most of the files have. Swift Build makes the code of an intent definition
/// in it.
fn main_language(types: &[String]) -> Option<&'static str> {
    let count = |start: &str| types.iter().filter(|it| it.starts_with(start)).count();
    let counts = LANGUAGES.iter().map(|&(start, name)| (count(start), name));
    // The last one of the largest wins.
    let (most, language) = counts.rev().max_by_key(|(count, _)| *count)?;
    language.filter(|_| most > 0)
}

/// The folders with files for the previews. Swift Build stops when one is not there.
const PREVIEW_FOLDERS: &str = "DEVELOPMENT_ASSET_PATHS";

/// How a project names all languages of a file together.
const LOCALIZED: &str = "/Localized: ";

/// The other way to write the same. Xcode reads both.
const LOCALIZED_TOO: &str = "/Localized/";

/// A file of a synchronized folder.
struct FolderFile {
    /// Relative to the folder, and with accents of their own. The project names it so too.
    path: String,
    /// The same path in the form that the disk has.
    on_disk: String,
    file_type: String,
    language: Option<String>,
    /// What a target has: the path, or the name for all languages of the file.
    member: String,
}

impl FolderFile {
    fn new(on_disk: String, folder: Option<&Path>, whole: &[String], group: &PbxObject) -> Self {
        let path = decomposed(&on_disk);
        let explicit = match group.get("explicitFileTypes") {
            Some(Plist::Dict(table)) => table.get(&path).and_then(Plist::as_str_value),
            _ => None,
        };
        let file_type = match explicit {
            Some(name) => name,
            None if whole.contains(&path) => "folder",
            None => {
                let there = folder.map(|it| it.join(&on_disk));
                let there = there.as_deref();
                let known = filetype::in_file(Path::new(&path), there);
                known.unwrap_or_else(|| there.map_or("file", filetype::without_a_name))
            }
        };
        let language = path
            .split('/')
            .find_map(|part| part.strip_suffix(".lproj"))
            .map(str::to_string);
        let member = if language.is_some() {
            let parts = path.split('/').filter(|part| !part.ends_with(".lproj"));
            format!("{LOCALIZED}{}", parts.collect::<Vec<_>>().join("/"))
        } else {
            path.clone()
        };
        Self {
            member,
            file_type: file_type.to_string(),
            language,
            path,
            on_disk,
        }
    }

    /// Whether a project means this file with a name in the exceptions of a folder. One language of
    /// a file has no name there.
    fn is_named(&self, name: &str) -> bool {
        let of_all = name.strip_prefix(LOCALIZED_TOO);
        name == self.member || of_all.is_some() && of_all == self.member.strip_prefix(LOCALIZED)
    }
}

/// Whether a tool of Xcode writes the result under the name of this file.
fn is_named_by_a_tool(file_type: &str) -> bool {
    let types = ["file.storyboard", "file.xib", "text.json.xcstrings"];
    types.contains(&file_type) || file_type.starts_with("wrapper.xcdatamodel")
}

/// Whether something in the app has the name of this file. The results of a catalogue have names of
/// their own.
fn has_name_in_app(file_type: &str) -> bool {
    let catalogues = ["folder.assetcatalog", "folder.iconcomposer.icon"];
    is_named_by_a_tool(file_type)
        || !catalogues.contains(&file_type)
            && matches!(filetype::rule(file_type), Rule::Process | Rule::Copy)
}

/// Make the texts of a document in `Base.lproj` a part of it, as in Xcode: the tool that compiles the
/// document needs them.
fn join_translations(files: &mut [FolderFile]) {
    let is_base = |it: &FolderFile| it.language.as_deref() == Some("Base");
    let documents = files.iter().filter(|it| is_base(it));
    let documents: BTreeSet<String> = documents.map(|it| it.member.clone()).collect();
    // Xcode loses one of two files with the language `Base`, so this one stays apart.
    for file in files.iter_mut().filter(|it| !is_base(it)) {
        let name = file.member.strip_suffix(".strings");
        let Some(name) = name.or_else(|| file.member.strip_suffix(".xcstrings")) else {
            continue;
        };
        let kinds = ["intentdefinition", "storyboard", "xib"];
        let mut names = kinds.iter().map(|kind| format!("{name}.{kind}"));
        if let Some(document) = names.find(|it| documents.contains(it)) {
            file.member = document;
        }
    }
}

fn guid(project: usize, id: &str) -> String {
    format!("{project}:{id}")
}

fn text(object: &PbxObject, key: &str) -> String {
    object.string(key).unwrap_or_default()
}

/// Xcode writes the two values of a flag as text.
fn flag(is_set: bool) -> Value {
    json!(if is_set { "true" } else { "false" })
}

fn source_tree(object: &PbxObject) -> String {
    let tree = object.string("sourceTree");
    tree.unwrap_or_else(|| "<group>".to_string())
}

/// The folder that a copy-files phase fills.
fn destination(phase: &PbxObject) -> Result<&'static str, String> {
    Ok(match subfolder(phase).unwrap_or_default().as_str() {
        "0" => "",
        "1" => "$(WRAPPER_NAME)",
        "6" => "$(EXECUTABLE_FOLDER_PATH)",
        "7" => "$(UNLOCALIZED_RESOURCES_FOLDER_PATH)",
        "10" => "$(FRAMEWORKS_FOLDER_PATH)",
        "11" => "$(SHARED_FRAMEWORKS_FOLDER_PATH)",
        "12" => "$(SHARED_SUPPORT_FOLDER_PATH)",
        "13" => "$(PLUGINS_FOLDER_PATH)",
        "15" => "$(JAVA_FOLDER_PATH)",
        "16" => "<builtProductsDir>",
        other => {
            return Err(format!("a copy to the folder {other} is not supported"));
        }
    })
}

fn add_script(value: &mut Value, phase: &PbxObject) {
    let list = |key: &str| json!(phase.strings(key).unwrap_or_default());
    let or = |key: &str, other: &str| {
        let text = phase.string(key).filter(|text| !text.is_empty());
        json!(text.unwrap_or_else(|| other.to_string()))
    };
    value["name"] = or("name", "Run Script");
    value["shellPath"] = or("shellPath", "/bin/sh");
    value["scriptContents"] = json!(script(phase, "shellScript").unwrap_or_default());
    value["originalObjectID"] = json!(phase.id);
    value["inputFilePaths"] = list("inputPaths");
    value["inputFileListPaths"] = list("inputFileListPaths");
    value["outputFilePaths"] = list("outputPaths");
    value["outputFileListPaths"] = list("outputFileListPaths");
    value["emitEnvironment"] = flag(text(phase, "showEnvVarsInLog") != "0");
    value["alwaysOutOfDate"] = flag(text(phase, "alwaysOutOfDate") == "1");
    value["alwaysRunForInstallHdrs"] = flag(text(phase, "alwaysRunForInstallHdrs") == "1");
    value["sandboxingOverride"] = json!("basedOnBuildSetting");
    add_dependency_file(value, phase);
}

/// A script. The newest version of the format has its lines as a list.
fn script(object: &PbxObject, key: &str) -> Option<String> {
    object.strings(key).map(|it| it.join("\n"))
}

/// The file in which a script writes what it has read.
fn add_dependency_file(value: &mut Value, object: &PbxObject) {
    if let Some(file) = object.string("dependencyFile") {
        value["dependencyFileFormat"] = json!("makefile");
        value["dependencyFilePaths"] = json!([file]);
    }
}

/// The name of a text encoding. A project has the number of `NSStringEncoding`.
fn encoding(number: &str) -> Option<&'static str> {
    Some(match number {
        "1" => "us-ascii",
        "2" => "x-nextstep",
        "3" => "euc-jp",
        "4" => "utf-8",
        "5" => "iso-8859-1",
        "8" => "cp932",
        "9" => "iso-8859-2",
        "10" => "utf-16",
        "11" => "windows-1251",
        "12" => "windows-1252",
        "13" => "windows-1253",
        "14" => "windows-1254",
        "15" => "windows-1250",
        "21" => "iso-2022-jp",
        "30" => "macintosh",
        "2415919360" => "utf-16be",
        "2483028224" => "utf-16le",
        "2348810496" => "utf-32",
        "2550137088" => "utf-32be",
        "2617245952" => "utf-32le",
        _ => return None,
    })
}

/// A path in a list of paths, which has spaces between them.
fn escaped(path: &str) -> String {
    let mut text = String::new();
    for character in path.chars() {
        if character.is_whitespace() || matches!(character, '\'' | '"' | '\\') {
            text.push('\\');
        }
        text.push(character);
    }
    text
}

fn is_intent_definition(name: &str) -> bool {
    filetype::type_of(Path::new(name)) == "file.intentdefinition"
}

/// For whom the code of an intent definition is, when the attributes of the file say it.
fn take_visibility(attributes: &mut Vec<String>) -> Option<&'static str> {
    const VISIBILITIES: &[(&str, &str)] = &[
        ("no_codegen", "no_codegen"),
        ("private_codegen", "private"),
        ("project_codegen", "project"),
        ("codegen", "public"),
    ];
    let (_, visibility) = VISIBILITIES
        .iter()
        .find(|(name, _)| attributes.iter().any(|it| it == name))?;
    attributes.retain(|it| !VISIBILITIES.iter().any(|(name, _)| it == name));
    Some(visibility)
}

fn add_attributes(value: &mut Value, attributes: &[String]) -> Result<(), String> {
    for attribute in attributes {
        match attribute.as_str() {
            "CodeSignOnCopy" => value["codeSignOnCopy"] = flag(true),
            "RemoveHeadersOnCopy" => value["removeHeadersOnCopy"] = flag(true),
            "Weak" => value["shouldLinkWeakly"] = flag(true),
            "Public" => value["headerVisibility"] = json!("public"),
            "Private" => value["headerVisibility"] = json!("private"),
            // The code that `mig` makes of a `.defs` file.
            "Client" | "Server" => {
                let other = value.get("migCodegenFiles").is_some();
                let one = attribute.to_ascii_lowercase();
                value["migCodegenFiles"] = json!(if other { "both" } else { &one });
            }
            // What Xcode takes for granted.
            "Required" | "Project" => {}
            other => return Err(format!("the attribute {other} is not supported")),
        }
    }
    Ok(())
}

fn add_platforms(value: &mut Value, object: &PbxObject) {
    let mut platforms = object.strings("platformFilters").unwrap_or_default();
    platforms.extend(object.string("platformFilter"));
    if !platforms.is_empty() {
        value["platformFilters"] = platform_filters(&platforms);
    }
}

fn platform_filters(names: &[String]) -> Value {
    let filter = |name: &String| match name.as_str() {
        "maccatalyst" => json!({ "platform": "ios", "environment": "maccatalyst" }),
        name => json!({ "platform": name }),
    };
    names.iter().map(filter).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fixtures::fixture;

    /// What each object that the first list names is called in the second.
    type Names = BTreeMap<String, String>;

    /// The keys that name an object. Xcode has other names for them than paron.
    const NAMES: &[&str] = &[
        "guid",
        "fileReference",
        "targetReference",
        "baseConfigurationFileReference",
    ];

    /// What Xcode writes for its own use, and Swift Build builds without.
    const FOR_XCODE: &[&str] = &["provisioningSourceData"];

    /// The projects of a list, by path, with their targets in the place of the signatures.
    fn projects(list: &Value) -> BTreeMap<String, Value> {
        let objects = list.as_array().unwrap();
        let named = |signature: &Value| {
            let object = objects.iter().find(|it| it["signature"] == *signature);
            object.unwrap()["contents"].clone()
        };
        assert_eq!(objects[0]["type"], "workspace");
        let mut projects = BTreeMap::new();
        for signature in objects[0]["contents"]["projects"].as_array().unwrap() {
            let mut project = named(signature);
            let targets = project["targets"].as_array().unwrap().iter();
            project["targets"] = targets.map(named).collect();
            projects.insert(project["path"].as_str().unwrap().to_string(), project);
        }
        projects
    }

    /// The build files of paron in the order of Xcode, which mixes the files of a
    /// synchronized folder with the other ones, and not always in the same way.
    fn in_order_of(xcode: &Value, paron: &Value, names: &Names) -> Value {
        let files = paron.as_array().unwrap().iter().enumerate();
        let mut files: Vec<_> = files.collect();
        files.sort_by_key(|(index, file)| {
            let place = xcode.as_array().unwrap().iter().position(|it| {
                let name = it["fileReference"].as_str().and_then(|it| names.get(it));
                name.is_some_and(|it| file["fileReference"] == **it)
            });
            place.unwrap_or(*index)
        });
        files.into_iter().map(|it| it.1.clone()).collect()
    }

    fn compare(xcode: &Value, paron: &Value, at: &str, names: &mut Names, found: &mut Vec<String>) {
        match (xcode, paron) {
            (Value::Object(left), Value::Object(right)) => {
                let keys: BTreeSet<_> = left.keys().chain(right.keys()).collect();
                for key in keys
                    .into_iter()
                    .filter(|it| !FOR_XCODE.contains(&it.as_str()))
                {
                    let at = format!("{at}.{key}");
                    let (Some(left), Some(right)) = (left.get(key), right.get(key)) else {
                        found.push(format!("{at}: only one has it"));
                        continue;
                    };
                    if NAMES.contains(&key.as_str()) {
                        let right = right.as_str().unwrap().to_string();
                        let left = left.as_str().unwrap().to_string();
                        if *names.entry(left).or_insert_with(|| right.clone()) != right {
                            found.push(format!("{at}: names another object"));
                        }
                    } else if key == "buildFiles" {
                        compare(left, &in_order_of(left, right, names), &at, names, found);
                    } else {
                        compare(left, right, &at, names, found);
                    }
                }
            }
            (Value::Array(left), Value::Array(right)) if left.len() == right.len() => {
                for (index, (left, right)) in left.iter().zip(right).enumerate() {
                    compare(left, right, &format!("{at}[{index}]"), names, found);
                }
            }
            _ if xcode == paron => {}
            _ => found.push(format!("{at}: {xcode} in Xcode, {paron} here")),
        }
    }

    fn objects(path: &Path) -> Value {
        read(path, None, &Scope::default()).unwrap().objects
    }

    /// How the objects of a fixture differ from the ones of `xcodebuild -dumpPIF`.
    fn differences(folder: &str, container: &str) -> Vec<String> {
        let folder = fixture(folder);
        let text = std::fs::read_to_string(folder.join("xcode.pif.json")).unwrap();
        let text = text.replace("$ROOT", folder.to_str().unwrap());
        let xcode: Value = serde_json::from_str(&text).unwrap();
        // The packages of Xcode, so that this needs no package manager.
        let packages = Packages::of_workspace(xcode.as_array().unwrap().clone(), "");
        let container = folder.join(container);
        let (members, ..) = open(&container).unwrap();
        let paron = workspace(&container, &members, packages, &Scope::default()).unwrap();
        let (xcode, paron) = (projects(&xcode), projects(&paron.objects));
        assert!(xcode.keys().eq(paron.keys()), "{:?}", paron.keys());
        let (mut names, mut found) = (Names::new(), Vec::new());
        for (path, project) in &xcode {
            compare(project, &paron[path], "", &mut names, &mut found);
        }
        found
    }

    /// What `xcodebuild -dumpPIF` of Xcode 27.2 groups.
    #[test]
    fn the_texts_of_a_document_belong_to_it() {
        let files = [
            ("Base.lproj/Main.storyboard", "Main.storyboard"),
            ("Base.lproj/Menu.xib", "Menu.xib"),
            ("Base.lproj/Tea.intentdefinition", "Tea.intentdefinition"),
            ("Base.lproj/Two.storyboard", "Two.storyboard"),
            ("Base.lproj/Two.xib", "Two.xib"),
            ("Base.lproj/Menu.strings", "Menu.strings"),
            ("Base.lproj/Text.txt", "Text.txt"),
            ("Plain.xib", "Plain.xib"),
            ("en.lproj/Only.xib", "Only.xib"),
            ("nl.lproj/Main.strings", "Main.storyboard"),
            ("nl.lproj/Main.stringsdict", "Main.stringsdict"),
            ("mul.lproj/Menu.xcstrings", "Menu.xib"),
            ("nl.lproj/Menu.xib", "Menu.xib"),
            ("nl.lproj/Tea.strings", "Tea.intentdefinition"),
            ("nl.lproj/Two.strings", "Two.storyboard"),
            ("nl.lproj/Text.strings", "Text.strings"),
            ("nl.lproj/Plain.strings", "Plain.strings"),
            ("nl.lproj/Only.strings", "Only.strings"),
            ("more/nl.lproj/Main.strings", "more/Main.strings"),
        ];
        let folder = PbxObject {
            id: String::new(),
            isa: String::new(),
            fields: crate::formats::plist::PlistDict::from_entries(Vec::new()),
        };
        let new = |path: &str| FolderFile::new(path.to_string(), None, &[], &folder);
        let mut found: Vec<FolderFile> = files.iter().map(|it| new(it.0)).collect();
        join_translations(&mut found);
        for (file, (path, member)) in found.iter().zip(files) {
            let found = file.member.trim_start_matches(LOCALIZED);
            assert_eq!(found, member, "{path}");
        }
    }

    #[test]
    fn a_project_is_described_as_xcode_describes_it() {
        // Xcode has a name for a rule that the project gives none. It is only for people.
        assert_eq!(
            differences("SwiftBuild/Odd", "Odd.xcodeproj"),
            [
                ".targets[0].buildRules[1].name: \"C source files using Apple Clang\" in Xcode, \"\" here"
            ]
        );
    }

    /// Xcode wrote this project, with each key of the format that has a meaning here.
    #[test]
    fn a_project_in_the_new_format_is_described_as_xcode_describes_it() {
        let found = differences("SwiftBuild/NewFormat", "NewFormat.xcodeproj");
        // The file has no ids for its phases, and the ones of Xcode are only its own.
        let (ids, other): (Vec<_>, Vec<_>) = found
            .iter()
            .partition(|it| it.contains("].originalObjectID: "));
        assert_eq!(ids.len(), 2, "{ids:?}");
        assert_eq!(other.len(), 1, "{other:?}");
        // No plug-in runs yet, and a warning says so.
        assert!(other[0].starts_with(".targets[0].dependencies: "));
    }

    /// `older.pbxproj` is from Xcode too, which made it of the same project.
    #[test]
    fn both_formats_of_a_project_have_the_same_description() {
        let original = fixture("SwiftBuild/NewFormat");
        let packages = || {
            let text = std::fs::read_to_string(original.join("xcode.pif.json")).unwrap();
            let xcode: Vec<Value> = serde_json::from_str(&text).unwrap();
            Packages::of_workspace(xcode, "")
        };
        let folder = temporary("both_formats");
        copy_folder(&original, &folder);
        let container = folder.join("NewFormat.xcodeproj");
        let describe = || {
            let (members, ..) = open(&container).unwrap();
            let all = workspace(&container, &members, packages(), &Scope::default());
            projects(&all.unwrap().objects)
        };
        let new = describe();
        std::fs::remove_file(container.join("project.xcproj")).unwrap();
        let older = folder.join("older.pbxproj");
        std::fs::rename(older, container.join("project.pbxproj")).unwrap();
        let older = describe();
        assert!(new.keys().eq(older.keys()));
        let (mut names, mut found) = (Names::new(), Vec::new());
        for (path, project) in &older {
            compare(project, &new[path], "", &mut names, &mut found);
        }
        found.retain(|it| !it.contains("].originalObjectID: "));
        assert_eq!(found, [""; 0]);
    }

    fn copy_folder(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let from = entry.unwrap().path();
            let to = to.join(from.file_name().unwrap());
            if from.is_dir() {
                copy_folder(&from, &to);
            } else {
                std::fs::copy(from, to).unwrap();
            }
        }
    }

    /// A copy of the project `Odd` with a change in its text.
    fn changed(name: &str, from: &str, to: &str) -> PathBuf {
        let project = std::env::temp_dir().join(name).join("Odd.xcodeproj");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.with_file_name("Lost.xcconfig"), "").unwrap();
        let text = fixture("SwiftBuild/Odd/Odd.xcodeproj/project.pbxproj");
        let text = std::fs::read_to_string(text).unwrap();
        assert!(text.contains(from));
        std::fs::write(project.join("project.pbxproj"), text.replace(from, to)).unwrap();
        project
    }

    /// Xcode ends the last line of such a script only in the older format.
    #[test]
    fn the_script_of_a_rule_can_be_a_list_of_lines() {
        let script = |project: &Path| {
            let list = objects(project);
            let rules = list.as_array().unwrap().iter();
            let mut rules = rules.map(|it| it["contents"]["buildRules"][0].clone());
            let rule = rules.find(|it| it["scriptContents"].is_string()).unwrap();
            rule["scriptContents"].as_str().unwrap().to_string()
        };
        let older = changed("paron_pif_lines", r#""echo hi""#, r#"("a", "b", )"#);
        assert_eq!(script(&older), "a\nb\n");
        let new = r#"{
            "default-configuration": "Release",
            "configurations": [ "Release" ],
            "files": [],
            "localizations": { "development": "en" },
            "targets": [ {
                "name": "Rule",
                "id": "0000000000000000000000A1",
                "product-type": "application",
                "build-rules": [ {
                    "processor": "com.apple.compilers.proxy.script",
                    "file-type": "pattern.proxy",
                    "file-patterns": "*.foo",
                    "script": [ "a", "b" ],
                } ],
            } ],
        }"#;
        let folder = temporary("rule_lines").join("Rule.xcodeproj");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("project.xcproj"), new).unwrap();
        assert_eq!(script(&folder), "a\nb");
    }

    /// Each value is from Xcode 27.2.
    #[test]
    fn the_folder_of_a_framework_is_in_the_search_paths_once() {
        let name = r#"{"PRODUCT_NAME" = "$(TARGET_NAME)"; "#;
        for (before, expected) in [
            (r#""""#, "$(PROJECT_DIR)/Folder"),
            ("other", "other $(PROJECT_DIR)/Folder"),
            (
                r#"("$(PROJECT_DIR)/Folder", other, )"#,
                "$(PROJECT_DIR)/Folder other",
            ),
            (
                r#""$(PROJECT_DIR)/Folder/""#,
                "$(PROJECT_DIR)/Folder/ $(PROJECT_DIR)/Folder",
            ),
        ] {
            let setting = format!("{name}FRAMEWORK_SEARCH_PATHS = {before}; ");
            let project = changed("paron_pif_search", name, &setting);
            let framework = project.with_file_name("Folder/Tool.framework");
            std::fs::create_dir_all(framework).unwrap();
            let list = objects(&project);
            let found = list.as_array().unwrap().iter().find_map(|it| {
                let target = &it["contents"]["buildConfigurations"][0];
                target["buildSettings"]["FRAMEWORK_SEARCH_PATHS"].as_str()
            });
            assert_eq!(found, Some(expected), "{before}");
        }
    }

    #[test]
    fn a_folder_is_read_below_the_directory_that_the_project_names() {
        let path = r#""projectDirPath" = "Below""#;
        let project = changed("paron_pif_directory", r#""projectDirPath" = """#, path);
        let below = project.parent().unwrap().join("Below");
        // The name of the product comes from a file in there.
        let file = project.join("project.pbxproj");
        let text = std::fs::read_to_string(&file).unwrap();
        let settings = r#""buildSettings" = {"PRODUCT_NAME" = "$(TARGET_NAME)"; };"#;
        let base =
            r#""buildSettings" = {}; "baseConfigurationReference" = "000000000000000000000014";"#;
        assert!(text.contains(settings));
        std::fs::write(&file, text.replace(settings, base)).unwrap();
        std::fs::create_dir_all(below.join("Folder")).unwrap();
        std::fs::write(below.join("Folder/only.m"), "").unwrap();
        std::fs::write(below.join("x.txt"), "PRODUCT_NAME = Named").unwrap();
        std::fs::create_dir_all(below.join("Folder/Package")).unwrap();
        std::fs::write(below.join("Folder/Package/Package.swift"), "").unwrap();
        // The compiler takes the one that a Mac made, and the app has no copy of its own.
        std::fs::create_dir_all(below.join("Folder/Main.storyboardc")).unwrap();
        std::fs::write(below.join("Folder/Main.storyboard"), "").unwrap();
        let list = objects(&project);
        assert!(list.to_string().contains("only.m"), "{list}");
        assert!(!list.to_string().contains("Package"), "{list}");
        assert!(list.to_string().contains("Main.storyboard\""), "{list}");
        assert!(list.to_string().contains("Named.app"), "{list}");
        let described = projects(&list).into_values().next().unwrap();
        let target = described["targets"][0].to_string();
        assert!(target.contains("/Main.storyboard\""), "{target}");
        assert!(!target.contains("Main.storyboardc"), "{target}");
        assert_eq!(described["projectDirectory"], json!(below));
    }

    #[test]
    fn a_device_is_not_opened_to_find_its_type() {
        let file = r#""path" = "gone.weird"; "sourceTree" = "<group>""#;
        let device = r#""path" = "/dev/null"; "sourceTree" = "<absolute>""#;
        let list = objects(&changed("paron_pif_device", file, device));
        let project = projects(&list).into_values().next().unwrap();
        let text = project.to_string();
        let described = text.split('{').find(|it| it.contains("/dev/null"));
        assert!(
            described.unwrap().contains(r#""fileType":"file""#),
            "{text}"
        );
    }

    #[test]
    fn a_path_is_escaped_as_xcode_escapes_it() {
        assert_eq!(
            escaped("$(PROJECT_DIR)/Folder/It's $x"),
            r"$(PROJECT_DIR)/Folder/It\'s\ $x"
        );
    }

    #[test]
    fn a_lost_file_is_next_to_the_project() {
        let main = r#"00000000000000000000000A = {"isa" = "PBXGroup"; "#;
        let in_folder = format!(r#"{main}"path" = "Sources/App"; "#);
        let list = objects(&changed("paron_pif_lost", main, &in_folder));
        // Xcode writes the same.
        let path = r#""path":"../../Lost.xcconfig""#;
        assert!(list.to_string().contains(path), "{list}");
    }

    #[test]
    fn a_settings_file_in_a_folder_copied_as_a_whole_is_an_error() {
        let from = r#""baseConfigurationReference" = "000000000000000000000F00";"#;
        let to = r#""baseConfigurationReferenceAnchor" = "00000000000000000000001E";
            "baseConfigurationReferenceRelativePath" = "Conf/x.xcconfig";"#;
        let project = changed("paron_pif_whole", from, to);
        let folder = project.with_file_name("Folder").join("Conf");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("x.xcconfig"), "").unwrap();
        read(&project, None, &Scope::default()).unwrap();

        let file = project.join("project.pbxproj");
        let text = std::fs::read_to_string(&file).unwrap();
        let whole = r#""explicitFolders" = ("Conf", )"#;
        let text = text.replace(r#""explicitFolders" = ()"#, whole);
        std::fs::write(&file, text).unwrap();
        let error = read(&project, None, &Scope::default()).unwrap_err();
        assert!(error.contains("Conf/x.xcconfig"), "{error}");
    }

    /// Xcode builds such a project, and Swift Build refuses an object that comes twice.
    #[test]
    fn a_file_that_is_twice_in_one_group_is_there_once() {
        let once = r#""children" = ("000000000000000000000015", "#;
        let twice = format!(r#"{once}"000000000000000000000015", "#);
        let text = |to: &str| objects(&changed("paron_pif_twice", once, to)).to_string();
        assert_eq!(text(&twice), text(once));
    }

    #[test]
    fn a_workspace_joins_the_targets_of_its_projects() {
        let found = differences("SwiftBuild/TwoProjects", "TwoProjects.xcworkspace");
        assert_eq!(found, [""; 0]);
    }

    #[test]
    fn a_project_comes_with_the_projects_that_it_refers_to() {
        let found = differences("SwiftBuild/TwoProjects", "TwoProjects.xcodeproj");
        assert_eq!(found, [""; 0]);
    }

    /// Measured with `xcodebuild -dumpPIF` of Xcode 27.2.
    #[test]
    fn a_lost_product_of_another_project_is_found_by_the_name_of_its_target() {
        let folder = temporary("lost_product");
        let project = folder.join("TwoProjects.xcodeproj");
        let other = folder.join("Lib/Lib.xcodeproj");
        for (from, to) in [
            ("TwoProjects.xcodeproj", &project),
            ("Lib/Lib.xcodeproj", &other),
        ] {
            let from = fixture("SwiftBuild/TwoProjects").join(from);
            std::fs::create_dir_all(to).unwrap();
            std::fs::copy(from.join("project.pbxproj"), to.join("project.pbxproj")).unwrap();
        }
        // The other project has a second target, which comes first.
        let words = "BB0000000000000000000008 = {isa = PBXNativeTarget;";
        let second = "BB0000000000000000000020 = {isa = PBXAggregateTarget; buildConfigurationList = \
                      BB000000000000000000000B; buildPhases = (); dependencies = (); name = Second; };";
        let file = other.join("project.pbxproj");
        let text = std::fs::read_to_string(&file).unwrap();
        let text = text.replace(words, &format!("{second}\n{words}"));
        let targets = "targets = (BB0000000000000000000020, ";
        std::fs::write(&file, text.replace("targets = (", targets)).unwrap();

        let file = project.join("project.pbxproj");
        let text = std::fs::read_to_string(&file).unwrap();
        // The proxy of the product, and the one of the target.
        let product = (
            "BB0000000000000000000001; remoteInfo = Words",
            "FF; remoteInfo = Words",
        );
        let target = (
            "BB0000000000000000000008; remoteInfo = Words",
            "FE; remoteInfo = Words",
        );
        let described = |edits: &[(&str, &str)]| {
            let mut text = text.clone();
            for (from, to) in edits {
                assert!(text.contains(from), "{from}");
                text = text.replace(from, to);
            }
            std::fs::write(&file, text).unwrap();
            let objects = read(&project, None, &Scope::default()).unwrap().objects;
            let app = &projects(&objects)[project.to_str().unwrap()]["targets"][0];
            let of = |kind: &str| {
                let phases = app["buildPhases"].as_array().unwrap().iter();
                let mut phases = phases.filter(|it| it["type"].as_str().unwrap().ends_with(kind));
                phases.next().unwrap()["buildFiles"][0].clone()
            };
            let (linked, copied) = (of("frameworks"), of("copy-files"));
            for key in ["targetReference", "name", "fileType"] {
                assert_eq!(linked[key], copied[key]);
            }
            (linked, app["dependencies"][0].clone())
        };
        let (found, dependency) = described(&[]);
        assert!(found["targetReference"].is_string() && dependency["guid"].is_string());

        // The name of the file has no part in it.
        let renamed = ("path = Words.framework", "path = Nope.framework");
        for edits in [
            &[product][..],
            &[target],
            &[product, target],
            &[product, renamed],
        ] {
            let (file, needed) = described(edits);
            assert_eq!(
                file["targetReference"], found["targetReference"],
                "{edits:?}"
            );
            assert_eq!(needed, dependency, "{edits:?}");
        }
        // The identifier counts first, and the name is the one of the target that it has.
        let alias = ("name = Words; targetProxy", "name = Alias; targetProxy");
        for edits in [
            &[("remoteInfo = Words", "remoteInfo = Second")][..],
            &[alias],
        ] {
            let (file, needed) = described(edits);
            assert_eq!(
                file["targetReference"], found["targetReference"],
                "{edits:?}"
            );
            assert_eq!(needed, dependency, "{edits:?}");
        }

        // Only the build of the target stops at what is not there.
        let lost = [product, target, ("remoteInfo = Words", "remoteInfo = Nope")];
        let is_lost = |(file, other): (Value, Value)| {
            assert_eq!(file["targetReference"], Value::Null);
            assert_eq!(file["name"], "Words.framework");
            assert_eq!(file["fileType"], "wrapper.framework");
            assert_eq!(other, json!({ "name": "Words (from Lib.xcodeproj)" }));
        };
        is_lost(described(&lost));
        std::fs::remove_dir_all(&other).unwrap();
        is_lost(described(&[]));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// An empty folder for a test.
    fn temporary(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("paron_pif_{name}"));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// A project with these objects, next to these files.
    fn project_with(name: &str, objects: &str, files: &[&str]) -> PathBuf {
        let folder = temporary(name);
        for file in files {
            let file = folder.join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "").unwrap();
        }
        let project = folder.join("App.xcodeproj");
        std::fs::create_dir_all(&project).unwrap();
        let text = format!("{{ objects = {{ {objects} }}; rootObject = P; }}");
        std::fs::write(project.join("project.pbxproj"), text).unwrap();
        project
    }

    /// The values are from `xcodebuild -dumpPIF`.
    #[test]
    fn a_file_in_a_phase_keeps_its_attributes() {
        for (attributes, expected) in [
            (&["Client"][..], json!({"migCodegenFiles": "client"})),
            (&["Server"], json!({"migCodegenFiles": "server"})),
            (&["Client", "Server"], json!({"migCodegenFiles": "both"})),
            (&["Server", "Client"], json!({"migCodegenFiles": "both"})),
            (&["Weak", "Required"], json!({"shouldLinkWeakly": "true"})),
        ] {
            let mut value = json!({});
            let attributes: Vec<_> = attributes.iter().map(|it| it.to_string()).collect();
            add_attributes(&mut value, &attributes).unwrap();
            assert_eq!(value, expected, "{attributes:?}");
        }
        let unknown = add_attributes(&mut json!({}), &["Other".to_string()]);
        assert_eq!(unknown.unwrap_err(), "the attribute Other is not supported");
    }

    /// What `xcodebuild -dumpPIF` has for each way to put an intent definition into a target.
    #[test]
    fn an_intent_definition_has_code_where_xcode_makes_it() {
        let described = |name: &str, phase: &str, of_file: &str, in_folder: [&str; 2]| {
            let [cake, of_folder] = in_folder;
            let project = project_with(
                name,
                &format!(
                    r#"P = {{isa = PBXProject; mainGroup = G; targets = (T); buildConfigurationList = L; }};
                    G = {{isa = PBXGroup; children = (V, F); sourceTree = "<group>"; }};
                    V = {{isa = PBXVariantGroup; children = (B); name = Tea.intentdefinition; sourceTree = "<group>"; }};
                    B = {{isa = PBXFileReference; name = Base; path = Base.lproj/Tea.intentdefinition; sourceTree = "<group>"; }};
                    F = {{isa = PBXFileSystemSynchronizedRootGroup; path = Folder; sourceTree = "<group>"; exceptions = (E); }};
                    E = {{isa = PBXFileSystemSynchronizedBuildFileExceptionSet; target = T;
                        attributesByRelativePath = {{ "{cake}" = ({of_folder}); }}; }};
                    T = {{isa = PBXNativeTarget; name = App; buildPhases = (S, R); buildConfigurationList = L;
                        fileSystemSynchronizedGroups = (F); productType = "com.apple.product-type.application"; }};
                    S = {{isa = PBXSourcesBuildPhase; files = ({}); }};
                    R = {{isa = PBXResourcesBuildPhase; files = ({}); }};
                    X = {{isa = PBXBuildFile; fileRef = V; settings = {{ATTRIBUTES = ({of_file}); }}; }};
                    L = {{isa = XCConfigurationList; defaultConfigurationName = Debug; buildConfigurations = (C); }};
                    C = {{isa = XCBuildConfiguration; name = Debug; buildSettings = {{}}; }};"#,
                    if phase == "sources" { "X" } else { "" },
                    if phase == "sources" { "" } else { "X" },
                ),
                &["Base.lproj/Tea.intentdefinition", &format!("Folder/{cake}")],
            );
            let objects = objects(&project);
            let phases = objects.as_array().unwrap().iter();
            let phases = phases.filter_map(|it| it["contents"]["buildPhases"].as_array());
            let phases = phases.flatten().map(|phase| {
                let files = phase["buildFiles"].as_array().unwrap().iter();
                let files = files.map(|it| it["intentsCodegenVisibility"].as_str());
                files
                    .map(|it| it.unwrap_or("none").to_string())
                    .collect::<Vec<_>>()
            });
            phases.collect::<Vec<_>>()
        };
        for (index, (of_file, visibility)) in [
            ("", "public"),
            ("codegen", "public"),
            ("private_codegen", "private"),
            ("project_codegen", "project"),
            ("no_codegen", "no_codegen"),
            ("codegen, no_codegen", "no_codegen"),
        ]
        .into_iter()
        .enumerate()
        {
            let name = format!("intent_definition_{index}");
            let cake = ["Base.lproj/Cake.intentdefinition", of_file];
            let expected = [vec![visibility], vec!["none"]];
            assert_eq!(
                described(&name, "sources", of_file, cake),
                expected,
                "{of_file}"
            );
            // In a folder, only one without languages has classes.
            let cake = ["Cake.intentdefinition", of_file];
            assert_eq!(
                described(&name, "resources", "codegen", cake),
                expected,
                "{of_file}"
            );
        }
    }

    /// Recorded with `xcodebuild -dumpPIF` and a target for each list of files.
    #[test]
    fn the_main_language_is_the_one_of_xcode() {
        for (files, language) in [
            ("", None),
            ("swift", Some("Swift")),
            ("intentdefinition intentdefinition swift", Some("Swift")),
            ("swift m", Some("Objective-C")),
            ("m swift", Some("Objective-C")),
            ("swift swift m", Some("Swift")),
            ("swift c", Some("C")),
            ("m c", Some("C")),
            ("m mm", Some("Objective-C")),
            ("cpp mm", Some("C-Plus-Plus")),
            ("c cpp", Some("C")),
            ("mm swift", Some("Objective-C-Plus-Plus")),
            ("swift swift m mm cpp c", Some("Swift")),
            ("mm mm m swift swift", Some("Objective-C-Plus-Plus")),
            ("metal metal swift", Some("Metal")),
            ("s swift", None),
            ("m s s", None),
        ] {
            let types = files.split_whitespace();
            let types = types.map(|it| filetype::type_of(&Path::new("a").with_extension(it)));
            let types: Vec<String> = types.map(str::to_string).collect();
            assert_eq!(main_language(&types), language, "{files}");
        }
    }

    /// The path of each file in a group, from the folder of the project.
    fn paths_in(group: &Value, folder: &Path, all: &mut Vec<PathBuf>) {
        let path = group["path"].as_str().unwrap_or_default();
        let folder = folder.join(path);
        let children = group["children"].as_array();
        if group["type"] == "file" {
            all.push(folder.clone());
        }
        for child in children.into_iter().flatten() {
            paths_in(child, &folder, all);
        }
    }

    #[test]
    fn a_file_in_another_case_has_its_real_path() {
        let project = project_with(
            "case",
            r#"P = {isa = PBXProject; mainGroup = G; targets = (T); buildConfigurationList = L; };
            G = {isa = PBXGroup; children = (G1, Y); sourceTree = "<group>"; };
            G1 = {isa = PBXGroup; children = (F1, F2, V); path = src; sourceTree = "<group>"; };
            F1 = {isa = PBXFileReference; path = main.c; sourceTree = "<group>"; };
            F2 = {isa = PBXFileReference; path = note.txt; sourceTree = "<group>"; };
            V = {isa = PBXVariantGroup; children = (F3); name = Texts.strings; sourceTree = "<group>"; };
            F3 = {isa = PBXFileReference; name = en; path = EN.lproj/Texts.strings; sourceTree = "<group>"; };
            Y = {isa = PBXFileSystemSynchronizedRootGroup; path = folder; sourceTree = "<group>"; };
            B1 = {isa = PBXBuildFile; fileRef = F1; };
            B2 = {isa = PBXBuildFile; fileRef = F2; };
            B3 = {isa = PBXBuildFile; fileRef = V; };
            S = {isa = PBXSourcesBuildPhase; files = (B1); };
            R = {isa = PBXResourcesBuildPhase; files = (B2, B3); };
            T = {isa = PBXNativeTarget; name = App; buildPhases = (S, R); buildConfigurationList = L;
                 fileSystemSynchronizedGroups = (Y); productType = "com.apple.product-type.application"; };
            L = {isa = XCConfigurationList; buildConfigurations = (C); };
            C = {isa = XCBuildConfiguration; name = Debug; buildSettings = {
                 INFOPLIST_FILE = "$(SRCROOT)/src/info.plist"; DEVELOPMENT_ASSET_PATHS = "\"src/my previews\" Src"; }; };"#,
            &[
                "Src/Main.c",
                "Src/Note.txt",
                "Src/Info.plist",
                "Src/en.lproj/Texts.strings",
                "Src/My Previews/a.txt",
                "Folder/more.c",
            ],
        );
        let folder = project.parent().unwrap();
        let description = read(&project, None, &Scope::default()).unwrap();
        let described = projects(&description.objects).into_values().next().unwrap();
        let mut paths = Vec::new();
        paths_in(&described["groupTree"], folder, &mut paths);
        assert_eq!(paths.len(), 4, "{paths:?}");
        assert!(paths.iter().all(|it| it.is_file()), "{paths:?}");
        let settings = &described["targets"][0]["buildConfigurations"][0]["buildSettings"];
        let info = settings["INFOPLIST_FILE"].as_str().unwrap();
        let info = info.replace("$(SRCROOT)", folder.to_str().unwrap());
        assert!(Path::new(&info).is_file(), "{info}");
        let previews = settings["DEVELOPMENT_ASSET_PATHS"].as_str().unwrap();

        // The disk of a Mac forgives the other case, so everything stays as it is there.
        if folder.join("src").exists() {
            assert_eq!(previews, "\"src/my previews\" Src");
            assert_eq!(description.warnings, [""; 0]);
        } else {
            let real = folder.join(r"Src/My\ Previews");
            assert_eq!(previews, format!("{} Src", real.display()));
            let warnings = &description.warnings;
            assert_eq!(warnings.len(), 1, "{warnings:?}");
            assert!(warnings[0].contains("Src/Note.txt: the project calls this file note.txt"));
        }
    }

    #[test]
    fn a_resource_has_the_accents_that_xcode_gives_it() {
        let project = project_with(
            "accents",
            "P = {isa = PBXProject; mainGroup = G; targets = (T); buildConfigurationList = L; };
            G = {isa = PBXGroup; children = (F1, F2, F3, F4, F5, F6, M, Y); sourceTree = \"<group>\"; };
            F1 = {isa = PBXFileReference; path = \"Caf\u{e9}.txt\"; sourceTree = \"<group>\"; };
            F2 = {isa = PBXFileReference; path = \"The\u{301}.txt\"; sourceTree = \"<group>\"; };
            F3 = {isa = PBXFileReference; path = \"\u{c9}cran.storyboard\"; sourceTree = \"<group>\"; };
            F4 = {isa = PBXFileReference; path = \"Donn\u{e9}es\"; sourceTree = \"<group>\"; };
            F5 = {isa = PBXFileReference; path = \"Me\u{301}dias.xcassets\"; sourceTree = \"<group>\"; };
            F6 = {isa = PBXFileReference; path = \"\u{c9}toiles.atlas\"; sourceTree = \"<group>\"; };
            M = {isa = XCVersionGroup; children = (M1); path = \"Mod\u{e8}le.xcdatamodeld\"; sourceTree = \"<group>\"; };
            M1 = {isa = PBXFileReference; path = \"Mod\u{e8}le.xcdatamodel\"; sourceTree = \"<group>\"; };
            Y = {isa = PBXFileSystemSynchronizedRootGroup; path = App; sourceTree = \"<group>\"; exceptions = (E); explicitFolders = (\"No\u{eb}l\"); };
            E = {isa = PBXFileSystemSynchronizedBuildFileExceptionSet; target = T; membershipExceptions = (\"Me\u{301}mo.txt\"); };
            T = {isa = PBXNativeTarget; name = App; buildPhases = (R, S); buildConfigurationList = L;
                 fileSystemSynchronizedGroups = (Y); productType = \"com.apple.product-type.application\"; };
            S = {isa = PBXSourcesBuildPhase; files = (); };
            R = {isa = PBXResourcesBuildPhase; files = (); };
            L = {isa = XCConfigurationList; buildConfigurations = (C); };
            C = {isa = XCBuildConfiguration; name = Debug; buildSettings = {}; };",
            &[
                "Caf\u{e9}.txt",
                "Th\u{e9}.txt",
                "\u{c9}cran.storyboard",
                "Donn\u{e9}es/a.txt",
                "M\u{e9}dias.xcassets/Contents.json",
                "E\u{301}toiles.atlas/a.png",
                "Mod\u{e8}le.xcdatamodeld/Mod\u{e8}le.xcdatamodel/contents",
                "App/\u{c9}t\u{e9}/Bont\u{e9}.txt",
                "App/\u{c9}t\u{e9}/H\u{e9}.swift",
                "App/M\u{e9}mo.txt",
                "App/No\u{eb}l/b.txt",
            ],
        );
        let folder = project.parent().unwrap();
        let description = read(&project, None, &Scope::default()).unwrap();
        assert_eq!(description.warnings, [""; 0]);
        let described = projects(&description.objects).into_values().next().unwrap();
        // Everything is there under the path in the description, also on Linux.
        let mut paths = Vec::new();
        paths_in(&described["groupTree"], folder, &mut paths);
        assert_eq!(paths.len(), 11, "{paths:?}");
        assert!(paths.iter().all(|it| it.exists()), "{paths:?}");
        let names = description.names.values().map(|it| it.name.as_str());
        let names: BTreeSet<&str> = names.collect();
        let of_tools = [
            "E\u{301}cran.storyboard",
            "Donne\u{301}es",
            "Mode\u{300}le.xcdatamodeld",
        ];
        // A Mac finds these by the name in the project or in the folder.
        let of_files = [
            "\u{c9}toiles.atlas",
            "The\u{301}.txt",
            "Bonte\u{301}.txt",
            "Me\u{301}mo.txt",
            "Noe\u{308}l",
        ];
        let forgives = folder.join("The\u{301}.txt").exists();
        let of_files = of_files.into_iter().filter(|_| !forgives);
        assert_eq!(names, of_tools.into_iter().chain(of_files).collect());
        // The project names the exception with the other form.
        let resources = &described["targets"][0]["buildPhases"][0]["buildFiles"];
        let resources = resources.as_array().unwrap().iter();
        let resources = resources.map(|it| it["fileReference"].as_str().unwrap());
        let resources: Vec<&str> = resources.collect();
        assert_eq!(resources.len(), 2, "{resources:?}");
        for name in ["Y/E\u{301}te\u{301}/Bonte\u{301}.txt", "Y/Noe\u{308}l"] {
            assert!(resources.iter().any(|it| it.ends_with(name)), "{name}");
        }
    }

    /// Linux keeps the two names apart, and a Mac has one file for them.
    #[test]
    fn two_forms_of_a_name_in_a_folder_stop_the_build() {
        let project = project_with(
            "two_forms",
            "P = {isa = PBXProject; mainGroup = G; targets = (); buildConfigurationList = L; };
            G = {isa = PBXGroup; children = (Y); sourceTree = \"<group>\"; };
            Y = {isa = PBXFileSystemSynchronizedRootGroup; path = App; sourceTree = \"<group>\"; };
            L = {isa = XCConfigurationList; buildConfigurations = (C); };
            C = {isa = XCBuildConfiguration; name = Debug; buildSettings = {}; };",
            &[
                "App/\u{e9}/a.txt",
                "App/e\u{301}/a.txt",
                "App/e\u{301}/b.txt",
            ],
        );
        let result = read(&project, None, &Scope::default());
        let app = project.parent().unwrap().join("App");
        if std::fs::read_dir(app).unwrap().count() == 1 {
            assert!(result.is_ok(), "{result:?}");
        } else {
            let error = result.unwrap_err();
            assert!(error.contains("e\u{301}/a.txt is there twice"), "{error}");
        }
    }

    #[test]
    fn the_case_of_a_path_is_the_one_of_this_build() {
        let project = project_with(
            "case_of_build",
            r#"P = {isa = PBXProject; mainGroup = G; targets = (T); buildConfigurationList = L0; };
            G = {isa = PBXGroup; children = (); sourceTree = "<group>"; };
            T = {isa = PBXNativeTarget; name = App; buildConfigurationList = L;
                 productType = "com.apple.product-type.application"; };
            L0 = {isa = XCConfigurationList; buildConfigurations = (C0); };
            C0 = {isa = XCBuildConfiguration; name = Debug; buildSettings = {}; };
            L = {isa = XCConfigurationList; buildConfigurations = (C); };
            C = {isa = XCBuildConfiguration; name = Debug; buildSettings = {
                 "INFOPLIST_FILE[sdk=iphonesimulator*]" = "$(FOLDER)/info.plist"; FOLDER = none; }; };"#,
            &["Src/Info.plist"],
        );
        let folder = project.parent().unwrap();
        let info = |scope: &Scope| {
            let list = read(&project, None, scope).unwrap().objects;
            let described = projects(&list).into_values().next().unwrap();
            described["targets"][0]["buildConfigurations"][0]["buildSettings"].clone()
        };
        let conditional = "INFOPLIST_FILE[sdk=iphonesimulator*]";
        let written = info(&Scope::default());
        assert_eq!(written[conditional], "$(FOLDER)/info.plist");
        let scope = Scope {
            sdk: Some("iphonesimulator27.2".to_string()),
            overrides: [("FOLDER".to_string(), "src".to_string())].into(),
            ..Scope::default()
        };
        let found = info(&scope);
        // The disk of a Mac forgives the other case.
        if folder.join("src").exists() {
            assert_eq!(found, written);
        } else {
            let real = folder.join("Src/Info.plist");
            assert_eq!(found["INFOPLIST_FILE"], json!(real));
            assert_eq!(found.get(conditional), None);
        }
    }

    /// Measured with `xcodebuild -dumpPIF` of Xcode 27.2. It names a file that is not there too, and
    /// the build then stops.
    #[test]
    fn a_target_gets_all_languages_of_a_file_by_one_name() {
        let all = ["Text.strings", "View.storyboard", "sub/Deep.storyboard"];
        let tag = json!(["tagged"]);
        for (index, (name, found)) in [
            ("/Localized/View.storyboard", Some("View.storyboard")),
            ("/Localized: View.storyboard", Some("View.storyboard")),
            (
                "/Localized/sub/Deep.storyboard",
                Some("sub/Deep.storyboard"),
            ),
            (
                "/Localized: sub/Deep.storyboard",
                Some("sub/Deep.storyboard"),
            ),
            ("/Localized/Text.strings", Some("Text.strings")),
            ("/Localized/View.strings", None),
            ("/Localized/Base.lproj/View.storyboard", None),
            ("Base.lproj/View.storyboard", None),
            ("nl.lproj/Text.strings", None),
            ("View.storyboard", None),
        ]
        .into_iter()
        .enumerate()
        {
            let project = project_with(
                &format!("languages_{index}"),
                &format!(
                    r#"P = {{isa = PBXProject; mainGroup = G; targets = (T, K, M); buildConfigurationList = L; }};
                    G = {{isa = PBXGroup; children = (Y); sourceTree = "<group>"; }};
                    Y = {{isa = PBXFileSystemSynchronizedRootGroup; path = App; sourceTree = "<group>"; exceptions = (E, E2, E3); }};
                    E = {{isa = PBXFileSystemSynchronizedBuildFileExceptionSet; target = T; membershipExceptions = ("{name}"); }};
                    E2 = {{isa = PBXFileSystemSynchronizedBuildFileExceptionSet; target = K; membershipExceptions = ("{name}"); }};
                    E3 = {{isa = PBXFileSystemSynchronizedBuildFileExceptionSet; target = M; assetTagsByRelativePath = {{"{name}" = (tagged); }}; }};
                    T = {{isa = PBXNativeTarget; name = App; buildPhases = (R); buildConfigurationList = L;
                        fileSystemSynchronizedGroups = (Y); productType = "com.apple.product-type.application"; }};
                    K = {{isa = PBXNativeTarget; name = Kit; buildPhases = (R); buildConfigurationList = L;
                        productType = "com.apple.product-type.app-extension"; }};
                    M = {{isa = PBXNativeTarget; name = More; buildPhases = (R); buildConfigurationList = L;
                        fileSystemSynchronizedGroups = (Y); productType = "com.apple.product-type.application"; }};
                    R = {{isa = PBXResourcesBuildPhase; files = (); }};
                    L = {{isa = XCConfigurationList; buildConfigurations = (C); }};
                    C = {{isa = XCBuildConfiguration; name = Debug; buildSettings = {{}}; }};"#
                ),
                &[
                    "App/Base.lproj/View.storyboard",
                    "App/nl.lproj/View.strings",
                    "App/Base.lproj/Text.strings",
                    "App/nl.lproj/Text.strings",
                    "App/sub/Base.lproj/Deep.storyboard",
                ],
            );
            let description = read(&project, None, &Scope::default()).unwrap();
            let described = projects(&description.objects).into_values().next().unwrap();
            let files = |target: usize, is_tagged: bool| {
                let phase = &described["targets"][target]["buildPhases"][0];
                let files = phase["buildFiles"].as_array().unwrap().iter();
                let files = files.filter(|it| !is_tagged || it["assetTags"] == tag);
                let files = files.map(|it| it["fileReference"].as_str().unwrap());
                let files = files.map(|it| it.split_once(LOCALIZED).unwrap().1.to_string());
                files.collect::<Vec<_>>()
            };
            let found: Vec<&str> = found.into_iter().collect();
            let mut others = all.to_vec();
            others.retain(|it| !found.contains(it));
            assert_eq!(files(0, false), others, "{name}");
            assert_eq!(files(1, false), found, "{name}");
            assert_eq!(files(2, true), found, "{name}");
            let warnings = &description.warnings;
            assert_eq!(warnings.len(), 1 - found.len(), "{warnings:?}");
            let expected = format!("gives '{name}' of this folder to a target");
            assert!(warnings.iter().all(|it| it.contains(&expected)));
        }
    }

    #[test]
    fn a_file_that_a_mac_compiled_stays_without_its_source() {
        let project = project_with(
            "counterpart",
            r#"P = {isa = PBXProject; mainGroup = G; targets = (T, K); buildConfigurationList = L; };
            G = {isa = PBXGroup; children = (Y); sourceTree = "<group>"; };
            Y = {isa = PBXFileSystemSynchronizedRootGroup; path = App; sourceTree = "<group>"; exceptions = (E); };
            E = {isa = PBXFileSystemSynchronizedBuildFileExceptionSet; target = T;
                 membershipExceptions = (View.xib); };
            T = {isa = PBXNativeTarget; name = App; buildPhases = (R); buildConfigurationList = L;
                 fileSystemSynchronizedGroups = (Y); productType = "com.apple.product-type.application"; };
            K = {isa = PBXNativeTarget; name = Kit; buildPhases = (R2); buildConfigurationList = L;
                 fileSystemSynchronizedGroups = (Y); productType = "com.apple.product-type.application"; };
            R = {isa = PBXResourcesBuildPhase; files = (); };
            R2 = {isa = PBXResourcesBuildPhase; files = (); };
            L = {isa = XCConfigurationList; buildConfigurations = (C); };
            C = {isa = XCBuildConfiguration; name = Debug; buildSettings = {}; };"#,
            &[
                "App/View.xib",
                "App/View.nib",
                "App/Assets.xcassets/Contents.json",
                "App/Assets.car",
            ],
        );
        let description = read(&project, None, &Scope::default()).unwrap();
        let described = projects(&description.objects).into_values().next().unwrap();
        let files = |target: usize| {
            let phase = &described["targets"][target]["buildPhases"][0];
            let files = phase["buildFiles"].as_array().unwrap().iter();
            let files = files.map(|it| it["fileReference"].as_str().unwrap());
            let names = files.map(|it| it.rsplit('/').next().unwrap().to_string());
            names.collect::<Vec<_>>()
        };
        assert_eq!(files(0), ["Assets.xcassets", "View.nib"]);
        assert_eq!(files(1), ["Assets.xcassets", "View.xib"]);
        let compiled = ["Assets.car", "View.nib"].map(|it| project.with_file_name("App").join(it));
        assert_eq!(description.compiled, compiled.into());
    }

    #[test]
    fn an_app_is_described_without_its_watch_app() {
        let project = project_with(
            "watch",
            r#"P = {isa = PBXProject; mainGroup = G; targets = (T, W, N); buildConfigurationList = L; };
            G = {isa = PBXGroup; children = (A, A1, A2); sourceTree = "<group>"; };
            A = {isa = PBXFileReference; explicitFileType = wrapper.application; path = App.app; sourceTree = BUILT_PRODUCTS_DIR; };
            A1 = {isa = PBXFileReference; explicitFileType = wrapper.application; path = Old.app; sourceTree = BUILT_PRODUCTS_DIR; };
            A2 = {isa = PBXFileReference; explicitFileType = wrapper.application; path = New.app; sourceTree = BUILT_PRODUCTS_DIR; };
            B1 = {isa = PBXBuildFile; fileRef = A1; };
            B2 = {isa = PBXBuildFile; fileRef = A2; };
            E = {isa = PBXCopyFilesBuildPhase; dstPath = "$(CONTENTS_FOLDER_PATH)/Watch"; dstSubfolderSpec = 16; files = (B1, B2); };
            D1 = {isa = PBXTargetDependency; target = W; };
            D2 = {isa = PBXTargetDependency; target = N; };
            T = {isa = PBXNativeTarget; name = App; buildPhases = (E); dependencies = (D1, D2); buildConfigurationList = L;
                 productReference = A; productType = "com.apple.product-type.application"; };
            W = {isa = PBXNativeTarget; name = Old; dependencies = (D2); buildConfigurationList = L;
                 productReference = A1; productType = "com.apple.product-type.application.watchapp2"; };
            N = {isa = PBXNativeTarget; name = New; buildConfigurationList = L2;
                 productReference = A2; productType = "com.apple.product-type.application"; };
            L = {isa = XCConfigurationList; buildConfigurations = (C); };
            L2 = {isa = XCConfigurationList; buildConfigurations = (C2); };
            C = {isa = XCBuildConfiguration; name = Debug; buildSettings = {}; };
            C2 = {isa = XCBuildConfiguration; name = Debug; buildSettings = { SDKROOT = watchos; }; };"#,
            &[],
        );
        let description = read(&project, None, &Scope::default()).unwrap();
        let described = projects(&description.objects).into_values().next().unwrap();
        let app = &described["targets"][0];
        assert_eq!(app["dependencies"], json!([]));
        assert_eq!(app["buildPhases"][0]["buildFiles"], json!([]));
        // What is between two targets for a watch stays.
        assert_eq!(described["targets"][1]["dependencies"][0]["name"], "New");
        let warnings = &description.warnings;
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert!(warnings[0].starts_with("'Old' is for watchOS"));
        assert!(warnings[1].starts_with("'New' is for watchOS"));
    }

    /// The tools of Expo write such files. Recorded with `xcodebuild -dumpPIF`.
    #[test]
    fn an_undefined_type_is_no_type() {
        let project = project_with(
            "undefined",
            r#"P = {isa = PBXProject; mainGroup = G; targets = (); buildConfigurationList = L; };
            G = {isa = PBXGroup; children = (A, B, C, D, E, F, H); sourceTree = "<group>"; };
            A = {isa = PBXFileReference; explicitFileType = undefined; lastKnownFileType = sourcecode.swift; path = a.swift; sourceTree = "<group>"; };
            B = {isa = PBXFileReference; explicitFileType = undefined; lastKnownFileType = text; path = b.swift; sourceTree = "<group>"; };
            C = {isa = PBXFileReference; explicitFileType = sourcecode.swift; lastKnownFileType = undefined; path = c.m; sourceTree = "<group>"; };
            D = {isa = PBXFileReference; explicitFileType = undefined; lastKnownFileType = undefined; path = d.xcassets; sourceTree = "<group>"; };
            E = {isa = PBXFileReference; explicitFileType = undefined; lastKnownFileType = undefined; path = e.zzz; sourceTree = "<group>"; };
            F = {isa = PBXFileReference; explicitFileType = sourcecode.c.objc; lastKnownFileType = sourcecode.swift; path = f.txt; sourceTree = "<group>"; };
            H = {isa = PBXFileReference; explicitFileType = sourcecode.module; lastKnownFileType = text; path = h.modulemap; sourceTree = "<group>"; };
            L = {isa = XCConfigurationList; buildConfigurations = (C1); };
            C1 = {isa = XCBuildConfiguration; name = Debug; buildSettings = {}; };"#,
            &[],
        );
        let description = read(&project, None, &Scope::default()).unwrap();
        let described = projects(&description.objects).into_values().next().unwrap();
        let files = described["groupTree"]["children"].as_array().unwrap();
        let types: Vec<_> = files.iter().map(|it| &it["fileType"]).collect();
        let expected = [
            "sourcecode.swift",
            "text",
            "sourcecode.swift",
            "folder.assetcatalog",
            "file",
            "sourcecode.c.objc",
            "text",
        ];
        assert_eq!(types, expected);
    }

    #[test]
    fn what_no_target_needs_may_be_lost() {
        let project = project_with(
            "needless",
            r#"P = {isa = PBXProject; mainGroup = G; targets = (T, M); buildConfigurationList = L;
                 projectReferences = ({ProjectRef = E; }); };
            G = {isa = PBXGroup; children = (E, X); sourceTree = "<group>"; };
            E = {isa = PBXFileReference; path = Empty.xcodeproj; sourceTree = "<group>"; };
            X = {isa = PBXFileReference; path = lost.xcconfig; sourceTree = "<group>"; };
            T = {isa = PBXNativeTarget; name = App; buildConfigurationList = L;
                 productType = "com.apple.product-type.application"; };
            M = {isa = PBXNativeTarget; name = Mixed; buildConfigurationList = L2;
                 productType = "com.apple.product-type.framework"; };
            L = {isa = XCConfigurationList; buildConfigurations = (C, R); defaultConfigurationName = Debug; };
            L2 = {isa = XCConfigurationList; buildConfigurations = (C2, R2); defaultConfigurationName = Debug; };
            C = {isa = XCBuildConfiguration; name = Debug; buildSettings = {}; };
            R = {isa = XCBuildConfiguration; name = Release; buildSettings = {}; baseConfigurationReference = X; };
            C2 = {isa = XCBuildConfiguration; name = Debug; buildSettings = { SDKROOT = watchos; }; };
            R2 = {isa = XCBuildConfiguration; name = Release; buildSettings = { SDKROOT = iphoneos; }; };"#,
            &["Empty.xcodeproj/note.txt"],
        );
        // A target that is for a watch in one configuration stays too.
        assert_eq!(
            read(&project, None, &Scope::default()).unwrap().warnings,
            [""; 0]
        );

        // Also when the lost file is of the configuration that builds without a choice.
        let file = project.join("project.pbxproj");
        let text = std::fs::read_to_string(&file).unwrap();
        let text = text.replace("ConfigurationName = Debug", "ConfigurationName = Release");
        std::fs::write(&file, &text).unwrap();
        read(&project, None, &Scope::default()).unwrap();
        // With no other configuration, nothing says how the product is called.
        std::fs::write(&file, text.replace("(C, R)", "(R)")).unwrap();
        let error = read(&project, None, &Scope::default()).unwrap_err();
        assert!(error.contains("lost.xcconfig"), "{error}");
    }

    #[test]
    fn an_app_names_the_products_of_its_packages_as_xcode_does() {
        // Xcode calls two uses of a product by one name. Swift Build does not need that.
        assert_eq!(
            differences("SwiftBuild/Packages", "Packages.xcodeproj"),
            [".targets[0].buildPhases[3].buildFiles[0].guid: names another object"]
        );
    }

    /// The package manager on a Mac can be an older one, which does not know the options.
    #[cfg(target_os = "linux")]
    #[test]
    fn packages_are_described_as_xcode_describes_them() {
        // What only the package manager writes, and the oldest system for a device that is no phone.
        const OTHER: &[&str] = &[
            "BUILD_SERVER_PROTOCOL_TARGET_TAGS",
            "DOCC_EXTRACT_PROJECT_HEADERS_DOCUMENTATION",
            "SWIFT_DISABLE_COMPILATION_FOR_STATIC_LINKING_WHEN_ANY_TARGET_IS_PROMOTED_TO_DYNAMIC",
            "SYMBOL_GRAPH_EXTRACTOR_OUTPUT_DIR",
            "TAPI_EXTRACT_API_OUTPUT_DIR",
            "TVOS_DEPLOYMENT_TARGET",
            "impartedBuildProperties.buildSettings.LD_RUNPATH_SEARCH_PATHS",
        ];
        let folder = fixture("SwiftBuild/Packages");
        let text = std::fs::read_to_string(folder.join("xcode.pif.json")).unwrap();
        let text = text.replace("$ROOT", folder.to_str().unwrap());
        let place = temporary("packages");
        let paron = read(
            &folder.join("Packages.xcodeproj"),
            Some(&place),
            &Scope::default(),
        )
        .unwrap();
        assert_eq!(paron.warnings, [""; 0]);
        let targets = |list: &Value| -> BTreeMap<String, Value> {
            let all = list.as_array().unwrap().iter();
            let all = all.filter(|it| it["type"] == "target").map(|it| {
                let target = it["contents"].clone();
                (target["guid"].as_str().unwrap().to_string(), target)
            });
            all.filter(|(guid, _)| guid.starts_with("PACKAGE-"))
                .collect()
        };
        let xcode = targets(&serde_json::from_str(&text).unwrap());
        let paron = targets(&paron.objects);
        let (mut names, mut found) = (Names::new(), Vec::new());
        for (guid, target) in &xcode {
            compare(target, &paron[guid], guid, &mut names, &mut found);
        }
        found.retain(|it| !OTHER.iter().any(|other| it.contains(other)));
        assert_eq!(found, [""; 0]);
    }

    #[test]
    fn packages_need_a_folder() {
        let project = fixture("SwiftBuild/Packages/Packages.xcodeproj");
        let error = read(&project, None, &Scope::default()).unwrap_err();
        assert!(error.contains("--packages"), "{error}");
    }

    #[test]
    fn a_plug_in_of_a_package_is_left_out() {
        let project = project_with(
            "plug_in",
            r#"P = {isa = PBXProject; mainGroup = G; targets = (T); buildConfigurationList = L; };
            G = {isa = PBXGroup; children = (); sourceTree = "<group>"; };
            D = {isa = PBXTargetDependency; productRef = R; };
            R = {isa = XCSwiftPackageProductDependency; productName = "plugin:Lint"; };
            T = {isa = PBXNativeTarget; name = App; dependencies = (D); buildConfigurationList = L;
                 productType = "com.apple.product-type.application"; };
            L = {isa = XCConfigurationList; buildConfigurations = (C); };
            C = {isa = XCBuildConfiguration; name = Debug; buildSettings = {}; };"#,
            &[],
        );
        let warnings = read(&project, None, &Scope::default()).unwrap().warnings;
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].starts_with("the plug-in 'Lint'"));
    }

    /// Measured with `xcodebuild -dumpPIF` of Xcode 27.2.
    #[test]
    fn only_the_first_phase_that_links_counts_for_the_products_of_packages() {
        for (first, second, listed, dependencies, files) in [
            (
                "BK",
                "BT",
                "S",
                ["Shared", "Kit"].as_slice(),
                ["Shared", "Kit"].as_slice(),
            ),
            ("", "BK", "", &[], &[]),
            ("BK", "BT", "T", &["Tools", "Kit"], &["Tools", "Kit"]),
        ] {
            let text = r#"P = {isa = PBXProject; mainGroup = G; targets = (A); buildConfigurationList = L; };
                G = {isa = PBXGroup; children = (); sourceTree = "<group>"; };
                K = {isa = XCSwiftPackageProductDependency; productName = Kit; };
                T = {isa = XCSwiftPackageProductDependency; productName = Tools; };
                S = {isa = XCSwiftPackageProductDependency; productName = Shared; };
                BK = {isa = PBXBuildFile; productRef = K; };
                BT = {isa = PBXBuildFile; productRef = T; };
                F1 = {isa = PBXFrameworksBuildPhase; files = (FIRST); };
                F2 = {isa = PBXFrameworksBuildPhase; files = (SECOND); };
                A = {isa = PBXNativeTarget; name = App; buildPhases = (F1, F2); buildConfigurationList = L;
                     packageProductDependencies = (LISTED); productType = "com.apple.product-type.application"; };
                L = {isa = XCConfigurationList; buildConfigurations = (C); };
                C = {isa = XCBuildConfiguration; name = Debug; buildSettings = {}; };"#;
            let text = text
                .replace("FIRST", first)
                .replace("SECOND", second)
                .replace("LISTED", listed);
            let project = project_with("two_phases", &text, &[]);
            let description = read_without_packages(&project, &Scope::default()).unwrap();
            let project = projects(&description.objects).into_values().next().unwrap();
            let target = &project["targets"][0];
            let names = |list: &Value, key: &str| -> Vec<String> {
                let all = list.as_array().unwrap().iter();
                all.map(|it| it[key].as_str().unwrap().replace("PACKAGE-PRODUCT:", ""))
                    .collect()
            };
            assert_eq!(names(&target["dependencies"], "guid"), dependencies);
            let linked = &target["buildPhases"][0]["buildFiles"];
            assert_eq!(names(linked, "targetReference"), files);
        }
    }

    /// `xcodebuild -dumpPIF` of Xcode 27.2 writes the same name.
    #[test]
    fn a_project_without_a_default_configuration_is_released() {
        let folder = std::env::temp_dir().join("paron_pif_no_default");
        let _ = std::fs::remove_dir_all(&folder);
        let project = folder.join("App.xcodeproj");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(
            project.join("project.pbxproj"),
            r#"{ objects = {
                P = { isa = PBXProject; buildConfigurationList = L; mainGroup = G; targets = (); };
                G = { isa = PBXGroup; children = (); sourceTree = "<group>"; };
                L = { isa = XCConfigurationList; buildConfigurations = (A, B); };
                A = { isa = XCBuildConfiguration; name = Debug; buildSettings = {}; };
                B = { isa = XCBuildConfiguration; name = Release; buildSettings = {}; };
            }; rootObject = P; }"#,
        )
        .unwrap();
        let description = read(&project, None, &Scope::default()).unwrap();
        let project = projects(&description.objects).into_values().next().unwrap();
        assert_eq!(project["defaultConfigurationName"], "Release");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_signature_changes_with_the_contents() {
        let sign = |name: &str| add(&mut Vec::new(), "target", json!({ "name": name }));
        assert_eq!(sign("a"), sign("a"));
        assert_ne!(sign("a"), sign("b"));

        let mut objects = Vec::new();
        let target = add(&mut objects, "target", json!({ "name": "a" }));
        let project = add(&mut objects, "project", json!({ "targets": [target] }));
        add(&mut objects, "workspace", json!({ "projects": [project] }));
        let mut objects = json!(objects);
        let before = objects.clone();
        sign_again(&mut objects);
        assert_eq!(objects, before);
        objects[0]["contents"]["name"] = json!("b");
        sign_again(&mut objects);
        assert_eq!(objects[0]["signature"], sign("b"));
        assert_eq!(objects[1]["contents"]["targets"][0], sign("b"));
        assert_ne!(objects[1]["signature"], before[1]["signature"]);
        assert_eq!(
            objects[2]["contents"]["projects"][0],
            objects[1]["signature"]
        );
        assert_ne!(objects[2]["signature"], before[2]["signature"]);
    }
}
