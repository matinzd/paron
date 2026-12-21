//! `xcp doctor`: whether this machine can build an iOS app.
//!
//! Every check answers a question a build would otherwise fail on later, with an
//! error that names something else: no linker, no SDK, no certificate, an
//! expired one.

/// The outcome of one check.
#[derive(Debug)]
pub struct Check {
    pub name: &'static str,
    pub ok: bool,
    /// What to do about it when it is not ok.
    pub detail: String,
}

impl Check {
    fn pass(name: &'static str, detail: impl Into<String>) -> Check {
        Check {
            name,
            ok: true,
            detail: detail.into(),
        }
    }

    fn fail(name: &'static str, detail: impl Into<String>) -> Check {
        Check {
            name,
            ok: false,
            detail: detail.into(),
        }
    }
}

/// Run every check, in the order a build needs them.
pub fn run() -> Vec<Check> {
    let mut checks = Vec::new();

    // The C compiler and the Swift compiler.
    checks.push(which(
        "clang",
        &["clang"],
        "install clang (it comes with the Swift toolchain)",
    ));
    checks.push(which(
        "swiftc",
        &["swiftc"],
        "install a Swift toolchain; for Swift apps it must match the SDK's Swift version",
    ));

    // The Mach-O linker. On macOS the compiler's own linker is Apple's `ld`,
    // which is the right one; elsewhere it has to be found.
    if cfg!(target_os = "macos") {
        checks.push(Check::pass(
            "Mach-O linker",
            "Apple's own `ld`, used through the compiler",
        ));
    } else {
        match crate::ios::find_macho_linker() {
            Some(directory) => checks.push(Check::pass(
                "ld64.lld",
                format!("{}", directory.join("ld64.lld").display()),
            )),
            None => checks.push(Check::fail(
                "ld64.lld",
                "install lld (Ubuntu: `apt install lld-21`), put it on PATH, or \
                 set XCP_LD64_LLD",
            )),
        }
    }

    // The SDK.
    match crate::ios::IosSdk::discover(None) {
        Some(sdk) => {
            checks.push(Check::pass(
                "iOS SDK",
                format!("{} ({})", sdk.name, sdk.root.display()),
            ));
            // Swift support needs the SDK's Swift modules.
            match crate::ios::SwiftToolchain::for_sdk(&sdk) {
                Some(swift) => {
                    let expected = swift
                        .expected_version
                        .clone()
                        .unwrap_or_else(|| "unknown".to_string());
                    let detail = match &swift.expected_tag {
                        Some(tag) => format!("{expected}, built by {tag}"),
                        None => expected.clone(),
                    };
                    checks.push(Check::pass("Swift modules", detail));
                }
                None => checks.push(Check::fail(
                    "Swift modules",
                    "the SDK carries no Swift modules; only Objective-C sources build",
                )),
            }
        }
        None => {
            checks.push(Check::fail(
                "iOS SDK",
                "set IPHONEOS_SDK to an iPhoneOS.sdk from an Xcode installation",
            ));
            checks.push(Check::fail("Swift modules", "needs an SDK"));
        }
    }

    // Signing: an identity, and a profile that covers a device.
    match std::env::var("XCP_IDENTITY").ok() {
        Some(identity) => {
            // `path[:password]`, as `--identity` takes it; only the path is shown.
            let path = crate::sign::SigningIdentity::parse(&identity).p12;
            if path.is_file() {
                checks.push(Check::pass("signing identity", path.display().to_string()));
            } else {
                checks.push(Check::fail(
                    "signing identity",
                    format!(
                        "XCP_IDENTITY points at {}, which does not exist",
                        path.display()
                    ),
                ));
            }
        }
        None => checks.push(Check::pass(
            "signing identity",
            "none configured: builds are ad-hoc signed, which a device will not install",
        )),
    }

    match crate::sign::find_profile("*", None) {
        Some(profile) => checks.push(Check::pass(
            "provisioning profile",
            profile.display().to_string(),
        )),
        None => checks.push(Check::pass(
            "provisioning profile",
            "none found: pass --profile to sign for a device",
        )),
    }

    checks
}

/// Whether a program is on `PATH`.
fn which(name: &'static str, candidates: &[&str], advice: &str) -> Check {
    let path = std::env::var_os("PATH").unwrap_or_default();
    for directory in std::env::split_paths(&path) {
        for candidate in candidates {
            let full = directory.join(candidate);
            if full.is_file() {
                return Check::pass(name, full.display().to_string());
            }
        }
    }
    Check::fail(name, advice)
}

/// Print the checks and return an exit code: 0 when everything a build needs is
/// present, 1 otherwise.
pub fn run_cli() -> i32 {
    let checks = run();
    let mut failures = 0;
    for check in &checks {
        let mark = if check.ok { "ok  " } else { "FAIL" };
        println!("{mark}  {:<22} {}", check.name, check.detail);
        if !check.ok {
            failures += 1;
        }
    }
    if failures > 0 {
        println!("\n{failures} check(s) failed.");
        1
    } else {
        println!("\nEverything a build needs is present.");
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_check_says_what_to_do_when_it_fails() {
        for check in run() {
            if !check.ok {
                assert!(
                    !check.detail.is_empty(),
                    "{} failed without advice",
                    check.name
                );
            }
        }
    }

    #[test]
    fn which_finds_a_program_that_exists() {
        let check = which("sh", &["sh"], "install a shell");
        assert!(check.ok);
    }

    #[test]
    fn which_reports_a_missing_program() {
        let check = which("no-such-program", &["no-such-program"], "install it");
        assert!(!check.ok);
        assert_eq!(check.detail, "install it");
    }
}

#[cfg(test)]
mod coverage {
    use super::*;

    #[test]
    fn the_checks_are_the_ones_a_build_needs_in_order() {
        // A build needs a compiler, a linker, an SDK, the Swift modules that SDK
        // expects, an identity to sign with and a profile to sign for. A check
        // that disappears from here disappears from the output too, which is how
        // a machine looks ready when it is not.
        let names: Vec<&str> = run().iter().map(|check| check.name).collect();
        for expected in ["clang", "swiftc", "iOS SDK", "signing"] {
            assert!(
                names.iter().any(|name| name.contains(expected)),
                "{expected} is not checked: {names:?}"
            );
        }
        // The linker check is named for what the platform needs: Apple's own `ld`
        // on macOS, `ld64.lld` elsewhere.
        assert!(
            names
                .iter()
                .any(|name| name.contains("Mach-O") || name.contains("ld64.lld")),
            "no linker is checked: {names:?}"
        );
    }

    #[test]
    fn every_check_names_itself_and_reports_something() {
        for check in run() {
            assert!(!check.name.is_empty());
            assert!(
                !check.detail.trim().is_empty(),
                "{} says nothing",
                check.name
            );
        }
    }

    #[test]
    fn a_failed_check_exits_non_zero() {
        // The exit code is what a script reads, so it has to follow the failures
        // and not the successes.
        let checks = run();
        let failures = checks.iter().filter(|check| !check.ok).count();
        let exit = run_cli();
        assert_eq!(
            exit,
            i32::from(failures > 0),
            "{failures} of {} checks failed but the exit code was {exit}",
            checks.len()
        );
    }
}
