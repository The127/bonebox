use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bonebox_drums::Style;
use bonebox_engine::{Connection, Engine, MAX_TRACKS, Part, Roll};
use bonebox_project::{
    AmpModel, Beats, Drum, Effect, EffectKind, FolderError, Groove, History, Hit, Lyrics, Note,
    Pattern, Song, Tempo, Track,
};

use crate::demo;
use crate::edit::{self, Draft};
use crate::export::{Export, Source};
use crate::import;
use crate::keyboard::{Keyboard, Place, TypedNotes};
use crate::loudness::MeasuredSection;
use crate::note_edit;
use crate::overview;
use crate::passes::{Pass, RollMap};
use crate::player::{self, Player};
use crate::session::{Session, Slider, lyric_places};
use crate::tuner::Tuner;
use crate::writer::Writer;
use crate::written::{self, LyricsOverview, NotesOverview, WrittenNote};
use crate::{
    Activity, Change, Clock, Command, EffectStatus, ExportWhat, Format, Instrument, KnobStatus,
    Measurement, NotesView, Overview, Refused, SectionMarkerOverview, Settings, SongView, Status,
    SystemClock, TrackStatus, Tuning,
};

/// How long the window tells what an AI changed.
const SHOW_AI_EDIT: Duration = Duration::from_secs(12);
const SAVE_SETTINGS_AFTER: Duration = Duration::from_secs(1);
/// How loud the other tracks are while one is focused. It's about 12 dB less.
const STEP_BACK: f32 = 0.4;
/// How many effects a track can have, with its amp.
pub(crate) const MOST_EFFECTS: usize = 8;
/// One of them takes about a tenth of the time that there is for everything on a fast Mac.
pub(crate) const MOST_BONESHAKERS: usize = 3;
/// A whole section, and not so much that an AI waits for minutes.
const MOST_MEASURED_BARS: u32 = 32;
/// Notes that start this close together are one chord, in beats.
const SAME_CHORD: f64 = 0.05;
/// In bars.
const MEASURING_RUN_UP: u32 = 2;
const START_PATIENCE: Duration = Duration::from_millis(500);
/// A pass shorter than this is only the moment until you hit the key.
const SHORTEST_PASS: Beats = Beats(1.0);

/// Gets the sample rate of the song, if it has one already.
type StartPlayer = Box<dyn Fn(Option<f64>) -> Result<Box<dyn Player>, String> + Send>;

/// The app without its window.
pub struct Studio<C: Clock = SystemClock> {
    clock: C,
    session: Session,
    start_player: StartPlayer,
    player: Option<Box<dyn Player>>,
    running: Option<Running>,
    active_track: u32,
    /// Where you hear yourself and record. It's the active track, except while
    /// that is a drum track.
    live_track: u32,
    focused: Option<u32>,
    export: Option<Export>,
    newest_clip: Option<u32>,
    keyboard: Keyboard,
    /// What was played on a track before you went to another one.
    earlier_phrase: Option<Phrase>,
    click: bool,
    playhead: u32,
    loop_bars: Option<u32>,
    tuner: Option<Tuner>,
    settings_changed: Option<Instant>,
    ai_edit: Option<AiEdit>,
    problem: Option<String>,
}

struct AiEdit {
    text: String,
    at: Instant,
    /// The state of the song that it made.
    state: usize,
}

/// The song while it plays or records.
struct Running {
    map: RollMap,
    recording: Option<Recording>,
}

struct Phrase {
    track: u32,
    tape: Range<u64>,
}

struct Recording {
    track: u32,
    /// The song position after the count-in.
    from: i64,
    what: Recorded,
}

enum Recorded {
    Sound { name: String, writer: Writer },
    Notes(TypedNotes),
}

impl Studio {
    /// Opens the song in `library` that was changed last.
    ///
    /// # Errors
    ///
    /// Fails if the folder or the song can't be read.
    pub fn open(library: PathBuf) -> Result<Self, Refused> {
        Self::with_player(
            library,
            SystemClock,
            Box::new(|song_rate| match Engine::start(song_rate) {
                Ok(engine) => Ok(Box::new(engine)),
                Err(error) => Err(error.to_string()),
            }),
        )
    }
}

impl<C: Clock> Studio<C> {
    fn with_player(library: PathBuf, clock: C, start_player: StartPlayer) -> Result<Self, Refused> {
        let session = Session::open(library).map_err(Refused::because)?;
        Ok(Self {
            clock,
            active_track: session.song().tracks[0].id,
            live_track: first_recorded(session.song()),
            session,
            start_player,
            player: None,
            running: None,
            focused: None,
            export: None,
            newest_clip: None,
            keyboard: Keyboard::default(),
            earlier_phrase: None,
            click: true,
            playhead: 0,
            loop_bars: None,
            tuner: None,
            settings_changed: None,
            ai_edit: None,
            problem: None,
        })
    }

    /// Does what the command says.
    ///
    /// # Errors
    ///
    /// Refuses a command that isn't possible right now, and says why.
    pub fn execute(&mut self, command: Command) -> Result<(), Refused> {
        if matches!(command, Command::EditSong { .. }) {
            // The AI reads the answer itself, and the person at the window didn't ask.
            return self.run(command);
        }
        self.problem = None;
        let result = self.run(command);
        if let Err(refused) = &result {
            self.problem = Some(refused.to_string());
        }
        result
    }

