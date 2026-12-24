//! Asking Apple's tools what they accept.
//!
//! The names to try come from files that Xcode ships and from the headers of the
//! SDK. A name counts when `ibtool` or `actool` does something with it, so a name
//! that only looks like a feature is not listed.

use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use paron::formats::plist::{self, Plist, PlistDict};
use paron::formats::xml;

use crate::feature;
use crate::headers::{Enumeration, Headers, lower_first};
use crate::probe::{Element, Elements, Place, Scene, fingerprint, scene, storyboard};
use crate::record::{Feature, Record, Setting};

/// The frameworks with something to put in a storyboard.
const FRAMEWORKS: [&str; 9] = [
    "UIKit",
    "AVKit",
    "ARKit",
    "GLKit",
    "MapKit",
    "MetalKit",
    "SceneKit",
    "SpriteKit",
    "WebKit",
];

/// The settings that Interface Builder does not call what the SDK calls them, and
/// those that code can only read: a class, the name and the type.
const RENAMED: [(&str, &str, &str); 26] = [
    (
        "UIActivityIndicatorView",
        "style",
        "UIActivityIndicatorViewStyle",
    ),
    ("UIBarButtonItem", "systemItem", "UIBarButtonSystemItem"),
    ("UICollectionReusableView", "reuseIdentifier", "NSString"),
    (
        "UIContentSizeCategoryAdjusting",
        "adjustsFontForContentSizeCategory",
        "BOOL",
    ),
    ("UILabel", "adjustsFontSizeToFit", "BOOL"),
    ("UILabel", "lineBreakMode", "NSLineBreakMode"),
    (
        "UIPageViewController",
        "navigationOrientation",
        "UIPageViewControllerNavigationOrientation",
    ),
    (
        "UIPageViewController",
        "spineLocation",
        "UIPageViewControllerSpineLocation",
    ),
    (
        "UIPageViewController",
        "transitionStyle",
        "UIPageViewControllerTransitionStyle",
    ),
    ("UISlider", "maxValue", "float"),
    ("UISlider", "minValue", "float"),
    (
        "UISplitViewController",
        "style",
        "UISplitViewControllerStyle",
    ),
    ("UITabBarItem", "systemItem", "UITabBarSystemItem"),
    ("UITableView", "style", "UITableViewStyle"),
    ("UITableViewCell", "reuseIdentifier", "NSString"),
    ("UITableViewCell", "style", "UITableViewCellStyle"),
    ("UITextField", "adjustsFontSizeToFit", "BOOL"),
    ("UITextView", "adjustsFontForContentSizeCategory", "BOOL"),
    ("UIButton", "lineBreakMode", "NSLineBreakMode"),
    ("UIView", "clipsSubviews", "BOOL"),
    (
        "UIView",
        "horizontalCompressionResistancePriority",
        "NSInteger",
    ),
    ("UIView", "horizontalHuggingPriority", "NSInteger"),
    ("UIView", "layoutMarginsFollowReadableWidth", "BOOL"),
    (
        "UIView",
        "verticalCompressionResistancePriority",
        "NSInteger",
    ),
    ("UIView", "verticalHuggingPriority", "NSInteger"),
    ("UIPageControl", "currentPage", "NSInteger"),
];

/// Elements that no file of Interface Builder describes, such as a SwiftUI view and a
/// reference to another storyboard. No header has these classes.
const UNLISTED: [(&str, &str, &str); 4] = [
    ("arView", "ARView", "view"),
    ("containerView", "IBContainerView", "view"),
    ("hostingController", "UIHostingController", "controller"),
    (
        "viewControllerPlaceholder",
        "IBViewControllerPlaceholder",
        "controller",
    ),
];

/// How a storyboard writes the ways to break a line.
const LINE_BREAKS: [&str; 6] = [
    "wordWrap",
    "characterWrap",
    "clip",
    "headTruncation",
    "tailTruncation",
    "middleTruncation",
];

/// A value that no enumeration has. `ibtool` takes any word and falls back to a
/// default, so a case with the same result is one that it does not know.
const NONSENSE: &str = "nonsense";

/// How many copies of a tool run at a time.
const WORKERS: usize = 4;

/// The scenes of one storyboard.
const BATCH: usize = 60;

const LIMIT: Duration = Duration::from_secs(120);

/// An installed Xcode, and a folder for what its tools write.
struct Xcode {
    /// `Xcode.app/Contents`.
    contents: PathBuf,
    scratch: PathBuf,
    runs: AtomicUsize,
    /// The names that `ibtool` said it does not know.
    unknown: Mutex<BTreeSet<String>>,
}

/// `Xcode.app/Contents` of the installed Xcode.
pub fn xcode() -> Result<PathBuf, String> {
    let developer = output(Command::new("xcode-select").arg("-p"), LIMIT)?;
    let contents = Path::new(developer.trim()).parent();
    Ok(contents
        .ok_or("xcode-select names no folder")?
        .to_path_buf())
}

/// Where Xcode has the specification files of its build system.
pub fn specifications_folder(contents: &Path) -> PathBuf {
    contents.join(
        "SharedFrameworks/SwiftBuild.framework/Versions/A/PlugIns/SWBBuildService.bundle/\
         Contents/PlugIns/XCBSpecifications.ideplugin/Contents/Resources",
    )
}

