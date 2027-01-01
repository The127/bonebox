#![expect(clippy::cast_precision_loss, clippy::cast_possible_truncation, reason = "small numbers")]

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use bonebox_engine::{Deck, Processor};
use bonebox_project::Drum;

use super::*;
use crate::{Change, Delay, ExportStatus, Socket};

const RATE: f64 = 48_000.0;
const SPEAKER_RATE: f64 = 44_100.0;
const BLOCK: usize = 64;
/// How many frames later the player hears a sound and plays on it.
const DELAY: usize = 960;

/// What the fake player at the instrument does.
#[derive(Clone, Copy, PartialEq)]
enum Plays {
    Nothing = 0,
    /// Exactly what they hear, like someone who is perfectly in time.
    Along = 1,
    /// A steady tone.
    Tone = 2,
    /// The audio interface was unplugged.
    Unplugged = 3,
}

/// The real engine without devices.
struct FakeRoom {
    deck: Deck,
    plays: Arc<AtomicU8>,
    has_interface: bool,
    interface_is_plugged_in: Arc<AtomicBool>,
}

/// A clock that only goes on while somebody waits, and then the audio goes on with it.
/// A test gives the same result every time, no matter how busy the computer is.
#[derive(Clone)]
struct TestClock {
    start: Instant,
    world: Arc<Mutex<World>>,
    interface_is_plugged_in: Arc<AtomicBool>,
}

struct World {
    now: Duration,
    /// The frames that were played, or skipped while nothing was connected.
    played: u64,
    processor: Option<Processor>,
    air: std::collections::VecDeque<f32>,
    plays: Arc<AtomicU8>,
}

impl TestClock {
    fn new(plays: &Arc<AtomicU8>) -> Self {
        let (air, plays) = (std::collections::VecDeque::new(), Arc::clone(plays));
        let world = World { now: Duration::ZERO, played: 0, processor: None, air, plays };
        Self {
            start: Instant::now(),
            world: Arc::new(Mutex::new(world)),
            interface_is_plugged_in: Arc::new(AtomicBool::new(true)),
        }
    }

    fn open_room(&self, song_rate: Option<f64>) -> FakeRoom {
        let has_interface = self.interface_is_plugged_in.load(Relaxed);
        // Only the speakers of the Mac can change to the rate of a song.
        let rate = if has_interface { RATE } else { song_rate.unwrap_or(SPEAKER_RATE) };
        let (deck, processor) = Deck::new(rate);
        let mut world = self.world.lock().unwrap();
        world.processor = Some(processor);
        world.air = vec![0.0; DELAY].into();
        FakeRoom {
            deck,
            plays: Arc::clone(&world.plays),
            has_interface,
            interface_is_plugged_in: Arc::clone(&self.interface_is_plugged_in),
        }
    }
}

impl Clock for TestClock {
    fn now(&self) -> Instant {
        self.start + self.world.lock().unwrap().now
    }

    fn sleep(&self, time: Duration) {
        let mut world = self.world.lock().unwrap();
        world.now += time;
        while Duration::from_secs(world.played + BLOCK as u64) <= world.now * 48_000 {
            world.play_block();
        }
    }
}

impl World {
    fn play_block(&mut self) {
        let first = self.played;
        self.played += BLOCK as u64;
        let Some(processor) = &mut self.processor else { return };
        let heard: Vec<f32> = self.air.drain(..BLOCK).collect();
        let doing = self.plays.load(Relaxed);
        let input = |f: usize, channel| match doing {
            1 if channel == 0 => heard[f],
            2 if channel == 0 => ((first + f as u64) as f32).sin() * 0.3,
            _ => 0.0,
        };
        let air = &mut self.air;
        processor.process(BLOCK, input, |_, sample| air.push_back(sample));
    }
}

impl Player for FakeRoom {
    fn deck(&self) -> &Deck {
        &self.deck
    }
    fn deck_mut(&mut self) -> &mut Deck {
        &mut self.deck
    }
    fn connection(&self) -> Connection {
        if self.plays.load(Relaxed) == Plays::Unplugged as u8 {
            Connection::DeviceGone
        } else if !self.has_interface && self.interface_is_plugged_in.load(Relaxed) {
            Connection::InterfacePluggedIn
        } else {
            Connection::Working
        }
    }
    fn names(&self) -> (Option<String>, String) {
        (self.has_interface.then(|| "Interface".to_owned()), "Speakers".to_owned())
    }
    fn delay(&self) -> Option<Delay> {
        let total_ms = DELAY as f64 / RATE * 1_000.0;
        Some(Delay { processing_ms: total_ms, hardware_ms: 0.0, total_ms, output_ms: total_ms })
    }
}

struct Room {
    studio: Studio<TestClock>,
    plays: Arc<AtomicU8>,
    library: tempfile::TempDir,
}

impl Room {
    fn new(plays: Plays) -> Self {
        let library = tempfile::tempdir().unwrap();
        let plays = Arc::new(AtomicU8::new(plays as u8));
        let mut studio = open(library.path().to_owned(), &plays);
        let track = studio.active_track;
        studio.execute(Command::SetVolume { track, value: 0.0 }).unwrap();
        studio.execute(Command::SetTempo { value: 240.0 }).unwrap();
        Self { studio, plays, library }
    }

    fn plug_in_interface(&self, is_plugged_in: bool) {
        self.studio.clock.interface_is_plugged_in.store(is_plugged_in, Relaxed);
    }

    fn run(&mut self, commands: &[Command]) {
        for command in commands {
            self.studio.execute(command.clone()).unwrap();
        }
    }

    fn wait_until(&mut self, done: impl Fn(&Status) -> bool) {
        for _ in 0..60_000 {
            if done(&self.studio.status()) {
                return;
            }
            self.studio.clock.sleep(Duration::from_millis(1));
        }
        panic!("nothing happened in a minute");
    }

    fn listen_for(&self, seconds: f64) {
        self.studio.clock.sleep(Duration::from_secs_f64(seconds));
    }

    fn samples(&self, clip: usize, take: usize) -> Vec<f32> {
        let song = self.studio.session.song();
        let take = &song.tracks[0].clips[clip].takes[take];
        let folder = bonebox_project::Folder::by_newest(self.library.path()).unwrap().remove(0);
        let recording = folder.read_recording(&take.recording).unwrap();
        recording[take.first_frame as usize..(take.first_frame + take.frames) as usize].to_vec()
    }
}

fn open(library: PathBuf, plays: &Arc<AtomicU8>) -> Studio<TestClock> {
    let clock = TestClock::new(plays);
    let start = {
        let clock = clock.clone();
        move |rate| -> Result<Box<dyn Player>, String> { Ok(Box::new(clock.open_room(rate))) }
    };
    Studio::with_player(library, clock, Box::new(start)).unwrap()
}

fn first_sound(samples: &[f32]) -> Option<usize> {
    samples.iter().position(|sample| *sample != 0.0)
}

#[test]
fn a_take_played_in_time_starts_exactly_on_the_beat() {
    // arrange
    let mut room = Room::new(Plays::Along);
    room.run(&[Command::SetPlayhead { bar: 2 }]);

    // act
    room.run(&[Command::Record]);
    room.wait_until(|status| status.beat > 10.0);
    room.run(&[Command::Stop]);

    // assert
    let song = room.studio.song();
    assert_eq!(song.tracks[0].clips[0].takes[0].start_beat, 8.0);
    // The very first sample of a click is zero.
    assert_eq!(first_sound(&room.samples(0, 0)), Some(1));
}

#[test]
fn counts_in_before_it_records() {
    // arrange
    let mut room = Room::new(Plays::Nothing);

    // act
    room.run(&[Command::Record]);
    let first = room.studio.status();
    room.wait_until(|status| status.activity == Activity::Recording);

    // assert
    assert_eq!(first.activity, Activity::CountingIn);
    assert!(room.studio.status().beat >= 0.0);
}

#[test]
fn every_pass_of_a_loop_is_a_take() {
    // arrange
    let mut room = Room::new(Plays::Along);
    room.run(&[Command::SetLoop { bars: Some(1) }, Command::Record]);
    room.wait_until(|status| status.activity == Activity::Recording);

    // act
    for _ in 0..2 {
        room.wait_until(|status| status.beat > 3.0);
        room.wait_until(|status| status.beat < 1.0);
    }
    room.run(&[Command::Stop]);

    // assert
    let song = room.studio.song();
    assert_eq!(song.tracks[0].clips.len(), 1);
    let clip = &song.tracks[0].clips[0];
    assert!(clip.takes.len() >= 2);
    assert!(clip.takes[..2].iter().all(|take| (take.beats - 4.0).abs() < 0.001));
    assert_eq!(first_sound(&room.samples(0, 1)), Some(1), "the second pass is in time too");
}

#[test]
fn keeps_what_was_played_without_recording() {
    // arrange
    let mut room = Room::new(Plays::Tone);
    room.run(&[Command::Connect]);
    room.wait_until(|status| status.capturable_seconds.is_some_and(|seconds| seconds > 2.0));

    // act
    room.run(&[Command::Capture]);

    // assert
    assert!(room.studio.song().tracks[0].clips[0].takes[0].beats > 8.0);
    assert!(room.samples(0, 0).iter().any(|sample| *sample != 0.0));
}

#[test]
fn something_kept_while_the_song_played_lands_where_it_was_played() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    room.run(&[Command::Play]);
    room.wait_until(|status| status.beat > 8.0);

    // act
    room.plays.store(Plays::Tone as u8, Relaxed);
    room.wait_until(|status| status.beat > 16.0);
    room.run(&[Command::Capture]);

    // assert
    let start = room.studio.song().tracks[0].clips[0].takes[0].start_beat;
    assert!((6.0..12.0).contains(&start), "it starts at beat {start}");
}

#[test]
fn moving_the_playhead_while_the_song_plays_goes_on_from_there() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    room.run(&[Command::Play]);

    // act
    room.run(&[Command::SetPlayhead { bar: 100 }]);
    let status = room.studio.status();

    // assert
    assert_eq!(status.activity, Activity::Playing);
    assert!(status.beat >= 400.0);
}

#[test]
fn jumps_to_a_marker() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    room.run(&[Command::SetPlayhead { bar: 7 }, Command::ToggleMarker]);
    room.run(&[Command::SetPlayhead { bar: 0 }]);

    // act
    room.run(&[Command::GoToMarker { number: 1 }]);
    let playhead = room.studio.status().playhead_bar;
    let missing = room.studio.execute(Command::GoToMarker { number: 2 });

    // assert
    assert_eq!(playhead, 7);
    assert_eq!(missing, Err(Refused("There is no section 2 yet. Press M to add one.".to_owned())));
}

#[test]
fn the_name_of_a_marker_is_still_there_after_a_restart() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    room.run(&[Command::SetPlayhead { bar: 8 }, Command::ToggleMarker]);

    // act
    room.run(&[Command::NameMarker { number: 1, name: "Chorus".to_owned() }]);
    let missing = room.studio.execute(Command::NameMarker { number: 2, name: "Verse".to_owned() });
    let reopened = open(room.library.path().to_owned(), &room.plays);

    // assert
    assert_eq!(reopened.song().markers[0].name.as_deref(), Some("Chorus"));
    assert_eq!(missing, Err(Refused("There is no section 2 yet. Press M to add one.".to_owned())));
}

#[test]
fn a_marker_set_while_the_song_plays_is_at_the_bar_you_hear() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    room.run(&[Command::SetPlayhead { bar: 100 }, Command::Play]);
    room.wait_until(|status| status.beat > 408.0);

    // act
    room.run(&[Command::ToggleMarker]);
    let status = room.studio.status();

    // assert
    let beat = room.studio.song().markers[0].beat;
    assert!(beat >= 408.0 && beat <= status.beat && beat % 4.0 == 0.0, "it is at beat {beat}");
    assert_eq!(status.activity, Activity::Playing);
}

#[test]
fn undo_takes_a_recording_out_and_redo_brings_it_back() {
    // arrange
    let mut room = Room::new(Plays::Tone);
    room.run(&[Command::Record]);
    room.wait_until(|status| status.beat > 2.0);
    room.run(&[Command::Stop]);

    // act
    room.run(&[Command::Undo]);
    let undone = room.studio.song().tracks[0].clips.len();
    room.run(&[Command::Redo]);

    // assert
    assert_eq!((undone, room.studio.song().tracks[0].clips.len()), (0, 1));
}

#[test]
fn a_song_is_still_there_after_a_restart() {
    // arrange
    let mut room = Room::new(Plays::Tone);
    room.run(&[Command::Record]);
    room.wait_until(|status| status.beat > 2.0);
    room.run(&[Command::Stop]);
    let before = room.studio.song();

    // act
    let reopened = open(room.library.path().to_owned(), &room.plays);

    // assert
    assert_eq!(reopened.song(), before);
    assert!(!before.tracks[0].clips[0].takes[0].missing);
}

#[test]
fn a_crash_in_an_empty_song_leaves_no_second_one_behind() {
    // arrange
    let library = tempfile::tempdir().unwrap();
    let plays = Arc::new(AtomicU8::new(0));

    // act
    std::mem::forget(open(library.path().to_owned(), &plays));
    let mut reopened = open(library.path().to_owned(), &plays);

    // assert
    assert_eq!(reopened.status().song, "Song 1");
}

#[test]
fn unplugging_the_interface_keeps_the_take() {
    // arrange
    let mut room = Room::new(Plays::Tone);
    room.run(&[Command::Record]);
    room.wait_until(|status| status.beat > 4.0);

    // act
    room.plays.store(Plays::Unplugged as u8, Relaxed);
    let status = room.studio.status();

    // assert
    assert_eq!(status.connected, None);
    assert!(status.problem.is_some());
    assert_eq!(room.studio.song().tracks[0].clips.len(), 1);
}

#[test]
fn a_recorded_song_plays_without_an_interface() {
    // arrange
    let mut room = Room::new(Plays::Tone);
    room.run(&[Command::Record]);
    room.wait_until(|status| status.beat > 2.0);
    room.run(&[Command::Stop, Command::Disconnect]);
    room.plug_in_interface(false);

    // act
    room.run(&[Command::Play]);
    room.wait_until(|status| status.beat > 1.0);

    // assert
    let status = room.studio.status();
    assert_eq!((status.activity, status.problem), (Activity::Playing, None));
    assert_eq!(status.connected.unwrap().interface, None);
    assert_eq!(room.studio.sample_rate(), RATE, "the speakers play at the rate of the song");
}

#[test]
fn a_guitar_needs_an_interface_to_be_recorded_and_tuned() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    room.plug_in_interface(false);

    // act
    let refused = [Command::Record, Command::SetTuner { on: true }, Command::Capture]
        .map(|command| room.studio.execute(command));

    // assert
    let needs_interface = Refused("This needs an audio interface. Plug it in with USB.".into());
    assert_eq!(refused, [(); 3].map(|()| Err(needs_interface.clone())));
    assert_eq!(room.studio.status().activity, Activity::Stopped);
    assert!(room.studio.status().tuner.is_none());
}

