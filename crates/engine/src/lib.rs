//! Realtime audio: the devices, the amp and the meters.
//!
//! This crate knows nothing about songs or windows. The audio thread never
//! waits, allocates memory or touches files.

#![cfg_attr(test, expect(clippy::float_cmp, reason = "settings pass through unchanged"))]

mod amp;
mod controls;
mod coreaudio;
mod deck;
mod offline;
mod pitch;
mod processor;
mod tape;
mod transport;
mod voices;

pub use amp::{AmpSettings, Voicing};
pub use controls::{Input, Levels, MAX_TRACKS};
pub use coreaudio::{Connection, Delay, Engine, EngineError};
pub use deck::Deck;
pub use offline::play_through_amp;
pub use pitch::pitch;
pub use processor::Processor;
pub use tape::Tape;
pub use transport::{Part, Roll};
