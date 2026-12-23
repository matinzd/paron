//! Build settings: which assignment wins, and what a value refers to.
//!
//! A setting can be assigned at several levels: by Xcode itself, by the project, by the
//! target and on the command line, and for the project and the target in an `.xcconfig`
//! file as well. A name may carry conditions, such as `OTHER_LDFLAGS[sdk=iphoneos*]`. The
//! last assignment whose conditions match wins, and `$(inherited)` in it is the value of
//! the one before.
//!
//! Every value is text. A setting that holds a list is split as a shell splits a
//! command when it is used ([`ResolvedSettings::list`]), and an array in a project is
//! its items joined with spaces. So an item with a space needs quotes, in Xcode too.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::command::BuildTarget;
use crate::ios::IosSdk;

/// The longest value a setting expands to. A reference that would pass it is
/// dropped: settings that each name another twice double at every step, so a short
/// project could ask for more memory than there is.
const MAX_LENGTH: usize = 1 << 20;

/// What Xcode gives every target before the project says anything, as far as it
/// matters here.
const DEFAULTS: &[(&str, &str)] = &[
    ("ACTION", "build"),
    ("DEPLOYMENT_POSTPROCESSING", "NO"),
    ("CURRENT_VARIANT", "normal"),
    ("variant", "normal"),
    ("PRODUCT_NAME", "$(TARGET_NAME)"),
    ("PRODUCT_MODULE_NAME", "$(PRODUCT_NAME:c99extidentifier)"),
    ("SWIFT_MODULE_NAME", "$(PRODUCT_MODULE_NAME)"),
    (
        "SWIFT_OBJC_INTERFACE_HEADER_NAME",
        "$(SWIFT_MODULE_NAME)-Swift.h",
    ),
    (
        "EXECUTABLE_NAME",
        "$(EXECUTABLE_PREFIX)$(PRODUCT_NAME)$(EXECUTABLE_SUFFIX)",
    ),
    ("PROJECT", "$(PROJECT_NAME)"),
    ("PROJECT_FILE_PATH", "$(SRCROOT)/$(PROJECT_NAME).xcodeproj"),
    ("TARGETNAME", "$(TARGET_NAME)"),
    ("DEVELOPMENT_LANGUAGE", "en"),
    ("TARGETED_DEVICE_FAMILY", "1"),
    ("OTHER_CPLUSPLUSFLAGS", "$(OTHER_CFLAGS)"),
    (
        "TOOLCHAIN_DIR",
        "$(DEVELOPER_DIR)/Toolchains/XcodeDefault.xctoolchain",
    ),
    ("DT_TOOLCHAIN_DIR", "$(TOOLCHAIN_DIR)"),
    ("PLATFORM_DIR", "$(SDKROOT)/../../.."),
    ("ALWAYS_SEARCH_USER_PATHS", "YES"),
    ("CLANG_LINK_OBJC_RUNTIME", "YES"),
    (
        "EXCLUDED_RECURSIVE_SEARCH_PATH_SUBDIRECTORIES",
        "*.nib *.lproj *.framework *.gch *.xcode* *.xcassets *.icon (*) .DS_Store CVS .svn \
         .git .hg *.pbproj *.pbxproj",
    ),
];

/// The same for a library that is loaded when the program starts.
const DYNAMIC_DEFAULTS: &[(&str, &str)] = &[
    ("LOCAL_LIBRARY_DIR", "/Library"),
    ("DYLIB_INSTALL_NAME_BASE", "$(INSTALL_PATH)"),
    (
        "LD_DYLIB_INSTALL_NAME",
        "$(DYLIB_INSTALL_NAME_BASE)/$(EXECUTABLE_PATH)",
    ),
];

/// The same for a framework.
const FRAMEWORK_DEFAULTS: &[(&str, &str)] = &[
    ("INSTALL_PATH", "$(LOCAL_LIBRARY_DIR)/Frameworks"),
    (
        "PUBLIC_HEADERS_FOLDER_PATH",
        "$(CONTENTS_FOLDER_PATH)/Headers",
    ),
    (
        "PRIVATE_HEADERS_FOLDER_PATH",
        "$(CONTENTS_FOLDER_PATH)/PrivateHeaders",
    ),
    ("MODULES_FOLDER_PATH", "$(CONTENTS_FOLDER_PATH)/Modules"),
];

