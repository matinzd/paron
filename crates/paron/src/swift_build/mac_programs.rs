//! The programs for a Mac that the scripts of a project call, and that Linux cannot run.
//!
//! Linux says little about such a program: a shell can even try to read it as a script. The
//! messages here only add its name. No script is skipped, and a script that handles the error
//! itself still works.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::settings::{ResolvedSettings, expand, split_words};
use crate::xcproj;

const HEADER: &str = "these programs are for a Mac, and Linux cannot run them";

const HELP: &str = "\n\
    Install the Linux version of a program, and let the script call that one. If the build does \
    not need what the script makes, let the script stop first on Linux, with this line:\n  \
    [ \"$(uname)\" = Darwin ] || exit 0";

/// A script phase of a target in this build.
#[derive(Debug)]
pub(super) struct Script<'a> {
    id: &'a str,
    name: &'a str,
    target: &'a str,
    text: &'a str,
    settings: &'a ResolvedSettings,
}

/// The scripts that run in a build of these targets.
pub(super) fn scripts<'a>(
    targets: &'a [(&'a Value, ResolvedSettings)],
    is_install: bool,
) -> Vec<Script<'a>> {
    let mut scripts = Vec::new();
    for (target, settings) in targets {
        for phase in target["buildPhases"].as_array().into_iter().flatten() {
            let is_only_for_install = !phase["runOnlyForDeploymentPostprocessing"].is_null();
            if phase["type"] != super::SCRIPT || (is_only_for_install && !is_install) {
                continue;
            }
            let text = |value: &'a Value| value.as_str().unwrap_or_default();
            scripts.push(Script {
                id: text(&phase["originalObjectID"]),
                name: text(&phase["name"]),
                target: text(&target["name"]),
                text: text(&phase["scriptContents"]),
                settings,
            });
        }
    }
    scripts
}

/// What to say before the build about the programs that are there already.
pub(super) fn warning(scripts: &[Script]) -> Option<String> {
    let lines = lines(scripts, &[]);
    (!lines.is_empty()).then(|| {
        format!("{HEADER}. The build stops at each script that does not handle this:{lines}{HELP}")
    })
}

/// What to say after a build that stopped at a script. `failed` has the title and the output of
/// each script that failed.
pub(super) fn error(scripts: &[Script], failed: &[(String, String)]) -> Option<String> {
    let has_reason = scripts.iter().any(|script| {
        let is_named = || !script.names().programs.is_empty();
        script
            .output(failed)
            .is_some_and(|output| is_named() || !script.programs_in(output).is_empty())
    });
    // The other scripts are next, so they are in the message too.
    has_reason.then(|| format!("{HEADER}:{}{HELP}", lines(scripts, failed)))
}

/// A line for each program of each script.
fn lines(scripts: &[Script], failed: &[(String, String)]) -> String {
    let mut lines = String::new();
    for script in scripts {
        let mut programs = script.names().programs;
        if let Some(output) = script.output(failed) {
            programs.extend(script.programs_in(output));
        }
        for program in programs {
            lines += &format!(
                "\n  {} (in script '{}' of target '{}')",
                program.display(),
                script.name,
                script.target
            );
        }
    }
    lines
}

/// What a script names, with the scripts that it calls.
#[derive(Default)]
struct Names {
    /// The programs for a Mac.
    programs: BTreeSet<PathBuf>,
    /// The folders where the script can be when it calls a program, or that can be in its `PATH`.
    folders: Vec<PathBuf>,
}

