//! The file formats the rest of the tool reads: property lists, XML and JSON.
//!
//! Nothing here knows what a file is for. These modules depend only on each other,
//! never on the build.

pub mod bplist;
pub mod json;
pub mod plist;
pub mod xml;
pub mod xmlplist;
