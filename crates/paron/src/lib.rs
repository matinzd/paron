//! Paron builds iOS apps from Xcode projects, on Linux and macOS.
//!
//! This library parses Xcode project configuration files (both the legacy
//! `.pbxproj` property list and the newer `.xcproj` JSON format) into a common
//! project model, resolves build settings, drives the clang/swift/lld toolchain,
//! and packages and signs the app that comes out.

pub mod archive;
pub mod assets;
pub mod cms;
pub mod command;
pub mod doctor;
pub mod executor;
pub mod filetype;
pub mod flags;
pub mod formats;
pub mod framework;
pub mod ib;
pub mod infoplist;
pub mod ios;
pub mod left_out;
pub mod package;
pub mod pbxproj;
pub mod pif;
pub mod resources;
pub mod scheme;
pub mod sdk;
pub mod settings;
pub mod sign;
pub mod standin;
pub mod swift;
pub mod swift_build;
pub mod swiftpm;
#[cfg(test)]
mod test_fixtures;
pub mod test_runner;
pub mod version_info;
pub mod xcconfig;
pub mod xcframework;
pub mod xcodebuild;
pub mod xcproj;
pub mod xcstrings;

pub use command::{BuildTarget, CompileEntry, Toolchain};
pub use executor::{BuildError, BuildOutput, Executor};
pub use filetype::Lang;
pub use pbxproj::{PbxProject, ResolveError, SourceFile};
pub use settings::{ResolvedSettings, Scope};
