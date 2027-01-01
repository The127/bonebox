//! Lets a program on the same Mac work on the song that is open in the window.
//!
//! The app listens on a socket in the file system, which only the same user can open. A
//! program connects, writes one [`Request`] as a line of JSON and gets one [`Reply`].

mod client;
mod listener;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use bonebox_studio::{Change, SectionMarkerOverview, Studio, TrackOverview};
use serde::{Deserialize, Serialize};

pub use client::{AskError, ask};
pub use listener::Listener;

/// The studio that the window and the programs share. It's empty once the app closes.
pub type SharedStudio = Arc<Mutex<Option<Studio>>>;

/// What a program wants.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "request", rename_all = "snake_case")]
pub enum Request {
    /// Tells what is in the song and how it sounds.
    GetSong,
    /// Tells the MIDI notes of some bars of a track.
    GetNotes {
        /// The id of the track.
        track: u32,
        /// The first bar. The first bar of the song is 1.
        bar: u32,
        /// How many bars.
        bars: u32,
    },
    /// Tells what is sung on a track.
    GetLyrics {
        /// The id of the track.
        track: u32,
    },
    /// Measures how loud the tracks are in some bars.
    MeasureLoudness {
        /// The first bar. The first bar of the song is 1.
        bar: u32,
        /// How many bars.
        bars: u32,
    },
    /// Measures how loud the tracks are in each section.
    MeasureSections,
    /// Saves the song as a snapshot.
    TakeSnapshot {
        /// What it's called.
        name: String,
    },
    /// Gives the song another name.
    RenameSong {
        /// The name now.
        from: String,
        /// The new name.
        to: String,
    },
    /// Makes all of the changes or none.
    EditSong {
        /// They are made in this order.
        changes: Vec<Change>,
    },
}

/// What the app answers. The song stays JSON, because the program only passes it on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "reply", rename_all = "snake_case")]
pub enum Reply {
    /// It worked.
    Done {
        /// The song, or the tracks that an edit changed.
        result: serde_json::Value,
    },
    /// It wasn't possible, and nothing changed.
    Refused {
        /// Why.
        reason: String,
    },
}

/// What an edit answers, so that nobody has to ask for the whole song again.
#[derive(Serialize)]
struct Edited {
    tempo: f64,
    /// Only if they changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    section_markers: Option<Vec<SectionMarkerOverview>>,
    changed_tracks: Vec<TrackOverview>,
}

/// Where the app listens.
#[must_use]
pub fn socket() -> PathBuf {
    let home = std::env::home_dir().unwrap_or_default();
    home.join("Library/Application Support/Bonebox/ai-tools.sock")
}
