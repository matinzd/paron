//! SDK and simulator-runtime inventories.
//!
//! A build depends on which APIs an SDK actually has — a project cannot use a
//! class its SDK does not ship, and an SDK update changes that set. This records
//! it, so the difference between two SDKs can be read rather than guessed at.
//!
//! The operations:
//!
//! * `inventory` — scan an `.sdk` for its frameworks, classes and method
//!   selectors, and write a JSON manifest.
//! * `diff` — compare two manifests and report what was added or removed.
//! * `prepare` — copy an SDK, rewriting its stubs so an available linker reads
//!   them ([`crate::ios::prepare_stubs`]).
//! * `pack` and `install` — take the SDKs of Xcode from a Mac to Linux, as one file.
//!
//! Inventories are plain JSON so they can be checked in as baselines and
//! regenerated whenever Apple ships a new SDK or simulator runtime.

mod archive;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::formats::plist::{self, Plist};

/// One SDK's API surface.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inventory {
    pub sdk: SdkInfo,
    #[serde(default)]
    pub frameworks: BTreeMap<String, Framework>,
}

/// Where an inventory came from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SdkInfo {
    /// Directory name of the SDK, e.g. `iPhoneOS27.2.sdk`.
    pub name: String,
    /// `Version` from SDKSettings.plist, when present.
    pub version: Option<String>,
    /// `Build`/`ProductBuildVersion`, when present (the SDK plist often omits
    /// it; the platform's Info.plist carries it).
    pub build: Option<String>,
    /// Human-readable name, e.g. `iOS 27.2`.
    #[serde(default)]
    pub display_name: Option<String>,
    /// How the inventory was produced (`headers`, `symbols`, ...).
    pub source: String,
}

/// The classes a framework declares.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Framework {
    #[serde(default)]
    pub classes: BTreeMap<String, ClassInfo>,
}

/// One class: its superclass and method selectors.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassInfo {
    #[serde(default)]
    pub superclass: Option<String>,
    #[serde(default)]
    pub methods: BTreeSet<String>,
}

/// A difference between two inventories.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Diff {
    /// Classes present in the new inventory but not the old one.
    pub added_classes: Vec<(String, String)>,
    pub removed_classes: Vec<(String, String)>,
    /// `(framework, class, selector)` gained.
    pub added_methods: Vec<(String, String, String)>,
    pub removed_methods: Vec<(String, String, String)>,
    /// Frameworks only in the new inventory.
    pub added_frameworks: Vec<String>,
    pub removed_frameworks: Vec<String>,
}

impl Diff {
    pub fn is_empty(&self) -> bool {
        self.added_classes.is_empty()
            && self.removed_classes.is_empty()
            && self.added_methods.is_empty()
            && self.removed_methods.is_empty()
            && self.added_frameworks.is_empty()
            && self.removed_frameworks.is_empty()
    }
}

// ---- Reading an SDK ----

/// Build an inventory from an `.sdk` directory by reading framework headers.
///
/// Headers are looked for at the classic `Headers/` location and inside
/// `Versions/A/Headers/` (macOS-style framework layouts). Missing directories
/// are skipped: SDKs differ in what they ship.
pub fn inventory_from_sdk(sdk: &Path) -> Result<Inventory, String> {
    let info = sdk_info(sdk);

    let mut inventory = Inventory {
        sdk: info,
        frameworks: BTreeMap::new(),
    };

    let frameworks_dir = sdk.join("System/Library/Frameworks");
    for framework in read_dir_sorted(&frameworks_dir) {
        let name = match framework.file_name().and_then(|n| n.to_str()) {
            Some(name) => name.trim_end_matches(".framework").to_string(),
            None => continue,
        };

        let headers = first_existing(&[
            framework.join("Headers"),
            framework.join("Versions/A/Headers"),
        ]);
        let Some(headers) = headers else { continue };

        let mut classes = BTreeMap::new();
        for header in header_files(&headers) {
            scan_header_file(&header, &mut classes);
        }
        if !classes.is_empty() {
            inventory.frameworks.insert(name, Framework { classes });
        }
    }

    Ok(inventory)
}

