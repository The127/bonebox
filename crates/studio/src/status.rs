use serde::Serialize;

use crate::Socket;

/// What the app is doing right now.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status {
    /// The distortion, from 0 to 10.
    pub gain: f32,
    /// The loudness, from 0 to 10.
    pub volume: f32,
    /// Where the guitar is plugged in.
    pub input: Socket,
    /// Set while the guitar plays through the amp.
    pub playing: Option<Playing>,
    /// Why the sound stopped or didn't start.
    pub problem: Option<String>,
}

/// The connection to the audio devices while they run.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Playing {
    /// The name of the audio interface.
    pub interface: String,
    /// The name of the speakers or headphones.
    pub output: String,
    /// The highest peak of each input since the last status, up to 1.
    pub input_levels: [f32; 2],
    /// The highest peak of the sound since the last status, up to 1.
    pub output_level: f32,
    /// Missing until the first block was played.
    pub delay: Option<Delay>,
}

/// How long a note takes from the string to your ears.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Delay {
    /// What the app and macOS need.
    pub processing_ms: f64,
    /// What the audio interface and the speakers add.
    pub hardware_ms: f64,
    /// Both together.
    pub total_ms: f64,
}
