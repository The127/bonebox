//! The drum kits, the beats to start from, and the sound of a drum track.
//!
//! A drum track is turned into one recording before it plays. The audio thread
//! then has nothing more to do than for any other track.

mod kit;
mod render;
mod style;

pub use kit::{Kit, Sample};
pub use render::render;
pub use style::Style;
