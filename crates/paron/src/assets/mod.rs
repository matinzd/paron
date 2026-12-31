//! Asset catalogues: `.xcassets` and the `Assets.car` they compile to.
//!
//! These modules depend only on [`crate::formats`], never on the build.

mod atlas;
pub mod car;
pub mod car_writer;
pub mod catalog;
mod color;
mod file_types;
mod icon_composer;
pub mod launch;
mod lzvn;
pub mod rendition;
pub mod stickers;
pub mod symbols;
pub mod texture_atlas;
