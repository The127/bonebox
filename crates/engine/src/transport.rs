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
    /// The recordings of each track, in the order of the tracks. Where two parts
    /// of a track overlap, only the later one plays.
    pub tracks: Vec<Vec<Part>>,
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
    /// How loud it is after the amp. Before it, this would change the distortion.
    pub level: f32,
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

    /// Goes on in a changed song at the same place, and leaves the old one in
    /// `roll`.
    pub(crate) fn exchange(&mut self, roll: &mut Box<Roll>) {
        std::mem::swap(&mut self.roll, roll);
    }

    pub(crate) fn position(&self) -> i64 {
        self.position
    }

    /// Puts what each track recorded for this frame into `tracks`, and returns
    /// the click. `levels` is for after the amp, and stays while a track is silent.
    pub(crate) fn next(&mut self, click_on: bool, tracks: &mut [f32], levels: &mut [f32]) -> f32 {
        let position = self.position;
        let tracks = tracks.iter_mut().zip(levels);
        for ((sample, level), parts) in tracks.zip(&self.roll.tracks) {
            let mut parts = parts.iter().rev();
            let playing = parts.find_map(|part| Some((part.at(position)?, part.level)));
            *sample = playing.map_or(0.0, |(sample, _)| sample);
            *level = playing.map_or(*level, |(_, level)| level);
        }
        let clicks = click_on || position < self.roll.count_in_until;
        let click = if clicks { self.click(position) } else { 0.0 };

        self.position += 1;
        if let Some(repeat) = &self.roll.repeat
            && self.position == repeat.end
        {
            self.position = repeat.start;
        }
        click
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

    struct Moment {
        tracks: [f32; 2],
        click: f32,
    }

    fn run(roll: Roll, frames: usize, click_on: bool) -> Vec<Moment> {
        let mut transport = Transport::new(Box::new(roll), 1_000.0);
        let mut next = || {
            let mut tracks = [0.0; 2];
            let click = transport.next(click_on, &mut tracks, &mut [1.0; 2]);
            Moment { tracks, click }
        };
        (0..frames).map(|_| next()).collect()
    }

    #[test]
    fn plays_a_recording_at_its_place() {
        // arrange
        let part =
            Part { start: 1_000, source: recording(2_000, 0.5), frames: 500..1_500, level: 1.0 };
        let roll = Roll { frames_per_beat: 500.0, tracks: vec![vec![part]], ..Roll::default() };

        // act
        let moments = run(roll, 3_000, false);

        // assert
        assert_eq!(moments[999].tracks[0], 0.0);
        assert_eq!(moments[1_500].tracks[0], 0.5);
        assert_eq!(moments[2_000].tracks[0], 0.0);
    }

    #[test]
    fn only_the_later_of_two_overlapping_recordings_plays() {
        // arrange
        let part = |start, level| Part {
            start,
            source: recording(1_000, level),
            frames: 0..1_000,
            level: 1.0,
        };
        let tracks = vec![vec![part(0, 0.5), part(400, 0.25)], vec![part(0, 0.125)]];

        // act
        let moments = run(Roll { frames_per_beat: 500.0, tracks, ..Roll::default() }, 1_000, false);

        // assert
        assert_eq!((moments[200].tracks[0], moments[700].tracks[0]), (0.5, 0.25));
        assert_eq!(moments[700].tracks[1], 0.125, "the other track isn't affected");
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
                transport.next(false, &mut [], &mut []);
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
