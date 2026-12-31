use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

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
}

impl Controls {
    pub(crate) fn new(input: Input, gain: f32, volume: f32) -> Self {
        let controls = Self {
            gain: AtomicF32::default(),
            volume: AtomicF32::default(),
            input: AtomicU32::default(),
            input_peaks: Default::default(),
            output_peak: AtomicF32::default(),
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
}
