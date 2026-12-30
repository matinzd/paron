//! The folders of the platforms, which Swift Build finds an SDK in.
//!
//! Xcode has a folder `iPhoneOS.platform` around the SDK. A user of `paron` has only the SDK, so
//! this makes the folder, with a link to the SDK.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::formats::plist::{Plist, PlistDict};
use crate::formats::xmlplist::to_xml;
use crate::ios::{IosSdk, STICKER_PROGRAM};

/// Make a folder in `cache` with the platform of `sdk`, and return it. The same SDK always has the
/// same folder, because the path of an SDK is a part of the modules made from it.
pub fn make(sdk: &IosSdk, cache: &Path) -> Result<PathBuf, String> {
    let root =
        fs::canonicalize(&sdk.root).map_err(|error| format!("{}: {error}", sdk.root.display()))?;
    let build = build_of(&root).unwrap_or_default();
    let info = to_xml(&info(sdk));
    let libraries = libraries_for_tests(&root);
    let program = sticker_program(&root);
    let key = format!(
        "{}\n{build}\n{info}\n{libraries:?}\n{program:?}",
        root.display()
    );
    let name = name_for(&key);
    let folder = cache.join(&name);
    if folder.is_dir() {
        return Ok(folder);
    }
    // Another process may make the same folder now, so it gets its name when it is done.
    let unfinished = cache.join(format!("{name}.{}", std::process::id()));
    let _ = fs::remove_dir_all(&unfinished);
    let linked = Linked {
        root,
        libraries,
        program,
    };
    write(&unfinished, name_of(sdk), &linked, &build, &info)
        .map_err(|error| format!("{}: {error}", unfinished.display()))?;
    match fs::rename(&unfinished, &folder) {
        Err(error) if !folder.is_dir() => Err(format!("{}: {error}", folder.display())),
        _ => {
            let _ = fs::remove_dir_all(&unfinished);
            Ok(folder)
        }
    }
}

/// Where the SDK is in the folder from [`make`]. The compilers get this path.
pub fn sdk_in(folder: &Path, sdk: &IosSdk) -> PathBuf {
    let name = name_of(sdk);
    folder.join(format!("{name}.platform/Developer/SDKs/{name}.sdk"))
}

/// Make a folder in `cache` with the platform for programs of this computer, such as a macro of a
/// Swift package. It is there for an SDK in Xcode. Swift Build has the one of Linux in itself.
pub fn of_a_mac(sdk: &IosSdk, cache: &Path) -> Result<Option<PathBuf>, String> {
    const NAME: &str = "MacOSX.platform";
    let platforms = sdk.root.ancestors().nth(4);
    let Some(platform) = platforms.map(|it| it.join(NAME)).filter(|it| it.is_dir()) else {
        return Ok(None);
    };
    let folder = cache.join(name_for(&platform.display().to_string()));
    let made = fs::create_dir_all(&folder)
        .and_then(|()| std::os::unix::fs::symlink(platform, folder.join(NAME)));
    match made {
        Err(error) if error.kind() != ErrorKind::AlreadyExists => {
            Err(format!("{}: {error}", folder.display()))
        }
        _ => Ok(Some(folder)),
    }
}

/// The name of a folder for what `key` describes.
fn name_for(key: &str) -> String {
    let hash = crate::sign::sha256(key.as_bytes());
    hash[..8].iter().map(|byte| format!("{byte:02x}")).collect()
}

fn build_of(sdk: &Path) -> Option<String> {
    let version = sdk.join("System/Library/CoreServices/SystemVersion.plist");
    crate::xcodebuild::plist_value(&version, "ProductBuildVersion")
}

fn name_of(sdk: &IosSdk) -> &'static str {
    if sdk.simulator {
        "iPhoneSimulator"
    } else {
        "iPhoneOS"
    }
}

