use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;

use bonebox_project::{Drum, KitName};
use hound::WavReader;

const KIT_RATE: f64 = 44_100.0;
const OWN_PEAK: f32 = 0.8;
/// Longer samples are more likely a whole song than a drum.
const LONGEST_SECONDS: f64 = 10.0;

/// The sounds of a drum kit.
#[derive(Clone)]
pub struct Kit {
    drums: HashMap<Drum, Sample>,
}

/// The sound of one drum, recorded at one or more strengths.
#[derive(Clone)]
pub struct Sample {
    /// From soft to loud.
    layers: Vec<Layer>,
}

#[derive(Clone)]
struct Layer {
    peak: f32,
    /// The same hit more than once, because a repeated one sounds like a machine.
    versions: Vec<Arc<[f32]>>,
}

macro_rules! layers {
    ($kit:literal, $drum:literal, $($layer:literal)+) => {
        &[$([
            include_bytes!(concat!("../kits/", $kit, "/", $drum, "_", $layer, "_1.wav")),
            include_bytes!(concat!("../kits/", $kit, "/", $drum, "_", $layer, "_2.wav")),
        ]),+]
    };
}

type Files = &'static [[&'static [u8]; 2]];

const RUSTY: [(Drum, Files); 7] = [
    (Drum::Crash, layers!("rusty", "crash", 1 2 3)),
    (Drum::OpenHat, layers!("rusty", "open_hat", 1 2 3)),
    (Drum::HiHat, layers!("rusty", "hi_hat", 1 2 3)),
    (Drum::HighTom, layers!("rusty", "high_tom", 1 2 3)),
    (Drum::FloorTom, layers!("rusty", "floor_tom", 1 2 3)),
    (Drum::Snare, layers!("rusty", "snare", 1 2 3 4)),
    (Drum::Kick, layers!("rusty", "kick", 1 2 3 4)),
];

const RITUAL: [(Drum, Files); 7] = [
    (Drum::Crash, layers!("ritual", "crash", 1 2 3)),
    (Drum::OpenHat, layers!("ritual", "open_hat", 1 2 3)),
    (Drum::HiHat, layers!("ritual", "hi_hat", 1 2 3)),
    (Drum::HighTom, layers!("ritual", "high_tom", 1 2 3)),
    (Drum::FloorTom, layers!("ritual", "floor_tom", 1 2 3)),
    (Drum::Snare, layers!("ritual", "snare", 1 2 3)),
    (Drum::Kick, layers!("ritual", "kick", 1 2 3)),
];

impl Kit {
    /// Unpacks a kit for the sample rate of the audio interface.
    #[must_use]
    pub fn load(name: KitName, sample_rate: f64) -> Self {
        let files = match name {
            KitName::Rusty => &RUSTY,
            KitName::Ritual => &RITUAL,
        };
        let drums = files.iter().map(|(drum, layers)| {
            let layers = layers.iter().map(|versions| {
                Layer::new(
                    versions
                        .iter()
                        .map(|file| resample(&unpack(file), KIT_RATE, sample_rate).into()),
                )
            });
            (*drum, Sample { layers: layers.collect() })
        });
        Self { drums: drums.collect() }
    }

    /// Puts one of your own samples in the place of a drum.
    pub fn replace(&mut self, drum: Drum, sample: Sample) {
        self.drums.insert(drum, sample);
    }

    /// The sound of a hit and how loud to play it. `count` says how many times
    /// this drum was hit before.
    #[must_use]
    pub fn hit(&self, drum: Drum, strength: f64, count: usize) -> Option<(Arc<[f32]>, f32)> {
        self.drums.get(&drum)?.hit(strength, count)
    }
}

