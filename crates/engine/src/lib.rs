//! Realtime audio: the devices, the amp and the meters.
//!
//! This crate knows nothing about songs or windows. The audio thread never
//! waits, allocates memory or touches files.

#![cfg_attr(test, expect(clippy::float_cmp, reason = "settings pass through unchanged"))]

mod amp;
mod controls;
mod coreaudio;
mod processor;

pub use controls::{Input, Levels};
pub use coreaudio::{Connection, Delay, Engine, EngineError};
