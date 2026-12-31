//! Devices that change how loud something is, but not how it sounds.

use crate::chain::{Device, KNOBS, per_frame};

const GATE_OPENS_SECONDS: f64 = 0.001;
const GATE_CLOSES_SECONDS: f64 = 0.08;
/// Below the threshold, every dB less comes out as four dB less.
const GATE_RATIO: f32 = 4.0;
const COMPRESSOR_ATTACK_SECONDS: f64 = 0.005;
const COMPRESSOR_RELEASE_SECONDS: f64 = 0.15;
/// Above the threshold, four dB more come out as one dB more.
const COMPRESSOR_RATIO: f32 = 4.0;

/// Follows how loud a sound is.
struct Follower {
    rise: f32,
    fall: f32,
    level: f32,
}

impl Follower {
    fn new(rise_seconds: f64, fall_seconds: f64, sample_rate: f64) -> Self {
        let step = |seconds| per_frame(seconds, sample_rate);
        Self { rise: step(rise_seconds), fall: step(fall_seconds), level: 0.0 }
    }

    fn follow(&mut self, value: f32) -> f32 {
        let step = if value > self.level { self.rise } else { self.fall };
        self.level += (value - self.level) * step;
        self.level
    }
}

/// Silences what is quieter than the threshold, like the hum between two riffs.
pub(crate) struct Gate {
    level: Follower,
    opening: Follower,
    threshold: f32,
}

impl Gate {
    pub(crate) fn new(sample_rate: f64) -> Self {
        let follower = || Follower::new(GATE_OPENS_SECONDS, GATE_CLOSES_SECONDS, sample_rate);
        Self { level: follower(), opening: follower(), threshold: 0.0 }
    }
}

impl Device for Gate {
    fn set(&mut self, [threshold, ..]: [f32; KNOBS]) {
        self.threshold = from_decibels(-80.0 + 50.0 * threshold);
    }

    fn process(&mut self, block: &mut [f32]) {
        for sample in block {
            let level = self.level.follow(sample.abs());
            let opening = (level / self.threshold).min(1.0).powf(GATE_RATIO - 1.0);
            *sample *= self.opening.follow(opening);
        }
    }
}

/// Makes loud notes quieter and everything together louder, so that notes ring longer.
pub(crate) struct Compressor {
    level: Follower,
    smoothing: f32,
    threshold: f32,
    target_volume: f32,
    volume: f32,
}

impl Compressor {
    pub(crate) fn new(sample_rate: f64) -> Self {
        let level =
            Follower::new(COMPRESSOR_ATTACK_SECONDS, COMPRESSOR_RELEASE_SECONDS, sample_rate);
        let smoothing = per_frame(0.02, sample_rate);
        Self { level, smoothing, threshold: 1.0, target_volume: 1.0, volume: 1.0 }
    }
}

impl Device for Compressor {
    fn set(&mut self, [amount, level, ..]: [f32; KNOBS]) {
        let threshold = -12.0 - 28.0 * amount;
        self.threshold = from_decibels(threshold);
        // A well recorded instrument peaks at -12 dB. Only half of what the peaks lose comes
        // back, because the quiet notes get all of it.
        let lost = (-12.0 - threshold) * (1.0 - 1.0 / COMPRESSOR_RATIO) / 2.0;
        self.target_volume = from_decibels(lost) * level_knob(level);
    }

    fn process(&mut self, block: &mut [f32]) {
        for sample in block {
            self.volume += (self.target_volume - self.volume) * self.smoothing;
            let level = self.level.follow(sample.abs());
            let over = (level / self.threshold).max(1.0);
            *sample *= over.powf(1.0 / COMPRESSOR_RATIO - 1.0) * self.volume;
        }
    }
}

/// The middle of a level knob changes nothing, and its end is 12 dB more.
pub(crate) fn level_knob(value: f32) -> f32 {
    (value * 2.0).powi(2)
}

pub(crate) fn from_decibels(decibels: f32) -> f32 {
    10_f32.powf(decibels / 20.0)
}
