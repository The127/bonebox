use std::time::{Duration, Instant};

use serde::Serialize;

use crate::{Instrument, Refused, Tuning};

pub(crate) const NAMES: [&str; 12] =
    ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
/// Nobody hears a smaller difference, and a string never stands quite still.
const IN_TUNE_CENTS: f64 = 5.0;
/// A string only counts as out of tune again when it's clearly off.
const OUT_OF_TUNE_CENTS: f64 = 12.0;
/// A string passes the right note while you turn the peg, so it has to stay.
const HAS_TO_STAY: Duration = Duration::from_millis(500);

/// What the tuner shows.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TunerStatus {
    /// The instrument that is tuned.
    pub instrument: Instrument,
    /// How it's tuned.
    pub tuning: Tuning,
    /// The tunings to choose from.
    pub tunings: &'static [Tuning],
    /// From the lowest to the highest.
    pub strings: Vec<StringStatus>,
    /// The string that is played right now.
    pub heard: Option<Heard>,
    /// The string that the tuner is kept on.
    pub held: Option<usize>,
}

/// An open string.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StringStatus {
    /// The name of its note, like "F#".
    pub name: &'static str,
    /// Its octave. The lowest string of a guitar is E in octave 2.
    pub octave: u8,
    /// Whether it was in tune when it was played last.
    pub in_tune: bool,
}

/// A string that is played.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Heard {
    /// Counted from the lowest string, which is 0.
    pub string: usize,
    /// How far off it is. 100 cents are a half step. Below 0 it's too loose.
    pub cents: f64,
}

pub(crate) struct Tuner {
    instrument: Instrument,
    tuning: Tuning,
    /// MIDI notes.
    strings: Vec<u8>,
    in_tune: Vec<bool>,
    good_since: Option<(usize, Instant)>,
    heard: Option<Heard>,
    held: Option<usize>,
}

impl Tuner {
    /// Returns `None` if the instrument has no strings.
    pub(crate) fn new(instrument: Instrument, tuning: Tuning) -> Option<Self> {
        let strings = instrument.strings(tuning);
        let in_tune = vec![false; strings.len()];
        let tuner = Self {
            instrument,
            tuning,
            strings,
            in_tune,
            good_since: None,
            heard: None,
            held: None,
        };
        (!tuner.strings.is_empty()).then_some(tuner)
    }

    pub(crate) fn hold(&mut self, string: Option<usize>) -> Result<(), Refused> {
        if string.is_some_and(|string| string >= self.strings.len()) {
            return Err(Refused("There is no such string.".into()));
        }
        self.held = string;
        Ok(())
    }

    /// Takes in what is played, in hertz.
    pub(crate) fn hear(&mut self, hertz: Option<f64>, now: Instant) {
        self.heard = hertz.and_then(|hertz| self.closest_string(hertz));
        let Some(Heard { string, cents }) = self.heard else {
            self.good_since = None;
            return;
        };
        if cents.abs() > IN_TUNE_CENTS {
            self.good_since = None;
            if cents.abs() > OUT_OF_TUNE_CENTS {
                self.in_tune[string] = false;
            }
            return;
        }
        match self.good_since {
            Some((same, since)) if same == string => {
                if now.duration_since(since) >= HAS_TO_STAY {
                    self.in_tune[string] = true;
                }
            }
            _ => self.good_since = Some((string, now)),
        }
    }

    pub(crate) fn status(&self) -> TunerStatus {
        let strings = self.strings.iter().zip(&self.in_tune).map(|(note, in_tune)| StringStatus {
            name: NAMES[usize::from(note % 12)],
            octave: (note / 12).saturating_sub(1),
            in_tune: *in_tune,
        });
        TunerStatus {
            instrument: self.instrument,
            tuning: self.tuning,
            tunings: self.instrument.tunings(),
            strings: strings.collect(),
            heard: self.heard,
            held: self.held,
        }
    }

    fn closest_string(&self, hertz: f64) -> Option<Heard> {
        // Counted like MIDI does: 69 is the A with 440 Hz.
        let played = 69.0 + 12.0 * (hertz / 440.0).log2();
        let strings = self.strings.iter().enumerate();
        strings
            .filter(|(string, _)| self.held.is_none_or(|held| held == *string))
            .map(|(string, note)| Heard { string, cents: (played - f64::from(*note)) * 100.0 })
            .min_by(|a, b| a.cents.abs().total_cmp(&b.cents.abs()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guitar() -> Tuner {
        Tuner::new(Instrument::Guitar, Tuning::Standard).unwrap()
    }

    #[test]
    fn finds_the_string_that_is_played() {
        // arrange
        let mut tuner = guitar();

        // act
        tuner.hear(Some(108.0), Instant::now());

        // assert
        let heard = tuner.status().heard.unwrap();
        assert_eq!(heard.string, 1);
        assert!((-32.0..-31.0).contains(&heard.cents));
    }

    #[test]
    fn a_held_string_is_kept_even_if_another_one_is_closer() {
        // arrange
        let mut tuner = guitar();
        tuner.hold(Some(5)).unwrap();

        // act
        tuner.hear(Some(246.94), Instant::now());

        // assert
        let heard = tuner.status().heard.unwrap();
        assert_eq!((heard.string, heard.cents.round()), (5, -500.0));
    }

    #[test]
    fn a_string_is_only_done_when_it_stays_in_tune() {
        // arrange
        let mut tuner = guitar();
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);

        // act
        tuner.hear(Some(110.0), start);
        tuner.hear(Some(112.0), after(300));
        tuner.hear(Some(110.0), after(600));
        let passing_by = tuner.status().strings[1].in_tune;
        tuner.hear(Some(110.0), after(1_200));
        let stayed = tuner.status().strings[1].in_tune;
        tuner.hear(Some(108.0), after(1_300));
        let slipped = tuner.status().strings[1].in_tune;

        // assert
        assert_eq!((passing_by, stayed, slipped), (false, true, false));
    }

    #[test]
    fn names_the_strings_of_every_instrument() {
        // act
        let names = |instrument, tuning| {
            let strings = Tuner::new(instrument, tuning).unwrap().status().strings;
            strings.iter().map(|s| format!("{}{}", s.name, s.octave)).collect::<Vec<_>>().join(" ")
        };

        // assert
        assert_eq!(names(Instrument::Guitar, Tuning::Standard), "E2 A2 D3 G3 B3 E4");
        assert_eq!(names(Instrument::Bass, Tuning::DropD), "D1 A1 D2 G2");
        assert_eq!(names(Instrument::Violin, Tuning::Standard), "G3 D4 A4 E5");
        assert!(Tuner::new(Instrument::Voice, Tuning::Standard).is_none());
    }
}