/// `XCTest` and the other libraries for tests, which are beside the SDKs of a platform and not in
/// one. They are there when somebody copied them with the SDK.
fn libraries_for_tests(sdk: &Path) -> Vec<PathBuf> {
    let developer = sdk.parent().filter(|it| it.ends_with("Developer/SDKs"));
    let developer = developer.and_then(Path::parent).into_iter();
    developer
        .flat_map(|it| ["Library", "usr"].map(|name| it.join(name)))
        .filter(|folder| folder.is_dir())
        .collect()
}

/// The program of an extension that has only stickers. It is in a prepared SDK, or for an SDK in
/// Xcode in the folder of the platform.
pub(super) fn sticker_program(sdk: &Path) -> Option<PathBuf> {
    let platform = sdk.ancestors().nth(3).unwrap_or(sdk);
    let places = [sdk, platform].map(|it| it.join(STICKER_PROGRAM));
    places.into_iter().find(|it| it.is_file())
}

/// What the folder of a platform has links to.
struct Linked {
    root: PathBuf,
    libraries: Vec<PathBuf>,
    program: Option<PathBuf>,
}

fn write(
    folder: &Path,
    name: &str,
    linked: &Linked,
    build: &str,
    info: &str,
) -> std::io::Result<()> {
    let platform = folder.join(format!("{name}.platform"));
    let sdks = platform.join("Developer/SDKs");
    fs::create_dir_all(&sdks)?;
    std::os::unix::fs::symlink(&linked.root, sdks.join(format!("{name}.sdk")))?;
    for library in &linked.libraries {
        let name = library.file_name().unwrap_or_default();
        std::os::unix::fs::symlink(library, platform.join("Developer").join(name))?;
    }
    if let Some(program) = &linked.program {
        let link = platform.join(STICKER_PROGRAM);
        fs::create_dir_all(link.parent().unwrap_or(&platform))?;
        std::os::unix::fs::symlink(program, link)?;
    }
    fs::write(platform.join("Info.plist"), info)?;
    let version = dict([("ProductBuildVersion", text(build))]);
    fs::write(platform.join("version.plist"), to_xml(&version))
}

fn text(value: &str) -> Plist {
    Plist::String(value.to_string())
}

fn dict<const N: usize>(entries: [(&str, Plist); N]) -> Plist {
    let entries = entries.map(|(key, value)| (key.to_string(), value));
    Plist::Dict(PlistDict::from_entries(entries.into()))
}

