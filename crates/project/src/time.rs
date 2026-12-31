use std::ops::{Add, Sub};

use serde::{Deserialize, Serialize};

/// A place or a length in the song, counted in beats from its start. Seconds
/// and frames are plain numbers, and only a [`Tempo`] turns one into the other.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Beats(pub f64);

impl Beats {
    /// Every bar has four beats for now.
    pub const PER_BAR: Self = Self(4.0);
}

impl Add for Beats {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }
}

impl Sub for Beats {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self(self.0 - other.0)
    }
}

/// How fast the song is, in beats per minute.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tempo(pub f64);

impl Default for Tempo {
    fn default() -> Self {
        Self(120.0)
    }
}

impl Tempo {
    /// The length of a beat in frames.
    #[must_use]
    pub fn frames_per_beat(self, sample_rate: f64) -> f64 {
        60.0 / self.0 * sample_rate
    }

    /// The frame closest to a place in the song.
    #[must_use]
    pub fn to_frames(self, beats: Beats, sample_rate: f64) -> i64 {
        #[expect(clippy::cast_possible_truncation, reason = "a song has far fewer frames")]
        let frames = (beats.0 * self.frames_per_beat(sample_rate)).round() as i64;
        frames
    }

    /// The place in the song that a frame has.
    #[must_use]
    pub fn to_beats(self, frames: i64, sample_rate: f64) -> Beats {
        #[expect(clippy::cast_precision_loss, reason = "a song has far fewer frames")]
        let frames = frames as f64;
        Beats(frames / self.frames_per_beat(sample_rate))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_and_beats_turn_into_each_other() {
        // arrange
        let tempo = Tempo(120.0);

        // act
        let frames = tempo.to_frames(Beats(3.0), 48_000.0);
        let beats = tempo.to_beats(-24_000, 48_000.0);

        // assert
        assert_eq!(frames, 72_000);
        assert_eq!(beats, Beats(-1.0));
    }
}
