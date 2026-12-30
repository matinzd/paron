//! The scripts that a scheme runs before and after a build and an archive.
//!
//! The order, the environment and what a failure changes are as with `xcodebuild` of Xcode 27.2.
//! A script that needs more than this does not run, with a warning.

use std::collections::BTreeMap;
use std::hash::{BuildHasher as _, RandomState};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::{Action, EXIT_FAILED, EXIT_INTERRUPTED, Failure, Invocation, absolute};
use super::{sdk_of_build, settings_of_build, settings_of_target, targets_of};
use crate::pbxproj::PbxProject;
use crate::scheme::{Script, Scripts};
use crate::settings::ResolvedSettings;
use crate::standin::signing::PrivateFile;
use crate::swift_build::{other_system, sdk_name};

/// A script, and what it gets beside the environment of this process.
pub(super) struct Ready {
    script: Script,
    environment: BTreeMap<String, String>,
}

/// The scripts of an action that can run.
#[derive(Default)]
pub(super) struct AllReady {
    pub(super) before: Vec<Ready>,
    pub(super) after: Vec<Ready>,
    pub(super) run_after_failure: bool,
    /// Why the other ones do not run.
    pub(super) warnings: Vec<String>,
}

impl AllReady {
    pub(super) fn is_empty(&self) -> bool {
        self.before.is_empty() && self.after.is_empty()
    }
}

/// The scripts around a build, which is also a part of an archive.
pub(super) fn of_build(project: &PbxProject, invocation: &Invocation) -> Result<AllReady, Failure> {
    let scheme = invocation.used_scheme().unwrap_or_default();
    prepare(scheme.build_scripts, project, invocation)
}

/// The scripts around an archive. The first ones run after the build.
pub(super) fn of_archive(
    project: &PbxProject,
    invocation: &Invocation,
) -> Result<AllReady, Failure> {
    let scheme = invocation.used_scheme();
    let scheme = scheme.filter(|_| invocation.action == Action::Archive);
    prepare(
        scheme.unwrap_or_default().archive_scripts,
        project,
        invocation,
    )
}

/// Read the settings for the scripts. This is before the first one runs, so none sees what another
/// one writes in an `.xcconfig`.
fn prepare(
    scripts: Option<Result<Scripts, String>>,
    project: &PbxProject,
    invocation: &Invocation,
) -> Result<AllReady, Failure> {
    let scripts = scripts.transpose().map_err(|error| {
        let name = invocation.scheme.as_deref().unwrap_or_default();
        let message = format!("cannot read the scripts of the scheme '{name}': {error}");
        Failure(message, EXIT_FAILED)
    })?;
    let scripts = scripts.unwrap_or_default();
    if scripts == Scripts::default() {
        return Ok(AllReady::default());
    }
    // No script runs for a build that cannot start.
    let targets = targets_of(project, invocation)?;
    let settings = settings_of_build(project, invocation, &targets)?;
    let platform = sdk_of_build(invocation, settings.as_ref())?;
    let mut warnings = Vec::new();
    let mut ready = |scripts: Vec<Script>| {
        let mut all = Vec::new();
        for script in scripts {
            match environment(&script, project, invocation, &targets, platform) {
                Ok(environment) => all.push(Ready {
                    script,
                    environment,
                }),
                Err(reason) => warnings.push(format!(
                    "the script '{}' of the scheme does not run: {reason}",
                    script.title
                )),
            }
        }
        all
    };
    Ok(AllReady {
        before: ready(scripts.before),
        after: ready(scripts.after),
        run_after_failure: scripts.run_after_failure,
        warnings,
    })
}

/// What a script gets, or why it cannot run.
fn environment(
    script: &Script,
    project: &PbxProject,
    invocation: &Invocation,
    targets: &[(PathBuf, String)],
    platform: &str,
) -> Result<BTreeMap<String, String>, String> {
    if !script.is_script {
        return Err("it is not a script".to_string());
    }
    if !Path::new(&script.shell).is_file() {
        let shell = &script.shell;
        let reason = format!("its shell '{shell}' is not on this computer, or has arguments");
        return Err(reason);
    }
    let mut environment = BTreeMap::new();
    if let Some(target) = &script.settings_from {
        let found = target.target.find(project).and_then(|it| it.string("name"));
        let name = found.or_else(|| target.target.name.clone());
        let name = &name.unwrap_or_default();
        let folder = invocation
            .container_of_scheme()
            .with_file_name(&target.project);
        let own = invocation.project_folder().canonicalize().ok();
        let is_own = own.is_some() && folder.canonicalize().ok() == own;
        if !is_own || !targets.iter().any(|(_, it)| it == name) {
            let project = &project.name;
            let reason = format!(
                "its target '{name}' is not an entry of the scheme in the project '{project}'"
            );
            return Err(reason);
        }
        let another = format!("its target '{name}' has another platform than the build");
        let named = [(PathBuf::new(), name.clone())];
        let own = settings_of_build(project, invocation, &named).map_err(|error| error.0)?;
        if !own.is_some_and(|it| is_for_ios(&it, invocation)) {
            return Err(another);
        }
        let (settings, own_platform) =
            settings_of_target(project, invocation, name, true).map_err(|error| error.0)?;
        if own_platform != platform {
            return Err(another);
        }
        environment = settings.settings;
    }
    let workspace = match &invocation.workspace {
        Some(workspace) => workspace.clone(),
        None => invocation.project_folder().join("project.xcworkspace"),
    };
    let workspace = absolute(&workspace)
        .map_err(|error| error.0)?
        .to_string_lossy()
        .into_owned();
    let scheme = invocation.scheme.clone().unwrap_or_default();
    environment.extend([
        ("SCHEME_NAME".to_string(), scheme),
        ("SCHEME_ACTION_NAME".to_string(), script.title.clone()),
        ("WORKSPACE_PATH".to_string(), workspace),
    ]);
    Ok(environment)
}

