//! `xcp` — an Xcode build system for Linux.
//!
//! This library parses Xcode project configuration files (both the legacy
//! `.pbxproj` property list and the newer `.xcproj` JSON format) into a common
//! project model, resolves build settings, drives the clang/swift/lld toolchain,
//! and packages and signs the app that comes out.

pub mod archive;
pub mod bplist;
pub mod car;
pub mod catalog;
pub mod cms;
pub mod command;
pub mod doctor;
pub mod executor;
pub mod ios;
pub mod json;
pub mod nib;
pub mod nibtool;
pub mod package;
pub mod pbxproj;
pub mod plist;
pub mod resources;
pub mod scheme;
pub mod sdk;
pub mod sign;
pub mod storyboard;
pub mod storyboardtool;
pub mod swiftpm;
#[cfg(test)]
mod test_fixtures;
pub mod test_runner;
pub mod xcconfig;
pub mod xcframework;
pub mod xcodebuild;
pub mod xcproj;
pub mod xcstrings;
pub mod xml;
pub mod xmlplist;

pub use command::{BuildTarget, CompileEntry, Lang, Toolchain};
pub use executor::{BuildError, BuildOutput, Executor};
pub use pbxproj::{PbxProject, ResolveError, ResolvedSettings, SettingValue, SourceFile};
