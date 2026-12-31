use std::collections::HashMap;
use std::ops::{Range, RangeInclusive};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use bonebox_project::{Beats, Note, Tempo};
use bonebox_synth::{SynthNote, render};

/// How long a held key sounds at most.
const LONGEST_SECONDS: f64 = 6.0;
const VELOCITY: u8 = 100;
/// The keys that most people start with.
const USUAL: RangeInclusive<u8> = 48..=84;
/// How early somebody may be for the first beat, in beats.
const EARLY: f64 = 0.5;
/// So that a very short note can still be seen and heard, in beats.
const SHORTEST: f64 = 0.05;

/// The sounds of the keys. The synthesizer can't run on the audio thread, so every
/// key is played once in advance.
#[derive(Default)]
pub(crate) struct Keyboard {
    sounds: Arc<Mutex<Sounds>>,
}

#[derive(Default)]
struct Sounds {
    program: u8,
    sample_rate: f64,
    keys: HashMap<u8, Arc<[f32]>>,
}

impl Keyboard {
    /// Makes the usual keys in the background, so that the first one is in time.
    pub(crate) fn warm_up(&self, program: u8, sample_rate: f64) {
        let is_done = {
            let mut sounds = lock(&self.sounds);
            sounds.change_to(program, sample_rate);
            USUAL.into_iter().all(|pitch| sounds.keys.contains_key(&pitch))
        };
        if is_done {
            return;
        }
        let sounds = Arc::clone(&self.sounds);
        std::thread::spawn(move || {
            for pitch in USUAL {
                if !lock(&sounds).is(program, sample_rate) {
                    return;
                }
                sound(&sounds, program, pitch, sample_rate);
            }
        });
    }

    pub(crate) fn sound(&self, program: u8, pitch: u8, sample_rate: f64) -> Option<Arc<[f32]>> {
        lock(&self.sounds).change_to(program, sample_rate);
        sound(&self.sounds, program, pitch, sample_rate)
    }
}

impl Sounds {
    fn is(&self, program: u8, sample_rate: f64) -> bool {
        self.program == program && (self.sample_rate - sample_rate).abs() < 1.0
    }

    /// Only keeps one instrument, because they need a lot of memory.
    fn change_to(&mut self, program: u8, sample_rate: f64) {
        if !self.is(program, sample_rate) {
            *self = Self { program, sample_rate, keys: HashMap::new() };
        }
    }
}

fn sound(sounds: &Mutex<Sounds>, program: u8, pitch: u8, sample_rate: f64) -> Option<Arc<[f32]>> {
    if let Some(sound) = lock(sounds).keys.get(&pitch) {
        return Some(Arc::clone(sound));
    }
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "seconds")]
    let end = (LONGEST_SECONDS * sample_rate) as usize;
    let note = SynthNote { pitch, start: 0, end, velocity: VELOCITY };
    let mut samples = render(program, &[note], sample_rate)?;
    let last = samples.iter().rposition(|sample| sample.abs() > 1e-4).unwrap_or(0);
    samples.truncate(last + 1);
    let made: Arc<[f32]> = samples.into();
    let mut sounds = lock(sounds);
    if sounds.is(program, sample_rate) {
        sounds.keys.insert(pitch, Arc::clone(&made));
    }
    Some(made)
}

fn lock(sounds: &Mutex<Sounds>) -> MutexGuard<'_, Sounds> {
    sounds.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Turns pressed keys into notes of the song.
#[derive(Default)]
pub(crate) struct TypedNotes {
    held: Vec<Held>,
    done: Vec<Note>,
}

struct Held {
    pitch: u8,
    strength: f64,
    /// The song position that you heard when you pressed it.
    at: i64,
    /// The frame of the tape at that time, because a loop jumps back in the song.
    tape: u64,
}

/// Where the song is recorded, in frames.
pub(crate) struct Place {
    pub(crate) from: i64,
    pub(crate) repeat: Option<Range<i64>>,
    pub(crate) tempo: Tempo,
    pub(crate) sample_rate: f64,
}

impl TypedNotes {
    /// `heard` is the song position that you hear, and may be in the count-in.
    pub(crate) fn press(&mut self, pitch: u8, strength: f64, heard: i64, tape: u64, place: &Place) {
        let start = place.repeat.as_ref().map_or(place.from, |repeat| repeat.start.min(place.from));
        // Whoever is a little early for the first beat means the first beat.
        let early = place.tempo.to_frames(Beats(EARLY), place.sample_rate);
        if heard >= start - early {
            self.held.push(Held { pitch, strength, at: heard.max(start), tape });
        }
    }

    /// Returns whether there is a new note.
    pub(crate) fn release(&mut self, pitch: u8, tape: u64, place: &Place) -> bool {
        let Some(index) = self.held.iter().position(|held| held.pitch == pitch) else {
            return false;
        };
        let held = self.held.swap_remove(index);
        let mut end = held.at.saturating_add_unsigned(tape.saturating_sub(held.tape));
        if let Some(repeat) = &place.repeat {
            end = end.min(repeat.end);
        }
        let at = place.tempo.to_beats(held.at, place.sample_rate);
        let length = place.tempo.to_beats(end, place.sample_rate) - at;
        let length = Beats(length.0.max(SHORTEST));
        self.done.push(Note { pitch, at, length, strength: held.strength });
        true
    }

    pub(crate) fn done(&self) -> &[Note] {
        &self.done
    }

    /// Lets everything go that is still held.
    pub(crate) fn finish(mut self, tape: u64, place: &Place) -> Vec<Note> {
        while let Some(pitch) = self.held.first().map(|held| held.pitch) {
            self.release(pitch, tape, place);
        }
        self.done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One beat has 1000 frames.
    fn place(repeat: Option<Range<i64>>) -> Place {
        Place { from: 4_000, repeat, tempo: Tempo(60.0), sample_rate: 1_000.0 }
    }

    fn note(at: f64, length: f64) -> Note {
        Note { pitch: 60, at: Beats(at), length: Beats(length), strength: 0.8 }
    }

    #[test]
    fn a_key_becomes_a_note_as_long_as_you_hold_it() {
        // arrange
        let mut typed = TypedNotes::default();

        // act
        typed.press(60, 0.8, 5_000, 9_000, &place(None));
        typed.release(60, 9_500, &place(None));

        // assert
        assert_eq!(typed.done(), [note(5.0, 0.5)]);
    }

    #[test]
    fn a_little_early_is_the_first_beat_and_the_count_in_is_nothing() {
        // arrange
        let mut typed = TypedNotes::default();

        // act
        typed.press(60, 0.8, 2_000, 7_000, &place(None));
        typed.release(60, 7_100, &place(None));
        typed.press(60, 0.8, 3_900, 8_900, &place(None));
        let notes = typed.finish(9_900, &place(None));

        // assert
        assert_eq!(notes, [note(4.0, 1.0)]);
    }

    #[test]
    fn a_held_note_ends_with_the_loop() {
        // arrange
        let place = place(Some(4_000..8_000));
        let mut typed = TypedNotes::default();

        // act
        typed.press(60, 0.8, 7_000, 9_000, &place);
        typed.release(60, 12_000, &place);

        // assert
        assert_eq!(typed.done(), [note(7.0, 1.0)]);
    }
}
