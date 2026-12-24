//! The `Info.plist` of a bundle: the file of the project, the values that build
//! settings give, and what the system needs to run the bundle.

use std::fs;
use std::io;
use std::path::Path;

use crate::formats::plist::{Plist, PlistDict, Scalar, parse_any};
use crate::settings::ResolvedSettings;

/// The settings `INFOPLIST_KEY_…` with a text, by the rest of their names, which are
/// keys. Those that end in `UsageDescription` are in [`USAGE`]. Xcode ignores a name
/// that it does not know, and some that are not for iOS.
const TEXTS: &[&str] = &[
    "CFBundleDisplayName",
    "CLKComplicationPrincipalClass",
    "ITSEncryptionExportComplianceCode",
    "LSApplicationCategoryType",
    "NSHumanReadableCopyright",
    "NSMainNibFile",
    "NSMainStoryboardFile",
    "NSPrincipalClass",
    "NSSensorKitPrivacyPolicyURL",
    "NSStickerSharingLevel",
    "UILaunchStoryboardName",
    "UIMainStoryboardFile",
    "UIStatusBarStyle",
    "UIUserInterfaceStyle",
    "WKCompanionAppBundleIdentifier",
    "WKExtensionDelegateClassName",
];

/// Why the app wants to use something: `Camera` is `NSCameraUsageDescription`.
const USAGE: &[&str] = &[
    "AccessoryTracking",
    "AppData",
    "AppleEvents",
    "AppleMusic",
    "BluetoothAlways",
    "BluetoothPeripheral",
    "BluetoothWhileInUse",
    "Calendars",
    "CalendarsFullAccess",
    "CalendarsWriteOnlyAccess",
    "Camera",
    "Contacts",
    "CriticalMessaging",
    "DesktopFolder",
    "DocumentsFolder",
    "DownloadsFolder",
    "FaceID",
    "FallDetection",
    "FileProviderDomain",
    "FileProviderPresence",
    "FinancialData",
    "FocusStatus",
    "GKFriendList",
    "HandsTracking",
    "HealthClinicalHealthRecordsShare",
    "HealthShare",
    "HealthUpdate",
    "HomeKit",
    "Identity",
    "LocalNetwork",
    "Location",
    "LocationAlways",
    "LocationAlwaysAndWhenInUse",
    "LocationWhenInUse",
    "Microphone",
    "Motion",
    "NearbyInteraction",
    "NearbyInteractionAllowOnce",
    "NetworkVolumes",
    "PhotoLibrary",
    "PhotoLibraryAdd",
    "Reminders",
    "RemindersFullAccess",
    "RemovableVolumes",
    "SensorKit",
    "Siri",
    "SpeechRecognition",
    "SystemAdministration",
    "SystemExtension",
    "UserTracking",
    "VideoSubscriberAccount",
    "VoIP",
    "WorldSensing",
];

/// The settings with `YES` or `NO`.
const FLAGS: &[&str] = &[
    "GCSupportsControllerUserInteraction",
    "GCSupportsGameMode",
    "ITSAppUsesNonExemptEncryption",
    "LSSupportsOpeningDocumentsInPlace",
    "MetalCaptureEnabled",
    "NSSupportsLiveActivities",
    "NSSupportsLiveActivitiesFrequentUpdates",
    "NSViewGestureRecognizerIsExclusive",
    "UIApplicationSupportsIndirectInputEvents",
    "UIRequiresFullScreen",
    "UIStatusBarHidden",
    "UISupportsDocumentBrowser",
    "WKRunsIndependentlyOfCompanionApp",
    "WKWatchOnly",
];

/// The settings with a list, and the keys they give.
const LISTS: &[(&str, &str)] = &[
    (
        "UISupportedInterfaceOrientations",
        "UISupportedInterfaceOrientations",
    ),
    (
        "UISupportedInterfaceOrientations_iPad",
        "UISupportedInterfaceOrientations~ipad",
    ),
    (
        "UISupportedInterfaceOrientations_iPhone",
        "UISupportedInterfaceOrientations~iphone",
    ),
    (
        "WKSupportsLiveActivityLaunchAttributeTypes",
        "WKSupportsLiveActivityLaunchAttributeTypes",
    ),
];

