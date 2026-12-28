//! The scripts that a scheme runs before and after a build.
//!
//! The order, the environment and what a failure changes are as with `xcodebuild` of Xcode 27.2.
//! A script that needs more than this does not run, with a warning.

use std::collections::BTreeMap;
use std::hash::{BuildHasher as _, RandomState};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::{Action, EXIT_FAILED, Failure, Invocation, absolute};
use super::{sdk_of_build, settings_of_build, settings_of_target, targets_of};
use crate::pbxproj::PbxProject;
use crate::scheme::{Script, Scripts};
use crate::standin::signing::PrivateFile;

/// A script, and what it gets beside the environment of this process.
pub(super) struct Ready {
    script: Script,
    environment: BTreeMap<String, String>,
}

/// The scripts of a build that can run.
#[derive(Default)]
pub(super) struct AllReady {
    pub(super) before: Vec<Ready>,
    pub(super) after: Vec<Ready>,
    pub(super) run_after_failure: bool,
}

/// The scripts that the scheme has for this action. Only a build has some.
pub(super) fn of(invocation: &Invocation) -> Result<Scripts, Failure> {
    if invocation.action != Action::Build {
        return Ok(Scripts::default());
    }
    let scheme = invocation.used_scheme().unwrap_or_default();
    let scripts = scheme.build_scripts.transpose().map_err(|error| {
        let name = scheme.name;
        let message = format!("cannot read the scripts of the scheme '{name}': {error}");
        Failure(message, EXIT_FAILED)
    })?;
    Ok(scripts.unwrap_or_default())
}

/// Read the settings for the scripts. This is before the first one runs, so none sees what another
/// one writes in an `.xcconfig`.
pub(super) fn prepare(project: &PbxProject, invocation: &Invocation) -> Result<AllReady, Failure> {
    let scripts = of(invocation)?;
    if scripts == Scripts::default() {
        return Ok(AllReady::default());
    }
    // No script runs for a build that cannot start.
    let failed = |message| Failure(message, EXIT_FAILED);
    let targets = targets_of(project, invocation).map_err(failed)?;
    let settings = settings_of_build(project, invocation, &targets)?;
    let platform = sdk_of_build(invocation, settings.as_ref())?;
    let ready = |scripts: Vec<Script>| {
        let mut all = Vec::new();
        for script in scripts {
            match environment(&script, project, invocation, &targets, platform)? {
                Ok(environment) => all.push(Ready {
                    script,
                    environment,
                }),
                Err(reason) => eprintln!(
                    "paron: warning: the script '{}' of the scheme does not run: {reason}",
                    script.title
                ),
            }
        }
        Ok::<_, Failure>(all)
    };
    Ok(AllReady {
        before: ready(scripts.before)?,
        after: ready(scripts.after)?,
        run_after_failure: scripts.run_after_failure,
    })
}

/// What a script gets, or why it cannot run.
fn environment(
    script: &Script,
    project: &PbxProject,
    invocation: &Invocation,
    targets: &[(PathBuf, String)],
    platform: &str,
) -> Result<Result<BTreeMap<String, String>, String>, Failure> {
    if !script.is_script {
        return Ok(Err("it is not a script".to_string()));
    }
    if !Path::new(&script.shell).is_file() {
        return Ok(Err(format!("there is no program '{}'", script.shell)));
    }
    let mut environment = BTreeMap::new();
    if let Some(target) = &script.settings_from {
        let name = &target.name;
        let folder = invocation
            .container_of_scheme()
            .with_file_name(&target.project);
        let own = invocation.project_folder().canonicalize().ok();
        let is_own = own.is_some() && folder.canonicalize().ok() == own;
        if !is_own || !targets.iter().any(|(_, it)| it == name) {
            let reason = format!("its target '{name}' is not one that this builds in the project");
            return Ok(Err(reason));
        }
        let (settings, own_platform) = settings_of_target(project, invocation, name)?;
        if own_platform != platform {
            let reason = format!("its target '{name}' has another platform than the build");
            return Ok(Err(reason));
        }
        environment = settings.settings;
    }
    let workspace = match &invocation.workspace {
        Some(workspace) => workspace.clone(),
        None => invocation.project_folder().join("project.xcworkspace"),
    };
    let workspace = absolute(&workspace)?.to_string_lossy().into_owned();
    let scheme = invocation.scheme.clone().unwrap_or_default();
    environment.extend([
        ("SCHEME_NAME".to_string(), scheme),
        ("SCHEME_ACTION_NAME".to_string(), script.title.clone()),
        ("WORKSPACE_PATH".to_string(), workspace),
    ]);
    Ok(Ok(environment))
}

/// Run all scripts in their order. One that fails does not stop the next ones.
///
/// `when` is `pre` or `post`.
pub(super) fn run(scripts: &[Ready], when: &str, invocation: &Invocation) -> Result<(), Failure> {
    if !scripts.is_empty() && !invocation.quiet {
        println!("Run {when}-actions\n");
    }
    let mut failed = Vec::new();
    for ready in scripts {
        if let Err(error) = start(ready, invocation.quiet) {
            let title = &ready.script.title;
            failed.push(format!(
                "the script '{title}' of the scheme failed: {error}"
            ));
        }
    }
    match failed.is_empty() {
        true => Ok(()),
        false => Err(Failure(failed.join("\n"), EXIT_FAILED)),
    }
}

fn start(ready: &Ready, is_quiet: bool) -> Result<(), String> {
    let script = &ready.script;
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
        // This can have a password.
        .env_remove("PARON_IDENTITY")
        .stdin(Stdio::null());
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
