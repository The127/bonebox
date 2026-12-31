//! The song: takes, undo and the files on disk.
//!
//! A recording is never changed or deleted. A take says which part of a
//! recording plays, and where.

mod folder;
mod history;
mod recording;
mod song;
mod time;

pub use folder::{Folder, FolderError};
pub use history::History;
pub use recording::RecordingFile;
pub use song::{Clip, Marker, NewTake, Song, Sound, Take};
pub use time::{Beats, Tempo};