#[test]
fn keys_can_be_recorded_without_an_interface() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    room.plug_in_interface(false);
    room.run(&[Command::AddTrack { instrument: Instrument::Keys }]);

    // act
    room.run(&[Command::Record]);
    room.wait_until(|status| status.activity == Activity::Recording);

    // assert
    assert_eq!(room.studio.status().problem, None);
}

#[test]
fn an_interface_that_is_plugged_in_later_connects_when_the_song_stops() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    room.plug_in_interface(false);
    room.run(&[Command::Play]);

    // act
    room.plug_in_interface(true);
    let while_playing = room.studio.status();
    room.run(&[Command::Stop]);
    let stopped = room.studio.status();

    // assert
    assert_eq!((while_playing.activity, while_playing.problem), (Activity::Playing, None));
    assert_eq!(while_playing.connected.unwrap().interface, None);
    assert_eq!(stopped.connected.unwrap().interface.as_deref(), Some("Interface"));
    assert_eq!(stopped.problem, None);
}

#[test]
fn recording_right_after_the_interface_was_plugged_in_uses_it() {
    // arrange
    let mut room = Room::new(Plays::Tone);
    room.plug_in_interface(false);
    room.run(&[Command::Connect]);

    // act
    room.plug_in_interface(true);
    room.run(&[Command::Record]);

    // assert
    let status = room.studio.status();
    assert_eq!((status.activity, status.problem), (Activity::CountingIn, None));
    assert!(status.connected.unwrap().interface.is_some());
}

#[test]
fn the_speakers_change_their_rate_for_the_song_that_you_open() {
    // arrange
    let mut room = Room::new(Plays::Tone);
    room.run(&[Command::Record]);
    room.wait_until(|status| status.beat > 2.0);
    room.run(&[Command::Stop, Command::Disconnect, Command::NewSong]);
    room.plug_in_interface(false);
    room.run(&[Command::Connect]);
    let before = room.studio.sample_rate();

    // act
    room.run(&[Command::OpenSong { name: "Song 1".to_owned() }]);

    // assert
    assert_eq!((before, room.studio.sample_rate()), (SPEAKER_RATE, RATE));
    assert!(room.studio.status().connected.is_some());
}

#[test]
fn the_beat_is_the_one_that_you_hear() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    room.run(&[Command::Play]);
    room.wait_until(|status| status.beat > 1.0);

    // act
    let beat = room.studio.status().beat;

    // assert
    let computed = room.studio.playing().unwrap().deck().position().unwrap();
    let heard = Tempo(240.0).to_beats(computed - DELAY.cast_signed() as i64, RATE).0;
    assert!((beat - heard).abs() < 0.001, "it says {beat} and you hear {heard}");
}

#[test]
fn a_loop_starts_over_when_you_hear_it_start_over() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    room.run(&[Command::SetPlayhead { bar: 1 }, Command::SetLoop { bars: Some(1) }]);
    room.run(&[Command::Play]);
    let first = room.studio.status().beat;

    // act
    let computed = |room: &Room| room.studio.playing().unwrap().deck().position().unwrap();
    while computed(&room) < 90_000 {
        room.listen_for(0.001);
    }
    while computed(&room) > 90_000 {
        room.listen_for(0.001);
    }
    let jumped = room.studio.status().beat;
    room.listen_for(0.03);
    let later = room.studio.status().beat;

    // assert
    assert_eq!(first, 4.0);
    assert!((7.9..8.0).contains(&jumped), "you still hear the end, but it says {jumped}");
    assert!((4.0..4.1).contains(&later), "you hear the start, but it says {later}");
}

#[test]
fn nothing_can_change_the_song_while_recording() {
    // arrange
    let mut room = Room::new(Plays::Tone);
    room.run(&[Command::Record]);

    // act
    let results = [Command::Undo, Command::SetTempo { value: 90.0 }, Command::Capture]
        .map(|command| room.studio.execute(command));

    // assert
    assert!(results.iter().all(Result::is_err));
    assert_ne!(room.studio.status().activity, Activity::Stopped);
}

#[test]
fn the_tuner_is_silent_until_you_record() {
    // arrange
    let mut room = Room::new(Plays::Tone);
    let track = room.studio.active_track;
    room.run(&[Command::SetMetronome { on: false }, Command::SetVolume { track, value: 10.0 }]);

    // act
    room.run(&[Command::SetTuner { on: true }]);
    room.wait_until(|status| output_level(status) < 0.001);
    room.run(&[Command::Record]);

    // assert
    assert_eq!(room.studio.status().tuner, None);
    room.wait_until(|status| output_level(status) > 0.1);
}

#[test]
fn the_tuner_follows_the_track_and_closes_for_a_voice() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    room.run(&[Command::SetTuner { on: true }]);

    // act
    room.run(&[Command::AddTrack { instrument: Instrument::Violin }]);
    let violin = room.studio.status().tuner.map(|tuner| tuner.strings.len());
    room.run(&[Command::AddTrack { instrument: Instrument::Voice }]);
    let voice = room.studio.status().tuner;
    let refused = room.studio.execute(Command::SetTuner { on: true });

    // assert
    assert_eq!((violin, voice), (Some(4), None));
    assert!(refused.is_err());
}

#[test]
fn you_hear_the_other_tracks_while_you_record() {
    // arrange
    let mut room = Room::new(Plays::Tone);
    let guitar = room.studio.active_track;
    room.run(&[Command::SetMetronome { on: false }, Command::Record]);
    room.wait_until(|status| status.beat > 40.0);
    room.run(&[Command::Stop, Command::AddTrack { instrument: Instrument::Voice }]);
    room.plays.store(Plays::Nothing as u8, Relaxed);

    // act
    room.run(&[Command::SetVolume { track: guitar, value: 10.0 }, Command::Record]);

    // assert
    room.wait_until(|status| status.beat > 1.0 && output_level(status) > 0.05);
}

#[test]
fn a_new_recording_goes_to_the_active_track() {
    // arrange
    let mut room = Room::new(Plays::Tone);
    room.run(&[Command::AddTrack { instrument: Instrument::Bass }]);

    // act
    room.run(&[Command::Record]);
    room.wait_until(|status| status.beat > 2.0);
    room.run(&[Command::Stop]);

    // assert
    let clips: Vec<_> = room.studio.song().tracks.iter().map(|t| t.clips.len()).collect();
    assert_eq!(clips, [0, 1]);
}

#[test]
fn something_played_before_changing_the_track_is_kept_on_the_old_one() {
    // arrange
    let mut room = Room::new(Plays::Tone);
    room.run(&[Command::Connect]);
    room.wait_until(|status| status.capturable_seconds.is_some_and(|seconds| seconds > 1.0));

    // act
    room.plays.store(Plays::Nothing as u8, Relaxed);
    room.listen_for(0.02);
    room.run(&[Command::AddTrack { instrument: Instrument::Bass }, Command::Capture]);

    // assert
    let clips: Vec<_> = room.studio.song().tracks.iter().map(|t| t.clips.len()).collect();
    assert_eq!(clips, [1, 0]);
    assert_eq!(room.studio.status().capturable_seconds, None);
}

#[test]
fn a_muted_track_and_every_track_next_to_a_solo_are_silent() {
    // arrange
    let mut room = Room::new(Plays::Tone);
    let guitar = room.studio.active_track;
    room.run(&[Command::SetMetronome { on: false }, Command::Record]);
    room.wait_until(|status| status.beat > 8.0);
    room.run(&[Command::Stop, Command::AddTrack { instrument: Instrument::Voice }]);
    let voice = room.studio.active_track;
    room.plays.store(Plays::Nothing as u8, Relaxed);
    room.run(&[Command::SetVolume { track: guitar, value: 10.0 }]);
    room.run(&[Command::SetLoop { bars: Some(1) }, Command::Play]);
    room.wait_until(|status| output_level(status) > 0.1);

    // act
    room.run(&[Command::SetMuted { track: guitar, on: true }]);
    room.wait_until(|status| output_level(status) < 0.001);
    room.run(&[Command::SetMuted { track: guitar, on: false }]);
    room.wait_until(|status| output_level(status) > 0.1);
    room.run(&[Command::SetSolo { track: voice, on: true }]);

    // assert
    room.wait_until(|status| output_level(status) < 0.001);
}

#[test]
fn a_microphone_starts_on_the_other_input_and_out_of_the_speakers() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let guitar = room.studio.active_track;
    room.run(&[Command::SetInput { track: guitar, input: Socket::Two }]);

    // act
    room.run(&[Command::AddTrack { instrument: Instrument::Voice }]);

    // assert
    let voice = room.studio.status().tracks[1].settings;
    assert_eq!((voice.input, voice.monitoring), (Socket::One, false));
}

/// A song with drums, and the ids of their track and their groove.
fn with_drums() -> (Room, u32, u32) {
    let mut room = Room::new(Plays::Nothing);
    room.run(&[Command::SetMetronome { on: false }]);
    room.run(&[Command::AddTrack { instrument: Instrument::Drums }]);
    let track = room.studio.active_track;
    room.run(&[Command::SetVolume { track, value: 10.0 }]);
    let groove = room.studio.song().tracks[1].drums.as_ref().unwrap().grooves[0].id;
    (room, track, groove)
}

#[test]
fn new_drums_play_under_everything_that_is_recorded() {
    // arrange
    let mut room = Room::new(Plays::Tone);
    room.run(&[Command::SetPlayhead { bar: 4 }, Command::Record]);
    room.wait_until(|status| status.beat > 21.0);
    room.run(&[Command::Stop]);

    // act
    room.run(&[Command::AddTrack { instrument: Instrument::Drums }]);

    // assert
    let song = room.studio.song();
    let groove = &song.tracks[1].drums.as_ref().unwrap().grooves[0];
    assert_eq!((groove.start.0, groove.bars), (0.0, 6));
}

#[test]
fn drums_are_heard() {
    // arrange
    let (mut room, ..) = with_drums();

    // act
    room.run(&[Command::Play]);

    // assert
    room.wait_until(|status| output_level(status) > 0.3);
}

#[test]
fn while_you_work_on_drums_the_guitar_records() {
    // arrange
    let (mut room, drums, _) = with_drums();
    room.plays.store(Plays::Tone as u8, Relaxed);
    let before = room.studio.status();

    // act
    room.run(&[Command::Record]);
    room.wait_until(|status| status.beat > 2.0);
    room.run(&[Command::Stop]);

    // assert
    assert_eq!(before.active_track, drums);
    assert_eq!(before.live_track, room.studio.song().tracks[0].id);
    assert_eq!(room.studio.song().tracks[0].clips.len(), 1);
}

#[test]
fn changing_the_beat_doesnt_interrupt_the_song() {
    // arrange
    let (mut room, _, groove) = with_drums();
    room.run(&[Command::Play]);
    room.wait_until(|status| status.beat > 6.0);

    // act
    let hit = |strength| Command::SetHit { groove, drum: Drum::Crash, beat: 0.5, strength };
    room.run(&[hit(1.0), hit(0.0), Command::Undo]);
    let status = room.studio.status();

    // assert
    assert_eq!(status.activity, Activity::Playing);
    assert!(status.beat > 6.0, "it jumped back to beat {}", status.beat);
}

#[test]
fn a_hit_is_heard_while_the_song_stands_still() {
    // arrange
    let (mut room, _, groove) = with_drums();
    room.run(&[Command::Connect]);

    // act
    room.run(&[Command::SetHit { groove, drum: Drum::Snare, beat: 0.25, strength: 1.0 }]);

    // assert
    room.wait_until(|status| output_level(status) > 0.2);
}

#[test]
fn a_sample_of_your_own_replaces_a_drum_and_stays_after_a_restart() {
    // arrange
    let (mut room, track, _) = with_drums();
    let original = room.library.path().join("clap.wav");
    let folder = bonebox_project::Folder::by_newest(room.library.path()).unwrap().remove(0);
    let (name, mut file) = folder.new_recording(RATE).unwrap();
    file.write(&vec![0.1; 4_800]).unwrap();
    drop(file);
    std::fs::rename(room.library.path().join("Song 1/takes").join(name), &original).unwrap();

    // act
    let load = Command::LoadSample { track, drum: Drum::Snare, path: original.clone() };
    room.run(&[load]);
    std::fs::remove_file(original).unwrap();
    let mut reopened = open(room.library.path().to_owned(), &room.plays);
    let (sound, _) = reopened.session.drum(track, Drum::Snare, 1.0, RATE).unwrap();

    // assert
    assert_eq!(sound.len(), 4_800);
    assert!((sound[100] - 0.8).abs() < 0.01, "it's as loud as the kit");
}

/// A MIDI file at 240 beats per minute. Each instrument has a channel, a name, a
/// sound and one note for eight beats.
fn midi_file(folder: &std::path::Path, instruments: &[(u8, &str, u8, u8)]) -> PathBuf {
    let chunk = |kind: &[u8], body: &[u8]| {
        [kind, &u32::try_from(body.len()).unwrap().to_be_bytes(), body].concat()
    };
    // Twelve ticks to a beat keep every time in one byte.
    let tracks = u8::try_from(instruments.len() + 1).unwrap();
    let mut file = chunk(b"MThd", &[0, 1, 0, tracks, 0, 12]);
    file.extend(chunk(b"MTrk", &[0, 0xFF, 0x51, 3, 0x03, 0xD0, 0x90, 0, 0xFF, 0x2F, 0]));
    for (channel, name, program, pitch) in instruments {
        let length = u8::try_from(name.len()).unwrap();
        let mut body = [&[0, 0xFF, 3, length], name.as_bytes()].concat();
        body.extend([0, 0xC0 | channel, *program, 0, 0x90 | channel, *pitch, 100]);
        body.extend([96, 0x80 | channel, *pitch, 0, 0, 0xFF, 0x2F, 0]);
        file.extend(chunk(b"MTrk", &body));
    }
    let path = folder.join("band.mid");
    std::fs::write(&path, file).unwrap();
    path
}

fn with_band() -> Room {
    let mut room = Room::new(Plays::Nothing);
    let band = [(0, "Rhythm guitar", 29, 40), (1, "Choir", 52, 60), (9, "Drums", 0, 36)];
    let path = midi_file(room.library.path(), &band);
    room.run(&[Command::ImportSong { path, name: "Let Go".to_owned() }]);
    room.run(&[Command::SetMetronome { on: false }]);
    room
}