    #[expect(clippy::too_many_lines, reason = "it's a list of all commands")]
    fn run(&mut self, command: Command) -> Result<(), Refused> {
        match command {
            Command::Connect => self.connect(),
            Command::Disconnect => {
                let stopped = self.stop();
                self.player = None;
                stopped
            }
            Command::Record => self.record(),
            Command::Play => self.play(),
            Command::Stop => self.stop(),
            Command::Capture => self.capture(),
            Command::SetPlayhead { bar } => self.go_to(bar),
            Command::ToggleMarker => self.toggle_marker(),
            Command::GoToMarker { number } => self.go_to_marker(number),
            Command::NameMarker { number, name } => {
                self.not_while_recording()?;
                let song = self.session.song().with_marker_named(number, &name);
                let song = song.ok_or_else(|| missing_marker(number))?;
                self.session.change(song).map_err(Refused::because)
            }
            Command::SetLoop { bars } => self.set_loop(bars),
            Command::SetTempo { value } => self.set_tempo(value),
            Command::SetMetronome { on } => {
                self.click = on;
                self.tell_player(|player| player.deck().set_click(on));
                Ok(())
            }
            Command::SetTuner { on } => self.set_tuner(on),
            Command::HoldString { string } => {
                let not_open = || Refused("The tuner isn't open.".into());
                self.tuner.as_mut().ok_or_else(not_open)?.hold(string)
            }
            Command::SetTuning { track, tuning } => self.set_tuning(track, tuning),
            Command::ChooseTake { clip, take } => {
                self.not_while_recording()?;
                let song = self.session.song().with_playing(clip, take);
                self.change_song(song.ok_or_else(|| Refused("This take doesn't exist.".into()))?)
            }
            Command::RemoveClip { clip } => {
                self.not_while_recording()?;
                let song = self.session.song().without_clip(clip);
                self.change_song(song.ok_or_else(|| Refused("This clip doesn't exist.".into()))?)
            }
            Command::EditSong { changes } => self.edit_song(&changes),
            Command::Undo => self.step(History::undo, "There is nothing to undo."),
            Command::Redo => self.step(History::redo, "There is nothing to redo."),
            Command::OpenSong { name } => self.go_to_song(|session| session.open_song(&name)),
            Command::RenameSong { name } => {
                self.not_while_recording()?;
                self.session.rename(&name).map_err(Refused::because)
            }
            Command::OpenDemoSong => {
                // Someone may have changed it, so it never gets replaced.
                if self.session.names().iter().any(|name| name == demo::NAME) {
                    return self.go_to_song(|session| session.open_song(demo::NAME));
                }
                let (song, settings) = demo::song()?;
                self.go_to_song(|session| session.start_song(demo::NAME, &song, &settings))
            }
            Command::ImportSong { path, name } => {
                let (song, settings) = import::song(&path)?;
                self.go_to_song(|session| session.start_song(&name, &song, &settings))
            }
            Command::PressKey { track, pitch, strength } => self.press_key(track, pitch, strength),
            Command::ReleaseKey { pitch } => self.release_key(pitch),
            Command::RemoveNotes { track } => {
                self.not_while_recording()?;
                let song = self.session.song();
                let program = song.track(track).and_then(|track| track.program);
                let song = song.with_notes(track, Vec::new(), program);
                self.change_song(song.ok_or_else(no_such_track)?)
            }
            Command::EditNotes { track, remove, add } => {
                self.change_notes(track, |notes, end| note_edit::replace(notes, &remove, &add, end))
            }
            Command::QuantizeNotes { track, notes: chosen, grid, strength } => self
                .change_notes(track, |notes, _| {
                    note_edit::quantize(notes, &chosen, grid, strength)
                }),
            Command::Export { what, format, path } => self.start_export(what, format, path),
            Command::TakeSnapshot => {
                self.not_while_recording()?;
                self.session.take_snapshot().map(|_| ()).map_err(Refused::because)
            }
            Command::RenameSnapshot { name, new } => {
                self.session.rename_snapshot(&name, &new).map_err(Refused::because)
            }
            Command::DeleteSnapshot { name } => {
                self.session.delete_snapshot(&name).map_err(Refused::because)
            }
            Command::RestoreSnapshot { name } => {
                self.not_while_recording()?;
                self.stop()?;
                let tempo = self.session.song().tempo;
                self.session.restore_snapshot(&name).map_err(Refused::because)?;
                self.after_song_changed();
                self.go_on_playing(tempo)
            }
            Command::SetLyrics { track, text } => self.set_lyrics(track, &text),
            Command::StartLyric { track, line } => self.start_lyric(track, line),
            Command::PutWord { track, line, word, beat } => {
                let is_in_song = (0.0..bar_start(edit::LAST_BAR).0).contains(&beat);
                let too_far = || Refused("This place isn't in the song.".to_owned());
                let at = is_in_song.then_some(Beats(beat)).ok_or_else(too_far)?;
                self.put_word(track, line, word, Some(at))
            }
            Command::MoveWord { track, line, word, notes } => {
                self.move_word(track, line, word, notes)
            }
            Command::ReleaseWord { track, line, word } => self.put_word(track, line, word, None),
            Command::CloseNote => {
                self.session.close_note();
                Ok(())
            }
            Command::EndExport => {
                self.export = None;
                Ok(())
            }
            Command::ImportNotes { track, path } => {
                self.not_while_recording()?;
                let song = import::notes(self.session.song(), track, &path)?;
                self.change_song(song)
            }
            Command::SetMidiPlayback { track, on } => {
                self.not_while_recording()?;
                self.change_settings(track, |settings| settings.midi_playback = on)?;
                self.go_on_playing(self.session.song().tempo)
            }
            Command::SetProgram { track, program } => {
                self.not_while_recording()?;
                self.find_track(track)?;
                let song = self.session.song();
                let notes = song.track(track).map_or(Vec::new(), |track| track.notes.to_vec());
                let song = song.with_notes(track, notes, Some(program.min(127)));
                self.change_song(song.ok_or_else(|| Refused("This track doesn't exist.".into()))?)
            }
            Command::SetInstrument { track, instrument } => {
                self.not_while_recording()?;
                let song = self.session.song().with_instrument(track, instrument);
                let refused = || Refused("This track can't change to that instrument.".into());
                self.change_song(song.ok_or_else(refused)?)?;
                self.choose_track(self.active_track)
            }
            Command::NewSong => self.go_to_song(Session::start_new_song),
            Command::AddTrack { instrument } => self.add_track(instrument),
            Command::RemoveTrack { track } => self.remove_track(track),
            Command::ChooseTrack { track } => self.choose_track(track),
            Command::SetGain { track, value } => {
                let gain = in_range("Gain", value)?;
                let slider = Some(Slider::Gain { track });
                self.slide_settings(track, slider, |settings| settings.gain = gain)
            }
            Command::SetAmp { track, amp } => {
                self.not_while_recording()?;
                self.has_room_for(track, amp)?;
                let song = self.session.song().with_amp(track, amp);
                let refused = || Refused("This track can't use that amp.".into());
                self.change_song(song.ok_or_else(refused)?)
            }
            Command::AddEffect { track, kind } => self.add_effect(track, kind),
            Command::RemoveEffect { track, effect } => {
                self.not_while_recording()?;
                let song = self.session.song().without_effect(track, effect);
                self.change_song(song.ok_or_else(no_such_effect)?)
            }
            Command::MoveEffect { track, effect, to } => {
                self.not_while_recording()?;
                let song = self.session.song().with_moved_effect(track, effect, to);
                self.change_song(song.ok_or_else(no_such_effect)?)
            }
            Command::SetEffectOn { track, effect, on } => {
                self.change_effect(track, effect, None, |effect| effect.is_on = on)
            }
            Command::SetKnob { track, effect, knob, value } => {
                let value = in_range("A knob", value)?;
                let has_knob = self
                    .session
                    .song()
                    .track(track)
                    .and_then(|track| track.effects.iter().find(|other| other.id == effect))
                    .is_some_and(|effect| effect.named_knobs().any(|(name, _)| name == knob));
                if !has_knob {
                    return Err(Refused(format!("There is no knob called \"{knob}\".")));
                }
                let slider = Some(Slider::Knob { track, effect, name: knob.clone() });
                self.change_effect(track, effect, slider, |effect| {
                    if let Some(knob) = effect.knob_mut(&knob) {
                        *knob = value;
                    }
                })
            }
            Command::SetVolume { track, value } => {
                let volume = in_range("Volume", value)?;
                let slider = Some(Slider::Volume { track });
                self.slide_settings(track, slider, |settings| settings.volume = volume)
            }
            Command::SetInput { track, input } => {
                self.not_while_recording()?;
                self.change_settings(track, |settings| settings.input = input)
            }
            Command::SetMonitoring { track, on } => {
                self.change_settings(track, |settings| settings.monitoring = on)
            }
            Command::SetMuted { track, on } => {
                self.change_settings(track, |settings| settings.muted = on)
            }
            Command::Focus { track } => {
                track.map_or(Ok(()), |track| self.find_track(track))?;
                self.focused = track;
                self.apply_settings();
                Ok(())
            }
            Command::SetSolo { track, on } => {
                self.change_settings(track, |settings| settings.solo = on)
            }
            Command::AddGroove { track, bar, bars, like } => {
                self.add_groove(track, bar, bars, like)
            }
            Command::SetGrooveBars { groove, bars } => {
                let bars = in_bars(bars)?;
                self.change_groove(groove, |groove| groove.bars = bars)
            }
            Command::SetPatternBars { groove, bars } => {
                let bars = in_pattern_bars(bars)?;
                self.change_groove(groove, |groove| groove.pattern.set_bars(bars))
            }
            Command::SetStyle { groove, style } => {
                self.change_groove(groove, |groove| groove.pattern = style.pattern())
            }
            Command::SetHit { groove, drum, beat, strength } => {
                self.set_hit(groove, Hit { drum, at: Beats(beat), strength })
            }
            Command::SetKit { track, kit } => self.change_drums(track, |drums| drums.kit = kit),
            Command::LoadSample { track, drum, path } => self.load_sample(track, drum, &path),
            Command::RemoveSample { track, drum } => self.change_drums(track, |drums| {
                drums.own.remove(&drum);
            }),
            Command::PlayDrum { track, drum, strength } => {
                self.play_drum(track, drum, strength);
                Ok(())
            }
        }
    }

    /// Tells what the app is doing. Call it regularly, because it also notices
    /// when a device is gone and saves the settings after you changed them.
    pub fn status(&mut self) -> Status {
        self.stop_if_disconnected();
        self.stop_at_the_end();
        self.save_settings_when_settled();
        self.listen_to_strings();

        let song = self.session.song();
        let position = self.position_you_hear();
        let beat = match (&self.running, position) {
            (Some(_), Some(position)) => song.tempo.to_beats(position, self.sample_rate()).0,
            _ => bar_start(self.playhead).0,
        };
        Status {
            song: self.session.name(),
            songs: self.session.names().to_vec(),
            notes_revision: self.session.notes_revision(),
            revision: self.session.revision(),
            activity: self.activity(position),
            beat,
            playhead_bar: self.playhead,
            loop_bars: self.loop_bars,
            tempo: song.tempo.0,
            metronome: self.click,
            capturable_seconds: self.capturable_seconds(),
            can_undo: self.session.history().can_undo(),
            can_redo: self.session.history().can_redo(),
            tracks: self.track_statuses(),
            active_track: self.active_track,
            live_track: self.live_track,
            record_track: self.record_track(),
            focused_track: self.focused,
            newest_clip: self.newest_clip,
            export: self.export.as_ref().map(Export::status),
            tuner: self.tuner.as_ref().map(Tuner::status),
            connected: self.player.as_ref().map(|player| player.describe()),
            snapshots: self.session.snapshots().to_vec(),
            note: self.session.note().cloned(),
            ai_edit: self.fresh_ai_edit(),
            problem: self.problem.clone(),
        }
    }

