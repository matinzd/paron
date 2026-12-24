//! Projects as the input of Swift Build, the open source engine of Xcode.
//!
//! Swift Build does not read an `.xcodeproj`. Its input is a list of objects in JSON (the
//! "project interchange format"): one workspace, its projects and their targets. They say
//! what the project file says, so the settings, the rules and the order of the build stay
//! the work of Swift Build. `xcodebuild -dumpPIF` writes the same list on a Mac, and the
//! tests compare this one with it.
//!
//! This is for a trial of that engine. Nothing in a normal build uses it. It does not know
//! Swift packages, and stops with an error for a project that has them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::Scope;
use crate::filetype::{self, Rule};
use crate::formats::plist::Plist;
use crate::formats::xml::Element;
use crate::pbxproj::{
    PbxObject, PbxProject, is_swift_package, list_folder, plist_to_setting_string, settings_of,
    strings_of,
};

/// A project of the workspace.
#[derive(Debug)]
pub struct Member {
    pub project: PbxProject,
    /// The `.xcodeproj`.
    pub path: PathBuf,
    /// The folder that holds it.
    pub base_dir: PathBuf,
}

/// The objects of the project or workspace at `path`.
pub fn read(path: &Path) -> Result<Value, String> {
    let path = std::path::absolute(path).map_err(|error| error.to_string())?;
    let paths = if path.extension().is_some_and(|it| it == "xcworkspace") {
        projects_of(&path)?
    } else {
        vec![path.clone()]
    };
    let mut members = Vec::new();
    for path in paths {
        let (project, base_dir) = crate::xcproj::open(&path)?;
        members.push(Member {
            project,
            path,
            base_dir,
        });
    }
    workspace(&path, &members)
}

/// The projects that a workspace lists.
fn projects_of(workspace: &Path) -> Result<Vec<PathBuf>, String> {
    let file = workspace.join("contents.xcworkspacedata");
    let bytes = std::fs::read_to_string(&file)
        .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
    let root = crate::formats::xml::parse(&bytes)
        .map_err(|error| format!("cannot parse {}: {error}", file.display()))?;
    let mut projects = Vec::new();
    let folder = workspace.parent().unwrap_or(Path::new("/"));
    add_projects(&root, folder, folder, &mut projects)?;
    Ok(projects)
}

fn add_projects(
    element: &Element,
    workspace_folder: &Path,
    folder: &Path,
    projects: &mut Vec<PathBuf>,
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
            add_projects(child, workspace_folder, &path, projects)?;
        } else if path.extension().is_some_and(|it| it == "xcodeproj") {
            projects.push(path);
        } else if path.join("Package.swift").is_file() {
            return Err(format!(
                "{}: Swift packages are not supported",
                path.display()
            ));
        }
    }
    Ok(())
}

/// The objects of a workspace. `path` is the `.xcworkspace`, or the one project.
pub fn workspace(path: &Path, members: &[Member]) -> Result<Value, String> {
    let mut objects = Vec::new();
    let mut projects = Vec::new();
    for index in 0..members.len() {
        let writer = Writer { members, index };
        let mut targets = Vec::new();
        let root = writer.object(&writer.project().root_object_id)?;
        for target in writer.objects(root, "targets")? {
            targets.push(add(&mut objects, "target", writer.target(target)?));
        }
        let project = writer.root(targets)?;
        projects.push(add(&mut objects, "project", project));
    }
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
    Ok(Value::Array(objects))
}

/// Add an object and return its signature, by which the others name it. Swift Build reads
/// an object again when its signature changes.
fn add(objects: &mut Vec<Value>, kind: &str, contents: Value) -> String {
    let hash = crate::sign::sha256(contents.to_string().as_bytes());
    let hash: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    let signature = format!("{}@v11_hash={hash}", kind.to_uppercase());
    objects.push(json!({ "type": kind, "signature": signature, "contents": contents }));
    signature
}

