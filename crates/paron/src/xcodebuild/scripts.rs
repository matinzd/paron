//! The scripts that a scheme runs before and after an action.
//!
//! The order, the environment, the folder and what a failure changes are as with `xcodebuild` of
//! Xcode 27.2.

use std::collections::BTreeMap;
use std::fs::{OpenOptions, Permissions};
use std::hash::{BuildHasher as _, RandomState};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::{Action, Purpose, configuration_of, projects_of, scope_of, sdk_of_first};
use super::{EXIT_FAILED, Failure, Invocation, absolute};
use crate::pbxproj::PbxProject;
use crate::scheme::{Buildable, Script, Scripts};
use crate::standin::signing::PrivateFile;

/// A script, and the settings of the target that the scheme names for it.
pub(super) struct Ready<'a> {
    script: &'a Script,
    settings: Result<Settings, Failure>,
}

/// The settings that a script gets.
enum Settings {
    /// Of a target, or of none when the scheme names none.
    Found(BTreeMap<String, String>),
    /// As in Xcode, the script runs without the settings of a target that is not there.
    Missing(String),
}

/// Read the settings for the scripts before and after an action. This is before the first script
/// runs, so none sees what another one writes in an `.xcconfig`.
pub(super) fn prepare<'a>(
    scripts: &'a Scripts,
    project: &PbxProject,
    invocation: &Invocation,
) -> [Vec<Ready<'a>>; 2] {
    let mut all = scripts.before.iter().chain(&scripts.after);
    let (opened, built) = match all.any(|it| it.settings_from.is_some()) {
        true => (
            opened_projects(invocation),
            sdk_of_first(project, invocation),
        ),
        false => (BTreeMap::new(), None),
    };
    let ready = |script: &'a Script| {
        let target = script.settings_from.as_ref();
        let settings = target.map(|it| settings(it, &opened, invocation, built));
        Ready {
            script,
            settings: settings.unwrap_or_else(|| Ok(Settings::Found(BTreeMap::new()))),
        }
    };
    [&scripts.before, &scripts.after].map(|it| it.iter().map(ready).collect())
}

