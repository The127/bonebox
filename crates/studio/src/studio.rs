use std::path::PathBuf;
use std::time::{Duration, Instant};

use bonebox_engine::{Connection, Engine, Roll};
use bonebox_project::{Beats, History, Sound, Tempo};

use crate::passes::{Pass, RollMap};
use crate::player::Player;
use crate::session::Session;
use crate::writer::Writer;
use crate::{Activity, Command, Note, Refused, Socket, SongView, Status};

const SAVE_SOUND_AFTER: Duration = Duration::from_secs(1);
const START_PATIENCE: Duration = Duration::from_millis(500);
/// A pass shorter than this is only the moment until you hit the key.
const SHORTEST_PASS: Beats = Beats(1.0);

type StartPlayer = Box<dyn Fn(Sound, Socket) -> Result<Box<dyn Player>, String> + Send>;

/// The app without its window.
pub struct Studio {
    session: Session,
    start_player: StartPlayer,
    player: Option<Box<dyn Player>>,
    running: Option<Running>,
    input: Socket,
    click: bool,
    playhead: u32,
    loop_bars: Option<u32>,
    tuner: bool,
    sound_changed: Option<Instant>,
    problem: Option<String>,
}

/// The song while it plays or records.
struct Running {
    map: RollMap,
    recording: Option<Recording>,
}

