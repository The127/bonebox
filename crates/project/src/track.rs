use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::{Clip, Drums, Effect, Lyrics, Note};

/// Everything that one instrument plays in the song.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    /// Unique in the song.
    pub id: u32,
    /// What you call it, like "Guitar 2".
    pub name: String,
    /// What is played on it.
    pub instrument: Instrument,
    /// The amp that it goes through.
    pub amp: AmpModel,
    /// What the sound goes through, in this order. The amp is one of them.
    pub effects: Vec<Effect>,
    /// The places where something was recorded.
    pub clips: Vec<Clip>,
    /// What somebody should play, sorted by time. The app plays it where there is
    /// no recording.
    pub notes: Arc<[Note]>,
    /// The sound of the notes, as a General MIDI number from 0 to 127.
    pub program: Option<u8>,
    /// Only a drum track has this.
    pub drums: Option<Drums>,
    /// What is sung on it.
    pub lyrics: Lyrics,
}

/// What is played on a track. It decides which amp fits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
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
    /// Drums that the app plays.
    Drums,
    /// A piano, an organ, a choir or anything else that the app plays from notes.
    Keys,
}

/// An amp whose sound never changes, because people keep their songs for years. A better
/// one gets a new name, and only new tracks use it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum AmpModel {
    /// The first guitar amp. More distortion also makes it louder.
    #[serde(rename = "guitar-1")]
    Guitar1,
    /// A guitar amp that is equally loud with any distortion.
    #[serde(rename = "guitar-2")]
    Guitar2,
    /// The first bass amp. More distortion also makes it louder.
    #[serde(rename = "bass-1")]
    Bass1,
    /// A bass amp that is equally loud with any distortion.
    #[serde(rename = "bass-2")]
    Bass2,
    /// A high gain amp, captured from a real one.
    #[serde(rename = "boneshaker-1")]
    Boneshaker1,
    /// For voices, violins and keys.
    #[serde(rename = "clean-1")]
    Clean1,
    /// For drums.
    #[serde(rename = "drums-1")]
    Drums1,
}

impl AmpModel {
    /// The amp that a new track gets.
    #[must_use]
    pub fn newest(instrument: Instrument) -> Self {
        match instrument {
            Instrument::Guitar => Self::Guitar2,
            Instrument::Bass => Self::Bass2,
            _ => Self::first(instrument),
        }
    }

    /// The amp of all songs from before there was a choice.
    pub(crate) fn first(instrument: Instrument) -> Self {
        match instrument {
            Instrument::Guitar => Self::Guitar1,
            Instrument::Bass => Self::Bass1,
            Instrument::Violin | Instrument::Voice | Instrument::Keys => Self::Clean1,
            Instrument::Drums => Self::Drums1,
        }
    }

    /// The amps that somebody can choose for an instrument.
    #[must_use]
    pub fn choices(instrument: Instrument) -> Vec<Self> {
        let newest = Self::newest(instrument);
        match instrument {
            Instrument::Guitar | Instrument::Bass | Instrument::Violin => {
                vec![newest, Self::Boneshaker1]
            }
            Instrument::Voice | Instrument::Drums | Instrument::Keys => vec![newest],
        }
    }

    /// The amp with this name, if this instrument can use it.
    pub(crate) fn named(name: &str, instrument: Instrument) -> Option<Self> {
        let mut models = Self::choices(instrument).into_iter().chain([Self::first(instrument)]);
        models.find(|model| model.name() == name)
    }

    /// Its name in the song file.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Guitar1 => "guitar-1",
            Self::Guitar2 => "guitar-2",
            Self::Bass1 => "bass-1",
            Self::Bass2 => "bass-2",
            Self::Boneshaker1 => "boneshaker-1",
            Self::Clean1 => "clean-1",
            Self::Drums1 => "drums-1",
        }
    }
}