/// What Swift Build has to know about the platform. The values are the ones of Xcode 27.2, and
/// `$(…)` is a setting of the build.
fn info(sdk: &IosSdk) -> Plist {
    let name = name_of(sdk);
    let lower = name.to_ascii_lowercase();
    let mut defaults = vec![
        ("ARCHS", "$(ARCHS_STANDARD)"),
        ("COMPRESS_PNG_FILES", "YES"),
        ("DEBUG_INFORMATION_FORMAT", "dwarf-with-dsym"),
        ("DEFAULT_COMPILER", "com.apple.compilers.llvm.clang.1_0"),
        (
            "DEPLOYMENT_TARGET_SETTING_NAME",
            "IPHONEOS_DEPLOYMENT_TARGET",
        ),
        ("GCC_WARN_64_TO_32_BIT_CONVERSION[arch=*64]", "YES"),
        ("INFOPLIST_OUTPUT_FORMAT", "binary"),
        ("PLIST_FILE_OUTPUT_FORMAT", "binary"),
        ("SDKROOT", &lower),
        ("STRINGS_FILE_OUTPUT_ENCODING", "binary"),
        ("TARGETED_DEVICE_FAMILY", "1"),
    ];
    let mut overrides = vec![
        ("DEBUG_INFORMATION_FORMAT", "dwarf-with-dsym"),
        ("SDKROOT", &lower),
    ];
    if sdk.simulator {
        defaults.extend([
            ("AD_HOC_CODE_SIGNING_ALLOWED", "NO"),
            ("CODE_SIGNING_ALLOWED", "NO"),
            (
                "CODE_SIGN_CONTEXT_CLASS",
                "XCiPhoneSimulatorCodeSignContext",
            ),
            ("GCC_OBJC_LEGACY_DISPATCH", "YES"),
            ("OBJC_ABI_VERSION", "2"),
        ]);
        overrides.extend([
            ("ARCHS", "$(ARCHS_STANDARD)"),
            ("VALID_ARCHS", "$(ARCHS_STANDARD)"),
        ]);
    } else {
        defaults.push(("CODE_SIGN_CONTEXT_CLASS", "XCiPhoneOSCodeSignContext"));
    }
    let settings = |all: Vec<(&str, &str)>| {
        let entries = all
            .into_iter()
            .map(|(key, value)| (key.into(), text(value)));
        Plist::Dict(PlistDict::from_entries(entries.collect()))
    };
    // The keys that Xcode adds to the `Info.plist` of an app. Linux has no version of macOS, so that
    // key is left out there.
    let mut additional = dict([
        (
            "BuildMachineOSBuild",
            text("$(MAC_OS_X_PRODUCT_BUILD_VERSION)"),
        ),
        ("CFBundleSupportedPlatforms", Plist::Array(vec![text(name)])),
        ("DTCompiler", text("$(GCC_VERSION)")),
        ("DTPlatformBuild", text("$(PLATFORM_PRODUCT_BUILD_VERSION)")),
        ("DTPlatformName", text(&lower)),
        ("DTPlatformVersion", text(&sdk.version)),
        ("DTSDKBuild", text("$(SDK_PRODUCT_BUILD_VERSION)")),
        ("DTSDKName", text("$(SDK_NAME)")),
        (
            "MinimumOSVersion",
            text("$($(DEPLOYMENT_TARGET_SETTING_NAME))"),
        ),
    ]);
    // Swift Build has a made-up version of Xcode in its settings. This is the one of the SDK.
    if let (Plist::Dict(additional), Some(xcode)) = (&mut additional, &sdk.xcode) {
        additional.insert("DTXcode", text(&xcode.number));
        additional.insert("DTXcodeBuild", text(&xcode.build));
    }
    let identifier = format!("com.apple.platform.{lower}");
    let description = if sdk.simulator {
        "iOS Simulator"
    } else {
        "iOS"
    };
    // Without these names, Swift Build does not know that a platform is a simulator.
    let family = dict([
        ("Device", text("iphoneos")),
        ("Simulator", text("iphonesimulator")),
    ]);
    let is_deployment_platform = if sdk.simulator { "NO" } else { "YES" };
    dict([
        ("Type", text("Platform")),
        ("Name", text(&lower)),
        ("Identifier", text(&identifier)),
        ("CFBundleIdentifier", text(&identifier)),
        ("Description", text(description)),
        ("FamilyDisplayName", text("iOS")),
        ("FamilyIdentifier", text("iphoneos")),
        ("FamilyName", text("iOS")),
        ("FamilyPlatforms", family),
        ("IsDeploymentPlatform", text(is_deployment_platform)),
        ("MinimumSDKVersion", text(&sdk.version)),
        ("Version", text(&sdk.version)),
        ("AdditionalInfo", additional),
        ("DefaultProperties", settings(defaults)),
        ("OverrideProperties", settings(overrides)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ios::XcodeVersion;

    #[test]
    fn an_sdk_has_one_folder_with_its_platform() {
        let folder = std::env::temp_dir().join("paron_platforms");
        let _ = fs::remove_dir_all(&folder);
        let sdk = |simulator| {
            let root = folder.join(if simulator { "sim.sdk" } else { "device.sdk" });
            let services = root.join("System/Library/CoreServices");
            fs::create_dir_all(&services).unwrap();
            let version = dict([("ProductBuildVersion", text("24B8118"))]);
            fs::write(services.join("SystemVersion.plist"), to_xml(&version)).unwrap();
            if simulator {
                let program = root.join(STICKER_PROGRAM);
                fs::create_dir_all(program.parent().unwrap()).unwrap();
                fs::write(program, "program").unwrap();
            }
            IosSdk {
                root,
                name: "iOS 27.2".to_string(),
                version: "27.2".to_string(),
                simulator,
                xcode: None,
            }
        };
        let cache = folder.join("cache");
        let simulator = make(&sdk(true), &cache).unwrap();
        assert_eq!(make(&sdk(true), &cache).unwrap(), simulator);
        let device = make(&sdk(false), &cache).unwrap();
        assert_ne!(device, simulator);
        // Nothing unfinished stays.
        assert_eq!(fs::read_dir(&cache).unwrap().count(), 2);

        let platform = simulator.join("iPhoneSimulator.platform");
        let link = platform.join("Developer/SDKs/iPhoneSimulator.sdk");
        assert_eq!(
            fs::canonicalize(link).unwrap(),
            fs::canonicalize(folder.join("sim.sdk")).unwrap()
        );
        let value = |file: &str, key| crate::xcodebuild::plist_value(&platform.join(file), key);
        assert_eq!(value("Info.plist", "Name").unwrap(), "iphonesimulator");
        assert_eq!(
            value("version.plist", "ProductBuildVersion").unwrap(),
            "24B8118"
        );
        // Swift Build looks for the program of an extension with stickers there.
        let program = fs::read_to_string(platform.join(STICKER_PROGRAM));
        assert_eq!(program.unwrap(), "program");
        let device = device.join("iPhoneOS.platform");
        assert!(device.join("Info.plist").is_file());
        assert!(!device.join(STICKER_PROGRAM).exists());
        fs::remove_dir_all(&folder).unwrap();
    }

    /// On a Mac with Xcode. Its version of the SDK can be another one.
    #[test]
    fn a_platform_is_described_as_in_xcode() {
        let developer = std::env::var("DEVELOPER_DIR")
            .unwrap_or_else(|_| "/Applications/Xcode.app/Contents/Developer".into());
        for simulator in [false, true] {
            let sdk = IosSdk {
                root: PathBuf::new(),
                name: String::new(),
                version: String::new(),
                simulator,
                xcode: Some(XcodeVersion {
                    version: "27.2".to_string(),
                    number: "2720".to_string(),
                    build: "27B52".to_string(),
                }),
            };
            let name = name_of(&sdk);
            let file = format!("{developer}/Platforms/{name}.platform/Info.plist");
            let Ok(file) = fs::read(file) else {
                eprintln!("skipping: no Xcode");
                return;
            };
            let Plist::Dict(theirs) = crate::formats::plist::parse_any(&file).unwrap() else {
                panic!("no dictionary");
            };
            let Plist::Dict(ours) = info(&sdk) else {
                panic!("no dictionary");
            };
            let Some(Plist::Dict(additional)) = ours.get("AdditionalInfo") else {
                panic!("no keys for the Info.plist of an app");
            };
            for (key, value) in [("DTXcode", "2720"), ("DTXcodeBuild", "27B52")] {
                assert_eq!(additional.get(key), Some(&text(value)));
            }
            // What Swift Build reads, and what is not a version.
            for key in [
                "Type",
                "Name",
                "Identifier",
                "Description",
                "FamilyName",
                "FamilyDisplayName",
                "FamilyIdentifier",
                "FamilyPlatforms",
                "IsDeploymentPlatform",
                "DefaultProperties",
                "OverrideProperties",
            ] {
                let sorted = |all: &PlistDict| {
                    let mut value = all.get(key).cloned();
                    if let Some(Plist::Dict(value)) = &mut value {
                        let mut entries = value.entries().to_vec();
                        entries.sort_by(|a, b| a.0.cmp(&b.0));
                        *value = PlistDict::from_entries(entries);
                    }
                    value
                };
                // The device is one by default.
                let default = (key == "IsDeploymentPlatform").then(|| text("YES"));
                assert_eq!(
                    sorted(&ours),
                    sorted(&theirs).or(default),
                    "{key} of {name}"
                );
            }
        }
    }
}