struct Recording {
    name: String,
    writer: Writer,
    /// The song position after the count-in.
    from: i64,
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
            Box::new(|sound, input| {
                let engine = Engine::start(input.into(), sound.gain / 10.0, sound.volume / 10.0);
                match engine {
                    Ok(engine) => Ok(Box::new(engine)),
                    Err(error) => Err(error.to_string()),
                }
            }),
        )
    }

    fn with_player(library: PathBuf, start_player: StartPlayer) -> Result<Self, Refused> {
        Ok(Self {
            session: Session::open(library).map_err(Refused::because)?,
            start_player,
            player: None,
            running: None,
            input: Socket::One,
            click: true,
            playhead: 0,
            loop_bars: None,
            tuner: false,
            sound_changed: None,
            problem: None,
        })
    }

    /// Does what the command says.
    ///
    /// # Errors
    ///
    /// Refuses a command that isn't possible right now, and says why.
    pub fn execute(&mut self, command: Command) -> Result<(), Refused> {
        self.problem = None;
        let result = self.run(command);
        if let Err(refused) = &result {
            self.problem = Some(refused.to_string());
        }
        result
    }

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
            Command::Keep => self.keep(),
            Command::SetPlayhead { bar } => self.go_to(bar),
            Command::ToggleMarker => self.toggle_marker(),
            Command::GoToMarker { number } => self.go_to_marker(number),
            Command::SetLoop { bars } => self.set_loop(bars),
            Command::SetTempo { value } => self.set_tempo(value),
            Command::SetClick { on } => {
                self.click = on;
                self.tell_player(|player| player.deck().set_click(on));
                Ok(())
            }
            Command::SetTuner { on } => self.set_tuner(on),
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
            Command::Undo => self.step(History::undo, "There is nothing to undo."),
            Command::Redo => self.step(History::redo, "There is nothing to redo."),
            Command::NewSong => {
                self.stop()?;
                self.playhead = 0;
                self.session.start_new_song().map_err(Refused::because)
            }
            Command::SetGain { value } => {
                self.session.sound.gain = in_range("Gain", value)?;
                self.sound_changed = Some(Instant::now());
                self.tell_player(|player| player.deck().set_gain(value / 10.0));
                Ok(())
            }
            Command::SetVolume { value } => {
                self.session.sound.volume = in_range("Volume", value)?;
                self.sound_changed = Some(Instant::now());
                let volume = self.heard_volume();
                self.tell_player(|player| player.deck().set_volume(volume));
                Ok(())
            }
            Command::SetInput { input } => {
                self.not_while_recording()?;
                self.input = input;
                self.tell_player(|player| player.deck().set_input(input.into()));
                Ok(())
            }
        }
    }

    /// Tells what the app is doing. Call it regularly, because it also notices
    /// when a device is gone and saves the sound after you changed it.
    pub fn status(&mut self) -> Status {
        self.stop_if_disconnected();
        self.save_sound_when_settled();

        let song = self.session.song();
        let position = self.player.as_ref().and_then(|player| player.deck().position());
        let beat = match (&self.running, position) {
            (Some(_), Some(position)) => song.tempo.to_beats(position, self.sample_rate()).0,
            _ => bar_start(self.playhead).0,
        };
        Status {
            song: self.session.name(),
            revision: self.session.revision(),
            activity: self.activity(position),
            beat,
            playhead_bar: self.playhead,
            loop_bars: self.loop_bars,
            tempo: song.tempo.0,
            click: self.click,
            keepable_seconds: self.keepable_seconds(),
            can_undo: self.session.history().can_undo(),
            can_redo: self.session.history().can_redo(),
            gain: self.session.sound.gain,
            volume: self.session.sound.volume,
            input: self.input,
            tuner: self.tuner,
            note: self.note(),
            connected: self.player.as_ref().map(|player| player.describe()),
            problem: self.problem.clone(),
        }
    }

    /// What is in the song. It's bigger than the status, so only ask when the
    /// revision changed.
    #[must_use]
    pub fn song(&self) -> SongView {
        self.session.view()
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
        self.stop_if_disconnected();
        if self.player.is_some() {
            return Ok(());
        }
        let player = (self.start_player)(self.session.sound, self.input).map_err(Refused)?;
        let rate = player.deck().sample_rate();
        if let Some(song_rate) = self.session.song().sample_rate
            && (song_rate - rate).abs() > 1.0
        {
            return Err(Refused(format!(
                "This song was recorded at {song_rate} Hz, but the audio interface runs at \
                 {rate} Hz. Change it in the Audio MIDI Setup app."
            )));
        }
        player.deck().set_click(self.click);
        player.deck().set_volume(self.heard_volume());
        self.player = Some(player);
        Ok(())
    }

    fn play(&mut self) -> Result<(), Refused> {
        self.stop()?;
        self.set_tuner(false)?;
        let from = self.frames(bar_start(self.playhead));
        let parts = self.session.parts(self.sample_rate());
        let map = self.roll(from, from, parts)?;
        self.running = Some(Running { map, recording: None });
        Ok(())
    }

    fn record(&mut self) -> Result<(), Refused> {
        self.stop()?;
        self.set_tuner(false)?;
        self.connect()?;
        let from = self.frames(bar_start(self.playhead));
        let count_in = self.frames(Beats::PER_BAR);
        // The old takes are silent, because the new one takes their place.
        let map = self.roll(from - count_in, from, Vec::new())?;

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
        let writer = Writer::start(tape, map.tape_at(from), file);
        self.running = Some(Running { map, recording: Some(Recording { name, writer, from }) });
        Ok(())
    }

    /// Starts the transport and waits until the audio thread did it.
    fn roll(
        &mut self,
        from: i64,
        count_in_until: i64,
        parts: Vec<bonebox_engine::Part>,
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
            parts,
        });

        let asked = Instant::now();
        while asked.elapsed() < START_PATIENCE {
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
            std::thread::sleep(Duration::from_millis(1));
        }
        self.halt();
        Err(Refused("The audio interface doesn't answer. Unplug it and plug it in again.".into()))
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
        let Some(recording) = running.recording else { return Ok(()) };
        if let Some(player) = &self.player {
            // It's in a take already, so there is nothing left to keep.
            player.deck().end_phrase();
        }
        let rate = self.sample_rate();
        let first = recording.writer.first();
        let written = recording.writer.finish(end);
        let problem = written.problem.as_ref().map(ToString::to_string);
        let range = first..first + written.samples.len() as u64;
        let passes = self.long_enough(running.map.passes(range, recording.from));
        if !passes.is_empty() {
            self.session
                .add_recording(&recording.name, written, &passes, rate)
                .map_err(Refused::because)?;
        }
        problem.map_or(Ok(()), |problem| Err(Refused(problem)))
    }

    fn long_enough(&self, mut passes: Vec<Pass>) -> Vec<Pass> {
        let shortest = self.frames(SHORTEST_PASS).unsigned_abs();
        passes.retain(|pass| pass.tape.end - pass.tape.start >= shortest);
        passes
    }

    fn keep(&mut self) -> Result<(), Refused> {
        self.not_while_recording()?;
        let nothing = || Refused("There is nothing to keep yet. Play something first.".into());
        let player = self.player.as_ref().ok_or_else(nothing)?;
        let phrase = player.deck().phrase().ok_or_else(nothing)?;
        let rate = self.sample_rate();

        let (name, file) = self.session.new_recording(rate).map_err(Refused::because)?;
        let written = Writer::start(player.deck().tape(), phrase.start, file).finish(phrase.end);
        if let Some(problem) = written.problem {
            return Err(Refused::because(problem));
        }
        player.deck().end_phrase();

        let played_along = self.running.as_ref().map(|running| &running.map);
        let passes = match played_along.filter(|map| phrase.start >= map.tape_start) {
            Some(map) => map.passes(phrase, i64::MIN / 2),
            None => vec![Pass { tape: phrase, start: self.frames(bar_start(self.playhead)) }],
        };
        self.session.add_recording(&name, written, &passes, rate).map_err(Refused::because)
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
        let song = song.ok_or_else(|| Refused("All 20 markers are used.".into()))?;
        self.session.change(song).map_err(Refused::because)
    }

    fn go_to_marker(&mut self, number: u8) -> Result<(), Refused> {
        let marker = self.session.song().markers.iter().find(|m| m.number == number).copied();
        let missing = || Refused(format!("There is no marker {number} yet. Press M to set one."));
        self.go_to(bar_at(marker.ok_or_else(missing)?.start))
    }

    fn bar_you_hear(&self) -> Option<u32> {
        let position = self.player.as_ref()?.deck().position()?;
        self.running.as_ref()?;
        Some(bar_at(self.session.song().tempo.to_beats(position, self.sample_rate())))
    }

    fn set_tuner(&mut self, on: bool) -> Result<(), Refused> {
        if on {
            self.stop()?;
            self.connect()?;
        }
        self.tuner = on;
        let volume = self.heard_volume();
        self.tell_player(|player| player.deck().set_volume(volume));
        Ok(())
    }

    fn note(&self) -> Option<Note> {
        let deck = self.player.as_ref().filter(|_| self.tuner)?.deck();
        bonebox_engine::pitch(&deck.tape(), deck.sample_rate()).map(Note::closest_to)
    }

    fn heard_volume(&self) -> f32 {
        if self.tuner { 0.0 } else { self.session.sound.volume / 10.0 }
    }

    fn keepable_seconds(&self) -> Option<f64> {
        if self.is_recording() {
            return None;
        }
        let phrase = self.player.as_ref()?.deck().phrase()?;
        #[expect(clippy::cast_precision_loss, reason = "the tape holds a few minutes")]
        let frames = (phrase.end - phrase.start) as f64;
        Some(frames / self.sample_rate())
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
        if !(40.0..=240.0).contains(&value) {
            return Err(Refused(format!("The tempo goes from 40 to 240, but got {value}.")));
        }
        self.change_song(self.session.song().with_tempo(Tempo(value)))
    }

    fn step(&mut self, step: fn(&mut History) -> bool, nothing: &str) -> Result<(), Refused> {
        self.not_while_recording()?;
        self.stop()?;
        match self.session.step(step) {
            Ok(true) => Ok(()),
            Ok(false) => Err(Refused(nothing.to_owned())),
            Err(error) => Err(Refused::because(error)),
        }
    }

    fn change_song(&mut self, song: bonebox_project::Song) -> Result<(), Refused> {
        let was_playing = self.running.is_some();
        self.stop()?;
        self.session.change(song).map_err(Refused::because)?;
        if was_playing { self.play() } else { Ok(()) }
    }

    fn stop_if_disconnected(&mut self) {
        let problem = match self.player.as_ref().map(|player| player.connection()) {
            None | Some(Connection::Working) => return,
            Some(Connection::DeviceGone) => {
                "An audio device was unplugged. Plug it in and connect again."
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

    fn save_sound_when_settled(&mut self) {
        let settled = self.sound_changed.is_some_and(|at| at.elapsed() > SAVE_SOUND_AFTER);
        if settled && !self.session.sound_is_saved() {
            self.sound_changed = None;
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

impl Drop for Studio {
    fn drop(&mut self) {
        // Nobody is left to tell about a problem. The recording itself is on
        // disk already.
        let _ = self.stop();
        let _ = self.session.save();
    }
}

fn bar_start(bar: u32) -> Beats {
    Beats(f64::from(bar) * Beats::PER_BAR.0)
}

fn bar_at(beats: Beats) -> u32 {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "never negative")]
    let bar = (beats.0 / Beats::PER_BAR.0).max(0.0) as u32;
    bar
}

fn not_connected() -> Refused {
    Refused("The audio interface isn't connected.".into())
}

fn in_range(name: &str, value: f32) -> Result<f32, Refused> {
    if (0.0..=10.0).contains(&value) {
        Ok(value)
    } else {
        Err(Refused(format!("{name} goes from 0 to 10, but got {value}.")))
    }
}

#[cfg(test)]
mod tests;
