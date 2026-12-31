//! `paron doctor`: whether this machine can build an iOS app.
//!
//! Every check answers a question a build would otherwise fail on later, with an
//! error that names something else: no linker, no SDK, no certificate, an
//! expired one.

use std::path::{Path, PathBuf};

/// The outcome of one check.
#[derive(Debug)]
pub struct Check {
    pub name: &'static str,
    pub ok: bool,
    /// Whether a build works but a device will not install what it makes.
    pub limited: bool,
    /// What to do about it when it is not ok.
    pub detail: String,
}

impl Check {
    fn pass(name: &'static str, detail: impl Into<String>) -> Check {
        Check {
            name,
            ok: true,
            limited: false,
            detail: detail.into(),
        }
    }

    fn limited(name: &'static str, detail: impl Into<String>) -> Check {
        Check {
            limited: true,
            ..Check::pass(name, detail)
        }
    }

    fn fail(name: &'static str, detail: impl Into<String>) -> Check {
        Check {
            name,
            ok: false,
            limited: false,
            detail: detail.into(),
        }
    }
}

/// Run every check, in the order a build needs them.
pub fn run() -> Vec<Check> {
    let mut checks = Vec::new();

    let path = std::env::var_os("PATH").unwrap_or_default();
    let sdk = crate::ios::IosSdk::discover(None);
    let swift = match &sdk {
        Ok(Some(sdk)) => Some(crate::ios::SwiftToolchain::for_sdk(sdk)),
        _ => None,
    };

    // The C compiler and the Swift compiler.
    checks.push(match find_program("clang", &path) {
        Some(clang) => Check::pass("clang", clang.display().to_string()),
        None => Check::fail("clang", "install clang (it comes with the Swift toolchain)"),
    });
    checks.push(swiftc_check(
        find_program("swiftc", &path).as_deref(),
        swift.as_ref().and_then(|it| it.as_ref().ok()),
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
            Some(directory) if crate::ios::is_of_swift(&directory) => checks.push(Check::fail(
                "ld64.lld",
                format!(
                    "{} is a part of a Swift toolchain and does not link for iOS; install lld \
                     (Ubuntu: `apt install lld-21`)",
                    directory.join("ld64.lld").display()
                ),
            )),
            Some(directory) => checks.push(Check::pass(
                "ld64.lld",
                format!("{}", directory.join("ld64.lld").display()),
            )),
            None => checks.push(Check::fail(
                "ld64.lld",
                "install lld (Ubuntu: `apt install lld-21`), put it on PATH, or \
                 set PARON_LD64_LLD",
            )),
        }
        checks.push(llvm_check(&crate::standin::llvm_folders()));
    }

    // The SDK.
    match &sdk {
        Ok(Some(sdk)) => {
            checks.push(Check::pass(
                "iOS SDK",
                format!("{} ({})", sdk.name, sdk.root.display()),
            ));
            // Swift support needs the SDK's Swift modules.
            checks.extend(swift.map(|swift| match swift {
                Ok(swift) => {
                    let expected = swift.expected_version;
                    let detail = match swift.expected_tag {
                        Some(tag) => format!("{expected}, built by {tag}"),
                        None => expected,
                    };
                    Check::pass("Swift modules", detail)
                }
                Err(error) => Check::fail(
                    "Swift modules",
                    format!("{error}. Only Objective-C sources build"),
                ),
            }));
        }
        Err(error) => {
            checks.push(Check::fail("iOS SDK", error));
            checks.push(Check::fail("Swift modules", "needs an SDK"));
        }
        Ok(None) => {
            checks.push(Check::fail(
                "iOS SDK",
                if cfg!(target_os = "macos") {
                    "install Xcode, or set IPHONEOS_SDK to an iPhoneOS.sdk"
                } else {
                    "run `paron sdk pack` on a Mac with Xcode, copy the file to this computer, and run \
                     `paron sdk install <file>`"
                },
            ));
            checks.push(Check::fail("Swift modules", "needs an SDK"));
        }
    }

    // A build for a device looks for it too, and works without it. But not with a wrong one.
    if let Err(error) = crate::ios::IosSdk::discover_simulator(None) {
        checks.push(Check::fail("simulator SDK", error));
    }

    // Signing: `openssl`, an identity, and a profile that covers a device.
    let identity = std::env::var("PARON_IDENTITY").ok();
    let identity = identity.filter(|identity| !identity.is_empty());
    checks.push(match find_program("openssl", &path) {
        Some(openssl) => Check::pass("openssl", openssl.display().to_string()),
        None if identity.is_some() => Check::fail("openssl", crate::sign::NO_OPENSSL),
        None => Check::limited(
            "openssl",
            format!(
                "{}. Only signing for a device needs it",
                crate::sign::NO_OPENSSL
            ),
        ),
    });
    match identity {
        Some(identity) => {
            // `path[:password]`, as `--identity` takes it; only the path is shown.
            let path = crate::sign::SigningIdentity::parse(&identity).p12;
            if path.is_file() {
                checks.push(Check::pass("signing identity", path.display().to_string()));
            } else {
                checks.push(Check::fail(
                    "signing identity",
                    format!(
                        "PARON_IDENTITY points at {}, which does not exist",
                        path.display()
                    ),
                ));
            }
        }
        None => checks.push(Check::limited(
            "signing identity",
            "none configured: builds are ad-hoc signed, which a device will not install",
        )),
    }

    match crate::sign::find_profile("*", None) {
        Some(profile) => checks.push(Check::pass(
            "provisioning profile",
            profile.display().to_string(),
        )),
        None => checks.push(Check::limited(
            "provisioning profile",
            "no wildcard profile found; a build looks for one that names its app, or \
             takes --profile",
        )),
    }

    // On a Mac, Xcode has it.
    if !cfg!(target_os = "macos") {
        checks.push(match crate::swift_build::find() {
            Ok(folder) => Check::pass("Swift Build", folder.display().to_string()),
            Err(error) => Check::fail(
                "Swift Build",
                format!(
                    "{error}; nothing builds without it. docs/SWIFT_BUILD.md says how to get it"
                ),
            ),
        });
    }

    checks
}

