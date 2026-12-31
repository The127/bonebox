use serde::{Deserialize, Serialize};

use crate::Beats;

/// A note that somebody should play. The app plays it until there is a recording.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    /// As a MIDI number. 60 is the C in the middle of a piano, and 69 is the A
    /// with 440 Hz.
    pub pitch: u8,
    /// Where it starts in the song.
    pub at: Beats,
    /// How long it is.
    pub length: Beats,
    /// How hard it's played, above 0 and up to 1.
    pub strength: f64,
}