/// Whether Xcode gives a script the settings for iOS of this target.
fn is_for_ios(settings: &ResolvedSettings, invocation: &Invocation) -> bool {
    if other_system(settings).is_some() {
        return false;
    }
    let supported = settings.list("SUPPORTED_PLATFORMS");
    invocation.has_sdk_option
        || supported.iter().any(|it| it.starts_with("iphone"))
        || sdk_name(settings.text("SDKROOT")).starts_with("iphone")
}

/// Run the scripts before the build in their order. One that fails does not stop the next ones.
pub(super) fn run_before(scripts: &AllReady, invocation: &Invocation) -> Result<(), Failure> {
    run(&scripts.before, "pre", &[], invocation)
}

/// Run the scripts after a build, if they run after this one.
pub(super) fn run_after(
    scripts: &AllReady,
    is_good: bool,
    invocation: &Invocation,
) -> Result<(), Failure> {
    // Xcode gives this only to the scripts that run after each build.
    let result = match (is_good, scripts.run_after_failure) {
        (false, false) => return Ok(()),
        (true, false) => None,
        (true, true) => Some("Succeeded"),
        (false, true) => Some("Failed"),
    };
    let result = result.map(|it| ("IDE_BUILD_OPERATION_RESULT", it.to_string()));
    run(&scripts.after, "post", result.as_slice(), invocation)
}

/// Run the scripts before an archive, or those after it with the place of the archive. As in Xcode,
/// one that fails changes nothing.
pub(super) fn run_for_archive(
    scripts: &[Ready],
    when: &str,
    archive: Option<&Path>,
    invocation: &Invocation,
) {
    let text = |path: PathBuf| path.to_string_lossy().into_owned();
    let more = archive.map(|it| {
        [
            ("ARCHIVE_PATH", text(it.to_path_buf())),
            ("ARCHIVE_PRODUCTS_PATH", text(it.join("Products"))),
            ("ARCHIVE_DSYMS_PATH", text(it.join("dSYMs"))),
        ]
    });
    if let Err(error) = run(
        scripts,
        when,
        more.as_ref().map_or(&[], |it| it),
        invocation,
    ) {
        eprintln!("paron: warning: {error}");
    }
}

/// `more` is what the scripts get beside their own environment.
fn run(
    scripts: &[Ready],
    when: &str,
    more: &[(&str, String)],
    invocation: &Invocation,
) -> Result<(), Failure> {
    if !scripts.is_empty() && !invocation.quiet {
        println!("Run {when}-actions\n");
    }
    let mut failed = Vec::new();
    for ready in scripts {
        if let Err(error) = start(ready, more, invocation.quiet) {
            let title = &ready.script.title;
            failed.push(format!(
                "the script '{title}' of the scheme failed: {error}"
            ));
        }
    }
    match failed.is_empty() {
        true => Ok(()),
        false => {
            let code = match invocation.action {
                Action::Archive => EXIT_INTERRUPTED,
                _ => EXIT_FAILED,
            };
            Err(Failure(failed.join("\n"), code))
        }
    }
}

fn start(ready: &Ready, more: &[(&str, String)], is_quiet: bool) -> Result<(), String> {
    let script = &ready.script;
    // It fails in Xcode too.
    if script.text.is_empty() {
        return Err("it has no text".to_string());
    }
    let folder = std::env::temp_dir();
    // On Linux, the folder is for all users, so nobody can know the name before.
    let name = format!(
        "SchemeScriptAction-{:016x}.sh",
        RandomState::new().hash_one(0)
    );
    // Xcode writes the first line too, so the numbers of the lines are the same.
    let text = format!("#!{}\n{}", script.shell, script.text);
    let file = PrivateFile::write(folder.join(name), &text).map_err(|error| error.to_string())?;
    let mut command = Command::new(&script.shell);
    command
        .arg(&file.0)
        .current_dir(&folder)
        .envs(&ready.environment)
        .envs(more.iter().map(|(name, value)| (name, value)))
        // This can have a password.
        .env_remove("PARON_IDENTITY")
        .stdin(Stdio::inherit());
    let cannot_start = |error| format!("cannot start {}: {error}", script.shell);
    let status = if is_quiet {
        let output = command.output().map_err(cannot_start)?;
        if !output.status.success() {
            for text in [output.stdout, output.stderr] {
                print!("{}", String::from_utf8_lossy(&text));
            }
        }
        output.status
    } else {
        println!("SchemeAction {}", script.title.replace(' ', "\\ "));
        println!("    {} {}", script.shell, file.0.display());
        command.stderr(std::io::stdout());
        let status = command.status().map_err(cannot_start)?;
        println!();
        status
    };
    match status.success() {
        true => Ok(()),
        false => Err(status.to_string()),
    }
}
