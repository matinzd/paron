//! The messages of Swift Build, printed as `xcodebuild` prints them.

use std::collections::HashMap;
use std::io::{self, Write};

use serde_json::Value;

/// A command that runs.
#[derive(Default)]
struct Task {
    /// What it does, and for which target.
    title: String,
    command: String,
    output: String,
    has_problem: bool,
    /// The warnings and errors that the output should have.
    problems: Vec<String>,
}

/// Reads one message of Swift Build after the other.
#[derive(Default)]
pub struct Log {
    quiet: bool,
    /// ` (in target 'App' from project 'App')`, by the number of the target.
    targets: HashMap<i64, String>,
    tasks: HashMap<i64, Task>,
    /// The lines of the output that have a warning or an error.
    printed: Vec<String>,
    /// The warnings and errors that were not in the output of their command.
    missing: Vec<String>,
    /// What came before the first message, and nothing after it. When there is no message, it says
    /// why the build did not start.
    before: Option<Vec<String>>,
    /// The titles of the commands that failed.
    pub failed: Vec<String>,
    /// The title and the output of each script of a project that failed.
    pub failed_scripts: Vec<(String, String)>,
    pub succeeded: bool,
    /// Whether the service of Swift Build stopped in the middle, which says nothing about the
    /// project.
    pub crashed: bool,
}

impl Log {
    pub fn new(quiet: bool) -> Self {
        Self {
            quiet,
            before: Some(Vec::new()),
            ..Self::default()
        }
    }

    /// One line of what `swbuild` prints. There is more than messages in it, such as their length.
    pub fn line(&mut self, line: &str, out: &mut impl Write) -> io::Result<()> {
        match serde_json::from_str::<Value>(line) {
            // The output of a script can have any text in it.
            Ok(event) if event.is_object() => {
                self.before = None;
                self.event(&event, out)
            }
            _ if line.contains("The Xcode build system has crashed.") => {
                self.crashed = true;
                Ok(())
            }
            _ if line.starts_with("error: ") && line.trim_end() != "error: build failed" => {
                writeln!(out, "{}", line.trim_end())
            }
            _ => {
                if let Some(before) = &mut self.before
                    && line.trim_end() != "error: build failed"
                {
                    before.push(line.trim_end().to_string());
                }
                Ok(())
            }
        }
    }

    fn event(&mut self, event: &Value, out: &mut impl Write) -> io::Result<()> {
        let text = |key: &str| event[key].as_str().unwrap_or_default().to_string();
        let kind = event["kind"].as_str().unwrap_or_default();
        match kind {
            "targetStarted" => {
                let target = format!(
                    " (in target '{}' from project '{}')",
                    text("name"),
                    text("projectName")
                );
                self.targets
                    .insert(event["id"].as_i64().unwrap_or_default(), target);
            }
            "taskStarted" => {
                let target = self.target(&event["targetID"]);
                let task = Task {
                    title: text("ruleInfo") + target,
                    command: text("commandLineDisplayString"),
                    ..Task::default()
                };
                self.tasks
                    .insert(event["id"].as_i64().unwrap_or_default(), task);
            }
            "taskOutput" => {
                if let Some(task) = self.task(&event["taskID"]) {
                    task.output += &text("data");
                }
            }
            "taskComplete" => {
                let id = event["id"].as_i64().unwrap_or_default();
                if let Some(task) = self.tasks.remove(&id) {
                    return self.complete(task, &event["result"], out);
                }
            }
            "note" | "warning" | "error" => return self.diagnostic(event, kind, out),
            "buildCompleted" => self.succeeded = event["result"] == "ok",
            _ => {}
        }
        Ok(())
    }

    /// Whether the system did not start a script because its file was still open for writing.
    pub fn has_busy_script(&self) -> bool {
        let mut outputs = self.failed_scripts.iter().map(|it| &it.1);
        outputs.any(|it| it.trim_end().ends_with(": Text file busy"))
    }