/// Make the contents of the `Info.plist` for a target.
///
/// `minimum_os` is the oldest system that the bundle runs on.
pub fn contents(settings: &ResolvedSettings, minimum_os: Option<&str>) -> io::Result<PlistDict> {
    let is_generated = settings.is_yes("GENERATE_INFOPLIST_FILE");
    let mut dict = match settings.non_empty("INFOPLIST_FILE") {
        Some(file) => read(&Path::new(settings.text("SRCROOT")).join(file), settings)?,
        None if is_generated => PlistDict::from_entries(Vec::new()),
        None => {
            return Err(invalid(format!(
                "target '{}' has no Info.plist: name a file with INFOPLIST_FILE, or set \
                 GENERATE_INFOPLIST_FILE to YES",
                settings.target
            )));
        }
    };
    let platform = settings.text("PLATFORM_NAME");
    if platform == "iphoneos" {
        set_architecture(&mut dict);
    }
    if is_generated {
        add_generated(&mut dict, settings);
    }
    add_platform(&mut dict, settings, platform, minimum_os);
    Ok(dict)
}

/// Whether a setting `INFOPLIST_KEY_…` gives a value in the `Info.plist` of an iOS app.
pub fn is_applied(setting: &str) -> bool {
    let Some(key) = setting.strip_prefix("INFOPLIST_KEY_") else {
        return false;
    };
    let others = [
        "UIRequiredDeviceCapabilities",
        "UILaunchScreen_Generation",
        "UIApplicationSceneManifest_Generation",
    ];
    [TEXTS, FLAGS, &others].iter().any(|all| all.contains(&key))
        || LISTS.iter().any(|(name, _)| *name == key)
        || usage_keys().any(|name| name == key)
}

fn usage_keys() -> impl Iterator<Item = String> {
    let in_ns = USAGE.iter().map(|what| format!("NS{what}UsageDescription"));
    in_ns.chain(["NFCReader", "OSBundle"].map(|what| format!("{what}UsageDescription")))
}

/// The contents of the file `PkgInfo`, an old form of two values of the `Info.plist`.
pub fn package_info(dict: &PlistDict) -> String {
    ["CFBundlePackageType", "CFBundleSignature"]
        .map(|key| {
            dict.get(key)
                .and_then(Plist::as_str_value)
                .unwrap_or("????")
        })
        .concat()
}

fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Read the file of the project, with the references to settings replaced.
fn read(path: &Path, settings: &ResolvedSettings) -> io::Result<PlistDict> {
    let in_file = |error: &dyn std::fmt::Display| invalid(format!("{}: {error}", path.display()));
    let bytes = fs::read(path).map_err(|error| in_file(&error))?;
    let mut plist = parse_any(&bytes).map_err(|error| in_file(&error))?;
    expand(&mut plist, settings);
    match plist {
        Plist::Dict(dict) => Ok(dict),
        _ => Err(in_file(&"Info.plist is not a dictionary")),
    }
}

/// Replace the references to settings in the values, as Xcode does: in the names of the
/// keys they stay.
fn expand(plist: &mut Plist, settings: &ResolvedSettings) {
    match plist {
        Plist::String(text) => *text = settings.expand(text),
        Plist::Array(items) => {
            for item in items {
                expand(item, settings);
            }
        }
        Plist::Dict(dict) => {
            for (_, value) in dict.entries_mut() {
                expand(value, settings);
            }
        }
        Plist::Bool(_) | Plist::Scalar(..) => {}
    }
}

