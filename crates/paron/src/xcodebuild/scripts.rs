//! The scripts that a scheme runs before and after an action.
//!
//! The order, the environment, the folder and what a failure changes are as with `xcodebuild` of
//! Xcode 27.2.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};

use super::{Action, scope_of};
use super::{EXIT_FAILED, Failure, Invocation, absolute, configuration_of, project_in_scheme};
use crate::pbxproj::PbxProject;
use crate::scheme::Script;
use crate::standin::signing::PrivateFile;

/// Run all scripts in their order. One that fails does not stop the next ones.
///
/// `when` is `pre` or `post`, and `archive` is the archive that is there now.
pub(super) fn run(
    scripts: &[Script],
    when: &str,
    project: &PbxProject,
    invocation: &Invocation,
    archive: Option<&Path>,
) -> Result<(), Failure> {
    if !scripts.is_empty() && !invocation.quiet {
        println!("Run {when}-actions\n");
    }
    let mut failed = Vec::new();
    for script in scripts {
        let done = environment(script, project, invocation, archive)
            .and_then(|it| start(script, &it, invocation.quiet));
        if let Err(Failure(error, _)) = done {
            failed.push(format!(
                "the script '{}' of the scheme '{}' failed: {error}",
                script.title,
                invocation.scheme.as_deref().unwrap_or_default()
            ));
        }
    }
    match failed.is_empty() {
        true => Ok(()),
        false => Err(Failure(failed.join("\n"), EXIT_FAILED)),
    }
}

fn start(
    script: &Script,
    environment: &BTreeMap<String, String>,
    quiet: bool,
) -> Result<(), Failure> {
    let folder = std::env::temp_dir();
    let file = folder.join(format!("SchemeScriptAction-{}.sh", std::process::id()));
    let failed = |error: std::io::Error| Failure(error.to_string(), EXIT_FAILED);
    let file = PrivateFile::write(file, &script.text).map_err(failed)?;
    if !quiet {
        println!("SchemeAction {}", script.title.replace(' ', "\\ "));
        println!("    {} {}", script.shell, file.0.display());
    }
    let status = Command::new(&script.shell)
        .arg(&file.0)
        .current_dir(&folder)
        .envs(environment)
        // This can have a password.
        .env_remove("PARON_IDENTITY")
        .stdin(Stdio::null())
        .status()
        .map_err(|error| {
            let message = format!("cannot start {}: {error}", script.shell);
            Failure(message, EXIT_FAILED)
        })?;
    if !quiet {
        println!();
    }
    match status.success() {
        true => Ok(()),
        false => Err(Failure(status.to_string(), EXIT_FAILED)),
    }
}

/// What a script gets beside the environment of this process.
fn environment(
    script: &Script,
    project: &PbxProject,
    invocation: &Invocation,
    archive: Option<&Path>,
) -> Result<BTreeMap<String, String>, Failure> {
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let mut environment = match &script.settings_from {
        Some((container, target)) => {
            let folder = project_in_scheme(invocation.scheme_folder(), container.as_deref());
            let configuration = configuration_of(project, invocation);
            settings(&folder, target, &configuration, invocation)?
        }
        None => BTreeMap::new(),
    };
    let workspace = match &invocation.workspace {
        Some(workspace) => workspace.clone(),
        None => invocation.project_folder().join("project.xcworkspace"),
    };
    let scheme = invocation.scheme.clone().unwrap_or_default();
    environment.extend([
        ("SCHEME_NAME".to_string(), scheme),
        ("SCHEME_ACTION_NAME".to_string(), script.title.clone()),
        ("WORKSPACE_PATH".to_string(), text(&absolute(&workspace)?)),
    ]);
    if let Some(archive) = archive {
        for (name, path) in [
            ("ARCHIVE_PATH", archive.to_path_buf()),
            ("ARCHIVE_PRODUCTS_PATH", archive.join("Products")),
            ("ARCHIVE_DSYMS_PATH", archive.join("dSYMs")),
        ] {
            environment.insert(name.to_string(), text(&path));
        }
    }
    Ok(environment)
}

/// The settings of a target, as `-showBuildSettings` shows them.
fn settings(
    folder: &Path,
    target: &str,
    configuration: &str,
    invocation: &Invocation,
) -> Result<BTreeMap<String, String>, Failure> {
    let failed = |error: String| Failure(error, EXIT_FAILED);
    let (project, _) = crate::xcproj::open(folder).map_err(|error| failed(error.to_string()))?;
    let (mut scope, folders) = scope_of(&project, folder, target, configuration, invocation, true)?;
    let resolve = |scope: &_| {
        let settings = project.resolve_settings_in(target, configuration, scope);
        settings.map_err(|error| failed(error.to_string()))
    };
    let mut settings = resolve(&scope)?;
    // In an archive, the app is in the folder that the installer of a Mac would copy.
    let is_app = settings.text("PRODUCT_TYPE") == "com.apple.product-type.application";
    let place = settings.non_empty("INSTALL_PATH");
    let place = place.or(is_app.then_some("/Applications"));
    if let Some(place) = place.filter(|_| settings.text("SKIP_INSTALL") != "YES")
        && invocation.action == Action::Archive
    {
        let root = folders.installed.display();
        for (name, value) in [
            ("DSTROOT", root.to_string()),
            ("INSTALL_ROOT", root.to_string()),
            ("INSTALL_DIR", format!("{root}{place}")),
            ("TARGET_BUILD_DIR", format!("{root}{place}")),
        ] {
            scope.overrides.insert(name.to_string(), value);
        }
        settings = resolve(&scope)?;
    }
    if invocation.action == Action::Clean {
        let name = "ACTION".to_string();
        settings.settings.insert(name, "clean".to_string());
    }
    Ok(settings.settings)
}