#[test]
fn a_midi_file_becomes_a_song_with_all_instruments() {
    // act
    let mut room = with_band();

    // assert
    let status = room.studio.status();
    let tracks: Vec<_> =
        status.tracks.iter().map(|t| (t.name.as_str(), t.instrument, t.has_notes)).collect();
    assert_eq!(
        tracks,
        [
            ("Rhythm guitar", Instrument::Guitar, true),
            ("Choir", Instrument::Keys, true),
            ("Drums", Instrument::Drums, false),
        ]
    );
    assert_eq!((status.song.as_str(), status.tempo), ("Let Go", 240.0));
    let notes = room.studio.notes();
    assert_eq!(
        (notes.tracks[0].notes[0].string, notes.tracks[0].notes[0].fret),
        (Some(0), Some(0))
    );
    assert_eq!(notes.tracks[1].strings, Vec::<&str>::new());
}

#[test]
fn the_app_plays_the_notes_until_there_is_a_recording() {
    // arrange
    let mut room = with_band();
    let guitar = room.studio.active_track;
    room.run(&[Command::SetSolo { track: guitar, on: true }]);
    room.run(&[Command::SetVolume { track: guitar, value: 10.0 }]);

    // act
    room.run(&[Command::Play]);
    room.wait_until(|status| status.beat > 0.5 && output_level(status) > 0.1);
    room.run(&[Command::Record]);
    room.wait_until(|status| status.beat > 7.0);
    room.run(&[Command::Stop, Command::Play]);
    room.wait_until(|status| status.beat > 1.0);
    let _ = room.studio.status();
    room.wait_until(|status| status.beat > 4.0);

    // assert
    let covered = output_level(&room.studio.status());
    assert!(covered < 0.01, "the silent recording doesn't take over: {covered}");
}

#[test]
fn a_focused_track_stands_out_but_the_others_stay() {
    // arrange
    let mut room = with_band();
    let [guitar, choir, drums] = [0, 1, 2].map(|index| room.studio.status().tracks[index].id);
    for track in [choir, drums] {
        room.run(&[Command::SetMuted { track, on: true }]);
    }
    // Not louder, because the limit at the end would even out the difference.
    room.run(&[Command::SetVolume { track: guitar, value: 4.0 }]);
    room.run(&[Command::SetLoop { bars: Some(1) }, Command::Play]);
    room.wait_until(|status| status.beat > 1.0);
    // A whole bar takes a second, and a change needs a moment to settle.
    let loudest = |room: &mut Room| {
        room.listen_for(0.2);
        let _ = room.studio.status();
        room.listen_for(1.1);
        output_level(&room.studio.status())
    };
    let equal = loudest(&mut room);

    // act
    room.run(&[Command::Focus { track: Some(choir) }]);
    let behind = loudest(&mut room);
    room.run(&[Command::Focus { track: None }]);
    let again = loudest(&mut room);

    // assert
    assert!(behind > 0.01 && behind < equal * 0.6, "equal {equal}, behind {behind}");
    assert!(again > behind * 1.5, "again {again}, behind {behind}");
}

fn with_keys() -> (Room, u32) {
    let mut room = Room::new(Plays::Nothing);
    room.run(&[Command::AddTrack { instrument: Instrument::Keys }]);
    let track = room.studio.active_track;
    (room, track)
}

fn notes_of(room: &Room, track: u32) -> Vec<bonebox_project::Note> {
    room.studio.session.song().track(track).unwrap().notes.to_vec()
}

#[test]
fn keys_that_you_play_are_recorded_as_notes() {
    // arrange
    let (mut room, track) = with_keys();
    room.run(&[Command::SetPlayhead { bar: 1 }, Command::Record]);

    // act
    room.wait_until(|status| status.beat > 5.0);
    let pressed = room.studio.status().beat;
    room.run(&[Command::PressKey { track, pitch: 60, strength: 0.8 }]);
    room.wait_until(|status| status.beat > 6.0);
    let released = room.studio.status().beat;
    room.run(&[Command::ReleaseKey { pitch: 60 }, Command::Stop]);

    // assert
    let notes = notes_of(&room, track);
    assert_eq!(notes.len(), 1);
    assert!((notes[0].at.0 - pressed).abs() < 1e-6, "it's where you heard it");
    assert!((notes[0].length.0 - (released - pressed)).abs() < 1e-6);
    room.run(&[Command::Undo]);
    assert_eq!(notes_of(&room, track), [], "one step back takes the recording away");
}

#[test]
fn a_loop_collects_the_notes_of_every_round() {
    // arrange
    let (mut room, track) = with_keys();
    room.run(&[Command::SetLoop { bars: Some(1) }, Command::Record]);
    room.wait_until(|status| status.activity == Activity::Recording);

    // act
    for pitch in [60, 64] {
        room.wait_until(|status| status.beat > 1.0 && status.beat < 2.0);
        room.run(&[Command::PressKey { track, pitch, strength: 0.8 }]);
        room.wait_until(|status| status.beat > 2.0);
        room.run(&[Command::ReleaseKey { pitch }]);
        room.wait_until(|status| status.beat < 1.0);
    }
    let guides = room.studio.session.parts(RATE, None);
    room.run(&[Command::Stop]);

    // assert
    let mut pitches: Vec<_> = notes_of(&room, track).iter().map(|note| note.pitch).collect();
    pitches.sort_unstable();
    assert_eq!(pitches, [60, 64]);
    assert!(!guides[1].is_empty(), "you hear the first rounds while you go on");
}

#[test]
fn a_key_sounds_without_the_song() {
    // arrange
    let (mut room, track) = with_keys();
    room.studio.status();

    // act
    room.run(&[Command::PressKey { track, pitch: 60, strength: 0.8 }]);

    // assert
    room.wait_until(|status| status.connected.as_ref().is_some_and(|c| c.output_level > 0.01));
    assert_eq!(notes_of(&room, track), []);
}

fn export(room: &mut Room, what: ExportWhat, name: &str) -> PathBuf {
    let path = room.library.path().join(name);
    let path = if name.is_empty() { room.library.path().to_owned() } else { path };
    room.run(&[Command::Export { what, format: Format::Wav, path }]);
    // This works on real threads, so the clock of the test means nothing to it.
    while matches!(room.studio.status().export, Some(ExportStatus::Running { .. })) {
        std::thread::sleep(Duration::from_millis(1));
    }
    match room.studio.status().export {
        Some(ExportStatus::Done { path }) => path,
        other => panic!("{other:?}"),
    }
}

/// One of the two equal channels, from -1 to 1.
fn read_wav(path: &std::path::Path) -> Vec<f64> {
    let samples = hound::WavReader::open(path).unwrap().into_samples::<i32>();
    samples.step_by(2).map(|sample| f64::from(sample.unwrap()) / 8_388_607.0).collect()
}

#[test]
fn all_exported_tracks_together_are_the_song_again() {
    // arrange
    let mut room = with_band();
    let choir = room.studio.status().tracks[1].id;
    room.run(&[Command::SetMuted { track: choir, on: true }]);

    // act
    let folder = export(&mut room, ExportWhat::Stems, "");

    // assert
    let mut names: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(folder.file_name().unwrap(), "Let Go tracks");
    assert_eq!(names, ["00 Let Go.wav", "01 Rhythm guitar.wav", "02 Choir.wav", "03 Drums.wav"]);
    let sounds: Vec<_> = names.iter().map(|name| read_wav(&folder.join(name))).collect();
    let [song, guitar, choir, drums] = &sounds[..] else { panic!("four files expected") };
    assert!(sounds.iter().all(|sound| sound.len() == song.len()));
    let both = guitar.iter().zip(drums).map(|(guitar, drums)| guitar + drums);
    let difference = song.iter().zip(both).map(|(song, both)| (song - both).abs());
    assert!(difference.fold(0.0, f64::max) < 0.00001, "a muted track isn't in the song");
    let peak = |sound: &[f64]| sound.iter().fold(0.0_f64, |peak, sample| peak.max(sample.abs()));
    assert!(peak(choir) > 0.01, "but it has a file of its own");
    let loudest = sounds.iter().map(|sound| peak(sound)).fold(0.0, f64::max);
    assert!((loudest - 0.891).abs() < 0.001, "{loudest}");
}

#[test]
fn an_exported_song_is_loud_and_ends_soon_after_the_last_sound() {
    // arrange
    let mut room = with_band();

    // act
    let song = read_wav(&export(&mut room, ExportWhat::Mixdown, "Let Go.wav"));

    // assert
    let peak = song.iter().fold(0.0_f64, |peak, sample| peak.max(sample.abs()));
    assert!((peak - 0.891).abs() < 0.001, "{peak}");
    let last = song.iter().rposition(|sample| sample.abs() > 0.001).unwrap();
    assert!(song.len() - last < 24_000, "it ends {} frames after", song.len() - last);
}

/// The average loudness of the same chords, played by the app, in decibels.
fn midi_loudness(instrument: Instrument) -> f64 {
    let mut room = Room::new(Plays::Nothing);
    room.run(&[Command::AddTrack { instrument }]);
    let track = room.studio.active_track;
    let chord = |bar: u32| {
        [45, 52, 57].map(|pitch| bonebox_project::Note {
            pitch,
            at: bar_start(bar),
            length: Beats(3.5),
            strength: 0.8,
        })
    };
    let notes: Vec<_> = (0..4).flat_map(chord).collect();
    let song = room.studio.session.song().with_notes(track, notes, None).unwrap();
    room.studio.change_song(song).unwrap();
    let parts = room.studio.session.parts(RATE, None).pop().unwrap();
    let settings = room.studio.session.settings(track);
    let chain = player::chain(room.studio.session.song().track(track).unwrap(), &settings, true);
    let sound = bonebox_engine::play_through(parts, &chain, RATE, 4 * 48_000);
    let power = sound.iter().map(|sample| f64::from(*sample).powi(2)).sum::<f64>();
    10.0 * (power / sound.len() as f64).log10()
}

#[test]
fn a_midi_guitar_fits_to_the_other_instruments() {
    // act
    let [guitar, others @ ..] =
        [Instrument::Guitar, Instrument::Bass, Instrument::Violin, Instrument::Keys]
            .map(midi_loudness);

    // assert
    let average = others.iter().sum::<f64>() / others.len() as f64;
    assert!((guitar - average).abs() < 3.0, "guitar {guitar:.1} dB, others {others:.1?} dB");
}

#[test]
fn playing_stops_after_the_last_note() {
    // arrange
    let (mut room, track) = with_keys();
    let note =
        bonebox_project::Note { pitch: 60, at: Beats(4.0), length: Beats(1.0), strength: 0.8 };
    let song = room.studio.session.song().with_notes(track, vec![note], None).unwrap();
    room.studio.change_song(song).unwrap();

    // act
    room.run(&[Command::Play]);
    room.wait_until(|status| status.beat > 7.9);
    let before = room.studio.status().activity;
    room.listen_for(0.1);

    // assert
    let status = room.studio.status();
    assert_eq!((before, status.activity), (Activity::Playing, Activity::Stopped));
    assert_eq!(status.playhead_bar, 0);
}

#[test]
fn playing_goes_on_in_a_loop_and_where_the_song_is_empty() {
    for setup in [Command::SetLoop { bars: Some(1) }, Command::SetPlayhead { bar: 8 }] {
        // arrange
        let mut room = with_band();
        room.run(&[setup, Command::Play]);

        // act
        room.listen_for(10.0);

        // assert
        assert_eq!(room.studio.status().activity, Activity::Playing);
    }
}

#[test]
fn a_snapshot_restores_the_song_and_its_sound_and_can_be_undone() {
    // arrange
    let mut room = with_band();
    let status = room.studio.status();
    let (track, tracks) = (status.tracks[0].id, status.tracks.len());
    room.run(&[Command::SetVolume { track, value: 3.0 }, Command::TakeSnapshot]);
    room.run(&[Command::SetVolume { track, value: 9.0 }]);
    room.run(&[Command::AddTrack { instrument: Instrument::Bass }]);

    // act
    room.run(&[Command::RestoreSnapshot { name: "Snapshot 1".to_owned() }]);
    let restored = room.studio.status();
    room.run(&[Command::Undo]);
    let undone = room.studio.status();
    room.run(&[Command::RestoreSnapshot { name: "Before last restore".to_owned() }]);
    let before = room.studio.status();

    // assert
    assert_eq!((restored.tracks.len(), restored.tracks[0].settings.volume), (tracks, 3.0));
    assert_eq!((undone.tracks.len(), undone.tracks[0].settings.volume), (tracks + 1, 9.0));
    let names: Vec<_> = restored.snapshots.iter().map(|snapshot| &snapshot.name).collect();
    assert_eq!(names.len(), 2);
    assert_eq!(before.tracks.len(), tracks + 1);
}

#[test]
fn the_demo_song_has_sections_effects_and_notes_that_can_be_played() {
    // arrange
    let mut room = Room::new(Plays::Nothing);

    // act
    room.run(&[Command::OpenDemoSong, Command::Play]);

    // assert
    let status = room.studio.status();
    assert_eq!((status.song.as_str(), status.tracks.len()), ("Skeleton Crew", 6));
    assert!(status.tracks.iter().filter(|track| track.effects.len() > 1).count() >= 4);
    assert_eq!(room.studio.song().markers[2].name.as_deref(), Some("Chorus"));
    for track in room.studio.notes().tracks.iter().filter(|track| !track.strings.is_empty()) {
        let is_playable = track.notes.iter().all(|note| note.fret.is_some() && note.octaves == 0);
        assert!(is_playable, "track {} has notes that are on no string", track.id);
    }
}

#[test]
fn opening_the_demo_song_again_keeps_what_you_changed() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    room.run(&[Command::OpenDemoSong, Command::SetTempo { value: 90.0 }, Command::NewSong]);

    // act
    room.run(&[Command::OpenDemoSong]);

    // assert
    let status = room.studio.status();
    assert_eq!(status.tempo, 90.0);
    assert_eq!(status.songs.iter().filter(|name| name.contains("Skeleton")).count(), 1);
}

#[test]
fn an_empty_song_cant_be_exported() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let path = room.library.path().join("a.wav");

    // act
    let export = Command::Export { what: ExportWhat::Mixdown, format: Format::Wav, path };
    let result = room.studio.execute(export);

    // assert
    assert_eq!(result, Err(Refused("There is nothing to export yet.".to_owned())));
    assert_eq!(room.studio.status().export, None);
}

#[test]
fn notes_for_one_track_come_from_the_instrument_that_fits() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let path = midi_file(room.library.path(), &[(0, "Piano", 0, 60), (1, "Lead guitar", 30, 64)]);
    let track = room.studio.active_track;

    // act
    room.run(&[Command::ImportNotes { track, path: path.clone() }]);
    room.run(&[Command::AddTrack { instrument: Instrument::Violin }]);
    let track = room.studio.active_track;
    let refused = room.studio.execute(Command::ImportNotes { track, path });

    // assert
    assert_eq!(room.studio.notes().tracks[0].notes[0].pitch, 64);
    let expected = "Nothing in this file fits Violin. It has Piano, Lead guitar.";
    assert_eq!(refused, Err(Refused(expected.to_owned())));
}

