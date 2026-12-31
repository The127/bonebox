use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use bonebox_engine::Part;
use bonebox_project::{
    AmpModel, Beats, Clip, Drum, Folder, FolderError, History, Instrument, NewTake, Note,
    RecordingFile, Settings, Socket, Song, Take,
};

use crate::drummer::Drummer;
use crate::guide::{Guide, Guides};
use crate::passes::{Pass, best};
use crate::tuner::NAMES;
use crate::writer::Written;
use crate::{
    ClipView, MarkerView, NoteView, NotesView, SnapshotView, SongView, TakeView, TrackNotesView,
    TrackView,
};

const PEAKS_PER_SECOND: f64 = 40.0;

/// The open song, with its folder, its undo tree and its recordings in memory.
pub(crate) struct Session {
    library: PathBuf,
    folder: Folder,
    history: History,
    recordings: HashMap<String, Arc<[f32]>>,
    drummer: Drummer,
    guides: Guides,
    /// Notes that are being recorded in a loop, so that you hear the last rounds.
    typed: Option<(u32, Vec<Note>)>,
    /// The names of all songs in the library.
    names: Vec<String>,
    notes_revision: u64,
    /// By the id of the track. Removed tracks keep theirs for undo.
    settings: BTreeMap<u32, Settings>,
    saved_settings: BTreeMap<u32, Settings>,
    /// Whether a knob of an effect was turned since the song was saved.
    has_turned_knobs: bool,
    revision: u64,
    /// What somebody should know about the song.
    note: Option<String>,
    snapshots: Vec<SnapshotView>,
}

impl Session {
    pub(crate) fn open(library: PathBuf) -> Result<Self, FolderError> {
        let mut skipped = Vec::new();
        for folder in Folder::by_newest(&library)? {
            let name = folder.name();
            match Self::with_folder(library.clone(), folder) {
                Ok(mut session) => {
                    skipped.extend(session.note.take());
                    session.note = (!skipped.is_empty()).then(|| skipped.join(" "));
                    return Ok(session);
                }
                // One broken song must not lock you out of the others.
                Err(error) => skipped.push(format!("\"{name}\" couldn't be opened. {error}")),
            }
        }
        let folder = Folder::create(&library)?;
        let session = Self::with_folder(library, folder)?;
        Ok(Self { note: (!skipped.is_empty()).then(|| skipped.join(" ")), ..session })
    }

    /// Saves this song and starts an empty one.
    pub(crate) fn start_new_song(&mut self) -> Result<(), FolderError> {
        self.go_to(Folder::create)
    }

    /// Saves this song and opens another one.
    pub(crate) fn open_song(&mut self, name: &str) -> Result<(), FolderError> {
        self.go_to(|library| Folder::open(library, name))
    }

    /// Saves this song and starts one that is already written.
    pub(crate) fn start_song(
        &mut self,
        name: &str,
        song: &Song,
        settings: &BTreeMap<u32, Settings>,
    ) -> Result<(), FolderError> {
        self.go_to(|library| {
            let folder = Folder::create_named(library, name)?;
            folder.save(song, settings)?;
            Ok(folder)
        })
    }

    pub(crate) fn rename(&mut self, name: &str) -> Result<(), FolderError> {
        self.folder.rename(name)?;
        self.names = Folder::names(&self.library)?;
        Ok(())
    }

    fn go_to(
        &mut self,
        find: impl FnOnce(&Path) -> Result<Folder, FolderError>,
    ) -> Result<(), FolderError> {
        self.save()?;
        let folder = find(&self.library)?;
        let next = Self::with_folder(self.library.clone(), folder)?;
        *self =
            Self { revision: self.revision + 1, notes_revision: self.notes_revision + 1, ..next };
        // The song that was changed last opens at the next start.
        self.save()
    }

    fn with_folder(library: PathBuf, mut folder: Folder) -> Result<Self, FolderError> {
        let saved = folder.load()?;
        if saved.is_none() {
            // The next start has to find this folder, or it makes another one.
            folder.save(&Song::default(), &BTreeMap::new())?;
        }
        let (song, settings, note) = saved.map_or_else(Default::default, |saved| {
            (saved.song, saved.settings, saved.trouble.map(|trouble| trouble.to_string()))
        });
        let mut recordings = HashMap::new();
        read_recordings(&folder, &song, &mut recordings);
        let snapshots = view_snapshots(&folder)?;
        let history = History::new(song);
        let names = Folder::names(&library)?;
        let saved_settings = settings.clone();
        Ok(Self {
            library,
            folder,
            history,
            recordings,
            drummer: Drummer::default(),
            guides: Guides::default(),
            typed: None,
            names,
            notes_revision: 1,
            settings,
            saved_settings,
            has_turned_knobs: false,
            revision: 1,
            note,
            snapshots,
        })
    }

    pub(crate) fn snapshots(&self) -> &[SnapshotView] {
        &self.snapshots
    }

