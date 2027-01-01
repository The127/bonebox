//! Every command the app knows.
//!
//! The window sends its clicks here, and AI tools will use the same commands.
//! Whatever one of them can do, the other can do too.

mod clock;
mod command;
mod demo;
mod drummer;
mod edit;
mod export;
mod guide;
mod import;
mod keyboard;
mod loudness;
mod note_edit;
mod overview;
mod passes;
mod player;
mod session;
mod status;
mod studio;
mod tuner;
mod writer;
mod written;

pub use bonebox_drums::Style;
pub use bonebox_export::Format;
pub use bonebox_project::{
    AmpModel, Drum, EffectKind, Instrument, KitName, Settings, Socket, Tuning,
};
pub use clock::{Clock, SystemClock};
pub use command::{Command, ExportWhat, Refused};
pub use edit::{Change, NewEffect, NewPattern};
pub use loudness::{
    Loudness, LoudnessOverview, MeasuredSection, Measurement, SectionLoudness, TrackLoudness,
};
pub use overview::{
    ClipOverview, DrumsOverview, EffectOverview, Overview, PatternOverview, SectionMarkerOverview,
    TrackOverview,
};
pub use status::{
    Activity, ClipView, Connected, Delay, EffectStatus, ExportStatus, KnobStatus, LyricKind,
    LyricView, MarkerView, NoteView, NotesView, SnapshotView, SongView, Status, TakeView,
    TrackNotesView, TrackStatus, TrackView, WordView,
};
pub use studio::Studio;
pub use tuner::{Heard, StringStatus, TunerStatus};
pub use written::{LyricsOverview, NotesOverview, WrittenBeat, WrittenLyric, WrittenNote};