#[test]
fn goes_back_to_an_earlier_song() {
    // arrange
    let mut room = with_band();

    // act
    room.run(&[Command::OpenSong { name: "Song 1".to_owned() }]);
    room.run(&[Command::RenameSong { name: "Stein".to_owned() }]);
    let status = room.studio.status();
    let missing = room.studio.execute(Command::OpenSong { name: "Song 1".to_owned() });

    // assert
    assert_eq!((status.song.as_str(), status.tracks.len()), ("Stein", 1));
    assert_eq!(status.songs, ["Let Go", "Stein"]);
    assert!(missing.is_err());
    assert_eq!(room.studio.status().song, "Stein");
}

#[test]
fn undoing_a_new_track_goes_back_to_one_that_exists() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let guitar = room.studio.active_track;
    room.run(&[Command::AddTrack { instrument: Instrument::Bass }]);

    // act
    room.run(&[Command::Undo]);

    // assert
    assert_eq!(room.studio.status().active_track, guitar);
}

fn output_level(status: &Status) -> f32 {
    status.connected.as_ref().map_or(0.0, |connected| connected.output_level)
}

#[test]
fn refuses_values_out_of_range_and_keeps_the_old_ones() {
    // arrange
    let mut room = Room::new(Plays::Nothing);

    // act
    let track = room.studio.active_track;
    let gain = room.studio.execute(Command::SetGain { track, value: f32::NAN });
    let tempo = room.studio.execute(Command::SetTempo { value: 500.0 });
    let bars = room.studio.execute(Command::SetLoop { bars: Some(0) });

    // assert
    assert!(gain.is_err() && tempo.is_err() && bars.is_err());
    let status = room.studio.status();
    assert_eq!(
        (status.tracks[0].settings.gain, status.tempo, status.loop_bars),
        (5.0, 240.0, None)
    );
}

#[test]
fn a_failed_connection_says_why() {
    // arrange
    let library = tempfile::tempdir().unwrap();
    let mut studio = Studio::with_player(
        library.path().to_owned(),
        SystemClock,
        Box::new(|_| Err("macOS refused.".to_owned())),
    )
    .unwrap();

    // act
    let result = studio.execute(Command::Record);

    // assert
    assert_eq!(result, Err(Refused("macOS refused.".to_owned())));
    assert_eq!(studio.status().problem.as_deref(), Some("macOS refused."));
}

#[test]
fn commands_are_read_from_json() {
    // arrange
    let read = serde_json::from_str::<Command>;

    // act
    let off = read(r#"{"command": "set_loop", "bars": null}"#);
    let unknown = read(r#"{"command": "explode"}"#);

    // assert
    assert_eq!(off.unwrap(), Command::SetLoop { bars: None });
    assert!(unknown.is_err());
}

/// Two songs, and the newer one has this file.
fn with_newest_song(file: &str) -> (Studio<TestClock>, tempfile::TempDir) {
    let mut room = Room::new(Plays::Nothing);
    room.run(&[Command::RenameSong { name: "Good".to_owned() }, Command::NewSong]);
    room.run(&[Command::RenameSong { name: "Other".to_owned() }]);
    let Room { studio, plays, library } = room;
    drop(studio);
    let folder = library.path().join("Other");
    std::fs::write(folder.join("project.json"), file).unwrap();
    (open(library.path().to_owned(), &plays), library)
}

#[test]
fn a_song_that_cant_be_opened_doesnt_lock_you_out_of_the_others() {
    for file in ["", r#"{"format": 99}"#] {
        // act
        let (mut studio, _library) = with_newest_song(file);
        let status = studio.status();

        // assert
        assert_eq!((status.song.as_str(), status.songs.len()), ("Good", 2));
        assert!(status.note.unwrap().starts_with("\"Other\" couldn't be opened."));
    }
}

#[test]
fn a_song_of_a_newer_version_plays_but_doesnt_change() {
    // arrange
    let file = r#"{"format": 6, "needs": ["time-travel"], "last_id": 1, "tempo": [{"at": 0.0,
        "bpm": 90.0}], "meter": [{"at": 0.0, "beats": 4, "unit": 4}], "tracks": [{"id": 1,
        "name": "Guitar", "for": "guitar"}]}"#;
    let (mut studio, library) = with_newest_song(file);

    // act
    let played = studio.execute(Command::Play);
    let refused = [Command::Record, Command::ToggleMarker].map(|c| studio.execute(c).is_err());
    let note = studio.status().note;
    drop(studio);

    // assert
    assert_eq!((played, refused), (Ok(()), [true, true]));
    assert!(note.unwrap().contains("newer version"));
    let kept = std::fs::read_to_string(library.path().join("Other/project.json")).unwrap();
    assert_eq!(kept, file);
}

#[test]
fn an_effect_goes_to_its_usual_place_and_can_be_moved_and_removed() {
    use EffectKind::{Amp, Delay, Overdrive, Reverb};

    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = room.studio.active_track;
    let kinds = |room: &mut Room| -> Vec<EffectKind> {
        room.studio.status().tracks[0].effects.iter().map(|effect| effect.kind).collect()
    };

    // act
    let add = |kind| Command::AddEffect { track, kind };
    room.run(&[add(Reverb), add(Overdrive), add(Delay)]);
    let added = kinds(&mut room);
    let reverb = room.studio.status().tracks[0].effects[3].id;
    room.run(&[Command::MoveEffect { track, effect: reverb, to: 0 }]);
    let moved = kinds(&mut room);
    room.run(&[Command::RemoveEffect { track, effect: Effect::AMP }]);
    let removed = kinds(&mut room);
    room.run(&[Command::Undo]);

    // assert
    assert_eq!(added, [Overdrive, Amp, Delay, Reverb]);
    assert_eq!(moved, [Reverb, Overdrive, Amp, Delay]);
    assert_eq!(removed, [Reverb, Overdrive, Delay]);
    assert_eq!(kinds(&mut room), moved);
}

#[test]
fn a_turned_knob_is_saved() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = room.studio.active_track;
    room.run(&[Command::AddEffect { track, kind: EffectKind::Reverb }]);
    let effect = room.studio.status().tracks[0].effects[1].id;

    // act
    room.run(&[
        Command::SetKnob { track, effect, knob: "mix".to_owned(), value: 8.0 },
        Command::SetEffectOn { track, effect, on: false },
    ]);
    room.listen_for(3.0);
    let _ = room.studio.status();
    let again = open(room.library.path().to_owned(), &room.plays).status();

    // assert
    let saved = &again.tracks[0].effects[1];
    assert_eq!((saved.is_on, saved.knobs[2].name, saved.knobs[2].value), (false, "mix", 8.0));
}

#[test]
fn an_unknown_knob_is_refused() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = room.studio.active_track;
    room.run(&[Command::AddEffect { track, kind: EffectKind::Reverb }]);
    let effect = room.studio.status().tracks[0].effects[1].id;

    // act
    let unknown = Command::SetKnob { track, effect, knob: "sparkle".to_owned(), value: 1.0 };
    let result = room.studio.execute(unknown);

    // assert
    assert!(result.is_err());
}

fn volume(room: &mut Room) -> f32 {
    room.studio.status().tracks[0].settings.volume
}

#[test]
fn undo_and_redo_turn_the_knob_of_an_effect() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = room.studio.active_track;
    room.run(&[Command::AddEffect { track, kind: EffectKind::Reverb }]);
    let mix = |room: &mut Room| room.studio.status().tracks[0].effects[1].knobs[2].value;
    let effect = room.studio.status().tracks[0].effects[1].id;
    let before = mix(&mut room);
    room.run(&[Command::SetKnob { track, effect, knob: "mix".to_owned(), value: 8.0 }]);

    // act
    room.run(&[Command::Undo]);
    let undone = mix(&mut room);
    room.run(&[Command::Redo]);

    // assert
    assert_eq!((undone, mix(&mut room)), (before, 8.0));
}

#[test]
fn undo_brings_back_the_volume_and_saves_it() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = room.studio.active_track;
    let before = volume(&mut room);
    room.run(&[Command::SetVolume { track, value: 9.0 }]);

    // act
    room.run(&[Command::Undo]);

    // assert
    let saved = open(room.library.path().to_owned(), &room.plays).status();
    assert_eq!((volume(&mut room), saved.tracks[0].settings.volume), (before, before));
}

#[test]
fn dragging_a_slider_is_one_step_to_undo() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = room.studio.active_track;
    let before = volume(&mut room);
    for value in [5.5, 6.0, 6.5, 7.0] {
        room.run(&[Command::SetVolume { track, value }]);
        room.listen_for(0.1);
    }

    // act
    room.run(&[Command::Undo]);

    // assert
    assert_eq!(volume(&mut room), before);
}

#[test]
fn turning_a_knob_again_after_a_pause_is_another_step() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = room.studio.active_track;
    room.run(&[Command::SetVolume { track, value: 7.0 }]);
    room.listen_for(3.0);
    room.run(&[Command::SetVolume { track, value: 9.0 }]);

    // act
    room.run(&[Command::Undo]);

    // assert
    assert_eq!(volume(&mut room), 7.0);
}

#[test]
fn a_knob_turned_right_after_an_undo_is_a_new_step() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = room.studio.active_track;
    room.run(&[Command::SetVolume { track, value: 7.0 }, Command::SetGain { track, value: 2.0 }]);
    room.run(&[Command::Undo, Command::SetVolume { track, value: 9.0 }]);

    // act
    room.run(&[Command::Undo]);

    // assert
    assert_eq!(volume(&mut room), 7.0);
}

#[test]
fn a_slider_that_stays_where_it_was_is_no_step() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = room.studio.active_track;
    let value = volume(&mut room);
    room.run(&[Command::SetTempo { value: 90.0 }, Command::SetVolume { track, value }]);

    // act
    room.run(&[Command::Undo]);

    // assert
    assert_eq!(room.studio.status().tempo, 240.0);
}

#[test]
fn undo_leaves_monitoring_and_the_input_alone() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = room.studio.active_track;
    let before = volume(&mut room);
    room.run(&[
        Command::SetVolume { track, value: 9.0 },
        Command::SetMonitoring { track, on: false },
        Command::SetInput { track, input: Socket::Two },
    ]);

    // act
    room.run(&[Command::Undo]);

    // assert
    let settings = room.studio.status().tracks[0].settings;
    assert_eq!((settings.monitoring, settings.input), (false, Socket::Two));
    assert_eq!(settings.volume, before);
}

#[test]
fn undoing_a_tuning_finds_the_frets_again() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = room.studio.active_track;
    room.run(&[Command::SetTuning { track, tuning: Tuning::DropD }]);
    let before = room.studio.status().notes_revision;

    // act
    room.run(&[Command::Undo]);

    // assert
    let status = room.studio.status();
    assert_eq!(status.tracks[0].settings.tuning, Tuning::Standard);
    assert!(status.notes_revision > before);
}

#[test]
fn only_a_few_tracks_can_use_the_boneshaker() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let boneshaker = |track| Command::SetAmp { track, amp: AmpModel::Boneshaker1 };
    for _ in 0..3 {
        room.run(&[Command::AddTrack { instrument: Instrument::Guitar }]);
    }
    let tracks: Vec<u32> = room.studio.status().tracks.iter().map(|track| track.id).collect();
    room.run(&[boneshaker(tracks[0]), boneshaker(tracks[1]), boneshaker(tracks[2])]);

    // act
    let one_more = room.studio.execute(boneshaker(tracks[3]));
    room.run(&[Command::RemoveEffect { track: tracks[0], effect: Effect::AMP }]);
    let with_room = room.studio.execute(boneshaker(tracks[3]));
    let comes_back = Command::AddEffect { track: tracks[0], kind: EffectKind::Amp };
    let comes_back = room.studio.execute(comes_back);

    // assert
    assert!(one_more.is_err() && with_room.is_ok() && comes_back.is_err());
}

#[test]
fn you_hear_the_echo_of_your_guitar() {
    // arrange
    let mut room = Room::new(Plays::Tone);
    let track = room.studio.active_track;
    room.run(&[
        Command::Connect,
        Command::RemoveEffect { track, effect: Effect::AMP },
        Command::AddEffect { track, kind: EffectKind::Delay },
        Command::SetVolume { track, value: 10.0 },
    ]);
    room.wait_until(|status| output_level(status) > 0.1);
    room.listen_for(1.0);

    // act
    room.plays.store(Plays::Nothing as u8, Relaxed);
    room.listen_for(0.1);
    let _ = room.studio.status();
    room.listen_for(0.1);

    // assert
    assert!(output_level(&room.studio.status()) > 0.01);
}

fn with_delay() -> (Room, u32, u32) {
    let mut room = Room::new(Plays::Nothing);
    let track = room.studio.active_track;
    room.run(&[Command::AddEffect { track, kind: EffectKind::Delay }]);
    let delay = room.studio.status().tracks[0].effects[1].id;
    (room, track, delay)
}

fn turn_mix(track: u32, effect: u32, from: f32, to: f32) -> Change {
    Change::SetKnob { track, effect, knob: "mix".to_owned(), from, to }
}

fn delay_mix(room: &mut Room) -> f32 {
    room.studio.status().tracks[0].effects[1].knobs[2].value
}

#[test]
fn an_edit_with_many_changes_is_one_step_to_undo() {
    // arrange
    let (mut room, track, delay) = with_delay();
    let before = room.studio.status().tracks;
    let changes = vec![
        Change::SetVolume { track, from: 0.0, to: 2.0 },
        turn_mix(track, delay, 3.0, 5.0),
        Change::SetEffectOn { track, effect: delay, on: false },
        Change::AddEffect { track, kind: EffectKind::Reverb, knobs: BTreeMap::new() },
        Change::SetTempo { from: 240.0, to: 90.0 },
    ];

    // act
    room.run(&[Command::EditSong { changes }]);
    let edited = room.studio.status();
    room.run(&[Command::Undo]);

    // assert
    let sound = &edited.tracks[0];
    assert_eq!((sound.settings.volume, sound.effects.len(), edited.tempo), (2.0, 3, 90.0));
    assert_eq!((sound.effects[1].knobs[2].value, sound.effects[1].is_on), (5.0, false));
    let undone = room.studio.status();
    assert_eq!((undone.tracks, undone.tempo), (before, 240.0));
}

#[test]
fn one_wrong_change_stops_the_whole_edit() {
    // arrange
    let (mut room, track, delay) = with_delay();
    let before = room.studio.status().tracks;
    let wrong = Change::SetEffectOn { track, effect: 999, on: true };
    let changes = vec![turn_mix(track, delay, 3.0, 5.0), wrong];

    // act
    let refused = room.studio.execute(Command::EditSong { changes }).unwrap_err().to_string();

    // assert
    assert!(refused.contains("Change 2"), "{refused}");
    assert_eq!(room.studio.status().tracks, before);
}

