use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{fmt, fs, io};

use crate::file::{self, Leftovers};
use crate::recording::{self, RecordingFile};
use crate::{Settings, Song};

const SONG_FILE: &str = "project.json";
const RECORDINGS: &str = "takes";
const SAMPLES: &str = "samples";
const BACKUPS: &str = "backups";
/// How many of the last times that you opened a song can be brought back.
const MOST_BACKUPS: u32 = 5;

/// The folder of a song: its recordings and one file that says how they belong
/// together.
#[derive(Debug)]
pub struct Folder {
    pub(crate) path: PathBuf,
    /// What is in the song file but not in the song.
    pub(crate) leftovers: Leftovers,
    is_locked: bool,
}

/// What a song file holds.
#[derive(Debug, PartialEq)]
pub struct SavedSong {
    /// The song.
    pub song: Song,
    /// The settings of its tracks, by the id of the track. Tracks that nobody changed
    /// have none.
    pub settings: BTreeMap<u32, Settings>,
    /// Set if somebody should know about something.
    pub trouble: Option<Trouble>,
}

/// Something about a song that opened, but not quite like it should.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// It can only be played, because a newer version made it.
    Locked,
    /// Some things in it come from a newer version. They stay in the file.
    Incomplete,
    /// The file was damaged, so this is the state from a backup.
    Restored,
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Locked => {
                "This song uses something from a newer version of the app. You can play it, \
                 but not change it."
            }
            Self::Incomplete => {
                "Some things in this song come from a newer version of the app. You don't see \
                 or hear them here, but they stay in the song."
            }
            Self::Restored => {
                "The song file was damaged. This is how the song was when you last opened it. \
                 All recordings are still in its folder."
            }
        })
    }
}

impl Folder {
    fn at(path: PathBuf) -> Self {
        Self { path, leftovers: Leftovers::default(), is_locked: false }
    }

    /// All songs in `library`, starting with the one that was changed last. Makes the
    /// library if there is none.
    ///
    /// # Errors
    ///
    /// Fails if the library can't be read or made.
    pub fn by_newest(library: &Path) -> Result<Vec<Self>, FolderError> {
        fs::create_dir_all(library)?;
        let mut songs: Vec<(SystemTime, PathBuf)> = Vec::new();
        for entry in fs::read_dir(library)? {
            let path = entry?.path();
            // Other files and folders may lie here too.
            if let Ok(changed) = fs::metadata(path.join(SONG_FILE)).and_then(|m| m.modified()) {
                songs.push((changed, path));
            }
        }
        songs.sort();
        Ok(songs.into_iter().rev().map(|(_, path)| Self::at(path)).collect())
    }

