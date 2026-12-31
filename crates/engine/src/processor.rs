use std::sync::Arc;

use rtrb::{Consumer, Producer};

use crate::chain::{BLOCK, Place};
use crate::controls::{Controls, Input, Levels, MAX_TRACKS};
use crate::deck::{LIVE, OneShot, Order, PLACES, Used};
use crate::tape::Tape;
use crate::transport::Transport;
use crate::voices::Voices;

/// Turns one block of input into one block of output on the audio thread.
pub struct Processor {
    pub(crate) sample_rate: f64,
    pub(crate) controls: Arc<Controls>,
    pub(crate) tape: Arc<Tape>,
    /// The chain of each track and the one that you hear yourself through. Recordings are
    /// stored without it, so each track needs its own.
    pub(crate) places: [Place; PLACES],
    /// How loud each track is after its chain.
    pub(crate) track_levels: [f32; MAX_TRACKS],
    pub(crate) transport: Option<Transport>,
    pub(crate) orders: Consumer<Order>,
    pub(crate) hit: Option<OneShot>,
    pub(crate) voices: Voices,
    pub(crate) used: Producer<Used>,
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
        let click_on = self.controls.click();
        let channel = self.controls.input().channel();
        let mut levels = Levels::default();

        for first in (0..frames).step_by(BLOCK) {
            let frames = first..frames.min(first + BLOCK);
            let count = frames.len();
            let mut blocks = [[0.0; BLOCK]; PLACES];
            let mut track_levels = [[0.0; BLOCK]; MAX_TRACKS];
            let mut song = [0.0; BLOCK];

            for (frame, click) in frames.clone().zip(&mut song) {
                let inputs: [f32; Input::COUNT] = std::array::from_fn(|c| read(frame, c));
                self.tape.push(inputs[channel]);
                for (peak, sample) in levels.inputs.iter_mut().zip(inputs) {
                    *peak = peak.max(sample.abs());
                }

                let mut recordings = [0.0; MAX_TRACKS];
                if let Some(transport) = &mut self.transport {
                    *click = transport.next(click_on, &mut recordings, &mut self.track_levels);
                }
                self.add_hit(&mut recordings);
                self.add_voices(&mut recordings);
                let at = frame - first;
                blocks[LIVE][at] = inputs[channel];
                for (track, recording) in recordings.into_iter().enumerate() {
                    blocks[track][at] = recording;
                    track_levels[track][at] = self.track_levels[track];
                }
            }

            for (number, block) in blocks.iter_mut().enumerate() {
                let old = self.places[number].process(&mut block[..count]);
                self.give_back(old.map(Used::Chain));
                for (at, sample) in block[..count].iter().enumerate() {
                    song[at] += sample * track_levels.get(number).map_or(1.0, |levels| levels[at]);
                }
            }
            for (frame, sample) in frames.zip(song) {
                let output = limit(sample);
                write(frame, output);
                levels.output = levels.output.max(output.abs());
            }
        }

        self.controls.report(levels);
        self.controls.note_playing(levels.inputs[channel], self.tape.end(), self.sample_rate);
        self.controls.set_position(self.transport.as_ref().map(Transport::position));
    }

    fn follow_orders(&mut self) {
        while let Ok(order) = self.orders.pop() {
            match order {
                Order::Roll { number, roll } => {
                    let next = Transport::new(roll, self.sample_rate);
                    // The place comes first, because the deck looks for it once it sees
                    // that the roll started.
                    self.controls.set_position(Some(next.position()));
                    self.controls.set_roll_start(number, self.tape.end());
                    let old = self.transport.replace(next);
                    self.give_back(old.map(|old| Used::Roll(old.roll)));
                }
                Order::Exchange(mut roll) => {
                    if let Some(transport) = &mut self.transport {
                        transport.exchange(&mut roll);
                    }
                    self.give_back(Some(Used::Roll(roll)));
                }
                Order::Halt => {
                    let old = self.transport.take();
                    self.give_back(old.map(|old| Used::Roll(old.roll)));
                }
                Order::Hit(hit) => {
                    let old = self.hit.replace(hit);
                    self.give_back(old.map(Used::Hit));
                }
                Order::Press(key, shot) => {
                    let old = self.voices.press(key, shot);
                    self.give_back(old.map(Used::Hit));
                }
                Order::Release(key) => self.voices.release(key),
                Order::Chain(place, chain) => {
                    let old = self.places[place].put(chain);
                    self.give_back(old.map(Used::Chain));
                }
            }
        }
    }

    fn add_hit(&mut self, tracks: &mut [f32]) {
        let Some(hit) = &mut self.hit else { return };
        if let (Some(sample), Some(track)) = (hit.sound.get(hit.frame), tracks.get_mut(hit.track)) {
            *track += sample * hit.level;
            hit.frame += 1;
        } else {
            let old = self.hit.take();
            self.give_back(old.map(Used::Hit));
        }
    }

    fn add_voices(&mut self, tracks: &mut [f32]) {
        let used = &mut self.used;
        self.voices.add(tracks, |shot| give_back(used, Used::Hit(shot)));
    }

    fn give_back(&mut self, used: Option<Used>) {
        if let Some(used) = used {
            give_back(&mut self.used, used);
        }
    }
}

