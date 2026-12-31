use std::collections::HashMap;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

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
    /// By the id of the track.
    played: Arc<Mutex<HashMap<u32, Played>>>,
    /// Counts up whenever the song changes, so that work for an old one stops.
    wish: Arc<AtomicU64>,
}

struct Played {
    guide: Guide,
    sample_rate: f64,
    /// Missing if macOS can't play it.
    sound: Option<Arc<[f32]>>,
}

impl Guides {
    /// Makes the sound for every track that changed, and waits for it.
    pub(crate) fn prepare(&mut self, wanted: Vec<(u32, Guide)>, sample_rate: f64) {
        self.wish.fetch_add(1, Relaxed);
        for (track, guide) in wanted {
            make(&self.played, track, guide, sample_rate);
        }
    }

    /// Does the same in the background, so that nobody has to wait later.
    pub(crate) fn warm_up(&mut self, wanted: Vec<(u32, Guide)>, sample_rate: f64) {
        let wish = self.wish.fetch_add(1, Relaxed) + 1;
        let (played, newest) = (Arc::clone(&self.played), Arc::clone(&self.wish));
        std::thread::spawn(move || {
            for (track, guide) in wanted {
                if newest.load(Relaxed) != wish {
                    return;
                }
                make(&played, track, guide, sample_rate);
            }
        });
    }

    pub(crate) fn sound(&self, track: u32) -> Option<Arc<[f32]>> {
        lock(&self.played).get(&track)?.sound.clone()
    }
}

fn make(played: &Mutex<HashMap<u32, Played>>, track: u32, guide: Guide, sample_rate: f64) {
    let is_made = lock(played).get(&track).is_some_and(|played| {
        played.guide == guide && (played.sample_rate - sample_rate).abs() < 1.0
    });
    if !is_made {
        let sound = render(guide.program, &guide.frames(sample_rate), sample_rate).map(Arc::from);
        lock(played).insert(track, Played { guide, sample_rate, sound });
    }
}

fn lock(played: &Mutex<HashMap<u32, Played>>) -> MutexGuard<'_, HashMap<u32, Played>> {
    played.lock().unwrap_or_else(PoisonError::into_inner)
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
