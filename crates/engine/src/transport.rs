use std::f64::consts::TAU;
use std::ops::Range;
use std::sync::Arc;

const BEATS_PER_BAR: f64 = 4.0;
const CLICK_SECONDS: f64 = 0.03;
const CLICK_LEVEL: f64 = 0.25;
/// Fades the edges of a take, because a sudden start or end cracks.
const FADE_FRAMES: usize = 128;

/// Everything the audio thread needs to run through the song. Positions are
/// frames from the start of the song, and negative ones are the count-in.
#[derive(Clone, Debug, Default)]
pub struct Roll {
    /// Where to start.
    pub from: i64,
    /// Until where the click counts in, also when the click is off.
    pub count_in_until: i64,
    /// A part of the song that repeats.
    pub repeat: Option<Range<i64>>,
    /// The tempo.
    pub frames_per_beat: f64,
    /// The recordings to play. Where two overlap, only the later one plays.
    pub parts: Vec<Part>,
}

/// A piece of a recording at a place in the song.
#[derive(Clone, Debug)]
pub struct Part {
    /// Where it starts in the song.
    pub start: i64,
    /// The whole recording.
    pub source: Arc<[f32]>,
    /// Which frames of the recording to play.
    pub frames: Range<usize>,
}

impl Part {
    fn at(&self, position: i64) -> Option<f32> {
        let frame = usize::try_from(position - self.start).ok()?;
        if frame >= self.frames.len() {
            return None;
        }
        let from_edge = (frame + 1).min(self.frames.len() - frame).min(FADE_FRAMES);
        #[expect(clippy::cast_precision_loss, reason = "a fade is short")]
        let fade = from_edge as f32 / FADE_FRAMES as f32;
        Some(self.source.get(self.frames.start + frame).copied().unwrap_or(0.0) * fade)
    }
}

/// What the song adds to one frame.
#[derive(Clone, Copy, Default)]
pub(crate) struct Moment {
    pub(crate) recording: f32,
    pub(crate) click: f32,
}

/// Runs through a roll frame by frame on the audio thread.
pub(crate) struct Transport {
    /// Goes back to the deck in the end, because freeing memory can take too
    /// long on the audio thread.
    pub(crate) roll: Box<Roll>,
    position: i64,
    sample_rate: f64,
}

impl Transport {
    pub(crate) fn new(roll: Box<Roll>, sample_rate: f64) -> Self {
        Self { position: roll.from, roll, sample_rate }
    }

    pub(crate) fn position(&self) -> i64 {
        self.position
    }

    pub(crate) fn next(&mut self, click_on: bool) -> Moment {
        let position = self.position;
        let recording = self.roll.parts.iter().rev().find_map(|part| part.at(position));
        let clicks = click_on || position < self.roll.count_in_until;
        let click = if clicks { self.click(position) } else { 0.0 };

        self.position += 1;
        if let Some(repeat) = &self.roll.repeat
            && self.position == repeat.end
        {
            self.position = repeat.start;
        }
        Moment { recording: recording.unwrap_or(0.0), click }
    }

    #[expect(clippy::cast_precision_loss, clippy::cast_possible_truncation, reason = "audio")]
    fn click(&self, position: i64) -> f32 {
        let position = position as f64;
        let beat = (position / self.roll.frames_per_beat).floor();
        let seconds = (position - beat * self.roll.frames_per_beat) / self.sample_rate;
        if seconds > CLICK_SECONDS {
            return 0.0;
        }
        let pitch = if beat.rem_euclid(BEATS_PER_BAR) == 0.0 { 1_600.0 } else { 1_100.0 };
        let fade = 1.0 - seconds / CLICK_SECONDS;
        ((seconds * pitch * TAU).sin() * fade * fade * CLICK_LEVEL) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recording(frames: usize, level: f32) -> Arc<[f32]> {
        vec![level; frames].into()
    }

    fn run(roll: Roll, frames: usize, click: bool) -> Vec<Moment> {
        let mut transport = Transport::new(Box::new(roll), 1_000.0);
        (0..frames).map(|_| transport.next(click)).collect()
    }

    #[test]
    fn plays_a_recording_at_its_place() {
        // arrange
        let part = Part { start: 1_000, source: recording(2_000, 0.5), frames: 500..1_500 };
        let roll = Roll { frames_per_beat: 500.0, parts: vec![part], ..Roll::default() };

        // act
        let moments = run(roll, 3_000, false);

        // assert
        assert_eq!(moments[999].recording, 0.0);
        assert_eq!(moments[1_500].recording, 0.5);
        assert_eq!(moments[2_000].recording, 0.0);
    }

    #[test]
    fn only_the_later_of_two_overlapping_recordings_plays() {
        // arrange
        let part = |start, level| Part { start, source: recording(1_000, level), frames: 0..1_000 };
        let parts = vec![part(0, 0.5), part(400, 0.25)];

        // act
        let moments = run(Roll { frames_per_beat: 500.0, parts, ..Roll::default() }, 1_000, false);

        // assert
        assert_eq!((moments[200].recording, moments[700].recording), (0.5, 0.25));
    }

    #[test]
    fn repeats_a_part_of_the_song() {
        // arrange
        let roll =
            Roll { from: 90, repeat: Some(50..100), frames_per_beat: 500.0, ..Roll::default() };
        let mut transport = Transport::new(Box::new(roll), 1_000.0);

        // act
        let positions: Vec<_> = (0..61)
            .map(|_| {
                transport.next(false);
                transport.position()
            })
            .collect();

        // assert
        assert_eq!((positions[8], positions[9], positions[59]), (99, 50, 50));
    }

    #[test]
    fn counts_in_even_if_the_click_is_off() {
        // arrange
        let roll = Roll { from: -1_000, frames_per_beat: 500.0, ..Roll::default() };

        // act
        let moments = run(roll, 2_000, false);

        // assert
        let clicks = |range: Range<usize>| moments[range].iter().any(|m| m.click != 0.0);
        assert!(clicks(0..100) && clicks(500..600));
        assert!(!clicks(1_000..2_000));
    }
}
