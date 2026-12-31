use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bonebox_engine::Part;
use bonebox_project::{
    Beats, Clip, Drum, Folder, FolderError, History, Instrument, NewTake, RecordingFile, Settings,
    Socket, Song, Take,
};

use crate::drummer::Drummer;
use crate::passes::{Pass, best};
use crate::writer::Written;
use crate::{ClipView, MarkerView, SongView, TakeView, TrackView};

const PEAKS_PER_SECOND: f64 = 40.0;

/// The open song, with its folder, its undo tree and its recordings in memory.
pub(crate) struct Session {
    library: PathBuf,
    folder: Folder,
    history: History,
    recordings: HashMap<String, Arc<[f32]>>,
    drummer: Drummer,
    /// By the id of the track. Removed tracks keep theirs for undo.
    settings: BTreeMap<u32, Settings>,
    saved_settings: BTreeMap<u32, Settings>,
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
        *self = Self { revision: self.revision + 1, ..next };
        self.save()
    }

    fn with_folder(library: PathBuf, folder: Folder) -> Result<Self, FolderError> {
        let saved = folder.load()?;
        if saved.is_none() {
            // The next start has to find this folder, or it makes another one.
            folder.save(&Song::default(), &BTreeMap::new())?;
        }
        let (song, settings) = saved.unwrap_or_default();
        let mut recordings = HashMap::new();
        for take in clips(&song).flat_map(|clip| &clip.takes) {
            // A missing file must not stop you from opening the rest.
            if !recordings.contains_key(&take.recording)
                && let Ok(samples) = folder.read_recording(&take.recording)
            {
                recordings.insert(take.recording.clone(), samples.into());
            }
        }
        let history = History::new(song);
        let saved_settings = settings.clone();
        Ok(Self {
            library,
            folder,
            history,
            recordings,
            drummer: Drummer::default(),
            settings,
            saved_settings,
            revision: 1,
        })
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
        self.folder.save(self.history.song(), &self.settings)?;
        self.saved_settings.clone_from(&self.settings);
        Ok(())
    }

    pub(crate) fn settings_are_saved(&self) -> bool {
        self.settings == self.saved_settings
    }

    pub(crate) fn settings(&self, track: u32) -> Settings {
        self.settings.get(&track).copied().unwrap_or_else(|| self.first_settings(track))
    }

    pub(crate) fn set(&mut self, track: u32, settings: Settings) {
        self.settings.insert(track, settings);
    }

    /// Guitar, bass and violin share a cable, so they start at the input of the
    /// first track. A microphone has a socket of its own.
    fn first_settings(&self, track: u32) -> Settings {
        let song = self.song();
        let first = song.tracks[0].id;
        let shared = self.settings.get(&first).map_or(Socket::One, |settings| settings.input);
        let instrument = song.track(track).map_or(Instrument::Guitar, |track| track.instrument);
        let input = if instrument == Instrument::Voice { shared.other() } else { shared };
        Settings::for_instrument(instrument, input)
    }

    pub(crate) fn new_recording(
        &self,
        sample_rate: f64,
    ) -> Result<(String, RecordingFile), FolderError> {
        self.folder.new_recording(sample_rate)
    }

    /// Puts the passes of a finished recording into the song. Returns the id of
    /// their clip.
    pub(crate) fn add_recording(
        &mut self,
        track: u32,
        name: &str,
        written: Written,
        passes: &[Pass],
        sample_rate: f64,
    ) -> Result<Option<u32>, FolderError> {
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
        let added = song.with_takes(track, sample_rate, takes, best(passes));
        self.recordings.insert(name.to_owned(), written.samples.into());
        let Some((song, clip)) = added else { return Ok(None) };
        self.change(song)?;
        Ok(Some(clip))
    }

    /// The takes that play on each track, for the audio engine. `without` is the
    /// track that is being recorded.
    pub(crate) fn parts(&mut self, sample_rate: f64, without: Option<u32>) -> Vec<Vec<Part>> {
        let song = Arc::clone(self.song());
        let part = |take: &Take| {
            Some(Part {
                start: song.tempo.to_frames(take.start, sample_rate),
                source: Arc::clone(self.recordings.get(&take.recording)?),
                frames: range(take),
            })
        };
        let tracks = song.tracks.iter().map(|track| {
            if let Some(drums) = &track.drums {
                let folder = &self.folder;
                let source = self.drummer.play(track.id, drums, song.tempo, sample_rate, folder);
                let frames = 0..source.len();
                return vec![Part { start: 0, source, frames }];
            }
            let clips = track.clips.iter().filter(|_| without != Some(track.id));
            clips.filter_map(Clip::playing_take).filter_map(part).collect()
        });
        tracks.collect()
    }

    /// The sound of a single hit and how loud to play it.
    pub(crate) fn drum(
        &mut self,
        track: u32,
        drum: Drum,
        strength: f64,
        sample_rate: f64,
    ) -> Option<(Arc<[f32]>, f32)> {
        let song = Arc::clone(self.song());
        let drums = song.track(track)?.drums.as_ref()?;
        self.drummer.kit(drums, sample_rate, &self.folder).hit(drum, strength, 0)
    }

    pub(crate) fn add_sample(&self, original: &Path) -> Result<String, FolderError> {
        self.folder.add_sample(original)
    }

    /// Where the last recording or groove ends.
    pub(crate) fn end(&self) -> Beats {
        let song = self.song();
        let takes = clips(song).flat_map(|clip| &clip.takes).map(|take| {
            let rate = song.sample_rate.unwrap_or(48_000.0);
            take.start + song.tempo.to_beats(take.frames.cast_signed(), rate)
        });
        let grooves = song.tracks.iter().filter_map(|track| track.drums.as_ref());
        let grooves = grooves.flat_map(|drums| &drums.grooves).map(bonebox_project::Groove::end);
        takes.chain(grooves).fold(Beats(0.0), |last, end| if end > last { end } else { last })
    }

    pub(crate) fn view(&self) -> SongView {
        let song = self.song();
        let tracks = song.tracks.iter().map(|track| TrackView {
            id: track.id,
            clips: track.clips.iter().map(|clip| self.view_clip(clip)).collect(),
            drums: track.drums.clone(),
        });
        let markers = song.markers.iter();
        SongView {
            tracks: tracks.collect(),
            markers: markers.map(|m| MarkerView { number: m.number, beat: m.start.0 }).collect(),
        }
    }

    fn view_clip(&self, clip: &Clip) -> ClipView {
        ClipView {
            id: clip.id,
            playing: clip.playing,
            takes: clip.takes.iter().map(|take| self.view_take(take)).collect(),
        }
    }

    fn view_take(&self, take: &Take) -> TakeView {
        let song = self.song();
        let sample_rate = song.sample_rate.unwrap_or(48_000.0);
        let recording = self.recordings.get(&take.recording);
        let samples = recording.and_then(|samples| samples.get(range(take)));
        TakeView {
            id: take.id,
            start_beat: take.start.0,
            beats: song.tempo.to_beats(take.frames.cast_signed(), sample_rate).0,
            peaks: samples.map_or_default(|samples| peaks(samples, sample_rate)),
            missing: samples.is_none(),
        }
    }
}

fn clips(song: &Song) -> impl Iterator<Item = &Clip> {
    song.tracks.iter().flat_map(|track| &track.clips)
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
