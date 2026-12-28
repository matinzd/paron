//! `paron test`: build a test bundle and run it.
//!
//! A unit-test bundle is an ordinary target with a different product type; the
//! running is done by the platform's own `xctest` agent, which loads the bundle
//! into a host process. This module hands the bundle to that agent, and then reads
//! its exit code and the summaries it prints.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

/// How a run of the test program ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestRun {
    /// Tests that ran, of XCTest and of Swift Testing.
    pub executed: usize,
    /// Failures that the tests reported.
    pub failures: usize,
    /// Whether the program came to the end of all tests.
    finished: bool,
    /// Whether a summary says that tests failed.
    failed: bool,
    /// The exit code of the program. There is none when a signal stopped `simctl` itself.
    code: Option<i32>,
    /// The program's own output.
    pub output: String,
}

impl TestRun {
    /// Read `results`, the standard error of a test program that ended with `code`. The summaries
    /// are only there. `printed`, its standard output, has what the tests print.
    ///
    /// XCTest prints a summary after each group of tests, so only the one after the outermost
    /// group, `All tests`, counts. Swift Testing runs after XCTest and has a summary of its own.
    fn new(code: Option<i32>, printed: &str, results: &str) -> Self {
        let mut failed = false;
        let mut xctest = None;
        let mut swift_testing = None;
        let mut swift_testing_started = false;
        let mut lines = results.lines();
        while let Some(line) = lines.next() {
            if line.contains("Test Suite 'All tests' passed")
                || line.contains("Test Suite 'All tests' failed")
            {
                failed |= line.contains("' failed");
                let summary = lines.next().unwrap_or_default();
                xctest = count(summary, "test").zip(count(summary, "failure"));
            } else if line.ends_with("Test run started.") {
                swift_testing_started = true;
            } else if line.contains("Test run with ") {
                failed |= line.contains(" failed after ");
                // As in `with 3 issues (including 1 warning and 1 known issue)`.
                let [issues, warnings, known] =
                    ["issue", "warning", "known"].map(|it| count(line, it).unwrap_or(0));
                let issues = issues.saturating_sub(warnings + known);
                swift_testing = count(line, "test").map(|tests| (tests, issues));
            }
        }
        let finished = xctest.is_some() && swift_testing.is_some() == swift_testing_started;
        let (tests, failures) = xctest.unwrap_or_default();
        let (swift_tests, issues) = swift_testing.unwrap_or_default();
        Self {
            executed: tests + swift_tests,
            failures: failures + issues,
            finished,
            failed,
            code,
            output: format!("{printed}{results}"),
        }
    }

    /// Whether the run passed: something ran, all of it, and nothing failed.
    ///
    /// The exit code is 1 after a warning of Swift Testing too, and Xcode lets such a run pass.
    pub fn passed(&self) -> bool {
        self.broken().is_none() && !self.failed && self.executed > 0
    }

    /// Why the results do not count, when the program crashed or stopped too early. Without
    /// that, it ends with 0 or 1.
    pub fn broken(&self) -> Option<String> {
        if self.finished && matches!(self.code, Some(0 | 1)) {
            return None;
        }
        let end = match self.code {
            Some(code) => format!("exit code {code}"),
            None => "stopped by a signal".to_string(),
        };
        let what = if self.finished {
            "crashed after the tests"
        } else {
            "ended before all tests were done"
        };
        Some(format!("the test program {what} ({end})"))
    }
}

/// The number in front of the first word that starts with `word`: 3 for `test` in
/// `Executed 3 tests, with 1 failure (0 unexpected)`.
fn count(line: &str, word: &str) -> Option<usize> {
    let words: Vec<&str> = line.split_whitespace().collect();
    words
        .windows(2)
        .filter(|pair| pair[1].starts_with(word))
        .find_map(|pair| pair[0].parse().ok())
}

/// The `xctest` agent for `platform` (`iPhoneSimulator` or `iPhoneOS`), from the
/// developer directory.
pub fn agent_path(developer_dir: &Path, platform: &str) -> Option<PathBuf> {
    let candidate = developer_dir
        .join("Platforms")
        .join(format!("{platform}.platform"))
        .join("Developer/Library/Xcode/Agents/xctest");
    candidate.is_file().then_some(candidate)
}

/// The variables that name `folders` for the dynamic loader. `prefix` is in front of the
/// names.
pub(crate) fn library_folders<'a>(
    prefix: &str,
    folders: impl Iterator<Item = &'a Path>,
) -> std::io::Result<Vec<(String, OsString)>> {
    let folders: Vec<&Path> = folders.collect();
    let names = ["DYLD_FRAMEWORK_PATH", "DYLD_LIBRARY_PATH"].map(|name| format!("{prefix}{name}"));
    let variables = names.into_iter().map(|name| {
        let value = search_path(&folders, &std::env::var_os(&name).unwrap_or_default())?;
        Ok((name, value))
    });
    variables.collect()
}