    /// Print the warnings and errors that were not in any output.
    pub fn finish(&mut self, out: &mut impl Write) -> io::Result<()> {
        let before = self.before.take().unwrap_or_default();
        for line in before.iter().filter(|it| !it.is_empty()) {
            writeln!(out, "error: {line}")?;
        }
        for problem in std::mem::take(&mut self.missing) {
            let line = problem.lines().next().unwrap_or_default().to_string();
            if !self.printed.iter().any(|it| it.starts_with(&line)) {
                write!(out, "{problem}")?;
                self.printed.push(line);
            }
        }
        Ok(())
    }

    fn target(&self, id: &Value) -> &str {
        let target = id.as_i64().and_then(|id| self.targets.get(&id));
        target.map_or("", String::as_str)
    }

    fn task(&mut self, id: &Value) -> Option<&mut Task> {
        self.tasks.get_mut(&id.as_i64()?)
    }

    fn diagnostic(&mut self, event: &Value, kind: &str, out: &mut impl Write) -> io::Result<()> {
        let context = &event["locationContext"];
        let message = message(event, kind);
        let is_problem = kind != "note";
        // A compiler prints its messages itself, and they are in the output of the task.
        let is_printed = event["appendToOutputStream"] == false;
        if let Some(task) = self.task(&context["taskID"]) {
            task.has_problem |= is_problem;
            if !is_printed {
                task.output += &message;
            } else if is_problem {
                task.problems.push(message);
            }
        } else if is_printed && is_problem {
            self.missing.push(message);
        } else if !is_printed && (is_problem || !self.quiet) {
            let target = self.target(&context["targetID"]);
            let mut lines = message.lines();
            writeln!(out, "{}{target}", lines.next().unwrap_or_default())?;
            for line in lines {
                writeln!(out, "{line}")?;
            }
        }
        Ok(())
    }

    fn complete(&mut self, task: Task, result: &Value, out: &mut impl Write) -> io::Result<()> {
        // The build stopped before it was done.
        if result == "cancelled" {
            return Ok(());
        }
        let has_failed = result == "failed";
        if has_failed {
            self.failed.push(task.title.clone());
            if task.title.starts_with("PhaseScriptExecution ") {
                let script = (task.title.clone(), task.output.clone());
                self.failed_scripts.push(script);
            }
        }
        let output = task.output.trim_end_matches('\n');
        // A Swift compiler has two commands for a file. One has the messages, and the other the
        // output with their text.
        let lines = output.lines().filter(|it| is_problem(it));
        let before = self.printed.len();
        self.printed.extend(lines.map(str::to_string));
        self.missing.extend(task.problems);
        if self.quiet {
            return if has_failed && output.is_empty() {
                writeln!(
                    out,
                    "error: the following command failed with exit code 1 but produced no further \
                     output\n{}",
                    task.title
                )
            } else if has_failed || task.has_problem || self.printed.len() > before {
                match output.is_empty() {
                    true => Ok(()),
                    false => writeln!(out, "{output}"),
                }
            } else {
                Ok(())
            };
        }
        writeln!(out, "{}", task.title)?;
        for text in [&task.command, &task.output] {
            if !text.is_empty() {
                writeln!(out, "{}", text.trim_end_matches('\n'))?;
            }
        }
        writeln!(out)
    }
}

fn is_problem(line: &str) -> bool {
    ["warning: ", "error: "].iter().any(|it| line.contains(it))
}

/// `App.swift:3:7: warning: …`, and the messages that belong to it.
fn message(event: &Value, kind: &str) -> String {
    let location = &event["location"];
    let mut place = String::new();
    if let Some(path) = location["path"].as_str() {
        place = format!("{path}:");
        for key in ["line", "column"] {
            if let Some(number) = location[key].as_i64() {
                place += &format!("{number}:");
            }
        }
        // Such as the language and the key in a string catalogue.
        if let Some(name) = location["identifier"].as_str() {
            place += &format!("{name}:");
        }
        place += " ";
    }
    let mut text = format!(
        "{place}{kind}: {}\n",
        event["message"].as_str().unwrap_or_default()
    );
    add_children(event, 1, &mut text);
    text
}

