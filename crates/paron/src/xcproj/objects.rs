//! From the document of a `project.xcproj` to the objects of a `project.pbxproj`.
//!
//! The two formats say the same in another way. The older one is a flat table of objects
//! that name each other by id. The newer one is a tree, in which things have names: a file
//! says that it is in `App/compile-sources`, and a configuration names its settings file by
//! the groups that lead to it. The rules here are the ones of Xcode 27.2, found with
//! `xcodebuild -convert-project`, and Apple describes the keys in
//! <https://github.com/apple/xcode-project-format>.

use std::collections::{BTreeMap, BTreeSet};

use crate::formats::json::Json;
use crate::formats::plist::{Plist, PlistDict};
use crate::pbxproj::{PbxObject, PbxProject};
use crate::settings::matches_pattern;

use super::place::{Keys, Place};

type Fields = Vec<(String, Plist)>;

/// The kinds of phases, and the objects for them.
const PHASES: &[(&str, &str)] = &[
    ("apple-script", "PBXAppleScriptBuildPhase"),
    ("compile-sources", "PBXSourcesBuildPhase"),
    ("copy", COPY),
    ("frameworks", "PBXFrameworksBuildPhase"),
    ("headers", "PBXHeadersBuildPhase"),
    ("java-archive", "PBXJavaArchiveBuildPhase"),
    ("resources", "PBXResourcesBuildPhase"),
    ("rez", "PBXRezBuildPhase"),
    ("script", SCRIPT),
];
const COPY: &str = "PBXCopyFilesBuildPhase";
const SCRIPT: &str = "PBXShellScriptBuildPhase";

/// What can be in the tree of files.
const REFERENCES: &[(&str, &str)] = &[
    ("file-reference", FILE),
    ("folder", FOLDER),
    ("group", "PBXGroup"),
    ("variant-group", VARIANTS),
    ("version-group", VERSIONS),
];
const FILE: &str = "PBXFileReference";
const FOLDER: &str = "PBXFileSystemSynchronizedRootGroup";
const VARIANTS: &str = "PBXVariantGroup";
const VERSIONS: &str = "XCVersionGroup";

/// The folders of an app that a copy phase can fill.
const COPY_FOLDERS: &[(&str, &str)] = &[
    ("apple-scripts-directory", "AppleScripts"),
    ("build-products-directory", "Product"),
    ("contents-directory", "Contents"),
    ("executables-directory", "Executables"),
    ("frameworks-directory", "Frameworks"),
    ("headers-directory", "Headers"),
    ("info-plist-file", "InfoPlist"),
    ("java-directory", "Java"),
    ("main-executable-file", "MainExecutable"),
    ("package-info-file", "PkgInfo"),
    ("plugins-directory", "PlugIns"),
    ("private-headers-directory", "PrivateHeaders"),
    ("resources-directory", "Resources"),
    ("root", "Wrapper"),
    ("shallow-main-executable-file", "MainExecutableShallow"),
    ("shared-frameworks-directory", "SharedFrameworks"),
    ("shared-support-directory", "SharedSupport"),
];

/// The words for a key, and what the older format has for each one.
type Words = &'static [(&'static str, &'static [&'static str])];

/// The attributes of a file in a phase.
const ATTRIBUTES: &[(&str, Words)] = &[
    (
        "header-role",
        &[("public", &["Public"]), ("private", &["Private"])],
    ),
    (
        "mach-interface-generation",
        &[
            ("client", &["Client"]),
            ("server", &["Server"]),
            ("both", &["Client", "Server"]),
        ],
    ),
    (
        "code-generation",
        &[("default", &[]), ("skip", &["no_codegen"])],
    ),
    (
        "code-generation-visibility",
        &[
            ("public", &["codegen"]),
            ("private", &["private_codegen"]),
            ("project", &["project_codegen"]),
        ],
    ),
    (
        "header-preservation",
        &[("keep", &[]), ("remove-on-copy", &["RemoveHeadersOnCopy"])],
    ),
];

/// The attributes that are there or not.
const ATTRIBUTE_FLAGS: &[(&str, &str)] = &[
    ("is-weak", "Weak"),
    ("code-sign-on-copy", "CodeSignOnCopy"),
    ("decompress", "--decompress"),
];

/// The names of the text encodings, and the numbers of `NSStringEncoding`.
const ENCODINGS: &[(&str, &str)] = &[
    ("ascii", "1"),
    ("nextstep", "2"),
    ("japanese-euc", "3"),
    ("utf8", "4"),
    ("iso-latin-1", "5"),
    ("symbol", "6"),
    ("non-lossy-ascii", "7"),
    ("shift-jis", "8"),
    ("iso-latin-2", "9"),
    ("unicode", "10"),
    ("utf16", "10"),
    ("windows-code-page-1251", "11"),
    ("windows-code-page-1252", "12"),
    ("windows-code-page-1253", "13"),
    ("windows-code-page-1254", "14"),
    ("windows-code-page-1250", "15"),
    ("iso-2022-jp", "21"),
    ("macos-roman", "30"),
    ("utf16-big-endian", "2415919360"),
    ("utf16-little-endian", "2483028224"),
    ("utf32", "2348810496"),
    ("utf32-big-endian", "2550137088"),
    ("utf32-little-endian", "2617245952"),
];

/// Read the project of a document.
pub(super) fn project(document: &Json) -> Result<PbxProject, String> {
    let mut translator = Translator::default();
    let root_object_id = Place::root(document).read(|keys| translator.project(keys))?;
    Ok(PbxProject {
        root_object_id,
        objects: translator.objects,
        name: String::new(),
    })
}

#[derive(Default)]
struct Translator<'a> {
    objects: BTreeMap<String, PbxObject>,
    /// The tree of files. The first one is the project itself.
    nodes: Vec<Node>,
    /// The other projects in the tree.
    projects: Vec<String>,
    configurations: Vec<Configuration<'a>>,
    default_configuration: String,
    /// The packages, by their short name.
    packages: Vec<(String, String)>,
    /// The products of packages, by target, name and package.
    products: BTreeMap<String, String>,
    /// The targets, by name.
    targets: BTreeMap<String, String>,
    phases: Vec<Phase>,
    /// What waits until all phases are there.
    members: Vec<Member<'a>>,
    folders: Vec<FolderMembers<'a>>,
}

