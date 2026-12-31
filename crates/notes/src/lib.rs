//! Reads MIDI files and finds out how to play notes on strings.

mod drums;
mod midi;
mod tab;

pub use midi::{MidiError, Score, ScorePart, read};
pub use tab::{Place, tab};