impl Script<'_> {
    fn names(&self) -> Names {
        let mut names = Names::default();
        let mut seen = BTreeSet::new();
        let mut texts = vec![self.text.to_string()];
        while let Some(text) = texts.pop() {
            // This one knows that it can run on Linux.
            if text.contains("uname") || text.contains("OSTYPE") {
                continue;
            }
            for path in words(&text).iter().filter_map(|it| self.path(it)) {
                if is_of_this_mac(&path) {
                    continue;
                }
                if path.is_dir() {
                    names.folders.push(path);
                } else if is_for_mac(&path) {
                    names.programs.insert(path);
                } else if seen.insert(path.clone())
                    && let Some(text) = script_in(&path)
                {
                    texts.push(text);
                    names.folders.extend(path.parent().map(Path::to_path_buf));
                }
            }
        }
        names
    }

    /// The file or folder that a word of the script names.
    fn path(&self, word: &str) -> Option<PathBuf> {
        let mut is_known = !word.is_empty();
        let word = expand(word, &mut |name| {
            let value = self.settings.non_empty(name).map(str::to_string);
            let value = value.or_else(|| std::env::var(name).ok());
            is_known &= value.is_some();
            value.unwrap_or_default()
        });
        let path = Path::new(self.settings.text("PROJECT_DIR")).join(word);
        // One name for each file, however the script writes it.
        is_known.then(|| xcproj::real(&path).ok()).flatten()
    }

    /// The output of this script, if it failed.
    fn output<'a>(&self, failed: &'a [(String, String)]) -> Option<&'a str> {
        let file = format!("Script-{}.sh", self.id);
        let target = format!("(in target '{}' ", self.target);
        failed
            .iter()
            .find(|(title, _)| title.contains(&file) && title.contains(&target))
            .map(|(_, output)| output.as_str())
    }

    /// The programs for a Mac that could not start, by the errors in the output.
    fn programs_in(&self, output: &str) -> BTreeSet<PathBuf> {
        let mut folders = vec![PathBuf::from(self.settings.text("PROJECT_DIR"))];
        folders.extend(self.names().folders);
        let find = |name: &str| {
            let mut paths = folders.iter().map(|it| it.join(name));
            xcproj::real(&paths.find(|it| is_for_mac(it))?).ok()
        };
        output
            .lines()
            .flat_map(not_started)
            .filter_map(find)
            .collect()
    }
}

/// What can be the name of a program in an error that says that it did not start.
fn not_started(line: &str) -> Vec<&str> {
    let parts: Vec<&str> = line
        .split([':', '"', '\'', '`', '‘', '’'])
        .map(str::trim)
        .collect();
    let messages = [
        "Exec format error",
        "exec format error",
        "cannot execute binary file",
        "ENOEXEC",
    ];
    if messages.iter().any(|it| line.contains(it)) {
        return parts.into_iter().chain(line.split_whitespace()).collect();
    }
    // A shell that reads the program as a script: `bin/node: 1: Syntax error: …`.
    parts
        .windows(2)
        .filter(|it| it[1].parse::<u32>().is_ok())
        .map(|it| it[0])
        .collect()
}

/// The words of a shell script that can be the name of a file, without the comments.
fn words(script: &str) -> Vec<String> {
    script
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .flat_map(|line| line.split(['(', ')', '`', ';', '|', '&', '<', '>', '=', ':']))
        .flat_map(split_words)
        .collect()
}

/// The text of a file that is a script.
fn script_in(path: &Path) -> Option<String> {
    let mut start = Vec::new();
    let file = path.is_file().then(|| File::open(path).ok()).flatten()?;
    file.take(2).read_to_end(&mut start).ok()?;
    let is_script = start == b"#!" || path.extension().is_some_and(|it| it == "sh");
    let text = is_script.then(|| fs::read(path).ok()).flatten()?;
    Some(String::from_utf8_lossy(&text).into_owned())
}

/// Whether a path is of the Mac that this runs on, such as `/bin/sh`. Linux has its own.
fn is_of_this_mac(path: &Path) -> bool {
    let folders = [
        "/bin",
        "/sbin",
        "/usr",
        "/opt",
        "/System",
        "/Library",
        "/Applications",
    ];
    cfg!(target_os = "macos") && folders.iter().any(|it| path.starts_with(it))
}

/// Whether a file is a program for macOS. One for iOS, such as the app that is built, is not.
fn is_for_mac(path: &Path) -> bool {
    // Not a pipe, which would wait for its other end.
    path.is_file() && read_platform(path).is_ok_and(|it| it == Some(MACOS))
}

const MACOS: u32 = 1;

