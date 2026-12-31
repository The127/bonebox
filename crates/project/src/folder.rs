use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{fmt, fs, io};

use serde::{Deserialize, Serialize};

use crate::recording::{self, RecordingFile};
use crate::{Song, Sound};

const FORMAT: u32 = 1;
const SONG_FILE: &str = "project.json";
const RECORDINGS: &str = "takes";

/// The folder of a song: its recordings and one file that says how they belong
/// together.
#[derive(Debug)]
pub struct Folder {
    path: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct SongFile {
    format: u32,
    sound: Sound,
    song: Song,
}

#[derive(Deserialize)]
struct FormatOnly {
    format: u32,
}

impl Folder {
    /// Opens the song in `library` that was changed last, or makes a first one.
    ///
    /// # Errors
    ///
    /// Fails if the folders can't be read or made.
    pub fn open_latest(library: &Path) -> Result<Self, FolderError> {
        fs::create_dir_all(library)?;
        let mut latest: Option<(SystemTime, PathBuf)> = None;
        for entry in fs::read_dir(library)? {
            let path = entry?.path();
            // Other files and folders may lie here too.
            let Ok(changed) = fs::metadata(path.join(SONG_FILE)).and_then(|m| m.modified()) else {
                continue;
            };
            if latest.as_ref().is_none_or(|(time, _)| changed > *time) {
                latest = Some((changed, path));
            }
        }
        match latest {
            Some((_, path)) => Ok(Self { path }),
            None => Self::create(library),
        }
    }

    /// Makes a folder for a new song, called "Song 1", "Song 2" and so on.
    ///
    /// # Errors
    ///
    /// Fails if the folder can't be made.
    pub fn create(library: &Path) -> Result<Self, FolderError> {
        for number in 1_u32.. {
            let path = library.join(format!("Song {number}"));
            match fs::create_dir(&path) {
                Ok(()) => {
                    fs::create_dir(path.join(RECORDINGS))?;
                    return Ok(Self { path });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error.into()),
            }
        }
        Err(io::Error::from(io::ErrorKind::AlreadyExists).into())
    }

    /// The name of the song, which is the name of its folder.
    #[must_use]
    pub fn name(&self) -> String {
        self.path.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }

    /// Reads the song. Returns `None` if it was never saved.
    ///
    /// # Errors
    ///
    /// Fails if the file is damaged or was written by a newer version.
    pub fn load(&self) -> Result<Option<(Song, Sound)>, FolderError> {
        let json = match fs::read(self.path.join(SONG_FILE)) {
            Ok(json) => json,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let FormatOnly { format } = serde_json::from_slice(&json)?;
        if format != FORMAT {
            return Err(FolderError::NewerFormat);
        }
        let file: SongFile = serde_json::from_slice(&json)?;
        Ok(Some((file.song, file.sound)))
    }

    /// Writes the song. A crash leaves either the old file or the new one.
    ///
    /// # Errors
    ///
    /// Fails if the disk is full or gone. The old file stays as it was.
    pub fn save(&self, song: &Song, sound: Sound) -> Result<(), FolderError> {
        let file = SongFile { format: FORMAT, sound, song: song.clone() };
        let unfinished = self.path.join("project.json.new");
        fs::write(&unfinished, serde_json::to_vec_pretty(&file)?)?;
        Ok(fs::rename(unfinished, self.path.join(SONG_FILE))?)
    }

    /// Starts a new recording. Returns its file name too.
    ///
    /// # Errors
    ///
    /// Fails if the file can't be made.
    pub fn new_recording(&self, sample_rate: f64) -> Result<(String, RecordingFile), FolderError> {
        let folder = self.path.join(RECORDINGS);
        fs::create_dir_all(&folder)?;
        let mut number = 1;
        let mut name = format!("{number:04}.wav");
        while folder.join(&name).exists() {
            number += 1;
            name = format!("{number:04}.wav");
        }
        let file = RecordingFile::create(&folder.join(&name), sample_rate)?;
        Ok((name, file))
    }

    /// Reads all samples of a recording.
    ///
    /// # Errors
    ///
    /// Fails if the file is missing or damaged.
    pub fn read_recording(&self, name: &str) -> Result<Vec<f32>, FolderError> {
        recording::read(&self.path.join(RECORDINGS).join(name))
    }
}

/// Why a song couldn't be read or written.
#[derive(Debug)]
pub enum FolderError {
    /// The disk refused.
    Disk(io::Error),
    /// The song file isn't what we wrote.
    Damaged(serde_json::Error),
    /// A recording can't be read or written.
    Recording(hound::Error),
    /// The song comes from a newer version of the app.
    NewerFormat,
}

impl fmt::Display for FolderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Disk(error) => write!(f, "The song's folder can't be used: {error}."),
            Self::Damaged(error) => write!(f, "The song file is damaged: {error}."),
            Self::Recording(error) => write!(f, "A recording can't be used: {error}."),
            Self::NewerFormat => write!(f, "This song needs a newer version of the app."),
        }
    }
}

