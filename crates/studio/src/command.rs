use std::fmt;

use serde::{Deserialize, Serialize};

/// Something the user or an AI asks the app to do.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    /// Connects the guitar and starts to play it through the amp.
    Start,
    /// Stops the sound and frees the audio interface.
    Stop,
    /// Sets the distortion.
    SetGain {
        /// From 0, which is clean, to 10.
        value: f32,
    },
    /// Sets the loudness.
    SetVolume {
        /// From 0, which is silent, to 10.
        value: f32,
    },
    /// Chooses where the guitar is plugged in.
    SetInput {
        /// The socket on the audio interface.
        input: Socket,
    },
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

/// Why a command wasn't done, written for the person or AI that sent it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused(pub(crate) String);

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}