/// The tools of LLVM that take the place of the ones of Xcode. The linker is in another package.
fn llvm_check(folders: &[PathBuf]) -> Check {
    let find = |tool: &str| {
        let mut programs = folders.iter().map(|folder| folder.join(tool));
        programs.find(|program| program.is_file())
    };
    let missing: Vec<&str> = crate::standin::LLVM_TOOLS
        .into_iter()
        .filter(|tool| find(tool).is_none())
        .collect();
    if missing.is_empty() {
        let first = find(crate::standin::LLVM_TOOLS[0]).unwrap_or_default();
        return Check::pass("LLVM tools", first.display().to_string());
    }
    Check::fail(
        "LLVM tools",
        format!(
            "there is no {}; install LLVM (Ubuntu: `apt install llvm-21`)",
            missing.join(", ")
        ),
    )
}

/// The Swift compiler, and whether it can read the SDK's Swift modules: one of
/// another version cannot, and the build refuses it.
fn swiftc_check(swiftc: Option<&Path>, sdk: Option<&crate::ios::SwiftToolchain>) -> Check {
    let Some(swiftc) = swiftc else {
        return Check::fail(
            "swiftc",
            "install a Swift toolchain; for Swift apps it must match the SDK's Swift version",
        );
    };
    let version = match crate::swift::version_of(&[swiftc.display().to_string()]) {
        Ok(version) => version,
        Err(error) => return Check::fail("swiftc", error),
    };
    match sdk {
        Some(sdk) if !sdk.is_for(&version) => Check::fail(
            "swiftc",
            format!(
                "{} is Swift {version}, and the SDK's modules need Swift {}; install that \
                 toolchain (Objective-C apps build without it)",
                swiftc.display(),
                sdk.expected_version,
            ),
        ),
        _ => Check::pass("swiftc", swiftc.display().to_string()),
    }
}

