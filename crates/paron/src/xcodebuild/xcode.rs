//! On a Mac, Apple's `xcodebuild` builds. Every Mac with an SDK has it, and it does all that a
//! project can ask.

use std::path::PathBuf;
use std::process::Command;

use super::{Action, EXIT_FAILED, EXIT_USAGE, Failure, Invocation, absolute, name_of};

/// Not the one that `paron tools` writes, which would start this program again.
const XCRUN: &str = "/usr/bin/xcrun";

/// Whether Xcode builds here. With `PARON_SWIFT_BUILD`, a Mac builds as Linux does.
pub(super) fn is_used() -> bool {
    let chosen = std::env::var_os("PARON_SWIFT_BUILD").is_some_and(|it| !it.is_empty());
    cfg!(target_os = "macos") && !chosen && crate::swift_build::find().is_err()
}

/// Build, archive or show the settings with Xcode, and return its exit code.
pub(super) fn run(args: &[String], invocation: &Invocation) -> i32 {
    match try_run(args, invocation) {
        Ok(status) => status,
        Err(error) => {
            eprintln!("xcodebuild: error: {error}");
            error.1
        }
    }
}

fn try_run(args: &[String], invocation: &Invocation) -> Result<i32, Failure> {
    let failed = |message: String| Failure(message, EXIT_FAILED);
    let archive = archive_path(invocation)?;
    let has_identity = std::env::var_os("PARON_IDENTITY").is_some_and(|it| !it.is_empty());
    if has_identity && invocation.action != Action::ShowBuildSettings {
        eprintln!("paron: warning: Xcode signs with the keychain, and not with PARON_IDENTITY");
    }
    let status = Command::new(XCRUN)
        .arg("xcodebuild")
        .args(arguments(args, invocation)?)
        .status()
        .map_err(|error| failed(format!("cannot start the xcodebuild of Xcode: {error}")))?;
    if let (true, Action::Archive, Some(ipa)) =
        (status.success(), &invocation.action, &invocation.ipa_path)
    {
        let app = super::only_app(&archive.join("Products/Applications"))?;
        crate::archive::write_ipa(&app, ipa).map_err(|error| failed(error.to_string()))?;
        println!("    Export {}", ipa.display());
    }
    Ok(status.code().unwrap_or(EXIT_FAILED))
}

/// The product of the target that the arguments name.
pub(super) fn product(args: &[String], invocation: &Invocation) -> Result<PathBuf, Failure> {
    let failed = |message: &str| {
        let message = format!("the settings from the xcodebuild of Xcode: {message}");
        Failure(message, EXIT_FAILED)
    };
    let output = Command::new(XCRUN)
        .arg("xcodebuild")
        .args(arguments(args, invocation)?)
        .args(["-showBuildSettings", "-json"])
        .output()
        .map_err(|error| failed(&error.to_string()))?;
    if !output.status.success() {
        return Err(failed(&String::from_utf8_lossy(&output.stderr)));
    }
    let targets: serde_json::Value =
        serde_json::from_slice(&output.stdout).map_err(|error| failed(&error.to_string()))?;
    let mut targets = targets.as_array().into_iter().flatten();
    let target = targets.find(|it| it["target"].as_str() == invocation.target.as_deref());
    let target = target.ok_or_else(|| failed("the target is not in them"))?;
    let setting = |name: &str| {
        let value = target["buildSettings"][name].as_str();
        value.ok_or_else(|| failed(&format!("there is no {name}")))
    };
    Ok(PathBuf::from(setting("TARGET_BUILD_DIR")?).join(setting("FULL_PRODUCT_NAME")?))
}

fn archive_path(invocation: &Invocation) -> Result<PathBuf, Failure> {
    if let Some(path) = &invocation.archive_path {
        return absolute(path);
    }
    let name = invocation.scheme.clone().or(invocation.target.clone());
    let name = name.unwrap_or_else(|| name_of(invocation.project_folder()));
    absolute(&invocation.build_dir().join(format!("{name}.xcarchive")))
}

