//! The song file. It has types of its own, so that a change in the code never changes
//! what is on the disk by accident.
//!
//! `v6` is the format of today. Each older one is only read, and turns into the next
//! one.

mod leftovers;
mod v5;
mod v6;

use std::collections::BTreeMap;

use serde::Deserialize;

pub(crate) use leftovers::Leftovers;

use crate::{FolderError, Settings, Song};

pub(crate) const FORMAT: u32 = 6;

/// What was in a song file.
#[derive(Debug)]
pub(crate) struct Read {
    pub(crate) format: u32,
    pub(crate) song: Song,
    pub(crate) settings: BTreeMap<u32, Settings>,
    /// What this version doesn't know. It has to go back into the file.
    pub(crate) leftovers: Leftovers,
    /// The song can't be played right without something that this version doesn't have,
    /// so it must not change it.
    pub(crate) is_locked: bool,
}

#[derive(Deserialize)]
struct FormatOnly {
    format: u32,
}

pub(crate) fn read(json: &[u8]) -> Result<Read, FolderError> {
    let FormatOnly { format } = serde_json::from_slice(json)?;
    let file: v6::File = match format {
        1 => v5::File::from(serde_json::from_slice::<v5::File1>(json)?).into(),
        // Each of these only added something that may be missing.
        2..=5 => serde_json::from_slice::<v5::File>(json)?.into(),
        FORMAT => serde_json::from_slice(json)?,
        _ => return Err(FolderError::NewerFormat),
    };
    file.open(format).ok_or(FolderError::NewerFormat)
}

pub(crate) fn write(
    song: &Song,
    settings: &BTreeMap<u32, Settings>,
    leftovers: &Leftovers,
) -> Result<Vec<u8>, FolderError> {
    Ok(serde_json::to_vec(&v6::File::new(song, settings, leftovers))?)
}

/// The version of the app, which helps when somebody sends a broken song.
fn app_version() -> &'static str {
    let plist = include_str!("../../../app/bundle/Info.plist");
    let after = plist.split("<key>CFBundleShortVersionString</key>").nth(1);
    let value = after.and_then(|after| after.split("<string>").nth(1)?.split('<').next());
    value.unwrap_or_default()
}

#[cfg(test)]
mod tests;