/// The platform in the header of a Mach-O program. A file of another kind has none.
fn read_platform(path: &Path) -> std::io::Result<Option<u32>> {
    let mut file = File::open(path)?;
    let mut start = [0; 20];
    file.read_exact(&mut start)?;
    // A file for several processors has a program for each. The first one is enough.
    let offset = match start {
        [0xca, 0xfe, 0xba, 0xbe, .., a, b, c, d] => u32::from_be_bytes([a, b, c, d]),
        _ => 0,
    };
    file.seek(SeekFrom::Start(offset.into()))?;
    let mut header = [0; 32];
    file.read_exact(&mut header)?;
    let is_program = number(&header, 12) == Some(2);
    if !header.starts_with(&[0xcf, 0xfa, 0xed, 0xfe]) || !is_program {
        return Ok(None);
    }
    let size = number(&header, 20).unwrap_or_default();
    let mut commands = Vec::new();
    file.take(size.into()).read_to_end(&mut commands)?;
    let mut rest = commands.as_slice();
    while let (Some(kind), Some(size)) = (number(rest, 0), number(rest, 4)) {
        match kind {
            // LC_BUILD_VERSION, and LC_VERSION_MIN_MACOSX of older programs.
            0x32 => return Ok(number(rest, 8)),
            0x24 => return Ok(Some(MACOS)),
            _ => rest = rest.get(size.max(8) as usize..).unwrap_or_default(),
        }
    }
    Ok(None)
}

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    let bytes = bytes.get(at..)?.first_chunk()?;
    Some(u32::from_le_bytes(*bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The start of a program for this platform, as the linker of Xcode writes it.
    fn program(platform: u8) -> Vec<u8> {
        let numbers = [0xfeed_facf, 0x0100_000c, 0, 2, 1, 24, 0, 0];
        let command = [0x32, 24, platform.into(), 0, 0, 0];
        let numbers = numbers.into_iter().chain(command);
        numbers.flat_map(u32::to_le_bytes).collect()
    }

    /// The same program in a file for several processors.
    fn universal(program: &[u8]) -> Vec<u8> {
        let numbers = [0xcafe_babe, 1, 0x0100_000c, 0, 28, 56, 0];
        let start = numbers.into_iter().flat_map(u32::to_be_bytes);
        start.chain(program.iter().copied()).collect()
    }

    fn folder_with(name: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("paron_mac_{name}_{}", std::process::id()));
        for (file, content) in files {
            let file = folder.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        }
        xcproj::real(&folder).unwrap()
    }

    fn settings(folder: &Path) -> ResolvedSettings {
        let folder = folder.display().to_string();
        let settings = [
            ("PROJECT_DIR", folder.clone()),
            ("SRCROOT", folder.clone()),
            ("PODS_ROOT", format!("{folder}/My Pods")),
        ];
        ResolvedSettings {
            settings: settings.map(|(name, it)| (name.to_string(), it)).into(),
            ..ResolvedSettings::default()
        }
    }

    fn phase(id: &str, name: &str, text: &str) -> Value {
        json!({"type": super::super::SCRIPT, "originalObjectID": id, "name": name,
            "scriptContents": text})
    }

    fn failed(id: &str, output: &str) -> [(String, String); 1] {
        let title = format!(
            "PhaseScriptExecution A\\ name /made/Script-{id}.sh (in target 'App' from project 'App')"
        );
        [(title, output.to_string())]
    }

    #[test]
    fn only_a_program_for_macos_is_for_a_mac() {
        let (mac, ios) = (program(1), program(2));
        let mut library = mac.clone();
        library[12] = 6;
        let folder = folder_with(
            "kinds",
            &[
                ("mac", &mac),
                ("universal", &universal(&mac)),
                ("ios", &ios),
                ("library", &library),
                ("cut", &mac[..40]),
                (
                    "linux",
                    b"\x7fELF\x02\x01\x01 and all the rest of a program for Linux",
                ),
                (
                    "script",
                    b"#!/bin/sh\necho 'a script with a few more words'\n",
                ),
                ("empty", b""),
            ],
        );
        let found = [
            "mac",
            "universal",
            "ios",
            "library",
            "cut",
            "linux",
            "script",
            "empty",
            "",
        ];
        let found = found.map(|it| is_for_mac(&folder.join(it)));
        assert_eq!(
            found,
            [true, true, false, false, false, false, false, false, false]
        );
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_program_is_found_before_the_build() {
        let mac = program(1);
        let folder = folder_with(
            "before",
            &[
                ("My Pods/SwiftLint/swiftlint", &mac),
                ("Tools/gen", &mac),
                ("Tools/other", &mac),
                (
                    "Tools/gen.sh",
                    b"#!/bin/bash\n./Tools/gen --all\nsh Tools/gen.sh\n",
                ),
            ],
        );
        let settings = settings(&folder);
        let find = |text: &str| {
            let target = json!({"name": "App", "buildPhases": [phase("A", "Lint", text)]});
            let targets = [(&target, settings.clone())];
            let names = scripts(&targets, false)[0].names();
            let names = names
                .programs
                .iter()
                .map(|it| it.strip_prefix(&folder).unwrap());
            names.map(|it| it.display().to_string()).collect::<Vec<_>>()
        };
        let lint = "My Pods/SwiftLint/swiftlint";
        for text in [
            r#""${PODS_ROOT}/SwiftLint/swiftlint" lint"#,
            r#""$PODS_ROOT"/SwiftLint/swiftlint"#,
            r"My\ Pods/SwiftLint/swiftlint",
            r#"LINT="${PODS_ROOT}/SwiftLint/swiftlint"; "$LINT""#,
            r#"out="$("${PODS_ROOT}/SwiftLint/swiftlint" --quiet)""#,
        ] {
            assert_eq!(find(text), [lint], "{text}");
        }
        assert_eq!(
            find(r#""$SRCROOT/Tools/gen.sh" && Tools/other"#),
            ["Tools/gen", "Tools/other"]
        );
        for text in [
            "",
            "# Tools/gen",
            "swiftlint",
            "$NO_SUCH_SETTING_OF_PARON/Tools/gen",
            "[ \"$(uname)\" = Darwin ] || exit 0\nTools/gen",
            "Tools",
        ] {
            assert_eq!(find(text), [""; 0], "{text}");
        }
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_program_that_did_not_start_has_a_name() {
        let mac = program(1);
        let folder = folder_with(
            "after",
            &[
                ("My Pods/Apollo/bin/node", &mac),
                (
                    "My Pods/Apollo/run.sh",
                    b"#!/bin/sh\ncd \"$(dirname \"$0\")\"\n",
                ),
                ("Tools/swiftlint", &mac),
            ],
        );
        let settings = settings(&folder);
        let target = json!({"name": "App", "buildPhases": [
            phase("A", "GraphQL", r#""$PODS_ROOT/Apollo/run.sh""#),
            phase("B", "Lint", "Tools/swiftlint || true"),
            phase("C", "Path", r#"PATH="$SRCROOT/Tools:$PATH"; swiftlint"#),
        ]});
        let targets = [(&target, settings)];
        let scripts = scripts(&targets, false);
        let node = folder.join("My Pods/Apollo/bin/node").display().to_string();
        let lint = folder.join("Tools/swiftlint").display().to_string();
        let lint_line = format!("\n  {lint} (in script 'Lint' of target 'App')");
        let node_line = format!("\n  {node} (in script 'GraphQL' of target 'App')");

        // What the shells of Linux, env and others print.
        for output in [
            format!("{node}: 1: Syntax error: word unexpected (expecting \")\")"),
            format!("starting\n{node}: 2: \u{fffd}\u{fffd}: not found\n"),
            format!("/made/Script-A.sh: 1: {node}: Exec format error"),
            format!("run.sh: line 3: {node}: cannot execute binary file: Exec format error"),
            format!("OSError: [Errno 8] Exec format error: '{node}'"),
            "env: ‘bin/node’: Exec format error".to_string(),
            "Error: spawn bin/node ENOEXEC".to_string(),
            "./bin/node: 1: Syntax error: \"(\" unexpected".to_string(),
        ] {
            let message = error(&scripts, &failed("A", &output)).expect(&output);
            // The next one is named too, although its script did not run yet.
            let expected = format!("{HEADER}:{node_line}{lint_line}{HELP}");
            assert_eq!(message, expected, "{output}");
        }
        let output = "Script-C.sh: 1: swiftlint: Exec format error";
        let message = error(&scripts, &failed("C", output)).unwrap();
        let line = format!("{lint} (in script 'Path' of target 'App')");
        assert!(message.contains(&line), "{message}");

        // The script failed for another reason, although it names the program.
        for output in ["no such query".to_string(), format!("looking for {node}")] {
            assert_eq!(error(&scripts, &failed("A", &output)), None, "{output}");
        }
        assert_eq!(error(&scripts, &[]), None);

        let message = warning(&scripts).unwrap();
        assert!(message.contains(&lint_line), "{message}");
        assert!(!message.contains(&node), "{message}");
        assert_eq!(warning(&scripts[..1]), None);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_script_for_an_archive_does_not_run_in_a_build() {
        let mut upload = phase("A", "Upload", "Tools/upload");
        upload["runOnlyForDeploymentPostprocessing"] = json!("true");
        let target = json!({"name": "App", "buildPhases": [upload, phase("B", "Lint", "")]});
        let targets = [(&target, ResolvedSettings::default())];
        assert_eq!(scripts(&targets, false).len(), 1);
        assert_eq!(scripts(&targets, true).len(), 2);
    }
}