/// The arguments for Apple's tool. It does not know the options of `paron`, and the products go
/// into the same folder as on Linux.
fn arguments(args: &[String], invocation: &Invocation) -> Result<Vec<String>, Failure> {
    let mut all = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--identity" | "--profile" | "--certificate-chain" => {
                let message = format!(
                    "'{arg}' is for Linux. On a Mac, Xcode signs with the keychain, and with the \
                     settings CODE_SIGN_IDENTITY, PROVISIONING_PROFILE_SPECIFIER and \
                     DEVELOPMENT_TEAM"
                );
                return Err(Failure(message, EXIT_USAGE));
            }
            "--sdk-root" => {
                let message = "'--sdk-root' is for Linux. On a Mac, Xcode uses its own SDK";
                return Err(Failure(message.into(), EXIT_USAGE));
            }
            "--team" => all.extend(iter.next().map(|it| format!("DEVELOPMENT_TEAM={it}"))),
            "-project" => {
                iter.next();
                // `paron` also takes the file inside.
                all.push(arg.clone());
                all.push(invocation.project_folder().display().to_string());
            }
            "--ipa" | "-derivedDataPath" | "-archivePath" | "--archive-path" => {
                iter.next();
            }
            _ => all.push(arg.clone()),
        }
    }
    let folder = absolute(&invocation.build_dir())?;
    if invocation.scheme.is_some() {
        all.extend(["-derivedDataPath".into(), folder.display().to_string()]);
    } else {
        // Xcode takes `-derivedDataPath` only with a scheme.
        for (name, below) in [
            ("SYMROOT", "Build/Products"),
            ("OBJROOT", "Build/Intermediates.noindex"),
        ] {
            if !invocation.settings.contains_key(name) {
                all.push(format!("{name}={}", folder.join(below).display()));
            }
        }
    }
    if invocation.action == Action::Archive {
        let archive = archive_path(invocation)?.display().to_string();
        all.extend(["-archivePath".into(), archive]);
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn translated(line: &str) -> Result<String, Failure> {
        let args: Vec<String> = line.split(' ').map(String::from).collect();
        let invocation = super::super::parse(&args).unwrap();
        arguments(&args, &invocation).map(|it| it.join(" "))
    }

    #[test]
    fn the_products_go_where_they_go_on_linux() {
        let line = "-project /a/App.xcodeproj -scheme App -destination id=1 build";
        let expected = format!("{line} -derivedDataPath /a/.build");
        assert_eq!(translated(line), Ok(expected));
        let line = "-workspace /w/App.xcworkspace -scheme App";
        let expected = format!("{line} -derivedDataPath /w/.build");
        assert_eq!(translated(line), Ok(expected));
        let start = "-project /a/App.xcodeproj -target App";
        assert_eq!(
            translated(&format!("{start} -derivedDataPath /d SYMROOT=/mine")),
            Ok(format!(
                "{start} SYMROOT=/mine OBJROOT=/d/Build/Intermediates.noindex"
            ))
        );
    }

    #[test]
    fn the_options_of_paron_become_those_of_xcode() {
        assert_eq!(
            translated(
                "archive -project /a/App.xcodeproj/project.pbxproj -scheme App --team T1 --ipa /i"
            ),
            Ok(
                "archive -project /a/App.xcodeproj -scheme App DEVELOPMENT_TEAM=T1 \
                 -derivedDataPath /a/.build -archivePath /a/.build/App.xcarchive"
                    .to_string()
            )
        );
        for option in [
            "--identity",
            "--profile",
            "--certificate-chain",
            "--sdk-root",
        ] {
            let error = translated(&format!("-project /a/App.xcodeproj {option} x")).unwrap_err();
            assert!(error.0.contains(option), "{error}");
            assert_eq!(error.1, EXIT_USAGE);
        }
    }
}