fn add_children(event: &Value, depth: usize, text: &mut String) {
    for child in event["childDiagnostics"].as_array().into_iter().flatten() {
        let message = child["message"].as_str().unwrap_or_default();
        *text += &format!("{}{message}\n", "    ".repeat(depth));
        add_children(child, depth + 1, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The messages of Swift Build for an app with an error, without the parts that are not read.
    const MESSAGES: &str = r#"312
{"kind":"note","appendToOutputStream":true,"location":{"locationType":"unknown"},"locationContext":{"locationType":"globalTask","taskID":1},"message":"early","childDiagnostics":[]}
{"kind":"targetStarted","id":3,"name":"App","projectName":"Hello"}
{"kind":"taskStarted","id":1,"ruleInfo":"ComputeTargetDependencyGraph"}
{"kind":"note","appendToOutputStream":true,"location":{"locationType":"unknown"},"locationContext":{"locationType":"globalTask","taskID":1},"message":"Target dependency graph (1 target)","childDiagnostics":[{"message":"Target 'App' in project 'Hello'","childDiagnostics":[{"message":"➜ Explicit dependency on target 'Kit'"}]}]}
{"kind":"taskComplete","id":1,"result":"success"}
{"kind":"warning","appendToOutputStream":true,"location":{"locationType":"unknown"},"locationContext":{"locationType":"target","targetID":3},"message":"no architectures","childDiagnostics":[]}
{"kind":"taskStarted","id":7,"targetID":3,"ruleInfo":"CompileC a.o","commandLineDisplayString":"    cd /src\n    clang a.c\n"}
{"kind":"warning","appendToOutputStream":false,"location":{"locationType":"path","path":"/src/a.c","line":3,"column":7},"locationContext":{"locationType":"task","taskID":7},"message":"unused"}
{"kind":"taskOutput","taskID":7,"data":"/src/a.c:3:7: warning: unused\n"}
{"kind":"taskComplete","id":7,"result":"success"}
{"kind":"taskStarted","id":8,"targetID":3,"ruleInfo":"Copy b"}
{"kind":"error","appendToOutputStream":true,"location":{"locationType":"path","path":"/src/b","line":2,"identifier":"de:Hi"},"locationContext":{"locationType":"task","taskID":8},"message":"no file"}
{"kind":"taskComplete","id":8,"result":"failed"}
{"kind":"taskStarted","id":9,"targetID":3,"ruleInfo":"Ld App"}
{"kind":"taskComplete","id":9,"result":"failed"}
{"kind":"taskStarted","id":10,"targetID":3,"ruleInfo":"Touch App"}
{"kind":"taskComplete","id":10,"result":"cancelled"}
{"kind":"taskStarted","id":11,"targetID":3,"ruleInfo":"SwiftCompile A.swift"}
{"kind":"warning","appendToOutputStream":false,"location":{"locationType":"path","path":"/src/A.swift","line":1,"column":5},"locationContext":{"locationType":"task","taskID":11},"message":"never used"}
{"kind":"warning","appendToOutputStream":false,"location":{"locationType":"path","path":"/src/A.swift","line":9,"column":5},"locationContext":{"locationType":"task","taskID":11},"message":"not in the output"}
{"kind":"taskComplete","id":11,"result":"success"}
{"kind":"taskStarted","id":12,"targetID":3,"ruleInfo":"SwiftCompile Compiling"}
{"kind":"taskOutput","taskID":12,"data":"/src/A.swift:1:5: warning: never used [#NoUsage]\n"}
{"kind":"taskComplete","id":12,"result":"success"}
{"kind":"buildCompleted","result":"failed"}
error: build failed
"#;

    fn read(quiet: bool) -> (Log, String) {
        let mut log = Log::new(quiet);
        let mut out = Vec::new();
        for line in MESSAGES.lines() {
            log.line(line, &mut out).unwrap();
        }
        log.finish(&mut out).unwrap();
        (log, String::from_utf8(out).unwrap())
    }

    #[test]
    fn a_build_is_printed_as_xcodebuild_prints_it() {
        let (log, text) = read(false);
        let expected = "\
note: early
ComputeTargetDependencyGraph
note: Target dependency graph (1 target)
    Target 'App' in project 'Hello'
        ➜ Explicit dependency on target 'Kit'

warning: no architectures (in target 'App' from project 'Hello')
CompileC a.o (in target 'App' from project 'Hello')
    cd /src
    clang a.c
/src/a.c:3:7: warning: unused

Copy b (in target 'App' from project 'Hello')
/src/b:2:de:Hi: error: no file

Ld App (in target 'App' from project 'Hello')

SwiftCompile A.swift (in target 'App' from project 'Hello')

SwiftCompile Compiling (in target 'App' from project 'Hello')
/src/A.swift:1:5: warning: never used [#NoUsage]

/src/A.swift:9:5: warning: not in the output
";
        assert_eq!(text, expected);
        let failed =
            ["Copy b", "Ld App"].map(|it| format!("{it} (in target 'App' from project 'Hello')"));
        assert_eq!(log.failed, failed);
        assert!(!log.succeeded);
    }

    #[test]
    fn the_output_of_a_script_is_no_crash() {
        let message = "The Xcode build system has crashed.";
        let crashed = |line: &str| {
            let mut log = Log::new(true);
            log.line(line, &mut Vec::new()).unwrap();
            log.crashed
        };
        let output = format!(r#"{{"kind":"taskOutput","taskID":7,"data":"{message}"}}"#);
        assert!(!crashed(&output));
        assert!(crashed(&format!("error: failed: {message} Build again.")));
    }

    #[test]
    fn only_the_end_of_a_script_says_that_it_was_busy() {
        let is_busy = |rule: &str, output: &str| {
            let mut log = Log::new(true);
            for line in [
                format!(r#"{{"kind":"taskStarted","id":7,"ruleInfo":"{rule}"}}"#),
                format!(r#"{{"kind":"taskOutput","taskID":7,"data":"{output}"}}"#),
                r#"{"kind":"taskComplete","id":7,"result":"failed"}"#.to_string(),
            ] {
                log.line(&line, &mut Vec::new()).unwrap();
            }
            log.has_busy_script()
        };
        let (script, busy) = (
            "PhaseScriptExecution Lint",
            "/bin/sh: 1: a.sh: Text file busy",
        );
        assert!(is_busy(script, &format!("{busy}\\n")));
        assert!(!is_busy(script, &format!("{busy}\\nerror: no lint\\n")));
        assert!(!is_busy("CompileC a.o", &format!("{busy}\\n")));
    }

    #[test]
    fn quiet_prints_only_the_problems() {
        let expected = "\
warning: no architectures (in target 'App' from project 'Hello')
/src/a.c:3:7: warning: unused
/src/b:2:de:Hi: error: no file
error: the following command failed with exit code 1 but produced no further output
Ld App (in target 'App' from project 'Hello')
/src/A.swift:1:5: warning: never used [#NoUsage]
/src/A.swift:9:5: warning: not in the output
";
        assert_eq!(read(true).1, expected);
    }

    #[test]
    fn a_build_that_does_not_start_says_why() {
        let mut out = Vec::new();
        let mut log = Log::new(true);
        for line in ["error: no such file", "error: build failed", "{\"kind\":1}"] {
            log.line(line, &mut out).unwrap();
        }
        assert_eq!(String::from_utf8(out).unwrap(), "error: no such file\n");

        // Some of its errors have no word before them.
        let said = |lines: &[&str]| {
            let (mut out, mut log) = (Vec::new(), Log::new(true));
            for line in lines {
                log.line(line, &mut out).unwrap();
            }
            log.finish(&mut out).unwrap();
            String::from_utf8(out).unwrap()
        };
        let reason = "PIFLoader: GUID '0:F' has already been registered";
        let lines = [reason, "error: build failed"];
        assert_eq!(said(&lines), format!("error: {reason}\n"));
        assert_eq!(said(&["12", "{\"kind\":\"buildStarted\"}"]), "");
    }
}
