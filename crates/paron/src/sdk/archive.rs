//! The iOS SDKs of Xcode as one file, to take them from a Mac to Linux.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::ios::{self, IosSdk};

/// The folders in the file, and the names that `xcrun` has for them.
const SDKS: [(&str, &str); 2] = [
    ("iPhoneOS.sdk", "iphoneos"),
    ("iPhoneSimulator.sdk", "iphonesimulator"),
];

/// Pack the SDKs of the Xcode that `xcode-select` names. Returns what to say.
pub(super) fn pack() -> Result<String, String> {
    let folder = Folder::make(std::env::temp_dir())?;
    for (name, platform) in SDKS {
        let output = Command::new("xcrun")
            .args(["--sdk", platform, "--show-sdk-path"])
            .output()
            .map_err(|error| format!("this needs a Mac with Xcode: xcrun: {error}"))?;
        if !output.status.success() {
            let message = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Xcode has no SDK for {platform}: {message}"));
        }
        let source = String::from_utf8_lossy(&output.stdout);
        eprintln!("Copying {}", source.trim());
        ios::prepare_stubs(Path::new(source.trim()), &folder.0.join(name))
            .map_err(|error| format!("{}: {error}", source.trim()))?;
    }
    let sdk = IosSdk::open(&folder.0.join(SDKS[0].0))?;
    let file = PathBuf::from(format!("ios-sdk-{}.tar.gz", sdk.version));
    write(&folder.0, &file)?;
    Ok(format!(
        "Made {0}. Do not publish it: it is a part of Xcode.\n\
         Copy it to the Linux machine, and there run: paron sdk install {0}",
        file.display()
    ))
}

fn write(folder: &Path, file: &Path) -> Result<(), String> {
    let mut command = Command::new("tar");
    if cfg!(target_os = "macos") {
        // Without what only a Mac knows. The tar of Linux warns about it, once for each file.
        command.args(["--no-mac-metadata", "--no-xattrs", "--no-fflags"]);
    }
    // It gets its name at the end, so that a part of a file never looks like all of it.
    let part = PathBuf::from(format!("{}.part", file.display()));
    let names = SDKS.map(|(name, _)| name);
    let made = run(command
        .arg("-czf")
        .arg(&part)
        .arg("-C")
        .arg(folder)
        .args(names));
    if made.is_err() {
        let _ = fs::remove_file(&part);
    }
    made?;
    fs::rename(&part, file).map_err(|error| format!("{}: {error}", file.display()))
}

/// Put the SDKs of a file that `pack` made where a build finds them. Returns what to say.
pub(super) fn install(file: &Path, sdks: &Path) -> Result<String, String> {
    if !file.is_file() {
        return Err(format!("there is no file {}", file.display()));
    }
    // In the same place, so that a folder can move from one to the other.
    let folder = Folder::make(sdks.to_path_buf())?;
    run(Command::new("tar")
        .arg("-xzf")
        .arg(file)
        .arg("-C")
        .arg(&folder.0))?;
    // All of them, before the first one takes the place of an older one.
    let mut found = Vec::new();
    for (name, _) in SDKS {
        let sdk = IosSdk::open_if_there(&folder.0.join(name))
            .map_err(|error| format!("{} has a damaged SDK: {error}", file.display()))?;
        found.extend(sdk.map(|sdk| (name, sdk)));
    }
    let mut lines = Vec::new();
    for (name, sdk) in found {
        let place = sdks.join(name);
        let failed = |error| format!("{}: {error}", place.display());
        if place.exists() {
            fs::remove_dir_all(&place).map_err(failed)?;
        }
        fs::rename(&sdk.root, &place).map_err(failed)?;
        lines.push(format!("Installed {} in {}", sdk.name, place.display()));
    }
    if lines.is_empty() {
        return Err(format!(
            "{} has no iOS SDK. Make the file with `paron sdk pack` on a Mac",
            file.display()
        ));
    }
    Ok(lines.join("\n"))
}