    /// What is in the song. It's bigger than the status, so only ask when the
    /// revision changed.
    #[must_use]
    pub fn song(&self) -> SongView {
        self.session.view()
    }

    /// The open song for an AI. Unlike the status it changes nothing, also not the level
    /// meters of the window.
    #[must_use]
    pub fn overview(&self) -> Overview {
        let song = self.session.song();
        let section_markers = song.markers.iter().map(|marker| SectionMarkerOverview {
            number: marker.number,
            name: marker.name.clone(),
            bar: overview::bar_of(marker.start),
        });
        let tracks = song
            .tracks
            .iter()
            .map(|track| overview::of_track(&self.session, track, amps_for(track)));
        Overview {
            song: self.session.name(),
            activity: self.activity(self.position_you_hear()),
            tempo: song.tempo.0,
            bars: bar_at(self.session.end() + Beats(Beats::PER_BAR.0 - 0.01)),
            playhead_bar: self.playhead + 1,
            active_track: self.active_track,
            section_markers: section_markers.collect(),
            tracks: tracks.collect(),
        }
    }

    /// Gets everything ready to measure how loud some bars are. The first bar is 1. Measuring
    /// takes a while and doesn't need the studio.
    ///
    /// # Errors
    ///
    /// Fails while you record, or if these are too many bars.
    pub fn measurement(&mut self, bar: u32, bars: u32) -> Result<Measurement, Refused> {
        // It takes a lot of time, and a recording must not crack.
        self.not_while_recording()?;
        if !(1..=MOST_MEASURED_BARS).contains(&bars) {
            return Err(Refused(format!("Choose 1 to {MOST_MEASURED_BARS} bars.")));
        }
        let place = edit::place_of(bar, bars)?;
        let sample_rate = self.sample_rate();
        Ok(Measurement {
            place: self.frames(place.start)..self.frames(place.end),
            run_up: self.frames(bar_start(MEASURING_RUN_UP)),
            sources: self.sources(sample_rate),
            sample_rate,
        })
    }

    /// Gets everything ready to measure each section. What comes before the first section marker
    /// counts as one too, and so does a song without any.
    ///
    /// # Errors
    ///
    /// Fails while you record, or if the song is empty.
    pub fn section_measurements(&mut self) -> Result<Vec<(MeasuredSection, Measurement)>, Refused> {
        let end = bar_at(self.session.end() + Beats(Beats::PER_BAR.0 - 0.01));
        let markers = &self.session.song().markers;
        let mut starts: Vec<(u32, Option<String>)> =
            markers.iter().map(|marker| (bar_at(marker.start), marker.name.clone())).collect();
        if starts.iter().all(|(start, _)| *start > 0) {
            starts.push((0, None));
        }
        starts.retain(|(start, _)| *start < end);
        starts.sort_by_key(|(start, _)| *start);
        if starts.is_empty() {
            return Err(Refused("The song is empty.".to_owned()));
        }
        let ends: Vec<u32> = starts.iter().skip(1).map(|(start, _)| *start).chain([end]).collect();
        let sections = starts.into_iter().zip(ends).map(|((start, name), end)| MeasuredSection {
            name,
            bar: start + 1,
            bars: (end - start).min(MOST_MEASURED_BARS),
        });
        sections
            .map(|section| {
                let measurement = self.measurement(section.bar, section.bars)?;
                Ok((section, measurement))
            })
            .collect()
    }

    /// Saves the song as a snapshot for an AI. Returns its name, which gets a number if there
    /// is one with that name already.
    ///
    /// # Errors
    ///
    /// Fails while you record, or if the snapshot can't be written.
    pub fn take_named_snapshot(&mut self, name: &str) -> Result<String, Refused> {
        self.not_while_recording()?;
        let first = self.session.take_snapshot().map_err(Refused::because)?;
        let others: Vec<String> = self.snapshot_names();
        if !name.trim().is_empty() {
            self.session.rename_snapshot(&first, name.trim()).map_err(Refused::because)?;
        }
        let renamed = self.snapshot_names().into_iter().find(|name| !others.contains(name));
        Ok(renamed.unwrap_or(first))
    }

    /// Gives the song another name for an AI. Returns the name that it got, with a number if
    /// another song has that name already.
    ///
    /// # Errors
    ///
    /// Fails while you record, if the song isn't called `from` any more, or if its folder
    /// can't be renamed.
    pub fn rename_song_for_ai(&mut self, from: &str, to: &str) -> Result<String, Refused> {
        self.not_while_recording()?;
        let before = self.session.name();
        if before != from {
            return Err(Refused(format!("The open song is called \"{before}\" now.")));
        }
        if to.trim().is_empty() {
            return Err(Refused("A song needs a name.".to_owned()));
        }
        self.session.rename(to).map_err(Refused::because)?;
        let name = self.session.name();
        if name != before {
            self.session.add_note(&format!("AI renamed the song from {before} to {name}."));
        }
        Ok(name)
    }

    fn snapshot_names(&self) -> Vec<String> {
        self.session.snapshots().iter().map(|snapshot| snapshot.name.clone()).collect()
    }

    /// The notes of some bars of a track, for an AI. The first bar is 1.
    ///
    /// # Errors
    ///
    /// Fails if the track or the bars don't exist.
    pub fn notes_in(&self, track: u32, bar: u32, bars: u32) -> Result<NotesOverview, Refused> {
        let place = edit::place_of(bar, bars)?;
        let found = self.session.song().track(track).ok_or_else(no_such_track)?;
        let notes = || written::notes_in(found, &place);
        Ok(NotesOverview {
            version: written::version_of(notes()),
            open_strings: found.instrument.strings(self.session.settings(track).tuning),
            notes: notes().map(|note| WrittenNote::of(note, place.start)).collect(),
        })
    }

    /// What there is to play on each track. Only ask when its revision changed.
    #[must_use]
    pub fn notes(&self) -> NotesView {
        self.session.view_notes()
    }

    fn go_to_song(
        &mut self,
        go: impl FnOnce(&mut Session) -> Result<(), FolderError>,
    ) -> Result<(), Refused> {
        self.not_while_recording()?;
        self.stop()?;
        self.set_tuner(false)?;
        self.keep_nothing_else();
        go(&mut self.session).map_err(Refused::because)?;
        self.playhead = 0;
        self.loop_bars = None;
        self.focused = None;
        self.newest_clip = None;
        self.ai_edit = None;
        self.live_track = first_recorded(self.session.song());
        self.active_track = self.live_track;
        if self.player.as_ref().is_some_and(|player| !self.fits_song(&**player)) {
            // The song is open, also if there is no sound for it.
            self.player = None;
            if let Err(refused) = self.connect() {
                self.problem = Some(refused.to_string());
            }
        }
        self.apply_settings();
        self.warm_up();
        Ok(())
    }

    fn activity(&self, position: Option<i64>) -> Activity {
        match &self.running {
            None => Activity::Stopped,
            Some(Running { recording: None, .. }) => Activity::Playing,
            Some(Running { recording: Some(recording), .. }) => {
                if position.is_some_and(|position| position >= recording.from) {
                    Activity::Recording
                } else {
                    Activity::CountingIn
                }
            }
        }
    }

    fn connect(&mut self) -> Result<(), Refused> {
        let connection = self.player.as_ref().map(|player| player.connection());
        if self.running.is_none() && connection == Some(Connection::InterfacePluggedIn) {
            self.player = None;
        }
        self.stop_if_disconnected();
        if self.player.is_some() {
            return Ok(());
        }
        let player = (self.start_player)(self.session.song().sample_rate).map_err(Refused)?;
        if !self.fits_song(&*player) {
            let song_rate = self.session.song().sample_rate.unwrap_or_default();
            let rate = player.deck().sample_rate();
            let (interface, output) = player.names();
            let device = if interface.is_some() { "the audio interface" } else { &output };
            return Err(Refused(format!(
                "This song was recorded at {song_rate} Hz, but {device} runs at {rate} Hz. \
                 Change it in the Audio MIDI Setup app."
            )));
        }
        player.deck().set_click(self.click);
        self.player = Some(player);
        self.apply_settings();
        self.warm_up();
        Ok(())
    }

