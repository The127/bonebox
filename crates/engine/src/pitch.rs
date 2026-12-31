use crate::tape::Tape;

/// Low enough for a bass that is tuned down, high enough for a violin.
const LOWEST_HERTZ: f64 = 30.0;
const HIGHEST_HERTZ: f64 = 1_400.0;
/// How different two periods may be and still count as the same note.
const TOLERANCE: f32 = 0.15;
const QUIETEST: f32 = 0.004;

/// Finds the note that is played right now, in hertz. Returns `None` if it's
/// quiet or if there is no clear single note.
///
/// This takes far too long for the audio thread, so it reads from the tape.
#[must_use]
pub fn pitch(tape: &Tape, sample_rate: f64) -> Option<f64> {
    let longest = period(LOWEST_HERTZ, sample_rate);
    let mut samples = vec![0.0; longest * 2];
    let first = tape.end().checked_sub(samples.len() as u64)?;
    tape.read(first, &mut samples).then(|| find(&samples, sample_rate)).flatten()
}

/// The YIN method by de Cheveigné and Kawahara: shift the sound against itself
/// and look for the first shift at which it fits again.
fn find(samples: &[f32], sample_rate: f64) -> Option<f64> {
    if samples.iter().all(|sample| sample.abs() < QUIETEST) {
        return None;
    }
    let longest = samples.len() / 2;
    let shortest = period(HIGHEST_HERTZ, sample_rate);

    let mut differences = vec![1.0_f32; longest];
    let mut sum = 0.0;
    for shift in 1..longest {
        let difference: f32 = (0..longest).map(|i| (samples[i] - samples[i + shift]).powi(2)).sum();
        sum += difference;
        #[expect(clippy::cast_precision_loss, reason = "a shift is a small number")]
        let shifts = shift as f32;
        differences[shift] = if sum > 0.0 { difference * shifts / sum } else { 1.0 };
    }

    let mut shift = (shortest..longest - 1).find(|&shift| differences[shift] < TOLERANCE)?;
    while shift + 2 < longest && differences[shift + 1] < differences[shift] {
        shift += 1;
    }
    let [before, here, after] =
        [differences[shift - 1], differences[shift], differences[shift + 1]].map(f64::from);
    let bend = before - 2.0 * here + after;
    // The best shift lies between two samples, which matters for high notes.
    let between = if bend > 0.0 { (before - after) / (2.0 * bend) } else { 0.0 };
    #[expect(clippy::cast_precision_loss, reason = "a shift is a small number")]
    let exact = shift as f64 + between;
    Some(sample_rate / exact)
}

fn period(hertz: f64, sample_rate: f64) -> usize {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a small number")]
    let frames = (sample_rate / hertz) as usize;
    frames
}

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;

    use super::*;

    const RATE: f64 = 44_100.0;

    /// A string has overtones, and on a bass they are louder than the note.
    fn string(hertz: f64) -> Tape {
        let tape = Tape::new(8_192);
        for frame in 0..8_192 {
            let phase = f64::from(frame) / RATE * hertz * TAU;
            let sample = phase.sin() * 0.1 + (phase * 2.0).sin() * 0.2 + (phase * 3.0).sin() * 0.1;
            #[expect(clippy::cast_possible_truncation, reason = "test signal")]
            tape.push(sample as f32);
        }
        tape
    }

    #[test]
    fn hears_every_open_string_to_within_two_cents() {
        // arrange
        let bass = [41.20, 55.00, 73.42, 98.00];
        let guitar = [82.41, 110.00, 146.83, 196.00, 246.94, 329.63];
        let violin = [196.00, 293.66, 440.00, 659.26];

        for expected in bass.into_iter().chain(guitar).chain(violin) {
            // act
            let heard = pitch(&string(expected), RATE).unwrap();

            // assert
            let cents = 1_200.0 * (heard / expected).log2();
            assert!(cents.abs() < 2.0, "{expected} Hz was heard as {heard} Hz");
        }
    }

    #[test]
    fn hears_no_note_in_silence_or_noise() {
        // arrange
        let silence = Tape::new(8_192);
        let noise = Tape::new(8_192);
        let mut random = 1_u32;
        for _ in 0..8_192 {
            silence.push(0.0);
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            noise.push(if random & 0x8000_0000 == 0 { 0.3 } else { -0.3 });
        }

        // act
        let heard = (pitch(&silence, RATE), pitch(&noise, RATE));

        // assert
        assert_eq!(heard, (None, None));
    }
}
