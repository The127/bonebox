use crate::amp::{Amp, AmpSettings};
use crate::transport::{Part, Roll, Transport};

const WARM_UP_SECONDS: f64 = 0.5;

/// Plays a track through its amp as fast as possible. It sounds like the same track
/// in the song, but without the limit that protects the speakers.
#[must_use]
pub fn play_through_amp(
    parts: Vec<Part>,
    settings: AmpSettings,
    sample_rate: f64,
    frames: usize,
) -> Vec<f32> {
    let mut amp = Amp::new(sample_rate);
    amp.set(settings);
    amp.settle();
    // An amp makes a small thump when it's switched on, which has to be over before the
    // song starts.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a moment")]
    for _ in 0..(WARM_UP_SECONDS * sample_rate) as usize {
        amp.process(0.0);
    }
    let roll = Roll { frames_per_beat: sample_rate, tracks: vec![parts], ..Roll::default() };
    let mut transport = Transport::new(Box::new(roll), sample_rate);
    let mut level = [1.0];
    let mut frame = || {
        let mut recording = [0.0];
        let _no_click = transport.next(false, &mut recording, &mut level);
        amp.process(recording[0]) * level[0]
    };
    (0..frames).map(|_| frame()).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::amp::Voicing;
    use crate::deck::Deck;

    #[test]
    fn sounds_like_the_same_track_in_the_song() {
        // arrange
        let source: Arc<[f32]> =
            (0_u16..9_600).map(|n| (f32::from(n) * 0.03).sin() * 0.2).collect();
        let part = Part { start: 1_000, source, frames: 0..9_600, level: 0.5 };
        let settings = AmpSettings { voicing: Voicing::Guitar, gain: 0.4, volume: 0.3 };
        let (mut deck, mut processor) = Deck::new(48_000.0);
        deck.set_click(false);
        deck.set_track(0, settings);
        processor.process(48_000, |_, _| 0.0, |_, _| {});
        let mut in_song = Vec::new();

        // act
        let tracks = vec![vec![part.clone()]];
        deck.roll(Roll { frames_per_beat: 24_000.0, tracks, ..Roll::default() });
        processor.process(12_000, |_, _| 0.0, |_, sample| in_song.push(sample));
        let alone = play_through_amp(vec![part], settings, 48_000.0, 12_000);

        // assert
        let difference = in_song.iter().zip(&alone).map(|(a, b)| (a - b).abs());
        assert!(difference.fold(0.0, f32::max) < 0.001);
    }
}