/// The same for a product that is a folder.
const WRAPPER_DEFAULTS: &[(&str, &str)] = &[
    ("WRAPPER_SUFFIX", ".$(WRAPPER_EXTENSION)"),
    ("WRAPPER_NAME", "$(PRODUCT_NAME)$(WRAPPER_SUFFIX)"),
    ("FULL_PRODUCT_NAME", "$(WRAPPER_NAME)"),
    ("CONTENTS_FOLDER_PATH", "$(WRAPPER_NAME)"),
    ("EXECUTABLE_FOLDER_PATH", "$(CONTENTS_FOLDER_PATH)"),
    (
        "EXECUTABLE_PATH",
        "$(EXECUTABLE_FOLDER_PATH)/$(EXECUTABLE_NAME)",
    ),
    ("INFOPLIST_PATH", "$(CONTENTS_FOLDER_PATH)/Info.plist"),
    (
        "UNLOCALIZED_RESOURCES_FOLDER_PATH",
        "$(CONTENTS_FOLDER_PATH)",
    ),
    (
        "FRAMEWORKS_FOLDER_PATH",
        "$(CONTENTS_FOLDER_PATH)/Frameworks",
    ),
    ("PLUGINS_FOLDER_PATH", "$(CONTENTS_FOLDER_PATH)/PlugIns"),
    (
        "EXTENSIONS_FOLDER_PATH",
        "$(CONTENTS_FOLDER_PATH)/Extensions",
    ),
    (
        "CODESIGNING_FOLDER_PATH",
        "$(TARGET_BUILD_DIR)/$(WRAPPER_NAME)",
    ),
];

/// The assignments that come before those of the project.
pub fn defaults(product_type: &str) -> Vec<(&'static str, &'static str)> {
    let kind = product_type
        .strip_prefix("com.apple.product-type.")
        .unwrap_or(product_type);
    let (extension, binary, package) = match kind {
        "application" => ("app", "mh_execute", "APPL"),
        "bundle.unit-test" | "bundle.ui-testing" => ("xctest", "mh_bundle", "BNDL"),
        "bundle" => ("bundle", "mh_bundle", "BNDL"),
        "app-extension" | "extensionkit-extension" => ("appex", "mh_execute", "XPC!"),
        "framework" => ("framework", "mh_dylib", "FMWK"),
        "framework.static" => ("framework", "staticlib", "FMWK"),
        "library.static" => ("", "staticlib", ""),
        "library.dynamic" => ("", "mh_dylib", ""),
        _ => ("", "mh_execute", ""),
    };
    let mut all: Vec<_> = crate::flags::defaults().collect();
    all.extend(DEFAULTS);
    all.push(("MACH_O_TYPE", binary));
    if extension.is_empty() {
        all.push(("FULL_PRODUCT_NAME", "$(EXECUTABLE_NAME)"));
        all.push(("EXECUTABLE_PATH", "$(EXECUTABLE_NAME)"));
    } else {
        all.push(("WRAPPER_EXTENSION", extension));
        all.push(("PRODUCT_BUNDLE_PACKAGE_TYPE", package));
        all.extend(WRAPPER_DEFAULTS);
    }
    if matches!(binary, "mh_execute" | "mh_bundle" | "mh_dylib") {
        all.push(("GCC_INLINES_ARE_PRIVATE_EXTERN", "YES"));
    }
    if matches!(kind, "application" | "tool") {
        all.push(("GCC_SYMBOLS_PRIVATE_EXTERN", "YES"));
    }
    if kind == "application" {
        all.push(("GENERATE_PKGINFO_FILE", "YES"));
    }
    if kind == "bundle.unit-test" {
        all.push(("LD_RUNPATH_SEARCH_PATHS", "@loader_path/Frameworks"));
    }
    match kind {
        "library.static" => {
            all.push(("EXECUTABLE_PREFIX", "lib"));
            all.push(("EXECUTABLE_SUFFIX", ".a"));
        }
        "library.dynamic" => {
            all.extend(DYNAMIC_DEFAULTS);
            all.push(("EXECUTABLE_SUFFIX", ".dylib"));
            all.push(("INSTALL_PATH", "/usr/local/lib"));
            all.push(("DYLIB_CURRENT_VERSION", "1"));
            all.push(("DYLIB_COMPATIBILITY_VERSION", "1"));
        }
        "framework" | "framework.static" => {
            all.extend(DYNAMIC_DEFAULTS);
            all.extend(FRAMEWORK_DEFAULTS);
        }
        _ => {}
    }
    all
}

/// What a build is for.
#[derive(Debug, Clone)]
pub struct Scope {
    /// The folder that holds the `.xcodeproj`.
    pub project_dir: PathBuf,
    /// Where the build puts the products of the target.
    pub products_dir: Option<PathBuf>,
    /// The name of the SDK, such as `iphoneos27.2`.
    pub sdk: Option<String>,
    /// The folder of the SDK.
    pub sdk_path: Option<PathBuf>,
    /// The architecture, such as `arm64`.
    pub arch: Option<String>,
    /// Whether the build is for an archive.
    pub is_install: bool,
    /// The settings of the command line. They are stronger than those of the project, in
    /// each of its targets.
    pub overrides: BTreeMap<String, String>,
}