/// Ask the installed Xcode for everything.
pub fn record() -> Result<Record, String> {
    let contents = xcode()?;
    let scratch = std::env::temp_dir().join(format!("paron-inventory-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).map_err(|error| error.to_string())?;
    let xcode = Xcode {
        contents,
        scratch,
        runs: AtomicUsize::new(0),
        unknown: Mutex::new(BTreeSet::new()),
    };
    let record = xcode.record();
    std::fs::remove_dir_all(&xcode.scratch).map_err(|error| error.to_string())?;
    record
}

impl Xcode {
    fn record(&self) -> Result<Record, String> {
        let sdk = output(
            Command::new("xcrun").args(["--sdk", "iphoneos", "--show-sdk-path"]),
            LIMIT,
        )?;
        let mut headers = Headers::read(Path::new(sdk.trim()), &FRAMEWORKS)?;
        for (class, name, kind) in RENAMED {
            let class = headers.classes.entry(class.to_string()).or_default();
            class.properties.push((name.to_string(), kind.to_string()));
        }
        headers.enumerations.insert(
            "NSLineBreakMode".to_string(),
            Enumeration {
                cases: LINE_BREAKS.map(String::from).to_vec(),
                is_mask: false,
            },
        );

        let mut record = Record {
            xcode: version(&output(Command::new("xcodebuild").arg("-version"), LIMIT)?),
            options: options(&output(
                Command::new("sh").args(["-c", "xcodebuild -help 2>&1"]),
                LIMIT,
            )?),
            sets: self.sets()?,
            ..Record::default()
        };
        self.specifications(&mut record)?;
        record.new_project = self.new_project()?;

        self.elements(&headers, &mut record)?;
        eprintln!("{} elements", record.elements.len());
        self.settings(&headers, &mut record);
        eprintln!("{} ways to set something", record.settings.len());
        self.unconfirmed(&headers, &mut record)?;
        self.features(&headers, &mut record)?;
        Ok(record)
    }

    // ---- Storyboards ----

    /// Compile a storyboard with these scenes, and give the files.
    fn compile(&self, scenes: &[Scene]) -> Result<Vec<(String, Vec<u8>)>, String> {
        let run = self.runs.fetch_add(1, Ordering::Relaxed);
        let folder = self.scratch.join(run.to_string());
        let source = folder.join("Probe.storyboard");
        let compiled = folder.join("Probe.storyboardc");
        let text = |error: std::io::Error| error.to_string();
        std::fs::create_dir_all(&folder).map_err(text)?;
        std::fs::write(&source, storyboard(scenes)).map_err(text)?;
        let result = output(
            Command::new("xcrun")
                .args(["ibtool", "--target-device", "iphone"])
                .args(["--minimum-deployment-target", "17.0", "--compile"])
                .args([&compiled, &source])
                // Otherwise it hands the work to a process that every `ibtool` on
                // the machine shares, and that a bad document can bring down.
                .env("IBToolNeverDeque", "YES"),
            LIMIT,
        )
        .and_then(|_| files(&compiled, ""));
        std::fs::remove_dir_all(&folder).map_err(text)?;
        result
    }

    /// The fingerprint of each scene, or nothing when it does not compile.
    fn prints(&self, scenes: &[Scene]) -> Vec<Option<String>> {
        let batches: Vec<&[Scene]> = scenes.chunks(BATCH).collect();
        parallel(&batches, |batch| self.batch(batch)).concat()
    }

    /// One bad scene fails its whole storyboard, so that is halved until it is found.
    fn batch(&self, scenes: &[Scene]) -> Vec<Option<String>> {
        match self.compile(scenes) {
            Ok(files) => (0..scenes.len())
                .map(|position| fingerprint(&files, position).ok())
                .collect(),
            Err(_) if scenes.len() > 1 => {
                let (first, second) = scenes.split_at(scenes.len() / 2);
                [self.batch(first), self.batch(second)].concat()
            }
            Err(error) => {
                let name = error.split_once("element named \"");
                if let Some((name, _)) = name.and_then(|(_, rest)| rest.split_once('"')) {
                    self.unknown().insert(name.to_string());
                }
                if std::env::var_os("INVENTORY_VERBOSE").is_some() {
                    eprintln!("{error}: {:?}", scenes[0]);
                }
                vec![None]
            }
        }
    }

    fn unknown(&self) -> std::sync::MutexGuard<'_, BTreeSet<String>> {
        self.unknown.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Find the elements: first those that stand alone, then those that are the
    /// value of a property of another element, until there are no more.
    fn elements(&self, headers: &Headers, record: &mut Record) -> Result<(), String> {
        let classes: Vec<(String, String)> = self
            .classes()?
            .iter()
            .flat_map(|class| names(class).into_iter().map(|name| (class.clone(), name)))
            .collect();
        let empty = self
            .prints(&[Scene::default()])
            .remove(0)
            .ok_or("ibtool does not compile an empty scene")?;

        let element = |name: &str, class: &str, place: Place| Element {
            name: name.to_string(),
            class: class.to_string(),
            always: always(name).to_string(),
            inside: inside(
                name,
                place == Place::View || headers.ancestry(class).contains(&"UIView"),
            ),
            place,
        };
        let mut attempts = Vec::new();
        for (class, name) in &classes {
            let ancestry = headers.ancestry(class);
            let place = if ancestry.contains(&"UIViewController") {
                Place::Controller
            } else if ancestry.contains(&"UIView") {
                Place::View
            } else if ancestry.contains(&"UIGestureRecognizer") {
                Place::Object
            } else {
                continue;
            };
            attempts.push(element(name, class, place));
        }
        for (name, class, place) in UNLISTED {
            attempts.push(element(name, class, Place::parse(place)?));
        }
        self.accept(record, &attempts, &empty)?;

        // The lists that hold elements of their own kind.
        let lists = [
            ("barButtonItem", "UIBarButtonItem", "toolbar", "items"),
            ("tabBarItem", "UITabBarItem", "tabBar", "items"),
            (
                "tableViewCell",
                "UITableViewCell",
                "tableView",
                "prototypes",
            ),
            (
                "collectionViewCell",
                "UICollectionViewCell",
                "collectionView",
                "cells",
            ),
        ];
        let attempts: Vec<Element> = lists
            .iter()
            .map(|(name, class, parent, list)| {
                let place = Place::In((*parent).to_string(), (*list).to_string());
                element(name, class, place)
            })
            .collect();
        self.accept(record, &attempts, &empty)?;

        loop {
            let before = record.elements.len();
            let mut attempts = Vec::new();
            let unknown = self.unknown().clone();
            let is_new =
                |name: &String| !record.elements.contains_key(name) && !unknown.contains(name);
            for parent in record.elements.values() {
                for (property, kind) in properties(headers, &parent.class) {
                    let fits = |class: &str| headers.ancestry(class).contains(&kind);
                    for (class, name) in classes.iter().filter(|(class, _)| fits(class)) {
                        if is_new(name) {
                            let place = Place::Key(parent.name.clone(), property.to_string());
                            attempts.push(element(name, class, place));
                        }
                    }
                }
            }
            self.accept(record, &attempts, &empty)?;
            if record.elements.len() == before {
                return Ok(());
            }
        }
    }

    /// Keep the elements that compile and leave something in the nib.
    fn accept(&self, record: &mut Record, attempts: &[Element], empty: &str) -> Result<(), String> {
        let mut scenes = Vec::new();
        for attempt in attempts {
            scenes.push(scene(&record.elements, attempt, "")?);
        }
        for (attempt, print) in attempts.iter().zip(self.prints(&scenes)) {
            let Some(print) = print else { continue };
            let without = match &attempt.place {
                Place::In(parent, _) | Place::Key(parent, _) => record
                    .prints
                    .iter()
                    .find(|(name, _)| name == parent)
                    .map_or(empty, |(_, print)| print),
                _ => empty,
            };
            if print == without || record.elements.contains_key(&attempt.name) {
                continue;
            }
            record.prints.push((attempt.name.clone(), print));
            record
                .elements
                .insert(attempt.name.clone(), attempt.clone());
        }
        Ok(())
    }

    /// Try every property of every class on one element that has it.
    fn settings(&self, headers: &Headers, record: &mut Record) {
        let mut attempts: Vec<(Setting, Scene)> = Vec::new();
        for (owner, element) in testers(headers, &record.elements) {
            for (property, kind) in &headers.classes[owner].properties {
                for mut written in ways(headers, &record.elements, property, kind) {
                    // These are attributes of a child, which has no children itself.
                    if owner == "UITextInputTraits" {
                        if written.starts_with('<') {
                            continue;
                        }
                        written = format!("<textInputTraits key=\"textInputTraits\" {written}/>");
                    }
                    let Ok(scene) = scene(&record.elements, element, &written) else {
                        continue;
                    };
                    let setting = Setting {
                        element: element.name.clone(),
                        property: property.clone(),
                        written,
                        print: String::new(),
                    };
                    attempts.push((setting, scene));
                }
            }
        }
        let scenes: Vec<Scene> = attempts.iter().map(|(_, scene)| scene.clone()).collect();
        let prints: BTreeMap<&str, &str> = record
            .prints
            .iter()
            .map(|(name, print)| (name.as_str(), print.as_str()))
            .collect();
        let mut nonsense: BTreeMap<(String, String), String> = BTreeMap::new();
        for ((mut setting, _), print) in attempts.into_iter().zip(self.prints(&scenes)) {
            let Some(print) = print else { continue };
            let key = (setting.element.clone(), setting.property.clone());
            if setting.written.contains(NONSENSE) {
                nonsense.insert(key, print);
            } else if prints.get(setting.element.as_str()) != Some(&print.as_str())
                && nonsense.get(&key) != Some(&print)
            {
                setting.print = print;
                record.settings.push(setting);
            }
        }
        record.settings.sort_by(|a, b| {
            (&a.element, &a.property, &a.written).cmp(&(&b.element, &b.property, &b.written))
        });
    }

    /// What an inspector offers for a class, and no probe has set.
    fn unconfirmed(&self, headers: &Headers, record: &mut Record) -> Result<(), String> {
        let mut found = BTreeSet::new();
        for path in self.inspectors()? {
            let class = inspected(&path);
            let Some(element) = record
                .elements
                .values()
                .find(|element| element.class == class)
            else {
                continue;
            };
            let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
            let document = xml::parse(&String::from_utf8_lossy(&bytes))
                .map_err(|error| format!("{}: {error}", path.display()))?;
            let mut names = BTreeSet::new();
            inspected_properties(&document, &mut names);
            let ancestry = headers.ancestry(&class);
            names.retain(|name| {
                let is_set = record.settings.iter().any(|setting| {
                    let property = &setting.property;
                    // The inspector has one field for each side of an inset.
                    let is_part = property.len() > 7 && name.starts_with(property.as_str());
                    (is_part || property.eq_ignore_ascii_case(name))
                        && ancestry.contains(&record.elements[&setting.element].class.as_str())
                });
                let is_element = record
                    .elements
                    .values()
                    .any(|element| matches!(&element.place, Place::Key(_, key) if key == name));
                !is_set && !is_element
            });
            found.extend(names.into_iter().map(|name| (element.name.clone(), name)));
        }
        record.unconfirmed = found.into_iter().collect();
        Ok(())
    }

    fn features(&self, headers: &Headers, record: &mut Record) -> Result<(), String> {
        let cases = |name: &str| {
            headers
                .enumerations
                .get(name)
                .map(|enumeration| enumeration.cases.clone())
                .ok_or_else(|| format!("the SDK has no {name}"))
        };
        let own = |names: &[&str]| names.iter().map(|name| (*name).to_string()).collect();
        let groups: [(&str, Vec<String>); 6] = [
            ("segue", own(&feature::SEGUES)),
            ("layout", cases("NSLayoutAttribute")?),
            ("event", cases("UIControlEvents")?),
            ("runtime", own(&feature::RUNTIME_TYPES)),
            ("button", own(&feature::BUTTONS)),
            (
                "other",
                feature::OTHERS.iter().map(|it| it.0.to_string()).collect(),
            ),
        ];
        for (group, names) in groups {
            let nonsense = match group {
                "layout" | "event" | "button" => {
                    let scene = feature::scene(group, NONSENSE, true)?;
                    self.batch(&[scene]).remove(0)
                }
                _ => None,
            };
            for name in names {
                let used = feature::scene(group, &name, true)?;
                let unused = feature::scene(group, &name, false)?;
                let used = self.batch(&[used]).remove(0);
                let unused = self.batch(&[unused]).remove(0);
                let is_new = |print: &String| {
                    Some(print) != unused.as_ref() && Some(print) != nonsense.as_ref()
                };
                if let Some(print) = used.filter(is_new) {
                    record.features.push(Feature {
                        group: group.to_string(),
                        name,
                        print,
                    });
                }
            }
        }
        Ok(())
    }

    /// The classes that Interface Builder has a description, an icon or an
    /// inspector for.
    fn classes(&self) -> Result<BTreeSet<String>, String> {
        let mut classes = BTreeSet::new();
        for file in [
            "IDEInterfaceBuilderCocoaTouchIntegration.framework/Versions/A/Resources/IBCocoaTouchPlugin.classdescriptions",
            "IDEInterfaceBuilderiOSIntegration.framework/Versions/A/Resources/IBCocoaTouchiOSOnly.classdescriptions",
            "IDEInterfaceBuilderCocoaTouchIntegration.framework/Versions/A/Resources/IDEInterfaceBuilderCocoaTouchIntegration.xcplugindata",
        ] {
            let plist = read_plist(&self.contents.join("PlugIns").join(file))?;
            strings_of(&plist, &["ClassName", "className"], &mut classes);
        }
        classes.extend(self.inspectors()?.iter().map(|path| inspected(path)));
        // Interface Builder writes these as values, not as elements.
        for value in ["UIColor", "UIFont", "UIImage"] {
            classes.remove(value);
        }
        Ok(classes)
    }

    fn inspectors(&self) -> Result<Vec<PathBuf>, String> {
        let folder = self.contents.join(
            "PlugIns/IDEInterfaceBuilderCocoaTouchIntegration.framework/Versions/A/Resources",
        );
        let mut paths = entries(&folder)?;
        paths.retain(|path| path.extension().is_some_and(|it| it == "inspector"));
        Ok(paths)
    }

    // ---- Asset catalogues ----

    /// The folder extensions that `actool` knows. It lists what is in a folder it
    /// does not know, and only the folder itself when it is a set.
    fn sets(&self) -> Result<Vec<String>, String> {
        let mut candidates = BTreeSet::new();
        for framework in ["AssetCatalogFoundation", "AssetCatalogCocoaTouchFoundation"] {
            let path = self
                .contents
                .join(format!("Frameworks/{framework}.framework/{framework}"));
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            for word in bytes.split(|byte| !byte.is_ascii_lowercase()) {
                let word = String::from_utf8_lossy(word).into_owned();
                let is_candidate = [
                    "set", "stack", "group", "layer", "pack", "sequence", "image",
                ]
                .iter()
                .any(|end| word.ends_with(end));
                if is_candidate && (4..30).contains(&word.len()) {
                    candidates.insert(word);
                }
            }
        }
        let catalog = self.scratch.join("Probe.xcassets");
        for name in &candidates {
            let folder = catalog.join(format!("A.{name}/Child.colorset"));
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        let printed = output(
            Command::new("xcrun")
                .args(["actool", "--print-contents"])
                .arg(&catalog),
            LIMIT,
        )?;
        let plist = plist::parse_any(printed.as_bytes()).map_err(|error| error.to_string())?;
        let mut folders = BTreeSet::new();
        childless(&plist, &mut folders);
        // Two sets hold others, so `actool` lists what is in them as well.
        let mut sets: BTreeSet<String> = ["brandassets", "spriteatlas"].map(String::from).into();
        sets.extend(
            folders
                .iter()
                .filter_map(|folder| folder.strip_prefix("A."))
                .map(String::from),
        );
        Ok(sets.into_iter().collect())
    }

    // ---- Projects ----

    /// The settings in the templates that all projects and targets start from.
    fn new_project(&self) -> Result<Vec<String>, String> {
        let folder = self
            .contents
            .join("Developer/Library/Xcode/Templates/Project Templates/Base");
        let mut names = BTreeSet::new();
        for template in entries(&folder)? {
            let path = template.join("TemplateInfo.plist");
            if path.is_file() {
                // Some hold CDATA, which `plutil` writes as plain text.
                let text = output(
                    Command::new("plutil")
                        .args(["-convert", "xml1", "-o", "-"])
                        .arg(&path),
                    LIMIT,
                )?;
                let plist = plist::parse_any(text.as_bytes())
                    .map_err(|error| format!("{}: {error}", path.display()))?;
                setting_names(&plist, &mut names);
            }
        }
        Ok(names.into_iter().collect())
    }

    /// Read the product types, the compilers and the build settings.
    fn specifications(&self, record: &mut Record) -> Result<(), String> {
        let folder = specifications_folder(&self.contents);
        let mut extensions: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut compilers = Vec::new();
        let mut settings = BTreeMap::new();
        let mut products = BTreeSet::new();
        for path in entries(&folder)? {
            if path
                .extension()
                .is_none_or(|extension| extension != "xcspec")
            {
                continue;
            }
            let area = stem(&path);
            for specification in dictionaries(&read_plist(&path)?) {
                let text = |key: &str| {
                    let value = specification.get(key).and_then(Plist::as_str_value);
                    value.unwrap_or("").to_string()
                };
                let identifier = text("Identifier");
                let kind = text("Type");
                if kind == "FileType" {
                    extensions.insert(identifier, list(specification, "Extensions"));
                    continue;
                }
                if is_for_another_platform(&area) || is_for_another_platform(&identifier) {
                    continue;
                }
                if kind == "ProductType" {
                    products.insert(identifier);
                    continue;
                }
                if kind == "Compiler" {
                    compilers.push((area.clone(), list(specification, "InputFileTypes")));
                }
                for key in ["Options", "Properties"] {
                    let options = specification.get(key).map(dictionaries).unwrap_or_default();
                    for option in options {
                        if let Some(name) = option.get("Name").and_then(Plist::as_str_value) {
                            settings
                                .entry(name.to_string())
                                .or_insert_with(|| area.clone());
                        }
                    }
                }
            }
        }
        let mut files = BTreeSet::new();
        for (area, kinds) in compilers {
            for extension in kinds
                .iter()
                .filter_map(|kind| extensions.get(kind))
                .flatten()
            {
                files.insert((area.clone(), extension.clone()));
            }
        }
        record.products = products.into_iter().collect();
        record.files = files.into_iter().collect();
        record.build_settings = settings
            .into_iter()
            // A name in lower case is of the specification, not of a project.
            .filter(|(name, _)| name.bytes().all(|b| !b.is_ascii_lowercase()))
            .map(|(name, area)| (area, name))
            .collect();
        record.build_settings.sort();
        Ok(())
    }
}

/// Every key that is written like a build setting, without a condition such as
/// `[sdk=iphoneos*]`.
fn setting_names(plist: &Plist, found: &mut BTreeSet<String>) {
    match plist {
        Plist::Dict(dict) => {
            for (key, value) in dict.entries() {
                let name = key.split('[').next().unwrap_or("");
                let is_setting = name.contains('_')
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
                if is_setting {
                    found.insert(name.to_string());
                }
                setting_names(value, found);
            }
        }
        Plist::Array(items) => {
            for item in items {
                setting_names(item, found);
            }
        }
        _ => {}
    }
}

/// Whether the name of a specification is of something iOS does not have.
fn is_for_another_platform(name: &str) -> bool {
    [
        "watch",
        "tv",
        "xros",
        "macos",
        "java",
        "kernel",
        "driver",
        "system-extension",
        "spotlight",
        "instruments",
        "xcode-extension",
        "xpc",
        "rez",
        "resmerger",
        "osacompile",
        "iig",
        "dtrace",
        "opencl",
        "tiff",
        "iconutil",
        "swiftpm-test-runner",
        "host-build",
        "ocunit",
    ]
    .iter()
    .any(|word| name.to_ascii_lowercase().contains(word))
}

/// The attribute that an element has in every storyboard that Xcode writes.
fn always(name: &str) -> &'static str {
    match name {
        "label" => "text=\"Label\"",
        "buttonConfiguration" => "style=\"plain\"",
        "viewControllerPlaceholder" => "storyboardName=\"Other\"",
        _ => "",
    }
}

/// What an element holds in every probe: a frame, and what `ibtool` needs.
fn inside(name: &str, is_view: bool) -> String {
    let frame =
        |key: &str| format!("<rect key=\"{key}\" x=\"20\" y=\"100\" width=\"200\" height=\"40\"/>");
    let view = |name: &str, more: &str| {
        format!(
            "<{name} key=\"view\" contentMode=\"scaleToFill\" id=\"IN-{{n}}\">{}{more}</{name}>",
            frame("frame")
        )
    };
    // A bar is as wide as the screen.
    let bar = "<rect key=\"frame\" x=\"0.0\" y=\"100\" width=\"393\" height=\"54\"/>";
    let layout = "<collectionViewFlowLayout key=\"collectionViewLayout\" id=\"LA-{n}\">\
                  <size key=\"itemSize\" width=\"50\" height=\"50\"/></collectionViewFlowLayout>";
    let more = match name {
        "viewController" => view("view", ""),
        "tableViewController" => view("tableView", ""),
        "collectionViewController" => view("collectionView", layout),
        "glkViewController" => view("glkView", ""),
        "navigationController" => format!(
            "<navigationBar key=\"navigationBar\" contentMode=\"scaleToFill\" id=\"IN-{{n}}\">{bar}\
             </navigationBar><connections><segue destination=\"VC2-{{n}}\" kind=\"relationship\" \
             relationship=\"rootViewController\" id=\"RE-{{n}}\"/></connections>"
        ),
        "tabBarController" => format!(
            "<tabBar key=\"tabBar\" contentMode=\"scaleToFill\" id=\"IN-{{n}}\">{bar}</tabBar>\
             <connections><segue destination=\"VC2-{{n}}\" kind=\"relationship\" \
             relationship=\"viewControllers\" id=\"RE-{{n}}\"/></connections>"
        ),
        "collectionView" => layout.to_string(),
        "wkWebView" => "<wkWebViewConfiguration key=\"configuration\">\
                        <audiovisualMediaTypes key=\"mediaTypesRequiringUserActionForPlayback\" \
                        none=\"YES\"/><wkPreferences key=\"preferences\"/>\
                        </wkWebViewConfiguration>"
            .to_string(),
        "tableViewCell" => format!(
            "<tableViewCellContentView key=\"contentView\" contentMode=\"center\" \
             tableViewCell=\"tableViewCell-{{n}}\" id=\"IN-{{n}}\">{}</tableViewCellContentView>",
            frame("frame")
        ),
        "collectionViewCell" | "visualEffectView" => format!(
            "<view key=\"contentView\" contentMode=\"center\" id=\"IN-{{n}}\">{}</view>",
            frame("frame")
        ),
        "segmentedControl" => {
            "<segments><segment title=\"First\"/><segment title=\"Second\"/></segments>".to_string()
        }
        _ => String::new(),
    };
    if is_view {
        frame("frame") + &more
    } else {
        more
    }
}

/// How a storyboard may write a class: `UIStackView` as `stackView`, and a class
/// of another framework as `wkWebView` or `mapView`.
fn names(class: &str) -> Vec<String> {
    let capitals = class.bytes().take_while(u8::is_ascii_uppercase).count();
    let (prefix, rest) = class.split_at(capitals.saturating_sub(1));
    if prefix.is_empty() || rest.is_empty() {
        return Vec::new();
    }
    // Interface Builder has its own names for these.
    match class {
        "UIImageSymbolConfiguration" => return vec!["preferredSymbolConfiguration".to_string()],
        "UILongPressGestureRecognizer" => return vec!["pongPressGestureRecognizer".to_string()],
        _ => {}
    }
    if prefix == "UI" {
        return vec![lower_first(rest)];
    }
    let mut names = vec![prefix.to_ascii_lowercase() + rest, lower_first(rest)];
    if class == "SCNView" {
        names.push("sceneKitView".to_string());
    }
    // Those are the names of UIKit's own.
    names.retain(|name| !["view", "viewController", "webView"].contains(&name.as_str()));
    names
}

/// The properties of a class and of those it inherits from, with their types.
fn properties<'a>(headers: &'a Headers, class: &'a str) -> Vec<(&'a str, &'a str)> {
    headers
        .ancestry(class)
        .into_iter()
        .filter_map(|name| headers.classes.get(name))
        .flat_map(|class| &class.properties)
        .map(|(name, kind)| (name.as_str(), kind.as_str()))
        .collect()
}

/// For each class with properties, the element to try them on.
fn testers<'a>(headers: &'a Headers, elements: &'a Elements) -> Vec<(&'a str, &'a Element)> {
    let mut testers = Vec::new();
    for owner in headers.classes.keys().map(String::as_str) {
        if owner == "NSObject" {
            continue;
        }
        let own = elements
            .values()
            .filter(|element| element.class == owner)
            .min_by_key(|element| element.place != Place::View);
        let inherits = || {
            elements
                .values()
                .find(|element| headers.ancestry(&element.class).contains(&owner))
        };
        let element = match owner {
            "UITextInputTraits" => elements.get("textField"),
            "UIContentSizeCategoryAdjusting" => elements.get("label"),
            _ => own.or_else(inherits),
        };
        if let Some(element) = element {
            testers.push((owner, element));
        }
    }
    testers
}

