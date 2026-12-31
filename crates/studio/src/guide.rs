use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use bonebox_project::{Note, Tempo};
use bonebox_synth::{SynthNote, render};

/// What the app has to play on a track.
#[derive(Clone, PartialEq)]
pub(crate) struct Guide {
    pub(crate) notes: Arc<[Note]>,
    pub(crate) program: u8,
    pub(crate) tempo: Tempo,
    /// Where there are recordings, in frames. The app is silent there.
    pub(crate) recorded: Vec<Range<i64>>,
}

/// Plays the notes that nobody recorded yet, and remembers what it already made.
#[derive(Default)]
pub(crate) struct Guides {
    sample_rate: f64,
    /// By the id of the track.
    played: HashMap<u32, Played>,
}

struct Played {
    guide: Guide,
    /// Missing if macOS can't play it.
    sound: Option<Arc<[f32]>>,
}

impl Guides {
    /// Makes the sound for every track that changed, all at the same time.
    pub(crate) fn prepare(&mut self, wanted: Vec<(u32, Guide)>, sample_rate: f64) {
        if (self.sample_rate - sample_rate).abs() > 1.0 {
            *self = Self { sample_rate, ..Self::default() };
        }
        let changed = wanted.into_iter().filter(|(track, guide)| {
            self.played.get(track).is_none_or(|played| played.guide != *guide)
        });
        let made: Vec<_> = std::thread::scope(|scope| {
            let threads: Vec<_> = changed
                .map(|(track, guide)| {
                    scope.spawn(move || {
                        let sound = render(guide.program, &guide.frames(sample_rate), sample_rate);
                        (track, Played { guide, sound: sound.map(Arc::from) })
                    })
                })
                .collect();
            let join = |thread: std::thread::ScopedJoinHandle<'_, _>| {
                thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            };
            threads.into_iter().map(join).collect()
        });
        self.played.extend(made);
    }

    pub(crate) fn sound(&self, track: u32) -> Option<Arc<[f32]>> {
        self.played.get(&track)?.sound.clone()
    }
}

impl Guide {
    fn frames(&self, sample_rate: f64) -> Vec<SynthNote> {
        let play = |note: &Note| {
            let start = self.tempo.to_frames(note.at, sample_rate);
            let mut end = self.tempo.to_frames(note.at + note.length, sample_rate);
            for recorded in &self.recorded {
                if recorded.contains(&start) {
                    return None;
                }
                if (start..end).contains(&recorded.start) {
                    end = recorded.start;
                }
            }
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "to 127")]
            let velocity = (note.strength.clamp(0.0, 1.0) * 127.0).round() as u8;
            Some(SynthNote {
                pitch: note.pitch,
                start: usize::try_from(start).ok()?,
                end: usize::try_from(end).ok()?,
                velocity,
            })
        };
        self.notes.iter().filter_map(play).collect()
    }
}

#[cfg(test)]
mod tests {
    use bonebox_project::Beats;

    use super::*;

    #[test]
    fn a_recording_silences_the_notes_that_it_covers() {
        // arrange
        let note = |at| Note { pitch: 60, at: Beats(at), length: Beats(1.0), strength: 1.0 };
        let guide = Guide {
            notes: [note(0.0), note(1.5), note(2.0), note(3.0), note(4.0)].into(),
            program: 0,
            tempo: Tempo(60.0),
            recorded: std::iter::once(2_000..4_000).collect(),
        };

        // act
        let frames = guide.frames(1_000.0);

        // assert
        let places: Vec<_> = frames.iter().map(|note| (note.start, note.end)).collect();
        assert_eq!(places, [(0, 1_000), (1_500, 2_000), (4_000, 5_000)]);
    }
}