fn give_back(queue: &mut Producer<Used>, used: Used) {
    if let Err(rtrb::PushError::Full(used)) = queue.push(used) {
        // Losing a little memory is better than a crack in the sound.
        std::mem::forget(used);
    }
}

/// Leaves normal levels alone and bends everything above softly, because many
/// tracks together get louder than the speakers can play.
fn limit(sample: f32) -> f32 {
    const KNEE: f32 = 0.7;
    let over = (sample.abs() - KNEE).max(0.0) / (1.0 - KNEE);
    if over > 0.0 { (KNEE + (1.0 - KNEE) * over.tanh()).copysign(sample) } else { sample }
}

#[cfg(test)]
mod tests {
    use assert_no_alloc::{AllocDisabler, assert_no_alloc};

    use super::*;
    use crate::amp::Voicing;
    use crate::chain::ChainSettings;
    use crate::chain::tests::every_device;
    use crate::deck::Deck;
    use crate::transport::{Part, Roll};

    #[global_allocator]
    static ALLOCATOR: AllocDisabler = AllocDisabler;

    fn loud() -> ChainSettings {
        ChainSettings::amp(Voicing::Guitar, 0.5, 1.0)
    }

    fn wave(frame: usize) -> f32 {
        if frame % 100 < 50 { 0.5 } else { -0.5 }
    }

    #[test]
    fn plays_only_the_chosen_input() {
        // arrange
        let (mut deck, mut processor) = Deck::new(48_000.0);
        deck.set_live(&loud());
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
    fn every_track_has_its_own_volume_and_all_together_stay_in_range() {
        // arrange
        let (mut deck, mut processor) = Deck::new(48_000.0);
        let source: Arc<[f32]> = (0..9_600).map(wave).collect();
        let part = Part { start: 0, source, frames: 0..9_600, level: 1.0 };
        let roll = Roll {
            frames_per_beat: 24_000.0,
            tracks: vec![vec![part]; MAX_TRACKS],
            ..Roll::default()
        };
        deck.set_click(false);
        let mut loudest = |deck: &mut Deck| {
            deck.roll(roll.clone());
            let mut peak = 0.0_f32;
            processor.process(4_800, |_, _| 0.0, |_, _| {});
            processor.process(4_800, |_, _| 0.0, |_, sample| peak = peak.max(sample.abs()));
            peak
        };

        // act
        let silent = loudest(&mut deck);
        deck.set_track(3, &ChainSettings { volume: 0.4, ..loud() });
        let one = loudest(&mut deck);
        (0..MAX_TRACKS).for_each(|track| deck.set_track(track, &loud()));
        let all = loudest(&mut deck);

        // assert
        assert!(silent < 0.001 && one > 0.05, "silent {silent}, one {one}");
        assert!(all > one && all <= 1.0, "all {all}");
    }

    #[test]
    fn a_changed_song_goes_on_at_the_same_place() {
        // arrange
        let (mut deck, mut processor) = Deck::new(48_000.0);
        deck.roll(Roll { frames_per_beat: 24_000.0, ..Roll::default() });
        processor.process(1_000, |_, _| 0.0, |_, _| {});

        // act
        deck.exchange(Roll { frames_per_beat: 24_000.0, ..Roll::default() });
        processor.process(500, |_, _| 0.0, |_, _| {});

        // assert
        assert_eq!(deck.position(), Some(1_500));
    }

    #[test]
    fn a_single_hit_plays_while_the_song_stands_still() {
        // arrange
        let (mut deck, mut processor) = Deck::new(48_000.0);
        deck.set_track(2, &loud());
        processor.process(4_800, |_, _| 0.0, |_, _| {});
        let _ = deck.take_levels();

        // act
        deck.hit(2, (0..2_400).map(wave).collect(), 1.0);
        processor.process(4_800, |_, _| 0.0, |_, _| {});

        // assert
        assert!(deck.take_levels().output > 0.1);
        assert_eq!(deck.position(), None);
    }

    #[test]
    fn never_allocates_memory() {
        // arrange
        let (mut deck, mut processor) = Deck::new(48_000.0);
        deck.set_live(&loud());
        processor.process(64, |f, _| wave(f), |_, _| {});
        // The second chain takes over from the first one.
        deck.set_live(&every_device());
        let part = Part { start: 0, source: vec![0.5; 64].into(), frames: 0..64, level: 1.0 };
        let roll = Roll { frames_per_beat: 100.0, tracks: vec![vec![part]], ..Roll::default() };
        let mut output = [0.0; 64];
        deck.roll(roll.clone());
        deck.exchange(roll);
        deck.hit(0, vec![0.5; 32].into(), 1.0);
        deck.hit(0, vec![0.5; 32].into(), 1.0);
        deck.halt();

        // act
        assert_no_alloc(|| {
            for _ in 0..100 {
                processor.process(64, |f, _| wave(f), |f, sample| output[f] = sample);
            }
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
        let (mut deck, mut processor) = Deck::new(48_000.0);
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