/// Find a program in the directories of a `PATH`, as a shell would.
pub(crate) fn find_program(name: &str, path: &std::ffi::OsStr) -> Option<PathBuf> {
    std::env::split_paths(path)
        .map(|directory| directory.join(name))
        .find(|program| {
            std::fs::metadata(program)
                .is_ok_and(|meta| meta.is_file() && crate::archive::is_executable(&meta))
        })
}

/// Print the checks and return an exit code: 0 when everything a build needs is
/// present, 1 otherwise.
pub fn run_cli() -> i32 {
    let checks = run();
    let mut failures = 0;
    for check in &checks {
        let mark = match check {
            Check { ok: false, .. } => "FAIL",
            Check { limited: true, .. } => "note",
            _ => "ok  ",
        };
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
        if checks.iter().any(|check| check.limited) {
            println!("The notes above say what else a device or a trial needs.");
        }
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

    #[cfg(unix)]
    #[test]
    fn a_program_is_a_file_that_can_be_run() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join("paron_doctor_path");
        let _ = std::fs::remove_dir_all(&dir);
        for name in ["plain", "real"] {
            std::fs::create_dir_all(dir.join(name)).unwrap();
            std::fs::write(dir.join(name).join("tool"), "#!/bin/sh\n").unwrap();
        }
        let real = dir.join("real/tool");
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o755)).unwrap();

        // The first one cannot be run, so a shell passes over it.
        let path = std::env::join_paths([dir.join("plain"), dir.join("real")]).unwrap();
        assert_eq!(find_program("tool", &path), Some(real));
        assert_eq!(find_program("no-such-program", &path), None);
    }

    #[test]
    fn each_missing_tool_of_llvm_is_named() {
        let dir = std::env::temp_dir().join("paron_doctor_llvm");
        let _ = std::fs::remove_dir_all(&dir);
        // Two folders, because the linker and the tools do not have to be in one.
        let folders = [dir.join("linker"), dir.join("tools")];
        for folder in &folders {
            std::fs::create_dir_all(folder).unwrap();
        }
        let none = llvm_check(&folders);
        assert!(!none.ok);
        for tool in crate::standin::LLVM_TOOLS {
            assert!(none.detail.contains(tool), "{}", none.detail);
            std::fs::write(folders[1].join(tool), "").unwrap();
        }
        assert!(none.detail.contains("llvm-21"), "{}", none.detail);
        assert!(llvm_check(&folders).ok);

        std::fs::remove_file(folders[1].join("dsymutil")).unwrap();
        let one = llvm_check(&folders);
        assert!(!one.ok);
        assert!(one.detail.contains("no dsymutil;"), "{}", one.detail);
    }

    #[cfg(unix)]
    #[test]
    fn a_swiftc_of_another_version_fails_with_the_version_to_install() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join("paron_doctor_swiftc");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let swiftc = dir.join("swiftc");
        std::fs::write(&swiftc, "#!/bin/sh\necho 'Swift version 6.1 (swift-6.1)'\n").unwrap();
        std::fs::set_permissions(&swiftc, std::fs::Permissions::from_mode(0o755)).unwrap();
        let sdk = |version: &str| crate::ios::SwiftToolchain {
            expected_tag: None,
            expected_version: version.to_string(),
        };

        let wrong = swiftc_check(Some(&swiftc), Some(&sdk("6.4.2")));
        assert!(!wrong.ok);
        assert!(wrong.detail.contains("6.4.2"), "got {}", wrong.detail);
        assert!(swiftc_check(Some(&swiftc), Some(&sdk("6.1"))).ok);
        assert!(swiftc_check(Some(&swiftc), None).ok);
        // As that of `swiftly` without a toolchain.
        std::fs::write(&swiftc, "#!/bin/sh\necho 'no toolchain' >&2\nexit 1\n").unwrap();
        let broken = swiftc_check(Some(&swiftc), None);
        assert!(!broken.ok);
        assert!(broken.detail.contains("no toolchain"), "{}", broken.detail);
        assert!(!swiftc_check(None, None).ok);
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
        for expected in ["clang", "swiftc", "iOS SDK", "openssl", "signing"] {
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
        // On a Mac, Xcode has the other tools.
        assert!(cfg!(target_os = "macos") || names.contains(&"LLVM tools"));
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
