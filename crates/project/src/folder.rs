use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{fmt, fs, io};

use serde::{Deserialize, Serialize};

use crate::recording::{self, RecordingFile};
use crate::{Clip, Marker, Settings, Socket, Song, Tempo};

const FORMAT: u32 = 5;
const SONG_FILE: &str = "project.json";
const RECORDINGS: &str = "takes";
const SAMPLES: &str = "samples";

/// The folder of a song: its recordings and one file that says how they belong
/// together.
#[derive(Debug)]
pub struct Folder {
    path: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct SongFile {
    format: u32,
    settings: BTreeMap<u32, Settings>,
    song: Song,
}

/// The first format, from when a song had a single guitar.
#[derive(Deserialize)]
struct SongFile1 {
    sound: Sound1,
    song: Song1,
}

#[derive(Deserialize)]
struct Sound1 {
    gain: f32,
    volume: f32,
}

#[derive(Deserialize)]
struct Song1 {
    tempo: Tempo,
    sample_rate: Option<f64>,
    clips: Vec<Clip>,
    #[serde(default)]
    markers: Vec<Marker>,
    last_id: u32,
}

/// A song with the settings of its tracks, by the id of the track.
pub type SavedSong = (Song, BTreeMap<u32, Settings>);

impl From<SongFile1> for SavedSong {
    fn from(SongFile1 { sound, song }: SongFile1) -> Self {
        let Song1 { tempo, sample_rate, clips, markers, last_id } = song;
        let song = Song::with_guitar_clips(tempo, sample_rate, clips, markers, last_id);
        let guitar = &song.tracks[0];
        let settings = Settings {
            gain: sound.gain,
            volume: sound.volume,
            ..Settings::for_instrument(guitar.instrument, Socket::One)
        };
        let settings = BTreeMap::from([(guitar.id, settings)]);
        (song, settings)
    }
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

    /// Opens the song with this name.
    ///
    /// # Errors
    ///
    /// Fails if there is none.
    pub fn open(library: &Path, name: &str) -> Result<Self, FolderError> {
        let path = library.join(file_name(name));
        fs::metadata(path.join(SONG_FILE))?;
        Ok(Self { path })
    }

    /// The names of all songs, sorted.
    ///
    /// # Errors
    ///
    /// Fails if the library can't be read.
    pub fn names(library: &Path) -> Result<Vec<String>, FolderError> {
        let mut names = Vec::new();
        for entry in fs::read_dir(library)? {
            let entry = entry?;
            if entry.path().join(SONG_FILE).exists() {
                names.push(entry.file_name().to_string_lossy().into_owned());
            }
        }
        names.sort_by_key(|name| name.to_lowercase());
        Ok(names)
    }

    /// Makes a folder for a new song with a name. It gets a number if there is one
    /// with this name already.
    ///
    /// # Errors
    ///
    /// Fails if the folder can't be made.
    pub fn create_named(library: &Path, name: &str) -> Result<Self, FolderError> {
        let path = free_path(library, name);
        fs::create_dir(&path)?;
        fs::create_dir(path.join(RECORDINGS))?;
        Ok(Self { path })
    }