/// Fold a list of exported class symbols into an inventory.
///
/// The symbols are what `nm -gU` prints for a simulator runtime's binaries,
/// filtered to `_OBJC_CLASS_$_`. This is useful because simulator runtimes ship
/// binaries, not headers.
pub fn inventory_from_symbols(name: &str, symbols: &str) -> Inventory {
    let mut classes: BTreeMap<String, ClassInfo> = BTreeMap::new();
    for line in symbols.lines() {
        let symbol = line.split_whitespace().last().unwrap_or("");
        if let Some(class) = symbol.strip_prefix("_OBJC_CLASS_$_")
            && !class.is_empty()
        {
            classes.entry(class.to_string()).or_default();
        }
    }
    let mut frameworks = BTreeMap::new();
    if !classes.is_empty() {
        frameworks.insert(name.to_string(), Framework { classes });
    }
    Inventory {
        sdk: SdkInfo {
            name: name.to_string(),
            version: None,
            build: None,
            display_name: None,
            source: "symbols".to_string(),
        },
        frameworks,
    }
}

fn sdk_info(sdk: &Path) -> SdkInfo {
    let name = sdk
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown-sdk")
        .to_string();

    let mut info = SdkInfo {
        name,
        version: None,
        build: None,
        display_name: None,
        source: "headers".to_string(),
    };

    if let Ok(bytes) = std::fs::read(sdk.join("SDKSettings.plist")) {
        // Apple ships SDKSettings.plist as a binary plist; older ones are ASCII.
        let parsed = plist::parse_any(&bytes);
        if let Ok(Plist::Dict(dict)) = parsed {
            info.version = dict
                .get("Version")
                .and_then(Plist::as_str_value)
                .map(str::to_string);
            info.build = dict
                .get("Build")
                .or_else(|| dict.get("ProductBuildVersion"))
                .and_then(Plist::as_str_value)
                .map(str::to_string);
            info.display_name = dict
                .get("DisplayName")
                .and_then(Plist::as_str_value)
                .map(str::to_string);
            // CanonicalName reads better than the directory name when present.
            if let Some(canonical) = dict.get("CanonicalName").and_then(Plist::as_str_value)
                && !canonical.is_empty()
            {
                info.name = canonical.to_string();
            }
        }
    }

    // The platform's version.plist carries the build number (e.g. 24B8118)
    // when the SDK's own settings omit it.
    if info.build.is_none() {
        let platform = sdk.join("..").join("..").join("..");
        for file in ["version.plist", "Info.plist"] {
            let Ok(bytes) = std::fs::read(platform.join(file)) else {
                continue;
            };
            let parsed = plist::parse_any(&bytes);
            if let Ok(Plist::Dict(dict)) = parsed {
                info.build = dict
                    .get("ProductBuildVersion")
                    .or_else(|| dict.get("Build"))
                    .or_else(|| dict.get("BuildVersion"))
                    .and_then(Plist::as_str_value)
                    .map(str::to_string);
                if info.build.is_some() {
                    break;
                }
            }
        }
    }

    info
}

fn read_dir_sorted(dir: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(entries) => entries.flatten().map(|e| e.path()).collect(),
        Err(_) => return Vec::new(),
    };
    entries.sort();
    entries
}

fn first_existing(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|p| p.is_dir()).cloned()
}

fn header_files(dir: &Path) -> Vec<PathBuf> {
    read_dir_sorted(dir)
        .into_iter()
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("h"))
        .collect()
}

// ---- Header scanning ----

/// Collect the `@interface` declarations and their methods from one header.
fn scan_header_file(path: &Path, classes: &mut BTreeMap<String, ClassInfo>) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    scan_header_text(&text, classes);
}

