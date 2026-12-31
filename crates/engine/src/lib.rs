//! Realtime audio: the devices, the amp and the meters.
//!
//! This crate knows nothing about songs or windows. The audio thread never
//! waits, allocates memory or touches files.

#![cfg_attr(test, expect(clippy::float_cmp, reason = "settings pass through unchanged"))]

mod amp;
mod boneshaker;
mod chain;
mod controls;
mod coreaudio;
mod deck;
mod dynamics;
mod offline;
mod pedals;
mod pitch;
mod processor;
mod resampler;
mod tape;
mod transport;
mod voices;

pub use amp::Voicing;
pub use chain::{ChainSettings, DeviceKind, DeviceSettings, KNOBS};
pub use controls::{Input, Levels, MAX_TRACKS};
pub use coreaudio::{Connection, Delay, Engine, EngineError};
pub use deck::Deck;
pub use offline::play_through;
pub use pitch::pitch;
pub use processor::Processor;
pub use tape::Tape;
pub use transport::{Part, Roll};