    /// Gives the song another name, which gets a number if it's taken.
    ///
    /// # Errors
    ///
    /// Fails if the folder can't be renamed.
    pub fn rename(&mut self, name: &str) -> Result<(), FolderError> {
        if file_name(name) == self.name() {
            return Ok(());
        }
        let path = free_path(self.path.parent().unwrap_or(Path::new("")), name);
        fs::rename(&self.path, &path)?;
        self.path = path;
        Ok(())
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
    pub fn load(&self) -> Result<Option<SavedSong>, FolderError> {
        let json = match fs::read(self.path.join(SONG_FILE)) {
            Ok(json) => json,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let FormatOnly { format } = serde_json::from_slice(&json)?;
        match format {
            1 => Ok(Some(serde_json::from_slice::<SongFile1>(&json)?.into())),
            // The second format had no drums, the third one no keys, and the fourth one
            // no names for markers.
            2..=FORMAT => {
                let file: SongFile = serde_json::from_slice(&json)?;
                Ok(Some((file.song, file.settings)))
            }
            _ => Err(FolderError::NewerFormat),
        }
    }

    /// Writes the song. A crash leaves either the old file or the new one.
    ///
    /// # Errors
    ///
    /// Fails if the disk is full or gone. The old file stays as it was.
    pub fn save(&self, song: &Song, settings: &BTreeMap<u32, Settings>) -> Result<(), FolderError> {
        let file = SongFile { format: FORMAT, settings: settings.clone(), song: song.clone() };
        let unfinished = self.path.join("project.json.new");
        fs::write(&unfinished, serde_json::to_vec(&file)?)?;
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

    /// Copies a WAV file into the song, so that the song doesn't need the original
    /// any more. Returns its new file name.
    ///
    /// # Errors
    ///
    /// Fails if it isn't a WAV file or can't be copied.
    pub fn add_sample(&self, original: &Path) -> Result<String, FolderError> {
        recording::read_any(original)?;
        let folder = self.path.join(SAMPLES);
        fs::create_dir_all(&folder)?;
        let stem = original.file_stem().unwrap_or_default().to_string_lossy();
        let mut name = format!("{stem}.wav");
        let mut number = 2;
        while folder.join(&name).exists() {
            name = format!("{stem} {number}.wav");
            number += 1;
        }
        fs::copy(original, folder.join(&name))?;
        Ok(name)
    }

    /// Reads one of your own samples as one channel. Returns its sample rate too.
    ///
    /// # Errors
    ///
    /// Fails if the file is missing or damaged.
    pub fn read_sample(&self, name: &str) -> Result<(Vec<f32>, f64), FolderError> {
        recording::read_any(&self.path.join(SAMPLES).join(name))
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

fn free_path(library: &Path, name: &str) -> PathBuf {
    let name = file_name(name);
    let mut path = library.join(&name);
    let mut number = 2;
    while path.exists() {
        path = library.join(format!("{name} {number}"));
        number += 1;
    }
    path
}

/// A name must not lead out of the library or hide the folder.
fn file_name(name: &str) -> String {
    let name: String =
        name.chars().map(|c| if matches!(c, '/' | ':' | '\0') { '-' } else { c }).collect();
    let name = name.trim().trim_start_matches('.');
    if name.is_empty() { "Song".to_owned() } else { name.to_owned() }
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
    use crate::{Beats, Instrument, NewTake};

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
        let song = Song::default();
        let track = song.tracks[0].id;
        let (song, _) = song.with_takes(track, 48_000.0, vec![take], 0).unwrap();
        let settings = Settings::for_instrument(Instrument::Guitar, Socket::Two);
        let settings = BTreeMap::from([(track, settings)]);

        // act
        folder.save(&song, &settings).unwrap();
        let reopened = Folder::open_latest(library.path()).unwrap();

        // assert
        assert_eq!(reopened.load().unwrap(), Some((song, settings)));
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
    fn a_song_from_before_there_were_tracks_opens_as_a_guitar_track() {
        // arrange
        let library = tempfile::tempdir().unwrap();
        let folder = Folder::create(library.path()).unwrap();
        let json = r#"{"format": 1, "sound": {"gain": 7.5, "volume": 2.0}, "song": {
            "tempo": 90.0, "sample_rate": 44100.0, "last_id": 3, "clips": [{"id": 2,
            "playing": 3, "takes": [
                {"id": 1, "recording": "0001.wav", "first_frame": 5, "frames": 9, "start": 4.0},
                {"id": 3, "recording": "0002.wav", "first_frame": 0, "frames": 9, "start": 4.0}
            ]}]}}"#;
        fs::write(folder.path.join(SONG_FILE), json).unwrap();

        // act
        let (song, settings) = folder.load().unwrap().unwrap();

        // assert
        let [track] = &song.tracks[..] else { panic!("one track expected") };
        assert_eq!((track.name.as_str(), track.clips[0].takes.len()), ("Guitar", 2));
        assert_eq!(track.clips[0].playing_take().unwrap().recording, "0002.wav");
        assert_eq!((settings[&track.id].gain, settings[&track.id].volume), (7.5, 2.0));
        assert_eq!(track.id, 4, "ids that are in use must not come again");
    }

    #[test]
    fn a_sample_is_copied_and_mixed_to_one_channel() {
        // arrange
        let library = tempfile::tempdir().unwrap();
        let folder = Folder::create(library.path()).unwrap();
        let original = library.path().join("clap.wav");
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 22_050,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(&original, spec).unwrap();
        for sample in [16_384_i16, 0, -16_384, -16_384] {
            writer.write_sample(sample).unwrap();
        }
        writer.finalize().unwrap();

        // act
        let first = folder.add_sample(&original).unwrap();
        let second = folder.add_sample(&original).unwrap();
        fs::remove_file(&original).unwrap();

        // assert
        assert_eq!((first.as_str(), second.as_str()), ("clap.wav", "clap 2.wav"));
        assert_eq!(folder.read_sample(&first).unwrap(), (vec![0.25, -0.5], 22_050.0));
    }

    #[test]
    fn songs_can_be_named_and_found_again() {
        // arrange
        let library = tempfile::tempdir().unwrap();
        let mut folder = Folder::create(library.path()).unwrap();
        folder.save(&Song::default(), &BTreeMap::new()).unwrap();
        let other = Folder::create_named(library.path(), "Let Go").unwrap();
        other.save(&Song::default(), &BTreeMap::new()).unwrap();

        // act
        folder.rename("Let Go").unwrap();

        // assert
        assert_eq!(Folder::names(library.path()).unwrap(), ["Let Go", "Let Go 2"]);
        assert!(Folder::open(library.path(), "Let Go 2").unwrap().load().unwrap().is_some());
        assert!(Folder::open(library.path(), "X").is_err());
    }

    #[test]
    fn a_name_never_leads_out_of_the_library() {
        // act
        let names = ["../../secret", "AC/DC", " . ", "Stein"].map(file_name);

        // assert
        assert_eq!(names, ["-..-secret", "AC-DC", "Song", "Stein"]);
    }

    #[test]
    fn refuses_a_song_of_a_newer_version() {
        // arrange
        let library = tempfile::tempdir().unwrap();
        let folder = Folder::create(library.path()).unwrap();
        fs::write(folder.path.join(SONG_FILE), r#"{"format": 6, "new": true}"#).unwrap();

        // act
        let result = folder.load();

        // assert
        assert!(matches!(result, Err(FolderError::NewerFormat)));
    }
}
