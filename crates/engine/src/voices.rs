use crate::deck::OneShot;

/// More than ten fingers, because notes that you let go still ring for a moment.
const VOICES: usize = 16;
const RELEASE_SECONDS: f64 = 0.04;
const SILENCE: f32 = 0.001;

/// The keys that somebody holds or just let go.
pub(crate) struct Voices {
    voices: [Option<Voice>; VOICES],
    /// How much of a released note is left after each frame.
    fade: f32,
}

struct Voice {
    key: u8,
    shot: OneShot,
    is_held: bool,
    presence: f32,
}

impl Voices {
    pub(crate) fn new(sample_rate: f64) -> Self {
        #[expect(clippy::cast_possible_truncation, reason = "audio")]
        let fade = (-1.0 / (RELEASE_SECONDS * sample_rate)).exp() as f32;
        Self { voices: std::array::from_fn(|_| None), fade }
    }

    /// Returns a note that had to make room.
    pub(crate) fn press(&mut self, key: u8, shot: OneShot) -> Option<OneShot> {
        self.release(key);
        let age = |voice: &Option<Voice>| voice.as_ref().map_or(usize::MAX, |v| v.shot.frame);
        let oldest = self.voices.iter_mut().max_by_key(|voice| age(voice))?;
        let voice = Voice { key, shot, is_held: true, presence: 1.0 };
        oldest.replace(voice).map(|voice| voice.shot)
    }

    pub(crate) fn release(&mut self, key: u8) {
        for voice in self.voices.iter_mut().flatten().filter(|voice| voice.key == key) {
            voice.is_held = false;
        }
    }

    /// Adds one frame of every note to its track. Finished ones go to `done`.
    pub(crate) fn add(&mut self, tracks: &mut [f32], mut done: impl FnMut(OneShot)) {
        for slot in &mut self.voices {
            let Some(voice) = slot else { continue };
            let sample = voice.shot.sound.get(voice.shot.frame);
            if let (Some(sample), true) = (sample, voice.presence > SILENCE) {
                if let Some(track) = tracks.get_mut(voice.shot.track) {
                    *track += sample * voice.shot.level * voice.presence;
                }
                voice.shot.frame += 1;
                if !voice.is_held {
                    voice.presence *= self.fade;
                }
            } else if let Some(voice) = slot.take() {
                done(voice.shot);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note() -> OneShot {
        OneShot { sound: vec![0.5; 48_000].into(), level: 1.0, track: 0, frame: 0 }
    }

    fn play(voices: &mut Voices, frames: usize) -> f32 {
        let mut track = [0.0];
        for _ in 0..frames {
            track = [0.0];
            voices.add(&mut track, drop);
        }
        track[0]
    }

    #[test]
    fn a_note_rings_until_its_key_is_let_go() {
        // arrange
        let mut voices = Voices::new(48_000.0);

        // act
        voices.press(60, note());
        voices.press(64, note());
        let chord = play(&mut voices, 1_000);
        voices.release(64);
        let fading = play(&mut voices, 480);
        let one = play(&mut voices, 24_000);

        // assert
        assert!((chord - 1.0).abs() < 0.001);
        assert!(fading > 0.6 && fading < 0.95, "it fades instead of cracking, but was {fading}");
        assert!((one - 0.5).abs() < 0.001);
    }

    #[test]
    fn too_many_notes_push_the_oldest_one_out() {
        // arrange
        let mut voices = Voices::new(48_000.0);
        for key in 0..16 {
            voices.press(key, note());
            play(&mut voices, 1);
        }

        // act
        let pushed_out = voices.press(100, note());

        // assert
        assert_eq!(pushed_out.map(|shot| shot.frame), Some(16));
    }
}
