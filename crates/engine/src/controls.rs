use std::ops::Range;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64};

/// Quieter input counts as a pause. The hum of a guitar stays below it.
const PLAYING_LEVEL: f32 = 0.015;
const LONG_PAUSE_SECONDS: f64 = 5.0;
const NOTHING: u64 = u64::MAX;
const NOT_RUNNING: i64 = i64::MIN;

/// The socket of the audio interface that the guitar is plugged into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// The first input.
    One,
    /// The second input.
    Two,
}

impl Input {
    pub(crate) const COUNT: usize = 2;

    pub(crate) fn channel(self) -> usize {
        match self {
            Self::One => 0,
            Self::Two => 1,
        }
    }
}

/// The highest peaks since the last time someone asked, where 1 is full scale.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Levels {
    /// The peak of each input.
    pub inputs: [f32; 2],
    /// The peak of what goes to the speakers.
    pub output: f32,
}

/// What the audio thread and the rest of the app share. Everything is atomic,
/// so neither side ever waits for the other.
pub(crate) struct Controls {
    gain: AtomicF32,
    volume: AtomicF32,
    input: AtomicU32,
    input_peaks: [AtomicF32; Input::COUNT],
    output_peak: AtomicF32,
    click: AtomicBool,
    position: AtomicI64,
    roll_number: AtomicU64,
    roll_start: AtomicU64,
    phrase_start: AtomicU64,
    phrase_end: AtomicU64,
}

impl Controls {
    pub(crate) fn new(input: Input, gain: f32, volume: f32) -> Self {
        let controls = Self {
            gain: AtomicF32::default(),
            volume: AtomicF32::default(),
            input: AtomicU32::default(),
            input_peaks: Default::default(),
            output_peak: AtomicF32::default(),
            click: AtomicBool::new(true),
            position: AtomicI64::new(NOT_RUNNING),
            roll_number: AtomicU64::new(0),
            roll_start: AtomicU64::new(0),
            phrase_start: AtomicU64::new(NOTHING),
            phrase_end: AtomicU64::new(0),
        };
        controls.set_input(input);
        controls.set_gain(gain);
        controls.set_volume(volume);
        controls
    }

    pub(crate) fn set_gain(&self, gain: f32) {
        self.gain.set(gain.clamp(0.0, 1.0));
    }

    pub(crate) fn set_volume(&self, volume: f32) {
        self.volume.set(volume.clamp(0.0, 1.0));
    }

    pub(crate) fn set_input(&self, input: Input) {
        let channel = match input {
            Input::One => 0,
            Input::Two => 1,
        };
        self.input.store(channel, Relaxed);
    }

    pub(crate) fn gain(&self) -> f32 {
        self.gain.get()
    }

    pub(crate) fn volume(&self) -> f32 {
        self.volume.get()
    }

    pub(crate) fn input(&self) -> Input {
        if self.input.load(Relaxed) == 0 { Input::One } else { Input::Two }
    }

    pub(crate) fn set_click(&self, on: bool) {
        self.click.store(on, Relaxed);
    }

    pub(crate) fn click(&self) -> bool {
        self.click.load(Relaxed)
    }

    pub(crate) fn set_position(&self, position: Option<i64>) {
        self.position.store(position.unwrap_or(NOT_RUNNING), Relaxed);
    }

    pub(crate) fn position(&self) -> Option<i64> {
        Some(self.position.load(Relaxed)).filter(|position| *position != NOT_RUNNING)
    }

    pub(crate) fn set_roll_start(&self, number: u64, tape_frame: u64) {
        self.roll_start.store(tape_frame, Relaxed);
        self.roll_number.store(number, Release);
    }

    pub(crate) fn roll_start(&self, number: u64) -> Option<u64> {
        (self.roll_number.load(Acquire) == number).then(|| self.roll_start.load(Relaxed))
    }

    /// Notices when someone starts to play after a long pause.
    pub(crate) fn note_playing(&self, level: f32, tape_end: u64, sample_rate: f64) {
        if level < PLAYING_LEVEL {
            return;
        }
        #[expect(clippy::cast_precision_loss, reason = "a pause is short")]
        let pause = tape_end.saturating_sub(self.phrase_end.load(Relaxed)) as f64 / sample_rate;
        if self.phrase_start.load(Relaxed) == NOTHING || pause > LONG_PAUSE_SECONDS {
            // A quarter of a second earlier, so that a soft first note is in it.
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "small")]
            let lead = (sample_rate / 4.0) as u64;
            self.phrase_start.store(tape_end.saturating_sub(lead), Relaxed);
        }
        self.phrase_end.store(tape_end, Relaxed);
    }

    pub(crate) fn phrase(&self) -> Option<Range<u64>> {
        let start = self.phrase_start.load(Relaxed);
        (start != NOTHING).then(|| start..self.phrase_end.load(Relaxed).max(start))
    }

    pub(crate) fn end_phrase(&self) {
        self.phrase_start.store(NOTHING, Relaxed);
    }

    pub(crate) fn report(&self, levels: Levels) {
        for (peak, level) in self.input_peaks.iter().zip(levels.inputs) {
            peak.raise(level);
        }
        self.output_peak.raise(levels.output);
    }

    pub(crate) fn take_levels(&self) -> Levels {
        Levels {
            inputs: [self.input_peaks[0].take(), self.input_peaks[1].take()],
            output: self.output_peak.take(),
        }
    }
}

#[derive(Default)]
struct AtomicF32(AtomicU32);

impl AtomicF32 {
    fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }

    fn set(&self, value: f32) {
        self.0.store(value.to_bits(), Relaxed);
    }

    /// Positive floats sort like their bits, so the integer maximum works.
    fn raise(&self, value: f32) {
        self.0.fetch_max(value.abs().to_bits(), Relaxed);
    }

    fn take(&self) -> f32 {
        f32::from_bits(self.0.swap(0, Relaxed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_keep_the_highest_peak_until_they_are_taken() {
        // arrange
        let controls = Controls::new(Input::One, 0.5, 0.5);
        for level in [0.2, 0.7, 0.3] {
            controls.report(Levels { inputs: [level, 0.0], output: level });
        }

        // act
        let first = controls.take_levels();
        let second = controls.take_levels();

        // assert
        assert_eq!(first, Levels { inputs: [0.7, 0.0], output: 0.7 });
        assert_eq!(second, Levels::default());
    }

    #[test]
    fn settings_stay_in_range() {
        // act
        let controls = Controls::new(Input::Two, 7.0, -1.0);

        // assert
        assert_eq!((controls.gain(), controls.volume()), (1.0, 0.0));
        assert_eq!(controls.input(), Input::Two);
    }

    #[test]
    fn a_phrase_starts_after_a_long_pause() {
        // arrange
        let controls = Controls::new(Input::One, 0.5, 0.5);

        // act
        controls.note_playing(0.5, 1_000, 1_000.0);
        controls.note_playing(0.5, 4_000, 1_000.0);
        let short_pause = controls.phrase();
        controls.note_playing(0.001, 20_000, 1_000.0);
        controls.note_playing(0.5, 21_000, 1_000.0);
        let long_pause = controls.phrase();

        // assert
        assert_eq!(short_pause, Some(750..4_000));
        assert_eq!(long_pause, Some(20_750..21_000));
    }
}