/// The ways to write a value of a property in a storyboard.
fn ways(headers: &Headers, elements: &Elements, name: &str, kind: &str) -> Vec<String> {
    let one = |text: String| vec![text];
    match kind {
        "BOOL" => vec![format!("{name}=\"YES\""), format!("{name}=\"NO\"")],
        "NSInteger" | "NSUInteger" | "int" => one(format!("{name}=\"3\"")),
        // Some take only a number from 0 to 1.
        "CGFloat" | "float" | "double" | "NSTimeInterval" => {
            vec![format!("{name}=\"0.5\""), format!("{name}=\"3\"")]
        }
        "NSString" => vec![
            format!("{name}=\"Text\""),
            format!("<string key=\"{name}\">Text</string>"),
        ],
        "UIColor" => one(format!(
            "<color key=\"{name}\" red=\"0.25\" green=\"0.5\" blue=\"0.75\" alpha=\"1\" \
             colorSpace=\"custom\" customColorSpace=\"sRGB\"/>"
        )),
        "UIImage" => vec![
            format!("{name}=\"star\""),
            format!("<imageReference key=\"{name}\" image=\"star\" catalog=\"system\"/>"),
        ],
        "UIFont" => vec![
            "<fontDescription key=\"fontDescription\" type=\"system\" pointSize=\"33\"/>"
                .to_string(),
            format!("<fontDescription key=\"{name}\" type=\"system\" pointSize=\"33\"/>"),
        ],
        "CGSize" => one(format!("<size key=\"{name}\" width=\"7\" height=\"9\"/>")),
        "CGPoint" => one(format!("<point key=\"{name}\" x=\"7\" y=\"9\"/>")),
        "UIOffset" => one(format!(
            "<offsetWrapper key=\"{name}\" horizontal=\"7\" vertical=\"9\"/>"
        )),
        "UIEdgeInsets" => vec![
            format!("<inset key=\"{name}\" minX=\"1\" minY=\"2\" maxX=\"3\" maxY=\"4\"/>"),
            format!("<edgeInsets key=\"{name}\" top=\"1\" left=\"2\" bottom=\"3\" right=\"4\"/>"),
        ],
        "NSDirectionalEdgeInsets" => one(format!(
            "<directionalEdgeInsets key=\"{name}\" top=\"1\" leading=\"2\" bottom=\"3\" \
             trailing=\"4\"/>"
        )),
        "NSDate" => one(format!(
            "<date key=\"{name}\" timeIntervalSinceReferenceDate=\"86400\"/>"
        )),
        _ => {
            if let Some(enumeration) = headers.enumerations.get(kind) {
                let mask = lower_first(kind[2..].trim_end_matches('s'));
                return std::iter::once(NONSENSE)
                    .chain(enumeration.cases.iter().map(String::as_str))
                    .map(|case| {
                        if enumeration.is_mask {
                            format!("<{mask} key=\"{name}\" {case}=\"YES\"/>")
                        } else {
                            format!("{name}=\"{case}\"")
                        }
                    })
                    .collect();
            }
            // Another element: a view behind a cell, a button in a bar.
            elements
                .values()
                .find(|element| element.class == kind)
                .map(|element| {
                    let tag = &element.name;
                    let inside = element.inside.replace("-{n}", "K-{n}");
                    format!("<{tag} key=\"{name}\" id=\"K-{{n}}\">{inside}</{tag}>")
                })
                .into_iter()
                .collect()
        }
    }
}