fn run(command: &mut Command) -> Result<(), String> {
    let status = command.status().map_err(|error| format!("tar: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("tar stopped with {status}"))
    }
}

/// A folder that goes away at the end, also after an error.
struct Folder(PathBuf);

impl Folder {
    fn make(parent: PathBuf) -> Result<Self, String> {
        let folder = parent.join(format!("paron-sdk-{}", std::process::id()));
        // One that was stopped before can have the same number.
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&parent)
            .and_then(|()| fs::create_dir(&folder))
            .map_err(|error| format!("{}: {error}", folder.display()))?;
        Ok(Self(folder))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sdks(folder: &Path, version: &str) {
        for (name, _) in SDKS {
            let settings = format!(r#"{{"DisplayName": "iOS {version}", "Version": "{version}"}}"#);
            fs::create_dir_all(folder.join(name)).unwrap();
            fs::write(folder.join(name).join("SDKSettings.json"), settings).unwrap();
        }
    }

    #[test]
    fn a_packed_sdk_takes_the_place_of_the_older_one() {
        let work = std::env::temp_dir().join(format!("paron_archive_{}", std::process::id()));
        let (source, installed) = (work.join("source"), work.join("sdks"));
        sdks(&source, "27.2");
        sdks(&installed, "26.0");
        fs::write(installed.join("iPhoneOS.sdk/old"), "").unwrap();
        let file = work.join("sdk.tar.gz");
        write(&source, &file).unwrap();

        let message = install(&file, &installed).unwrap();
        assert!(message.contains("Installed iOS 27.2 in "), "{message}");
        for (name, _) in SDKS {
            let sdk = IosSdk::open(&installed.join(name)).unwrap();
            assert_eq!(sdk.version, "27.2");
        }
        assert!(!installed.join("iPhoneOS.sdk/old").exists());
        assert_eq!(fs::read_dir(&installed).unwrap().count(), SDKS.len());
        fs::remove_dir_all(&work).unwrap();
    }

    #[test]
    fn a_file_without_an_sdk_changes_nothing() {
        let work = std::env::temp_dir().join(format!("paron_no_sdk_{}", std::process::id()));
        let (source, installed) = (work.join("source"), work.join("sdks"));
        for (name, _) in SDKS {
            fs::create_dir_all(source.join(name)).unwrap();
        }
        sdks(&installed, "26.0");
        let file = work.join("sdk.tar.gz");
        write(&source, &file).unwrap();
        // What an install left that was stopped, with the number of this process.
        let left = installed.join(format!("paron-sdk-{}", std::process::id()));
        sdks(&left, "1.0");

        let error = install(&file, &installed).unwrap_err();
        assert!(error.contains("paron sdk pack"), "{error}");
        let sdk = IosSdk::open(&installed.join("iPhoneOS.sdk")).unwrap();
        assert_eq!(sdk.version, "26.0");
        assert_eq!(fs::read_dir(&installed).unwrap().count(), SDKS.len());
        fs::remove_dir_all(&work).unwrap();
    }

    #[test]
    fn a_file_with_a_damaged_sdk_changes_nothing() {
        let work = std::env::temp_dir().join(format!("paron_damaged_{}", std::process::id()));
        let (source, installed) = (work.join("source"), work.join("sdks"));
        sdks(&source, "27.2");
        sdks(&installed, "26.0");
        // The other one is good, and is not installed either.
        fs::write(source.join(SDKS[1].0).join("SDKSettings.json"), "{").unwrap();
        let file = work.join("sdk.tar.gz");
        write(&source, &file).unwrap();

        let error = install(&file, &installed).unwrap_err();
        assert!(error.contains("has a damaged SDK"), "{error}");
        assert!(error.contains(SDKS[1].0), "{error}");
        for (name, _) in SDKS {
            let sdk = IosSdk::open(&installed.join(name)).unwrap();
            assert_eq!(sdk.version, "26.0");
        }
        fs::remove_dir_all(&work).unwrap();
    }

    #[test]
    fn an_error_leaves_no_new_files() {
        let work = std::env::temp_dir().join(format!("paron_missing_{}", std::process::id()));
        fs::create_dir_all(&work).unwrap();
        let error = install(&work.join("missing"), &work.join("sdks")).unwrap_err();
        assert!(error.contains("there is no file"), "{error}");
        // Without the folders of the SDKs, tar stops.
        write(&work, &work.join("sdk.tar.gz")).unwrap_err();
        assert_eq!(fs::read_dir(&work).unwrap().count(), 0);
        fs::remove_dir_all(&work).unwrap();
    }
}
