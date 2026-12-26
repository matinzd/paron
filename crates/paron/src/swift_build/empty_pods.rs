//! The pods whose folder is empty, because `pod install` lost their files without an error.
//!
//! A pod can also have no files of its own and only name other pods. Its podspec tells the
//! difference. CocoaPods keeps a copy of it in the project or in its cache.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::settings::ResolvedSettings;

/// The parts of a podspec that name files for the app.
const FILES: [&str; 5] = [
    "source_files",
    "vendored_frameworks",
    "vendored_libraries",
    "resources",
    "resource_bundles",
];

/// The empty folders of pods, each with the name of its pod.
#[derive(Debug, Default, PartialEq)]
pub(super) struct EmptyPods {
    /// The podspec names files, so they are missing.
    broken: BTreeMap<String, PathBuf>,
    /// There is no podspec, so nobody knows.
    unknown: BTreeMap<String, PathBuf>,
}

impl EmptyPods {
    /// Look at the pods of these targets. `cache` is the folder where CocoaPods keeps its copies.
    pub(super) fn find<'a>(
        targets: impl IntoIterator<Item = &'a ResolvedSettings>,
        cache: Option<&Path>,
    ) -> Self {
        let mut found = Self::default();
        for settings in targets {
            let pods = Path::new(settings.text("PODS_ROOT"));
            let folder = Path::new(settings.text("PODS_TARGET_SRCROOT"));
            // The folder of a pod with a `:path` is somewhere else, and `pod install` leaves it alone.
            if folder.parent() != Some(pods) || !is_empty(folder) {
                continue;
            }
            let Some(name) = folder.file_name().and_then(|it| it.to_str()) else {
                continue;
            };
            let pods = match has_files(name, pods, cache) {
                Some(true) => &mut found.broken,
                Some(false) => continue,
                None => &mut found.unknown,
            };
            pods.insert(name.to_string(), folder.to_path_buf());
        }
        found
    }

    /// Why the build cannot start.
    pub(super) fn error(&self) -> Option<String> {
        let title = "the folders of these pods are empty, although the pods have files";
        message(title, &self.broken)
    }

    /// What can be the reason when the build fails.
    pub(super) fn warning(&self) -> Option<String> {
        let title = "the folders of these pods are empty. That is right only for a pod without \
                     files of its own";
        message(title, &self.unknown)
    }
}

fn message(title: &str, pods: &BTreeMap<String, PathBuf>) -> Option<String> {
    let folders = pods.values().map(|it| format!("\n  {}", it.display()));
    let clean = pods
        .keys()
        .map(|it| format!("\n  pod cache clean '{it}' --all"));
    (!pods.is_empty()).then(|| {
        format!(
            "{title}:{}\n\
             `pod install` on Linux can leave a folder empty without an error, when the archive of \
             the pod has hidden files of a Mac. To download the pods again, run this in the folder \
             of the Podfile:{}\n  TAR_OPTIONS='--exclude=._*' pod install",
            folders.collect::<String>(),
            clean.collect::<String>()
        )
    })
}

fn is_empty(folder: &Path) -> bool {
    fs::read_dir(folder).is_ok_and(|mut it| it.next().is_none())
}

/// Whether the podspec names files for an app for iOS. Without a podspec, nobody knows.
fn has_files(pod: &str, pods: &Path, cache: Option<&Path>) -> Option<bool> {
    let lock = Lock::read(&fs::read_to_string(pods.join("Manifest.lock")).ok()?);
    let mut used = lock.specs.iter().filter(|(it, _)| root(it) == pod);
    let (_, version) = used.clone().next()?;
    // Only a pod that does not come from a list of podspecs has its own in the project.
    let own = pods.join(format!("Local Podspecs/{pod}.podspec.json"));
    let text = fs::read(own).ok().or_else(|| {
        let checksum = lock.checksums.get(pod)?.get(..5)?;
        let name = format!("Pods/Specs/Release/{pod}/{version}-{checksum}.podspec.json");
        fs::read(cache?.join(name)).ok()
    })?;
    let podspec: Value = serde_json::from_slice(&text).ok()?;
    Some(used.any(|(name, _)| names_files(&podspec, name)))
}