impl Instrument {
    /// Whether you record it, unlike drums and keys that the app plays.
    #[must_use]
    pub fn is_recorded(self) -> bool {
        !matches!(self, Self::Drums | Self::Keys)
    }

    /// The usual sound for its notes, as a General MIDI number.
    #[must_use]
    pub fn program(self) -> u8 {
        match self {
            // Clean, because the amp of the track does the rest.
            Self::Guitar => 27,
            Self::Bass => 33,
            Self::Violin => 40,
            Self::Voice => 53,
            Self::Drums | Self::Keys => 0,
        }
    }

    /// Its name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Guitar => "Guitar",
            Self::Bass => "Bass",
            Self::Violin => "Violin",
            Self::Voice => "Voice",
            Self::Drums => "Drums",
            Self::Keys => "Keys",
        }
    }
}

/// How the strings are tuned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Tuning {
    /// What everyone learns first.
    #[default]
    Standard,
    /// All strings a half step lower.
    HalfStepDown,
    /// All strings a whole step lower.
    WholeStepDown,
    /// Only the lowest string a whole step lower.
    DropD,
    /// Everything a whole step lower, and the lowest string two. A power chord needs
    /// only one finger, which is why heavy bands like it.
    DropC,
}

impl Instrument {
    /// The open strings from the lowest to the highest, as MIDI notes. A voice
    /// and drums have none, so there is nothing to tune.
    #[must_use]
    pub fn strings(self, tuning: Tuning) -> Vec<u8> {
        let mut strings = match self {
            Self::Guitar => vec![40, 45, 50, 55, 59, 64],
            Self::Bass => vec![28, 33, 38, 43],
            Self::Violin => vec![55, 62, 69, 76],
            Self::Voice | Self::Drums | Self::Keys => vec![],
        };
        for (index, string) in strings.iter_mut().enumerate() {
            *string -= match tuning {
                Tuning::HalfStepDown => 1,
                Tuning::DropC if index == 0 => 4,
                Tuning::WholeStepDown | Tuning::DropC => 2,
                Tuning::DropD if index == 0 => 2,
                Tuning::Standard | Tuning::DropD => 0,
            };
        }
        strings
    }

    /// The tunings that people use on it.
    #[must_use]
    pub fn tunings(self) -> &'static [Tuning] {
        match self {
            Self::Guitar | Self::Bass => &[
                Tuning::Standard,
                Tuning::HalfStepDown,
                Tuning::WholeStepDown,
                Tuning::DropD,
                Tuning::DropC,
            ],
            Self::Violin => &[Tuning::Standard],
            Self::Voice | Self::Drums | Self::Keys => &[],
        }
    }
}

/// How a track sounds and what it listens to.
#[expect(clippy::struct_excessive_bools, reason = "they don't depend on each other")]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// The distortion, or how loud a voice goes in. From 0 to 10.
    pub gain: f32,
    /// The loudness, from 0 to 10.
    pub volume: f32,
    /// Where the instrument is plugged in.
    pub input: Socket,
    /// Whether you hear yourself while you play.
    pub monitoring: bool,
    /// Whether the recordings of this track are silent.
    pub muted: bool,
    /// Whether only this track plays, together with others that have it on.
    pub solo: bool,
    /// How the strings are tuned.
    #[serde(default)]
    pub tuning: Tuning,
    /// Whether the app plays the notes where there is no recording.
    #[serde(default = "yes")]
    pub midi_playback: bool,
}

fn yes() -> bool {
    true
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
            Instrument::Drums | Instrument::Keys => 0.0,
        };
        Self {
            gain,
            volume: 5.0,
            input,
            // A microphone close to the speakers howls.
            monitoring: instrument != Instrument::Voice,
            muted: false,
            solo: false,
            tuning: Tuning::Standard,
            midi_playback: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_d_only_lowers_the_lowest_string() {
        // act
        let strings = Instrument::Guitar.strings(Tuning::DropD);

        // assert
        assert_eq!(strings, [38, 45, 50, 55, 59, 64]);
    }
}