impl std::error::Error for FolderError {}

impl From<io::Error> for FolderError {
    fn from(error: io::Error) -> Self {
        Self::Disk(error)
    }
}

impl From<serde_json::Error> for FolderError {
    fn from(error: serde_json::Error) -> Self {
        Self::Damaged(error)
    }
}

impl From<hound::Error> for FolderError {
    fn from(error: hound::Error) -> Self {
        Self::Recording(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Beats, NewTake};

    const SOUND: Sound = Sound { gain: 5.0, volume: 3.0 };

    #[test]
    fn a_saved_song_comes_back_with_its_recordings() {
        // arrange
        let library = tempfile::tempdir().unwrap();
        let folder = Folder::open_latest(library.path()).unwrap();
        let (recording, mut file) = folder.new_recording(48_000.0).unwrap();
        file.write(&[0.25, -0.5]).unwrap();
        file.write(&[1.0]).unwrap();
        let take =
            NewTake { recording: recording.clone(), first_frame: 0, frames: 3, start: Beats(4.0) };
        let song = Song::default().with_takes(48_000.0, vec![take], 0);

        // act
        folder.save(&song, SOUND).unwrap();
        let reopened = Folder::open_latest(library.path()).unwrap();

        // assert
        assert_eq!(reopened.load().unwrap(), Some((song, SOUND)));
        assert_eq!(reopened.read_recording(&recording).unwrap(), [0.25, -0.5, 1.0]);
    }

    #[test]
    fn a_crash_while_recording_keeps_what_was_written() {
        // arrange
        let library = tempfile::tempdir().unwrap();
        let folder = Folder::create(library.path()).unwrap();
        let (recording, mut file) = folder.new_recording(48_000.0).unwrap();

        // act
        file.write(&[0.25; 100]).unwrap();
        std::mem::forget(file);

        // assert
        assert_eq!(folder.read_recording(&recording).unwrap().len(), 100);
    }

    #[test]
    fn a_new_song_or_recording_never_replaces_an_old_one() {
        // arrange
        let library = tempfile::tempdir().unwrap();

        // act
        let first = Folder::create(library.path()).unwrap();
        let second = Folder::create(library.path()).unwrap();
        let (one, _) = first.new_recording(48_000.0).unwrap();
        let (two, _) = first.new_recording(48_000.0).unwrap();

        // assert
        assert_eq!((first.name(), second.name()), ("Song 1".to_owned(), "Song 2".to_owned()));
        assert_ne!(one, two);
    }

    #[test]
    fn refuses_a_song_of_a_newer_version() {
        // arrange
        let library = tempfile::tempdir().unwrap();
        let folder = Folder::create(library.path()).unwrap();
        fs::write(folder.path.join(SONG_FILE), r#"{"format": 2, "new": true}"#).unwrap();

        // act
        let result = folder.load();

        // assert
        assert!(matches!(result, Err(FolderError::NewerFormat)));
    }
}
