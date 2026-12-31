use serde::Serialize;

const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// The note closest to what is played.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Note {
    /// Its name, like "F#".
    pub name: &'static str,
    /// Its octave. The lowest string of a guitar is E in octave 2.
    pub octave: i32,
    /// How far off it is, from -50 to 50. Below 0 the string is too loose.
    pub cents: f64,
}

impl Note {
    pub(crate) fn closest_to(hertz: f64) -> Self {
        // Counted like MIDI does: 69 is the A with 440 Hz.
        let exact = 69.0 + 12.0 * (hertz / 440.0).log2();
        #[expect(clippy::cast_possible_truncation, reason = "a note is a small number")]
        let note = exact.round() as i32;
        let name = NAMES[usize::try_from(note.rem_euclid(12)).unwrap_or(0)];
        Self { name, octave: note.div_euclid(12) - 1, cents: (exact - exact.round()) * 100.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_note_and_how_far_off_it_is() {
        // act
        let low_e = Note::closest_to(82.41);
        let loose_a = Note::closest_to(108.0);

        // assert
        assert_eq!((low_e.name, low_e.octave), ("E", 2));
        assert!(low_e.cents.abs() < 1.0);
        assert_eq!((loose_a.name, loose_a.octave), ("A", 2));
        assert!((-32.0..-31.0).contains(&loose_a.cents));
    }
}