impl Default for Scope {
    fn default() -> Self {
        Self {
            project_dir: PathBuf::from("."),
            products_dir: None,
            sdk: None,
            sdk_path: None,
            arch: None,
            is_install: false,
            overrides: BTreeMap::new(),
        }
    }
}

impl Scope {
    /// The scope of a build for `target`.
    pub fn new(project_dir: &Path, products_dir: &Path, target: &BuildTarget) -> Self {
        let platform = if crate::command::is_simulator_triple(&target.triple) {
            "iphonesimulator"
        } else if crate::command::is_ios_triple(&target.triple) {
            "iphoneos"
        } else {
            "macosx"
        };
        let sdk = target.sdk_path.as_deref().and_then(IosSdk::open);
        let sdk = sdk.map(|sdk| format!("{platform}{}", sdk.version));
        let arch = target.triple.split('-').next().map(str::to_string);
        Self {
            project_dir: project_dir.to_path_buf(),
            products_dir: Some(products_dir.to_path_buf()),
            sdk,
            sdk_path: target.sdk_path.clone(),
            arch,
            is_install: false,
            overrides: BTreeMap::new(),
        }
    }

    /// A line for each setting of the command line that this build decides itself.
    pub fn ignored_overrides(&self) -> Vec<String> {
        let facts = self.facts();
        let ignored = self.overrides.iter().filter_map(|(name, value)| {
            let (_, fact) = facts.iter().rfind(|(fact, _)| fact == name)?;
            (fact != value).then(|| {
                format!("the setting {name}={value} is not applied: this build uses '{fact}'")
            })
        });
        ignored.collect()
    }

    /// The assignments that a project cannot change, because this build has decided
    /// them: `SDKROOT = iphoneos` in a project is the path of the SDK in the build.
    pub fn facts(&self) -> Vec<(&'static str, String)> {
        let mut facts = Vec::new();
        let mut set = |names: &[&'static str], value: String| {
            facts.extend(names.iter().map(|name| (*name, value.clone())));
        };
        let project_dir = self.project_dir.to_string_lossy().into_owned();
        set(&["SRCROOT", "PROJECT_DIR", "SOURCE_ROOT"], project_dir);
        if let Some(products) = &self.products_dir {
            let path = |path: &Path| path.to_string_lossy().into_owned();
            set(
                &[
                    "BUILT_PRODUCTS_DIR",
                    "TARGET_BUILD_DIR",
                    "CONFIGURATION_BUILD_DIR",
                    "TARGET_TEMP_DIR",
                    "TEMP_DIR",
                ],
                path(products),
            );
            set(
                &[
                    "DERIVED_FILE_DIR",
                    "DERIVED_FILES_DIR",
                    "DERIVED_SOURCES_DIR",
                ],
                path(&products.join("DerivedSources")),
            );
            if let Some(build) = products.parent() {
                set(
                    &["BUILD_DIR", "BUILD_ROOT", "SYMROOT", "OBJROOT"],
                    path(build),
                );
            }
        }
        if let Some(sdk) = &self.sdk {
            let platform = sdk.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
            set(&["SDK_NAME"], sdk.clone());
            set(&["SDK_VERSION"], sdk[platform.len()..].to_string());
            set(&["PLATFORM_NAME"], platform.to_string());
            set(&["EFFECTIVE_PLATFORM_NAME"], format!("-{platform}"));
        }
        if let Some(sdk) = &self.sdk_path {
            let sdk = sdk.to_string_lossy().into_owned();
            set(&["SDKROOT", "SDK_DIR"], sdk);
        }
        if let Some(arch) = &self.arch {
            set(&["ARCHS", "CURRENT_ARCH", "arch"], arch.clone());
        }
        if self.is_install {
            set(&["ACTION"], "install".to_string());
            set(&["DEPLOYMENT_POSTPROCESSING"], "YES".to_string());
        }
        facts
    }
}

/// The settings of one target in one configuration, with every reference replaced.
#[derive(Debug, Clone, Default)]
pub struct ResolvedSettings {
    pub target: String,
    pub configuration: String,
    pub settings: BTreeMap<String, String>,
    /// The path that the project gives to a file, for each file and folder that the disk
    /// has in another case.
    pub written: BTreeMap<PathBuf, PathBuf>,
}

impl ResolvedSettings {
    /// The value of a setting. One that is not set is empty, as it is to Xcode.
    pub fn text(&self, name: &str) -> &str {
        self.settings.get(name).map_or("", String::as_str)
    }

    /// The value of a setting, unless it is empty.
    pub fn non_empty(&self, name: &str) -> Option<&str> {
        Some(self.text(name)).filter(|text| !text.is_empty())
    }

