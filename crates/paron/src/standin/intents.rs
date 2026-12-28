//! `appintentsmetadataprocessor`, which describes the App Intents of an app for the system.

use std::fs;
use std::io::Result;
use std::path::Path;

use super::binaries::value;
use super::refused;
use crate::app_intents::{self, Target};
use crate::settings::split_words;

/// What `paron check` says about an app with App Intents. Only a build knows them.
pub(crate) const APP_INTENTS: &str = "Paron describes only a part of App Intents for Siri, Shortcuts \
     and Spotlight. The build names what it leaves out";

/// `appintentsmetadataprocessor --output <resources of the app> --swift-const-vals-list <file> …`:
/// describe the App Intents for the system, in `Metadata.appintents`.
pub(super) fn describe(args: &[String]) -> Result<i32> {
    let (mut output, mut minimum_os, mut xcode, mut values, mut libraries) =
        (None, None, None, None, None);
    let mut is_off = false;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--output" => output = Some(value(arg, &mut args)?),
            "--deployment-target" => minimum_os = Some(value(arg, &mut args)?),
            "--xcode-version" => xcode = Some(value(arg, &mut args)?),
            // There is one for each architecture, with the same files in it.
            "--swift-const-vals-list" => values = Some(value(arg, &mut args)?),
            "--static-metadata-file-list" => libraries = Some(value(arg, &mut args)?),
            "-d" => is_off = true,
            "--binary-file"
            | "--bundle-identifier"
            | "--dependency-file"
            | "--metadata-file-list"
            | "--module-name"
            | "--platform-family"
            | "--sdk-root"
            | "--source-file-list"
            | "--stringsdata-file"
            | "--target-triple"
            | "--toolchain-dir" => {
                value(arg, &mut args)?;
            }
            "--app-shortcuts-app-name-override"
            | "--compile-time-extraction"
            | "--deployment-aware-processing"
            | "--force"
            | "--force-metadata-output"
            | "--no-app-shortcuts-localization"
            | "--quiet-warnings" => {}
            _ => return Err(refused(format!("the option {arg} is not supported"))),
        }
    }
    let missing = |option: &str| refused(format!("there is no {option}"));
    let folder = Path::new(output.ok_or_else(|| missing("--output"))?).join("Metadata.appintents");
    // From a build before this one.
    if folder.exists() {
        fs::remove_dir_all(&folder)?;
    }
    if is_off {
        return Ok(0);
    }
    let target = Target {
        minimum_os: minimum_os.ok_or_else(|| missing("--deployment-target"))?,
        xcode: xcode.ok_or_else(|| missing("--xcode-version"))?,
    };
    let list = fs::read_to_string(values.ok_or_else(|| missing("--swift-const-vals-list"))?)?;
    // A path in the list can have quotes and backslashes, as in a shell.
    let files = split_words(&list).into_iter();
    let files = files.map(|file| Ok(serde_json::from_slice(&fs::read(file)?)?));
    let description = app_intents::describe(&files.collect::<Result<Vec<_>>>()?, target);
    for message in description.warnings.iter().chain(&description.errors) {
        println!("{message}");
    }
    if let Some(list) = libraries {
        for library in split_words(&fs::read_to_string(list)?) {
            if Path::new(&library).exists() {
                println!(
                    "warning: the App Intents of a static library are not in the description of \
                     the app, so the system does not find them: {library}"
                );
            }
        }
    }
    if !description.errors.is_empty() {
        return Ok(1);
    }
    if let Some(actions) = description.actions {
        fs::create_dir_all(&folder)?;
        fs::write(folder.join("extract.actionsdata"), actions.to_string())?;
        fs::write(folder.join("version.json"), app_intents::version(target))?;
    }
    Ok(0)
}

/// Whether a Swift file imports `AppIntents`. A build then describes the intents
/// for the system.
pub(crate) fn imports_app_intents(path: &Path) -> bool {
    path.extension().is_some_and(|it| it == "swift")
        && fs::read_to_string(path).is_ok_and(|text| {
            text.lines().any(|line| {
                let code = line.split("//").next().unwrap_or_default();
                let words = code.split([' ', '\t', ';', '.']);
                let mut words = words.filter(|word| !word.is_empty());
                // `import struct AppIntents.IntentParameter` is one too.
                words.any(|word| word == "import") && words.any(|word| word == "AppIntents")
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fixtures::fixture;

    /// A call as Swift Build makes it, for a file of `fixtures/AppIntents`. The answer is the exit
    /// status.
    fn describe_file(folder: &Path, source: &str) -> i32 {
        let values = fixture("AppIntents").join(format!("{source}.swiftconstvalues"));
        // The compiler writes it into a folder of the project, whose name can have a space.
        fs::copy(values, folder.join("values of it")).unwrap();
        let path = |name: &str| folder.join(name).to_str().unwrap().to_string();
        let list = path("values of it").replace(' ', "\\ ");
        fs::write(folder.join("list"), format!("{list}\n")).unwrap();
        let args = [
            "--toolchain-dir",
            "/toolchain",
            "--xcode-version",
            "27B52",
            "--deployment-target",
            "17.0",
            "--output",
            &path("App.app"),
            "--swift-const-vals-list",
            &path("list"),
            "--swift-const-vals-list",
            &path("list"),
            "--compile-time-extraction",
        ];
        describe(&args.map(str::to_string)).unwrap()
    }

    #[test]
    fn the_description_is_in_the_app_until_there_are_no_intents() {
        let folder = std::env::temp_dir().join("paron_intents_description");
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let metadata = folder.join("App.app/Metadata.appintents");
        assert_eq!(describe_file(&folder, "Intents"), 0);
        let actions = fs::read(metadata.join("extract.actionsdata")).unwrap();
        let actions: serde_json::Value = serde_json::from_slice(&actions).unwrap();
        assert_eq!(actions["actions"]["Smallest"]["title"]["key"], "Smallest");
        assert!(metadata.join("version.json").exists());
        assert_eq!(describe_file(&folder, "Errors"), 1);
        assert!(!metadata.exists());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn an_option_that_is_not_known_is_an_error() {
        describe(&["--new-option".to_string()]).unwrap_err();
    }
}