impl Sample {
    /// Makes a sample of your own ready to play, at the loudness of the kits.
    #[must_use]
    pub fn own(samples: &[f32], from_rate: f64, sample_rate: f64) -> Self {
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "seconds")]
        let longest = (LONGEST_SECONDS * from_rate) as usize;
        let mut sound = resample(&samples[..samples.len().min(longest)], from_rate, sample_rate);
        let peak = peak_of(&sound);
        if peak > 0.0 {
            for sample in &mut sound {
                *sample *= OWN_PEAK / peak;
            }
        }
        Self { layers: vec![Layer::new([sound.into()])] }
    }

    fn hit(&self, strength: f64, count: usize) -> Option<(Arc<[f32]>, f32)> {
        #[expect(clippy::cast_possible_truncation, reason = "a strength is a small number")]
        let strength = strength.clamp(0.0, 1.0) as f32;
        #[expect(clippy::cast_precision_loss, reason = "there are only a few layers")]
        let place = strength * self.layers.len() as f32;
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "small")]
        let below = (place.ceil() as usize).saturating_sub(1).min(self.layers.len() - 1);
        let layer = &self.layers[below];

        // Between two layers the loudness rises evenly, so that every strength
        // sounds a little different.
        let softer = if below == 0 { 0.0 } else { self.layers[below - 1].peak };
        #[expect(clippy::cast_precision_loss, reason = "there are only a few layers")]
        let loudness = softer + (layer.peak - softer) * (place - below as f32);
        let level = if layer.peak > 0.0 { loudness / layer.peak } else { 0.0 };
        Some((Arc::clone(layer.versions.get(count % layer.versions.len())?), level))
    }
}

impl Layer {
    fn new(versions: impl IntoIterator<Item = Arc<[f32]>>) -> Self {
        let versions: Vec<_> = versions.into_iter().collect();
        let peak = versions.iter().map(|version| peak_of(version)).fold(0.0, f32::max);
        Self { peak, versions }
    }
}

fn peak_of(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, sample| peak.max(sample.abs()))
}

fn unpack(file: &[u8]) -> Vec<f32> {
    let reader = WavReader::new(Cursor::new(file)).expect("the kits are WAV files");
    let samples = reader.into_samples::<i16>();
    samples.map(|s| f32::from(s.expect("the kits aren't damaged")) / 32_768.0).collect()
}

/// Draws a smooth curve through the samples and reads it at the new rate.
fn resample(samples: &[f32], from: f64, to: f64) -> Vec<f32> {
    if (from - to).abs() < 1.0 {
        return samples.to_vec();
    }
    let step = from / to;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "a sample has a few seconds"
    )]
    let frames = (samples.len() as f64 / step) as usize;
    let at = |index: isize| {
        usize::try_from(index).ok().and_then(|index| samples.get(index)).copied().unwrap_or(0.0)
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "a sample has a few seconds"
    )]
    let read = |frame: usize| {
        let place = frame as f64 * step;
        let index = place.floor() as isize;
        let between = (place - place.floor()) as f32;
        curve([at(index - 1), at(index), at(index + 1), at(index + 2)], between)
    };
    (0..frames).map(read).collect()
}

/// The curve by Catmull and Rom, between the second and the third point.
fn curve([before, from, to, after]: [f32; 4], t: f32) -> f32 {
    let bend = 2.0 * before - 5.0 * from + 4.0 * to - after;
    from + 0.5 * t * (to - before + t * (bend + t * (3.0 * (from - to) + after - before)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_harder_hit_is_louder() {
        for name in [KitName::Rusty, KitName::Ritual] {
            // arrange
            let kit = Kit::load(name, 44_100.0);

            for drum in Drum::ALL {
                // act
                let loudness = [0.1, 0.3, 0.6, 0.8, 1.0].map(|strength| {
                    let (sound, level) = kit.hit(drum, strength, 0).unwrap();
                    peak_of(&sound) * level
                });

                // assert
                assert!(loudness.is_sorted(), "{name:?} {drum:?}: {loudness:?}");
                assert!(loudness[0] > 0.0 && loudness[4] > 0.25, "{name:?} {drum:?}");
            }
        }
    }

    #[test]
    fn two_hits_in_a_row_are_different_recordings() {
        // arrange
        let kit = Kit::load(KitName::Rusty, 44_100.0);

        // act
        let first = kit.hit(Drum::Snare, 1.0, 0).unwrap().0;
        let second = kit.hit(Drum::Snare, 1.0, 1).unwrap().0;

        // assert
        assert_ne!(first, second);
    }

    #[test]
    fn a_kit_keeps_its_pitch_at_another_sample_rate() {
        // arrange
        let wave: Vec<f32> = (0_u16..4_410).map(|n| (f32::from(n) * 0.0626).sin()).collect();

        // act
        let faster = resample(&wave, 44_100.0, 48_000.0);

        // assert
        let turns =
            |samples: &[f32]| samples.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        assert_eq!(faster.len(), 4_800);
        assert!(turns(&wave).abs_diff(turns(&faster)) <= 1);
        assert!((peak_of(&faster) - 1.0).abs() < 0.01);
    }
}