/// The class that an inspector is for: `IBUIButton-Size.inspector` is for `UIButton`.
fn inspected(path: &Path) -> String {
    let stem = stem(path);
    let name = stem.split('-').next().unwrap_or("");
    name.strip_prefix("IB").unwrap_or(name).to_string()
}

fn inspected_properties(element: &xml::Element, names: &mut BTreeSet<String>) {
    let is_label = matches!(
        element.attribute("type"),
        Some("separator" | "header" | "static-text")
    );
    if element.name == "property" && !is_label {
        let path = element
            .attribute("configurableProperty")
            .or_else(|| element.attribute("keyPath"));
        let last = path.and_then(|path| path.rsplit('.').next()).unwrap_or("");
        // Some paths start with a name that Interface Builder fills in: `{{PREFIX}}Title`.
        let last = lower_first(last.rsplit("}}").next().unwrap_or(last));
        let name = ["ibInspected", "inspected"]
            .iter()
            .find_map(|start| last.strip_prefix(start));
        let name = lower_first(name.unwrap_or(&last));
        // What only the canvas of Interface Builder uses.
        let is_design = [
            "designTime",
            "ibDesign",
            "ibExternal",
            "ibCandidate",
            "ibShadowed",
        ]
        .iter()
        .any(|start| name.starts_with(start))
            || name.contains("ForRuntimeToggle")
            || name.contains("simulated");
        if !name.is_empty() && !is_design {
            names.insert(name);
        }
    }
    for child in &element.children {
        inspected_properties(child, names);
    }
}