#[test]
fn an_edit_never_overwrites_a_knob_that_somebody_turned_meanwhile() {
    // arrange
    let (mut room, track, delay) = with_delay();
    let seen = delay_mix(&mut room);
    let by_hand = Command::SetKnob { track, effect: delay, knob: "mix".to_owned(), value: 7.0 };
    room.run(&[by_hand]);

    // act
    let changes = vec![turn_mix(track, delay, seen, 5.0)];
    let refused = room.studio.execute(Command::EditSong { changes }).unwrap_err().to_string();

    // assert
    assert!(refused.contains("is 7 now"), "{refused}");
    assert_eq!(delay_mix(&mut room), 7.0);
}

#[test]
fn an_edit_leaves_alone_what_somebody_else_changed_meanwhile() {
    // arrange
    let (mut room, track, delay) = with_delay();
    room.run(&[Command::SetVolume { track, value: 6.0 }]);

    // act
    room.run(&[Command::EditSong { changes: vec![turn_mix(track, delay, 3.0, 5.0)] }]);

    // assert
    assert_eq!((volume(&mut room), delay_mix(&mut room)), (6.0, 5.0));
}

#[test]
fn an_edit_knows_a_value_by_its_first_decimal() {
    // arrange
    let (mut room, track, _) = with_delay();
    room.run(&[Command::SetVolume { track, value: 6.27 }]);

    // act
    let changes = vec![Change::SetVolume { track, from: 6.3, to: 5.0 }];
    room.run(&[Command::EditSong { changes }]);

    // assert
    assert_eq!(volume(&mut room), 5.0);
}

#[test]
fn an_edit_has_to_wait_while_you_record() {
    // arrange
    let (mut room, track, _) = with_delay();
    room.run(&[Command::Record]);
    room.wait_until(|status| status.activity == Activity::Recording);

    // act
    let changes = vec![Change::SetVolume { track, from: 0.0, to: 1.0 }];
    let result = room.studio.execute(Command::EditSong { changes });

    // assert
    assert!(result.is_err());
    assert_eq!(volume(&mut room), 0.0);
}

#[test]
fn a_refused_edit_shows_no_problem_in_the_window() {
    // arrange
    let (mut room, track, _) = with_delay();
    let changes = vec![Change::SetVolume { track, from: 9.0, to: 5.0 }];

    // act
    let result = room.studio.execute(Command::EditSong { changes });

    // assert
    assert!(result.is_err());
    assert_eq!(room.studio.status().problem, None);
}

#[test]
fn an_edit_can_only_make_a_track_a_bit_louder() {
    // arrange
    let (mut room, track, _) = with_delay();
    let in_steps = vec![
        Change::SetVolume { track, from: 0.0, to: 2.0 },
        Change::SetVolume { track, from: 2.0, to: 4.0 },
    ];

    // act
    let refused = room.studio.execute(Command::EditSong { changes: in_steps });

    // assert
    assert!(refused.is_err_and(|refused| refused.to_string().contains("at most 2")));
    assert_eq!(volume(&mut room), 0.0);
}

#[test]
fn an_edit_can_make_a_track_silent_at_once() {
    // arrange
    let (mut room, track, _) = with_delay();
    room.run(&[Command::SetVolume { track, value: 10.0 }]);

    // act
    let changes = vec![Change::SetVolume { track, from: 10.0, to: 0.0 }];
    room.run(&[Command::EditSong { changes }]);

    // assert
    assert_eq!(volume(&mut room), 0.0);
}

#[test]
fn an_edit_sets_the_knobs_of_a_new_effect() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = room.studio.active_track;
    let knobs = BTreeMap::from([("mix".to_owned(), 8.0)]);

    // act
    let changes = vec![Change::AddEffect { track, kind: EffectKind::Delay, knobs }];
    room.run(&[Command::EditSong { changes }]);

    // assert
    assert_eq!(delay_mix(&mut room), 8.0);
}

#[test]
fn an_edit_can_move_the_boneshaker_to_another_track() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    for _ in 0..3 {
        room.run(&[Command::AddTrack { instrument: Instrument::Guitar }]);
    }
    let tracks: Vec<u32> = room.studio.status().tracks.iter().map(|track| track.id).collect();
    let (old, new) = (room.studio.status().tracks[0].amp, AmpModel::Boneshaker1);
    for track in &tracks[..3] {
        room.run(&[Command::SetAmp { track: *track, amp: new }]);
    }

    // act
    let to_fourth = Change::SetAmp { track: tracks[3], from: old, to: new };
    let from_first = Change::SetAmp { track: tracks[0], from: new, to: old };
    let one_more = Command::EditSong { changes: vec![to_fourth.clone()] };
    let one_more = room.studio.execute(one_more);
    let moved = room.studio.execute(Command::EditSong { changes: vec![to_fourth, from_first] });

    // assert
    assert!(one_more.is_err() && moved.is_ok());
}

#[test]
fn an_edit_comes_as_json() {
    // act
    let command = r#"{"command": "edit_song", "changes": [
        {"change": "set_volume", "track": 1, "from": 5, "to": 6.5},
        {"change": "add_effect", "track": 1, "kind": "delay"}
    ]}"#;
    let command: Command = serde_json::from_str(command).unwrap();

    // assert
    let knobs = BTreeMap::new();
    let changes = vec![
        Change::SetVolume { track: 1, from: 5.0, to: 6.5 },
        Change::AddEffect { track: 1, kind: EffectKind::Delay, knobs },
    ];
    assert_eq!(command, Command::EditSong { changes });
}

#[test]
fn an_overview_has_the_names_and_bars_of_the_window() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    room.run(&[Command::OpenDemoSong, Command::SetPlayhead { bar: 4 }]);

    // act
    let overview = room.studio.overview();

    // assert
    let chorus = &overview.section_markers[2];
    let marker = room.studio.song().markers[2].beat;
    assert_eq!((overview.playhead_bar, chorus.name.as_deref()), (5, Some("Chorus")));
    assert_eq!(f64::from(chorus.bar - 1) * 4.0, marker);
    let names: Vec<_> = overview.tracks.iter().flat_map(|t| &t.effects).map(|e| e.name).collect();
    assert!(names.contains(&Some("Catacomb")), "{names:?}");
}

#[test]
fn an_overview_rounds_the_knobs() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = room.studio.active_track;
    room.run(&[Command::SetVolume { track, value: 6.27 }]);

    // act
    let overview = room.studio.overview();

    // assert
    assert_eq!(overview.tracks[0].volume, 6.3);
}

#[test]
fn an_overview_leaves_the_level_meters_alone() {
    // arrange
    let mut room = Room::new(Plays::Tone);
    room.run(&[Command::Connect]);
    room.listen_for(0.5);

    // act
    let _ = room.studio.overview();

    // assert
    let levels = room.studio.status().connected.unwrap().input_levels;
    assert!(levels[0] > 0.1, "{levels:?}");
}

#[test]
fn an_overview_of_a_whole_song_is_short() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    room.run(&[Command::OpenDemoSong]);

    // act
    let json = serde_json::to_string(&room.studio.overview()).unwrap();

    // assert
    println!("{} characters", json.len());
    assert!(json.len() < 20_000, "{} characters", json.len());
}

fn with_drum_pattern() -> (Room, u32, crate::PatternOverview) {
    let mut room = Room::new(Plays::Nothing);
    room.run(&[Command::AddTrack { instrument: Instrument::Drums }]);
    let track = room.studio.overview().tracks[1].clone();
    let pattern = track.drums.unwrap().patterns[0].clone();
    (room, track.id, pattern)
}

fn edit(room: &mut Room, changes: Vec<Change>) -> Result<(), Refused> {
    room.studio.execute(Command::EditSong { changes })
}

fn patterns(room: &Room) -> Vec<crate::PatternOverview> {
    room.studio.overview().tracks[1].drums.clone().unwrap().patterns
}

#[test]
fn an_edit_changes_hits_and_undo_brings_them_back() {
    // arrange
    let (mut room, _, before) = with_drum_pattern();
    let (pattern, drum) = (before.id, Drum::Crash);
    let set = |beat, to| Change::SetHit { pattern, drum, beat, from: 0.0, to };

    // act
    edit(&mut room, vec![set(0.0, 0.9), set(2.5, 0.3)]).unwrap();
    let crashes = patterns(&room)[0].hits[&Drum::Crash].clone();
    room.run(&[Command::Undo]);

    // assert
    assert_eq!(crashes, [[0.0, 0.9], [2.5, 0.3]]);
    assert_eq!(patterns(&room), [before]);
}

#[test]
fn an_edit_never_overwrites_a_hit_that_somebody_set_meanwhile() {
    // arrange
    let (mut room, _, seen) = with_drum_pattern();
    let (groove, drum) = (seen.id, Drum::Crash);
    room.run(&[Command::SetHit { groove, drum, beat: 0.0, strength: 0.7 }]);

    // act
    let change = Change::SetHit { pattern: groove, drum, beat: 0.0, from: 0.0, to: 0.0 };
    let refused = edit(&mut room, vec![change]).unwrap_err().to_string();

    // assert
    assert!(refused.contains("is 0.7 now"), "{refused}");
}

#[test]
fn an_edit_refuses_a_hit_after_the_end_of_the_pattern() {
    // arrange
    let (mut room, _, pattern) = with_drum_pattern();
    let beat = f64::from(pattern.pattern_bars) * 4.0;

    // act
    let (pattern, drum) = (pattern.id, Drum::Kick);
    let result = edit(&mut room, vec![Change::SetHit { pattern, drum, beat, from: 0.0, to: 0.7 }]);

    // assert
    assert!(result.is_err());
}

fn kicks(pattern_bars: u32, beats: &[f64]) -> crate::WrittenBeat {
    let hits = beats.iter().map(|beat| [*beat, 0.7]).collect();
    crate::WrittenBeat { pattern_bars, hits: [(Drum::Kick, hits)].into() }
}

#[test]
fn an_edit_replaces_the_whole_beat_of_a_pattern() {
    // arrange
    let (mut room, _, before) = with_drum_pattern();
    let (pattern, from) = (before.id, before.version);

    // act
    let beat = kicks(1, &[2.0, 0.0]);
    edit(&mut room, vec![Change::WritePattern { pattern, from, beat }]).unwrap();

    // assert
    let now = room.studio.overview().tracks[1].drums.clone().unwrap().patterns[0].clone();
    assert_eq!((now.bars, now.pattern_bars), (before.bars, 1));
    assert_eq!(now.hits, [(Drum::Kick, vec![[0.0, 0.7], [2.0, 0.7]])].into());
}

#[test]
fn an_edit_never_replaces_a_beat_that_somebody_changed_meanwhile() {
    // arrange
    let (mut room, _, seen) = with_drum_pattern();
    let (pattern, from) = (seen.id, seen.version);
    let first = Change::WritePattern { pattern, from: from.clone(), beat: kicks(1, &[0.0]) };
    edit(&mut room, vec![first]).unwrap();

    // act
    let second = Change::WritePattern { pattern, from, beat: kicks(1, &[1.0]) };
    let result = edit(&mut room, vec![second]);

    // assert
    let now = room.studio.overview().tracks[1].drums.clone().unwrap().patterns[0].clone();
    assert!(result.is_err());
    assert_eq!(now.hits, [(Drum::Kick, vec![[0.0, 0.7]])].into());
}

#[test]
fn an_edit_refuses_a_beat_with_a_hit_after_its_end() {
    // arrange
    let (mut room, _, seen) = with_drum_pattern();

    // act
    let (pattern, from) = (seen.id, seen.version);
    let result =
        edit(&mut room, vec![Change::WritePattern { pattern, from, beat: kicks(1, &[4.0]) }]);

    // assert
    assert!(result.is_err());
}

#[test]
fn an_edit_makes_room_for_another_pattern() {
    // arrange
    let (mut room, track, first) = with_drum_pattern();

    // act
    let shorter = Change::SetBars { pattern: first.id, from: first.bars, to: 2 };
    let second =
        Change::AddPattern { track, bar: 3, bars: 4, style: Some(Style::HalfTime), beat: None };
    edit(&mut room, vec![shorter, second]).unwrap();

    // assert
    let places: Vec<_> = patterns(&room).iter().map(|p| (p.bar, p.bars)).collect();
    assert_eq!(places, [(1, 2), (3, 4)]);
}

#[test]
fn an_edit_counts_bars_from_1() {
    // arrange
    let (mut room, track, _) = with_drum_pattern();

    // act
    let change =
        Change::AddPattern { track, bar: 0, bars: 1, style: Some(Style::Rock), beat: None };
    let refused = edit(&mut room, vec![change]).unwrap_err().to_string();

    // assert
    assert!(refused.contains("first bar is 1"), "{refused}");
}

#[test]
fn an_edit_changes_the_kit_and_the_length_of_a_beat() {
    // arrange
    let (mut room, track, pattern) = with_drum_pattern();
    let (from, to) = (pattern.pattern_bars, 3 - pattern.pattern_bars);

    // act
    let kit = Change::SetKit { track, from: crate::KitName::Rusty, to: crate::KitName::Ritual };
    let length = Change::SetPatternBars { pattern: pattern.id, from, to };
    edit(&mut room, vec![kit, length]).unwrap();

    // assert
    let drums = room.studio.overview().tracks[1].drums.clone().unwrap();
    assert_eq!((drums.kit, drums.patterns[0].pattern_bars), (crate::KitName::Ritual, to));
}

#[test]
fn an_edit_chooses_a_take_and_takes_a_clip_out() {
    // arrange
    let mut room = Room::new(Plays::Tone);
    for _ in 0..2 {
        room.run(&[Command::Record]);
        room.wait_until(|status| status.beat > 3.0);
        room.run(&[Command::Stop]);
    }
    let clip = room.studio.overview().tracks[0].clips[0].clone();

    // act
    let choose = Change::ChooseTake { clip: clip.id, from: clip.playing, to: clip.takes[0] };
    edit(&mut room, vec![choose.clone()]).unwrap();
    let playing = room.studio.overview().tracks[0].clips[0].playing;
    let again = edit(&mut room, vec![choose]);
    edit(&mut room, vec![Change::RemoveClip { clip: clip.id }]).unwrap();

    // assert
    assert_eq!((clip.takes.len(), playing), (2, clip.takes[0]));
    assert!(again.is_err(), "somebody else chose a take meanwhile");
    assert_eq!(room.studio.overview().tracks[0].clips, []);
}

#[test]
fn an_edit_names_a_section() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    room.run(&[Command::ToggleMarker]);

    // act
    let change = Change::NameSectionMarker { number: 1, from: None, to: "Intro".to_owned() };
    edit(&mut room, vec![change.clone()]).unwrap();
    let again = edit(&mut room, vec![change]);

    // assert
    assert_eq!(room.studio.overview().section_markers[0].name.as_deref(), Some("Intro"));
    assert!(again.is_err(), "it has another name meanwhile");
}

