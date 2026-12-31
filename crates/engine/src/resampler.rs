use std::collections::VecDeque;

use crate::chain::BLOCK;

/// Changes the sample rate of a stream, with a curve through four samples. It's meant for a
/// guitar in front of a distortion, which has hardly anything where this isn't exact.
pub(crate) struct Resampler {
    /// How far to go in the input for each sample of the output.
    step: f64,
    /// The place of the next output between the two samples in the middle.
    place: f64,
    waiting: VecDeque<f32>,
}

impl Resampler {
    pub(crate) fn new(from: f64, to: f64) -> Self {
        let mut waiting = VecDeque::with_capacity(16 * BLOCK);
        // Blocks don't divide evenly, so there has to be something left at the end of each.
        waiting.extend([0.0; 8]);
        Self { step: from / to, place: 0.0, waiting }
    }

    pub(crate) fn push(&mut self, samples: &[f32]) {
        self.waiting.extend(samples);
    }

    /// The next sample, or `None` until there is more input.
    pub(crate) fn pop(&mut self) -> Option<f32> {
        while self.place >= 1.0 {
            if self.waiting.len() <= 4 {
                return None;
            }
            self.waiting.pop_front();
            self.place -= 1.0;
        }
        let at = |index: usize| self.waiting.get(index).copied();
        let (before, from, to, after) = (at(0)?, at(1)?, at(2)?, at(3)?);
        #[expect(clippy::cast_possible_truncation, reason = "between 0 and 1")]
        let place = self.place as f32;
        self.place += self.step;
        let slope = (to - before) / 2.0;
        let square = before - 2.5 * from + 2.0 * to - after / 2.0;
        let cube = (after - before) / 2.0 + 1.5 * (from - to);
        Some(((cube * place + square) * place + slope) * place + from)
    }
}