// ---- Reading what the tools and the files say ----

/// Run a command and give what it prints. A command that fails, or takes too long,
/// is an error; every process it started is stopped with it.
pub fn output(command: &mut Command, limit: Duration) -> Result<String, String> {
    let name = format!("{command:?}");
    let scratch = std::env::temp_dir().join(format!(
        "paron-inventory-out-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let text = |error: std::io::Error| format!("{name}: {error}");
    let file = std::fs::File::create(&scratch).map_err(text)?;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(file)
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(text)?;
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(text)? {
            break status;
        }
        if start.elapsed() > limit {
            let group = format!("-{}", child.id());
            Command::new("kill")
                .args(["-9", "--", &group])
                .status()
                .map_err(text)?;
            child.wait().map_err(text)?;
            return Err(format!("{name}: took longer than {limit:?}"));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let printed = std::fs::read(&scratch).map_err(text)?;
    std::fs::remove_file(&scratch).map_err(text)?;
    let printed = String::from_utf8_lossy(&printed).into_owned();
    if status.success() {
        Ok(printed)
    } else {
        let reason = printed
            .split_once("<key>description</key>")
            .and_then(|(_, rest)| rest.split_once("<string>"))
            .and_then(|(_, rest)| rest.split_once("</string>"))
            .map_or("", |(reason, _)| reason);
        Err(format!("{status}: {reason}"))
    }
}

/// Do this for every item, a few at a time, and give the results in order.
fn parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let results = Mutex::new(Vec::with_capacity(items.len()));
    std::thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| {
                while let Some((position, item)) = {
                    let position = next.fetch_add(1, Ordering::Relaxed);
                    items.get(position).map(|item| (position, item))
                } {
                    let result = work(item);
                    results
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push((position, result));
                }
            });
        }
    });
    let mut results = results.into_inner().unwrap_or_else(PoisonError::into_inner);
    results.sort_by_key(|(position, _)| *position);
    results.into_iter().map(|(_, result)| result).collect()
}