    pub(crate) fn take_snapshot(&mut self) -> Result<(), FolderError> {
        self.folder.take_snapshot(self.history.song(), &self.settings)?;
        self.snapshots = view_snapshots(&self.folder)?;
        Ok(())
    }

    pub(crate) fn rename_snapshot(&mut self, name: &str, new: &str) -> Result<(), FolderError> {
        self.folder.rename_snapshot(name, new)?;
        self.snapshots = view_snapshots(&self.folder)?;
        Ok(())
    }

    pub(crate) fn delete_snapshot(&mut self, name: &str) -> Result<(), FolderError> {
        self.folder.delete_snapshot(name)?;
        self.snapshots = view_snapshots(&self.folder)?;
        Ok(())
    }

    /// Takes over the settings and returns the song, which the studio puts in place.
    pub(crate) fn restore_snapshot(&mut self, name: &str) -> Result<Song, FolderError> {
        let song = Arc::clone(self.history.song());
        let saved = self.folder.restore_snapshot(name, &song, &self.settings)?;
        self.snapshots = view_snapshots(&self.folder)?;
        read_recordings(&self.folder, &saved.song, &mut self.recordings);
        // Tracks that aren't in the snapshot keep theirs, in case you undo this.
        self.settings.extend(saved.settings);
        self.notes_changed();
        Ok(saved.song)
    }

    pub(crate) fn note(&self) -> Option<&String> {
        self.note.as_ref()
    }

    pub(crate) fn close_note(&mut self) {
        self.note = None;
    }

    pub(crate) fn can_change(&self) -> Result<(), FolderError> {
        self.folder.can_change()
    }

    pub(crate) fn name(&self) -> String {
        self.folder.name()
    }

    pub(crate) fn song(&self) -> &Arc<Song> {
        self.history.song()
    }

    pub(crate) fn names(&self) -> &[String] {
        &self.names
    }

    pub(crate) fn notes_revision(&self) -> u64 {
        self.notes_revision
    }

    /// The tuning changes the tabs.
    pub(crate) fn notes_changed(&mut self) {
        self.notes_revision += 1;
    }