/// What `GENERATE_INFOPLIST_FILE` adds. It is stronger than the file.
fn add_generated(dict: &mut PlistDict, settings: &ResolvedSettings) {
    let text = |name: &str| Plist::String(settings.text(name).to_string());
    dict.insert("CFBundleInfoDictionaryVersion", Plist::String("6.0".into()));
    for (key, setting) in [
        ("CFBundleDevelopmentRegion", "DEVELOPMENT_LANGUAGE"),
        ("CFBundleExecutable", "EXECUTABLE_NAME"),
        ("CFBundleIdentifier", "PRODUCT_BUNDLE_IDENTIFIER"),
        ("CFBundleName", "PRODUCT_NAME"),
        ("CFBundlePackageType", "PRODUCT_BUNDLE_PACKAGE_TYPE"),
        ("CFBundleShortVersionString", "MARKETING_VERSION"),
        ("CFBundleVersion", "CURRENT_PROJECT_VERSION"),
    ] {
        if settings.non_empty(setting).is_some() {
            dict.insert(key, text(setting));
        }
    }
    if settings.text("PRODUCT_BUNDLE_PACKAGE_TYPE") == "APPL" {
        dict.insert("LSRequiresIPhoneOS", Plist::Bool(true));
    }

    // A setting that is there and empty still gives its key.
    let setting = |key: &str| {
        let name = format!("INFOPLIST_KEY_{key}");
        settings.settings.contains_key(&name).then_some(name)
    };
    for key in TEXTS.iter().map(ToString::to_string).chain(usage_keys()) {
        if let Some(name) = setting(&key) {
            dict.insert(&key, text(&name));
        }
    }
    for key in FLAGS {
        if let Some(name) = setting(key) {
            dict.insert(key, Plist::Bool(settings.is_yes(&name)));
        }
    }
    for (key, entry) in LISTS {
        if let Some(name) = setting(key) {
            dict.insert(entry, strings(settings.list(&name)));
        }
    }
    add_capabilities(
        dict,
        &settings.list("INFOPLIST_KEY_UIRequiredDeviceCapabilities"),
    );
    let empty = || Plist::Dict(PlistDict::from_entries(Vec::new()));
    let is_on = |key: &str| settings.is_yes(&format!("INFOPLIST_KEY_{key}_Generation"));
    if is_on("UILaunchScreen") && dict.get("UILaunchScreen").is_none() {
        dict.insert("UILaunchScreen", empty());
    }
    if is_on("UIApplicationSceneManifest") && dict.get("UIApplicationSceneManifest").is_none() {
        let manifest = vec![
            (
                "UIApplicationSupportsMultipleScenes".to_string(),
                Plist::Bool(true),
            ),
            ("UISceneConfigurations".to_string(), empty()),
        ];
        dict.insert(
            "UIApplicationSceneManifest",
            Plist::Dict(PlistDict::from_entries(manifest)),
        );
    }
}

fn strings(items: Vec<String>) -> Plist {
    Plist::Array(items.into_iter().map(Plist::String).collect())
}

/// What a device must have.
const CAPABILITIES: &str = "UIRequiredDeviceCapabilities";

/// Put the architecture of the build between the things that a device must have. An old
/// project has `armv7` there, for an app that is not built for it any more.
fn set_architecture(dict: &mut PlistDict) {
    let is_other = |name: &str| ["armv7", "armv7s", "arm64e", "x86_64"].contains(&name);
    let arm64 = Plist::String("arm64".to_string());
    // Xcode leaves `armv6` and `i386` where they are.
    let capabilities = match dict.get(CAPABILITIES).cloned() {
        Some(Plist::Array(mut items)) => {
            items.retain(|item| !item.as_str_value().is_some_and(is_other));
            if !items.contains(&arm64) {
                items.push(arm64);
            }
            Plist::Array(items)
        }
        // The other form has a flag for each name.
        Some(Plist::Dict(mut flags)) => {
            flags.entries_mut().retain(|(name, _)| !is_other(name));
            flags.insert("arm64", Plist::Bool(true));
            Plist::Dict(flags)
        }
        Some(other) => other,
        None => Plist::Array(vec![arm64]),
    };
    dict.insert(CAPABILITIES, capabilities);
}