/// The pod of a name such as `Firebase/CoreOnly`.
fn root(name: &str) -> &str {
    name.split('/').next().unwrap_or(name)
}

/// Whether this part of the podspec names files, such as `CoreOnly` for `Firebase/CoreOnly`. It
/// does not get the files of the parts above it.
fn names_files(podspec: &Value, name: &str) -> bool {
    let part = name.split('/').skip(1).try_fold(podspec, |spec, name| {
        let mut parts = spec["subspecs"].as_array()?.iter();
        parts.find(|it| it["name"] == name)
    });
    let is_named = |files: &Value| match files {
        Value::String(it) => !it.is_empty(),
        Value::Array(it) => !it.is_empty(),
        Value::Object(it) => !it.is_empty(),
        _ => false,
    };
    part.is_some_and(|spec| {
        let mut names = FILES.iter().flat_map(|it| [&spec[it], &spec["ios"][it]]);
        names.any(is_named)
    })
}

/// What `Manifest.lock` says about the pods.
struct Lock {
    /// The names and the versions, with a line for each part of a pod that the app uses.
    specs: Vec<(String, String)>,
    checksums: BTreeMap<String, String>,
}

impl Lock {
    fn read(text: &str) -> Self {
        let mut lock = Self {
            specs: Vec::new(),
            checksums: BTreeMap::new(),
        };
        let mut section = "";
        for line in text.lines() {
            if !line.starts_with(' ') {
                section = line;
                continue;
            }
            // CocoaPods puts a name with a `+` in quotes.
            let line = line.replace('"', "");
            if section == "PODS:"
                && let Some(spec) = line.strip_prefix("  - ")
                && let Some((name, version)) = spec.trim_end_matches(':').split_once(" (")
            {
                let version = version.trim_end_matches(')');
                lock.specs.push((name.to_string(), version.to_string()));
            } else if section == "SPEC CHECKSUMS:"
                && let Some((name, checksum)) = line.trim().split_once(": ")
            {
                lock.checksums
                    .insert(name.to_string(), checksum.to_string());
            }
        }
        lock
    }
}

