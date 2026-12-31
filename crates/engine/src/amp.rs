use std::f64::consts::{LN_2, PI, SQRT_2};

const SMOOTHING_SECONDS: f64 = 0.02;
/// Pushes the second stage off centre, which adds the even harmonics that make
/// a tube amp sound warm.
const SECOND_STAGE_BIAS: f64 = 0.15;
/// The peak of a clean sound at full volume.
const EVEN_LEVEL: f64 = 0.8;
/// The peak of a well recorded instrument, which is about -12 dB.
const RECORDED_PEAK: f64 = 0.25;
/// The peak of the drum kits.
const DRUMS_PEAK: f64 = 0.8;

/// How loud the even amps are at full volume, in LUFS. It's as loud as `Guitar` and `Bass`
/// ever get, but not louder.
pub(crate) const EVEN_LOUDNESS: f64 = -13.0;
/// How loud a well recorded guitar leaves the distortion, in LUFS. The distortion grows by
/// `DRIVE_STEP_DB` from one value to the next, and all of them together fill the knob.
///
/// It depends on how somebody plays. These are in the middle between a recording with a few
/// hard strokes and evenly plucked notes, which are up to 6 dB away on either side.
const GUITAR_LOUDNESS: [f64; 11] =
    [-27.9, -22.4, -17.3, -12.9, -9.1, -6.3, -4.2, -3.0, -2.2, -1.8, -1.7];
/// The same for a bass.
const BASS_LOUDNESS: [f64; 9] = [-25.6, -20.2, -15.2, -10.9, -7.5, -5.1, -3.8, -3.6, -3.0];
const DRIVE_STEP_DB: f64 = 4.0;

/// The kind of amp that a sound goes through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Voicing {
    /// Two distortion stages and a guitar speaker.
    #[default]
    Guitar,
    /// Less distortion, and a speaker that keeps the lowest notes.
    Bass,
    /// Like `Guitar`, but the distortion doesn't change how loud it is.
    EvenGuitar,
    /// Like `Bass`, but the distortion doesn't change how loud it is.
    EvenBass,
    /// No speaker, and only a soft limit. For voices and violins.
    Clean,
    /// Like clean, but it keeps the lowest thump. For drums.
    Drums,
}

/// How an amp is set.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct AmpSettings {
    /// The kind of amp.
    pub(crate) voicing: Voicing,
    /// The distortion, from 0 to 1.
    pub(crate) gain: f32,
    /// The loudness, from 0 to 1.
    pub(crate) volume: f32,
}

/// A simple amp: up to two distortion stages and a speaker cabinet.
pub(crate) struct Amp {
    sample_rate: f64,
    settings: AmpSettings,
    circuit: Circuit,
    smoothing: f64,
    target_drive: f64,
    target_volume: f64,
    drive: f64,
    volume: f64,
}

struct Circuit {
    usual_peak: f64,
    max_drive_db: f64,
    /// Only the even amps have this.
    loudness: Option<&'static [f64]>,
    tighten: Biquad,
    first_stage: Saturator,
    between_stages: Biquad,
    second_stage: Option<Saturator>,
    cabinet: [Biquad; 3],
}

impl Circuit {
    fn new(voicing: Voicing, sample_rate: f64) -> Self {
        let high_pass = |hertz| Biquad::high_pass(hertz, sample_rate);
        let low_pass = |hertz| Biquad::low_pass(hertz, sample_rate);
        let (max_drive_db, tighten, between, distorts_twice, cabinet) = match voicing {
            Voicing::Guitar | Voicing::EvenGuitar => {
                (54.0, 110.0, 70.0, true, (80.0, 4_800.0, 5_500.0))
            }
            Voicing::Bass | Voicing::EvenBass => (36.0, 30.0, 25.0, true, (35.0, 3_500.0, 5_000.0)),
            Voicing::Drums => (24.0, 25.0, 20.0, false, (20.0, 18_000.0, 18_000.0)),
            Voicing::Clean => (30.0, 70.0, 20.0, false, (20.0, 18_000.0, 18_000.0)),
        };
        let loudness: Option<&[f64]> = match voicing {
            Voicing::EvenGuitar => Some(&GUITAR_LOUDNESS),
            Voicing::EvenBass => Some(&BASS_LOUDNESS),
            Voicing::Guitar | Voicing::Bass | Voicing::Clean | Voicing::Drums => None,
        };
        let usual_peak = if voicing == Voicing::Drums { DRUMS_PEAK } else { RECORDED_PEAK };
        Self {
            usual_peak,
            max_drive_db,
            loudness,
            tighten: high_pass(tighten),
            first_stage: Saturator::default(),
            between_stages: high_pass(between),
            second_stage: distorts_twice.then(Saturator::default),
            cabinet: [high_pass(cabinet.0), low_pass(cabinet.1), low_pass(cabinet.2)],
        }
    }
}