    /// The recordings of a song only play at the sample rate that they have.
    fn fits_song(&self, player: &dyn Player) -> bool {
        let rate = player.deck().sample_rate();
        self.session.song().sample_rate.is_none_or(|song_rate| (song_rate - rate).abs() <= 1.0)
    }

    fn needs_interface(&self) -> Result<(), Refused> {
        if self.playing()?.has_interface() {
            Ok(())
        } else {
            Err(Refused("This needs an audio interface. Plug it in with USB.".into()))
        }
    }

    fn play(&mut self) -> Result<(), Refused> {
        self.stop()?;
        self.set_tuner(false)?;
        let from = self.frames(bar_start(self.playhead));
        let parts = self.session.parts(self.sample_rate(), None);
        let map = self.roll(from, from, parts)?;
        self.running = Some(Running { map, recording: None });
        Ok(())
    }

    fn record(&mut self) -> Result<(), Refused> {
        self.session.can_change().map_err(Refused::because)?;
        self.stop()?;
        self.set_tuner(false)?;
        self.connect()?;
        let from = self.frames(bar_start(self.playhead));
        let count_in = self.frames(Beats::PER_BAR);
        // The old takes of the track are silent, because the new one takes their
        // place.
        let track = self.record_track();
        let is_keys = self.is_keys(track);
        if !is_keys {
            self.needs_interface()?;
        }
        // Notes come on top of the ones that are there.
        let without = (!is_keys).then_some(track);
        let parts = self.session.parts(self.sample_rate(), without);
        let map = self.roll(from - count_in, from, parts)?;

        if is_keys {
            let what = Recorded::Notes(TypedNotes::default());
            self.running = Some(Running { map, recording: Some(Recording { track, from, what }) });
            return Ok(());
        }

        let rate = self.sample_rate();
        let started = self.session.new_recording(rate).map_err(Refused::because);
        let (name, file) = match started {
            Ok(started) => started,
            Err(refused) => {
                self.halt();
                return Err(refused);
            }
        };
        let tape = self.playing()?.deck().tape();
        let writer = Writer::start(tape, map.tape_at(from), file, self.clock.clone());
        let what = Recorded::Sound { name, writer };
        self.running = Some(Running { map, recording: Some(Recording { track, from, what }) });
        Ok(())
    }

