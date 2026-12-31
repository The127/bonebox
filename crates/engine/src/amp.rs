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

/// The kind of amp that a sound goes through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Voicing {
    /// Two distortion stages and a guitar speaker.
    #[default]
    Guitar,
    /// Less distortion, and a speaker that keeps the lowest notes.
    Bass,
    /// No speaker, and only a soft limit. For voices and violins.
    Clean,
    /// Like clean, but it keeps the lowest thump. For drums.
    Drums,
}

/// How an amp is set.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AmpSettings {
    /// The kind of amp.
    pub voicing: Voicing,
    /// The distortion, from 0 to 1.
    pub gain: f32,
    /// The loudness, from 0 to 1.
    pub volume: f32,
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
            Voicing::Guitar => (54.0, 110.0, 70.0, true, (80.0, 4_800.0, 5_500.0)),
            Voicing::Bass => (36.0, 30.0, 25.0, true, (35.0, 3_500.0, 5_000.0)),
            Voicing::Drums => (24.0, 25.0, 20.0, false, (20.0, 18_000.0, 18_000.0)),
            Voicing::Clean => (30.0, 70.0, 20.0, false, (20.0, 18_000.0, 18_000.0)),
        };
        let usual_peak = if voicing == Voicing::Drums { DRUMS_PEAK } else { RECORDED_PEAK };
        Self {
            usual_peak,
            max_drive_db,
            tighten: high_pass(tighten),
            first_stage: Saturator::default(),
            between_stages: high_pass(between),
            second_stage: distorts_twice.then(Saturator::default),
            cabinet: [high_pass(cabinet.0), low_pass(cabinet.1), low_pass(cabinet.2)],
        }
    }
}

impl Circuit {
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
        let drive_db = f64::from(settings.gain) * self.circuit.max_drive_db;
        self.target_drive = 10_f64.powf(drive_db / 20.0);
        self.target_volume =
            f64::from(settings.volume).powf(1.5) * self.circuit.makeup(self.target_drive);
    }

    /// Skips the gentle start that hides a knob being turned.
    pub(crate) fn settle(&mut self) {
        self.drive = self.target_drive;
        self.volume = self.target_volume;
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

/// A second order Butterworth filter, after the Audio EQ Cookbook.
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    state: [f64; 2],
}

impl Biquad {
    fn low_pass(frequency: f64, sample_rate: f64) -> Self {
        let cos = (2.0 * PI * frequency / sample_rate).cos();
        let edge = f64::midpoint(1.0, -cos);
        Self::normalized([edge, 1.0 - cos, edge], frequency, sample_rate)
    }

    fn high_pass(frequency: f64, sample_rate: f64) -> Self {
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

    fn process(&mut self, input: f64) -> f64 {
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
}