/// Where CocoaPods keeps its copies of the pods and of their podspecs.
pub(super) fn cache() -> Option<PathBuf> {
    let folder = |name: &str| {
        let value = std::env::var_os(name).filter(|it| !it.is_empty());
        value.map(PathBuf::from)
    };
    folder("CP_CACHE_DIR")
        .or_else(|| Some(folder("CP_HOME_DIR")?.join("cache")))
        .or_else(|| Some(folder("HOME")?.join("Library/Caches/CocoaPods")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const LOCK: &str = r#"PODS:
  - Analytics (11.0.0):
    - Umbrella/Core (~> 11.0)
  - "Name+More (2.0)"
  - Umbrella/Core (11.0.0):
    - Analytics

SPEC CHECKSUMS:
  Analytics: 0123456789
  "Name+More": abcdefghij
  Umbrella: 9876543210

COCOAPODS: 1.17.0
"#;

    fn write(file: &Path, text: &str) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    /// A project with these empty pods, and the cache of CocoaPods beside it.
    fn folder_with(name: &str, pods: &[&str]) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("paron_empty_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        write(&folder.join("Pods/Manifest.lock"), LOCK);
        for pod in pods {
            fs::create_dir_all(folder.join("Pods").join(pod)).unwrap();
        }
        folder
    }

    fn find(folder: &Path, pods: &[&str]) -> EmptyPods {
        let root = folder.join("Pods").display().to_string();
        let settings = pods.iter().map(|pod| ResolvedSettings {
            settings: [
                ("PODS_TARGET_SRCROOT".to_string(), format!("{root}/{pod}")),
                ("PODS_ROOT".to_string(), root.clone()),
            ]
            .into(),
            ..ResolvedSettings::default()
        });
        let settings: Vec<_> = settings.collect();
        EmptyPods::find(&settings, Some(&folder.join("cache")))
    }

    fn names(pods: &BTreeMap<String, PathBuf>) -> Vec<&str> {
        pods.keys().map(String::as_str).collect()
    }

    #[test]
    fn an_empty_pod_whose_podspec_names_files_is_an_error() {
        let pods = ["Analytics", "Name+More"];
        let folder = folder_with("broken", &pods);
        let specs = folder.join("cache/Pods/Specs/Release");
        write(
            &specs.join("Analytics/11.0.0-01234.podspec.json"),
            r#"{"vendored_frameworks": "Frameworks/Analytics.xcframework"}"#,
        );
        // One from another place than the list of podspecs.
        write(
            &folder.join("Pods/Local Podspecs/Name+More.podspec.json"),
            r#"{"source_files": ["Sources/**/*.swift"]}"#,
        );
        let found = find(&folder, &pods);
        assert_eq!(names(&found.broken), pods);
        assert_eq!(found.warning(), None);
        let expected = format!(
            "the folders of these pods are empty, although the pods have files:\n  \
             {0}/Pods/Analytics\n  {0}/Pods/Name+More\n\
             `pod install` on Linux can leave a folder empty without an error, when the archive of \
             the pod has hidden files of a Mac. To download the pods again, run this in the folder \
             of the Podfile:\n  \
             pod cache clean 'Analytics' --all\n  pod cache clean 'Name+More' --all\n  \
             TAR_OPTIONS='--exclude=._*' pod install",
            folder.display()
        );
        assert_eq!(found.error(), Some(expected));

        write(&folder.join("Pods/Analytics/Analytics.h"), "");
        assert_eq!(names(&find(&folder, &pods).broken), ["Name+More"]);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_pod_without_files_of_its_own_is_no_error() {
        let pods = ["Umbrella"];
        let folder = folder_with("umbrella", &pods);
        let podspec = folder.join("cache/Pods/Specs/Release/Umbrella/11.0.0-98765.podspec.json");
        let core = |core: Value| {
            // The app does not use these files.
            let other = json!({"name": "Other", "source_files": "Other/*.m"});
            let spec = json!({"source_files": "All/*.m", "subspecs": [other, core]});
            write(&podspec, &spec.to_string());
            find(&folder, &pods)
        };
        for spec in [
            json!({"name": "Core", "dependencies": {"Analytics": []}, "frameworks": "UIKit"}),
            json!({"name": "Core", "osx": {"source_files": "Mac/*.m"}}),
            json!({"name": "Core", "source_files": [], "resource_bundles": {}, "resources": ""}),
        ] {
            assert_eq!(core(spec.clone()), EmptyPods::default(), "{spec}");
        }
        for spec in [
            json!({"name": "Core", "resource_bundles": {"Core": "Core/*.png"}}),
            json!({"name": "Core", "ios": {"vendored_libraries": ["libCore.a"]}}),
        ] {
            assert_eq!(names(&core(spec.clone()).broken), pods, "{spec}");
        }
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn an_empty_pod_without_a_podspec_is_a_warning() {
        let pods = ["Analytics"];
        let folder = folder_with("unknown", &pods);
        let found = find(&folder, &pods);
        assert_eq!(found.error(), None);
        let message = found.warning().unwrap();
        let line = format!("own:\n  {}/Pods/Analytics\n", folder.display());
        assert!(message.contains(&line), "{message}");

        // The podspec of another version says nothing about this one.
        let specs = folder.join("cache/Pods/Specs/Release/Analytics");
        write(&specs.join("10.0.0-56789.podspec.json"), "{}");
        assert_eq!(names(&find(&folder, &pods).unknown), pods);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn only_a_folder_that_pod_install_fills_counts() {
        let folder = folder_with("other", &["../Local"]);
        let found = find(&folder, &["../Local", "NoSuchFolder", ""]);
        assert_eq!(found, EmptyPods::default());
        let app = ResolvedSettings::default();
        assert_eq!(EmptyPods::find([&app], None), EmptyPods::default());
        fs::remove_dir_all(&folder).unwrap();
    }
}