/// Add what a device must have to the list of the file.
fn add_capabilities(dict: &mut PlistDict, names: &[String]) {
    let mut items = match dict.get(CAPABILITIES) {
        Some(Plist::Array(items)) => items.clone(),
        Some(Plist::Dict(flags)) => {
            let mut flags = flags.clone();
            for name in names {
                flags.insert(name, Plist::Bool(true));
            }
            dict.insert(CAPABILITIES, Plist::Dict(flags));
            return;
        }
        None if !names.is_empty() => Vec::new(),
        _ => return,
    };
    for name in names {
        let name = Plist::String(name.clone());
        if !items.contains(&name) {
            items.push(name);
        }
    }
    dict.insert(CAPABILITIES, Plist::Array(items));
}

/// What the system reads to decide whether it can run the bundle, and what the bundle
/// was built with. These are always there, and stronger than the file.
fn add_platform(
    dict: &mut PlistDict,
    settings: &ResolvedSettings,
    platform: &str,
    minimum_os: Option<&str>,
) {
    for (key, setting) in [
        ("MinimumOSVersion", "IPHONEOS_DEPLOYMENT_TARGET"),
        ("UIDeviceFamily", "TARGETED_DEVICE_FAMILY"),
    ] {
        if dict.get(key).is_some() {
            eprintln!(
                "paron: warning: {}: the value of {key} is not used. It comes from the build \
                 setting {setting}",
                settings.text("INFOPLIST_FILE")
            );
        }
    }
    let mut set = |key: &str, value: &str| {
        if !value.is_empty() {
            dict.insert(key, Plist::String(value.to_string()));
        }
    };
    set("MinimumOSVersion", minimum_os.unwrap_or_default());
    set("DTCompiler", "com.apple.compilers.llvm.clang.1_0");
    set("DTPlatformName", platform);
    set("DTPlatformVersion", settings.text("SDK_VERSION"));
    set("DTSDKName", settings.text("SDK_NAME"));
    let build = sdk_build(Path::new(settings.text("SDKROOT"))).unwrap_or_default();
    set("DTPlatformBuild", &build);
    set("DTSDKBuild", &build);

    let supported = match platform {
        "iphoneos" => "iPhoneOS",
        "iphonesimulator" => "iPhoneSimulator",
        _ => return,
    };
    dict.insert(
        "CFBundleSupportedPlatforms",
        strings(vec![supported.to_string()]),
    );
    let families = settings.text("TARGETED_DEVICE_FAMILY").split(',');
    let families = families.map(str::trim).filter(|it| !it.is_empty());
    let families = families.map(|it| Plist::Scalar(Scalar::Integer, it.to_string()));
    dict.insert("UIDeviceFamily", Plist::Array(families.collect()));
}