struct Writer<'a> {
    members: &'a [Member],
    index: usize,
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

    /// The folder that the paths of the project start from.
    fn directory(&self) -> PathBuf {
        let member = &self.members[self.index];
        let root = self.project().objects.get(&self.project().root_object_id);
        match root.map(|it| text(it, "projectDirPath")).as_deref() {
            None | Some("") => member.base_dir.clone(),
            Some(folder) => member.base_dir.join(folder),
        }
    }

    fn root(&self, targets: Vec<String>) -> Result<Value, String> {
        let member = &self.members[self.index];
        let root = self.object(&self.project().root_object_id)?;
        if !root.ids("packageReferences").is_empty() {
            return Err(format!(
                "{}: Swift packages are not supported",
                member.project.name
            ));
        }
        let (configurations, default) = self.configurations(root)?;
        let main = self.object(&text(root, "mainGroup"))?;
        let mut tree = self.group(main, &mut Vec::new())?;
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
            "projectDirectory": self.directory(),
            "targets": targets,
            "groupTree": tree,
            "buildConfigurations": configurations,
            "defaultConfigurationName": default,
            "developmentRegion": root.string("developmentRegion").unwrap_or_else(|| "en".into()),
            "knownRegions": root.strings("knownRegions").unwrap_or_default(),
            "classPrefix": "",
            "appPreferencesBuildSettings": {},
        }))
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
                if source_tree(reference) == "<group>" {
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
        let default = list
            .string("defaultConfigurationName")
            .or_else(|| Some(all.first()?["name"].as_str()?.to_string()))
            .unwrap_or_default();
        Ok((all, default))
    }

    /// A group with everything in it. `above` has the groups that it is in.
    fn group(&self, group: &PbxObject, above: &mut Vec<String>) -> Result<Value, String> {
        if above.contains(&group.id) {
            return Err(format!("the group {} is in itself", group.id));
        }
        above.push(group.id.clone());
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
        }
        let children = if group.isa == "PBXFileSystemSynchronizedRootGroup" {
            self.synchronized_children(group)
        } else {
            let mut children = Vec::new();
            for child in self.objects(group, "children")? {
                match child.isa.as_str() {
                    // The products are named by the target that makes them.
                    "PBXReferenceProxy" => {}
                    "PBXFileReference" if self.maker(child).is_some() => {}
                    "PBXFileReference" => children.push(self.file(child, kind)),
                    _ => children.push(self.group(child, above)?),
                }
            }
            children
        };
        above.pop();
        if !children.is_empty() {
            value["children"] = json!(children);
        }
        Ok(value)
    }

    fn file(&self, file: &PbxObject, parent: &str) -> Value {
        let path = text(file, "path");
        let recorded = file
            .string("explicitFileType")
            .or_else(|| file.string("lastKnownFileType"))
            // CocoaPods writes this one, which Xcode does not know.
            .filter(|it| it != "sourcecode.module");
        let mut value = json!({
            "guid": self.guid(&file.id),
            "type": "file",
            "path": path,
            "sourceTree": source_tree(file),
            "fileType": recorded.unwrap_or_else(|| self.type_of(file, &path)),
        });
        if parent == "variantGroup" {
            value["regionVariantName"] = json!(text(file, "name"));
        }
        // Without a name, Swift Build finds out the encoding, or stops with an error.
        if let Some(name) = file.string("fileEncoding").as_deref().and_then(encoding) {
            value["fileTextEncoding"] = json!(name);
        }
        value
    }

    /// The type of a file that the project gives none.
    fn type_of(&self, file: &PbxObject, path: &str) -> String {
        if let Some(name) = filetype::known(Path::new(path)) {
            return name.to_string();
        }
        let paths = self.project().resolve_all_file_paths(&self.directory());
        let there = paths.get(&file.id);
        let name = if there.is_some_and(|it| it.is_dir()) {
            "folder"
        } else if there.is_some_and(|it| it.is_file() && std::fs::read_to_string(it).is_ok()) {
            "text"
        } else {
            "file"
        };
        name.to_string()
    }

    /// The files of a folder that the project names as a whole.
    fn synchronized_children(&self, group: &PbxObject) -> Vec<Value> {
        let mut children = Vec::new();
        let mut localised: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for file in self.synchronized_files(group) {
            let mut value = json!({
                "guid": self.guid(&format!("{}/{}", group.id, file.path)),
                "type": "file",
                "path": file.path,
                "sourceTree": "<group>",
                "fileType": file.file_type,
            });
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
        children
    }

    fn synchronized_files(&self, group: &PbxObject) -> Vec<FolderFile> {
        let paths = self.project().resolve_all_file_paths(&self.directory());
        let mut whole = group.strings("explicitFolders").unwrap_or_default();
        let mut found = Vec::new();
        if let Some(folder) = paths.get(&group.id) {
            list_folder(folder, "", &whole, &mut found);
            // The targets that need a package name it.
            found.retain(|it| !is_swift_package(&folder.join(it)));
            // A link to a folder is copied as it is.
            whole.extend(found.iter().filter_map(|it| {
                let path = folder.join(it);
                (path.is_symlink() && path.is_dir() && !filetype::is_package(&path))
                    .then(|| it.clone())
            }));
        }
        found
            .into_iter()
            .map(|path| FolderFile::new(path, &whole, group))
            .collect()
    }

    /// The target that makes a file, in this project or in another one.
    fn maker(&self, file: &PbxObject) -> Option<String> {
        if file.isa != "PBXReferenceProxy" {
            return Some(self.guid(&self.project().target_making(file)?.id));
        }
        let proxy = self.object(&file.string("remoteRef")?).ok()?;
        let other = self.other_project(proxy)?;
        let project = &self.members[other].project;
        let product = project.object(&proxy.string("remoteGlobalIDString")?)?;
        Some(guid(other, &project.target_making(product)?.id))
    }

    /// The project of the workspace that a proxy points into.
    fn other_project(&self, proxy: &PbxObject) -> Option<usize> {
        let portal = proxy.string("containerPortal")?;
        if portal == self.project().root_object_id {
            return Some(self.index);
        }
        let paths = self.project().resolve_all_file_paths(&self.directory());
        let path = std::fs::canonicalize(paths.get(&portal)?).ok()?;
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
        if !target.ids("packageProductDependencies").is_empty() {
            return Err(format!("{name}: Swift packages are not supported"));
        }
        let (mut configurations, default) = self.configurations(target)?;
        let folder_files = self.folder_files(target)?;
        for configuration in &mut configurations {
            for (name, folder) in &folder_files.search_paths {
                let setting = &mut configuration["buildSettings"][name];
                let before = setting.as_str().unwrap_or("$(inherited)");
                *setting = json!(format!("{before} {folder}"));
            }
        }
        let mut value = json!({
            "guid": self.guid(&target.id),
            "name": name,
            "type": kind,
            "buildConfigurations": configurations,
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
        value["buildPhases"] = json!(self.phases(target, folder_files.phases)?);
        value["buildRules"] = json!(self.rules(target)?);
        if kind == "standard" {
            value["productTypeIdentifier"] = json!(text(target, "productType"));
            // Not the name in the project file: Swift Build chooses `-lName` or a path by it.
            let scope = Scope {
                project_dir: self.directory(),
                ..Scope::default()
            };
            let settings = self
                .project()
                .resolve_settings_in(&name, &default, &scope)
                .map_err(|error| format!("{name}: {error}"))?;
            value["productReference"] = json!({
                "guid": self.guid(&format!("{}/product", target.id)),
                "type": "product",
                "name": settings.text("FULL_PRODUCT_NAME"),
            });
        }
        Ok(value)
    }

    fn dependencies(&self, target: &PbxObject) -> Result<Vec<Value>, String> {
        let mut all = Vec::new();
        for dependency in self.objects(target, "dependencies")? {
            let proxy = dependency.string("targetProxy");
            let (guid, name) = match (dependency.string("target"), proxy) {
                (Some(own), _) => (self.guid(&own), text(self.object(&own)?, "name")),
                (None, Some(proxy)) => {
                    let proxy = self.object(&proxy)?;
                    let name = text(proxy, "remoteInfo");
                    let Some(other) = self.other_project(proxy) else {
                        return Err(format!("the project of the target {name} is not here"));
                    };
                    let container = self.members[other].path.file_name().unwrap_or_default();
                    (
                        guid(other, &text(proxy, "remoteGlobalIDString")),
                        format!("{name} (from {})", container.to_string_lossy()),
                    )
                }
                (None, None) => return Err("Swift packages are not supported".to_string()),
            };
            let mut value = json!({ "guid": guid, "name": name });
            add_platforms(&mut value, dependency);
            all.push(value);
        }
        Ok(all)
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
                "inputFileListPaths": rule.strings("inputFileListPaths").unwrap_or_default(),
                "outputFilePaths": rule.strings("outputFiles").unwrap_or_default(),
                "outputFileListPaths": rule.strings("outputFileListPaths").unwrap_or_default(),
                "runOncePerArchitecture": flag(text(rule, "runOncePerArchitecture") != "0"),
            });
            for (key, name) in [
                ("filePatterns", "filePatterns"),
                ("script", "scriptContents"),
            ] {
                if let Some(text) = rule.string(key) {
                    value[name] = json!(text);
                }
            }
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
            for file in self.objects(phase, "files")? {
                files.extend(self.build_file(file)?);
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

    /// A file of a phase, or nothing when the project has lost what it names.
    fn build_file(&self, file: &PbxObject) -> Result<Option<Value>, String> {
        if file.string("productRef").is_some() {
            return Err("Swift packages are not supported".to_string());
        }
        let reference = file.string("fileRef").and_then(|id| self.object(&id).ok());
        let Some(reference) = reference else {
            return Ok(None);
        };
        let mut value = json!({ "guid": self.guid(&file.id) });
        match self.maker(reference) {
            Some(target) => value["targetReference"] = json!(target),
            None if reference.isa == "PBXReferenceProxy" => {
                let path = text(reference, "path");
                return Err(format!("the project that makes {path} is not here"));
            }
            None => value["fileReference"] = json!(self.guid(&reference.id)),
        }
        let options = settings_of(file, "COMPILER_FLAGS").join(" ");
        if !options.is_empty() {
            value["additionalCompilerOptions"] = json!(options);
        }
        add_attributes(&mut value, &settings_of(file, "ATTRIBUTES"))?;
        let tags = settings_of(file, "ASSET_TAGS");
        if !tags.is_empty() {
            value["assetTags"] = json!(tags);
        }
        add_platforms(&mut value, file);
        Ok(Some(value))
    }

    /// The files that a target has from folders, by the phase that they belong in.
    fn folder_files(&self, target: &PbxObject) -> Result<FolderFiles, String> {
        let own = target.ids("fileSystemSynchronizedGroups");
        let mut all = FolderFiles::default();
        let directory = self.directory();
        let paths = self.project().resolve_all_file_paths(&directory);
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
            // A localised file is in the target once, with all its languages.
            let mut seen = Vec::new();
            for file in self.synchronized_files(group) {
                let is_exception =
                    exceptions.contains(&file.path) || exceptions.contains(&file.member);
                let phase = match filetype::rule(&file.file_type) {
                    Rule::Compile(_) | Rule::Missing(_) | Rule::Unknown => "sources",
                    Rule::Process | Rule::Copy => "resources",
                    Rule::Link => "frameworks",
                    Rule::Nothing => "headers",
                };
                if is_own == is_exception || seen.contains(&file.member) {
                    continue;
                }
                let of_file = |table: &str| match set?.get(table)? {
                    Plist::Dict(table) => table.get(&file.path).map(strings_of),
                    _ => None,
                };
                let lists = |table: &str| {
                    set.and_then(|set| set.strings(table))
                        .is_some_and(|files| files.contains(&file.path))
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
                if let Some(attributes) = of_file("attributesByRelativePath") {
                    add_attributes(&mut value, &attributes)?;
                }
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
                if let (Some(setting), Some(folder)) = (setting, paths.get(&group.id)) {
                    let file = folder.join(&file.path);
                    let folder = file.parent().unwrap_or(folder);
                    let folder = folder.strip_prefix(&directory).unwrap_or(folder);
                    let path = Path::new("$(PROJECT_DIR)").join(folder);
                    let path = (setting, escaped(&path.to_string_lossy()));
                    if !all.search_paths.contains(&path) {
                        all.search_paths.push(path);
                    }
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
    /// A setting, and the folder that Xcode adds to it.
    search_paths: Vec<(&'static str, String)>,
}

/// How a project names all languages of a file together.
const LOCALIZED: &str = "/Localized: ";

/// A file of a synchronized folder.
struct FolderFile {
    /// Relative to the folder.
    path: String,
    file_type: String,
    language: Option<String>,
    /// What a target has: the path, or the name for all languages of the file.
    member: String,
}

impl FolderFile {
    fn new(path: String, whole: &[String], group: &PbxObject) -> Self {
        let explicit = match group.get("explicitFileTypes") {
            Some(Plist::Dict(table)) => table.get(&path).and_then(Plist::as_str_value),
            _ => None,
        };
        let file_type = match explicit {
            Some(name) => name,
            None if whole.contains(&path) => "folder",
            None => filetype::type_of(Path::new(&path)),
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
    Ok(match text(phase, "dstSubfolderSpec").as_str() {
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
            return Err(format!(
                "a copy to the folder number {other} is not supported"
            ));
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
    value["scriptContents"] = json!(text(phase, "shellScript"));
    value["originalObjectID"] = json!(phase.id);
    value["inputFilePaths"] = list("inputPaths");
    value["inputFileListPaths"] = list("inputFileListPaths");
    value["outputFilePaths"] = list("outputPaths");
    value["outputFileListPaths"] = list("outputFileListPaths");
    value["emitEnvironment"] = flag(text(phase, "showEnvVarsInLog") != "0");
    value["alwaysOutOfDate"] = flag(text(phase, "alwaysOutOfDate") == "1");
    value["alwaysRunForInstallHdrs"] = flag(text(phase, "alwaysRunForInstallHdrs") == "1");
    value["sandboxingOverride"] = json!("basedOnBuildSetting");
    if let Some(file) = phase.string("dependencyFile") {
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

fn add_attributes(value: &mut Value, attributes: &[String]) -> Result<(), String> {
    for attribute in attributes {
        match attribute.as_str() {
            "CodeSignOnCopy" => value["codeSignOnCopy"] = flag(true),
            "RemoveHeadersOnCopy" => value["removeHeadersOnCopy"] = flag(true),
            "Weak" => value["shouldLinkWeakly"] = flag(true),
            "Public" => value["headerVisibility"] = json!("public"),
            "Private" => value["headerVisibility"] = json!("private"),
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
    const FOR_XCODE: &[&str] = &["provisioningSourceData", "predominantSourceCodeLanguage"];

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
        let mut files = paron.as_array().unwrap().clone();
        files.sort_by_key(|file| {
            xcode.as_array().unwrap().iter().position(|it| {
                let name = it["fileReference"].as_str().and_then(|it| names.get(it));
                name.is_some_and(|it| file["fileReference"] == **it)
            })
        });
        json!(files)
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

    /// How the objects of a fixture differ from the ones of `xcodebuild -dumpPIF`.
    fn differences(folder: &str, container: &str) -> Vec<String> {
        let folder = fixture(folder);
        let text = std::fs::read_to_string(folder.join("xcode.pif.json")).unwrap();
        let text = text.replace("$ROOT", folder.to_str().unwrap());
        let xcode = projects(&serde_json::from_str(&text).unwrap());
        let paron = projects(&read(&folder.join(container)).unwrap());
        assert!(xcode.keys().eq(paron.keys()), "{:?}", paron.keys());
        let (mut names, mut found) = (Names::new(), Vec::new());
        for (path, project) in &xcode {
            compare(project, &paron[path], "", &mut names, &mut found);
        }
        found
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
        let list = read(&project).unwrap();
        assert!(list.to_string().contains("only.m"), "{list}");
        assert!(!list.to_string().contains("Package"), "{list}");
        assert!(list.to_string().contains("Named.app"), "{list}");
        let described = projects(&list).into_values().next().unwrap();
        assert_eq!(described["projectDirectory"], json!(below));
    }

    #[test]
    fn a_device_is_not_opened_to_find_its_type() {
        let file = r#""path" = "gone.weird"; "sourceTree" = "<group>""#;
        let device = r#""path" = "/dev/null"; "sourceTree" = "<absolute>""#;
        let list = read(&changed("paron_pif_device", file, device)).unwrap();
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
        let list = read(&changed("paron_pif_lost", main, &in_folder)).unwrap();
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
        read(&project).unwrap();

        let file = project.join("project.pbxproj");
        let text = std::fs::read_to_string(&file).unwrap();
        let whole = r#""explicitFolders" = ("Conf", )"#;
        let text = text.replace(r#""explicitFolders" = ()"#, whole);
        std::fs::write(&file, text).unwrap();
        let error = read(&project).unwrap_err();
        assert!(error.contains("Conf/x.xcconfig"), "{error}");
    }

    #[test]
    fn a_group_in_itself_is_an_error() {
        let child = r#""children" = ("000000000000000000000015", "#;
        let itself = r#""children" = ("00000000000000000000000B", "#;
        let error = read(&changed("paron_pif_cycle", child, itself)).unwrap_err();
        assert!(error.contains("is in itself"), "{error}");
    }

    #[test]
    fn a_workspace_joins_the_targets_of_its_projects() {
        let found = differences("SwiftBuild/TwoProjects", "TwoProjects.xcworkspace");
        assert_eq!(found, [""; 0]);
    }

    #[test]
    fn a_target_of_a_project_that_is_not_here_is_an_error() {
        let project = fixture("SwiftBuild/TwoProjects/TwoProjects.xcodeproj");
        let error = read(&project).unwrap_err();
        assert!(error.contains("Words"), "{error}");
    }

    #[test]
    fn a_package_in_a_workspace_is_an_error() {
        let folder = std::env::temp_dir().join("paron_pif_package");
        let workspace = folder.join("App.xcworkspace");
        for path in [&workspace, &folder.join("Kit")] {
            std::fs::create_dir_all(path).unwrap();
        }
        std::fs::write(folder.join("Kit/Package.swift"), "").unwrap();
        let list = r#"<Workspace version="1.0"><FileRef location="group:Kit"/></Workspace>"#;
        std::fs::write(workspace.join("contents.xcworkspacedata"), list).unwrap();
        let error = read(&workspace).unwrap_err();
        assert!(error.contains("Swift packages"), "{error}");
    }

    #[test]
    fn the_signature_changes_with_the_contents() {
        let sign = |name: &str| add(&mut Vec::new(), "target", json!({ "name": name }));
        assert_eq!(sign("a"), sign("a"));
        assert_ne!(sign("a"), sign("b"));
    }
}