/// Every file under a folder, with its path in it.
fn files(folder: &Path, prefix: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut found = Vec::new();
    for path in entries(folder)? {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = format!("{prefix}{name}");
        if path.is_dir() {
            found.extend(files(&path, &format!("{name}/"))?);
        } else {
            let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
            found.push((name, bytes));
        }
    }
    Ok(found)
}

fn entries(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let text = |error: std::io::Error| format!("{}: {error}", folder.display());
    let mut paths = std::fs::read_dir(folder)
        .map_err(text)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(text)?;
    paths.sort();
    Ok(paths)
}

fn stem(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}

pub fn read_plist(path: &Path) -> Result<Plist, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    plist::parse_any(&bytes).map_err(|error| format!("{}: {error}", path.display()))
}

/// The dictionaries of an array, or the dictionary itself.
pub fn dictionaries(plist: &Plist) -> Vec<&PlistDict> {
    match plist {
        Plist::Dict(dict) => vec![dict],
        Plist::Array(items) => items.iter().flat_map(dictionaries).collect(),
        _ => Vec::new(),
    }
}

/// The strings of an array, or the one string that stands for it.
fn list(dict: &PlistDict, key: &str) -> Vec<String> {
    let texts = match dict.get(key) {
        Some(Plist::Array(items)) => items.iter().filter_map(Plist::as_str_value).collect(),
        Some(value) => value.as_str_value().into_iter().collect(),
        None => Vec::new(),
    };
    texts.into_iter().map(str::to_string).collect()
}

