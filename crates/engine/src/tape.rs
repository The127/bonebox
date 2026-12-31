use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// The last minutes of the input. The audio thread writes all the time, and any
/// other thread can read a part of it later.
///
/// Every frame has a number that counts up from the start of the engine. A
/// recording is nothing but a range of these numbers.
pub struct Tape {
    samples: Box<[AtomicU32]>,
    written: AtomicU64,
}

impl Tape {
    pub(crate) fn new(frames: usize) -> Self {
        Self {
            samples: (0..frames).map(|_| AtomicU32::new(0)).collect(),
            written: AtomicU64::new(0),
        }
    }

    /// Only the audio thread may call this.
    pub(crate) fn push(&self, sample: f32) {
        let frame = self.written.load(Ordering::Relaxed);
        self.samples[self.slot(frame)].store(sample.to_bits(), Ordering::Relaxed);
        self.written.store(frame + 1, Ordering::Release);
    }

    /// The number of the next frame.
    #[must_use]
    pub fn end(&self) -> u64 {
        self.written.load(Ordering::Acquire)
    }

    /// The oldest frame that is still there.
    #[must_use]
    pub fn start(&self) -> u64 {
        self.end().saturating_sub(self.samples.len() as u64)
    }

    /// Copies the frames from `first` into `out`. Returns `false` if some of
    /// them weren't recorded yet or were overwritten.
    #[must_use]
    pub fn read(&self, first: u64, out: &mut [f32]) -> bool {
        if first < self.start() || first + out.len() as u64 > self.end() {
            return false;
        }
        for (frame, sample) in (first..).zip(out.iter_mut()) {
            *sample = f32::from_bits(self.samples[self.slot(frame)].load(Ordering::Acquire));
        }
        // The audio thread may have caught up with us while we copied. The slot
        // after the last one can already be half way to its new value.
        first > self.start() || self.end() < self.samples.len() as u64
    }

    fn slot(&self, frame: u64) -> usize {
        usize::try_from(frame % self.samples.len() as u64).expect("a slot is below the length")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tape(frames: usize, samples: &[f32]) -> Tape {
        let tape = Tape::new(frames);
        for &sample in samples {
            tape.push(sample);
        }
        tape
    }

    #[test]
    fn gives_back_a_part_of_what_was_played() {
        // arrange
        let tape = tape(8, &[1.0, 2.0, 3.0, 4.0]);
        let mut out = [0.0; 2];

        // act
        let complete = tape.read(1, &mut out);

        // assert
        assert!(complete);
        assert_eq!(out, [2.0, 3.0]);
    }

    #[test]
    fn keeps_the_newest_frames_when_it_is_full() {
        // arrange
        let tape = tape(4, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        let mut out = [0.0; 3];

        // act
        let complete = tape.read(3, &mut out);

        // assert
        assert!(complete);
        assert_eq!(out, [4.0, 5.0, 6.0]);
    }

    #[test]
    fn refuses_frames_that_are_gone_or_not_there_yet() {
        // arrange
        let tape = tape(4, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);

        // act
        let gone = tape.read(1, &mut [0.0; 2]);
        let not_yet = tape.read(5, &mut [0.0; 2]);

        // assert
        assert!(!gone);
        assert!(!not_yet);
    }
}