#[test]
fn the_window_tells_what_an_ai_changed() {
    // arrange
    let (mut room, track, delay) = with_delay();

    // act
    let volume = Change::SetVolume { track, from: 0.0, to: 1.0 };
    edit(&mut room, vec![turn_mix(track, delay, 3.0, 5.0), volume]).unwrap();

    // assert
    let text = "AI changed Phantom Limb on Guitar and Volume on Guitar.";
    assert_eq!(room.studio.status().ai_edit.as_deref(), Some(text));
}

#[test]
fn many_changes_by_an_ai_are_only_counted() {
    // arrange
    let (mut room, track, _) = with_delay();

    // act
    let changes = vec![
        Change::SetVolume { track, from: 0.0, to: 1.0 },
        Change::SetMuted { track, on: true },
        Change::SetTempo { from: 240.0, to: 90.0 },
    ];
    edit(&mut room, changes).unwrap();

    // assert
    assert_eq!(room.studio.status().ai_edit.as_deref(), Some("AI made 3 changes."));
}

#[test]
fn what_an_ai_changed_goes_away_after_a_while() {
    // arrange
    let (mut room, track, _) = with_delay();
    edit(&mut room, vec![Change::SetMuted { track, on: true }]).unwrap();

    // act
    room.listen_for(15.0);

    // assert
    assert_eq!(room.studio.status().ai_edit, None);
}

#[test]
fn what_an_ai_changed_goes_away_when_undo_would_take_something_else() {
    // arrange
    let (mut room, track, _) = with_delay();
    edit(&mut room, vec![Change::SetMuted { track, on: true }]).unwrap();

    // act
    room.run(&[Command::SetVolume { track, value: 3.0 }]);

    // assert
    assert_eq!(room.studio.status().ai_edit, None);
}

fn with_demo_song() -> Room {
    let mut room = Room::new(Plays::Nothing);
    room.run(&[Command::OpenDemoSong]);
    room
}

fn pitches(room: &Room, track: u32, bars: Range<u32>) -> Vec<u8> {
    let beats = f64::from(bars.start - 1) * 4.0..f64::from(bars.end - 1) * 4.0;
    let song = room.studio.session.song();
    let notes = song.track(track).unwrap().notes.iter();
    notes.filter(|note| beats.contains(&note.at.0)).map(|note| note.pitch).collect()
}

#[test]
fn an_edit_moves_the_notes_of_some_bars_and_undo_brings_them_back() {
    // arrange
    let mut room = with_demo_song();
    let track = room.studio.overview().tracks[0].id;
    let (before, last) = (pitches(&room, track, 1..37), pitches(&room, track, 37..49));
    let revision = room.studio.status().notes_revision;

    // act
    let change = Change::TransposeNotes { track, bar: 37, bars: 12, semitones: 2 };
    edit(&mut room, vec![change]).unwrap();
    let moved = (pitches(&room, track, 1..37), pitches(&room, track, 37..49));
    let shows_new_tabs = room.studio.status().notes_revision > revision;
    room.run(&[Command::Undo]);

    // assert
    let higher: Vec<u8> = last.iter().map(|pitch| pitch + 2).collect();
    assert_eq!(moved, (before, higher));
    assert!(shows_new_tabs);
    assert_eq!(pitches(&room, track, 37..49), last);
}

#[test]
fn an_edit_refuses_to_move_notes_out_of_range() {
    // arrange
    let mut room = with_demo_song();
    let track = room.studio.overview().tracks[0].id;
    let before = pitches(&room, track, 1..49);

    // act
    let change = Change::TransposeNotes { track, bar: 1, bars: 48, semitones: -100 };
    let result = edit(&mut room, vec![change]);

    // assert
    assert!(result.is_err());
    assert_eq!(pitches(&room, track, 1..49), before);
}

#[test]
fn an_edit_says_when_there_are_no_notes_to_move() {
    // arrange
    let mut room = with_demo_song();
    let drums = room.studio.overview().tracks[5].id;

    // act
    let change = Change::TransposeNotes { track: drums, bar: 1, bars: 4, semitones: 2 };
    let refused = edit(&mut room, vec![change]).unwrap_err().to_string();

    // assert
    assert!(refused.contains("no MIDI notes"), "{refused}");
}

#[test]
fn an_edit_never_makes_a_song_endless() {
    // arrange
    let (mut room, track, before) = with_drum_pattern();

    // act
    let far =
        Change::AddPattern { track, bar: 1_000_000, bars: 1, style: Some(Style::Rock), beat: None };
    let refused = edit(&mut room, vec![far]).unwrap_err().to_string();

    // assert
    assert!(refused.contains("first 500 bars"), "{refused}");
    assert_eq!(patterns(&room), [before]);
}

fn note(beat: f64, pitch: u8) -> crate::WrittenNote {
    crate::WrittenNote { beat, length: 1.0, pitch, strength: 0.7 }
}

#[test]
fn an_edit_replaces_the_notes_of_some_bars_and_leaves_the_others() {
    // arrange
    let mut room = with_demo_song();
    let track = room.studio.overview().tracks[0].id;
    let (before, after) = (pitches(&room, track, 1..5), pitches(&room, track, 7..49));
    let from = Some(room.studio.notes_in(track, 5, 2).unwrap().version);

    // act
    let notes = vec![note(4.0, 45), note(0.0, 40)];
    edit(&mut room, vec![Change::WriteNotes { track, bar: 5, bars: 2, from, notes }]).unwrap();

    // assert
    let written = room.studio.notes_in(track, 5, 2).unwrap().notes;
    assert_eq!(written, [note(0.0, 40), note(4.0, 45)]);
    assert_eq!((pitches(&room, track, 1..5), pitches(&room, track, 7..49)), (before, after));
}

#[test]
fn an_edit_never_overwrites_notes_that_somebody_changed_meanwhile() {
    // arrange
    let mut room = with_demo_song();
    let track = room.studio.overview().tracks[0].id;
    let from = Some(room.studio.notes_in(track, 1, 4).unwrap().version);
    room.run(&[Command::RemoveNotes { track }]);

    // act
    let notes = vec![note(0.0, 40)];
    let result = edit(&mut room, vec![Change::WriteNotes { track, bar: 1, bars: 4, from, notes }]);

    // assert
    assert!(result.is_err());
    assert_eq!(room.studio.notes_in(track, 1, 4).unwrap().notes, []);
}

#[test]
fn an_edit_that_never_looked_only_writes_into_empty_bars() {
    // arrange
    let mut room = with_demo_song();
    let track = room.studio.overview().tracks[0].id;
    let write = |bar| {
        let notes = vec![note(0.0, 40)];
        vec![Change::WriteNotes { track, bar, bars: 1, from: None, notes }]
    };

    // act
    let onto_others = edit(&mut room, write(1));
    let into_empty = edit(&mut room, write(60));

    // assert
    assert!(onto_others.unwrap_err().to_string().contains("get_notes"));
    assert!(into_empty.is_ok());
}

#[test]
fn an_edit_refuses_a_note_that_makes_no_sense() {
    // arrange
    let (mut room, track, _) = with_delay();
    let usual = note(0.0, 40);
    let wrong = [
        crate::WrittenNote { beat: 4.0, ..usual },
        crate::WrittenNote { beat: -1.0, ..usual },
        crate::WrittenNote { length: 0.0, ..usual },
        crate::WrittenNote { length: 1e9, ..usual },
        crate::WrittenNote { pitch: 200, ..usual },
        crate::WrittenNote { strength: 0.0, ..usual },
    ];

    for note in wrong {
        // act
        let (from, notes) = (None, vec![note]);
        let write = Change::WriteNotes { track, bar: 1, bars: 1, from, notes };
        let result = edit(&mut room, vec![write]);

        // assert
        assert!(result.is_err(), "{note:?}");
    }
}

#[test]
fn an_edit_writes_no_notes_on_drums() {
    // arrange
    let (mut room, track, _) = with_drum_pattern();

    // act
    let (from, notes) = (None, vec![note(0.0, 36)]);
    let result = edit(&mut room, vec![Change::WriteNotes { track, bar: 1, bars: 1, from, notes }]);

    // assert
    assert!(result.is_err());
}

fn organ(notes: Vec<crate::WrittenNote>) -> Change {
    let name = Some("Ghost organ".to_owned());
    Change::AddTrack {
        instrument: Instrument::Keys,
        name,
        sound: Some(19),
        volume: None,
        bar: 2,
        notes,
        amp: None,
        effects: Vec::new(),
        kit: None,
        lyrics: Vec::new(),
        patterns: Vec::new(),
    }
}

#[test]
fn an_edit_adds_a_track_with_notes_as_one_step() {
    // arrange
    let (mut room, active, _) = with_delay();

    // act
    edit(&mut room, vec![organ(vec![note(0.0, 60)])]).unwrap();
    let status = room.studio.status();
    let added = room.studio.overview().tracks[1].clone();
    let notes = room.studio.notes_in(added.id, 2, 1).unwrap().notes;
    room.run(&[Command::Undo]);

    // assert
    assert_eq!((added.name.as_str(), added.sound), ("Ghost organ", Some(19)));
    assert_eq!(notes, [note(0.0, 60)]);
    assert_eq!(status.active_track, active, "the person stays on their track");
    assert_eq!(status.ai_edit.as_deref(), Some("AI added the track Ghost organ."));
    assert_eq!(room.studio.status().tracks.len(), 1);
}

#[test]
fn an_edit_adds_drums_that_play_like_those_of_the_window() {
    // arrange
    let (mut room, _, by_hand) = with_drum_pattern();

    // act
    let (name, sound, volume, notes) = (None, None, None, Vec::new());
    let instrument = Instrument::Drums;
    let add = Change::AddTrack {
        instrument,
        name,
        sound,
        volume,
        bar: 1,
        notes,
        amp: None,
        effects: Vec::new(),
        kit: None,
        lyrics: Vec::new(),
        patterns: Vec::new(),
    };
    edit(&mut room, vec![add]).unwrap();

    // assert
    let added = room.studio.overview().tracks[2].drums.clone().unwrap().patterns[0].clone();
    assert_eq!((added.bars, added.hits), (by_hand.bars, by_hand.hits));
}

#[test]
fn drums_play_under_notes_from_the_same_edit() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let (name, sound, volume, notes) = (None, None, None, Vec::new());
    let instrument = Instrument::Drums;
    let add_drums = Change::AddTrack {
        instrument,
        name,
        sound,
        volume,
        bar: 1,
        notes,
        amp: None,
        effects: Vec::new(),
        kit: None,
        lyrics: Vec::new(),
        patterns: Vec::new(),
    };

    // act
    // The organ starts in bar 2, so beat 32 is the start of bar 10.
    edit(&mut room, vec![organ(vec![note(32.0, 60)]), add_drums]).unwrap();

    // assert
    let drums = room.studio.overview().tracks[2].drums.clone().unwrap();
    assert_eq!(drums.patterns[0].bars, 10);
}

fn add_from_json(track: serde_json::Value) -> Change {
    serde_json::from_value(track).unwrap()
}

#[test]
fn an_edit_adds_a_track_with_its_whole_sound_as_one_step() {
    // arrange
    let mut room = Room::new(Plays::Nothing);

    // act
    let add = add_from_json(serde_json::json!({
        "change": "add_track", "instrument": "guitar", "amp": "boneshaker-1",
        "effects": [{"kind": "reverb", "knobs": {"mix": 6}}, {"kind": "gate"}]
    }));
    edit(&mut room, vec![add]).unwrap();
    let added = room.studio.overview().tracks[1].clone();
    room.run(&[Command::Undo]);

    // assert
    let kinds: Vec<_> = added.effects.iter().map(|effect| effect.kind).collect();
    assert_eq!(added.amp, AmpModel::Boneshaker1);
    assert_eq!(kinds, [EffectKind::Gate, EffectKind::Amp, EffectKind::Reverb]);
    assert_eq!(added.effects[2].knobs["mix"], 6.0);
    assert_eq!(room.studio.status().tracks.len(), 1);
}

#[test]
fn an_edit_adds_drums_with_their_own_kit_and_patterns() {
    // arrange
    let mut room = Room::new(Plays::Nothing);

    // act
    let add = add_from_json(serde_json::json!({
        "change": "add_track", "instrument": "drums", "kit": "ritual",
        "patterns": [
            {"bar": 2, "bars": 4, "style": "toms"},
            {"bar": 6, "bars": 1, "beat": {"pattern_bars": 1, "hits": {"crash": [[0, 1]]}}}
        ]
    }));
    edit(&mut room, vec![add]).unwrap();

    // assert
    let drums = room.studio.overview().tracks[1].drums.clone().unwrap();
    let places: Vec<_> = drums.patterns.iter().map(|p| (p.bar, p.bars)).collect();
    assert_eq!((drums.kit, places), (crate::KitName::Ritual, vec![(2, 4), (6, 1)]));
    assert_eq!(drums.patterns[1].hits, [(Drum::Crash, vec![[0.0, 1.0]])].into());
}

#[test]
fn an_edit_gives_only_drums_a_kit_and_patterns() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let kit = serde_json::json!({"change": "add_track", "instrument": "keys", "kit": "ritual"});
    let patterns = serde_json::json!({
        "change": "add_track", "instrument": "keys",
        "patterns": [{"bar": 1, "bars": 1, "style": "rock"}]
    });

    // act
    let results = [kit, patterns].map(|track| edit(&mut room, vec![add_from_json(track)]));

    // assert
    assert!(results.iter().all(Result::is_err), "{results:?}");
    assert_eq!(room.studio.status().tracks.len(), 1);
}

#[test]
fn an_edit_refuses_a_new_pattern_without_a_beat() {
    // arrange
    let (mut room, track, before) = with_drum_pattern();

    // act
    let bar = before.bar + before.bars;
    let add = Change::AddPattern { track, bar, bars: 1, style: None, beat: None };
    let result = edit(&mut room, vec![add]);

    // assert
    assert!(result.is_err());
    assert_eq!(patterns(&room), [before]);
}

#[test]
fn an_edit_copies_the_notes_of_a_section() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    edit(&mut room, vec![organ(vec![note(0.0, 60), note(5.0, 64), note(8.0, 67)])]).unwrap();
    let tracks = vec![room.studio.overview().tracks[1].id];

    // act
    edit(&mut room, vec![Change::CopyBars { tracks: tracks.clone(), bar: 2, bars: 2, to: 10 }])
        .unwrap();

    // assert
    let copy = room.studio.notes_in(tracks[0], 10, 4).unwrap().notes;
    let original = room.studio.notes_in(tracks[0], 2, 4).unwrap().notes;
    assert_eq!(copy, [note(0.0, 60), note(5.0, 64)], "the third one is after these bars");
    assert_eq!(original.len(), 3);
    assert_eq!(room.studio.status().ai_edit.as_deref(), Some("AI changed bars 10 to 11."));
}

