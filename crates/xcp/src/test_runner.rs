//! `xcp test`: build a test bundle and run it.
//!
//! A unit-test bundle is an ordinary target with a different product type; the
//! running is done by the platform's own `xctest` agent, which loads the bundle
//! into a host process. This module builds the bundle and hands it to that agent,
//! then reads the summary line it prints.

use std::path::{Path, PathBuf};
use std::process::Command;

/// What a test run produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestSummary {
    /// Tests the runner executed.
    pub executed: usize,
    /// Tests that failed.
    pub failures: usize,
    /// The runner's own output.
    pub output: String,
}

impl TestSummary {
    /// Whether the run passed: something ran, and nothing failed.
    pub fn passed(&self) -> bool {
        self.executed > 0 && self.failures == 0
    }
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

/// Parse the runner's summary: `Executed 3 tests, with 1 failure (0 unexpected)`.
pub fn parse_summary(output: &str) -> Option<TestSummary> {
    let mut executed = None;
    let mut failures = None;
    for line in output.lines() {
        let line = line.trim();
        if !line.starts_with("Executed ") {
            continue;
        }
        let rest = line.trim_start_matches("Executed ");
        let mut words = rest.split_whitespace();
        if let Some(count) = words.next().and_then(|w| w.parse::<usize>().ok()) {
            executed = Some(count);
        }
        if let Some(position) = rest.find("with ") {
            let after = &rest[position + 5..];
            if let Some(count) = after
                .split_whitespace()
                .next()
                .and_then(|w| w.parse::<usize>().ok())
            {
                failures = Some(count);
            }
        }
    }
    Some(TestSummary {
        executed: executed?,
        failures: failures.unwrap_or(0),
        output: output.to_string(),
    })
}

/// The folders in `build` that have a framework or a dynamic library.
fn products_with_code(build: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for target in std::fs::read_dir(build)? {
        let target = target?.path();
        let Ok(files) = std::fs::read_dir(&target) else {
            continue;
        };
        let mut files = files.filter_map(Result::ok);
        let is_code = |path: PathBuf| {
            path.extension()
                .is_some_and(|it| it == "framework" || it == "dylib")
        };
        if files.any(|file| is_code(file.path())) {
            found.push(target);
        }
    }
    found.sort();
    Ok(found)
}

/// Run `bundle` with the platform's agent in `device` (a simulator identifier or
/// `booted`). The tests find the frameworks of the project beside the folder of the bundle,
/// where the build puts each of them.
pub fn run_bundle(agent: &Path, device: &str, bundle: &Path) -> std::io::Result<TestSummary> {
    let folders = products_with_code(bundle.ancestors().nth(2).unwrap_or(bundle))?;
    let folders = std::env::join_paths(folders).map_err(std::io::Error::other)?;
    let output = Command::new("xcrun")
        .env("SIMCTL_CHILD_DYLD_FRAMEWORK_PATH", &folders)
        .env("SIMCTL_CHILD_DYLD_LIBRARY_PATH", &folders)
        .args([
            "simctl",
            "spawn",
            device,
            &agent.to_string_lossy(),
            "-XCTest",
            "All",
            &bundle.to_string_lossy(),
        ])
        .output()?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    parse_summary(&text).ok_or_else(|| {
        std::io::Error::other(format!("could not read a test summary from:\n{text}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_runner_summary() {
        let output = "Test Suite 'All tests' passed at 2026-12-21.\n\t Executed 3 tests, with 1 failure (0 unexpected) in 0.253 (0.254) seconds\n";
        let summary = parse_summary(output).expect("summary");
        assert_eq!(summary.executed, 3);
        assert_eq!(summary.failures, 1);
        assert!(!summary.passed());
    }

    #[test]
    fn a_clean_run_passes() {
        let output = "\t Executed 2 tests, with 0 failures (0 unexpected) in 0.1 seconds";
        let summary = parse_summary(output).expect("summary");
        assert!(summary.passed());
    }

    #[test]
    fn a_run_with_no_tests_does_not_pass() {
        let output = "\t Executed 0 tests, with 0 failures";
        let summary = parse_summary(output).expect("summary");
        assert!(!summary.passed(), "nothing ran, so nothing passed");
    }

    #[test]
    fn output_without_a_summary_is_not_a_result() {
        assert!(parse_summary("dyld: Library not loaded").is_none());
    }

    #[test]
    fn the_frameworks_of_a_project_are_found_beside_the_tests() {
        let build = std::env::temp_dir().join("xcp_test_runner_products");
        let _ = std::fs::remove_dir_all(&build);
        for folder in ["Part/Part.framework", "Tests/Tests.xctest", "Base"] {
            std::fs::create_dir_all(build.join(folder)).expect("makes a folder");
        }
        std::fs::write(build.join("Base/Base.dylib"), "").expect("writes");
        std::fs::write(build.join("a.json"), "").expect("writes");
        assert_eq!(
            products_with_code(&build).expect("reads"),
            [build.join("Base"), build.join("Part")]
        );
    }
}