/// Parse `@interface` blocks out of header text.
///
/// Only method *selectors* are recorded: they are the stable, comparable part
/// of the API, and they are what a reimplementation has to provide.
pub fn scan_header_text(text: &str, classes: &mut BTreeMap<String, ClassInfo>) {
    let mut current: Option<(String, ClassInfo)> = None;
    let mut pending = String::new();

    for raw in text.lines() {
        let line = strip_comments(raw).trim().to_string();
        if line.is_empty() {
            continue;
        }

        // Finish the class at @end.
        if line.starts_with("@end") {
            if let Some((name, info)) = current.take() {
                merge_class(classes, name, info);
            }
            pending.clear();
            continue;
        }

        if let Some(rest) = line.strip_prefix("@interface ") {
            // Flush a previous declaration without @end (categories do this).
            if let Some((name, info)) = current.take() {
                merge_class(classes, name, info);
            }
            if let Some((name, superclass)) = parse_interface(rest) {
                current = Some((
                    name,
                    ClassInfo {
                        superclass,
                        methods: BTreeSet::new(),
                    },
                ));
            }
            pending.clear();
            continue;
        }

        // Other directives (@property, @class, @protocol, ...) are not
        // methods: drop any half-read declaration rather than folding them in.
        if line.starts_with('@') {
            pending.clear();
            continue;
        }

        // Method declarations may span lines; accumulate until ';'.
        let Some(info) = current.as_mut() else {
            continue;
        };
        // A new declaration while one is pending means the previous was
        // malformed (or not a method at all): start over.
        if (line.starts_with('-') || line.starts_with('+')) && !pending.is_empty() {
            pending.clear();
        }
        if line.starts_with('-') || line.starts_with('+') || !pending.is_empty() {
            pending.push(' ');
            pending.push_str(&line);
            if pending.contains(';') {
                if let Some(selector) = selector_of(&pending) {
                    info.1.methods.insert(selector);
                }
                pending.clear();
            }
        }
    }

    if let Some((name, info)) = current.take() {
        merge_class(classes, name, info);
    }
}

/// Merge a declaration into `classes`, so a category adds methods to a class
/// instead of replacing it.
fn merge_class(classes: &mut BTreeMap<String, ClassInfo>, name: String, info: ClassInfo) {
    match classes.get_mut(&name) {
        Some(existing) => {
            existing.methods.extend(info.methods);
            if existing.superclass.is_none() {
                existing.superclass = info.superclass;
            }
        }
        None => {
            classes.insert(name, info);
        }
    }
}

fn strip_comments(line: &str) -> &str {
    match line.find("//") {
        Some(index) => &line[..index],
        None => line,
    }
}

/// Parse `Name`, `Name : Super`, `Name (Category)` after `@interface `.
fn parse_interface(rest: &str) -> Option<(String, Option<String>)> {
    let rest = rest.trim();
    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    if name.is_empty() {
        return None;
    }
    // `Name : Super`, but not `Name <Protocol>`.
    let superclass = rest
        .find(':')
        .map(|index| {
            rest[index + 1..]
                .trim()
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect::<String>()
        })
        .filter(|s| !s.is_empty());
    Some((name, superclass))
}

/// Extract the selector from a method declaration.
///
/// `- (void)setFrame:(CGRect)frame animated:(BOOL)animated;`
/// becomes `setFrame:animated:`. Parenthesised types are removed first, and
/// trailing attributes are ignored.
pub fn selector_of(declaration: &str) -> Option<String> {
    let decl = declaration.trim();
    let decl = decl.strip_prefix('-').or_else(|| decl.strip_prefix('+'))?;
    let decl = decl.split(';').next().unwrap_or(decl);

    // Drop parenthesised type groups, including nested parentheses.
    let mut without_types = String::with_capacity(decl.len());
    let mut depth = 0usize;
    for c in decl.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => without_types.push(c),
            _ => {}
        }
    }

    let mut selector = String::new();
    let mut trailing_identifier: Option<String> = None;

    for token in without_types.split_whitespace() {
        // Trailing attributes start at these; their parentheses are gone.
        if token.starts_with("__")
            || token.starts_with("NS_")
            || token.starts_with("API_")
            || token.starts_with("UI_")
        {
            break;
        }
        if let Some(colon) = token.find(':') {
            selector.push_str(&token[..colon]);
            selector.push(':');
        } else if token.chars().all(|c| c.is_alphanumeric() || c == '_') {
            trailing_identifier = Some(token.to_string());
        }
    }

    if !selector.is_empty() {
        return Some(selector);
    }
    // No arguments: the selector is the last identifier.
    trailing_identifier
}