#[test]
fn an_edit_copies_a_part_of_a_drum_pattern_that_goes_on_in_the_same_beat() {
    // arrange
    let (mut room, track, before) = with_drum_pattern();
    let beat = kicks(2, &[0.0, 5.0]);
    let write = Change::WritePattern { pattern: before.id, from: before.version, beat };
    edit(&mut room, vec![write]).unwrap();

    // act
    // Bars 2 and 3 start with the second bar of the beat.
    edit(&mut room, vec![Change::CopyBars { tracks: vec![track], bar: 2, bars: 2, to: 9 }])
        .unwrap();

    // assert
    let copy = patterns(&room)[1].clone();
    assert_eq!((copy.bar, copy.bars), (9, 2));
    assert_eq!(copy.hits, [(Drum::Kick, vec![[1.0, 0.7], [4.0, 0.7]])].into());
}

#[test]
fn an_edit_never_copies_over_something() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    edit(&mut room, vec![organ(vec![note(0.0, 60), note(8.0, 67)])]).unwrap();
    let tracks = vec![room.studio.overview().tracks[1].id];

    // act
    let result =
        edit(&mut room, vec![Change::CopyBars { tracks: tracks.clone(), bar: 2, bars: 1, to: 4 }]);

    // assert
    assert!(result.unwrap_err().to_string().contains("Ghost organ has something"));
    assert_eq!(room.studio.notes_in(tracks[0], 4, 1).unwrap().notes, [note(0.0, 67)]);
}

#[test]
fn an_edit_says_when_there_is_nothing_to_copy() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let tracks = vec![room.studio.overview().tracks[0].id];

    // act
    let result = edit(&mut room, vec![Change::CopyBars { tracks, bar: 1, bars: 4, to: 5 }]);

    // assert
    assert!(result.unwrap_err().to_string().contains("no MIDI notes or drum patterns"));
}

#[test]
fn an_edit_refuses_more_tracks_than_a_song_can_have() {
    // arrange
    let mut room = Room::new(Plays::Nothing);

    // act
    let result = edit(&mut room, vec![organ(Vec::new()); 16]);

    // assert
    assert!(result.is_err());
    assert_eq!(room.studio.status().tracks.len(), 1);
}

#[test]
fn an_edit_changes_the_sound_of_the_notes() {
    // arrange
    let (mut room, _, _) = with_delay();
    edit(&mut room, vec![organ(vec![note(0.0, 60)])]).unwrap();
    let track = room.studio.overview().tracks[1].id;

    // act
    edit(&mut room, vec![Change::SetSound { track, from: 19, to: 52 }]).unwrap();

    // assert
    assert_eq!(room.studio.overview().tracks[1].sound, Some(52));
    assert_eq!(room.studio.notes_in(track, 2, 1).unwrap().notes, [note(0.0, 60)]);
}

fn section_markers(room: &Room) -> Vec<(u8, u32, Option<String>)> {
    let markers = room.studio.overview().section_markers;
    markers.into_iter().map(|marker| (marker.number, marker.bar, marker.name)).collect()
}

fn add_section_marker(bar: u32, name: &str) -> Change {
    Change::AddSectionMarker { bar, name: Some(name.to_owned()) }
}

#[test]
fn an_edit_adds_sections_as_one_step() {
    // arrange
    let (mut room, _, _) = with_delay();

    // act
    edit(&mut room, vec![add_section_marker(1, "Intro"), add_section_marker(5, "Verse")]).unwrap();
    let added = section_markers(&room);
    room.run(&[Command::Undo]);

    // assert
    assert_eq!(added, [(1, 1, Some("Intro".to_owned())), (2, 5, Some("Verse".to_owned()))]);
    assert_eq!(section_markers(&room), []);
}

#[test]
fn an_edit_never_replaces_a_section_that_is_there() {
    // arrange
    let (mut room, _, _) = with_delay();
    edit(&mut room, vec![add_section_marker(5, "Mine")]).unwrap();

    // act
    let refused = edit(&mut room, vec![add_section_marker(5, "Chorus")]).unwrap_err().to_string();

    // assert
    assert!(refused.contains("section marker 1 is there already"), "{refused}");
    assert_eq!(section_markers(&room), [(1, 5, Some("Mine".to_owned()))]);
}

#[test]
fn an_edit_refuses_more_sections_than_a_song_can_have() {
    // arrange
    let (mut room, _, _) = with_delay();

    // act
    let result = edit(&mut room, (1..=21).map(|bar| add_section_marker(bar, "Part")).collect());

    // assert
    assert!(result.is_err());
    assert_eq!(section_markers(&room), []);
}

#[test]
fn an_edit_removes_a_section_only_where_it_was_seen() {
    // arrange
    let (mut room, _, _) = with_delay();
    edit(&mut room, vec![add_section_marker(1, "Intro"), add_section_marker(5, "Verse")]).unwrap();

    // act
    let moved_meanwhile = edit(&mut room, vec![Change::RemoveSectionMarker { number: 2, bar: 9 }]);
    edit(&mut room, vec![Change::RemoveSectionMarker { number: 2, bar: 5 }]).unwrap();

    // assert
    assert!(moved_meanwhile.is_err());
    assert_eq!(section_markers(&room), [(1, 1, Some("Intro".to_owned()))]);
}

fn add_voice(volume: f32) -> Change {
    let (name, sound, notes) = (None, None, Vec::new());
    let volume = Some(volume);
    Change::AddTrack {
        instrument: Instrument::Voice,
        name,
        sound,
        volume,
        bar: 1,
        notes,
        amp: None,
        effects: Vec::new(),
        kit: None,
        lyrics: Vec::new(),
        patterns: Vec::new(),
    }
}

#[test]
fn an_edit_adds_a_quiet_track_with_the_usual_input() {
    // arrange
    let (mut by_hand, _, _) = with_delay();
    by_hand.run(&[Command::AddTrack { instrument: Instrument::Voice }]);
    let usual = by_hand.studio.status().tracks[1].settings;
    let (mut room, _, _) = with_delay();

    // act
    edit(&mut room, vec![add_voice(2.5)]).unwrap();

    // assert
    let added = room.studio.status().tracks[1].settings;
    assert_eq!(added, Settings { volume: 2.5, ..usual });
}

#[test]
fn an_edit_adds_no_track_that_is_much_louder_than_usual() {
    // arrange
    let (mut room, _, _) = with_delay();

    // act
    let result = edit(&mut room, vec![add_voice(10.0)]);

    // assert
    assert!(result.is_err_and(|refused| refused.to_string().contains("at most 2")));
}

#[test]
fn an_edit_changes_the_tuning_and_the_open_tuner() {
    // arrange
    let (mut room, track, _) = with_delay();
    room.run(&[Command::Connect, Command::SetTuner { on: true }]);
    let lowest = |room: &mut Room| room.studio.status().tuner.unwrap().strings[0].clone();
    let before = lowest(&mut room);

    // act
    let change = Change::SetTuning { track, from: Tuning::Standard, to: Tuning::DropD };
    edit(&mut room, vec![change.clone()]).unwrap();
    let again = edit(&mut room, vec![change]);

    // assert
    assert_eq!(room.studio.overview().tracks[0].tuning, Some(Tuning::DropD));
    assert_ne!(lowest(&mut room), before);
    assert!(again.is_err(), "it has another tuning meanwhile");
}

#[test]
fn an_edit_refuses_a_tuning_that_the_instrument_does_not_have() {
    // arrange
    let (mut room, _, _) = with_delay();
    room.run(&[Command::AddTrack { instrument: Instrument::Violin }]);
    let track = room.studio.overview().tracks[1].id;

    // act
    let change = Change::SetTuning { track, from: Tuning::Standard, to: Tuning::DropD };
    let result = edit(&mut room, vec![change]);

    // assert
    assert!(result.is_err());
}

#[test]
fn an_edit_renames_a_track() {
    // arrange
    let (mut room, track, _) = with_delay();
    let (from, to) = ("Guitar".to_owned(), "Lead".to_owned());

    // act
    edit(&mut room, vec![Change::RenameTrack { track, from: from.clone(), to }]).unwrap();
    let again = edit(&mut room, vec![Change::RenameTrack { track, from, to: "Solo".to_owned() }]);

    // assert
    assert_eq!(room.studio.overview().tracks[0].name, "Lead");
    assert!(again.is_err(), "it has another name meanwhile");
}

#[test]
fn an_edit_removes_a_track_and_undo_brings_it_back() {
    // arrange
    let mut room = with_demo_song();
    let before = room.studio.overview().tracks;
    let (track, name) = (before[4].id, before[4].name.clone());

    // act
    edit(&mut room, vec![Change::RemoveTrack { track, name }]).unwrap();
    let left = room.studio.overview().tracks.len();
    room.run(&[Command::Undo]);

    // assert
    assert_eq!(left, before.len() - 1);
    assert_eq!(room.studio.overview().tracks, before);
}

#[test]
fn an_edit_never_removes_the_last_track_to_record_on() {
    // arrange
    let (mut room, track, _) = with_delay();

    // act
    let result = edit(&mut room, vec![Change::RemoveTrack { track, name: "Guitar".to_owned() }]);

    // assert
    assert!(result.is_err());
    assert_eq!(room.studio.status().tracks.len(), 1);
}

#[test]
fn an_ai_takes_a_snapshot_with_a_name() {
    // arrange
    let (mut room, track, _) = with_delay();

    // act
    let first = room.studio.take_named_snapshot("Before the choir").unwrap();
    room.run(&[Command::SetVolume { track, value: 4.0 }]);
    let second = room.studio.take_named_snapshot("Before the choir").unwrap();

    // assert
    let status = room.studio.status();
    let names: Vec<_> = status.snapshots.into_iter().map(|snapshot| snapshot.name).collect();
    assert_eq!(first, "Before the choir");
    assert_ne!(first, second, "the first one is still there");
    assert!(names.contains(&first) && names.contains(&second), "{names:?}");
}

#[test]
fn an_ai_renames_the_song_and_the_window_tells() {
    // arrange
    let mut room = Room::new(Plays::Nothing);

    // act
    let name = room.studio.rename_song_for_ai("Song 1", "Bone Choir").unwrap();

    // assert
    let status = room.studio.status();
    assert_eq!((name.as_str(), status.song.as_str()), ("Bone Choir", "Bone Choir"));
    assert_eq!(status.note.as_deref(), Some("AI renamed the song from Song 1 to Bone Choir."));
}

#[test]
fn an_ai_never_renames_a_song_that_it_did_not_see() {
    // arrange
    let mut room = Room::new(Plays::Nothing);

    // act
    let result = room.studio.rename_song_for_ai("Another song", "Bone Choir");

    // assert
    assert!(result.is_err());
    assert_eq!(room.studio.status().song, "Song 1");
}

#[test]
fn an_ai_cannot_take_the_name_of_a_song_away() {
    // arrange
    let mut room = Room::new(Plays::Nothing);

    // act
    let result = room.studio.rename_song_for_ai("Song 1", " ");

    // assert
    assert!(result.is_err());
    assert_eq!(room.studio.status().song, "Song 1");
}

#[test]
fn an_ai_cannot_rename_the_song_while_you_record() {
    // arrange
    let (mut room, _, _) = with_delay();
    let name = room.studio.status().song;
    room.run(&[Command::Record]);

    // act
    let result = room.studio.rename_song_for_ai(&name, "Bone Choir");

    // assert
    assert!(result.is_err());
    assert_eq!(room.studio.status().song, name);
}

fn lufs(room: &mut Room, bars: Range<u32>) -> Vec<(bool, Option<f64>)> {
    let measurement = room.studio.measurement(bars.start, bars.end - bars.start).unwrap();
    let tracks = measurement.run().unwrap().tracks;
    tracks.into_iter().map(|track| (track.is_heard, track.loudness.lufs)).collect()
}

#[test]
fn a_louder_track_measures_louder() {
    // arrange
    let (mut room, track, _) = with_drum_pattern();
    room.run(&[Command::SetVolume { track, value: 4.0 }]);
    let quiet = lufs(&mut room, 1..3)[1].1.unwrap();

    // act
    room.run(&[Command::SetVolume { track, value: 8.0 }]);
    let loud = lufs(&mut room, 1..3)[1].1.unwrap();

    // assert
    // The volume counts with a power of 1.5, so twice as much is 9 dB.
    assert!((loud - quiet - 9.0).abs() < 0.3, "{quiet} and {loud}");
}

#[test]
fn only_the_chosen_bars_are_measured() {
    // arrange
    let (mut room, _, pattern) = with_drum_pattern();

    // act
    let after_the_end = pattern.bars + 3;
    let silent = lufs(&mut room, after_the_end..after_the_end + 2);

    // assert
    assert_eq!(silent[1].1, None);
}

#[test]
fn every_section_is_measured_also_what_comes_before_the_first_marker() {
    // arrange
    let (mut room, _, _) = with_drum_pattern();
    edit(&mut room, vec![add_section_marker(3, "Chorus")]).unwrap();

    // act
    let sections = room.studio.section_measurements().unwrap();

    // assert
    let places: Vec<_> =
        sections.iter().map(|(place, _)| (place.name.as_deref(), place.bar, place.bars)).collect();
    assert_eq!(places, [(None, 1, 2), (Some("Chorus"), 3, 2)]);
}

#[test]
fn an_empty_song_has_no_sections_to_measure() {
    // arrange
    let mut room = Room::new(Plays::Nothing);

    // act
    let result = room.studio.section_measurements();

    // assert
    assert!(result.is_err());
}

#[test]
fn a_muted_track_is_measured_but_not_heard() {
    // arrange
    let (mut room, track, _) = with_drum_pattern();
    room.run(&[Command::SetMuted { track, on: true }]);

    // act
    let measured = room.studio.measurement(1, 2).unwrap().run().unwrap();

    // assert
    assert!(!measured.tracks[1].is_heard && measured.tracks[1].loudness.lufs.is_some());
    assert_eq!(measured.song.lufs, None);
}

#[test]
fn nothing_is_measured_while_you_record() {
    // arrange
    let (mut room, _, _) = with_delay();
    room.run(&[Command::Record]);

    // act
    let result = room.studio.measurement(1, 2);

    // assert
    assert!(result.is_err());
}

#[test]
fn only_a_section_can_be_measured_at_once() {
    // arrange
    let (mut room, _, _) = with_delay();

    // act
    let result = room.studio.measurement(1, 400);

    // assert
    assert!(result.is_err());
}