    /// Starts the transport and waits until the audio thread did it.
    fn roll(
        &mut self,
        from: i64,
        count_in_until: i64,
        tracks: Vec<Vec<Part>>,
    ) -> Result<RollMap, Refused> {
        self.connect()?;
        let rate = self.sample_rate();
        let start = bar_start(self.playhead);
        let repeat =
            self.loop_bars.map(|bars| self.frames(start)..self.frames(start + bar_start(bars)));
        let frames_per_beat = self.session.song().tempo.frames_per_beat(rate);
        let player = self.player.as_mut().ok_or_else(not_connected)?;
        let number = player.deck_mut().roll(Roll {
            from,
            count_in_until,
            repeat: repeat.clone(),
            frames_per_beat,
            tracks,
        });

        let asked = self.clock.now();
        while self.clock.now() - asked < START_PATIENCE {
            if let (Some(tape_start), Some(delay)) =
                (player.deck().roll_start(number), player.delay())
            {
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "small"
                )]
                let delay = (delay.total_ms / 1_000.0 * rate).round() as u64;
                return Ok(RollMap { tape_start, from, repeat, delay });
            }
            self.clock.sleep(Duration::from_millis(1));
        }
        self.halt();
        let has_interface = self.player.as_ref().is_some_and(|player| player.has_interface());
        Err(Refused(if has_interface {
            "The audio interface isn't responding. Unplug it and plug it in again.".into()
        } else {
            "The sound output isn't responding. Choose another one in System Settings.".into()
        }))
    }

    fn stop(&mut self) -> Result<(), Refused> {
        let Some(running) = self.running.take() else { return Ok(()) };
        let player = self.playing()?;
        // The last note is still on its way from the string to the tape.
        let end = player.deck().tape().end() + running.map.delay;
        self.halt();
        self.finish(running, end)
    }

    fn halt(&mut self) {
        if let Some(player) = &mut self.player {
            player.deck_mut().halt();
        }
    }

    fn finish(&mut self, running: Running, end: u64) -> Result<(), Refused> {
        let Some(Recording { track, from, what }) = running.recording else { return Ok(()) };
        let rate = self.sample_rate();
        let (name, writer) = match what {
            Recorded::Sound { name, writer } => (name, writer),
            Recorded::Notes(typed) => {
                let place = self.place(from, running.map.repeat);
                // The tape goes on a little to catch the last sound, but a key doesn't.
                let notes = typed.finish(end.saturating_sub(running.map.delay), &place);
                self.session.set_typed(None);
                let song = self.session.song().with_more_notes(track, &notes);
                return match song.filter(|_| !notes.is_empty()) {
                    Some(song) => self.change_song(song),
                    None => Ok(()),
                };
            }
        };
        if let Some(player) = &self.player {
            // It's in a take already, so there is nothing left to keep.
            player.deck().end_phrase();
        }
        let first = writer.first();
        let written = writer.finish(end);
        let problem = written.problem.as_ref().map(ToString::to_string);
        let range = first..first + written.samples.len() as u64;
        let passes = self.long_enough(running.map.passes(range, from));
        if !passes.is_empty() {
            self.newest_clip = self
                .session
                .add_recording(track, &name, written, &passes, rate)
                .map_err(Refused::because)?;
        }
        problem.map_or(Ok(()), |problem| Err(Refused(problem)))
    }

    fn long_enough(&self, mut passes: Vec<Pass>) -> Vec<Pass> {
        let shortest = self.frames(SHORTEST_PASS).unsigned_abs();
        passes.retain(|pass| pass.tape.end - pass.tape.start >= shortest);
        passes
    }

    fn capture(&mut self) -> Result<(), Refused> {
        self.not_while_recording()?;
        let nothing = || Refused("There is nothing to capture yet. Play something first.".into());
        if self.player.is_some() {
            self.needs_interface()?;
        }
        let phrase = self.phrase().ok_or_else(nothing)?;
        let player = self.player.as_ref().ok_or_else(nothing)?;
        let rate = self.sample_rate();

        let (name, file) = self.session.new_recording(rate).map_err(Refused::because)?;
        let tape = player.deck().tape();
        let written = Writer::start(tape, phrase.tape.start, file, self.clock.clone())
            .finish(phrase.tape.end);
        if let Some(problem) = written.problem {
            return Err(Refused::because(problem));
        }

        let played_along = self.running.as_ref().map(|running| &running.map);
        let passes = match played_along.filter(|map| phrase.tape.start >= map.tape_start) {
            Some(map) => map.passes(phrase.tape, i64::MIN / 2),
            None => vec![Pass { tape: phrase.tape, start: self.frames(bar_start(self.playhead)) }],
        };
        if player.deck().phrase().is_some() {
            player.deck().end_phrase();
        } else {
            self.earlier_phrase = None;
        }
        self.newest_clip = self
            .session
            .add_recording(phrase.track, &name, written, &passes, rate)
            .map_err(Refused::because)?;
        Ok(())
    }

    /// What "keep" would keep: the newest phrase, or else the one from before you
    /// went to another track.
    fn phrase(&self) -> Option<Phrase> {
        let deck = self.player.as_ref()?.deck();
        if let Some(tape) = deck.phrase() {
            return Some(Phrase { track: self.live_track, tape });
        }
        let earlier = self.earlier_phrase.as_ref()?;
        self.session.song().track(earlier.track)?;
        let tape = earlier.tape.start.max(deck.tape().start())..earlier.tape.end;
        (!tape.is_empty()).then_some(Phrase { track: earlier.track, tape })
    }

    fn keep_nothing_else(&mut self) {
        self.earlier_phrase = None;
        self.tell_player(|player| player.deck().end_phrase());
    }

    fn capturable_seconds(&self) -> Option<f64> {
        if self.is_recording() {
            return None;
        }
        let tape = self.phrase()?.tape;
        #[expect(clippy::cast_precision_loss, reason = "the tape holds a few minutes")]
        let frames = (tape.end - tape.start) as f64;
        Some(frames / self.sample_rate())
    }

    fn add_track(&mut self, instrument: Instrument) -> Result<(), Refused> {
        self.not_while_recording()?;
        let end = self.session.end();
        let (song, track) = with_new_track(self.session.song(), instrument, end)?;
        self.change_song(song)?;
        self.choose_track(track)
    }

    fn add_groove(
        &mut self,
        track: u32,
        bar: u32,
        bars: u32,
        like: Option<u32>,
    ) -> Result<(), Refused> {
        self.not_while_recording()?;
        let bars = in_bars(bars)?;
        let song = self.session.song();
        let pattern = like.and_then(|id| song.groove(id)).map(|(_, groove)| groove.pattern.clone());
        let pattern = pattern.unwrap_or_else(|| Style::Rock.pattern());
        let added = song.with_groove(track, bar_start(bar), bars, pattern);
        let no_room = || Refused("There is a pattern already, or this isn't a drum track.".into());
        let (song, groove) = added.ok_or_else(no_room)?;
        self.change_song(song)?;
        self.newest_clip = Some(groove);
        Ok(())
    }

    fn change_groove(
        &mut self,
        groove: u32,
        change: impl FnOnce(&mut Groove),
    ) -> Result<(), Refused> {
        self.not_while_recording()?;
        let song = self.session.song().with_changed_groove(groove, change);
        self.change_song(song.ok_or_else(no_such_pattern)?)
    }

    fn set_hit(&mut self, groove: u32, hit: Hit) -> Result<(), Refused> {
        let found = self.session.song().groove(groove);
        let track = found.map(|(track, _)| track.id);
        in_pattern(found.map_or(0, |(_, groove)| groove.pattern.bars), hit)?;
        self.change_groove(groove, |groove| groove.pattern.set(hit))?;
        // While the song plays you hear it in its place anyway.
        if self.running.is_none()
            && let Some(track) = track
        {
            self.play_drum(track, hit.drum, hit.strength);
        }
        Ok(())
    }

    fn play_drum(&mut self, track: u32, drum: Drum, strength: f64) {
        let rate = self.sample_rate();
        let index = self.session.song().tracks.iter().position(|other| other.id == track);
        let sound = self.session.drum(track, drum, strength, rate);
        if let (Some(player), Some(index), Some((sound, level))) = (&mut self.player, index, sound)
        {
            player.deck_mut().hit(index, sound, level);
        }
    }

    fn is_keys(&self, track: u32) -> bool {
        let track = self.session.song().track(track);
        track.is_some_and(|track| track.instrument == Instrument::Keys)
    }

    /// Where a recording goes. You play the keys of the active track yourself, but the
    /// app plays drums, so there it's still the guitar.
    fn record_track(&self) -> u32 {
        if self.is_keys(self.active_track) { self.active_track } else { self.live_track }
    }

    fn press_key(&mut self, track: u32, pitch: u8, strength: f64) -> Result<(), Refused> {
        if !(0.0..=1.0).contains(&strength) || pitch > 127 {
            return Err(Refused("A key goes from 0 to 127 and its strength from 0 to 1.".into()));
        }
        let tracks = &self.session.song().tracks;
        let index = tracks.iter().position(|other| other.id == track).ok_or_else(no_such_track)?;
        let program = tracks[index].program.unwrap_or(tracks[index].instrument.program());
        self.connect()?;
        let rate = self.sample_rate();
        // Before the sound, because making a new one takes a moment.
        let deck = self.playing()?.deck();
        let (tape, position) = (deck.tape().end(), deck.position());
        let no_sound = || Refused("macOS can't play this instrument.".into());
        let sound = self.keyboard.sound(program, pitch, rate).ok_or_else(no_sound)?;
        let player = self.player.as_mut().ok_or_else(not_connected)?;
        #[expect(clippy::cast_possible_truncation, reason = "from 0 to 1")]
        player.deck_mut().press(pitch, index, sound, strength as f32);

        let output_ms = player.delay().map_or(0.0, |delay| delay.output_ms);
        #[expect(clippy::cast_possible_truncation, reason = "a short time")]
        let on_the_way = (output_ms / 1_000.0 * rate).round() as i64;
        let place = self.running.as_ref().and_then(|running| {
            let recording = running.recording.as_ref()?;
            Some(self.place(recording.from, running.map.repeat.clone()))
        });
        if let (Some(place), Some(position)) = (place, position)
            && let Some(typed) = self.typed_notes(track)
        {
            typed.press(pitch, strength, position - on_the_way, tape, &place);
        }
        Ok(())
    }

    fn release_key(&mut self, pitch: u8) -> Result<(), Refused> {
        let Some(player) = &mut self.player else { return Ok(()) };
        player.deck_mut().release(pitch);
        let tape = player.deck().tape().end();
        let Some(running) = &self.running else { return Ok(()) };
        let Some(recording) = &running.recording else { return Ok(()) };
        let (track, repeat) = (recording.track, running.map.repeat.clone());
        let is_loop = repeat.is_some();
        let place = self.place(recording.from, repeat);
        let Some(typed) = self.typed_notes(track) else { return Ok(()) };
        if !typed.release(pitch, tape, &place) || !is_loop {
            return Ok(());
        }
        let notes = typed.done().to_vec();
        self.session.set_typed(Some((track, notes)));
        self.go_on_playing(place.tempo)
    }

    /// What is recorded from the keyboard right now on this track.
    fn typed_notes(&mut self, track: u32) -> Option<&mut TypedNotes> {
        let recording = self.running.as_mut()?.recording.as_mut()?;
        match &mut recording.what {
            Recorded::Notes(typed) if recording.track == track => Some(typed),
            _ => None,
        }
    }

    fn place(&self, from: i64, repeat: Option<Range<i64>>) -> Place {
        let tempo = self.session.song().tempo;
        Place { from, repeat, tempo, sample_rate: self.sample_rate() }
    }

    fn load_sample(&mut self, track: u32, drum: Drum, path: &Path) -> Result<(), Refused> {
        self.not_while_recording()?;
        self.find_track(track)?;
        let file = self.session.add_sample(path).map_err(Refused::because)?;
        self.change_drums(track, |drums| {
            drums.own.insert(drum, file);
        })?;
        self.play_drum(track, drum, 1.0);
        Ok(())
    }

    /// The change gets the notes of the track, and the last beat that a note can have.
    fn change_notes(
        &mut self,
        track: u32,
        change: impl FnOnce(&[Note], Beats) -> Result<Vec<Note>, Refused>,
    ) -> Result<(), Refused> {
        self.not_while_recording()?;
        let song = self.session.song();
        let found = song.track(track).ok_or_else(no_such_track)?;
        if found.drums.is_some() {
            return Err(Refused("A drum track has patterns and no MIDI notes.".into()));
        }
        // An imported song can be longer than what somebody would write.
        let end = Beats(self.session.end().0.max(edit::end_of_last_bar().0));
        let notes = change(&found.notes, end)?;
        if *notes == *found.notes {
            return Ok(());
        }
        let song = song.with_notes(track, notes, found.program);
        self.change_song(song.ok_or_else(no_such_track)?)
    }

    fn change_drums(
        &mut self,
        track: u32,
        change: impl FnOnce(&mut bonebox_project::Drums),
    ) -> Result<(), Refused> {
        self.not_while_recording()?;
        let song = self.session.song().with_changed_drums(track, change);
        self.change_song(song.ok_or_else(|| Refused("This isn't a drum track.".into()))?)
    }

    fn remove_track(&mut self, track: u32) -> Result<(), Refused> {
        self.not_while_recording()?;
        self.find_track(track)?;
        let song = self.session.song().without_track(track);
        self.change_song(
            song.ok_or_else(|| Refused("A song needs at least one track to record on.".into()))?,
        )
    }

    fn choose_track(&mut self, track: u32) -> Result<(), Refused> {
        self.not_while_recording()?;
        self.find_track(track)?;
        self.active_track = track;
        let is_recorded =
            self.session.song().track(track).is_some_and(|track| track.instrument.is_recorded());
        if is_recorded && track != self.live_track {
            // It was played on the old track, so it has to be kept there.
            if let Some(deck) = self.player.as_ref().map(|player| player.deck())
                && let Some(tape) = deck.phrase()
            {
                self.earlier_phrase = Some(Phrase { track: self.live_track, tape });
                deck.end_phrase();
            }
            self.live_track = track;
        }
        if self.tuner.is_some() {
            // A voice and drums have no strings, and then the tuner closes.
            self.tuner = self.new_tuner().ok();
        }
        self.apply_settings();
        self.warm_up();
        Ok(())
    }

    fn find_track(&self, track: u32) -> Result<(), Refused> {
        let found = self.session.song().track(track);
        found.map(|_| ()).ok_or_else(no_such_track)
    }

    fn change_settings(
        &mut self,
        track: u32,
        change: impl FnOnce(&mut Settings),
    ) -> Result<(), Refused> {
        self.slide_settings(track, None, change)
    }

    fn slide_settings(
        &mut self,
        track: u32,
        slider: Option<Slider>,
        change: impl FnOnce(&mut Settings),
    ) -> Result<(), Refused> {
        self.find_track(track)?;
        let mut settings = self.session.settings(track);
        change(&mut settings);
        self.session.set(track, settings, slider, self.clock.now());
        self.settings_changed = Some(self.clock.now());
        self.apply_settings();
        Ok(())
    }

    fn add_effect(&mut self, track: u32, kind: EffectKind) -> Result<(), Refused> {
        self.not_while_recording()?;
        let now = self.session.song().track(track).ok_or_else(no_such_track)?;
        if now.effects.len() >= MOST_EFFECTS {
            return Err(Refused(format!("A track has room for {MOST_EFFECTS} effects.")));
        }
        if kind == EffectKind::Amp {
            self.has_room_for(track, now.amp)?;
        }
        let song = self.session.song().with_effect(track, kind);
        let (song, _) = song.ok_or_else(|| Refused("This track already has an amp.".into()))?;
        self.change_song(song)
    }

    /// The Boneshaker takes so much time that the sound would crack with too many of them.
    fn has_room_for(&self, track: u32, amp: AmpModel) -> Result<(), Refused> {
        let others = self.session.song().tracks.iter().filter(|other| other.id != track);
        if amp == AmpModel::Boneshaker1
            && others.filter(|other| uses_boneshaker(other)).count() >= MOST_BONESHAKERS
        {
            return Err(Refused(format!(
                "Only {MOST_BONESHAKERS} tracks can use the Boneshaker at once."
            )));
        }
        Ok(())
    }

    fn change_effect(
        &mut self,
        track: u32,
        effect: u32,
        slider: Option<Slider>,
        change: impl FnOnce(&mut Effect),
    ) -> Result<(), Refused> {
        let song = self.session.song().with_changed_effect(track, effect, change);
        self.session.set_effect(song.ok_or_else(no_such_effect)?, slider, self.clock.now());
        self.settings_changed = Some(self.clock.now());
        self.apply_settings();
        Ok(())
    }

    /// Tells the engine how everything should sound now.
    fn apply_settings(&mut self) {
        let Some(player) = &mut self.player else { return };
        let deck = player.deck_mut();
        let song = Arc::clone(self.session.song());
        let any_solo = song.tracks.iter().any(|track| self.session.settings(track.id).solo);
        let mut boneshakers = 0;
        for (index, track) in song.tracks.iter().enumerate() {
            let settings = self.session.settings(track.id);
            let is_heard = !settings.muted && (settings.solo || !any_solo);
            let mut chain = player::chain(track, &settings, is_heard);
            if self.focused.is_some_and(|focused| focused != track.id) {
                chain.volume *= STEP_BACK;
            }
            boneshakers += usize::from(uses_boneshaker(track));
            if uses_boneshaker(track) && boneshakers > MOST_BONESHAKERS {
                // Only a song that was changed outside of the app gets here.
                let simple = Track { amp: AmpModel::Guitar2, ..track.clone() };
                chain.devices = player::chain(&simple, &settings, is_heard).devices;
            }
            deck.set_track(index, &chain);
            if track.id == self.live_track {
                let hears_yourself = settings.monitoring && self.tuner.is_none();
                deck.set_live(&player::chain(track, &settings, hears_yourself));
                deck.set_input(player::input(settings.input));
            }
        }
    }

    fn start_export(
        &mut self,
        what: ExportWhat,
        format: Format,
        path: PathBuf,
    ) -> Result<(), Refused> {
        self.not_while_recording()?;
        if self.export.as_ref().is_some_and(Export::is_running) {
            return Err(Refused("One export at a time.".into()));
        }
        if let ExportWhat::Track { id } = what {
            self.find_track(id)?;
        }
        let rate = self.sample_rate();
        let sources = self.sources(rate);
        self.export = Some(Export::start(self.session.name(), sources, rate, what, format, path)?);
        Ok(())
    }

    /// Every track with what makes its sound now.
    fn sources(&mut self, rate: f64) -> Vec<Source> {
        let parts = self.session.parts(rate, None);
        let tracks = self.track_statuses();
        let any_solo = tracks.iter().any(|track| track.settings.solo);
        let song = Arc::clone(self.session.song());
        let source = |(track, parts): (&Track, _)| {
            let settings = self.session.settings(track.id);
            Source {
                id: track.id,
                name: track.name.clone(),
                parts,
                // Muted tracks aren't in the song, but on their own they have to sound.
                chain: player::chain(track, &settings, true),
                is_in_song: !settings.muted && (settings.solo || !any_solo),
            }
        };
        song.tracks.iter().zip(parts).map(source).collect()
    }

    fn track_statuses(&self) -> Vec<TrackStatus> {
        let tracks = self.session.song().tracks.iter().map(|track| TrackStatus {
            id: track.id,
            name: track.name.clone(),
            instrument: track.instrument,
            amp: track.amp,
            amps: amps_for(track),
            effects: track.effects.iter().map(|effect| view_effect(track, effect)).collect(),
            has_notes: !track.notes.is_empty(),
            program: track.program.unwrap_or(track.instrument.program()),
            can_tune: !track.instrument.tunings().is_empty(),
            settings: self.session.settings(track.id),
        });
        tracks.collect()
    }

    /// Undo can take away the track that you are on.
    fn after_song_changed(&mut self) {
        let song = self.session.song();
        self.focused = self.focused.filter(|track| song.track(*track).is_some());
        if song.track(self.live_track).is_none() {
            self.live_track = first_recorded(song);
        }
        if song.track(self.active_track).is_none() {
            self.active_track = song.tracks[song.tracks.len() - 1].id;
            self.tuner = None;
        }
        self.apply_settings();
        self.warm_up();
    }

    fn warm_up(&mut self) {
        // Without the audio interface, nobody knows the sample rate yet.
        if self.player.is_some() && self.running.is_none() {
            let rate = self.sample_rate();
            self.session.warm_up(rate);
            let song = self.session.song();
            if let Some(track) = song.track(self.active_track)
                && track.instrument == Instrument::Keys
            {
                self.keyboard.warm_up(track.program.unwrap_or(track.instrument.program()), rate);
            }
        }
    }

    /// If the song plays, it goes on from there.
    fn go_to(&mut self, bar: u32) -> Result<(), Refused> {
        self.not_while_recording()?;
        let was_playing = self.running.is_some();
        self.stop()?;
        self.playhead = bar;
        if was_playing { self.play() } else { Ok(()) }
    }

    /// The song goes on playing, because a marker makes no sound.
    fn toggle_marker(&mut self) -> Result<(), Refused> {
        self.not_while_recording()?;
        let bar = self.bar_you_hear().unwrap_or(self.playhead);
        let song = self.session.song().with_marker_toggled(bar_start(bar));
        let song = song.ok_or_else(|| Refused("A song has 20 sections at most.".into()))?;
        self.session.change(song).map_err(Refused::because)
    }

    fn set_lyrics(&mut self, track: u32, text: &str) -> Result<(), Refused> {
        if text.lines().count() > Lyrics::MOST_LINES {
            return Err(Refused(format!("Lyrics have {} lines at most.", Lyrics::MOST_LINES)));
        }
        let lyrics = self.singer(track)?.lyrics.with_text(text);
        self.change_lyrics(track, lyrics)
    }

    fn start_lyric(&mut self, track: u32, line: usize) -> Result<(), Refused> {
        let at = self.beat_you_hear().unwrap_or_else(|| bar_start(self.playhead));
        self.put_word(track, line, 0, Some(at))
    }

    fn move_word(
        &mut self,
        track: u32,
        line: usize,
        word: usize,
        notes: i32,
    ) -> Result<(), Refused> {
        let singer = self.singer(track)?;
        let places = lyric_places(self.session.song(), singer);
        let place = places.get(line).and_then(|line| line.words.get(word)?.sung);
        let no_notes = || Refused("This word has no note yet.".to_owned());
        let (start, _) = place.ok_or_else(no_notes)?;
        let mut starts: Vec<Beats> = singer.notes.iter().map(|note| note.at).collect();
        starts.sort_by(|a, b| a.0.total_cmp(&b.0));
        starts.dedup_by(|a, b| a.0 - b.0 < SAME_CHORD);
        let now = starts.iter().rposition(|at| at.0 <= start.0 + SAME_CHORD).unwrap_or(0);
        let next = now.checked_add_signed(notes as isize).and_then(|index| starts.get(index));
        let no_more = || Refused("There is no other note there.".to_owned());
        let next = *next.ok_or_else(no_more)?;
        self.put_word(track, line, word, Some(next))
    }

    fn put_word(
        &mut self,
        track: u32,
        line: usize,
        word: usize,
        at: Option<Beats>,
    ) -> Result<(), Refused> {
        let lyrics = self.singer(track)?.lyrics.with_word_at(line, word, at);
        let lyrics = lyrics.ok_or_else(|| Refused("Nobody sings this.".to_owned()))?;
        self.change_lyrics(track, lyrics)
    }

    fn singer(&self, track: u32) -> Result<&Track, Refused> {
        singer(self.session.song(), track)
    }

    /// The sound stays the same, so the song just plays on.
    fn change_lyrics(&mut self, track: u32, lyrics: Lyrics) -> Result<(), Refused> {
        self.not_while_recording()?;
        if lyrics == self.singer(track)?.lyrics {
            return Ok(());
        }
        let song = self.session.song().with_lyrics(track, lyrics).ok_or_else(no_such_track)?;
        self.session.change(song).map_err(Refused::because)
    }

    /// The lyrics of a track for an AI.
    ///
    /// # Errors
    ///
    /// Fails if this isn't a voice track.
    pub fn lyrics(&self, track: u32) -> Result<LyricsOverview, Refused> {
        let singer = self.singer(track)?;
        Ok(LyricsOverview::of(&singer.lyrics, lyric_places(self.session.song(), singer)))
    }

    fn go_to_marker(&mut self, number: u8) -> Result<(), Refused> {
        let mut markers = self.session.song().markers.iter();
        let marker = markers.find(|marker| marker.number == number);
        let start = marker.ok_or_else(|| missing_marker(number))?.start;
        self.go_to(bar_at(start))
    }

    /// The engine is always a little ahead, because the sound takes a while to your ears.
    fn position_you_hear(&self) -> Option<i64> {
        let map = &self.running.as_ref()?.map;
        let player = self.player.as_ref()?;
        let deck = player.deck();
        let output_ms = player.delay().map_or(0.0, |delay| delay.output_ms);
        #[expect(clippy::cast_possible_truncation, reason = "a short time")]
        let on_the_way = (output_ms / 1_000.0 * deck.sample_rate()).round() as i64;
        let position = deck.position()? - on_the_way;
        let elapsed = deck.tape().end().saturating_sub(map.tape_start).cast_signed();
        match &map.repeat {
            Some(repeat) if position < repeat.start && elapsed >= repeat.end - map.from => {
                Some(position + repeat.end - repeat.start)
            }
            _ => Some(position.max(map.from)),
        }
    }

    fn bar_you_hear(&self) -> Option<u32> {
        self.beat_you_hear().map(bar_at)
    }

    fn beat_you_hear(&self) -> Option<Beats> {
        let position = self.position_you_hear()?;
        Some(self.session.song().tempo.to_beats(position, self.sample_rate()))
    }

    fn set_tuner(&mut self, on: bool) -> Result<(), Refused> {
        self.tuner = if on {
            self.not_while_recording()?;
            let tuner = self.new_tuner()?;
            self.stop()?;
            self.connect()?;
            self.needs_interface()?;
            Some(tuner)
        } else {
            None
        };
        self.apply_settings();
        Ok(())
    }

    fn new_tuner(&self) -> Result<Tuner, Refused> {
        let track = self.session.song().track(self.active_track);
        let instrument = track.map_or(Instrument::Voice, |track| track.instrument);
        Tuner::new(instrument, self.session.settings(self.active_track).tuning)
            .ok_or_else(|| Refused("This track has no tuner.".into()))
    }

    fn set_tuning(&mut self, track: u32, tuning: Tuning) -> Result<(), Refused> {
        let instrument = self.session.song().track(track).map(|track| track.instrument);
        if instrument.is_some_and(|instrument| !instrument.tunings().contains(&tuning)) {
            return Err(Refused("This instrument doesn't have that tuning.".into()));
        }
        self.change_settings(track, |settings| settings.tuning = tuning)?;
        self.tune_again()
    }

    fn tune_again(&mut self) -> Result<(), Refused> {
        if self.tuner.is_some() {
            self.tuner = Some(self.new_tuner()?);
        }
        Ok(())
    }

    fn listen_to_strings(&mut self) {
        let (Some(tuner), Some(player)) = (&mut self.tuner, &self.player) else { return };
        let deck = player.deck();
        tuner.hear(bonebox_engine::pitch(&deck.tape(), deck.sample_rate()), self.clock.now());
    }

    fn set_loop(&mut self, bars: Option<u32>) -> Result<(), Refused> {
        self.not_while_recording()?;
        if bars.is_some_and(|bars| !(1..=64).contains(&bars)) {
            return Err(Refused("A loop has 1 to 64 bars.".into()));
        }
        self.stop()?;
        self.loop_bars = bars;
        Ok(())
    }

    fn set_tempo(&mut self, value: f64) -> Result<(), Refused> {
        self.not_while_recording()?;
        let tempo = Tempo(in_tempo_range(value)?);
        self.change_song(self.session.song().with_tempo(tempo))
    }

    fn step(&mut self, step: fn(&mut History) -> bool, nothing: &str) -> Result<(), Refused> {
        self.not_while_recording()?;
        let tempo = self.session.song().tempo;
        let tuning = self.session.settings(self.active_track).tuning;
        if !self.session.step(step).map_err(Refused::because)? {
            return Err(Refused(nothing.to_owned()));
        }
        self.after_song_changed();
        if self.session.settings(self.active_track).tuning != tuning {
            self.tune_again()?;
        }
        self.go_on_playing(tempo)
    }

    fn edit_song(&mut self, changes: &[Change]) -> Result<(), Refused> {
        self.not_while_recording()?;
        let draft = Draft::new(&self.session, changes)?;
        if draft.song == **self.session.song() && draft.settings == self.session.all_settings() {
            return Ok(());
        }
        let tempo = self.session.song().tempo;
        let tuning = self.session.settings(self.active_track).tuning;
        self.session.change_with_settings(draft.song, draft.settings).map_err(Refused::because)?;
        self.ai_edit = Some(AiEdit {
            text: edit::describe(self.session.song(), changes),
            at: self.clock.now(),
            state: self.session.history().state(),
        });
        self.after_song_changed();
        if self.session.settings(self.active_track).tuning != tuning {
            self.tune_again()?;
        }
        self.go_on_playing(tempo)
    }

    fn fresh_ai_edit(&self) -> Option<String> {
        let edit = self.ai_edit.as_ref()?;
        let is_fresh = self.clock.now() - edit.at < SHOW_AI_EDIT;
        let is_last = edit.state == self.session.history().state();
        (is_fresh && is_last).then(|| edit.text.clone())
    }

    fn change_song(&mut self, song: Song) -> Result<(), Refused> {
        let tempo = self.session.song().tempo;
        self.session.change(song).map_err(Refused::because)?;
        self.after_song_changed();
        self.go_on_playing(tempo)
    }

    /// Lets a change be heard right away if the song plays.
    fn go_on_playing(&mut self, old_tempo: Tempo) -> Result<(), Refused> {
        let Some(running) = &self.running else { return Ok(()) };
        if self.session.song().tempo != old_tempo {
            // All bars are somewhere else now.
            return self.play();
        }
        let (from, repeat) = (running.map.from, running.map.repeat.clone());
        let rate = self.sample_rate();
        let tracks = self.session.parts(rate, None);
        let frames_per_beat = old_tempo.frames_per_beat(rate);
        let roll = Roll { from, count_in_until: from, repeat, frames_per_beat, tracks };
        self.player.as_mut().ok_or_else(not_connected)?.deck_mut().exchange(roll);
        Ok(())
    }

    fn stop_if_disconnected(&mut self) {
        let problem = match self.player.as_ref().map(|player| player.connection()) {
            None | Some(Connection::Working) => return,
            Some(Connection::DeviceGone) => {
                "An audio device was unplugged. Plug it in and connect again."
            }
            Some(Connection::InterfacePluggedIn) => {
                // It would interrupt the song, so it can wait until that is over.
                if self.running.is_none()
                    && let Err(refused) = self.connect()
                {
                    self.problem = Some(refused.to_string());
                }
                return;
            }
            // Going on by itself could be painfully loud in new headphones.
            Some(Connection::OutputChanged) => {
                "The sound output changed. Check the volume and connect again."
            }
        };
        self.problem = Some(problem.to_owned());
        if let Some(running) = self.running.take() {
            let end = self.player.as_ref().map_or(0, |player| player.deck().tape().end());
            self.halt();
            if let Err(refused) = self.finish(running, end) {
                self.problem = Some(refused.to_string());
            }
        }
        self.player = None;
    }

    /// Stops at the end of the bar with the last note or recording. A loop and a recording go
    /// on, and so does a song that you started behind its end, to play to the metronome.
    fn stop_at_the_end(&mut self) {
        let Some(Running { map, recording: None }) = &self.running else { return };
        let last_bar = (self.session.end().0 / Beats::PER_BAR.0 - 0.01).ceil();
        let end = self.frames(Beats(last_bar * Beats::PER_BAR.0));
        let position = self.player.as_ref().and_then(|player| player.deck().position());
        let is_over = map.repeat.is_none()
            && map.from < end
            && position.is_some_and(|position| position >= end);
        if is_over && let Err(refused) = self.stop() {
            self.problem = Some(refused.to_string());
        }
    }

    fn save_settings_when_settled(&mut self) {
        let now = self.clock.now();
        let settled = self.settings_changed.is_some_and(|at| now - at > SAVE_SETTINGS_AFTER);
        if settled && !self.session.is_saved() {
            self.settings_changed = None;
            if let Err(error) = self.session.save() {
                self.problem = Some(error.to_string());
            }
        }
    }

    fn is_recording(&self) -> bool {
        self.running.as_ref().is_some_and(|running| running.recording.is_some())
    }

    fn not_while_recording(&self) -> Result<(), Refused> {
        if self.is_recording() {
            Err(Refused("This has to wait until the recording is done.".into()))
        } else {
            Ok(())
        }
    }

    fn playing(&self) -> Result<&dyn Player, Refused> {
        self.player.as_deref().ok_or_else(not_connected)
    }

    fn tell_player(&self, tell: impl Fn(&dyn Player)) {
        if let Some(player) = &self.player {
            tell(&**player);
        }
    }

    fn sample_rate(&self) -> f64 {
        let connected = self.player.as_ref().map(|player| player.deck().sample_rate());
        connected.or(self.session.song().sample_rate).unwrap_or(48_000.0)
    }

    fn frames(&self, beats: Beats) -> i64 {
        self.session.song().tempo.to_frames(beats, self.sample_rate())
    }
}

