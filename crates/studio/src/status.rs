use serde::Serialize;

use crate::{Note, Socket};

/// What the app is doing right now. It's small, so ask as often as you like.
#[expect(clippy::struct_excessive_bools, reason = "they don't depend on each other")]
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status {
    /// The name of the song.
    pub song: String,
    /// Changes whenever the [`SongView`] does.
    pub revision: u64,
    /// What the song is doing.
    pub activity: Activity,
    /// Where the song is, in beats. Negative during the count-in at the start.
    pub beat: f64,
    /// The bar where playing and recording start.
    pub playhead_bar: u32,
    /// How many bars repeat from the playhead on.
    pub loop_bars: Option<u32>,
    /// Beats per minute.
    pub tempo: f64,
    /// Whether the click is on.
    pub click: bool,
    /// How many seconds "keep" would save now.
    pub keepable_seconds: Option<f64>,
    /// Whether there is a change to undo.
    pub can_undo: bool,
    /// Whether there is a change to redo.
    pub can_redo: bool,
    /// The distortion, from 0 to 10.
    pub gain: f32,
    /// The loudness, from 0 to 10.
    pub volume: f32,
    /// Where the guitar is plugged in.
    pub input: Socket,
    /// Whether the tuner is on.
    pub tuner: bool,
    /// The note that is played, while the tuner is on.
    pub note: Option<Note>,
    /// Set while you can hear the guitar.
    pub connected: Option<Connected>,
    /// What went wrong last.
    pub problem: Option<String>,
}

/// What the song is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Activity {
    /// Nothing runs. The guitar can still be heard.
    Stopped,
    /// The song plays.
    Playing,
    /// The click counts in, and recording starts after it.
    CountingIn,
    /// A take is being recorded.
    Recording,
}

/// The audio devices while they run.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Connected {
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

/// What is in the song.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SongView {
    /// The places where something was recorded.
    pub clips: Vec<ClipView>,
    /// The places to jump to.
    pub markers: Vec<MarkerView>,
}

/// A place in the song to jump to.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct MarkerView {
    /// Its number, from 1 to 20.
    pub number: u8,
    /// Where it is, in beats.
    pub beat: f64,
}

/// A place in the song with its takes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ClipView {
    /// The id for commands.
    pub id: u32,
    /// The id of the take that plays.
    pub playing: u32,
    /// Oldest first.
    pub takes: Vec<TakeView>,
}

/// One take.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TakeView {
    /// The id for commands.
    pub id: u32,
    /// Where it starts in the song, in beats.
    pub start_beat: f64,
    /// How long it is, in beats.
    pub beats: f64,
    /// The loudness over time, for drawing.
    pub peaks: Vec<f32>,
    /// Whether its recording is missing on disk.
    pub missing: bool,
}
