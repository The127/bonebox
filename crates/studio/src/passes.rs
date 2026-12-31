use std::ops::Range;

/// The start of a roll through the song, seen from the tape.
#[derive(Clone, Debug)]
pub(crate) struct RollMap {
    /// The tape frame at which the roll started.
    pub(crate) tape_start: u64,
    /// The song position at which it started.
    pub(crate) from: i64,
    /// The part of the song that repeats.
    pub(crate) repeat: Option<Range<i64>>,
    /// How many frames later the tape gets a note than the song position it was
    /// played to.
    pub(crate) delay: u64,
}

/// One run through the recorded place.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pass {
    pub(crate) tape: Range<u64>,
    pub(crate) start: i64,
}

impl RollMap {
    /// The tape frame of the first time that the song was at `position`.
    pub(crate) fn tape_at(&self, position: i64) -> u64 {
        (self.tape_start + self.delay).saturating_add_signed(position - self.from)
    }

    /// Cuts a range of the tape at each jump back of the repeat. Whatever lies
    /// before `earliest` in the song is the count-in and falls away.
    pub(crate) fn passes(&self, tape: Range<u64>, earliest: i64) -> Vec<Pass> {
        let mut passes = Vec::new();
        let mut run_start = self.from;
        let mut run_tape = self.tape_start + self.delay;
        loop {
            let run_end = self
                .repeat
                .as_ref()
                .filter(|repeat| run_start < repeat.end)
                .map(|repeat| run_tape.saturating_add_signed(repeat.end - run_start));

            let audible = tape_in_run(run_start, run_tape, earliest);
            let first = tape.start.max(audible);
            let last = run_end.map_or(tape.end, |end| tape.end.min(end));
            if first < last {
                let start = run_start + (first - run_tape).cast_signed();
                passes.push(Pass { tape: first..last, start });
            }
            match (&self.repeat, run_end) {
                (Some(repeat), Some(end)) if end < tape.end => {
                    run_start = repeat.start;
                    run_tape = end;
                }
                _ => return passes,
            }
        }
    }
}

fn tape_in_run(run_start: i64, run_tape: u64, position: i64) -> u64 {
    run_tape.saturating_add_signed((position - run_start).max(0))
}

/// The pass that should play: the newest complete one, or else the newest.
pub(crate) fn best(passes: &[Pass]) -> usize {
    let length = |pass: &Pass| pass.tape.end - pass.tape.start;
    let longest = passes.iter().map(length).max().unwrap_or(0);
    passes.iter().rposition(|pass| length(pass) == longest).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_off_the_count_in_and_shifts_by_the_delay() {
        // arrange
        let map = RollMap { tape_start: 1_000, from: -400, repeat: None, delay: 30 };

        // act
        let passes = map.passes(1_000..2_000, 0);

        // assert
        assert_eq!(passes, [Pass { tape: 1_430..2_000, start: 0 }]);
    }

    #[test]
    fn every_run_through_the_loop_is_a_pass() {
        // arrange
        let map = RollMap { tape_start: 0, from: 60, repeat: Some(100..200), delay: 10 };

        // act
        let passes = map.passes(0..400, 100);

        // assert
        assert_eq!(
            passes,
            [
                Pass { tape: 50..150, start: 100 },
                Pass { tape: 150..250, start: 100 },
                Pass { tape: 250..350, start: 100 },
                Pass { tape: 350..400, start: 100 },
            ]
        );
        assert_eq!(best(&passes), 2, "the last one isn't complete");
    }

    #[test]
    fn something_kept_from_the_middle_gets_its_place_in_the_song() {
        // arrange
        let map = RollMap { tape_start: 1_000, from: 0, repeat: None, delay: 0 };

        // act
        let passes = map.passes(1_500..1_800, 0);

        // assert
        assert_eq!(passes, [Pass { tape: 1_500..1_800, start: 500 }]);
    }
}
