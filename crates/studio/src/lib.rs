//! Every command the app knows.
//!
//! The window sends its clicks here, and AI tools will use the same commands.
//! Whatever one of them can do, the other can do too.

mod command;
mod passes;
mod player;
mod session;
mod status;
mod studio;
mod tuner;
mod writer;

pub use command::{Command, Refused, Socket};
pub use status::{Activity, ClipView, Connected, Delay, MarkerView, SongView, Status, TakeView};
pub use studio::Studio;
pub use tuner::Note;
