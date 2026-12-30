//! Locates the repository fixtures that tests read.
//!
//! Unit tests live beside the code they exercise, so a bare relative path would
//! resolve against `crates/paron` rather than the repository root. Resolving from
//! [`CARGO_MANIFEST_DIR`] keeps the tests independent of the working directory a
//! test runner happens to use.

use std::path::{Path, PathBuf};

/// The repository root, the directory that holds `fixtures/`.
pub(crate) fn repo_root() -> PathBuf {
    let mut folders = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors();
    let root = folders.nth(2);
    let root = root.expect("the crate sits two directories below the repository root");
    crate::xcproj::real(root).expect("the repository is there")
}

/// The fixture at `relative_path`, resolved from the repository root.
///
/// ```ignore
/// let storyboard = fixture("StoryboardSample/Main.storyboard");
/// ```
pub(crate) fn fixture(relative_path: impl AsRef<Path>) -> PathBuf {
    repo_root().join("fixtures").join(relative_path)
}
