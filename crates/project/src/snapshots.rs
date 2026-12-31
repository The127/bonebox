//! States of a song that somebody wants to come back to.
//!
//! A snapshot is a copy of the song file. Recordings never change, so it only has to say
//! which ones it uses.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::SystemTime;
use std::{fs, io};

use crate::folder::{file_name, write_safely};
use crate::{Folder, FolderError, SavedSong, Settings, Song, file};

const SNAPSHOTS: &str = "snapshots";
/// Where deleted ones go, in case it was a mistake.
const DELETED: &str = "deleted";
/// The state right before the last time that a snapshot was restored.
const BEFORE_RESTORE: &str = "Before last restore";

/// A state of the song that somebody saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// Its name, which is unique in the song.
    pub name: String,
    /// When it was taken.
    pub taken: SystemTime,
}

impl Folder {
    /// All snapshots, starting with the newest.
    ///
    /// # Errors
    ///
    /// Fails if the folder can't be read.
    pub fn snapshots(&self) -> Result<Vec<Snapshot>, FolderError> {
        let entries = match fs::read_dir(self.path.join(SNAPSHOTS)) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        };
        let mut snapshots = Vec::new();
        for entry in entries {
            let path = entry?.path();
            if path.extension().is_some_and(|extension| extension == "json") {
                let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                snapshots.push(Snapshot { name, taken: fs::metadata(&path)?.modified()? });
            }
        }
        snapshots.sort_by(|a, b| b.taken.cmp(&a.taken).then_with(|| b.name.cmp(&a.name)));
        Ok(snapshots)
    }

    /// Saves this state as "Snapshot 1", "Snapshot 2" and so on. Returns the name.
    ///
    /// # Errors
    ///
    /// Fails if the disk is full or gone, or if the song is locked.
    pub fn take_snapshot(
        &self,
        song: &Song,
        settings: &BTreeMap<u32, Settings>,
    ) -> Result<String, FolderError> {
        let mut number = 1;
        while self.snapshot(&format!("Snapshot {number}")).exists() {
            number += 1;
        }
        let name = format!("Snapshot {number}");
        self.write_snapshot(&name, song, settings)?;
        Ok(name)
    }

    /// Gives a snapshot another name. It gets a number if there is one with that name.
    ///
    /// # Errors
    ///
    /// Fails if there is no such snapshot.
    pub fn rename_snapshot(&self, name: &str, new: &str) -> Result<(), FolderError> {
        if file_name(new) == file_name(name) {
            return Ok(());
        }
        Ok(fs::rename(self.snapshot(name), self.free_snapshot("", new))?)
    }

    /// Takes a snapshot out of the list. The file stays in a folder for deleted ones.
    ///
    /// # Errors
    ///
    /// Fails if there is no such snapshot.
    pub fn delete_snapshot(&self, name: &str) -> Result<(), FolderError> {
        fs::create_dir_all(self.path.join(SNAPSHOTS).join(DELETED))?;
        Ok(fs::rename(self.snapshot(name), self.free_snapshot(DELETED, name))?)
    }

    /// Reads a snapshot. Before that, it saves the current state as one too, because the
    /// settings of the tracks can't be undone.
    ///
    /// # Errors
    ///
    /// Fails if there is no such snapshot, or if it's damaged or the song is locked.
    pub fn restore_snapshot(
        &mut self,
        name: &str,
        song: &Song,
        settings: &BTreeMap<u32, Settings>,
    ) -> Result<SavedSong, FolderError> {
        self.can_change()?;
        let read = file::read(&fs::read(self.snapshot(name))?)?;
        if read.is_locked {
            return Err(FolderError::NewerFormat);
        }
        self.write_snapshot(BEFORE_RESTORE, song, settings)?;
        self.leftovers.absorb(read.leftovers);
        let song = read.song.with_ids_after(song);
        Ok(SavedSong { song, settings: read.settings, trouble: None })
    }

    fn write_snapshot(
        &self,
        name: &str,
        song: &Song,
        settings: &BTreeMap<u32, Settings>,
    ) -> Result<(), FolderError> {
        self.can_change()?;
        fs::create_dir_all(self.path.join(SNAPSHOTS))?;
        write_safely(&self.snapshot(name), &file::write(song, settings, &self.leftovers)?)
    }

    fn snapshot(&self, name: &str) -> PathBuf {
        self.path.join(SNAPSHOTS).join(format!("{}.json", file_name(name)))
    }

    fn free_snapshot(&self, folder: &str, name: &str) -> PathBuf {
        let folder = self.path.join(SNAPSHOTS).join(folder);
        let name = file_name(name);
        let mut path = folder.join(format!("{name}.json"));
        let mut number = 2;
        while path.exists() {
            path = folder.join(format!("{name} {number}.json"));
            number += 1;
        }
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Tempo;

    fn at_tempo(tempo: f64) -> Song {
        Song::default().with_tempo(Tempo(tempo))
    }

    fn names(folder: &Folder) -> Vec<String> {
        folder.snapshots().unwrap().into_iter().map(|snapshot| snapshot.name).collect()
    }

    #[test]
    fn a_snapshot_brings_a_state_back() {
        // arrange
        let library = tempfile::tempdir().unwrap();
        let mut folder = Folder::create(library.path()).unwrap();
        let none = BTreeMap::new();
        let name = folder.take_snapshot(&at_tempo(90.0), &none).unwrap();

        // act
        let restored = folder.restore_snapshot(&name, &at_tempo(120.0), &none).unwrap();
        let before = folder.restore_snapshot(BEFORE_RESTORE, &at_tempo(90.0), &none).unwrap();

        // assert
        assert_eq!((restored.song.tempo.0, before.song.tempo.0), (90.0, 120.0));
    }

    #[test]
    fn a_restored_song_never_uses_an_id_again() {
        // arrange
        let library = tempfile::tempdir().unwrap();
        let mut folder = Folder::create(library.path()).unwrap();
        let none = BTreeMap::new();
        let old = Song::default();
        let name = folder.take_snapshot(&old, &none).unwrap();
        let (now, newest) = old.with_track(crate::Instrument::Bass);

        // act
        let restored = folder.restore_snapshot(&name, &now, &none).unwrap().song;

        // assert
        assert!(restored.with_track(crate::Instrument::Bass).1 > newest);
    }

    #[test]
    fn snapshots_can_be_named_and_deleted_without_losing_one() {
        // arrange
        let library = tempfile::tempdir().unwrap();
        let folder = Folder::create(library.path()).unwrap();
        for _ in 0..3 {
            folder.take_snapshot(&Song::default(), &BTreeMap::new()).unwrap();
        }

        // act
        folder.rename_snapshot("Snapshot 1", "Before the solo").unwrap();
        folder.rename_snapshot("Snapshot 2", "Before the solo").unwrap();
        folder.rename_snapshot("Snapshot 3", "../../secret").unwrap();
        folder.delete_snapshot("Before the solo").unwrap();

        // assert
        let mut left = names(&folder);
        left.sort();
        assert_eq!(left, ["-..-secret", "Before the solo 2"]);
        assert!(folder.path.join("snapshots/deleted/Before the solo.json").exists());
    }
}