// ---- Comparison ----

/// Compare two inventories.
pub fn diff(old: &Inventory, new: &Inventory) -> Diff {
    let mut result = Diff::default();

    for name in new.frameworks.keys() {
        if !old.frameworks.contains_key(name) {
            result.added_frameworks.push(name.clone());
        }
    }
    for name in old.frameworks.keys() {
        if !new.frameworks.contains_key(name) {
            result.removed_frameworks.push(name.clone());
        }
    }

    for (framework, old_fw) in &old.frameworks {
        let Some(new_fw) = new.frameworks.get(framework) else {
            continue;
        };
        for class in new_fw.classes.keys() {
            if !old_fw.classes.contains_key(class) {
                result
                    .added_classes
                    .push((framework.clone(), class.clone()));
            }
        }
        for class in old_fw.classes.keys() {
            if !new_fw.classes.contains_key(class) {
                result
                    .removed_classes
                    .push((framework.clone(), class.clone()));
            }
        }
        for (class, old_class) in &old_fw.classes {
            let Some(new_class) = new_fw.classes.get(class) else {
                continue;
            };
            for selector in &new_class.methods {
                if !old_class.methods.contains(selector) {
                    result
                        .added_methods
                        .push((framework.clone(), class.clone(), selector.clone()));
                }
            }
            for selector in &old_class.methods {
                if !new_class.methods.contains(selector) {
                    result.removed_methods.push((
                        framework.clone(),
                        class.clone(),
                        selector.clone(),
                    ));
                }
            }
        }
    }

    result
}

// ---- Command line ----

/// `paron sdk <subcommand> ...`. Returns the process exit code.
pub fn run_cli(args: &[String]) -> i32 {
    let Some(command) = args.first().map(String::as_str) else {
        return usage();
    };
    let rest = &args[1..];

    match command {
        "inventory" => inventory_cli(rest),
        "diff" => diff_cli(rest),
        "prepare" => prepare_cli(rest),
        "pack" => match rest {
            [] => report(archive::pack()),
            _ => usage(),
        },
        "install" => match rest {
            [file] if !file.starts_with('-') => report(install(Path::new(file))),
            _ => usage(),
        },
        "-h" | "--help" | "help" => usage(),
        other => {
            eprintln!("paron sdk: unknown subcommand '{other}'");
            usage()
        }
    }
}

fn usage() -> i32 {
    eprintln!("usage: paron sdk <command>");
    eprintln!();
    eprintln!("  inventory --sdk <path> [--out file]     scan an .sdk into JSON");
    eprintln!("            [--frameworks UIKit,Foundation]   limit to some frameworks");
    eprintln!("  inventory --symbols <file> --name <n>   build from nm output");
    eprintln!("  diff <old.json> <new.json>              report API changes");
    eprintln!("  prepare --sdk <path> --out <dir>       copy an SDK with linkable stubs");
    eprintln!(
        "  pack                                    on a Mac: the iOS SDKs of Xcode as one file"
    );
    eprintln!("  install <file>                          on Linux: install the SDKs of that file");
    2
}

fn install(file: &Path) -> Result<String, String> {
    let sdks = crate::ios::installed_sdks().ok_or("set HOME, for the place of the SDKs")?;
    archive::install(file, &sdks)
}