#[test]
fn an_empty_track_is_silent_also_through_its_amp() {
    // arrange
    let (mut room, track, _) = with_delay();
    room.run(&[Command::SetVolume { track, value: 5.0 }]);

    // act
    let measured = room.studio.measurement(1, 2).unwrap().run().unwrap();

    // assert
    assert_eq!(measured.tracks[0].loudness, crate::Loudness { lufs: None, peak_db: None });
}

/// Writes lyrics for the first voice, and adds one if nobody sings yet. Returns its id.
fn set_lyrics(room: &mut Room, text: &str) -> u32 {
    let voice = |room: &Room| {
        let tracks = room.studio.overview().tracks;
        tracks.iter().find(|track| track.instrument == Instrument::Voice).map(|track| track.id)
    };
    if voice(room).is_none() {
        room.run(&[Command::AddTrack { instrument: Instrument::Voice }]);
    }
    let track = voice(room).unwrap();
    room.run(&[Command::SetLyrics { track, text: text.to_owned() }]);
    track
}

fn lyrics_of(song: &crate::SongView) -> Vec<crate::LyricView> {
    song.tracks.iter().flat_map(|track| track.lyrics.clone()).collect()
}

#[test]
fn a_line_that_you_tap_starts_at_the_beat_you_hear() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = set_lyrics(&mut room, "[Chorus]\nleave the light on");
    room.run(&[Command::SetPlayhead { bar: 10 }, Command::Play]);
    room.wait_until(|status| status.beat > 41.0);

    // act
    room.run(&[Command::StartLyric { track, line: 1 }]);
    let status = room.studio.status();

    // assert
    let line = lyrics_of(&room.studio.song())[1].clone();
    let beat = line.beat.unwrap();
    assert!(beat > 40.0 && beat <= status.beat, "it starts at {beat}");
    assert!(!line.is_guess);
    assert_eq!(status.activity, Activity::Playing);
}

#[test]
fn lyrics_are_still_there_after_a_restart() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = set_lyrics(&mut room, "one\ntwo");
    room.run(&[Command::SetPlayhead { bar: 2 }, Command::StartLyric { track, line: 1 }]);

    // act
    let reopened = open(room.library.path().to_owned(), &room.plays);

    // assert
    let lines: Vec<_> =
        lyrics_of(&reopened.song()).into_iter().map(|line| (line.text, line.beat)).collect();
    assert_eq!(lines, [("one".to_owned(), None), ("two".to_owned(), Some(8.0))]);
}

#[test]
fn undo_takes_back_the_last_line_that_you_tapped() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = set_lyrics(&mut room, "one\ntwo");
    room.run(&[Command::StartLyric { track, line: 0 }, Command::SetPlayhead { bar: 1 }]);
    room.run(&[Command::StartLyric { track, line: 1 }]);

    // act
    room.run(&[Command::Undo]);

    // assert
    let beats: Vec<_> = lyrics_of(&room.studio.song()).iter().map(|line| line.beat).collect();
    assert_eq!(beats, [Some(0.0), None]);
}

#[test]
fn lyrics_stay_as_they_are_while_you_record() {
    // arrange
    let (mut room, _, _) = with_delay();
    let track = set_lyrics(&mut room, "one");
    room.run(&[Command::Record]);

    // act
    let results = [
        room.studio.execute(Command::SetLyrics { track, text: String::new() }),
        room.studio.execute(Command::StartLyric { track, line: 0 }),
        room.studio.execute(Command::ReleaseWord { track, line: 0, word: 0 }),
    ];

    // assert
    assert!(results.iter().all(Result::is_err), "{results:?}");
}

fn lyric(text: &str, beat: Option<f64>) -> crate::WrittenLyric {
    crate::WrittenLyric { text: text.to_owned(), beat, words: Vec::new() }
}

#[test]
fn an_edit_never_replaces_lyrics_that_somebody_changed_meanwhile() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = set_lyrics(&mut room, "");
    let from = room.studio.lyrics(track).unwrap().version;
    set_lyrics(&mut room, "mine");

    // act
    let lines = vec![lyric("yours", None)];
    let result = edit(&mut room, vec![Change::WriteLyrics { track, from, lines }]);

    // assert
    assert!(result.is_err());
    assert_eq!(lyrics_of(&room.studio.song())[0].text, "mine");
}

#[test]
fn an_edit_refuses_lyrics_that_make_no_sense() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = set_lyrics(&mut room, "");
    let from = room.studio.lyrics(track).unwrap().version;
    let wrong = [
        vec![lyric("[Chorus]", Some(0.0))],
        vec![lyric("one", Some(4.0)), lyric("two", Some(4.0))],
        vec![lyric("one", Some(-1.0))],
        vec![lyric("one", Some(f64::NAN))],
        vec![lyric("one\ntwo", None)],
        vec![crate::WrittenLyric { words: vec![(3, 1.0)], ..lyric("one two", None) }],
    ];

    // act
    let results = wrong.map(|lines| {
        edit(&mut room, vec![Change::WriteLyrics { track, from: from.clone(), lines }])
    });

    // assert
    assert!(results.iter().all(Result::is_err), "{results:?}");
}

/// A voice with a note on each of the first beats.
fn with_singer(notes: u8) -> Room {
    let mut room = Room::new(Plays::Nothing);
    let notes = (0..notes).map(|beat| serde_json::json!({"beat": beat, "length": 1, "pitch": 60}));
    let notes: Vec<_> = notes.collect();
    let singer = serde_json::json!({"change": "add_track", "instrument": "voice", "notes": notes});
    edit(&mut room, vec![add_from_json(singer)]).unwrap();
    room
}

fn word_beats(room: &Room, line: usize) -> Vec<Option<f64>> {
    lyrics_of(&room.studio.song())[line].words.iter().map(|word| word.beat).collect()
}

#[test]
fn words_go_to_the_notes_of_the_singer_by_themselves() {
    // arrange
    let mut room = with_singer(4);

    // act
    set_lyrics(&mut room, "lucifer stay");

    // assert
    let line = lyrics_of(&room.studio.song())[0].clone();
    assert_eq!(word_beats(&room, 0), [Some(0.0), Some(3.0)]);
    assert_eq!((line.words[0].end, line.beat, line.is_guess), (Some(3.0), Some(0.0), true));
}

#[test]
fn a_word_moves_to_the_next_note_and_can_be_let_go_again() {
    // arrange
    let mut room = with_singer(4);
    let track = set_lyrics(&mut room, "lucifer stay");

    // act
    room.run(&[Command::MoveWord { track, line: 0, word: 1, notes: -1 }]);
    let moved = lyrics_of(&room.studio.song())[0].words[1].clone();
    room.run(&[Command::ReleaseWord { track, line: 0, word: 1 }]);

    // assert
    assert_eq!((moved.beat, moved.is_set), (Some(2.0), true));
    assert_eq!(word_beats(&room, 0), [Some(0.0), Some(3.0)]);
}

#[test]
fn a_word_moves_only_to_notes_that_are_there() {
    // arrange
    let mut room = with_singer(4);
    let track = set_lyrics(&mut room, "lucifer stay");

    // act
    let commands = [
        Command::MoveWord { track, line: 0, word: 1, notes: 1 },
        Command::MoveWord { track, line: 0, word: 0, notes: -1 },
        Command::MoveWord { track, line: 9, word: 0, notes: 1 },
        Command::PutWord { track, line: 0, word: 0, beat: -1.0 },
        Command::PutWord { track, line: 0, word: 9, beat: 1.0 },
    ];
    let results = commands.map(|command| room.studio.execute(command));

    // assert
    assert!(results.iter().all(Result::is_err), "{results:?}");
}

#[test]
fn each_voice_sings_its_own_lyrics_on_its_own_notes() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let voice = |at: f64, text: &str| {
        add_from_json(serde_json::json!({
            "change": "add_track", "instrument": "voice", "lyrics": [{"text": text}],
            "notes": [{"beat": at, "length": 1, "pitch": 60}]
        }))
    };

    // act
    edit(&mut room, vec![voice(0.0, "lead"), voice(8.0, "choir")]).unwrap();

    // assert
    let sung: Vec<_> =
        lyrics_of(&room.studio.song()).into_iter().map(|line| (line.text, line.beat)).collect();
    assert_eq!(sung, [("lead".to_owned(), Some(0.0)), ("choir".to_owned(), Some(8.0))]);
}

#[test]
fn only_a_voice_has_lyrics_but_another_instrument_never_loses_them() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let guitar = room.studio.active_track;
    let track = set_lyrics(&mut room, "mine");

    // act
    let refused =
        room.studio.execute(Command::SetLyrics { track: guitar, text: "mine".to_owned() });
    room.run(&[Command::SetInstrument { track, instrument: Instrument::Violin }]);

    // assert
    assert!(refused.is_err());
    assert_eq!(room.studio.lyrics(track).unwrap().lines[0].text, "mine");
}

#[test]
fn undo_brings_a_voice_back_with_its_lyrics() {
    // arrange
    let mut room = Room::new(Plays::Nothing);
    let track = set_lyrics(&mut room, "mine");

    // act
    room.run(&[Command::RemoveTrack { track }, Command::Undo]);

    // assert
    assert_eq!(room.studio.lyrics(track).unwrap().lines[0].text, "mine");
}

fn write_notes(room: &mut Room, track: u32, add: Vec<crate::WrittenNote>) {
    room.run(&[Command::EditNotes { track, remove: vec![], add }]);
}

/// The place, the length and the pitch of every note.
fn places(room: &Room, track: u32) -> Vec<(f64, f64, u8)> {
    notes_of(room, track).iter().map(|note| (note.at.0, note.length.0, note.pitch)).collect()
}

#[test]
fn notes_can_be_moved_in_one_step() {
    // arrange
    let (mut room, track) = with_keys();
    write_notes(&mut room, track, vec![note(0.0, 60), note(1.0, 62), note(2.0, 64)]);

    // act
    let (remove, add) = (vec![note(0.0, 60), note(1.0, 62)], vec![note(4.0, 61), note(5.0, 63)]);
    room.run(&[Command::EditNotes { track, remove, add }]);
    let moved = places(&room, track);
    room.run(&[Command::Undo]);

    // assert
    assert_eq!(moved, [(2.0, 1.0, 64), (4.0, 1.0, 61), (5.0, 1.0, 63)]);
    assert_eq!(places(&room, track), [(0.0, 1.0, 60), (1.0, 1.0, 62), (2.0, 1.0, 64)]);
}

#[test]
fn a_note_that_changed_meanwhile_is_not_overwritten() {
    // arrange
    let (mut room, track) = with_keys();
    write_notes(&mut room, track, vec![note(0.0, 60)]);
    let louder = crate::WrittenNote { strength: 0.9, ..note(0.0, 60) };
    room.run(&[Command::EditNotes { track, remove: vec![note(0.0, 60)], add: vec![louder] }]);

    // act
    let (remove, add) = (vec![note(0.0, 60)], vec![note(4.0, 60)]);
    let result = room.studio.execute(Command::EditNotes { track, remove, add });

    // assert
    assert!(result.is_err());
    assert_eq!(notes_of(&room, track)[0].strength, 0.9);
    assert_eq!(notes_of(&room, track).len(), 1);
}

#[test]
fn two_equal_notes_never_lie_on_top_of_each_other() {
    // arrange
    let (mut room, track) = with_keys();
    write_notes(&mut room, track, vec![note(0.0, 60), note(4.0, 60)]);

    // act
    let longer = crate::WrittenNote { length: 2.0, ..note(4.0, 60) };
    room.run(&[Command::EditNotes { track, remove: vec![note(0.0, 60)], add: vec![longer] }]);

    // assert
    assert_eq!(places(&room, track), [(4.0, 2.0, 60)]);
}

#[test]
fn a_note_has_to_be_in_the_song_and_in_the_range_of_midi() {
    // arrange
    let (mut room, track) = with_keys();
    let written = note(0.0, 60);
    let wrong = [
        crate::WrittenNote { beat: -1.0, ..written },
        crate::WrittenNote { beat: f64::NAN, ..written },
        crate::WrittenNote { beat: 1e9, ..written },
        crate::WrittenNote { pitch: 128, ..written },
        crate::WrittenNote { strength: 0.0, ..written },
        crate::WrittenNote { length: f64::INFINITY, ..written },
    ];

    // act
    let results = wrong.map(|wrong| {
        room.studio.execute(Command::EditNotes { track, remove: vec![], add: vec![wrong] })
    });

    // assert
    assert!(results.iter().all(Result::is_err), "{results:?}");
    assert_eq!(notes_of(&room, track), []);
}

#[test]
fn a_drum_track_has_no_single_notes() {
    // arrange
    let mut room = with_demo_song();
    let track = room.studio.overview().tracks[5].id;

    // act
    let result =
        room.studio.execute(Command::EditNotes { track, remove: vec![], add: vec![note(0.0, 60)] });

    // assert
    assert!(result.is_err());
    assert_eq!(notes_of(&room, track), []);
}

#[test]
fn quantizing_moves_notes_to_the_grid_and_keeps_their_length() {
    // arrange
    let (mut room, track) = with_keys();
    let (early, late) = (note(0.9, 60), note(2.2, 62));
    write_notes(&mut room, track, vec![early, late, note(3.1, 64)]);

    // act
    let notes = vec![early, late];
    room.run(&[Command::QuantizeNotes { track, notes, grid: 0.5, strength: 1.0 }]);

    // assert
    assert_eq!(places(&room, track), [(1.0, 1.0, 60), (2.0, 1.0, 62), (3.1, 1.0, 64)]);
}

#[test]
fn quantizing_by_half_keeps_half_of_the_feel() {
    // arrange
    let (mut room, track) = with_keys();
    write_notes(&mut room, track, vec![note(1.25, 60)]);

    // act
    let notes = vec![note(1.25, 60)];
    room.run(&[Command::QuantizeNotes { track, notes, grid: 1.0, strength: 0.5 }]);

    // assert
    assert_eq!(places(&room, track), [(1.125, 1.0, 60)]);
}

#[test]
fn quantizing_never_swallows_a_note() {
    // arrange
    let (mut room, track) = with_keys();
    write_notes(&mut room, track, vec![note(1.0, 60), note(1.1, 60), note(1.2, 60)]);

    // act
    let notes = vec![note(1.1, 60), note(1.2, 60)];
    room.run(&[Command::QuantizeNotes { track, notes, grid: 1.0, strength: 1.0 }]);

    // assert
    assert_eq!(places(&room, track), [(1.0, 1.0, 60), (1.1, 1.0, 60), (1.2, 1.0, 60)]);
}

#[test]
fn the_window_sees_how_hard_a_note_is_played() {
    // arrange
    let (mut room, track) = with_keys();

    // act
    write_notes(&mut room, track, vec![note(0.0, 60)]);

    // assert
    assert_eq!(room.studio.notes().tracks[0].notes[0].strength, 0.7);
}
