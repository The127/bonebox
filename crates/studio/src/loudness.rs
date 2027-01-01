use std::ops::Range;

use bonebox_engine::play_through;
use ebur128::{EbuR128, Mode};
use serde::Serialize;

use crate::Refused;
use crate::export::Source;
use crate::overview::with_decimals;

/// The loudness standard counts less than this as silence. An amp without a signal stays
/// below it.
const SILENCE_DB: f64 = -70.0;

/// How loud the song is in some bars.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LoudnessOverview {
    /// Everything together, like you hear it.
    pub song: Loudness,
    /// Each track alone.
    pub tracks: Vec<TrackLoudness>,
}

/// How loud one section is.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SectionLoudness {
    /// Where it is.
    #[serde(flatten)]
    pub section: MeasuredSection,
    /// How loud it is.
    #[serde(flatten)]
    pub loudness: LoudnessOverview,
}

/// The bars of a section that are measured.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MeasuredSection {
    /// What it's called, if it has a name.
    pub name: Option<String>,
    /// The bar where it starts. The first bar is 1.
    pub bar: u32,
    /// How many bars are measured. That's only the start of a very long section.
    pub bars: u32,
}

/// How loud a track is.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TrackLoudness {
    /// The id of the track.
    pub id: u32,
    /// What it's called.
    pub name: String,
    /// Whether it's in the song now, because it's neither muted nor next to a solo.
    pub is_heard: bool,
    /// How loud it is, also if it isn't heard.
    #[serde(flatten)]
    pub loudness: Loudness,
}

/// Both are missing if it's silent.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Loudness {
    /// How loud people hear it, without the pauses.
    pub lufs: Option<f64>,
    /// The highest peak. Above 0 it's distorted.
    pub peak_db: Option<f64>,
}

/// Everything that it takes to measure the song, without the studio. It takes a while, so
/// the window must not wait for it.
pub struct Measurement {
    pub(crate) sources: Vec<Source>,
    pub(crate) sample_rate: f64,
    /// Where to measure, in frames of the song.
    pub(crate) place: Range<i64>,
    /// How long the tracks play before, so that echoes and rooms have begun.
    pub(crate) run_up: i64,
}

impl Measurement {
    /// Plays one track after the other, so that there is enough left for the sound of the app.
    ///
    /// # Errors
    ///
    /// Fails if the sample rate makes no sense.
    pub fn run(self) -> Result<LoudnessOverview, Refused> {
        let start = (self.place.start - self.run_up).max(0);
        let skipped = frames(self.place.start - start);
        let length = frames(self.place.end - start);
        let mut song = vec![0.0; length - skipped];
        let mut tracks = Vec::new();
        for source in self.sources {
            let mut parts = source.parts;
            for part in &mut parts {
                part.start -= start;
            }
            let sound = play_through(parts, &source.chain, self.sample_rate, length);
            let sound = &sound[skipped..];
            if source.is_in_song {
                for (sum, sample) in song.iter_mut().zip(sound) {
                    *sum += sample;
                }
            }
            tracks.push(TrackLoudness {
                id: source.id,
                name: source.name,
                is_heard: source.is_in_song,
                loudness: loudness_of(sound, self.sample_rate)?,
            });
        }
        Ok(LoudnessOverview { song: loudness_of(&song, self.sample_rate)?, tracks })
    }
}

fn loudness_of(samples: &[f32], sample_rate: f64) -> Result<Loudness, Refused> {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "48000 or so")]
    let rate = sample_rate.round() as u32;
    let mut meter = EbuR128::new(1, rate, Mode::I).map_err(Refused::because)?;
    meter.add_frames_f32(samples).map_err(Refused::because)?;
    let lufs = meter.loudness_global().map_err(Refused::because)?;
    let peak = samples.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    Ok(Loudness { lufs: audible(lufs), peak_db: audible(20.0 * f64::from(peak).log10()) })
}

fn audible(decibels: f64) -> Option<f64> {
    (decibels > SILENCE_DB).then(|| with_decimals(decibels, 1))
}

fn frames(count: i64) -> usize {
    usize::try_from(count).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(peak: f64) -> Vec<f32> {
        #[expect(clippy::cast_possible_truncation, reason = "samples")]
        let sample = |frame: u32| {
            (peak * (std::f64::consts::TAU * 997.0 * f64::from(frame) / 48_000.0).sin()) as f32
        };
        (0..48_000 * 4).map(sample).collect()
    }

    #[test]
    fn a_full_tone_has_the_loudness_of_the_standard() {
        // act
        let loudness = loudness_of(&tone(1.0), 48_000.0).unwrap();

        // assert
        assert_eq!(loudness, Loudness { lufs: Some(-3.0), peak_db: Some(0.0) });
    }

    #[test]
    fn silence_has_no_loudness() {
        // act
        let loudness = loudness_of(&vec![0.0; 48_000], 48_000.0).unwrap();

        // assert
        assert_eq!(loudness, Loudness { lufs: None, peak_db: None });
    }
}