/// The build of the system that an SDK is for, such as `24B8118`.
fn sdk_build(sdk: &Path) -> Option<String> {
    let path = sdk.join("System/Library/CoreServices/SystemVersion.plist");
    match parse_any(&fs::read(path).ok()?).ok()? {
        Plist::Dict(dict) => dict
            .get("ProductBuildVersion")?
            .as_str_value()
            .map(str::to_string),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Scope;

    fn settings(target: &str, sdk: &str) -> ResolvedSettings {
        let folder = crate::test_fixtures::fixture("HelloInfo");
        let (project, _) = crate::xcproj::open(&folder.join("HelloInfo.xcodeproj")).expect("opens");
        let scope = Scope {
            project_dir: folder,
            sdk: Some(format!("{sdk}27.2")),
            ..Scope::default()
        };
        let settings = project.resolve_settings_in(target, "Release", &scope);
        settings.expect("resolves")
    }

    fn sorted(plist: Plist) -> Plist {
        match plist {
            Plist::Dict(dict) => {
                let mut entries = dict.entries().to_vec();
                entries.sort_by(|a, b| a.0.cmp(&b.0));
                let entries = entries.into_iter().map(|(key, value)| (key, sorted(value)));
                Plist::Dict(PlistDict::from_entries(entries.collect()))
            }
            Plist::Array(items) => Plist::Array(items.into_iter().map(sorted).collect()),
            _ => plist,
        }
    }

    /// `fixtures/HelloInfo/Xcode` has what `xcodebuild -alltargets` makes of the project,
    /// without the keys that change with each version of Xcode.
    #[test]
    fn each_target_has_the_info_plist_that_xcode_makes() {
        for target in ["Template", "EveryKey", "FileOnly", "FileAndSettings"] {
            for sdk in ["iphoneos", "iphonesimulator"] {
                let name = format!("HelloInfo/Xcode/{target}-{sdk}.plist");
                let theirs = fs::read(crate::test_fixtures::fixture(name)).expect("reads");
                let theirs = parse_any(&theirs).expect("parses");
                let mut ours =
                    contents(&settings(target, sdk), Some("17.0")).expect("makes the contents");
                let versions = ["DTPlatformVersion", "DTSDKName"];
                ours.entries_mut()
                    .retain(|(key, _)| !versions.contains(&key.as_str()));
                assert_eq!(sorted(Plist::Dict(ours)), sorted(theirs), "{target} {sdk}");
            }
        }
    }

    #[test]
    fn a_device_needs_the_architecture_of_the_build() {
        // Measured with Xcode 27.2.
        let of_file = |capabilities: &str| {
            let text = format!(
                "<plist version=\"1.0\"><dict><key>{CAPABILITIES}</key>{capabilities}</dict></plist>"
            );
            let Plist::Dict(mut dict) = parse_any(text.as_bytes()).expect("parses") else {
                panic!("not a dictionary");
            };
            set_architecture(&mut dict);
            if capabilities.starts_with("<dict>") {
                add_capabilities(&mut dict, &["gps".to_string(), "metal".to_string()]);
            }
            dict.get(CAPABILITIES).cloned().expect("has the key")
        };
        for (file, expected) in [
            ("armv7", "arm64"),
            ("armv7 gyroscope", "gyroscope arm64"),
            (
                "armv6 armv7 armv7s arm64 arm64e x86_64 telephony",
                "armv6 arm64 telephony",
            ),
            ("i386 arm64_32", "i386 arm64_32 arm64"),
            ("", "arm64"),
        ] {
            let names = |text: &str| {
                text.split_whitespace()
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            };
            let items = names(file);
            let items = items.iter().map(|name| format!("<string>{name}</string>"));
            let file = of_file(&format!("<array>{}</array>", items.collect::<String>()));
            assert_eq!(file, strings(names(expected)));
        }
        let flags = "<dict><key>armv7</key><true/><key>gps</key><false/><key>wifi</key><false/><key>arm64</key><false/></dict>";
        let Plist::Dict(flags) = of_file(flags) else {
            panic!("not a dictionary");
        };
        assert_eq!(flags.get("wifi"), Some(&Plist::Bool(false)));
        // The build setting adds to them, and is stronger.
        for name in ["arm64", "gps", "metal"] {
            assert_eq!(flags.get(name), Some(&Plist::Bool(true)), "{name}");
        }
        assert_eq!(flags.get("armv7"), None);
    }

    #[test]
    fn a_target_without_an_info_plist_is_refused() {
        let mut settings = settings("Template", "iphoneos");
        let mut set = |name: &str, value: &str| {
            settings
                .settings
                .insert(name.to_string(), value.to_string());
            let error = contents(&settings, None).expect_err("there is no file");
            error.to_string()
        };
        let error = set("GENERATE_INFOPLIST_FILE", "NO");
        assert!(error.contains("'Template' has no Info.plist"), "{error}");
        let error = set("INFOPLIST_FILE", "Missing.plist");
        assert!(error.contains("Missing.plist"), "{error}");
    }

    #[test]
    fn package_info_has_question_marks_for_what_is_not_there() {
        let mut dict = PlistDict::from_entries(Vec::new());
        assert_eq!(package_info(&dict), "????????");
        dict.insert("CFBundlePackageType", Plist::String("APPL".to_string()));
        assert_eq!(package_info(&dict), "APPL????");
    }
}