impl<C: Clock> Drop for Studio<C> {
    fn drop(&mut self) {
        // Nobody is left to tell about a problem. The recording itself is on
        // disk already.
        let _ = self.stop();
        let _ = self.session.save();
    }
}

/// Drums start with a beat under the whole song. Returns the id of the track too.
pub(crate) fn with_new_track(
    song: &Song,
    instrument: Instrument,
    end: Beats,
) -> Result<(Song, u32), Refused> {
    if song.tracks.len() >= MAX_TRACKS {
        return Err(Refused(format!("A song has {MAX_TRACKS} tracks at most.")));
    }
    let (mut song, track) = song.with_track(instrument);
    if instrument == Instrument::Drums {
        let bars = bar_at(end + Beats(Beats::PER_BAR.0 - 0.01)).max(4);
        let with_beat = song.with_groove(track, Beats(0.0), bars, Style::Rock.pattern());
        song = with_beat.map_or(song, |(song, _)| song);
    }
    Ok((song, track))
}

pub(crate) fn uses_boneshaker(track: &Track) -> bool {
    track.amp == AmpModel::Boneshaker1 && track.effects.iter().any(|e| e.kind == EffectKind::Amp)
}

/// The amps to choose from, with the old one that a track may still have.
fn amps_for(track: &Track) -> Vec<AmpModel> {
    let mut amps = AmpModel::choices(track.instrument);
    if !amps.contains(&track.amp) {
        amps.insert(0, track.amp);
    }
    amps
}

