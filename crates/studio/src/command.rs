use std::fmt;
use std::path::PathBuf;

use bonebox_drums::Style;
use bonebox_export::Format;
use bonebox_project::{AmpModel, Drum, EffectKind, Instrument, KitName, Socket, Tuning};
use serde::Deserialize;

use crate::{Change, WrittenNote};

/// Something the user or an AI asks the app to do. Places in the song are
/// counted in bars, and the first bar is 0.
#[derive(Clone, Debug, PartialEq, Deserialize)]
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
    Capture,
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
    /// Names the section that starts at a marker.
    NameMarker {
        /// The number of the marker, from 1 to 20.
        number: u8,
        /// The new name. An empty one takes the old one away.
        name: String,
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
    SetMetronome {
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
    /// Takes a clip or a groove out of the song. Recordings stay on disk.
    RemoveClip {
        /// The id of the clip or groove.
        clip: u32,
    },
    /// Saves the current state of the song as a snapshot, to come back to it later.
    TakeSnapshot,
    /// Goes back to a snapshot. This is one step to undo.
    RestoreSnapshot {
        /// Its name.
        name: String,
    },
    /// Gives a snapshot another name.
    RenameSnapshot {
        /// Its name now.
        name: String,
        /// The new name.
        new: String,
    },
    /// Takes a snapshot out of the list.
    DeleteSnapshot {
        /// Its name.
        name: String,
    },
    /// Replaces what is sung on a voice track. Lines that are still there keep their place.
    SetLyrics {
        /// The id of the track.
        track: u32,
        /// The whole text. A heading is in square brackets, like "[Chorus]".
        text: String,
    },
    /// Lets a line of the lyrics start at the beat that you hear, or at the playhead if the song
    /// doesn't play.
    StartLyric {
        /// The id of the track.
        track: u32,
        /// Its index, also counting headings and empty lines. The first one is 0.
        line: usize,
    },
    /// Puts a word of the lyrics somewhere, and the words around it make room.
    PutWord {
        /// The id of the track.
        track: u32,
        /// The index of its line, like in `StartLyric`.
        line: usize,
        /// Its index in the line.
        word: usize,
        /// Where it starts, in beats.
        beat: f64,
    },
    /// Puts a word of the lyrics on a note before or after the one that it's on.
    MoveWord {
        /// The id of the track.
        track: u32,
        /// The index of its line, like in `StartLyric`.
        line: usize,
        /// Its index in the line.
        word: usize,
        /// How many notes it moves. Negative is to an earlier one.
        notes: i32,
    },
    /// Lets the app find the place of a word again.
    ReleaseWord {
        /// The id of the track.
        track: u32,
        /// The index of its line, like in `StartLyric`.
        line: usize,
        /// Its index in the line. The first one has the place of the line.
        word: usize,
    },
    /// Closes the note about the song.
    CloseNote,
    /// Makes several changes at once, as one step to undo. If one of them isn't possible,
    /// none is made.
    EditSong {
        /// They are made in this order.
        changes: Vec<Change>,
    },
    /// Goes one change of the song back.
    Undo,
    /// Goes one change of the song forward again.
    Redo,
    /// Starts an empty song in a folder of its own.
    NewSong,
    /// Opens another song.
    OpenSong {
        /// Its name.
        name: String,
    },
    /// Gives the song another name.
    RenameSong {
        /// The new name.
        name: String,
    },
    /// Opens the song that comes with the app, and puts it into the library if it isn't there.
    OpenDemoSong,
    /// Makes a new song from a MIDI file, with a track for each instrument.
    ImportSong {
        /// The MIDI file.
        path: PathBuf,
        /// The name of the new song.
        name: String,
    },
    /// Starts a note on a track that the app plays from notes. While you record on it,
    /// the note goes into the song.
    PressKey {
        /// The id of the track.
        track: u32,
        /// As a MIDI number. 60 is the C in the middle of a piano.
        pitch: u8,
        /// How hard, above 0 and up to 1.
        strength: f64,
    },
    /// Ends a note.
    ReleaseKey {
        /// The number that started it.
        pitch: u8,
    },
    /// Takes all notes from a track.
    RemoveNotes {
        /// The id of the track.
        track: u32,
    },
    /// Takes single notes out of a track and puts others in, as one step to undo. To move a
    /// note, take it out and put it in somewhere else. All places are in beats from the start
    /// of the song.
    EditNotes {
        /// The id of the track.
        track: u32,
        /// The notes to take out, exactly as they are. If one of them changed meanwhile,
        /// nothing happens.
        remove: Vec<WrittenNote>,
        /// The notes to put in. They replace equal notes at the same place.
        add: Vec<WrittenNote>,
    },
    /// Moves notes of a track to a grid. Their length stays.
    QuantizeNotes {
        /// The id of the track.
        track: u32,
        /// The notes, exactly as they are, in beats from the start of the song.
        notes: Vec<WrittenNote>,
        /// The distance between two lines, in beats. A 16th is 0.25.
        grid: f64,
        /// How far they go, from 0 to 1, which is right onto the grid.
        strength: f64,
    },
    /// Writes the song to sound files, in the background. The status tells how far it
    /// is.
    Export {
        /// What to write.
        what: ExportWhat,
        /// The kind of file.
        format: Format,
        /// The new file. For every track it's the folder in which a new folder is made.
        path: PathBuf,
    },
    /// Stops an export, or forgets the result of the last one.
    EndExport,
    /// Takes the notes for a track from a MIDI file. If several instruments are in
    /// it, it takes the one that fits the track.
    ImportNotes {
        /// The id of the track.
        track: u32,
        /// The MIDI file.
        path: PathBuf,
    },
    /// Sets whether the app plays the notes of a track where there is no recording.
    SetMidiPlayback {
        /// The id of the track.
        track: u32,
        /// Whether it plays them.
        on: bool,
    },
    /// Sets the sound of the notes.
    SetProgram {
        /// The id of the track.
        track: u32,
        /// A General MIDI number from 0 to 127. 0 is a piano, 19 a church organ, 52
        /// a choir.
        program: u8,
    },
    /// Changes what a track is for, like when an import guessed wrong. Drums can't
    /// be changed.
    SetInstrument {
        /// The id of the track.
        track: u32,
        /// What is played on it.
        instrument: Instrument,
    },
    /// Adds a track and makes it the active one. A drum track starts with a beat
    /// under everything that is recorded.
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
    /// recordings go there. If it's a drum track, both stay on the track before.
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
    /// Lets a track use another amp.
    SetAmp {
        /// The id of the track.
        track: u32,
        /// One of the amps in its status.
        amp: AmpModel,
    },
    /// Adds an effect to a track, at its usual place in the chain.
    AddEffect {
        /// The id of the track.
        track: u32,
        /// What it does. A track has only one amp.
        kind: EffectKind,
    },
    /// Takes an effect out of a track, or its amp.
    RemoveEffect {
        /// The id of the track.
        track: u32,
        /// The id of the effect. The amp has 0.
        effect: u32,
    },
    /// Moves an effect to another place in the chain.
    MoveEffect {
        /// The id of the track.
        track: u32,
        /// The id of the effect. The amp has 0.
        effect: u32,
        /// Its new place, counted from 0.
        to: usize,
    },
    /// Switches an effect on or off.
    SetEffectOn {
        /// The id of the track.
        track: u32,
        /// The id of the effect. The amp has 0.
        effect: u32,
        /// Whether the sound goes through it.
        on: bool,
    },
    /// Turns a knob of an effect. The gain of an amp is `SetGain`.
    SetKnob {
        /// The id of the track.
        track: u32,
        /// The id of the effect. The amp has 0.
        effect: u32,
        /// Its name in the status, like "mix".
        knob: String,
        /// From 0 to 10.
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
    SetMonitoring {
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
    /// Makes one track stand out. The others stay audible but step back.
    Focus {
        /// The id of the track, or nothing to make all equal again.
        track: Option<u32>,
    },
    /// Lets only this track play, together with others that have this on.
    SetSolo {
        /// The id of the track.
        track: u32,
        /// Whether it's on.
        on: bool,
    },
    /// Adds a groove to a drum track. It gets shorter if there is less room.
    AddGroove {
        /// The id of the track.
        track: u32,
        /// The bar where it starts.
        bar: u32,
        /// How many bars it plays.
        bars: u32,
        /// The id of a groove whose beat it copies. Without this it starts with a
        /// rock beat.
        like: Option<u32>,
    },
    /// Sets how many bars a groove plays.
    SetGrooveBars {
        /// The id of the groove.
        groove: u32,
        /// From 1 to 256.
        bars: u32,
    },
    /// Sets how many bars the beat of a groove has before it repeats.
    SetPatternBars {
        /// The id of the groove.
        groove: u32,
        /// 1 or 2. A second bar starts as a copy of the first.
        bars: u32,
    },
    /// Replaces the beat of a groove.
    SetStyle {
        /// The id of the groove.
        groove: u32,
        /// The beat to start from.
        style: Style,
    },
    /// Sets one hit in the beat of a groove.
    SetHit {
        /// The id of the groove.
        groove: u32,
        /// What is hit.
        drum: Drum,
        /// When, in beats from the start of the beat. A 16th is 0.25.
        beat: f64,
        /// How hard, up to 1. Soft is 0.3, normal 0.7. 0 takes the hit out.
        strength: f64,
    },
    /// Chooses the drum kit of a track.
    SetKit {
        /// The id of the track.
        track: u32,
        /// The kit.
        kit: KitName,
    },
    /// Replaces a drum with a WAV file of your own. The song keeps a copy.
    LoadSample {
        /// The id of the track.
        track: u32,
        /// The drum that it replaces.
        drum: Drum,
        /// The WAV file.
        path: PathBuf,
    },
    /// Goes back to the drum of the kit.
    RemoveSample {
        /// The id of the track.
        track: u32,
        /// The drum.
        drum: Drum,
    },
    /// Plays a drum once, to hear it.
    PlayDrum {
        /// The id of the track.
        track: u32,
        /// The drum.
        drum: Drum,
        /// How hard, up to 1.
        strength: f64,
    },
}

/// What an export writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ExportWhat {
    /// Everything together, like you hear it.
    Mixdown,
    /// Each track in a file of its own, and the whole song too. All files start at the
    /// first bar and keep their loudness, so together they are the song again.
    Stems,
    /// One track alone.
    Track {
        /// The id of the track.
        id: u32,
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