    /// The items of a setting that holds a list.
    pub fn list(&self, name: &str) -> Vec<String> {
        split_words(self.text(name))
    }

    pub fn is_yes(&self, name: &str) -> bool {
        self.text(name) == "YES"
    }

    /// Whether `EXCLUDED_SOURCE_FILE_NAMES` leaves a file out of the build. The names in
    /// `INCLUDED_SOURCE_FILE_NAMES` are stronger. An archive has no files that are only for
    /// previews.
    pub fn leaves_out(&self, path: &Path) -> bool {
        // As in Xcode, the name in the project counts, not the one on the disk.
        let written = path.ancestors().find_map(|folder| {
            let written = self.written.get(folder)?;
            let rest = path.strip_prefix(folder).ok()?;
            Some(written.components().chain(rest.components()).collect())
        });
        let path = &written.unwrap_or_else(|| path.to_path_buf());
        if self.text("ACTION") == "install" && self.is_development_asset(path) {
            return true;
        }
        let path = path.to_string_lossy();
        let has = |setting| {
            let patterns = self.list(setting);
            patterns.iter().any(|pattern| is_path_like(pattern, &path))
        };
        has("EXCLUDED_SOURCE_FILE_NAMES") && !has("INCLUDED_SOURCE_FILE_NAMES")
    }

    /// Whether `DEVELOPMENT_ASSET_PATHS` names the file or a folder it is in. Xcode does
    /// not look at a folder that the setting names and that is a resource itself.
    fn is_development_asset(&self, path: &Path) -> bool {
        let assets = self.list("DEVELOPMENT_ASSET_PATHS");
        let standard = |path: &Path| PathBuf::from(standardized(&path.to_string_lossy()));
        let path = standard(path);
        let mut assets = assets.iter().filter(|asset| !asset.is_empty());
        assets.any(|asset| {
            let asset = standard(&Path::new(self.text("SRCROOT")).join(asset));
            path.starts_with(&asset) && (path != asset || on_disk(&asset).is_file())
        })
    }

    /// Replace the references to settings in a text.
    pub fn expand(&self, text: &str) -> String {
        expand(text, &mut |name| self.text(name).to_string())
    }
}

/// The assignments of every setting, from the weakest to the strongest.
#[derive(Debug, Default)]
pub struct Assignments {
    values: BTreeMap<String, Vec<String>>,
}

impl Assignments {
    /// Add a stronger assignment. `key` may carry conditions; when one does not
    /// match, the assignment is not for this build.
    pub fn push(&mut self, key: &str, value: &str, configuration: &str, scope: &Scope) {
        let (name, conditions) = key.split_once('[').unwrap_or((key, ""));
        let matches = conditions
            .split('[')
            .filter(|condition| !condition.is_empty())
            .all(|condition| {
                let condition = condition.trim_end().trim_end_matches(']');
                let Some((kind, pattern)) = condition.split_once('=') else {
                    return false;
                };
                let actual = match kind.trim() {
                    "sdk" => scope.sdk.as_deref(),
                    "arch" => scope.arch.as_deref(),
                    "config" => Some(configuration),
                    "variant" => Some("normal"),
                    _ => None,
                };
                actual.is_some_and(|actual| matches_pattern(pattern.trim(), actual))
            });
        if matches {
            self.values
                .entry(name.trim().to_string())
                .or_default()
                .push(value.to_string());
        }
    }

    /// Replace all references.
    pub fn resolve(&self) -> BTreeMap<String, String> {
        let mut known = BTreeMap::new();
        for name in self.values.keys() {
            self.value(name, usize::MAX, &mut known);
        }
        self.values
            .iter()
            .map(|(name, all)| {
                let key = (name.clone(), all.len());
                (name.clone(), known.remove(&key).unwrap_or_default())
            })
            .collect()
    }

    /// The value that the first `count` assignments of a setting give.
    fn value(
        &self,
        name: &str,
        count: usize,
        known: &mut BTreeMap<(String, usize), String>,
    ) -> String {
        let all = self.values.get(name).map(Vec::as_slice).unwrap_or_default();
        let count = count.min(all.len());
        let Some(text) = count.checked_sub(1).and_then(|last| all.get(last)) else {
            return String::new();
        };
        let key = (name.to_string(), count);
        if let Some(value) = known.get(&key) {
            return value.clone();
        }
        // What a setting is while it is being worked out: two that name each other
        // have no value.
        known.insert(key.clone(), String::new());
        let value = expand(text, &mut |reference| {
            if reference == "inherited" || reference == name {
                self.value(name, count - 1, known)
            } else {
                self.value(reference, usize::MAX, known)
            }
        });
        known.insert(key, value.clone());
        value
    }
}