/// Something in the tree of files, by the name that Xcode shows.
struct Node {
    id: String,
    name: String,
    parent: usize,
    children: Vec<usize>,
}

#[derive(Clone)]
struct Configuration<'a> {
    name: String,
    id: Option<String>,
    file: Option<Place<'a>>,
}

struct Phase {
    target: String,
    kind: &'static str,
    name: Option<String>,
    id: String,
    /// The name and the id of each build file.
    files: Vec<(String, String)>,
}

/// A file or product that is in a phase.
struct Member<'a> {
    /// The phase, or an object that names it.
    place: Place<'a>,
    /// The target, where the place does not name one.
    target: Option<String>,
    /// `fileRef` or `productRef`, and the id for it.
    reference: (&'static str, String),
    name: String,
}

/// The targets that have files of a folder.
struct FolderMembers<'a> {
    id: String,
    targets: Vec<Place<'a>>,
    exceptions: Vec<Place<'a>>,
}

/// Get text from the file into fields of an object: the key in the file, and the field.
fn copy_texts(
    fields: &mut Fields,
    keys: &mut Keys<'_>,
    names: &[(&str, &str)],
) -> Result<(), String> {
    for (key, field) in names {
        if let Some(text) = keys.text(key)? {
            set(fields, field, text);
        }
    }
    Ok(())
}

/// The same for lists of texts.
fn copy_lists(
    fields: &mut Fields,
    keys: &mut Keys<'_>,
    names: &[(&str, &str)],
) -> Result<(), String> {
    for (key, field) in names {
        let texts = keys.texts(key)?;
        if !texts.is_empty() {
            set(fields, field, texts);
        }
    }
    Ok(())
}

fn set(fields: &mut Fields, name: &str, value: impl Into<Plist>) {
    fields.push((name.to_string(), value.into()));
}

/// A phase that only an install runs.
fn copy_scope(fields: &mut Fields, keys: &mut Keys<'_>) -> Result<(), String> {
    if let Some(scope) = keys.take("scope")
        && scope.choice(&[("always", false), ("install", true)])?
    {
        set(fields, "runOnlyForDeploymentPostprocessing", "1");
    }
    Ok(())
}

fn copy_platforms(fields: &mut Fields, keys: &mut Keys<'_>) -> Result<(), String> {
    let platforms = sorted(keys.texts("platforms")?);
    if !platforms.is_empty() {
        set(fields, "platformFilters", platforms);
    }
    Ok(())
}

/// Platforms and tags are sets, which Xcode has in the order of their names.
fn sorted(mut texts: Vec<String>) -> Vec<String> {
    texts.sort();
    texts.dedup();
    texts
}

/// The last part of a path.
fn last(path: &str) -> &str {
    let path = path.trim_end_matches('/');
    path.rsplit('/').next().unwrap_or(path)
}

/// The path of a file, and what it starts from: `sourceTree` in the older format.
fn location(place: &Place<'_>) -> Result<(String, String), String> {
    let text = place.text()?;
    let wrong = || place.error(&format!("\"{text}\" is not a path that Xcode writes"));
    if text.starts_with('~') {
        return Err(wrong());
    }
    if text.starts_with('/') {
        return Ok(("<absolute>".to_string(), text.to_string()));
    }
    let Some(rest) = text.strip_prefix('<') else {
        return Ok(("<group>".to_string(), unescaped(text, None).0));
    };
    let (tree, path) = if let Some(rest) = rest.strip_prefix("USER:") {
        let (name, rest) = unescaped(rest, Some('>'));
        (name, rest.strip_prefix('/').ok_or_else(wrong)?)
    } else {
        let (name, path) = rest.split_once(">/").ok_or_else(wrong)?;
        let tree = match name {
            "PROJECT" => "SOURCE_ROOT",
            "DEVELOPER" => "DEVELOPER_DIR",
            "PRODUCTS" => "BUILT_PRODUCTS_DIR",
            "SDK" => "SDKROOT",
            _ => return Err(wrong()),
        };
        (tree.to_string(), path)
    };
    Ok((tree, path.to_string()))
}

/// The text up to `end`, where a backslash takes away the meaning of the next character, and
/// what comes after it.
fn unescaped(text: &str, end: Option<char>) -> (String, &str) {
    let mut out = String::new();
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        match character {
            '\\' => out.extend(characters.next()),
            _ if Some(character) == end => return (out, characters.as_str()),
            _ => out.push(character),
        }
    }
    (out, "")
}

/// The names in a path through the tree of files, or an id. No name is the group above.
enum Reference<'a> {
    Id(&'a str),
    Names(Vec<Option<&'a str>>),
}

fn reference<'a>(place: &Place<'a>) -> Result<Reference<'a>, String> {
    let name = |text: &'a str| match text {
        "." => None,
        ".." => Some(None),
        _ => Some(Some(text)),
    };
    if !place.is_list() {
        let text = place.text()?;
        return Ok(match text.strip_prefix("id:") {
            Some(id) => Reference::Id(id),
            None => Reference::Names(text.split('/').filter_map(name).collect()),
        });
    }
    let mut names = Vec::new();
    for part in place.list()? {
        if part.is_object() {
            // A name with a slash.
            names.push(Some(part.read(|keys| keys.need("name")?.text())?));
        } else {
            names.extend(name(part.text()?));
        }
    }
    Ok(Reference::Names(names))
}

/// The name of a setting without its condition for a configuration, and the pattern in that
/// condition.
fn without_configuration(setting: &str) -> (String, Option<&str>) {
    let parts = setting.split_once("[config=");
    let parts = parts.and_then(|(before, rest)| Some((before, rest.split_once(']')?)));
    match parts {
        Some((before, (pattern, after))) => (format!("{before}{after}"), Some(pattern)),
        None => (setting.to_string(), None),
    }
}

