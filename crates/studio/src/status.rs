use std::path::PathBuf;

use bonebox_notes::Sheet;
use bonebox_project::{AmpModel, Drums, EffectKind, Instrument, Settings, Tuning};
use serde::Serialize;

use crate::TunerStatus;

/// What the app is doing right now. It's small, so ask as often as you like.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status {
    /// The name of the song.
    pub song: String,
    /// The names of all songs.
    pub songs: Vec<String>,
    /// Changes whenever the [`NotesView`] does.
    pub notes_revision: u64,
    /// Changes whenever the [`SongView`] does.
    pub revision: u64,
    /// What the song is doing.
    pub activity: Activity,
    /// Where the song is that you hear, in beats. Negative during the count-in at the start.
    pub beat: f64,
    /// The bar where playing and recording start.
    pub playhead_bar: u32,
    /// How many bars repeat from the playhead on.
    pub loop_bars: Option<u32>,
    /// Beats per minute.
    pub tempo: f64,
    /// Whether the click is on.
    pub metronome: bool,
    /// How many seconds "keep" would save now.
    pub capturable_seconds: Option<f64>,
    /// Whether there is a change to undo.
    pub can_undo: bool,
    /// Whether there is a change to redo.
    pub can_redo: bool,
    /// The tracks from top to bottom.
    pub tracks: Vec<TrackStatus>,
    /// The id of the active track.
    pub active_track: u32,
    /// The id of the track that you hear yourself on and that records. It's
    /// another one than the active track while you work on drums.
    pub live_track: u32,
    /// The id of the track that Record fills. It's the live track, or the active one if
    /// you play its notes on the computer's keyboard.
    pub record_track: u32,
    /// The id of the track that is louder than the others.
    pub focused_track: Option<u32>,
    /// The clip that got a take last.
    pub newest_clip: Option<u32>,
    /// The export that runs, or the result of the last one.
    pub export: Option<ExportStatus>,
    /// Set while the tuner is on.
    pub tuner: Option<TunerStatus>,
    /// Set while you can hear the guitar.
    pub connected: Option<Connected>,
    /// The snapshots of the song, starting with the newest.
    pub snapshots: Vec<SnapshotView>,
    /// Something to know about the song, until somebody closes it.
    pub note: Option<String>,
    /// What an AI just changed. It's there for a while, as long as undo takes back exactly
    /// that.
    pub ai_edit: Option<String>,
    /// What went wrong last.
    pub problem: Option<String>,
}

/// A state of the song to come back to.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SnapshotView {
    /// Its name.
    pub name: String,
    /// When it was taken, in seconds since 1970.
    pub taken: f64,
}

/// How far an export is.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ExportStatus {
    /// It's being written.
    Running {
        /// From 0 to 1.
        progress: f64,
    },
    /// It worked.
    Done {
        /// The new file or folder.
        path: PathBuf,
    },
    /// It didn't work, and nothing was written.
    Failed {
        /// Why.
        reason: String,
    },
}

/// How a track is set.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TrackStatus {
    /// The id for commands.
    pub id: u32,
    /// What it's called.
    pub name: String,
    /// What is played on it.
    pub instrument: Instrument,
    /// The amp that it goes through.
    pub amp: AmpModel,
    /// The amps that it can use.
    pub amps: Vec<AmpModel>,
    /// What the sound goes through, in this order.
    pub effects: Vec<EffectStatus>,
    /// Whether it has notes to play.
    pub has_notes: bool,
    /// The sound of its notes, as a General MIDI number.
    pub program: u8,
    /// Whether it has strings to tune.
    pub can_tune: bool,
    /// Its sound and its input.
    #[serde(flatten)]
    pub settings: Settings,
}

/// How an effect is set.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EffectStatus {
    /// The id for commands. The amp has 0.
    pub id: u32,
    /// What it does.
    pub kind: EffectKind,
    /// Whether the sound goes through it.
    pub is_on: bool,
    /// Its knobs. An amp only has those that change its sound, and never its gain.
    pub knobs: Vec<KnobStatus>,
}

/// A knob of an effect.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct KnobStatus {
    /// Its name for commands, like "mix".
    pub name: &'static str,
    /// From 0 to 10.
    pub value: f32,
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
    /// The name of the audio interface. Without one, songs only play.
    pub interface: Option<String>,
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
    /// How long a sound of the app takes to your ears.
    pub output_ms: f64,
}

/// What is in the song.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SongView {
    /// The tracks from top to bottom.
    pub tracks: Vec<TrackView>,
    /// The places to jump to.
    pub markers: Vec<MarkerView>,
}

/// A line of the lyrics.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LyricView {
    /// What is in it. A heading comes without its brackets.
    pub text: String,
    /// What kind of line it is.
    pub kind: LyricKind,
    /// Where it starts, in beats, if anybody can tell.
    pub beat: Option<f64>,
    /// Whether nobody set that, so that it's only a guess.
    pub is_guess: bool,
    /// Its words, if somebody sings it.
    pub words: Vec<WordView>,
}

/// A word of the lyrics.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WordView {
    /// The word with its comma and everything.
    pub text: String,
    /// Where its first note starts, in beats, if it has notes.
    pub beat: Option<f64>,
    /// Where its last note ends.
    pub end: Option<f64>,
    /// Whether somebody put it there.
    pub is_set: bool,
}

/// What a line of the lyrics is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LyricKind {
    /// Somebody sings it.
    Sung,
    /// The name of a part, like "Chorus".
    Heading,
    /// Nothing is in it.
    Empty,
}

/// A place in the song to jump to.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MarkerView {
    /// Its number, from 1 to 20.
    pub number: u8,
    /// Where it is, in beats.
    pub beat: f64,
    /// What the section that starts there is called.
    pub name: Option<String>,
}

/// What is on a track.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TrackView {
    /// The id for commands.
    pub id: u32,
    /// The places where something was recorded.
    pub clips: Vec<ClipView>,
    /// The kit and the grooves of a drum track.
    pub drums: Option<Drums>,
    /// What is sung on it, with headings and empty lines.
    pub lyrics: Vec<LyricView>,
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

/// What there is to play. It can be long, so only ask when its revision changed.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NotesView {
    /// Only the tracks that have notes.
    pub tracks: Vec<TrackNotesView>,
}

/// What there is to play on a track.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TrackNotesView {
    /// The id of the track.
    pub id: u32,
    /// The names of the open strings from the lowest to the highest. Empty if it
    /// has none, and then there is no tab either.
    pub strings: Vec<&'static str>,
    /// Sorted by time.
    pub notes: Vec<NoteView>,
    /// A tuning that fits better, because some notes are too low for this one.
    pub better_tuning: Option<Tuning>,
    /// The same as sheet music.
    pub sheet: Sheet,
}

/// A note to play.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct NoteView {
    /// As a MIDI number.
    pub pitch: u8,
    /// Its name, like "F#".
    pub name: &'static str,
    /// Where it starts in the song, in beats.
    pub beat: f64,
    /// How long it is, in beats.
    pub beats: f64,
    /// How hard it's played, above 0 and up to 1.
    pub strength: f64,
    /// The string to play it on, counted from the lowest one, which is 0. Missing if
    /// there are no strings, or if a chord has more notes than strings.
    pub string: Option<usize>,
    /// The fret, where 0 is the open string.
    pub fret: Option<u8>,
    /// How many octaves higher than written it's played, because the instrument
    /// doesn't go that low. Negative if it doesn't go that high.
    pub octaves: i8,
    /// The fret where the first finger is.
    pub hand: Option<u8>,
}
