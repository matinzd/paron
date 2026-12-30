//! Paron is a cross-platform, Xcode-compatible build tool. It builds iOS apps.
//!
//! This library parses Xcode project configuration files (both the legacy
//! `.pbxproj` property list and the newer `.xcproj` JSON format) into a common
//! project model, resolves build settings, drives the clang/swift/lld toolchain,
//! and packages and signs the app that comes out.

mod accents;
mod app_intents;
pub mod archive;
pub mod assets;
mod clang;
pub mod cms;
pub mod core_data;
pub mod doctor;
pub mod filetype;
pub mod formats;
pub mod ib;
pub mod intent_definition;
pub mod ios;
pub mod package;
pub mod pbxproj;
pub mod pif;
pub mod scheme;
pub mod sdk;
pub mod settings;
pub mod sign;
pub mod standin;
pub mod swift;
pub mod swift_build;
#[cfg(test)]
mod test_fixtures;
pub mod test_runner;
pub mod xcconfig;
pub mod xcodebuild;
pub mod xcproj;
pub mod xcstrings;

pub use pbxproj::{PbxProject, ResolveError};
pub use settings::{ResolvedSettings, Scope};