fn report(result: Result<String, String>) -> i32 {
    match result {
        Ok(message) => {
            println!("{message}");
            0
        }
        Err(error) => {
            eprintln!("paron sdk: {error}");
            1
        }
    }
}

/// `paron sdk prepare --sdk <path> --out <dir>`: copy an SDK, rewriting the
/// architecture lists in its stubs so an available linker can read them.
fn prepare_cli(args: &[String]) -> i32 {
    let Some(source) = take_option(args, "--sdk").map(std::path::PathBuf::from) else {
        eprintln!("paron sdk prepare: --sdk <path> is required");
        return 2;
    };
    let Some(out) = take_option(args, "--out").map(std::path::PathBuf::from) else {
        eprintln!("paron sdk prepare: --out <dir> is required");
        return 2;
    };
    match crate::ios::prepare_stubs(&source, &out) {
        Ok(count) => {
            println!(
                "prepared {} ({} stub file(s) rewritten) at {}",
                source.display(),
                count,
                out.display()
            );
            0
        }
        Err(e) => {
            eprintln!("paron sdk prepare: {e}");
            1
        }
    }
}

fn take_option(args: &[String], name: &str) -> Option<String> {
    let index = args.iter().position(|a| a == name)?;
    args.get(index + 1).cloned()
}

fn inventory_cli(args: &[String]) -> i32 {
    let out = take_option(args, "--out");
    // Keep baselines small: `--frameworks UIKit,Foundation`.
    let only: Option<Vec<String>> = take_option(args, "--frameworks")
        .map(|list| list.split(',').map(|s| s.trim().to_string()).collect());
    let emit = |inventory: &Inventory| -> i32 {
        let json = match serde_json::to_string_pretty(inventory) {
            Ok(json) => json,
            Err(e) => {
                eprintln!("paron sdk: cannot serialize inventory: {e}");
                return 2;
            }
        };
        match out {
            Some(path) => {
                if let Err(e) = std::fs::write(&path, &json) {
                    eprintln!("paron sdk: cannot write {path}: {e}");
                    return 2;
                }
                println!(
                    "wrote {} ({} frameworks) to {}",
                    inventory.sdk.name,
                    inventory.frameworks.len(),
                    path
                );
            }
            None => println!("{json}"),
        }
        0
    };

    if let Some(symbols) = take_option(args, "--symbols") {
        let name = take_option(args, "--name").unwrap_or_else(|| "Runtime".to_string());
        let text = match std::fs::read_to_string(&symbols) {
            Ok(text) => text,
            Err(e) => {
                eprintln!("paron sdk: cannot read {symbols}: {e}");
                return 2;
            }
        };
        return emit(&inventory_from_symbols(&name, &text));
    }

    let Some(sdk) = take_option(args, "--sdk") else {
        eprintln!("paron sdk inventory: --sdk or --symbols is required");
        return 2;
    };
    match inventory_from_sdk(Path::new(&sdk)) {
        Ok(mut inventory) => {
            if let Some(only) = only {
                inventory
                    .frameworks
                    .retain(|name, _| only.iter().any(|f| f == name));
            }
            emit(&inventory)
        }
        Err(e) => {
            eprintln!("paron sdk: {e}");
            2
        }
    }
}

fn load_inventory(path: &str) -> Option<Inventory> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) => {
            eprintln!("paron sdk: cannot read {path}: {e}");
            return None;
        }
    };
    match serde_json::from_str(&text) {
        Ok(inventory) => Some(inventory),
        Err(e) => {
            eprintln!("paron sdk: cannot parse {path}: {e}");
            None
        }
    }
}

