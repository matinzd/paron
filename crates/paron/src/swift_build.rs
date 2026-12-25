//! Where the Swift Build is that `paron` builds with. See `docs/SWIFT_BUILD.md`.

use std::path::{Path, PathBuf};

/// The version that `scripts/build-swift-build.sh` makes, and that `paron` is tested with.
pub const VERSION: &str = "6.4.4-1";

/// The folder that has `swbuild`: `PARON_SWIFT_BUILD`, or `../lib/paron/swift-build` from the
/// folder of `paron`.
pub fn find() -> Result<PathBuf, String> {
    let chosen = std::env::var_os("PARON_SWIFT_BUILD").filter(|folder| !folder.is_empty());
    match chosen {
        Some(folder) => check(PathBuf::from(folder)),
        None => {
            let paron = std::env::current_exe()
                .and_then(std::fs::canonicalize)
                .map_err(|error| format!("cannot find the folder of paron: {error}"))?;
            check(beside(&paron))
        }
    }
}

fn beside(paron: &Path) -> PathBuf {
    let folder = paron.parent().unwrap_or(Path::new("/"));
    let above = folder.parent().unwrap_or(folder);
    above.join("lib/paron/swift-build")
}

fn check(folder: PathBuf) -> Result<PathBuf, String> {
    if !folder.join("swbuild").is_file() {
        return Err(format!("{} has no Swift Build", folder.display()));
    }
    // One that somebody compiled without the script has no version.
    match std::fs::read_to_string(folder.join("VERSION")) {
        Ok(version) if version.trim() != VERSION => Err(format!(
            "{} is Swift Build {}, and this paron needs {VERSION}",
            folder.display(),
            version.trim()
        )),
        _ => Ok(folder),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_makes_the_version_that_paron_needs() {
        let script = include_str!("../../../scripts/build-swift-build.sh");
        assert!(script.contains(&format!("\nversion={VERSION}\n")));
    }

    #[test]
    fn it_is_in_the_folder_beside_the_one_of_paron() {
        assert_eq!(
            beside(Path::new("/opt/paron/bin/paron")),
            Path::new("/opt/paron/lib/paron/swift-build")
        );
    }

    #[test]
    fn another_version_is_an_error() {
        let folder = std::env::temp_dir().join("paron_swift_build_version");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        assert!(
            check(folder.clone())
                .unwrap_err()
                .contains("no Swift Build")
        );

        std::fs::write(folder.join("swbuild"), "").unwrap();
        assert_eq!(check(folder.clone()), Ok(folder.clone()));
        std::fs::write(folder.join("VERSION"), format!("{VERSION}\n")).unwrap();
        assert_eq!(check(folder.clone()), Ok(folder.clone()));
        std::fs::write(folder.join("VERSION"), "6.4.3-1\n").unwrap();
        assert!(
            check(folder)
                .unwrap_err()
                .contains("is Swift Build 6.4.3-1")
        );
    }
}