impl Circuit {
    /// The drive and the volume that belong to a place of the gain knob, from 0 to 1.
    fn drive_and_makeup(&self, gain: f64) -> (f64, f64) {
        let Some(loudness) = self.loudness else {
            let drive = from_decibels(gain * self.max_drive_db);
            return (drive, self.makeup(drive));
        };
        #[expect(clippy::cast_precision_loss, reason = "a short table")]
        let step = gain * (loudness.len() - 1) as f64;
        let drive = from_decibels((step + 1.0) * DRIVE_STEP_DB);
        (drive, from_decibels(EVEN_LOUDNESS - between(loudness, step)))
    }

    /// How much louder the sound has to get after the distortion. A clean sound
    /// comes out far quieter than a dirty one, and nobody should have to make up
    /// for that by overloading the audio interface.
    fn makeup(&self, drive: f64) -> f64 {
        let first = (self.usual_peak * drive).tanh();
        let level = match self.second_stage {
            Some(_) => (first * drive.sqrt()).tanh(),
            None => first,
        };
        // A dirty sound is squashed, so its average is closer to its peak.
        EVEN_LEVEL / level * (1.0 - 0.35 * level)
    }
}

impl Amp {
    pub(crate) fn new(sample_rate: f64) -> Self {
        let settings = AmpSettings::default();
        Self {
            sample_rate,
            settings,
            circuit: Circuit::new(settings.voicing, sample_rate),
            smoothing: 1.0 - (-1.0 / (SMOOTHING_SECONDS * sample_rate)).exp(),
            target_drive: 1.0,
            target_volume: 0.0,
            drive: 1.0,
            volume: 0.0,
        }
    }

    pub(crate) fn set(&mut self, settings: AmpSettings) {
        if settings == self.settings {
            return;
        }
        if settings.voicing != self.settings.voicing {
            self.circuit = Circuit::new(settings.voicing, self.sample_rate);
        }
        self.settings = settings;
        let (drive, makeup) = self.circuit.drive_and_makeup(f64::from(settings.gain));
        self.target_drive = drive;
        self.target_volume = f64::from(settings.volume).powf(1.5) * makeup;
    }

    pub(crate) fn process(&mut self, input: f32) -> f32 {
        self.drive += (self.target_drive - self.drive) * self.smoothing;
        self.volume += (self.target_volume - self.volume) * self.smoothing;

        let circuit = &mut self.circuit;
        let tight = circuit.tighten.process(f64::from(input));
        let first = circuit.first_stage.process(tight * self.drive);
        let coupled = circuit.between_stages.process(first);
        let second = match &mut circuit.second_stage {
            Some(stage) => stage.process(coupled * self.drive.sqrt() + SECOND_STAGE_BIAS),
            None => coupled,
        };
        let cabinet =
            circuit.cabinet.iter_mut().fold(second, |sample, filter| filter.process(sample));

        #[expect(clippy::cast_possible_truncation, reason = "audio devices take f32")]
        let output = (cabinet * self.volume) as f32;
        output
    }
}

fn from_decibels(decibels: f64) -> f64 {
    10_f64.powf(decibels / 20.0)
}

/// The value at a place in a table, on a straight line between its neighbours.
pub(crate) fn between(table: &[f64], place: f64) -> f64 {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a small index")]
    let before = (place as usize).min(table.len() - 2);
    #[expect(clippy::cast_precision_loss, reason = "a small index")]
    let rest = place - before as f64;
    table[before] + (table[before + 1] - table[before]) * rest
}

/// A tanh curve that averages over the step between two samples. A plain tanh
/// makes overtones above half the sample rate, which fold back as harsh tones
/// that don't belong to the note.
#[derive(Default)]
struct Saturator {
    previous: f64,
}

impl Saturator {
    fn process(&mut self, input: f64) -> f64 {
        let step = input - self.previous;
        let output = if step.abs() < 1e-5 {
            f64::midpoint(input, self.previous).tanh()
        } else {
            (ln_cosh(input) - ln_cosh(self.previous)) / step
        };
        self.previous = input;
        output
    }
}