fn view_effect(track: &Track, effect: &Effect) -> EffectStatus {
    // The other amps have no knobs for the tone.
    let has_knobs = effect.kind != EffectKind::Amp || track.amp == AmpModel::Boneshaker1;
    let knobs = effect.named_knobs().filter(|_| has_knobs);
    EffectStatus {
        id: effect.id,
        kind: effect.kind,
        is_on: effect.is_on,
        knobs: knobs.map(|(name, value)| KnobStatus { name, value }).collect(),
    }
}

pub(crate) fn no_such_pattern() -> Refused {
    Refused("This pattern doesn't exist.".into())
}

pub(crate) fn in_pattern_bars(bars: u32) -> Result<u32, Refused> {
    if (1..=Pattern::MOST_BARS).contains(&bars) {
        Ok(bars)
    } else {
        Err(Refused("The beat of a pattern has 1 or 2 bars.".into()))
    }
}

pub(crate) fn in_pattern(bars: u32, hit: Hit) -> Result<(), Refused> {
    if !(0.0..bar_start(bars).0).contains(&hit.at.0) {
        return Err(Refused(format!("The beat of this pattern has {bars} bars.")));
    }
    if !(0.0..=1.0).contains(&hit.strength) {
        return Err(Refused("The strength goes from 0 to 1.".into()));
    }
    Ok(())
}

