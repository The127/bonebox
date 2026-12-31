use std::sync::Arc;

use rtrb::{Consumer, Producer};

use crate::amp::Amp;
use crate::controls::{Controls, Input, Levels};
use crate::deck::Order;
use crate::tape::Tape;
use crate::transport::{Moment, Roll, Transport};

/// Turns one block of input into one block of output on the audio thread.
pub struct Processor {
    pub(crate) sample_rate: f64,
    pub(crate) controls: Arc<Controls>,
    pub(crate) tape: Arc<Tape>,
    pub(crate) live_amp: Amp,
    /// Recordings are stored without the amp, so they need one of their own.
    pub(crate) recording_amp: Amp,
    pub(crate) transport: Option<Transport>,
    pub(crate) orders: Consumer<Order>,
    pub(crate) used_rolls: Producer<Box<Roll>>,
}

impl Processor {
    /// Asks `read` for a sample by frame and channel, and gives `write` the
    /// result of each frame.
    pub fn process(
        &mut self,
        frames: usize,
        read: impl Fn(usize, usize) -> f32,
        mut write: impl FnMut(usize, f32),
    ) {
        self.follow_orders();
        let gain = self.controls.gain();
        let volume = self.controls.volume();
        let click_on = self.controls.click();
        let channel = self.controls.input().channel();
        let mut levels = Levels::default();

        for frame in 0..frames {
            let inputs: [f32; Input::COUNT] = std::array::from_fn(|c| read(frame, c));
            self.tape.push(inputs[channel]);

            let moment = match &mut self.transport {
                Some(transport) => transport.next(click_on),
                None => Moment::default(),
            };
            let live = self.live_amp.process(inputs[channel], gain, volume);
            let recording = self.recording_amp.process(moment.recording, gain, volume);
            let output = (live + recording + moment.click).clamp(-1.0, 1.0);
            write(frame, output);

            for (peak, sample) in levels.inputs.iter_mut().zip(inputs) {
                *peak = peak.max(sample.abs());
            }
            levels.output = levels.output.max(output.abs());
        }

        self.controls.report(levels);
        self.controls.note_playing(levels.inputs[channel], self.tape.end(), self.sample_rate);
        self.controls.set_position(self.transport.as_ref().map(Transport::position));
    }

    fn follow_orders(&mut self) {
        while let Ok(order) = self.orders.pop() {
            let next = match order {
                Order::Roll { number, roll } => {
                    self.controls.set_roll_start(number, self.tape.end());
                    Some(Transport::new(roll, self.sample_rate))
                }
                Order::Halt => None,
            };
            if let Some(old) = std::mem::replace(&mut self.transport, next)
                && let Err(rtrb::PushError::Full(roll)) = self.used_rolls.push(old.roll)
            {
                // Losing a little memory is better than a crack in the sound.
                std::mem::forget(roll);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use assert_no_alloc::{AllocDisabler, assert_no_alloc};

    use super::*;
    use crate::deck::Deck;
    use crate::transport::Part;

    #[global_allocator]
    static ALLOCATOR: AllocDisabler = AllocDisabler;

    fn wave(frame: usize) -> f32 {
        if frame % 100 < 50 { 0.5 } else { -0.5 }
    }

    #[test]
    fn plays_only_the_chosen_input() {
        // arrange
        let (deck, mut processor) = Deck::new(48_000.0, Input::One, 0.5, 1.0);
        let second_only = |frame, channel| if channel == 1 { wave(frame) } else { 0.0 };

        // act
        processor.process(4_800, second_only, |_, _| {});
        let on_first = deck.take_levels();
        deck.set_input(Input::Two);
        processor.process(4_800, second_only, |_, _| {});
        let on_second = deck.take_levels();

        // assert
        assert!(on_first.output < 0.2 && on_first.inputs == [0.0, 0.5]);
        assert!(on_second.output > 0.2);
    }

    #[test]
    fn never_allocates_memory() {
        // arrange
        let (mut deck, mut processor) = Deck::new(48_000.0, Input::One, 1.0, 1.0);
        let part = Part { start: 0, source: vec![0.5; 64].into(), frames: 0..64 };
        let roll = Roll { frames_per_beat: 100.0, parts: vec![part], ..Roll::default() };
        let mut output = [0.0; 64];
        deck.roll(roll.clone());
        deck.roll(roll);
        deck.halt();

        // act
        assert_no_alloc(|| {
            processor.process(64, |f, _| wave(f), |f, sample| output[f] = sample);
        });

        // assert
        assert!(output.iter().any(|sample| *sample != 0.0));
    }

    /// Plays the click into the input again, late by a known delay, like a
    /// player who hears it and plays exactly on it.
    #[test]
    fn a_take_shifted_by_the_delay_lies_exactly_on_the_beat() {
        // arrange
        const DELAY: usize = 700;
        const BLOCK: usize = 64;
        let (mut deck, mut processor) = Deck::new(48_000.0, Input::One, 0.0, 0.0);
        deck.set_click(true);
        processor.process(BLOCK * 3, |_, _| 0.0, |_, _| {});
        let mut heard = vec![0.0_f32; DELAY];
        let number = deck.roll(Roll { frames_per_beat: 12_000.0, ..Roll::default() });

        // act
        for block in 0..1_000 {
            let input = heard[block * BLOCK..(block + 1) * BLOCK].to_vec();
            processor.process(BLOCK, |f, _| input[f], |_, sample| heard.push(sample));
        }

        // assert
        let first = deck.roll_start(number).unwrap() + DELAY as u64;
        let mut take = vec![0.0; 30_000];
        assert!(deck.tape().read(first, &mut take));
        let onsets: Vec<_> = (1..take.len())
            .filter(|&f| take[f] != 0.0 && take[f.saturating_sub(100)..f].iter().all(|s| *s == 0.0))
            .collect();
        assert_eq!(onsets, [1, 12_001, 24_001], "a click starts at zero and is heard one later");
    }
}
