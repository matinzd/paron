//! `xcp` — an Xcode build system for Linux.
//!
//! This library parses Xcode project configuration files (both the legacy
//! `.pbxproj` property list and the newer `.xcproj` JSON format) into a common
//! project model, resolves build settings, and will drive the clang/swift/lld
//! toolchain to produce binaries.

pub mod archive;
pub mod bplist;
pub mod car;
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
pub mod scheme;
pub mod resources;
pub mod sdk;
pub mod test_runner;
pub mod sign;
pub mod storyboard;
pub mod swiftpm;
pub mod storyboardtool;
pub mod xcodebuild;
pub mod xcconfig;
pub mod xcstrings;
pub mod xcframework;
pub mod xcproj;
pub mod xml;
pub mod xmlplist;

pub use command::{BuildTarget, CompileEntry, Lang, Toolchain};
pub use executor::{BuildError, BuildOutput, Executor};
pub use pbxproj::{PbxProject, ResolvedSettings, ResolveError, SettingValue, SourceFile};