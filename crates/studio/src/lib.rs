//! Every command the app knows.
//!
//! The window sends its clicks here, and AI tools will use the same commands.
//! Whatever one of them can do, the other can do too.

mod command;
mod player;
mod status;
mod studio;

pub use command::{Command, Refused, Socket};
pub use status::{Delay, Playing, Status};
pub use studio::Studio;