/// Replace `$(NAME)`, `${NAME}` and `$NAME` in a text.
///
/// The name can hold references of its own, and operators can follow it, as in
/// `$(PRODUCT_NAME:c99extidentifier)`.
pub fn expand(text: &str, value_of: &mut dyn FnMut(&str) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let (value, length) = match after.chars().next() {
            Some('(' | '{') => {
                // Without its end, Xcode drops the rest of the value.
                let Some(end) = closing(after) else {
                    return out;
                };
                (reference(&after[1..end], value_of), end + 1)
            }
            Some('$') => ("$".to_string(), 1),
            Some(c) if c.is_ascii_alphabetic() || c == '_' => {
                let end = after
                    .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                    .unwrap_or(after.len());
                (value_of(&after[..end]), end)
            }
            _ => ("$".to_string(), 0),
        };
        if out.len() + value.len() <= MAX_LENGTH {
            out.push_str(&value);
        }
        rest = &after[length..];
    }
    out.push_str(rest);
    out
}

/// Where the bracket that a text starts with is closed.
fn closing(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (at, c) in text.char_indices() {
        match c {
            '(' | '{' => depth += 1,
            ')' | '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

/// The value of what stands between the brackets.
fn reference(text: &str, value_of: &mut dyn FnMut(&str) -> String) -> String {
    let mut depth = 0usize;
    let mut parts = text.split(|c| {
        match c {
            '(' | '{' => depth += 1,
            ')' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        c == ':' && depth == 0
    });
    let name = expand(parts.next().unwrap_or(""), value_of);
    let mut value = value_of(&name);
    for operator in parts {
        value = match operator.split_once('=') {
            Some(("default", other)) if value.is_empty() => expand(other, value_of),
            _ => apply(operator, value),
        };
    }
    value
}

/// Change a value the way an operator says. Xcode passes over one it does not know.
fn apply(operator: &str, value: String) -> String {
    let file_start = value.rfind('/').map_or(0, |at| at + 1);
    let suffix_start = value[file_start..]
        .rfind('.')
        .map_or(value.len(), |at| file_start + at);
    match operator {
        "lower" => value.to_lowercase(),
        "upper" => value.to_uppercase(),
        "identifier" => identifier(&value, '_', |c| c.is_ascii_alphanumeric() || c == '_'),
        "c99extidentifier" => identifier(&value, '_', |c| c.is_alphanumeric() || c == '_'),
        "rfc1034identifier" => identifier(&value, '-', |c| c.is_ascii_alphanumeric()),
        "dir" => value[..file_start].to_string(),
        "file" => value[file_start..].to_string(),
        "base" => value[file_start..suffix_start].to_string(),
        "suffix" => value[suffix_start..].to_string(),
        "standardizepath" => standardized(&value),
        "quote" => value
            .chars()
            .flat_map(|c| {
                let is_special = c.is_whitespace() || matches!(c, '"' | '\'' | '\\');
                is_special.then_some('\\').into_iter().chain([c])
            })
            .collect(),
        _ => value,
    }
}

/// Replace what an identifier may not have, and a digit at its start.
fn identifier(value: &str, other: char, is_allowed: impl Fn(char) -> bool) -> String {
    value
        .chars()
        .enumerate()
        .map(|(at, c)| {
            if is_allowed(c) && !(at == 0 && c.is_ascii_digit()) {
                c
            } else {
                other
            }
        })
        .collect()
}

/// The path as the disk has it, when only the case of its letters is different.
///
/// The disk of a Mac does not see that difference, so a project can have it for years. On
/// Linux, the file is then not there. A path that is right, or that is nowhere, is
/// returned as it is.
pub(crate) fn on_disk(path: &Path) -> PathBuf {
    if path.exists() {
        return path.to_path_buf();
    }
    let mut found = PathBuf::new();
    for part in path.components() {
        let next = found.join(part);
        if next.exists() {
            found = next;
            continue;
        }
        let wanted = part.as_os_str().to_string_lossy().to_lowercase();
        let is_here = found.as_os_str().is_empty();
        let folder = if is_here { Path::new(".") } else { &found };
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        let names = entries.map(|entry| entry.file_name());
        // Of two names that differ only in case, always the same one.
        let name = names
            .filter(|name| name.to_string_lossy().to_lowercase() == wanted)
            .min();
        let Some(name) = name else {
            return path.to_path_buf();
        };
        found.push(name);
    }
    found
}

/// A path without `.`, `..` and doubled slashes.
fn standardized(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    let start = if path.starts_with('/') { "/" } else { "" };
    format!("{start}{}", parts.join("/"))
}

/// Whether a name fits a pattern with `*`, `?` and sets such as `[a-c]`.
pub fn matches_pattern(pattern: &str, name: &str) -> bool {
    let mut characters = pattern.chars();
    match characters.next() {
        None => name.is_empty(),
        Some('*') => {
            let rest = characters.as_str();
            let mut ends = name.char_indices().map(|(at, _)| at).chain([name.len()]);
            ends.any(|at| matches_pattern(rest, &name[at..]))
        }
        Some('[') if characters.as_str().contains(']') => {
            let (set, rest) = characters.as_str().split_once(']').unwrap_or_default();
            let (set, is_wanted) = match set.strip_prefix(['!', '^']) {
                Some(set) => (set, false),
                None => (set, true),
            };
            let mut others = name.chars();
            others
                .next()
                .is_some_and(|c| is_in_set(set, c) == is_wanted)
                && matches_pattern(rest, others.as_str())
        }
        Some(expected) => {
            let mut others = name.chars();
            others
                .next()
                .is_some_and(|c| c == expected || expected == '?')
                && matches_pattern(characters.as_str(), others.as_str())
        }
    }
}

/// Whether a set of a pattern, such as `a-cx`, has a character.
fn is_in_set(set: &str, c: char) -> bool {
    let set: Vec<char> = set.chars().collect();
    let is_in_range = |it: &[char]| it[1] == '-' && it[0] <= c && c <= it[2];
    set.contains(&c) || set.windows(3).any(is_in_range)
}

/// Whether the last parts of a path fit a pattern that has as many. One that starts
/// at the root is for the whole path.
pub(crate) fn is_path_like(pattern: &str, path: &str) -> bool {
    let (patterns, parts) = (pattern.split('/'), path.split('/'));
    let (wanted, count) = (patterns.clone().count(), parts.clone().count());
    let is_long_enough = if pattern.starts_with('/') {
        wanted == count
    } else {
        wanted <= count
    };
    is_long_enough
        && patterns
            .rev()
            .zip(parts.rev())
            .all(|(pattern, part)| matches_pattern(pattern, part))
}

/// Split a value into its items, with the quotes and backslashes of a shell.
pub fn split_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    let mut characters = text.chars();
    while let Some(c) = characters.next() {
        match (c, quote) {
            ('\\', None | Some('"')) => word.get_or_insert_default().extend(characters.next()),
            ('"' | '\'', None) => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (_, Some(open)) if c == open => quote = None,
            (_, None) if c.is_whitespace() => words.extend(word.take()),
            _ => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    // The expected values are those of `xcodebuild -showBuildSettings` of Xcode 27.2.

    fn resolve(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        let scope = Scope {
            sdk: Some("iphoneos27.2".to_string()),
            arch: Some("arm64".to_string()),
            ..Scope::default()
        };
        let mut assignments = Assignments::default();
        for (key, value) in pairs {
            assignments.push(key, value, "Debug", &scope);
        }
        assignments.resolve()
    }

    #[test]
    fn a_build_for_an_archive_is_an_install() {
        let scope = Scope {
            is_install: true,
            ..Scope::default()
        };
        let facts = scope.facts();
        assert!(facts.contains(&("ACTION", "install".to_string())));
        assert!(facts.contains(&("DEPLOYMENT_POSTPROCESSING", "YES".to_string())));
    }

    #[test]
    fn each_assignment_inherits_from_the_one_before() {
        let settings = resolve(&[
            ("A", "project"),
            ("A", "$(inherited)-target"),
            ("A[arch=arm64]", "$(inherited)-arch"),
            ("A[config=Debug]", "$(inherited)-config"),
            ("A[sdk=iphoneos*]", "$(inherited)-sdk"),
            ("A[sdk=iphoneos27.2]", "$(inherited)-exact"),
            ("A[sdk=iphonesimulator*]", "simulator"),
            ("ALONE", "$(inherited)x"),
        ]);
        assert_eq!(settings["A"], "project-target-arch-config-sdk-exact");
        assert_eq!(settings["ALONE"], "x");
    }

    #[test]
    fn all_conditions_of_a_name_have_to_match() {
        let settings = resolve(&[
            ("A[sdk=iphoneos*][arch=x86_64]", "1"),
            ("B[sdk=iphone*][config=De*]", "2"),
            ("C[variant=normal]", "3"),
            ("D[sdk=iphoneos*,arch=arm64]", "4"),
            ("E[unknown=*]", "5"),
        ]);
        let found: Vec<&str> = settings.keys().map(String::as_str).collect();
        assert_eq!(found, ["B", "C"]);
    }

    #[test]
    fn references_are_replaced_in_every_form() {
        let settings = resolve(&[
            ("A", "1"),
            ("FORMS", "$(A)|${A}|$A|$$|$|"),
            ("NAME", "A"),
            ("NESTED", "$($(NAME))"),
            ("MISSING", "[$(NOTHING)]"),
            ("OPEN", "a$(A"),
        ]);
        assert_eq!(settings["FORMS"], "1|1|1|$|$|");
        assert_eq!(settings["NESTED"], "1");
        assert_eq!(settings["MISSING"], "[]");
        assert_eq!(settings["OPEN"], "a");
    }

    #[test]
    fn operators_change_a_value() {
        let settings = resolve(&[
            ("P", "9 My.App-é_x"),
            ("Q", "/a/b/../c.tar.gz"),
            ("K", "kk"),
            ("1", "$(P:identifier)"),
            ("2", "$(P:c99extidentifier)"),
            ("3", "$(P:rfc1034identifier)"),
            ("4", "$(Q:dir)|$(Q:file)|$(Q:base)|$(Q:suffix)"),
            ("5", "$(Q:standardizepath)"),
            (
                "6",
                "$(NO:default=dd)|$(P:default=dd)|$(NO:default=e $(K:upper))",
            ),
            ("7", "$(P:quote)"),
            ("8", "$(K:nonsense)"),
            ("9", "$(Q:base:upper)"),
        ]);
        assert_eq!(settings["1"], "__My_App___x");
        assert_eq!(settings["2"], "__My_App_é_x");
        assert_eq!(settings["3"], "--My-App---x");
        assert_eq!(settings["4"], "/a/b/../|c.tar.gz|c.tar|.gz");
        assert_eq!(settings["5"], "/a/c.tar.gz");
        assert_eq!(settings["6"], "dd|9 My.App-é_x|e KK");
        assert_eq!(settings["7"], "9\\ My.App-é_x");
        assert_eq!(settings["8"], "kk");
        assert_eq!(settings["9"], "C.TAR");
    }

    /// The values that a product of this type has when the project says nothing.
    fn of_product(kind: &str, more: &[(&str, &str)]) -> BTreeMap<String, String> {
        let mut all = vec![("TARGET_NAME", "Part"), ("PRODUCT_NAME", "Part")];
        all.extend(defaults(&format!("com.apple.product-type.{kind}")));
        all.extend(more);
        resolve(&all)
    }

    #[test]
    fn a_framework_has_its_folders_and_the_name_that_programs_load() {
        let settings = of_product("framework", &[]);
        for (name, value) in [
            ("MACH_O_TYPE", "mh_dylib"),
            ("PRODUCT_BUNDLE_PACKAGE_TYPE", "FMWK"),
            ("EXECUTABLE_PATH", "Part.framework/Part"),
            ("PUBLIC_HEADERS_FOLDER_PATH", "Part.framework/Headers"),
            (
                "PRIVATE_HEADERS_FOLDER_PATH",
                "Part.framework/PrivateHeaders",
            ),
            ("MODULES_FOLDER_PATH", "Part.framework/Modules"),
            ("INSTALL_PATH", "/Library/Frameworks"),
            (
                "LD_DYLIB_INSTALL_NAME",
                "/Library/Frameworks/Part.framework/Part",
            ),
        ] {
            assert_eq!(
                settings.get(name).map(String::as_str),
                Some(value),
                "{name}"
            );
        }
        let with_rpath = of_product("framework", &[("DYLIB_INSTALL_NAME_BASE", "@rpath")]);
        let name = &with_rpath["LD_DYLIB_INSTALL_NAME"];
        assert_eq!(name, "@rpath/Part.framework/Part");
        assert_eq!(
            of_product("framework.static", &[])["MACH_O_TYPE"],
            "staticlib"
        );
    }

    #[test]
    fn only_a_static_library_has_a_prefix() {
        let dynamic = of_product("library.dynamic", &[]);
        assert_eq!(dynamic["EXECUTABLE_PATH"], "Part.dylib");
        assert_eq!(
            dynamic["LD_DYLIB_INSTALL_NAME"],
            "/usr/local/lib/Part.dylib"
        );
        assert_eq!(dynamic["DYLIB_CURRENT_VERSION"], "1");
        let library = of_product("library.static", &[]);
        assert_eq!(library["EXECUTABLE_PATH"], "libPart.a");
    }

    #[test]
    fn settings_that_name_each_other_have_no_value() {
        let settings = resolve(&[("A", "a$(B)"), ("B", "b$(A)")]);
        assert_eq!(settings["A"], "ab");
        assert!(settings["B"].len() < 4, "{}", settings["B"]);
    }

    #[test]
    fn a_list_is_split_as_a_shell_does() {
        assert_eq!(
            split_words("-Dp 2 \"-Dq 5\" -Dv='a b' -De\\ f '' B=\\\"q\\\""),
            ["-Dp", "2", "-Dq 5", "-Dv=a b", "-De f", "", "B=\"q\""]
        );
        assert!(split_words("  ").is_empty());
    }

    #[test]
    fn a_pattern_can_have_stars_and_question_marks() {
        assert!(matches_pattern("iphone*", "iphoneos27.2"));
        assert!(matches_pattern("*", ""));
        assert!(matches_pattern("a?c*e", "abcde"));
        assert!(!matches_pattern("iphoneos", "iphoneos27.2"));
        assert!(!matches_pattern("a?", "a"));
    }

    // What `xcodebuild` leaves out of an archive with each value.
    #[test]
    fn an_archive_has_no_files_for_previews() {
        let folder = std::env::temp_dir().join("xcp_development_assets");
        std::fs::create_dir_all(folder.join("My Previews/Folder")).expect("makes a folder");
        std::fs::write(folder.join("My Previews/a.txt"), "x").expect("writes");
        let left_out = |action: &str, assets: &str| {
            let settings = ResolvedSettings {
                settings: resolve(&[
                    ("ACTION", action),
                    ("SRCROOT", &folder.to_string_lossy()),
                    ("DEVELOPMENT_ASSET_PATHS", assets),
                ]),
                ..ResolvedSettings::default()
            };
            let mut files = vec![
                "My Previews/a.txt",
                "My Previews/Folder",
                "main.m",
                "My Previews/../other.m",
            ];
            files.retain(|file| settings.leaves_out(&folder.join(file)));
            files.join(", ")
        };
        let both = "My Previews/a.txt, My Previews/Folder";
        assert_eq!(left_out("install", "\"My Previews\""), both);
        assert_eq!(left_out("build", "\"My Previews\""), "");
        assert_eq!(
            left_out("install", "My\\ Previews/a.txt \"My Previews/Folder\""),
            "My Previews/a.txt"
        );
        assert_eq!(left_out("install", ""), "");
        assert_eq!(left_out("install", "\"\""), "");
        assert_eq!(left_out("install", "\"Sources/../My Previews\""), both);
    }

    // What `xcodebuild install` leaves out when the disk has `Previews` and the project
    // names the folder `previews`.
    #[test]
    fn development_assets_are_compared_as_the_project_writes_them() {
        let dir = std::env::temp_dir().join("xcp_development_assets_case");
        std::fs::create_dir_all(dir.join("Previews")).unwrap();
        std::fs::write(dir.join("Previews/a.txt"), "").unwrap();
        let is_left_out = |assets: &str| {
            let settings = ResolvedSettings {
                settings: resolve(&[
                    ("ACTION", "install"),
                    ("SRCROOT", &dir.to_string_lossy()),
                    ("DEVELOPMENT_ASSET_PATHS", assets),
                ]),
                written: BTreeMap::from([(dir.join("Previews"), dir.join("previews"))]),
                ..ResolvedSettings::default()
            };
            settings.leaves_out(&dir.join("Previews/a.txt"))
        };
        assert!(is_left_out("previews"));
        assert!(is_left_out("previews/a.txt"));
        assert!(!is_left_out("Previews"));
    }

    // What `xcodebuild` leaves out of a build with each pattern.
    #[test]
    fn a_pattern_leaves_out_the_files_whose_last_parts_fit() {
        let files = ["main.c", "a.c", "sub/b.c", "sub/deep/c.c", "sub/deep/Dx.c"];
        let left_out = |excluded: &str, included: &str| {
            let settings = ResolvedSettings {
                settings: resolve(&[
                    ("EXCLUDED_SOURCE_FILE_NAMES", excluded),
                    ("INCLUDED_SOURCE_FILE_NAMES", included),
                ]),
                ..ResolvedSettings::default()
            };
            let mut files = files.to_vec();
            files.retain(|file| settings.leaves_out(&Path::new("/project").join(file)));
            files.join(" ")
        };
        for (excluded, expected) in [
            ("a.c", "a.c"),
            ("dx.c", ""),
            ("?.c", "a.c sub/b.c sub/deep/c.c"),
            ("[ab].c", "a.c sub/b.c"),
            ("[!a-b].c", "sub/deep/c.c"),
            ("*b*", "sub/b.c"),
            ("sub", ""),
            ("sub/deep", ""),
            ("sub/*", "sub/b.c"),
            ("deep/*", "sub/deep/c.c sub/deep/Dx.c"),
            ("*/deep/*", "sub/deep/c.c sub/deep/Dx.c"),
            ("sub/*/c.c", "sub/deep/c.c"),
            ("/deep/c.c", ""),
            ("/project/sub/*", "sub/b.c"),
        ] {
            assert_eq!(left_out(excluded, ""), expected, "{excluded}");
        }
        assert_eq!(left_out("a.c b.c", "b.c"), "a.c");
        assert_eq!(left_out("", "b.c"), "");
    }
}
