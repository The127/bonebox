//! Reads MIDI files, finds out how to play notes on strings, and writes sheet music.

mod drums;
mod midi;
mod sheet;
mod tab;

pub use midi::{MidiError, Score, ScorePart, read};
pub use sheet::{Clef, Head, Sheet, Sign, Staff, Symbol, key, sheet};
pub use tab::{Place, better_tuning, tab};
