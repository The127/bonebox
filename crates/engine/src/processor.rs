use std::sync::Arc;

use crate::amp::Amp;
use crate::controls::{Controls, Input, Levels};

/// Turns one block of input into one block of output on the audio thread.
pub(crate) struct Processor {
    controls: Arc<Controls>,
    amp: Amp,
}

impl Processor {
    pub(crate) fn new(sample_rate: f64, controls: Arc<Controls>) -> Self {
        Self { controls, amp: Amp::new(sample_rate) }
    }

    /// Asks `read` for a sample by frame and channel, and gives `write` the
    /// result of each frame.
    pub(crate) fn process(
        &mut self,
        frames: usize,
        read: impl Fn(usize, usize) -> f32,
        mut write: impl FnMut(usize, f32),
    ) {
        let gain = self.controls.gain();
        let volume = self.controls.volume();
        let channel = self.controls.input().channel();
        let mut levels = Levels::default();

        for frame in 0..frames {
            let inputs: [f32; Input::COUNT] = std::array::from_fn(|c| read(frame, c));
            let output = self.amp.process(inputs[channel], gain, volume);
            write(frame, output);

            for (peak, sample) in levels.inputs.iter_mut().zip(inputs) {
                *peak = peak.max(sample.abs());
            }
            levels.output = levels.output.max(output.abs());
        }

        self.controls.report(levels);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use assert_no_alloc::{AllocDisabler, assert_no_alloc};

    #[global_allocator]
    static ALLOCATOR: AllocDisabler = AllocDisabler;

    fn wave(frame: usize) -> f32 {
        if frame % 100 < 50 { 0.5 } else { -0.5 }
    }

    #[test]
    fn plays_only_the_chosen_input() {
        // arrange
        let controls = Arc::new(Controls::new(Input::One, 0.5, 1.0));
        let mut processor = Processor::new(48_000.0, Arc::clone(&controls));
        let second_only = |frame, channel| if channel == 1 { wave(frame) } else { 0.0 };

        // act
        processor.process(4_800, second_only, |_, _| {});
        let on_first = controls.take_levels();
        controls.set_input(Input::Two);
        processor.process(4_800, second_only, |_, _| {});
        let on_second = controls.take_levels();

        // assert
        assert!(on_first.output < 0.2 && on_first.inputs == [0.0, 0.5]);
        assert!(on_second.output > 0.2);
    }

    #[test]
    fn never_allocates_memory() {
        // act
        let controls = Arc::new(Controls::new(Input::One, 1.0, 1.0));
        let mut processor = Processor::new(48_000.0, controls);
        let mut output = [0.0; 64];

        // assert
        assert_no_alloc(|| {
            processor.process(64, |f, _| wave(f), |f, sample| output[f] = sample);
        });
    }
}