/// The integral of tanh, written so that it doesn't overflow for loud input.
fn ln_cosh(x: f64) -> f64 {
    x.abs() + (-2.0 * x.abs()).exp().ln_1p() - LN_2
}

/// A second order filter, after the Audio EQ Cookbook.
pub(crate) struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    state: [f64; 2],
}

impl Biquad {
    /// Changes nothing.
    pub(crate) const THROUGH: Self = Self { b: [1.0, 0.0, 0.0], a: [0.0; 2], state: [0.0; 2] };

    /// Takes over the sound of another filter without a break.
    pub(crate) fn become_like(&mut self, other: &Self) {
        (self.b, self.a) = (other.b, other.a);
    }

    pub(crate) fn bell(frequency: f64, decibels: f64, sample_rate: f64) -> Self {
        const WIDTH: f64 = 0.7;
        let omega = 2.0 * PI * frequency / sample_rate;
        let alpha = omega.sin() / (2.0 * WIDTH);
        let a = 10_f64.powf(decibels / 40.0);
        let middle = -2.0 * omega.cos();
        Self::divided(
            [1.0 + alpha * a, middle, 1.0 - alpha * a],
            [1.0 + alpha / a, middle, 1.0 - alpha / a],
        )
    }

    pub(crate) fn low_shelf(frequency: f64, decibels: f64, sample_rate: f64) -> Self {
        Self::shelf(frequency, decibels, sample_rate, 1.0)
    }

    pub(crate) fn high_shelf(frequency: f64, decibels: f64, sample_rate: f64) -> Self {
        Self::shelf(frequency, decibels, sample_rate, -1.0)
    }

    /// `side` is 1 for the low side and -1 for the high one.
    fn shelf(frequency: f64, decibels: f64, sample_rate: f64, side: f64) -> Self {
        let omega = 2.0 * PI * frequency / sample_rate;
        let a = 10_f64.powf(decibels / 40.0);
        let cos = omega.cos() * side;
        let slope = 2.0 * a.sqrt() * omega.sin() / SQRT_2;
        let (up, down) = (a + 1.0, a - 1.0);
        Self::divided(
            [
                a * (up - down * cos + slope),
                2.0 * a * (down - up * cos) * side,
                a * (up - down * cos - slope),
            ],
            [up + down * cos + slope, -2.0 * (down + up * cos) * side, up + down * cos - slope],
        )
    }

    fn divided(b: [f64; 3], [a0, a1, a2]: [f64; 3]) -> Self {
        let b = b.map(|coefficient| coefficient / a0);
        Self { b, a: [a1 / a0, a2 / a0], state: [0.0; 2] }
    }

    pub(crate) fn low_pass(frequency: f64, sample_rate: f64) -> Self {
        let cos = (2.0 * PI * frequency / sample_rate).cos();
        let edge = f64::midpoint(1.0, -cos);
        Self::normalized([edge, 1.0 - cos, edge], frequency, sample_rate)
    }

    pub(crate) fn high_pass(frequency: f64, sample_rate: f64) -> Self {
        let cos = (2.0 * PI * frequency / sample_rate).cos();
        let edge = f64::midpoint(1.0, cos);
        Self::normalized([edge, -(1.0 + cos), edge], frequency, sample_rate)
    }

    fn normalized(b: [f64; 3], frequency: f64, sample_rate: f64) -> Self {
        let omega = 2.0 * PI * frequency / sample_rate;
        let alpha = omega.sin() / SQRT_2;
        let a0 = 1.0 + alpha;
        Self {
            b: b.map(|coefficient| coefficient / a0),
            a: [-2.0 * omega.cos() / a0, (1.0 - alpha) / a0],
            state: [0.0; 2],
        }
    }