    /// Opens the song with this name.
    ///
    /// # Errors
    ///
    /// Fails if there is none.
    pub fn open(library: &Path, name: &str) -> Result<Self, FolderError> {
        let path = library.join(file_name(name));
        fs::metadata(path.join(SONG_FILE))?;
        Ok(Self::at(path))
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
        Ok(Self::at(path))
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
                    return Ok(Self::at(path));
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

    /// Reads the song. Returns `None` if it was never saved. If the file is damaged, it
    /// takes the newest backup.
    ///
    /// # Errors
    ///
    /// Fails if there is no backup either, or if only a newer version can read it.
    pub fn load(&mut self) -> Result<Option<SavedSong>, FolderError> {
        let path = self.path.join(SONG_FILE);
        let json = match fs::read(&path) {
            Ok(json) => json,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let (read, trouble) = match file::read(&json) {
            Ok(read) => {
                self.back_up(&json, read.format)?;
                (read, None)
            }
            Err(FolderError::Damaged(damage)) => {
                let mut backups = (1..=MOST_BACKUPS).map(|number| self.backup(number));
                let backup = backups
                    .find_map(|path| file::read(&fs::read(path).ok()?).ok())
                    .ok_or(FolderError::Damaged(damage))?;
                // Maybe somebody can still save something from it.
                fs::rename(&path, free_path(&self.path, "project.damaged.json"))?;
                (backup, Some(Trouble::Restored))
            }
            Err(error) => return Err(error),
        };
        self.is_locked = read.is_locked;
        let has_more = read.leftovers.has_things();
        self.leftovers = read.leftovers;
        let trouble = match (read.is_locked, trouble) {
            (true, _) => Some(Trouble::Locked),
            (false, None) => has_more.then_some(Trouble::Incomplete),
            (false, restored) => restored,
        };
        let saved = SavedSong { song: read.song, settings: read.settings, trouble };
        if saved.trouble == Some(Trouble::Restored) {
            // The next start has to find the song again.
            self.save(&saved.song, &saved.settings)?;
        }
        Ok(Some(saved))
    }

    fn backup(&self, number: u32) -> PathBuf {
        self.path.join(BACKUPS).join(format!("{number}.json"))
    }

    /// Keeps the file as it is now. 1 is the newest backup. The last file of an older
    /// format stays for good, because a new one can't be turned back.
    fn back_up(&self, json: &[u8], format: u32) -> Result<(), FolderError> {
        fs::create_dir_all(self.path.join(BACKUPS))?;
        if format < file::FORMAT {
            write_safely(&self.path.join(BACKUPS).join(format!("format-{format}.json")), json)?;
        }
        if fs::read(self.backup(1)).is_ok_and(|newest| newest == json) {
            return Ok(());
        }
        for number in (1..MOST_BACKUPS).rev() {
            if self.backup(number).exists() {
                fs::rename(self.backup(number), self.backup(number + 1))?;
            }
        }
        write_safely(&self.backup(1), json)
    }

    /// Whether the song must not be changed, because a newer version made it.
    #[must_use]
    pub fn is_locked(&self) -> bool {
        self.is_locked
    }

    /// Writes the song. A crash or a power cut leaves either the old file or the new one.
    ///
    /// # Errors
    ///
    /// Fails if the disk is full or gone, or if the song is locked. The old file stays as
    /// it was.
    pub fn save(&self, song: &Song, settings: &BTreeMap<u32, Settings>) -> Result<(), FolderError> {
        self.can_change()?;
        let json = file::write(song, settings, &self.leftovers)?;
        write_safely(&self.path.join(SONG_FILE), &json)
    }

    /// Checks that the song isn't locked.
    ///
    /// # Errors
    ///
    /// Fails if it is.
    pub fn can_change(&self) -> Result<(), FolderError> {
        if self.is_locked { Err(FolderError::Locked) } else { Ok(()) }
    }

    /// Starts a new recording. Returns its file name too.
    ///
    /// # Errors
    ///
    /// Fails if the file can't be made.
    pub fn new_recording(&self, sample_rate: f64) -> Result<(String, RecordingFile), FolderError> {
        self.can_change()?;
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
        self.can_change()?;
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

/// Writes next to the old file first and then takes its place. The disk may keep things
/// in its memory for a while, so this waits until they are really on it.
pub(crate) fn write_safely(path: &Path, content: &[u8]) -> Result<(), FolderError> {
    let unfinished = path.with_extension("new");
    let mut file = fs::File::create(&unfinished)?;
    file.write_all(content)?;
    file.sync_all()?;
    Ok(fs::rename(unfinished, path)?)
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
pub(crate) fn file_name(name: &str) -> String {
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
    /// The song can only be played.
    Locked,
}

impl fmt::Display for FolderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Disk(error) => write!(f, "The song's folder can't be used: {error}."),
            Self::Damaged(error) => write!(f, "The song file is damaged: {error}."),
            Self::Recording(error) => write!(f, "A recording can't be used: {error}."),
            Self::NewerFormat => write!(f, "This song needs a newer version of the app."),
            Self::Locked => write!(
                f,
                "A newer version of the app made this song, so you can only play it here."
            ),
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
    use crate::{Beats, Instrument, NewTake, Socket, Tempo};

    fn newest(library: &Path) -> Folder {
        Folder::by_newest(library).unwrap().remove(0)
    }

    /// A song that was opened once, so that it has a backup.
    fn opened_song(library: &Path) -> Folder {
        let mut folder = Folder::create(library).unwrap();
        folder.save(&Song::default().with_tempo(Tempo(90.0)), &BTreeMap::new()).unwrap();
        folder.load().unwrap();
        folder
    }

    #[test]
    fn a_saved_song_comes_back_with_its_recordings() {
        // arrange
        let library = tempfile::tempdir().unwrap();
        let folder = Folder::create(library.path()).unwrap();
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
        let mut reopened = newest(library.path());

        // assert
        let saved = SavedSong { song, settings, trouble: None };
        assert_eq!(reopened.load().unwrap(), Some(saved));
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
        let mut folder = Folder::create(library.path()).unwrap();
        fs::write(folder.path.join(SONG_FILE), r#"{"format": 7, "new": true}"#).unwrap();

        // act
        let result = folder.load();

        // assert
        assert!(matches!(result, Err(FolderError::NewerFormat)));
    }

    #[test]
    fn a_damaged_song_comes_back_from_its_backup() {
        for damage in ["", r#"{"format": 6, "tempo": ["#, "not a song"] {
            // arrange
            let library = tempfile::tempdir().unwrap();
            let mut folder = opened_song(library.path());
            fs::write(folder.path.join(SONG_FILE), damage).unwrap();

            // act
            let saved = folder.load().unwrap().unwrap();
            let again = newest(library.path()).load().unwrap().unwrap();

            // assert
            assert_eq!((saved.song.tempo.0, saved.trouble), (90.0, Some(Trouble::Restored)));
            assert_eq!((again.song.tempo.0, again.trouble), (90.0, None));
            let kept = fs::read_to_string(folder.path.join("project.damaged.json")).unwrap();
            assert_eq!(kept, damage);
        }
    }

    #[test]
    fn the_last_five_times_that_you_opened_a_song_are_kept() {
        // arrange
        let library = tempfile::tempdir().unwrap();
        let mut folder = Folder::create(library.path()).unwrap();

        // act
        for tempo in 100..107 {
            let song = Song::default().with_tempo(Tempo(f64::from(tempo)));
            folder.save(&song, &BTreeMap::new()).unwrap();
            folder.load().unwrap();
            folder.load().unwrap();
        }

        // assert
        let tempo =
            |number| file::read(&fs::read(folder.backup(number)).unwrap()).unwrap().song.tempo;
        let tempos: Vec<f64> = (1..=5).map(|number| tempo(number).0).collect();
        assert_eq!(tempos, [106.0, 105.0, 104.0, 103.0, 102.0]);
        assert_eq!(fs::read_dir(folder.path.join(BACKUPS)).unwrap().count(), 5);
    }

    #[test]
    fn an_older_format_stays_in_the_backups_for_good() {
        // arrange
        let library = tempfile::tempdir().unwrap();
        let mut folder = Folder::create(library.path()).unwrap();
        let old = include_str!("file/songs/format-3.json");
        fs::write(folder.path.join(SONG_FILE), old).unwrap();

        // act
        let saved = folder.load().unwrap().unwrap();
        folder.save(&saved.song, &saved.settings).unwrap();

        // assert
        let kept = fs::read_to_string(folder.path.join(BACKUPS).join("format-3.json")).unwrap();
        assert_eq!(kept, old);
    }

    #[test]
    fn a_locked_song_is_never_written() {
        // arrange
        let library = tempfile::tempdir().unwrap();
        let mut folder = opened_song(library.path());
        let path = folder.path.join(SONG_FILE);
        let json = fs::read_to_string(&path).unwrap();
        let future = json.replace(r#""needs":[]"#, r#""needs":["time-travel"]"#);
        assert_ne!(json, future);
        fs::write(&path, &future).unwrap();

        // act
        let saved = folder.load().unwrap().unwrap();
        let result = folder.save(&saved.song, &saved.settings);

        // assert
        assert_eq!(saved.trouble, Some(Trouble::Locked));
        assert!(matches!(result, Err(FolderError::Locked)));
        assert!(matches!(folder.new_recording(48_000.0), Err(FolderError::Locked)));
        assert_eq!(fs::read_to_string(path).unwrap(), future);
    }
}