/// Every string under one of these keys, at any depth.
fn strings_of(plist: &Plist, keys: &[&str], found: &mut BTreeSet<String>) {
    match plist {
        Plist::Dict(dict) => {
            for (key, value) in dict.entries() {
                match value.as_str_value() {
                    Some(text) if keys.contains(&key.as_str()) => {
                        found.insert(text.to_string());
                    }
                    _ => strings_of(value, keys, found),
                }
            }
        }
        Plist::Array(items) => {
            for item in items {
                strings_of(item, keys, found);
            }
        }
        _ => {}
    }
}

/// The names of the folders that `actool` lists without what is in them.
fn childless(plist: &Plist, found: &mut BTreeSet<String>) {
    match plist {
        Plist::Dict(dict) => {
            let name = dict.get("filename").and_then(Plist::as_str_value);
            match (name, dict.get("children")) {
                (Some(name), None) => {
                    found.insert(name.to_string());
                }
                _ => {
                    for (_, value) in dict.entries() {
                        childless(value, found);
                    }
                }
            }
        }
        Plist::Array(items) => {
            for item in items {
                childless(item, found);
            }
        }
        _ => {}
    }
}

/// `Xcode 27.2` and `Build version 27B52` as `27.2 (27B52)`.
pub fn version(printed: &str) -> String {
    let words: Vec<&str> = printed.split_whitespace().collect();
    match words[..] {
        [_, version, .., build] => format!("{version} ({build})"),
        _ => "unknown".to_string(),
    }
}

