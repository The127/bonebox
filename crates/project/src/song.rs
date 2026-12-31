use serde::{Deserialize, Serialize};

use crate::{Beats, Tempo};

/// One state of the song. An edit makes a new one and leaves the old one as it
/// is, so undo only has to go back to it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Song {
    /// The speed of the whole song.
    pub tempo: Tempo,
    /// Frames per second of all recordings. Missing until the first one.
    pub sample_rate: Option<f64>,
    /// The places where something was recorded.
    pub clips: Vec<Clip>,
    last_id: u32,
}

/// A place in the song with everything that was tried there. One of the takes
/// plays.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    /// Stays the same for as long as the clip exists.
    pub id: u32,
    /// Oldest first.
    pub takes: Vec<Take>,
    /// The id of the take that plays.
    pub playing: u32,
}

/// A part of a recording at a place in the song.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Take {
    /// Unique in the song.
    pub id: u32,
    /// The file name of the recording.
    pub recording: String,
    /// The first frame of the recording that belongs to the take.
    pub first_frame: u64,
    /// How many frames belong to the take.
    pub frames: u64,
    /// Where it starts in the song.
    pub start: Beats,
}

/// A take before it has a place in a clip.
#[derive(Clone, Debug, PartialEq)]
pub struct NewTake {
    /// The file name of the recording.
    pub recording: String,
    /// The first frame of the recording that belongs to the take.
    pub first_frame: u64,
    /// How many frames belong to the take.
    pub frames: u64,
    /// Where it starts in the song.
    pub start: Beats,
}

/// How the guitar sounds. Undo leaves it alone.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sound {
    /// The distortion, from 0 to 10.
    pub gain: f32,
    /// The loudness, from 0 to 10.
    pub volume: f32,
}

impl Clip {
    /// The take that plays.
    #[must_use]
    pub fn playing_take(&self) -> Option<&Take> {
        self.takes.iter().find(|take| take.id == self.playing)
    }
}

impl Song {
    /// Adds the passes of one recording. `playing` is the index of the one that
    /// plays. They join a clip if they mostly cover the same place as that clip,
    /// and make a new one if not.
    #[must_use]
    pub fn with_takes(&self, sample_rate: f64, new: Vec<NewTake>, playing: usize) -> Self {
        let mut song = self.clone();
        song.sample_rate = Some(sample_rate);
        let takes: Vec<Take> = new.into_iter().map(|take| song.numbered(take)).collect();
        let Some(playing) = takes.get(playing).cloned() else { return self.clone() };

        let same_place = song.clips.iter().position(|clip| {
            clip.playing_take().is_some_and(|take| self.mostly_overlap(take, &playing, sample_rate))
        });
        let mut clip = match same_place {
            Some(index) => song.clips.remove(index),
            None => Clip { id: song.next_id(), takes: Vec::new(), playing: 0 },
        };
        clip.takes.extend(takes);
        clip.playing = playing.id;
        // Where clips overlap a little, the last one in the list plays.
        song.clips.push(clip);
        song
    }

    /// Lets another take of a clip play. Returns `None` if it doesn't exist.
    #[must_use]
    pub fn with_playing(&self, clip: u32, take: u32) -> Option<Self> {
        let mut song = self.clone();
        let clip = song.clips.iter_mut().find(|other| other.id == clip)?;
        clip.takes.iter().find(|other| other.id == take)?;
        clip.playing = take;
        Some(song)
    }

    /// Takes a clip out of the song. Its recordings stay on disk. Returns `None`
    /// if it doesn't exist.
    #[must_use]
    pub fn without_clip(&self, clip: u32) -> Option<Self> {
        let mut song = self.clone();
        song.clips.retain(|other| other.id != clip);
        (song.clips.len() < self.clips.len()).then_some(song)
    }

    /// Changes the speed. Recordings keep their bar but aren't stretched.
    #[must_use]
    pub fn with_tempo(&self, tempo: Tempo) -> Self {
        Self { tempo, ..self.clone() }
    }

    fn numbered(&mut self, take: NewTake) -> Take {
        Take {
            id: self.next_id(),
            recording: take.recording,
            first_frame: take.first_frame,
            frames: take.frames,
            start: take.start,
        }
    }

    fn next_id(&mut self) -> u32 {
        self.last_id += 1;
        self.last_id
    }

    fn mostly_overlap(&self, a: &Take, b: &Take, sample_rate: f64) -> bool {
        let range = |take: &Take| {
            let start = self.tempo.to_frames(take.start, sample_rate);
            (start, start + take.frames.cast_signed())
        };
        let ((a_start, a_end), (b_start, b_end)) = (range(a), range(b));
        let shared = a_end.min(b_end) - a_start.max(b_start);
        let shorter = (a_end - a_start).min(b_end - b_start);
        shared * 2 >= shorter
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;
    /// Two seconds, which is a bar at the standard tempo.
    const BAR: u64 = 96_000;

    fn take(bar: f64, bars: u64) -> NewTake {
        let start = Beats(bar * 4.0);
        NewTake { recording: "1.wav".to_owned(), first_frame: 0, frames: bars * BAR, start }
    }

    #[test]
    fn a_second_try_at_the_same_place_joins_the_clip_and_plays() {
        // arrange
        let song = Song::default().with_takes(RATE, vec![take(0.0, 4)], 0);

        // act
        let song = song.with_takes(RATE, vec![take(0.0, 3)], 0);

        // assert
        assert_eq!(song.clips.len(), 1);
        assert_eq!(song.clips[0].takes.len(), 2);
        assert_eq!(song.clips[0].playing, song.clips[0].takes[1].id);
    }

    #[test]
    fn a_recording_somewhere_else_makes_a_new_clip() {
        // arrange
        let song = Song::default().with_takes(RATE, vec![take(0.0, 4)], 0);

        // act
        let song = song.with_takes(RATE, vec![take(3.0, 4)], 0);

        // assert
        assert_eq!(song.clips.len(), 2);
    }

    #[test]
    fn an_older_take_can_play_again() {
        // arrange
        let song = Song::default().with_takes(RATE, vec![take(0.0, 4), take(0.0, 4)], 1);
        let (clip, first) = (song.clips[0].id, song.clips[0].takes[0].id);

        // act
        let changed = song.with_playing(clip, first).unwrap();
        let unknown = song.with_playing(clip, 99);

        // assert
        assert_eq!(changed.clips[0].playing, first);
        assert_eq!(unknown, None);
    }

    #[test]
    fn ids_are_never_used_twice() {
        // arrange
        let song = Song::default().with_takes(RATE, vec![take(0.0, 4)], 0);
        let removed = song.clips[0].id;

        // act
        let song = song.without_clip(removed).unwrap();
        let song = song.with_takes(RATE, vec![take(0.0, 4)], 0);

        // assert
        assert_ne!(song.clips[0].id, removed);
    }
}