fn diff_cli(args: &[String]) -> i32 {
    let (Some(old_path), Some(new_path)) = (args.first(), args.get(1)) else {
        eprintln!("paron sdk diff: two inventory files are required");
        return 2;
    };
    let (Some(old), Some(new)) = (load_inventory(old_path), load_inventory(new_path)) else {
        return 2;
    };

    let difference = diff(&old, &new);
    println!("{} -> {}", old.sdk.name, new.sdk.name);

    for framework in &difference.added_frameworks {
        println!("+ framework {framework}");
    }
    for framework in &difference.removed_frameworks {
        println!("- framework {framework}");
    }
    for (framework, class) in &difference.added_classes {
        println!("+ class {framework}.{class}");
    }
    for (framework, class) in &difference.removed_classes {
        println!("- class {framework}.{class}");
    }
    for (framework, class, selector) in &difference.added_methods {
        println!("+ {framework}.{class}.{selector}");
    }
    for (framework, class, selector) in &difference.removed_methods {
        println!("- {framework}.{class}.{selector}");
    }

    if difference.is_empty() {
        println!("no API changes");
        return 0;
    }
    println!(
        "changed: {} classes added, {} removed, {} methods added, {} removed",
        difference.added_classes.len(),
        difference.removed_classes.len(),
        difference.added_methods.len(),
        difference.removed_methods.len()
    );
    // Non-zero so a scheduled job notices drift.
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_selectors() {
        assert_eq!(
            selector_of("- (void)setFrame:(CGRect)frame;").as_deref(),
            Some("setFrame:")
        );
        assert_eq!(
            selector_of("- (void)insertSubview:(UIView *)v atIndex:(NSUInteger)i;").as_deref(),
            Some("insertSubview:atIndex:")
        );
        assert_eq!(selector_of("- (int)count;").as_deref(), Some("count"));
        assert_eq!(selector_of("+ (instancetype)new;").as_deref(), Some("new"));
        assert_eq!(
            selector_of("- (void)drawRect:(CGRect)r NS_SWIFT_NAME(draw(rect:));").as_deref(),
            Some("drawRect:")
        );
        assert_eq!(selector_of("not a method"), None);
    }

    #[test]
    fn scans_interfaces_and_methods() {
        let text = r#"
@interface UIView : NSResponder {
    int _tag;
}
- (void)addSubview:(id)view;
@property(nonatomic) int tag;
@end

@interface UIView (Extras)
+ (void)hello;
@end
"#;
        let mut classes = BTreeMap::new();
        scan_header_text(text, &mut classes);
        let view = classes.get("UIView").expect("UIView parsed");
        assert_eq!(view.superclass.as_deref(), Some("NSResponder"));
        assert!(view.methods.contains("addSubview:"));
        assert!(view.methods.contains("hello")); // category method merged
    }

    #[test]
    fn diffs_classes_and_methods() {
        let mut old = Inventory::default();
        let mut old_fw = Framework::default();
        let mut old_class = ClassInfo {
            superclass: Some("NSObject".into()),
            methods: ["a", "b"].iter().map(|s| s.to_string()).collect(),
        };
        old_class.methods.insert("c".into());
        old_fw.classes.insert("Thing".into(), old_class);
        old_fw.classes.insert("Gone".into(), ClassInfo::default());
        old.frameworks.insert("F".into(), old_fw);

        let mut new = Inventory::default();
        let mut new_fw = Framework::default();
        let mut new_class = ClassInfo {
            superclass: Some("NSObject".into()),
            methods: ["a", "b"].iter().map(|s| s.to_string()).collect(),
        };
        new_class.methods.insert("d".into());
        new_fw.classes.insert("Thing".into(), new_class);
        new_fw.classes.insert("Fresh".into(), ClassInfo::default());
        new.frameworks.insert("F".into(), new_fw);

        let d = diff(&old, &new);
        assert_eq!(d.added_classes, vec![("F".into(), "Fresh".into())]);
        assert_eq!(d.removed_classes, vec![("F".into(), "Gone".into())]);
        assert_eq!(
            d.added_methods,
            vec![("F".into(), "Thing".into(), "d".into())]
        );
        assert_eq!(
            d.removed_methods,
            vec![("F".into(), "Thing".into(), "c".into())]
        );
        assert!(!d.is_empty());
    }

    #[test]
    fn identical_inventories_do_not_diff() {
        let inv = Inventory::default();
        assert!(diff(&inv, &inv).is_empty());
    }

    #[test]
    fn symbols_become_an_inventory() {
        let symbols = "\
0000000000001000 T _OBJC_CLASS_$_UIView
0000000000001001 T _OBJC_CLASS_$_UILabel
0000000000001002 T _foo
";
        let inv = inventory_from_symbols("UIKit", symbols);
        let classes = &inv.frameworks.get("UIKit").expect("UIKit").classes;
        assert!(classes.contains_key("UIView"));
        assert!(classes.contains_key("UILabel"));
        assert!(!classes.contains_key("_foo"));
    }
}