    pub(crate) fn history(&self) -> &History {
        &self.history
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn change(&mut self, song: Song) -> Result<(), FolderError> {
        self.folder.can_change()?;
        let before = Arc::clone(self.song());
        self.history.change(song);
        self.changed_from(&before);
        self.save()
    }

    /// Changes the knobs of an effect, which is no step to undo.
    pub(crate) fn turn_knobs(&mut self, song: Song) {
        self.history.amend(song);
        self.has_turned_knobs = true;
    }

    /// Returns `false` if there was nothing to undo or redo.
    pub(crate) fn step(&mut self, step: fn(&mut History) -> bool) -> Result<bool, FolderError> {
        let before = Arc::clone(self.song());
        let moved = step(&mut self.history);
        if moved {
            self.changed_from(&before);
            self.save()?;
        }
        Ok(moved)
    }

    fn changed_from(&mut self, before: &Song) {
        self.revision += 1;
        let notes = |song: &Song| {
            let tracks = song.tracks.iter();
            tracks.map(|t| (t.id, t.instrument, Arc::clone(&t.notes))).collect::<Vec<_>>()
        };
        // The speed changes how the hand can move.
        if notes(before) != notes(self.song()) || before.tempo != self.song().tempo {
            self.notes_revision += 1;
        }
    }

    pub(crate) fn save(&mut self) -> Result<(), FolderError> {
        // In a locked song you can still move the volume while you listen.
        if !self.folder.is_locked() {
            self.folder.save(self.history.song(), &self.settings)?;
        }
        self.saved_settings.clone_from(&self.settings);
        self.has_turned_knobs = false;
        Ok(())
    }

    pub(crate) fn settings_are_saved(&self) -> bool {
        self.settings == self.saved_settings && !self.has_turned_knobs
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
        let guides = self.wanted_guides(sample_rate, without);
        let with_guide: Vec<u32> = guides.iter().map(|(track, _)| *track).collect();
        self.guides.prepare(guides, sample_rate);

        let part = |take: &Take| {
            Some(Part {
                start: song.tempo.to_frames(take.start, sample_rate),
                source: Arc::clone(self.recordings.get(&take.recording)?),
                frames: range(take),
                level: 1.0,
            })
        };
        let tracks = song.tracks.iter().map(|track| {
            if let Some(drums) = &track.drums {
                let folder = &self.folder;
                let source = self.drummer.play(track.id, drums, song.tempo, sample_rate, folder);
                let frames = 0..source.len();
                return vec![Part { start: 0, source, frames, level: 1.0 }];
            }
            let clips = track.clips.iter().filter(|_| without != Some(track.id));
            let takes = clips.filter_map(Clip::playing_take).filter_map(part);
            // The guide comes first, so that a recording plays over it.
            let guide =
                with_guide.contains(&track.id).then(|| self.guides.sound(track.id)).flatten();
            let level = midi_level(track.amp);
            let guide =
                guide.map(|source| Part { start: 0, frames: 0..source.len(), source, level });
            guide.into_iter().chain(takes).collect()
        });
        tracks.collect()
    }

    /// Makes the sounds that the app has to play, in the background.
    pub(crate) fn warm_up(&mut self, sample_rate: f64) {
        let guides = self.wanted_guides(sample_rate, None);
        self.guides.warm_up(guides, sample_rate);
    }

    pub(crate) fn set_typed(&mut self, typed: Option<(u32, Vec<Note>)>) {
        self.typed = typed;
    }

    fn wanted_guides(&self, sample_rate: f64, without: Option<u32>) -> Vec<(u32, Guide)> {
        let with_typed = self
            .typed
            .as_ref()
            .and_then(|(track, more)| self.song().with_more_notes(*track, more).map(Arc::new));
        let song = with_typed.as_ref().unwrap_or_else(|| self.song());
        let wanted = song.tracks.iter().filter(|track| {
            !track.notes.is_empty()
                && without != Some(track.id)
                && self.settings(track.id).midi_playback
        });
        wanted
            .map(|track| {
                let recorded = track.clips.iter().filter_map(Clip::playing_take).map(|take| {
                    let start = song.tempo.to_frames(take.start, sample_rate);
                    start..start + take.frames.cast_signed()
                });
                let guide = Guide {
                    notes: Arc::clone(&track.notes),
                    program: track.program.unwrap_or(track.instrument.program()),
                    tempo: song.tempo,
                    recorded: recorded.collect(),
                };
                (track.id, guide)
            })
            .collect()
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
        let notes = song.tracks.iter().flat_map(|track| track.notes.iter());
        let notes = notes.map(|note| note.at + note.length);
        takes
            .chain(grooves)
            .chain(notes)
            .fold(Beats(0.0), |last, end| if end > last { end } else { last })
    }

    pub(crate) fn view(&self) -> SongView {
        let song = self.song();
        let tracks = song.tracks.iter().map(|track| TrackView {
            id: track.id,
            clips: track.clips.iter().map(|clip| self.view_clip(clip)).collect(),
            drums: track.drums.clone(),
        });
        let markers = song.markers.iter().map(|marker| MarkerView {
            number: marker.number,
            beat: marker.start.0,
            name: marker.name.clone(),
        });
        SongView { tracks: tracks.collect(), markers: markers.collect() }
    }

    pub(crate) fn view_notes(&self) -> NotesView {
        let sharps = bonebox_notes::key(self.song().tracks.iter().flat_map(|t| t.notes.iter()));
        let with_notes = self.song().tracks.iter().filter(|track| !track.notes.is_empty());
        let tracks = with_notes.map(|track| {
            let tuning = self.settings(track.id).tuning;
            let strings = track.instrument.strings(tuning);
            let tempo = self.song().tempo;
            let places = bonebox_notes::tab(&track.notes, track.instrument, tuning, tempo);
            let notes = track.notes.iter().zip(places).map(|(note, place)| NoteView {
                pitch: note.pitch,
                name: name_of(note.pitch),
                beat: note.at.0,
                beats: note.length.0,
                string: place.map(|place| place.string),
                fret: place.map(|place| place.fret),
                octaves: place.map_or(0, |place| place.octaves),
                hand: place.map(|place| place.hand),
            });
            TrackNotesView {
                id: track.id,
                strings: strings.iter().map(|pitch| name_of(*pitch)).collect(),
                notes: notes.collect(),
                better_tuning: bonebox_notes::better_tuning(&track.notes, track.instrument, tuning),
                sheet: bonebox_notes::sheet(&track.notes, track.instrument, sharps),
            }
        });
        NotesView { tracks: tracks.collect() }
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

fn view_snapshots(folder: &Folder) -> Result<Vec<SnapshotView>, FolderError> {
    let snapshots = folder.snapshots()?.into_iter().map(|snapshot| {
        let taken = snapshot.taken.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
        SnapshotView { name: snapshot.name, taken: taken.as_secs_f64() }
    });
    Ok(snapshots.collect())
}

/// Reads the recordings of a song that aren't in memory yet.
fn read_recordings(folder: &Folder, song: &Song, recordings: &mut HashMap<String, Arc<[f32]>>) {
    for take in clips(song).flat_map(|clip| &clip.takes) {
        // A missing file must not stop you from opening the rest.
        if !recordings.contains_key(&take.recording)
            && let Ok(samples) = folder.read_recording(&take.recording)
        {
            recordings.insert(take.recording.clone(), samples.into());
        }
    }
}

/// How loud the app plays a MIDI track, after the amp. The distortion of the first guitar
/// amp keeps every note at its full level, so it's about 6 dB louder than an instrument that
/// fades out.
fn midi_level(amp: AmpModel) -> f32 {
    if amp == AmpModel::Guitar1 { 0.5 } else { 1.0 }
}

fn name_of(pitch: u8) -> &'static str {
    NAMES[usize::from(pitch % 12)]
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