/// Run all scripts in their order. One that fails does not stop the next ones.
///
/// `when` is `pre` or `post`, and `archive` is the archive that is there now.
pub(super) fn run(
    scripts: &[Ready<'_>],
    when: &str,
    invocation: &Invocation,
    archive: Option<&Path>,
) -> Result<(), Failure> {
    if !scripts.is_empty() && !invocation.quiet {
        println!("Run {when}-actions\n");
    }
    let scheme = invocation.scheme.as_deref().unwrap_or_default();
    let mut failed = Vec::new();
    let nothing = BTreeMap::new();
    for Ready { script, settings } in scripts {
        let settings = match settings {
            Ok(Settings::Found(settings)) => Ok(settings),
            Ok(Settings::Missing(what)) => {
                eprintln!(
                    "paron: warning: the script '{}' of the scheme '{scheme}' gets no build \
                     settings, because there is no {what}",
                    script.title
                );
                Ok(&nothing)
            }
            Err(error) => Err(error),
        };
        let done = match settings {
            Ok(settings) => variables(script, invocation, archive)
                .and_then(|it| start(script, settings, &it, invocation.quiet)),
            Err(error) => Err(error.to_string()),
        };
        if let Err(error) = done {
            failed.push(format!(
                "the script '{}' of the scheme '{scheme}' failed: {error}",
                script.title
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
    settings: &BTreeMap<String, String>,
    variables: &BTreeMap<&str, String>,
    quiet: bool,
) -> Result<(), String> {
    let folder = std::env::temp_dir();
    // On Linux, the folder is for all users, so nobody can know the name before.
    let name = format!("SchemeScriptAction-{:016x}", RandomState::new().hash_one(0));
    let file = |extension, text: &str| {
        let file = PrivateFile::write(folder.join(&name).with_extension(extension), text);
        file.map_err(|error| error.to_string())
    };
    // Xcode writes this line too, so the numbers of the lines are the same. When the name of the
    // shell has more lines, they are a part of the script. The kernel of a Mac reads the first one:
    // it stops at a `#`, and a name without a folder is from the folder of the script.
    let text = file("sh", &format!("#!{}\n{}", script.shell, script.text))?;
    // A script can start itself again.
    std::fs::set_permissions(&text.0, Permissions::from_mode(0o700))
        .map_err(|error| error.to_string())?;
    let line = script.shell.split(['\n', '#']).next().unwrap_or_default();
    let mut shell = line.split([' ', '\t']).filter(|it| !it.is_empty());
    let mut command = Command::new(folder.join(shell.next().unwrap_or("/bin/sh")));
    command
        .args(shell)
        .arg(&text.0)
        .current_dir(&folder)
        .envs(settings)
        .envs(variables)
        // This can have a password.
        .env_remove("PARON_IDENTITY")
        .stdin(Stdio::null())
        .stderr(std::io::stdout());
    let mut output = None;
    if quiet {
        let kept = file("log", "")?;
        let open = || OpenOptions::new().append(true).open(&kept.0);
        let open = || open().map_err(|error| error.to_string());
        command.stdout(open()?).stderr(open()?);
        output = Some(kept);
    } else {
        println!("SchemeAction {}", script.title.replace(' ', "\\ "));
        // As Xcode prints it for each shell.
        println!("    /bin/sh -c {}", text.0.display());
    }
    let status = command.status().map_err(|error| {
        let program = command.get_program().display();
        format!("cannot start {program}: {error}")
    })?;
    if !quiet {
        println!();
    }
    if status.success() {
        return Ok(());
    }
    if let Some(output) = output {
        let output = std::fs::read(&output.0).map_err(|error| error.to_string())?;
        print!("{}", String::from_utf8_lossy(&output));
    }
    Err(status.to_string())
}

/// What a script gets beside the settings and the environment of this process.
fn variables(
    script: &Script,
    invocation: &Invocation,
    archive: Option<&Path>,
) -> Result<BTreeMap<&'static str, String>, String> {
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let workspace = match &invocation.workspace {
        Some(workspace) => workspace.clone(),
        None => invocation.project_folder().join("project.xcworkspace"),
    };
    let workspace = absolute(&workspace).map_err(|error| error.to_string())?;
    let mut variables = BTreeMap::from([
        ("SCHEME_NAME", invocation.scheme.clone().unwrap_or_default()),
        ("SCHEME_ACTION_NAME", script.title.clone()),
        ("WORKSPACE_PATH", text(&workspace)),
    ]);
    if let Some(archive) = archive {
        variables.extend([
            ("ARCHIVE_PATH", text(archive)),
            ("ARCHIVE_PRODUCTS_PATH", text(&archive.join("Products"))),
            ("ARCHIVE_DSYMS_PATH", text(&archive.join("dSYMs"))),
        ]);
    }
    Ok(variables)
}

/// The projects of the invocation: the ones of its workspace, or the one that it names.
fn first_projects(invocation: &Invocation) -> Vec<PathBuf> {
    let of_workspace = invocation.workspace.as_deref().map(projects_of);
    match of_workspace {
        Some(Ok((_, projects))) => projects,
        _ => vec![invocation.project_folder().to_path_buf()],
    }
}

/// Whether Xcode opens this project.
pub(super) fn is_opened(project: &Path, invocation: &Invocation) -> bool {
    let Ok(project) = project.canonicalize() else {
        return false;
    };
    let mut first = first_projects(invocation).into_iter();
    first.any(|it| it.canonicalize().is_ok_and(|it| it == project))
        || opened_projects(invocation).contains_key(&project)
}

/// The projects that Xcode opens, by their real path: those of the invocation, and each one that a
/// file of them names.
fn opened_projects(invocation: &Invocation) -> BTreeMap<PathBuf, PbxProject> {
    let mut waiting = first_projects(invocation);
    let mut opened = BTreeMap::new();
    while let Some(path) = waiting.pop() {
        let Ok(real) = path.canonicalize() else {
            continue;
        };
        if opened.contains_key(&real) {
            continue;
        }
        // The build says it when it needs one that is damaged.
        if let Ok((project, base)) = crate::xcproj::open(&path) {
            let files = project.resolve_all_file_paths(&project.directory(&base));
            let is_project = |it: &PathBuf| it.extension().is_some_and(|it| it == "xcodeproj");
            waiting.extend(files.into_values().filter(is_project));
            opened.insert(real, project);
        }
    }
    opened
}

/// The settings of a target, as `-showBuildSettings` shows them.
fn settings(
    buildable: &Buildable,
    opened: &BTreeMap<PathBuf, PbxProject>,
    invocation: &Invocation,
    built: Option<&str>,
) -> Result<Settings, Failure> {
    let failed = |error: String| Failure(error, EXIT_FAILED);
    let Some(name) = &buildable.project else {
        return Ok(Settings::Missing("name of a project".to_string()));
    };
    let folder = invocation.scheme_folder().with_file_name(name);
    let real = folder.canonicalize().ok();
    let Some(project) = real.and_then(|it| opened.get(&it)) else {
        return Ok(Settings::Missing(format!(
            "project '{name}' in this project or workspace"
        )));
    };
    let Some(target) = &buildable.target_in(project) else {
        let name = buildable.written_name();
        return Ok(Settings::Missing(format!("target '{name}'")));
    };
    let configuration = configuration_of(project, invocation);
    let configuration = &project.configuration_or_default(&configuration);
    let purpose = Purpose::Script { built };
    let (mut scope, folders) =
        scope_of(project, &folder, target, configuration, invocation, purpose)?;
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
    Ok(Settings::Found(settings.settings))
}