/// `folders`, and then those that the variable names already.
fn search_path(folders: &[&Path], old: &OsStr) -> std::io::Result<OsString> {
    let old = std::env::split_paths(old).filter(|it| !it.as_os_str().is_empty());
    let all = folders.iter().map(|it| it.to_path_buf()).chain(old);
    std::env::join_paths(all).map_err(std::io::Error::other)
}

/// How Swift Testing takes a failure of XCTest, such as `XCTFail`, in one of its tests. By itself, it
/// makes a warning of it, and as `complete` a failure, which is what Xcode shows.
const INTEROP_MODE: &str = "SIMCTL_CHILD_SWIFT_TESTING_XCTEST_INTEROP_MODE";

/// Run `bundle` with the platform's agent in `device` (a simulator identifier or
/// `booted`). The frameworks of the project that the tests use are beside it.
pub fn run_bundle(agent: &Path, device: &str, bundle: &Path) -> std::io::Result<TestRun> {
    let output = command(agent, device, bundle)?.output()?;
    let printed = String::from_utf8_lossy(&output.stdout);
    let results = String::from_utf8_lossy(&output.stderr);
    Ok(TestRun::new(output.status.code(), &printed, &results))
}

fn command(agent: &Path, device: &str, bundle: &Path) -> std::io::Result<Command> {
    let folders = bundle.parent().into_iter();
    let mut command = Command::new("xcrun");
    command
        .envs(library_folders("SIMCTL_CHILD_", folders)?)
        .env(
            INTEROP_MODE,
            std::env::var_os(INTEROP_MODE).unwrap_or_else(|| "complete".into()),
        )
        .args([
            "simctl",
            "spawn",
            device,
            &agent.to_string_lossy(),
            "-XCTest",
            "All",
            &bundle.to_string_lossy(),
        ]);
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The outputs are from the simulator of iOS 27.2.

    const CRASH: &str = "\
Test Suite 'All tests' started at 2026-12-28 22:18:45.175.
Test Suite 'HelloTests.xctest' started at 2026-12-28 22:18:45.183.
Test Suite 'ATests' started at 2026-12-28 22:18:45.183.
Test Case '-[ATests testOne]' started.
Test Case '-[ATests testOne]' passed (0.001 seconds).
Test Case '-[ATests testTwo]' started.
Test Case '-[ATests testTwo]' passed (0.000 seconds).
Test Suite 'ATests' passed at 2026-12-28 22:18:45.185.
\t Executed 2 tests, with 0 failures (0 unexpected) in 0.001 (0.002) seconds
Test Suite 'BTests' started at 2026-12-28 22:18:45.185.
Test Case '-[BTests testCrash]' started.
Child process terminated with signal 5: Trace/BPT trap
";

    /// The end of the output of XCTest when its tests pass.
    const PASSED: &str = "\
Test Suite 'All tests' passed at 2026-12-28 22:20:07.549.
\t Executed 1 test, with 0 failures (0 unexpected) in 0.001 (0.012) seconds
";

    fn run(code: i32, output: &str) -> TestRun {
        TestRun::new(Some(code), "", output)
    }

    #[test]
    fn reads_the_summary_of_all_tests() {
        let output = "\
Test Suite 'BTests' failed at 2026-12-28 22:19:03.262.
\t Executed 1 test, with 1 failure (0 unexpected) in 0.012 (0.012) seconds
Test Suite 'All tests' failed at 2026-12-28 22:19:03.262.
\t Executed 2 tests, with 1 failure (0 unexpected) in 0.013 (0.023) seconds
";
        let failed = run(1, output);
        assert_eq!((failed.executed, failed.failures), (2, 1));
        assert!(!failed.passed());
        assert_eq!(failed.broken(), None);

        let passed = run(0, PASSED);
        assert_eq!((passed.executed, passed.failures), (1, 0));
        assert!(passed.passed());
        assert_eq!(passed.broken(), None);
    }

    #[test]
    fn a_crash_after_a_group_that_passed_is_an_error() {
        let crashed = run(133, CRASH);
        assert!(!crashed.passed());
        assert_eq!(
            crashed.broken().as_deref(),
            Some("the test program ended before all tests were done (exit code 133)")
        );
    }

    #[test]
    fn a_test_that_ends_the_program_is_an_error() {
        // A test that calls `exit(0)`: the same output, without the line of the signal.
        let (output, _) = CRASH.split_once("Child process").expect("the signal");
        let ended = run(0, output);
        assert!(!ended.passed());
        assert!(ended.broken().is_some());
    }

    #[test]
    fn a_crash_after_the_last_test_is_an_error() {
        let crashed = run(134, PASSED);
        assert!(!crashed.passed());
        assert_eq!(
            crashed.broken().as_deref(),
            Some("the test program crashed after the tests (exit code 134)")
        );
    }

    #[test]
    fn a_skipped_test_is_not_a_failure() {
        let output = "\
Test Suite 'All tests' passed at 2026-12-28 22:19:24.121.
\t Executed 2 tests, with 1 test skipped and 0 failures (0 unexpected) in 0.002 (0.012) seconds
";
        let skipped = run(0, output);
        assert_eq!((skipped.executed, skipped.failures), (2, 0));
        assert!(skipped.passed());
    }

    #[test]
    fn a_run_with_no_tests_does_not_pass() {
        let output = PASSED.replace("Executed 1 test,", "Executed 0 tests,");
        let empty = run(0, &output);
        assert!(!empty.passed(), "nothing ran, so nothing passed");
        assert_eq!(empty.broken(), None);
    }

    #[test]
    fn output_without_a_summary_is_an_error() {
        assert!(run(1, "dyld: Library not loaded").broken().is_some());
    }

    #[test]
    fn the_tests_of_swift_testing_count() {
        let started = format!("{PASSED}\u{25c7} Test run started.\n");
        let passed = run(
            0,
            &format!(
                "{started}\u{2714} Test run with 1 test in 0 suites passed after 0.004 seconds.\n"
            ),
        );
        assert_eq!((passed.executed, passed.failures), (2, 0));
        assert!(passed.passed());

        let failed = run(
            1,
            &format!(
                "{started}\u{2718} Test run with 1 test in 0 suites failed after 0.023 seconds \
                 with 1 issue.\n"
            ),
        );
        assert_eq!((failed.executed, failed.failures), (2, 1));
        assert!(!failed.passed());
        assert_eq!(failed.broken(), None);

        // A crash, and a test that calls `exit(0)`.
        assert!(run(133, &started).broken().is_some());
        assert!(run(0, &started).broken().is_some());
    }

    #[test]
    fn a_warning_of_swift_testing_is_not_a_failure() {
        let output = format!(
            "{PASSED}\u{25c7} Test run started.\n\u{2714} Test run with 1 test in 0 suites passed \
             after 0.003 seconds with 1 warning.\n"
        );
        let warned = run(1, &output);
        assert_eq!((warned.executed, warned.failures), (2, 0));
        assert!(warned.passed());
    }

    #[test]
    fn a_failure_of_xctest_in_swift_testing_counts() {
        // `XCTFail` in a test of Swift Testing. By itself, that is only a warning.
        let output = format!(
            "{PASSED}\u{25c7} Test run started.\n\u{2718} Test run with 1 test in 0 suites failed \
             after 0.036 seconds with 2 issues (including 1 warning).\n"
        );
        let failed = run(1, &output);
        assert_eq!((failed.executed, failed.failures), (2, 1));
        assert!(!failed.passed());
        assert_eq!(failed.broken(), None);

        let bundle = Path::new("/b/Tests.xctest");
        let command = command(Path::new("/xctest"), "booted", bundle).expect("a command");
        let mode = command.get_envs().find(|(name, _)| *name == INTEROP_MODE);
        let mode = mode.and_then(|(_, value)| value);
        assert_eq!(mode, Some(OsStr::new("complete")));
    }

    #[test]
    fn a_line_that_a_test_prints_is_not_a_summary() {
        let (results, _) = CRASH.split_once("Child process").expect("the signal");
        let ended = TestRun::new(Some(0), PASSED, results);
        assert!(ended.broken().is_some());
        assert_eq!(ended.output, format!("{PASSED}{results}"));

        let passed = TestRun::new(Some(0), "Test run started.\n", PASSED);
        assert!(passed.passed());
    }

    #[test]
    fn the_search_path_of_the_caller_stays() {
        let path = |folders: &[&str], old: &str| {
            let folders: Vec<&Path> = folders.iter().map(Path::new).collect();
            search_path(&folders, OsStr::new(old)).expect("joins")
        };
        assert_eq!(path(&["/b/Part"], "/mine:/other"), "/b/Part:/mine:/other");
        assert_eq!(path(&["/b/Part"], ""), "/b/Part");
        assert_eq!(path(&[], "/mine"), "/mine");
    }
}