    pub(crate) fn process(&mut self, input: f64) -> f64 {
        let output = self.b[0] * input + self.state[0];
        self.state[0] = self.b[1] * input - self.a[0] * output + self.state[1];
        self.state[1] = self.b[2] * input - self.a[1] * output;
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: f64 = 48_000.0;

    fn sine(frequency: f64, level: f64) -> impl Iterator<Item = f32> {
        (0..48_000).map(move |n| {
            let phase = 2.0 * PI * frequency * f64::from(n) / SAMPLE_RATE;
            #[expect(clippy::cast_possible_truncation, reason = "test signal")]
            let sample = (phase.sin() * level) as f32;
            sample
        })
    }

    fn play(input: impl Iterator<Item = f32>, gain: f32, volume: f32) -> Vec<f64> {
        play_through(Voicing::Guitar, input, gain, volume)
    }

    fn play_through(
        voicing: Voicing,
        input: impl Iterator<Item = f32>,
        gain: f32,
        volume: f32,
    ) -> Vec<f64> {
        let mut amp = Amp::new(SAMPLE_RATE);
        amp.set(AmpSettings { voicing, gain, volume });
        input.map(|sample| f64::from(amp.process(sample))).collect()
    }

    /// How strong one frequency is in the second half, after the amp settled.
    fn strength(samples: &[f64], frequency: f64) -> f64 {
        let settled = &samples[samples.len() / 2..];
        let (mut re, mut im, mut n) = (0.0, 0.0, 0.0);
        for sample in settled {
            let phase = 2.0 * PI * frequency * n / SAMPLE_RATE;
            re += sample * phase.cos();
            im += sample * phase.sin();
            n += 1.0;
        }
        2.0 * re.hypot(im) / n
    }

    fn loudness(samples: &[f64]) -> f64 {
        let settled = &samples[samples.len() / 2..];
        settled.iter().fold(0.0, |peak, s| s.abs().max(peak))
    }

    #[test]
    fn silence_stays_silent() {
        // act
        let output = play(std::iter::repeat_n(0.0, 48_000), 1.0, 1.0);

        // assert
        assert!(loudness(&output) < 1e-4);
    }

    #[test]
    fn zero_volume_is_silent() {
        // act
        let output = play(sine(220.0, 0.5), 1.0, 0.0);

        // assert
        assert!(loudness(&output) < 1e-9);
    }

    #[test]
    fn more_gain_adds_overtones() {
        // arrange
        let overtones = |s: &[f64]| strength(s, 660.0) / strength(s, 220.0);

        // act
        let clean = play(sine(220.0, 0.1), 0.0, 1.0);
        let dirty = play(sine(220.0, 0.1), 1.0, 1.0);

        // assert
        assert!(overtones(&clean) < 0.02, "clean: {}", overtones(&clean));
        assert!(overtones(&dirty) > 0.2, "dirty: {}", overtones(&dirty));
    }

    #[test]
    fn the_cabinet_removes_fizz() {
        // act
        let middle = play(sine(1_000.0, 0.01), 0.0, 1.0);
        let fizz = play(sine(12_000.0, 0.01), 0.0, 1.0);

        // assert
        assert!(strength(&fizz, 12_000.0) < strength(&middle, 1_000.0) / 20.0);
    }

    #[test]
    fn far_too_loud_input_stays_in_range() {
        // act
        let output = play(sine(110.0, 1_000.0), 1.0, 1.0);

        // assert
        assert!(output.iter().all(|s| s.is_finite() && s.abs() <= 2.0));
    }

    #[test]
    fn a_voice_stays_clean_and_bright() {
        // act
        let low = play_through(Voicing::Clean, sine(220.0, 0.1), 0.3, 1.0);
        let high = play_through(Voicing::Clean, sine(10_000.0, 0.1), 0.3, 1.0);

        // assert
        assert!(strength(&low, 660.0) < strength(&low, 220.0) * 0.02);
        assert!(strength(&high, 10_000.0) > strength(&low, 220.0) * 0.7);
    }

    #[test]
    fn a_bass_amp_keeps_the_lowest_string() {
        // act
        let low_e = play_through(Voicing::Bass, sine(41.2, 0.01), 0.0, 1.0);
        let middle = play_through(Voicing::Bass, sine(400.0, 0.01), 0.0, 1.0);

        // assert
        assert!(strength(&low_e, 41.2) > strength(&middle, 400.0) * 0.4);
    }

    /// The average loudness, which is what ears go by. Peaks say little about it.
    fn average_decibels(samples: &[f64]) -> f64 {
        let settled = &samples[samples.len() / 2..];
        let mut frames = 0.0;
        let power: f64 = settled
            .iter()
            .map(|sample| {
                frames += 1.0;
                sample * sample
            })
            .sum();
        10.0 * (power / frames).log10()
    }

    #[test]
    fn a_well_recorded_instrument_is_equally_loud_whether_clean_or_dirty() {
        for voicing in [Voicing::Guitar, Voicing::Bass, Voicing::Clean] {
            for gain in [0.0, 0.2, 0.5, 1.0] {
                // act
                let output = play_through(voicing, sine(220.0, RECORDED_PEAK), gain, 0.5);

                // assert
                let loud = average_decibels(&output);
                assert!(
                    (-18.0..-13.0).contains(&loud),
                    "{voicing:?} with gain {gain} comes out at {loud:.1} dB"
                );
            }
        }
    }

    /// Notes that are plucked and fade out, with a pause at the end.
    fn plucked(lowest: f64) -> Vec<f32> {
        let mut notes: Vec<f64> = (0_u32..240_000)
            .map(|n| {
                let seconds = f64::from(n % 24_000) / SAMPLE_RATE;
                let pitch = lowest * [1.0, 1.5, 2.0, 1.2, 1.8][(n / 24_000 % 5) as usize];
                let overtone = |k: f64| {
                    (2.0 * PI * pitch * k * seconds).sin() / k * (-seconds * (3.0 + 2.0 * k)).exp()
                };
                let sound: f64 = (1..=8).map(|k| overtone(f64::from(k))).sum();
                if n < 192_000 { sound * (seconds * 500.0).min(1.0) } else { 0.0 }
            })
            .collect();
        let peak = notes.iter().fold(0.0, |peak: f64, s| s.abs().max(peak));
        for sample in &mut notes {
            *sample *= RECORDED_PEAK / peak;
        }
        #[expect(clippy::cast_possible_truncation, reason = "test signal")]
        notes.into_iter().map(|sample| sample as f32).collect()
    }

    /// The loudness in LUFS after ITU-R BS.1770, which leaves out pauses.
    fn heard_loudness(samples: &[f64]) -> f64 {
        let mut head = Biquad {
            b: [1.535_124_859_586_97, -2.691_696_189_406_38, 1.198_392_810_852_85],
            a: [-1.690_659_293_182_41, 0.732_480_774_215_85],
            state: [0.0; 2],
        };
        let mut low_cut = Biquad {
            b: [1.0, -2.0, 1.0],
            a: [-1.990_047_454_833_98, 0.990_072_250_366_21],
            state: [0.0; 2],
        };
        let weighted: Vec<f64> =
            samples.iter().map(|s| low_cut.process(head.process(*s)).powi(2)).collect();
        let powers = weighted.windows(19_200).step_by(4_800).map(|w| w.iter().sum::<f64>());
        let powers: Vec<f64> = powers.map(|sum| sum / 19_200.0).collect();
        let mean = |loud_enough: f64| {
            let (sum, count) = powers
                .iter()
                .filter(|power| **power > loud_enough)
                .fold((0.0, 0.0), |(sum, count), power| (sum + power, count + 1.0));
            sum / count
        };
        10.0 * mean(mean(1e-7) / 10.0).log10() - 0.691
    }

    #[test]
    fn distortion_does_not_change_how_loud_an_even_amp_is() {
        for (voicing, lowest) in [(Voicing::EvenGuitar, 110.0), (Voicing::EvenBass, 55.0)] {
            // arrange
            let notes = plucked(lowest);
            let play = |step: u8| {
                let gain = f32::from(step) / 10.0;
                heard_loudness(&play_through(voicing, notes.iter().copied(), gain, 1.0))
            };

            // act
            let heard: Vec<f64> = (0..=10).map(play).collect();

            // assert
            let quietest = heard.iter().copied().fold(f64::MAX, f64::min);
            let loudest = heard.iter().copied().fold(f64::MIN, f64::max);
            assert!(loudest - quietest < 6.5, "{voicing:?}: {heard:.1?}");
            assert!(loudest < -7.0, "{voicing:?} is too loud: {heard:.1?}");
        }
    }

    #[test]
    fn an_even_amp_still_goes_from_clean_to_dirty() {
        // arrange
        let overtones = |s: &[f64]| strength(s, 660.0) / strength(s, 220.0);

        // act
        let clean = play_through(Voicing::EvenGuitar, sine(220.0, 0.05), 0.0, 1.0);
        let dirty = play_through(Voicing::EvenGuitar, sine(220.0, 0.05), 1.0, 1.0);

        // assert
        assert!(overtones(&clean) < 0.02, "clean: {}", overtones(&clean));
        assert!(overtones(&dirty) > 0.2, "dirty: {}", overtones(&dirty));
    }
}
