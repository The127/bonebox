use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use bonebox_engine::Part;
use bonebox_project::{Folder, FolderError, History, NewTake, RecordingFile, Song, Sound, Take};

use crate::passes::{Pass, best};
use crate::writer::Written;
use crate::{ClipView, MarkerView, SongView, TakeView};

const PEAKS_PER_SECOND: f64 = 40.0;
const STANDARD_SOUND: Sound = Sound { gain: 5.0, volume: 3.0 };

/// The open song, with its folder, its undo tree and its recordings in memory.
pub(crate) struct Session {
    library: PathBuf,
    folder: Folder,
    history: History,
    recordings: HashMap<String, Arc<[f32]>>,
    pub(crate) sound: Sound,
    saved_sound: Sound,
    revision: u64,
}

impl Session {
    pub(crate) fn open(library: PathBuf) -> Result<Self, FolderError> {
        let folder = Folder::open_latest(&library)?;
        Self::with_folder(library, folder)
    }

    /// Saves this song and starts an empty one.
    pub(crate) fn start_new_song(&mut self) -> Result<(), FolderError> {
        self.save()?;
        let folder = Folder::create(&self.library)?;
        let next = Self::with_folder(self.library.clone(), folder)?;
        let (sound, revision) = (self.sound, self.revision + 1);
        *self = Self { sound, revision, ..next };
        self.save()
    }

    fn with_folder(library: PathBuf, folder: Folder) -> Result<Self, FolderError> {
        let (song, sound) = folder.load()?.unwrap_or((Song::default(), STANDARD_SOUND));
        let mut recordings = HashMap::new();
        for take in song.clips.iter().flat_map(|clip| &clip.takes) {
            // A missing file must not stop you from opening the rest.
            if !recordings.contains_key(&take.recording)
                && let Ok(samples) = folder.read_recording(&take.recording)
            {
                recordings.insert(take.recording.clone(), samples.into());
            }
        }
        let history = History::new(song);
        Ok(Self { library, folder, history, recordings, sound, saved_sound: sound, revision: 1 })
    }

    pub(crate) fn name(&self) -> String {
        self.folder.name()
    }

    pub(crate) fn song(&self) -> &Arc<Song> {
        self.history.song()
    }

    pub(crate) fn history(&self) -> &History {
        &self.history
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn change(&mut self, song: Song) -> Result<(), FolderError> {
        self.history.change(song);
        self.revision += 1;
        self.save()
    }

    /// Returns `false` if there was nothing to undo or redo.
    pub(crate) fn step(&mut self, step: fn(&mut History) -> bool) -> Result<bool, FolderError> {
        let moved = step(&mut self.history);
        if moved {
            self.revision += 1;
            self.save()?;
        }
        Ok(moved)
    }

    pub(crate) fn save(&mut self) -> Result<(), FolderError> {
        self.folder.save(self.history.song(), self.sound)?;
        self.saved_sound = self.sound;
        Ok(())
    }

    pub(crate) fn sound_is_saved(&self) -> bool {
        self.sound == self.saved_sound
    }

    pub(crate) fn new_recording(
        &self,
        sample_rate: f64,
    ) -> Result<(String, RecordingFile), FolderError> {
        self.folder.new_recording(sample_rate)
    }

    /// Puts the passes of a finished recording into the song.
    pub(crate) fn add_recording(
        &mut self,
        name: &str,
        written: Written,
        passes: &[Pass],
        sample_rate: f64,
    ) -> Result<(), FolderError> {
        let song = self.history.song();
        let takes = passes
            .iter()
            .map(|pass| NewTake {
                recording: name.to_owned(),
                first_frame: pass.tape.start - written.first,
                frames: pass.tape.end - pass.tape.start,
                start: song.tempo.to_beats(pass.start, sample_rate),
            })
            .collect();
        let song = song.with_takes(sample_rate, takes, best(passes));
        self.recordings.insert(name.to_owned(), written.samples.into());
        self.change(song)
    }

    /// The takes that play, for the audio engine.
    pub(crate) fn parts(&self, sample_rate: f64) -> Vec<Part> {
        let song = self.song();
        let takes = song.clips.iter().filter_map(|clip| clip.playing_take());
        takes
            .filter_map(|take| {
                Some(Part {
                    start: song.tempo.to_frames(take.start, sample_rate),
                    source: Arc::clone(self.recordings.get(&take.recording)?),
                    frames: range(take),
                })
            })
            .collect()
    }

    pub(crate) fn view(&self) -> SongView {
        let song = self.song();
        let sample_rate = song.sample_rate.unwrap_or(48_000.0);
        let view_take = |take: &Take| {
            let recording = self.recordings.get(&take.recording);
            let samples = recording.and_then(|samples| samples.get(range(take)));
            TakeView {
                id: take.id,
                start_beat: take.start.0,
                beats: song.tempo.to_beats(take.frames.cast_signed(), sample_rate).0,
                peaks: samples.map_or_default(|samples| peaks(samples, sample_rate)),
                missing: samples.is_none(),
            }
        };
        let clips = song.clips.iter().map(|clip| ClipView {
            id: clip.id,
            playing: clip.playing,
            takes: clip.takes.iter().map(view_take).collect(),
        });
        let markers = song.markers.iter();
        SongView {
            clips: clips.collect(),
            markers: markers.map(|m| MarkerView { number: m.number, beat: m.start.0 }).collect(),
        }
    }
}

fn range(take: &Take) -> std::ops::Range<usize> {
    let index = |frame| usize::try_from(frame).unwrap_or(usize::MAX);
    index(take.first_frame)..index(take.first_frame.saturating_add(take.frames))
}

fn peaks(samples: &[f32], sample_rate: f64) -> Vec<f32> {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a small number")]
    let step = ((sample_rate / PEAKS_PER_SECOND) as usize).max(1);
    let loudest = |chunk: &[f32]| chunk.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
    samples.chunks(step).map(loudest).collect()
}