/// The track, if somebody sings on it. Another instrument keeps the lyrics that it has.
pub(crate) fn singer(song: &Song, track: u32) -> Result<&Track, Refused> {
    let found = song.track(track).ok_or_else(no_such_track)?;
    if found.instrument == Instrument::Voice || !found.lyrics.lines.is_empty() {
        return Ok(found);
    }
    Err(Refused("Only a voice track has lyrics.".into()))
}

pub(crate) fn no_such_effect() -> Refused {
    Refused("This effect doesn't exist.".into())
}

pub(crate) fn no_such_track() -> Refused {
    Refused("This track doesn't exist.".into())
}

pub(crate) fn missing_marker(number: u8) -> Refused {
    Refused(format!("There is no section {number} yet. Press M to add one."))
}

pub(crate) fn bar_start(bar: u32) -> Beats {
    Beats(f64::from(bar) * Beats::PER_BAR.0)
}

/// There is always one.
fn first_recorded(song: &Song) -> u32 {
    let recorded = song.tracks.iter().find(|track| track.instrument.is_recorded());
    recorded.map_or(song.tracks[0].id, |track| track.id)
}

pub(crate) fn in_bars(bars: u32) -> Result<u32, Refused> {
    if (1..=256).contains(&bars) {
        Ok(bars)
    } else {
        Err(Refused("A pattern repeats for 1 to 256 bars.".into()))
    }
}

pub(crate) fn bar_at(beats: Beats) -> u32 {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "never negative")]
    let bar = (beats.0 / Beats::PER_BAR.0).max(0.0) as u32;
    bar
}

fn not_connected() -> Refused {
    Refused("The audio interface isn't connected.".into())
}

pub(crate) fn in_range(name: &str, value: f32) -> Result<f32, Refused> {
    if (0.0..=10.0).contains(&value) {
        Ok(value)
    } else {
        Err(Refused(format!("{name} goes from 0 to 10, but got {value}.")))
    }
}

pub(crate) fn in_tempo_range(value: f64) -> Result<f64, Refused> {
    if (40.0..=240.0).contains(&value) {
        Ok(value)
    } else {
        Err(Refused(format!("The tempo goes from 40 to 240, but got {value}.")))
    }
}

#[cfg(test)]
mod tests;
