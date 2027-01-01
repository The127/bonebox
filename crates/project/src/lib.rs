//! The song: takes, undo and the files on disk.
//!
//! A recording is never changed or deleted. A take says which part of a
//! recording plays, and where.

mod drums;
mod effect;
mod file;
mod folder;
mod history;
mod lyrics;
mod notes;
mod recording;
mod singing;
mod snapshots;
mod song;
mod time;
mod track;

pub use drums::{Drum, Drums, Groove, Hit, KitName, Pattern};
pub use effect::{Effect, EffectKind};
pub use folder::{Folder, FolderError, SavedSong, Trouble};
pub use history::History;
pub use lyrics::{LinePlace, LineStart, LyricLine, Lyrics, WordPlace};
pub use notes::Note;
pub use recording::RecordingFile;
pub use snapshots::Snapshot;
pub use song::{Clip, Marker, NewTake, Song, Take};
pub use time::{Beats, Tempo};
pub use track::{AmpModel, Instrument, Settings, Socket, Track, Tuning};
