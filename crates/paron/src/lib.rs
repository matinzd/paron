//! Paron is a cross-platform, Xcode-compatible build tool. It builds iOS apps.
//!
//! This library reads an Xcode project, as a `.pbxproj` or a `.xcproj`, writes the description of
//! it that Swift Build takes, and starts Swift Build. That is the engine of Xcode: it plans the
//! build, and starts the compilers and the other tools. This library is also the tools that only a
//! Mac has, such as `ibtool`, `actool` and `codesign`, and it makes the `.xcarchive` and the `.ipa`.
//! `docs/DESIGN.md` has the whole way of a build.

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
