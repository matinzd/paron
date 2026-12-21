//! Interface Builder documents: storyboards, xibs and the nibs they compile to.
//!
//! These modules depend only on [`crate::formats`], never on the build.

mod colour;
pub mod nib;
pub mod nibtool;
pub mod storyboard;
pub mod storyboardtool;
