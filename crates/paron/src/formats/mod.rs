//! The file formats the rest of the tool reads: property lists, XML, JSON,
//! PNG, JPEG and HEIC.
//!
//! Nothing here knows what a file is for. These modules depend only on each other,
//! never on the build.

pub mod bplist;
pub mod heif;
mod inflate;
pub mod jpeg;
pub mod json;
pub mod keyed_archive;
pub mod plist;
pub mod png;
pub(crate) mod swift_text;
pub mod xml;
pub mod xmlplist;