/// The options that `xcodebuild -help` explains.
fn options(help: &str) -> Vec<String> {
    let options: BTreeSet<String> = help
        .lines()
        .filter_map(|line| line.strip_prefix("    -"))
        .filter_map(|line| line.split([' ', ':']).next())
        .map(|name| format!("-{name}"))
        .collect();
    options.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_class_has_the_names_a_storyboard_may_use() {
        assert_eq!(names("UIStackView"), ["stackView"]);
        assert_eq!(names("MKMapView"), ["mkMapView", "mapView"]);
        assert_eq!(names("WKWebView"), ["wkWebView"]);
        assert_eq!(names("SCNView"), ["scnView", "sceneKitView"]);
        assert!(names("CocoaTouchDocument").is_empty());
    }

    #[test]
    fn an_inspector_names_what_can_be_set() {
        let text = "<slice><section><property type=\"separator\" keyPath=\"a.line\"/>\
                    <property keyPath=\"selection.object.ibInspectedShowsDots\"/>\
                    <property configurableProperty=\"tintColor\"/>\
                    <property keyPath=\"a.{{PREFIX}}IbInspectedTitle\"/>\
                    <property keyPath=\"a.designTimeWidth\"/></section></slice>";
        let mut names = BTreeSet::new();
        inspected_properties(&xml::parse(text).expect("parses"), &mut names);
        assert_eq!(Vec::from_iter(names), ["showsDots", "tintColor", "title"]);
        assert_eq!(
            inspected(Path::new("/a/IBUIButton-Size.inspector")),
            "UIButton"
        );
    }

    #[test]
    fn the_help_of_xcodebuild_lists_its_options() {
        let help = "Usage: xcodebuild [-project <name>]\n       xcodebuild -list\n\n\
                    Options:\n    -project NAME   build the project\n    \
                    -only-testing:TEST   constrain\n    -only-testing    constrain\n";
        assert_eq!(options(help), ["-only-testing", "-project"]);
        assert_eq!(version("Xcode 27.2\nBuild version 27B52\n"), "27.2 (27B52)");
    }

    #[test]
    fn a_folder_without_children_is_a_set() {
        let text = "{ children = ( { filename = A.imageset; }, \
                    { filename = A.group; children = ( { filename = Child.colorset; } ); } ); }";
        let mut found = BTreeSet::new();
        childless(&plist::parse(text.as_bytes()).expect("parses"), &mut found);
        assert_eq!(Vec::from_iter(found), ["A.imageset", "Child.colorset"]);
    }

    #[test]
    fn a_template_names_its_settings() {
        let text = "{ Project = { SharedSettings = { SWIFT_VERSION = 5; \
                    \"MTL_FAST_MATH[sdk=iphoneos*]\" = YES; }; }; Kind = A_B; }";
        let mut found = BTreeSet::new();
        setting_names(&plist::parse(text.as_bytes()).expect("parses"), &mut found);
        assert_eq!(Vec::from_iter(found), ["MTL_FAST_MATH", "SWIFT_VERSION"]);
    }

    #[test]
    fn work_done_side_by_side_keeps_its_order() {
        let items: Vec<usize> = (0..100).collect();
        let doubled = parallel(&items, |item| item * 2);
        assert!(doubled.iter().enumerate().all(|(at, it)| *it == at * 2));
    }

    #[test]
    fn a_failed_command_is_an_error() {
        assert_eq!(
            output(Command::new("echo").arg("a"), LIMIT).as_deref(),
            Ok("a\n")
        );
        output(&mut Command::new("false"), LIMIT).unwrap_err();
    }
}
