use std::fmt;

use bonebox_project::{Instrument, Socket, Tuning};
use serde::Deserialize;

/// Something the user or an AI asks the app to do. Places in the song are
/// counted in bars, and the first bar is 0.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    /// Connects the audio interface, so that you hear the guitar.
    Connect,
    /// Frees the audio interface.
    Disconnect,
    /// Counts in one bar and records from the playhead on.
    Record,
    /// Plays the song from the playhead on.
    Play,
    /// Stops playing or recording. The playhead goes back to where it started.
    Stop,
    /// Turns what was played since the last long pause into a take, even though
    /// nobody pressed Record. It goes to the track that was active then.
    Keep,
    /// Moves the playhead.
    SetPlayhead {
        /// The bar it goes to.
        bar: u32,
    },
    /// Sets a marker at the playhead, or removes the one that is there. While the
    /// song plays, this is about the bar that you hear.
    ToggleMarker,
    /// Moves the playhead to a marker.
    GoToMarker {
        /// Its number, from 1 to 20.
        number: u8,
    },
    /// Repeats some bars from the playhead on while playing or recording.
    SetLoop {
        /// How many bars, or nothing to turn the loop off.
        bars: Option<u32>,
    },
    /// Sets the speed. Recordings aren't stretched.
    SetTempo {
        /// Beats per minute, from 40 to 240.
        value: f64,
    },
    /// Turns the click on or off. The count-in always clicks.
    SetClick {
        /// Whether it clicks.
        on: bool,
    },
    /// Turns the tuner for the active track on or off. While it's on, the status
    /// tells which string is played, and you don't hear yourself.
    SetTuner {
        /// Whether it listens.
        on: bool,
    },
    /// Keeps the tuner on one string. Without this it takes the closest one, which
    /// is the wrong one if a string is far off.
    HoldString {
        /// Counted from the lowest string, which is 0. Nothing lets it choose
        /// again.
        string: Option<usize>,
    },
    /// Sets how the strings of a track are tuned.
    SetTuning {
        /// The id of the track.
        track: u32,
        /// The tuning.
        tuning: Tuning,
    },
    /// Lets another take of a clip play.
    ChooseTake {
        /// The id of the clip.
        clip: u32,
        /// The id of the take.
        take: u32,
    },
    /// Takes a clip out of the song. Its recordings stay on disk.
    RemoveClip {
        /// The id of the clip.
        clip: u32,
    },
    /// Goes one change of the song back.
    Undo,
    /// Goes one change of the song forward again.
    Redo,
    /// Starts an empty song in a folder of its own.
    NewSong,
    /// Adds an empty track and makes it the active one.
    AddTrack {
        /// What is played on it.
        instrument: Instrument,
    },
    /// Takes a track out of the song. Its recordings stay on disk.
    RemoveTrack {
        /// The id of the track.
        track: u32,
    },
    /// Makes a track the active one. You hear yourself through its amp, and
    /// recordings go there.
    ChooseTrack {
        /// The id of the track.
        track: u32,
    },
    /// Sets the distortion of a track, or how loud a voice goes in.
    SetGain {
        /// The id of the track.
        track: u32,
        /// From 0, which is clean, to 10.
        value: f32,
    },
    /// Sets the loudness of a track.
    SetVolume {
        /// The id of the track.
        track: u32,
        /// From 0, which is silent, to 10.
        value: f32,
    },
    /// Chooses where the instrument of a track is plugged in.
    SetInput {
        /// The id of the track.
        track: u32,
        /// The socket on the audio interface.
        input: Socket,
    },
    /// Sets whether you hear yourself while you play. A microphone close to the
    /// speakers howls then.
    SetHearYourself {
        /// The id of the track.
        track: u32,
        /// Whether you hear yourself.
        on: bool,
    },
    /// Silences the recordings of a track.
    SetMuted {
        /// The id of the track.
        track: u32,
        /// Whether they are silent.
        on: bool,
    },
    /// Lets only this track play, together with others that have this on.
    SetSolo {
        /// The id of the track.
        track: u32,
        /// Whether it's on.
        on: bool,
    },
}

/// Why a command wasn't done, written for the person or AI that sent it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused(pub(crate) String);

impl Refused {
    pub(crate) fn because(reason: impl fmt::Display) -> Self {
        Self(reason.to_string())
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}