#[cfg(test)]
mod coverage {
    use super::*;

    fn classes(text: &str) -> BTreeMap<String, ClassInfo> {
        let mut map = BTreeMap::new();
        scan_header_text(text, &mut map);
        map
    }

    #[test]
    fn a_class_and_its_selectors_are_read_from_a_header() {
        let map = classes(
            r#"
            @interface Thing : NSObject
            - (void)doIt;
            + (instancetype)makeWith:(NSInteger)count;
            @property (nonatomic, readonly) NSString *name;
            @end
            "#,
        );
        let thing = map.get("Thing").expect("Thing");
        assert!(
            thing.methods.iter().any(|selector| selector == "doIt"),
            "{:?}",
            thing.methods
        );
        assert!(
            thing
                .methods
                .iter()
                .any(|selector| selector.starts_with("makeWith")),
            "{:?}",
            thing.methods
        );
    }

    #[test]
    fn a_category_does_not_become_a_class_of_its_own() {
        // Categories appear in every SDK header and add methods to a class that
        // is declared elsewhere; reading one as a class would report an API that
        // does not exist.
        let map = classes(
            r#"
            @interface Thing (Extras)
            - (void)extra;
            @end
            "#,
        );
        assert!(
            !map.keys().any(|name| name.contains("Extras")),
            "a category became a class: {:?}",
            map.keys().collect::<Vec<_>>()
        );
    }

    #[test]
    fn selectors_inside_comments_are_ignored() {
        let map = classes(
            r#"
            // - (void)notReal;
            /* - (void)alsoNotReal; */
            @interface Thing : NSObject
            - (void)real;
            @end
            "#,
        );
        let thing = map.get("Thing").expect("Thing");
        assert!(
            !thing.methods.iter().any(|selector| selector == "notReal"),
            "a commented-out selector was read: {:?}",
            thing.methods
        );
        assert!(thing.methods.iter().any(|selector| selector == "real"));
    }

    #[test]
    fn a_multi_line_method_declaration_is_read_once() {
        // Apple's headers wrap long declarations, and the selector is assembled
        // from the pieces.
        let map = classes(
            r#"
            @interface Thing : NSObject
            - (void)doSomething:(NSInteger)one
                      withOther:(NSString *)two
                            and:(CGFloat)three;
            @end
            "#,
        );
        let thing = map.get("Thing").expect("Thing");
        let warning = format!("{:?}", thing.methods);
        assert!(
            thing
                .methods
                .iter()
                .any(|selector| selector.starts_with("doSomething:withOther:and:")),
            "the wrapped selector was not assembled: {warning}"
        );
    }

    #[test]
    fn an_inventory_diff_names_what_was_added_and_removed() {
        // The name is the framework's: the same one either side, so what the diff
        // reports is the classes.
        let old = inventory_from_symbols("UIKit", "_OBJC_CLASS_$_Kept\n_OBJC_CLASS_$_Gone\n");
        let new = inventory_from_symbols("UIKit", "_OBJC_CLASS_$_Kept\n_OBJC_CLASS_$_Added\n");
        let diff = diff(&old, &new);
        let text = format!("{diff:?}");
        assert!(text.contains("Added"), "added class missing: {text}");
        assert!(text.contains("Gone"), "removed class missing: {text}");
    }
}
