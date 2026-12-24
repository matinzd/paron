//! `paron test`: build a test bundle and run it.
//!
//! A unit-test bundle is an ordinary target with a different product type; the
//! running is done by the platform's own `xctest` agent, which loads the bundle
//! into a host process. This module builds the bundle and hands it to that agent,
//! then reads the summary line it prints.

use std::ffi::{OsStr, OsString};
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

/// The folders in `build` with the products that the tests of `target` use. A build of
/// another target can leave products there that are not for these tests.
pub fn product_folders(
    project: &crate::pbxproj::PbxProject,
    build: &Path,
    target: &str,
) -> std::io::Result<Vec<PathBuf>> {
    // The system looks for them from another folder.
    let build = std::path::absolute(build)?;
    let targets = project.build_order(target).into_iter();
    let others = targets.filter(|it| it != target);
    Ok(others.map(|it| build.join(it)).collect())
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

/// Run `bundle` with the platform's agent in `device` (a simulator identifier or
/// `booted`). The tests find the frameworks of the project in `folders`.
pub fn run_bundle(
    agent: &Path,
    device: &str,
    folders: &[PathBuf],
    bundle: &Path,
) -> std::io::Result<TestSummary> {
    let folders = folders.iter().map(PathBuf::as_path);
    let output = Command::new("xcrun")
        .envs(library_folders("SIMCTL_CHILD_", folders)?)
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
    fn tests_find_the_products_of_their_own_dependencies() {
        let text = r#"{ objects = {
            A1 = {isa = PBXProject; targets = (T1, T2, T3); };
            T1 = {isa = PBXNativeTarget; name = Tests; dependencies = (D1);
                  productType = "com.apple.product-type.bundle.unit-test"; };
            T2 = {isa = PBXNativeTarget; name = Part;
                  productType = "com.apple.product-type.framework"; };
            T3 = {isa = PBXNativeTarget; name = Other;
                  productType = "com.apple.product-type.framework"; };
            D1 = {isa = PBXTargetDependency; target = T2; };
        }; rootObject = A1; }"#;
        let project = crate::pbxproj::PbxProject::parse(text.as_bytes()).expect("parses");
        // A relative folder: the tests run in another one.
        let folders = product_folders(&project, Path::new(".build"), "Tests").expect("finds");
        let here = std::env::current_dir().expect("a folder");
        assert_eq!(folders, [here.join(".build/Part")]);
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
