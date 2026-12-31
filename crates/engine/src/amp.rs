use std::f64::consts::{LN_2, PI, SQRT_2};

const SMOOTHING_SECONDS: f64 = 0.02;
const MAX_DRIVE_DB: f64 = 54.0;
/// Pushes the second stage off centre, which adds the even harmonics that make
/// a tube amp sound warm.
const SECOND_STAGE_BIAS: f64 = 0.15;

/// A simple guitar amp: two distortion stages and a speaker cabinet.
pub(crate) struct Amp {
    smoothing: f64,
    drive: f64,
    volume: f64,
    tighten: Biquad,
    first_stage: Saturator,
    between_stages: Biquad,
    second_stage: Saturator,
    cabinet: [Biquad; 3],
}

impl Amp {
    pub(crate) fn new(sample_rate: f64) -> Self {
        Self {
            smoothing: 1.0 - (-1.0 / (SMOOTHING_SECONDS * sample_rate)).exp(),
            drive: 1.0,
            volume: 0.0,
            tighten: Biquad::high_pass(110.0, sample_rate),
            first_stage: Saturator::default(),
            between_stages: Biquad::high_pass(70.0, sample_rate),
            second_stage: Saturator::default(),
            cabinet: [
                Biquad::high_pass(80.0, sample_rate),
                Biquad::low_pass(4_800.0, sample_rate),
                Biquad::low_pass(5_500.0, sample_rate),
            ],
        }
    }

    /// Runs one sample through the amp. `gain` and `volume` go from 0 to 1.
    pub(crate) fn process(&mut self, input: f32, gain: f32, volume: f32) -> f32 {
        let target_drive = 10_f64.powf(f64::from(gain) * MAX_DRIVE_DB / 20.0);
        let target_volume = f64::from(volume).powi(2);
        self.drive += (target_drive - self.drive) * self.smoothing;
        self.volume += (target_volume - self.volume) * self.smoothing;

        let tight = self.tighten.process(f64::from(input));
        let first = self.first_stage.process(tight * self.drive);
        let coupled = self.between_stages.process(first);
        let second = self.second_stage.process(coupled * self.drive.sqrt() + SECOND_STAGE_BIAS);
        let cabinet = self.cabinet.iter_mut().fold(second, |sample, filter| filter.process(sample));

        #[expect(clippy::cast_possible_truncation, reason = "audio devices take f32")]
        let output = (cabinet * self.volume).clamp(-1.0, 1.0) as f32;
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
        let mut amp = Amp::new(SAMPLE_RATE);
        input.map(|sample| f64::from(amp.process(sample, gain, volume))).collect()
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
        assert!(output.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    }
}
