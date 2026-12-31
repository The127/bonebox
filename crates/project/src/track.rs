use serde::{Deserialize, Serialize};

use crate::Clip;

/// Everything that one instrument plays in the song.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    /// Unique in the song.
    pub id: u32,
    /// What you call it, like "Guitar 2".
    pub name: String,
    /// What is played on it.
    pub instrument: Instrument,
    /// The places where something was recorded.
    pub clips: Vec<Clip>,
}

/// What is played on a track. It decides which amp fits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Instrument {
    /// An electric guitar.
    Guitar,
    /// An electric bass.
    Bass,
    /// An electric violin.
    Violin,
    /// Someone at a microphone.
    Voice,
}

impl Instrument {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Guitar => "Guitar",
            Self::Bass => "Bass",
            Self::Violin => "Violin",
            Self::Voice => "Voice",
        }
    }
}

/// How a track sounds and what it listens to. Undo leaves this alone, so that it
/// never turns a knob behind your back.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// The distortion, or how loud a voice goes in. From 0 to 10.
    pub gain: f32,
    /// The loudness, from 0 to 10.
    pub volume: f32,
    /// Where the instrument is plugged in.
    pub input: Socket,
    /// Whether you hear yourself while you play.
    pub hear_yourself: bool,
    /// Whether the recordings of this track are silent.
    pub muted: bool,
    /// Whether only this track plays, together with others that have it on.
    pub solo: bool,
}

/// A socket on the audio interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Socket {
    /// The first input.
    One,
    /// The second input.
    Two,
}

impl Socket {
    /// The one that this isn't.
    #[must_use]
    pub fn other(self) -> Self {
        match self {
            Self::One => Self::Two,
            Self::Two => Self::One,
        }
    }
}

impl Settings {
    /// A good start for an instrument.
    #[must_use]
    pub fn for_instrument(instrument: Instrument, input: Socket) -> Self {
        let gain = match instrument {
            Instrument::Guitar => 5.0,
            Instrument::Bass | Instrument::Violin | Instrument::Voice => 3.0,
        };
        Self {
            gain,
            // Quiet, because the first note may go straight into headphones.
            volume: 3.0,
            input,
            // A microphone close to the speakers howls.
            hear_yourself: instrument != Instrument::Voice,
            muted: false,
            solo: false,
        }
    }
}