/// The settings of one configuration. The file has those of all configurations together, as
/// `NAME[config=Debug]`.
fn settings_of(configuration: &str, all: &[(&str, Place<'_>)]) -> Result<Fields, String> {
    let mut found: BTreeMap<String, ((bool, usize), &Place<'_>)> = BTreeMap::new();
    for (setting, value) in all {
        let (name, pattern) = without_configuration(setting);
        if name.contains("[config=") {
            return Err(value.error("a setting can have one condition for the configuration"));
        }
        if pattern.is_some_and(|it| !matches_pattern(it, configuration)) {
            continue;
        }
        // Xcode takes the entry that says the least about the configuration.
        let rank = pattern.map_or((false, 0), |it| {
            let is_exact = !it.contains(['*', '?']);
            (is_exact, 1 + it.chars().filter(|it| *it != '*').count())
        });
        match found.get(&name) {
            Some((other, place)) if *other == rank => {
                let message =
                    format!("two entries set {name} for the configuration {configuration}");
                return Err(place.error(&message));
            }
            Some((other, _)) if *other < rank => {}
            _ => {
                found.insert(name, (rank, value));
            }
        }
    }
    let settings = found.into_iter().map(|(name, (_, place))| {
        let value = if place.is_list() {
            place.texts()?.into()
        } else {
            place.text()?.into()
        };
        Ok((name, value))
    });
    settings.collect()
}

fn attributes(keys: &mut Keys<'_>) -> Result<Vec<String>, String> {
    let mut all = Vec::new();
    for (key, choices) in ATTRIBUTES {
        if let Some(value) = keys.take(key) {
            all.extend(value.choice(choices)?.iter().map(|it| it.to_string()));
        }
    }
    for (key, name) in ATTRIBUTE_FLAGS {
        if keys.flag(key)? {
            all.push(name.to_string());
        }
    }
    Ok(all)
}

/// The version of a package.
fn requirement(place: &Place<'_>) -> Result<Fields, String> {
    place.read(|keys| {
        let kinds = [
            ("revision", "revision", "revision"),
            ("branch", "branch", "branch"),
            ("version", "exactVersion", "version"),
            (
                "up-to-next-minor-version",
                "upToNextMinorVersion",
                "minimumVersion",
            ),
            (
                "up-to-next-major-version",
                "upToNextMajorVersion",
                "minimumVersion",
            ),
        ];
        let mut fields = Fields::new();
        for (key, kind, field) in kinds {
            if let Some(text) = keys.text(key)? {
                set(&mut fields, "kind", kind);
                set(&mut fields, field, text);
                return Ok(fields);
            }
        }
        set(&mut fields, "kind", "versionRange");
        let (minimum, maximum) = match keys.take("version-range") {
            Some(range) => {
                let ends = range.text()?.split_once("..<");
                ends.ok_or_else(|| range.error("a range has to be as 1.0..<2.0"))?
            }
            None => (
                keys.need("version-range-min")?.text()?,
                keys.need("version-range-max")?.text()?,
            ),
        };
        set(&mut fields, "minimumVersion", minimum);
        set(&mut fields, "maximumVersion", maximum);
        Ok(fields)
    })
}

impl<'a> Translator<'a> {
    /// Add an object and return its id. The file has an id only for some of them. The other
    /// ones get one that stays the same while `name` does, because Swift Build knows them by
    /// it in the next build.
    fn add(
        &mut self,
        isa: &str,
        id: Option<String>,
        name: &str,
        mut fields: Fields,
    ) -> Result<String, String> {
        let id = match id {
            Some(id) if self.objects.contains_key(&id) => {
                return Err(format!("the id {id} is there twice"));
            }
            Some(id) => id,
            None => {
                let mut count = 0;
                loop {
                    let hash = crate::sign::sha256(format!("{isa}\n{name}\n{count}").as_bytes());
                    let id = hash[..12].iter().map(|it| format!("{it:02X}")).collect();
                    if !self.objects.contains_key(&id) {
                        break id;
                    }
                    count += 1;
                }
            }
        };
        set(&mut fields, "isa", isa);
        let object = PbxObject {
            id: id.clone(),
            isa: isa.to_string(),
            fields: PlistDict::from_entries(fields),
        };
        self.objects.insert(id.clone(), object);
        Ok(id)
    }

    /// Give an object that is there one more field.
    fn extend(&mut self, id: &str, name: &str, value: impl Into<Plist>) {
        if let Some(object) = self.objects.get_mut(id) {
            object.fields.insert(name, value.into());
        }
    }

    fn project(&mut self, keys: &mut Keys<'a>) -> Result<String, String> {
        let capabilities = keys.texts("required-capabilities")?;
        if !capabilities.is_empty() {
            let capabilities = capabilities.join(", ");
            return Err(format!(
                "the project needs a version of Xcode with support for {capabilities}, which paron does not have"
            ));
        }
        // What only Xcode's own windows use.
        keys.ignore(&[
            "organization",
            "build-independent-targets-in-parallel",
            "products-group",
            "last-upgrade",
            "last-swift-update",
            "last-swift-migration",
        ]);
        let mut fields = Fields::new();
        let id = keys.text("id")?;

        self.default_configuration = keys.need("default-configuration")?.text()?.to_string();
        for place in keys.need("configurations")?.list()? {
            let configuration = Self::configuration(&place)?;
            if self
                .configurations
                .iter()
                .any(|it| it.name == configuration.name)
            {
                let message = format!("the configuration {} is there twice", configuration.name);
                return Err(place.error(&message));
            }
            self.configurations.push(configuration);
        }

        if let Some(prefix) = keys.text("class-prefix")? {
            let attributes = vec![("CLASSPREFIX".to_string(), prefix.into())];
            set(&mut fields, "attributes", Plist::from(attributes));
        }

        for place in keys.list("packages")? {
            self.package(&place)?;
        }
        let packages: Vec<String> = self.packages.iter().map(|it| it.1.clone()).collect();
        set(&mut fields, "packageReferences", packages);

        let group = keys.text("root-group-debug-id")?;
        let main = self.main_group(&keys.need("files")?, group)?;
        set(&mut fields, "mainGroup", main);

        let mut regions = BTreeSet::new();
        keys.need("localizations")?.read(|keys| {
            let development = keys.need("development")?.text()?;
            set(&mut fields, "developmentRegion", development);
            regions.insert(development.to_string());
            regions.extend(keys.texts("supported")?);
            Ok(())
        })?;
        let mut regions: Vec<String> = regions.into_iter().collect();
        // The languages that only files have come after the other ones.
        let groups = self.objects.values().filter(|it| it.isa == VARIANTS);
        let files = groups.flat_map(|it| it.ids("children"));
        let more: BTreeSet<String> = files
            .filter_map(|id| self.objects.get(id)?.string("name"))
            .filter(|it| !regions.contains(it))
            .collect();
        regions.extend(more);
        set(&mut fields, "knownRegions", regions);

        for place in keys.list("imported-products")? {
            self.imported_product(&place)?;
        }
        let projects = self.projects.iter().map(|id| {
            let reference = vec![("ProjectRef".to_string(), id.as_str().into())];
            Plist::from(reference)
        });
        set(
            &mut fields,
            "projectReferences",
            Plist::Array(projects.collect()),
        );

        let mut dependencies = Vec::new();
        let mut targets = Vec::new();
        for place in keys.list("targets")? {
            let (target, needs) = place.read(|keys| self.target(keys))?;
            targets.push(target.clone());
            dependencies.push((target, needs));
        }
        set(&mut fields, "targets", targets);
        for (target, needs) in dependencies {
            self.dependencies(&target, &needs)?;
        }
        for folder in std::mem::take(&mut self.folders) {
            self.folder_members(&folder)?;
        }
        for member in std::mem::take(&mut self.members) {
            self.member(member)?;
        }
        self.fill_phases();

        let list = keys.text("configuration-list-debug-id")?;
        let settings = keys.entries("build-settings")?;
        let own = self.configurations.clone();
        let list = self.configuration_list(list, "", &own, &settings)?;
        set(&mut fields, "buildConfigurationList", list);
        self.add("PBXProject", id, "", fields)
    }

    fn configuration(place: &Place<'a>) -> Result<Configuration<'a>, String> {
        if !place.is_object() {
            return Ok(Configuration {
                name: place.text()?.to_string(),
                id: None,
                file: None,
            });
        }
        place.read(|keys| {
            Ok(Configuration {
                name: keys.need("name")?.text()?.to_string(),
                id: keys.text("id")?,
                file: keys.take("file"),
            })
        })
    }

    /// The configurations of a project, or of a target, which has the name `owner`.
    fn configuration_list(
        &mut self,
        id: Option<String>,
        owner: &str,
        configurations: &[Configuration<'a>],
        settings: &[(&str, Place<'a>)],
    ) -> Result<String, String> {
        let mut ids = Vec::new();
        for configuration in configurations {
            let name = &configuration.name;
            let mut fields = Fields::new();
            set(&mut fields, "name", name.as_str());
            let own = settings_of(name, settings)?;
            set(&mut fields, "buildSettings", own);
            match &configuration.file {
                Some(file) if file.is_object() => file.read(|keys| {
                    let folder = self.find(&keys.need("anchor")?)?;
                    let path = keys.need("relative-path")?;
                    let Reference::Names(names) = reference(&path)? else {
                        return Err(path.error("this has to be a path"));
                    };
                    let names = names.into_iter().map(|it| it.unwrap_or(".."));
                    let path = names.collect::<Vec<_>>().join("/");
                    set(&mut fields, "baseConfigurationReferenceAnchor", folder);
                    set(&mut fields, "baseConfigurationReferenceRelativePath", path);
                    Ok(())
                })?,
                Some(file) => {
                    set(&mut fields, "baseConfigurationReference", self.find(file)?);
                }
                None => {}
            }
            let place = format!("{owner}/{name}");
            let id = configuration.id.clone();
            ids.push(self.add("XCBuildConfiguration", id, &place, fields)?);
        }
        let mut fields = Fields::new();
        set(&mut fields, "buildConfigurations", ids);
        let default = self.default_configuration.as_str();
        set(&mut fields, "defaultConfigurationName", default);
        self.add("XCConfigurationList", id, owner, fields)
    }

    fn package(&mut self, place: &Place<'a>) -> Result<(), String> {
        place.read(|keys| {
            let mut fields = Fields::new();
            let is_local = keys
                .need("kind")?
                .choice(&[("local", true), ("remote", false)])?;
            let (isa, key, field) = if is_local {
                ("XCLocalSwiftPackageReference", "path", "relativePath")
            } else {
                if let Some(version) = keys.take("version") {
                    set(&mut fields, "requirement", requirement(&version)?);
                }
                (
                    "XCRemoteSwiftPackageReference",
                    "repository",
                    "repositoryURL",
                )
            };
            let location = keys.need(key)?.text()?;
            set(&mut fields, field, location);
            copy_lists(&mut fields, keys, &[("traits", "traits")])?;
            let name = last(location);
            let name = name.strip_suffix(".git").unwrap_or(name).to_string();
            let id = self.add(isa, None, location, fields)?;
            self.packages.push((name, id));
            Ok(())
        })
    }

    fn main_group(&mut self, files: &Place<'a>, id: Option<String>) -> Result<String, String> {
        self.nodes.push(Node {
            id: String::new(),
            name: String::new(),
            parent: 0,
            children: Vec::new(),
        });
        let children = self.children(&files.list()?, 0, "", "PBXGroup")?;
        let mut fields = Fields::new();
        set(&mut fields, "sourceTree", "<group>");
        set(&mut fields, "children", children);
        let id = self.add("PBXGroup", id, "", fields)?;
        self.nodes[0].id.clone_from(&id);
        Ok(id)
    }

    fn children(
        &mut self,
        places: &[Place<'a>],
        parent: usize,
        above: &str,
        group: &str,
    ) -> Result<Vec<String>, String> {
        let places = places.iter();
        places
            .map(|it| it.read(|keys| self.reference(keys, parent, above, group)))
            .collect()
    }

    /// Something in the tree of files. `above` has the names of the groups that it is in, and
    /// `group` is the kind of the last one.
    fn reference(
        &mut self,
        keys: &mut Keys<'a>,
        parent: usize,
        above: &str,
        group: &str,
    ) -> Result<String, String> {
        let isa = match keys.take("kind") {
            Some(kind) => kind.choice(REFERENCES)?,
            None => FILE,
        };
        if isa != FILE && [VARIANTS, VERSIONS].contains(&group) {
            return Err(keys.error("this group can only have files"));
        }
        // Whether Xcode finds the file when a user searches.
        keys.ignore(&["index"]);
        let id = keys.text("id")?;
        let mut fields = Fields::new();
        let (tree, path) = match keys.take("path") {
            Some(path) => location(&path)?,
            None => ("<group>".to_string(), String::new()),
        };
        let mut name = last(&path).to_string();
        if [FILE, FOLDER].contains(&isa) {
            if path.is_empty() {
                return Err(keys.error("there is no \"path\""));
            }
        } else if let Some(own) = keys.text("name")? {
            name = own;
        }
        let mut parts = path.split('/');
        let language = parts.find_map(|it| it.strip_suffix(".lproj"));
        match language.filter(|_| group == VARIANTS) {
            Some(language) => set(&mut fields, "name", language),
            None if group != VARIANTS && name != path => set(&mut fields, "name", name.as_str()),
            None => {}
        }
        set(&mut fields, "sourceTree", tree);
        if !path.is_empty() {
            set(&mut fields, "path", path.as_str());
        }

        let place = format!("{above}/{name}");
        let node = self.nodes.len();
        self.nodes[parent].children.push(node);
        self.nodes.push(Node {
            id: String::new(),
            name: name.clone(),
            parent,
            children: Vec::new(),
        });
        match isa {
            FILE => {
                let names = [
                    ("type", "explicitFileType"),
                    ("signature", "expectedSignature"),
                ];
                copy_texts(&mut fields, keys, &names)?;
                keys.ignore(&["line-ending"]);
                if let Some(encoding) = keys.take("encoding") {
                    let number = encoding.number();
                    let number = number.map_or_else(|| encoding.choice(ENCODINGS), Ok)?;
                    set(&mut fields, "fileEncoding", number);
                }
            }
            FOLDER => {
                let mut types = Fields::new();
                for (file, name) in keys.entries("file-types")? {
                    set(&mut types, file, name.text()?);
                }
                set(&mut fields, "explicitFileTypes", types);
                copy_lists(&mut fields, keys, &[("opaque-folders", "explicitFolders")])?;
            }
            _ => {
                let children = keys.list("children")?;
                let children = self.children(&children, node, &place, isa)?;
                set(&mut fields, "children", children);
                if isa == VERSIONS {
                    copy_texts(&mut fields, keys, &[("type", "versionGroupType")])?;
                    if let Some(current) = keys.take("current-version") {
                        let current = self.find_from(node, &current)?;
                        set(&mut fields, "currentVersion", current);
                    }
                }
            }
        }
        let id = self.add(isa, id, &place, fields)?;
        self.nodes[node].id.clone_from(&id);
        if isa == FILE && name.ends_with(".xcodeproj") {
            self.projects.push(id.clone());
        }
        if isa == FOLDER {
            self.folders.push(FolderMembers {
                id: id.clone(),
                targets: keys.list("target-membership")?,
                exceptions: keys.list("membership-exceptions")?,
            });
        } else if isa != "PBXGroup" {
            self.members(keys, "fileRef", &id, &name)?;
        }
        Ok(id)
    }

    /// Remember the phases that have a file.
    fn members(
        &mut self,
        keys: &mut Keys<'a>,
        field: &'static str,
        id: &str,
        name: &str,
    ) -> Result<(), String> {
        for place in keys.list("target-membership")? {
            self.members.push(Member {
                place,
                target: None,
                reference: (field, id.to_string()),
                name: name.to_string(),
            });
        }
        Ok(())
    }

    /// The id of something in the tree of files.
    fn find(&self, place: &Place<'a>) -> Result<String, String> {
        self.find_from(0, place)
    }

    fn find_from(&self, start: usize, place: &Place<'a>) -> Result<String, String> {
        let nothing = || place.error("the project has no such file, or more than one");
        let names = match reference(place)? {
            Reference::Id(id) => {
                let mut ids = self.nodes.iter().map(|it| &it.id);
                return ids.find(|it| *it == id).cloned().ok_or_else(nothing);
            }
            Reference::Names(names) => names,
        };
        let mut node = start;
        for name in names {
            let Some(name) = name else {
                node = self.nodes[node].parent;
                continue;
            };
            let children = self.nodes[node].children.iter().copied();
            let mut children = children.filter(|it| self.nodes[*it].name == name);
            node = children.next().ok_or_else(nothing)?;
            if children.next().is_some() {
                return Err(nothing());
            }
        }
        Ok(self.nodes[node].id.clone())
    }

    fn target_id(&self, place: &Place<'a>) -> Result<String, String> {
        let id = self.targets.get(place.text()?).cloned();
        id.ok_or_else(|| place.error("the project has no target with this name"))
    }

    /// The product of another project.
    fn imported_product(&mut self, place: &Place<'a>) -> Result<(), String> {
        place.read(|keys| {
            let path = match keys.text("name")? {
                Some(name) => name,
                None => keys.need("path")?.text()?.to_string(),
            };
            let project = keys.need("project")?;
            let product = keys.need("product-id")?.text()?;
            let target = keys.need("target")?.text()?;
            let remote = self.proxy(&project, "2", product, target)?;
            let mut fields = Fields::new();
            set(&mut fields, "path", path.as_str());
            set(&mut fields, "remoteRef", remote.as_str());
            set(&mut fields, "sourceTree", "BUILT_PRODUCTS_DIR");
            copy_texts(&mut fields, keys, &[("type", "fileType")])?;
            let id = self.add("PBXReferenceProxy", None, &remote, fields)?;
            self.members(keys, "fileRef", &id, &path)
        })
    }

    /// An object that names something in another project.
    fn proxy(
        &mut self,
        project: &Place<'a>,
        kind: &str,
        id: &str,
        target: &str,
    ) -> Result<String, String> {
        let project = self.find(project)?;
        let name = format!("{project}/{id}");
        let mut fields = Fields::new();
        set(&mut fields, "containerPortal", project);
        set(&mut fields, "proxyType", kind);
        set(&mut fields, "remoteGlobalIDString", id);
        set(&mut fields, "remoteInfo", target);
        self.add("PBXContainerItemProxy", None, &name, fields)
    }

    /// A target without its dependencies, which can be targets that come after it.
    fn target(&mut self, keys: &mut Keys<'a>) -> Result<(String, Vec<Place<'a>>), String> {
        let place = keys.need("name")?;
        let name = place.text()?;
        let id = keys.need("id")?.text()?.to_string();
        let isa = match keys.take("kind") {
            Some(kind) => kind.choice(&[
                ("native", "PBXNativeTarget"),
                ("aggregate", "PBXAggregateTarget"),
                ("external-build-system", "PBXLegacyTarget"),
            ])?,
            None => "PBXNativeTarget",
        };
        if self.targets.insert(name.to_string(), id.clone()).is_some() {
            return Err(place.error(&format!("the target {name} is there twice")));
        }
        // What only Xcode's own windows use.
        keys.ignore(&[
            "last-swift-update",
            "last-swift-migration",
            "legacy-provisioning-style",
            "legacy-team-id",
            "test-host-target",
        ]);
        let mut fields = Fields::new();
        set(&mut fields, "name", name);
        if let Some(kind) = keys.text("product-type")? {
            let kind = format!("com.apple.product-type.{kind}");
            set(&mut fields, "productType", kind);
        }
        copy_texts(&mut fields, keys, &[("full-product-type", "productType")])?;
        if let Some(product) = keys.take("product") {
            set(&mut fields, "productReference", self.find(&product)?);
        }
        if isa == "PBXLegacyTarget" {
            let tool = keys.need("build-tool-path")?;
            set(&mut fields, "buildToolPath", tool.text()?);
            let names = [
                ("build-tool-arguments", "buildArgumentsString"),
                ("build-tool-working-directory", "buildWorkingDirectory"),
            ];
            copy_texts(&mut fields, keys, &names)?;
            let passes = keys.take("pass-build-settings-in-environment");
            let passes = passes.map_or(Ok(true), |it| it.flag())?;
            let passes = if passes { "1" } else { "0" };
            set(&mut fields, "passBuildSettingsInEnvironment", passes);
        }

        let mut configurations = Vec::new();
        for place in keys.list("specialized-configurations")? {
            configurations.push(Self::configuration(&place)?);
        }
        let others = self.configurations.iter();
        let others = others.filter(|it| configurations.iter().all(|own| own.name != it.name));
        let others = others.map(|it| Configuration {
            name: it.name.clone(),
            id: None,
            file: None,
        });
        let others: Vec<_> = others.collect();
        configurations.extend(others);
        let list = keys.text("configuration-list-debug-id")?;
        let settings = keys.entries("build-settings")?;
        let list = self.configuration_list(list, name, &configurations, &settings)?;
        set(&mut fields, "buildConfigurationList", list);

        let mut phases = Vec::new();
        for place in keys.list("build-phases")? {
            phases.push(self.phase(&place, name)?);
        }
        set(&mut fields, "buildPhases", phases);
        let mut rules = Vec::new();
        for place in keys.list("build-rules")? {
            rules.push(place.read(|keys| self.rule(keys, name))?);
        }
        set(&mut fields, "buildRules", rules);
        let products = self.package_members(&keys.list("package-product-members")?, name)?;
        set(&mut fields, "packageProductDependencies", products);
        let dependencies = keys.list("dependencies")?;
        Ok((self.add(isa, Some(id), name, fields)?, dependencies))
    }

    fn phase(&mut self, place: &Place<'a>, target: &str) -> Result<String, String> {
        let kind_of = |place: &Place<'a>| {
            let word = place.text()?;
            let known = PHASES.iter().find(|it| it.0 == word);
            known.ok_or_else(|| place.error(&format!("the phase \"{word}\" is not known here")))
        };
        let mut fields = Fields::new();
        let (kind, name, id) = if place.is_object() {
            place.read(|keys| {
                let (kind, isa) = kind_of(&keys.need("kind")?)?;
                match *isa {
                    COPY => {
                        let folder = keys.take("bundle-base-path");
                        let folder = folder.map(|it| it.choice(COPY_FOLDERS)).transpose()?;
                        set(&mut fields, "dstSubfolder", folder.unwrap_or("None"));
                        copy_texts(&mut fields, keys, &[("relative-path", "dstPath")])?;
                        copy_scope(&mut fields, keys)?;
                    }
                    SCRIPT => Self::script(&mut fields, keys)?,
                    // It is an error as soon as something reads the target.
                    "PBXAppleScriptBuildPhase" => {
                        keys.ignore(&["context-name", "is-shared-context"]);
                    }
                    _ => {}
                }
                let name = keys.text("name")?;
                Ok(((kind, isa), name, keys.text("id")?))
            })?
        } else {
            let (kind, isa) = kind_of(place)?;
            if [COPY, SCRIPT, "PBXAppleScriptBuildPhase"].contains(isa) {
                return Err(place.error("this phase has to be an object"));
            }
            ((kind, isa), None, None)
        };
        let (kind, isa) = kind;
        if let Some(name) = &name {
            set(&mut fields, "name", name.as_str());
        }
        let own = format!("{target}/{kind}/{}", name.as_deref().unwrap_or_default());
        let id = self.add(isa, id, &own, fields)?;
        self.phases.push(Phase {
            target: target.to_string(),
            kind,
            name: name.or_else(|| (*isa == COPY).then(|| "Copy Files".to_string())),
            id: id.clone(),
            files: Vec::new(),
        });
        Ok(id)
    }

    fn script(fields: &mut Fields, keys: &mut Keys<'a>) -> Result<(), String> {
        set(fields, "shellPath", keys.need("shell")?.text()?);
        set(fields, "shellScript", keys.need("script")?.lines()?);
        let lists = [
            ("input-paths", "inputPaths"),
            ("input-file-list-paths", "inputFileListPaths"),
            ("output-paths", "outputPaths"),
            ("output-file-list-paths", "outputFileListPaths"),
        ];
        copy_lists(fields, keys, &lists)?;
        copy_texts(fields, keys, &[("dependency-file", "dependencyFile")])?;
        copy_scope(fields, keys)?;
        if !keys.flag("log-environment-variables")? {
            set(fields, "showEnvVarsInLog", "0");
        }
        if keys.flag("run-on-every-build")? {
            set(fields, "alwaysOutOfDate", "1");
        }
        Ok(())
    }

    fn rule(&mut self, keys: &mut Keys<'a>, target: &str) -> Result<String, String> {
        let mut fields = Fields::new();
        let id = keys.text("id")?;
        set(&mut fields, "compilerSpec", keys.need("processor")?.text()?);
        let texts = [
            ("name", "name"),
            ("file-type", "fileType"),
            ("file-patterns", "filePatterns"),
            ("dependency-file", "dependencyFile"),
        ];
        copy_texts(&mut fields, keys, &texts)?;
        let lists = [
            ("input-files", "inputFiles"),
            ("input-file-lists", "inputFileLists"),
            ("output-files", "outputFiles"),
            ("output-file-lists", "outputFileLists"),
            ("output-files-compiler-flags", "outputFilesCompilerFlags"),
        ];
        copy_lists(&mut fields, keys, &lists)?;
        let once = keys.take("run-once-per-architecture");
        if !once.map_or(Ok(true), |it| it.flag())? {
            set(&mut fields, "runOncePerArchitecture", "0");
        }
        if let Some(script) = keys.take("script") {
            set(&mut fields, "script", script.lines()?);
        }
        self.add("PBXBuildRule", id, target, fields)
    }

    /// The object for a product of a Swift package.
    fn package_product(&mut self, keys: &mut Keys<'a>, target: &str) -> Result<String, String> {
        let id = keys.text("id")?;
        let mut fields = Fields::new();
        let mut name = keys.need("product-name")?.text()?.to_string();
        if let Some(kind) = keys.take("product-type")
            && kind.choice(&[("other", false), ("build-tool-plugin", true)])?
        {
            name.insert_str(0, "plugin:");
        }
        let mut own = format!("{target}/{name}");
        if let Some(package) = keys.take("package") {
            let wanted = package.text()?;
            let mut found = self.packages.iter().filter(|it| it.0 == wanted);
            let (Some((_, package)), None) = (found.next(), found.next()) else {
                let message = "the project has no package with this name, or more than one";
                return Err(package.error(message));
            };
            own = format!("{own}/{package}");
            set(&mut fields, "package", package.as_str());
        }
        set(&mut fields, "productName", name.as_str());
        // A target that has a product in two phases names it twice.
        if let Some(same) = self.products.get(&own) {
            return Ok(same.clone());
        }
        let id = self.add("XCSwiftPackageProductDependency", id, &own, fields)?;
        self.products.insert(own, id.clone());
        Ok(id)
    }

    /// The products of packages that a target has in its phases.
    fn package_members(
        &mut self,
        places: &[Place<'a>],
        target: &str,
    ) -> Result<Vec<String>, String> {
        let mut products = BTreeSet::new();
        for place in places {
            place.read(|keys| {
                let id = self.package_product(keys, target)?;
                let name = self.objects[&id].string("productName").unwrap_or_default();
                products.insert((name.clone(), id.clone()));
                self.members.push(Member {
                    place: keys.need("build-phase")?,
                    target: Some(target.to_string()),
                    reference: ("productRef", id),
                    name,
                });
                Ok(())
            })?;
        }
        Ok(products.into_iter().map(|it| it.1).collect())
    }

    fn dependencies(&mut self, target: &str, places: &[Place<'a>]) -> Result<(), String> {
        let mut all = Vec::new();
        for (index, place) in places.iter().enumerate() {
            let mut fields = Fields::new();
            if place.is_object() {
                place.read(|keys| {
                    copy_platforms(&mut fields, keys)?;
                    let kind = keys.text("kind")?;
                    match kind.as_deref().unwrap_or("localTarget") {
                        "localTarget" => {
                            let own = self.target_id(&keys.need("target")?)?;
                            set(&mut fields, "target", own);
                        }
                        "remoteTarget" => {
                            let project = keys.need("project")?;
                            let id = keys.need("target-id")?.text()?;
                            let name = keys.need("target")?.text()?;
                            let proxy = self.proxy(&project, "1", id, name)?;
                            set(&mut fields, "targetProxy", proxy);
                        }
                        "package" => {
                            let product = self.package_product(keys, target)?;
                            set(&mut fields, "productRef", product);
                        }
                        other => {
                            let message =
                                format!("a dependency of the kind \"{other}\" is not known here");
                            return Err(keys.error(&message));
                        }
                    }
                    Ok(())
                })?;
            } else {
                set(&mut fields, "target", self.target_id(place)?);
            }
            let name = format!("{target}/{index}");
            all.push(self.add("PBXTargetDependency", None, &name, fields)?);
        }
        self.extend(target, "dependencies", all);
        Ok(())
    }

    fn folder_members(&mut self, folder: &FolderMembers<'a>) -> Result<(), String> {
        for place in &folder.targets {
            let target = self.target_id(place)?;
            let object = &self.objects[&target];
            let mut folders = object.strings("fileSystemSynchronizedGroups");
            let mut folders = folders.take().unwrap_or_default();
            folders.push(folder.id.clone());
            self.extend(&target, "fileSystemSynchronizedGroups", folders);
        }
        let mut sets = Vec::new();
        for place in &folder.exceptions {
            sets.push(place.read(|keys| self.exceptions(keys, &folder.id))?);
        }
        self.extend(&folder.id, "exceptions", sets);
        Ok(())
    }

    /// The files of a folder that are not in a phase as the other ones are.
    fn exceptions(&mut self, keys: &mut Keys<'a>, folder: &str) -> Result<String, String> {
        let mut fields = Fields::new();
        let (isa, owner) = if let Some(target) = keys.take("target") {
            let target = self.target_id(&target)?;
            set(&mut fields, "target", target.as_str());
            let lists = [
                ("public-headers", "publicHeaders"),
                ("private-headers", "privateHeaders"),
            ];
            copy_lists(&mut fields, keys, &lists)?;
            let mut flags = Fields::new();
            for (file, text) in keys.entries("compiler-flags")? {
                set(&mut flags, file, text.text()?);
            }
            set(&mut fields, "additionalCompilerFlagsByRelativePath", flags);
            ("PBXFileSystemSynchronizedBuildFileExceptionSet", target)
        } else {
            let phase = self.phase_at(&keys.need("build-phase")?, None)?;
            let phase = self.phases[phase].id.clone();
            set(&mut fields, "buildPhase", phase.as_str());
            (
                "PBXFileSystemSynchronizedGroupBuildPhaseMembershipExceptionSet",
                phase,
            )
        };
        if keys.has("inclusions") && keys.has("exclusions") {
            return Err(keys.error("there can be \"inclusions\" or \"exclusions\", not both"));
        }
        // Whether the target has the folder says which of the two it is, also in Xcode.
        let lists = [
            ("inclusions", "membershipExceptions"),
            ("exclusions", "membershipExceptions"),
        ];
        copy_lists(&mut fields, keys, &lists)?;
        for (key, field) in [
            ("platforms", "platformFiltersByRelativePath"),
            ("asset-tags", "assetTagsByRelativePath"),
        ] {
            let mut table = Fields::new();
            for (file, texts) in keys.entries(key)? {
                set(&mut table, file, sorted(texts.texts()?));
            }
            set(&mut fields, field, table);
        }
        let mut table = Fields::new();
        for (file, place) in keys.entries("attributes")? {
            set(&mut table, file, place.read(attributes)?);
        }
        set(&mut fields, "attributesByRelativePath", table);
        self.add(isa, None, &format!("{folder}/{owner}"), fields)
    }

    /// The phase that a place names, as `App/resources`, or `resources` for a known target.
    fn phase_at(&self, place: &Place<'a>, target: Option<&str>) -> Result<usize, String> {
        let nothing = || place.error("the project has no such phase, or more than one");
        let is_wanted: Box<dyn Fn(&Phase) -> bool> = match reference(place)? {
            Reference::Id(id) => Box::new(move |it| it.id == id),
            Reference::Names(names) => {
                let mut names = names.into_iter().flatten().collect::<Vec<_>>().into_iter();
                let target = match target {
                    Some(target) => target.to_string(),
                    None => names.next().ok_or_else(nothing)?.to_string(),
                };
                let kind = names.next().ok_or_else(nothing)?;
                let name = names.next();
                if names.next().is_some() {
                    return Err(nothing());
                }
                Box::new(move |it| {
                    // There can be many copies, so their name is always there.
                    let is_named = name.is_some() || it.kind == "copy";
                    it.target == target
                        && it.kind == kind
                        && (!is_named || it.name.as_deref() == name)
                })
            }
        };
        let phases = self.phases.iter().enumerate();
        let mut phases = phases.filter(|(_, it)| is_wanted(it)).map(|it| it.0);
        match (phases.next(), phases.next()) {
            (Some(phase), None) => Ok(phase),
            _ => Err(nothing()),
        }
    }

    /// Put a file in its phase.
    fn member(&mut self, member: Member<'a>) -> Result<(), String> {
        let (field, reference) = member.reference;
        let mut fields = Fields::new();
        set(&mut fields, field, reference.as_str());
        let target = member.target.as_deref();
        let (phase, id) = if member.place.is_object() {
            member.place.read(|keys| {
                let mut settings = Fields::new();
                let attributes = attributes(keys)?;
                if !attributes.is_empty() {
                    set(&mut settings, "ATTRIBUTES", attributes);
                }
                copy_texts(&mut settings, keys, &[("arguments", "COMPILER_FLAGS")])?;
                let tags = sorted(keys.texts("asset-tags")?);
                if !tags.is_empty() {
                    set(&mut settings, "ASSET_TAGS", tags);
                }
                if !settings.is_empty() {
                    set(&mut fields, "settings", settings);
                }
                copy_platforms(&mut fields, keys)?;
                let phase = self.phase_at(&keys.need("build-phase")?, target)?;
                Ok((phase, keys.text("id")?))
            })?
        } else {
            (self.phase_at(&member.place, target)?, None)
        };
        let name = format!("{}/{reference}", self.phases[phase].id);
        let id = self.add("PBXBuildFile", id, &name, fields)?;
        self.phases[phase].files.push((member.name, id));
        Ok(())
    }

    /// Give the phases their files, which Xcode has in the order of their names.
    fn fill_phases(&mut self) {
        for mut phase in std::mem::take(&mut self.phases) {
            phase.files.sort_by(|a, b| a.0.cmp(&b.0));
            let files: Vec<String> = phase.files.into_iter().map(|it| it.1).collect();
            self.extend(&phase.id, "files", files);
        }
    }
}
