use crate::chain::{BLOCK, Chain, ChainSettings};
use crate::transport::{Part, Roll, Transport};

/// Plays a track through its chain as fast as possible. It sounds like the same track
/// in the song, but without the limit that protects the speakers.
#[must_use]
pub fn play_through(
    parts: Vec<Part>,
    settings: &ChainSettings,
    sample_rate: f64,
    frames: usize,
) -> Vec<f32> {
    let mut chain = Chain::new(settings, sample_rate);
    let roll = Roll { frames_per_beat: sample_rate, tracks: vec![parts], ..Roll::default() };
    let mut transport = Transport::new(Box::new(roll), sample_rate);
    let mut level = [1.0];
    let mut song = vec![0.0; frames];
    for block in song.chunks_mut(BLOCK) {
        let mut levels = [0.0; BLOCK];
        for (sample, after) in block.iter_mut().zip(&mut levels) {
            let _no_click = transport.next(false, std::slice::from_mut(sample), &mut level);
            *after = level[0];
        }
        chain.process(block);
        for (sample, level) in block.iter_mut().zip(levels) {
            *sample *= level;
        }
    }
    song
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
        let settings = ChainSettings::amp(Voicing::Guitar, 0.4, 0.3);
        let (mut deck, mut processor) = Deck::new(48_000.0);
        deck.set_click(false);
        deck.set_track(0, &settings);
        processor.process(48_000, |_, _| 0.0, |_, _| {});
        let mut in_song = Vec::new();

        // act
        let tracks = vec![vec![part.clone()]];
        deck.roll(Roll { frames_per_beat: 24_000.0, tracks, ..Roll::default() });
        processor.process(12_000, |_, _| 0.0, |_, sample| in_song.push(sample));
        let alone = play_through(vec![part], &settings, 48_000.0, 12_000);

        // assert
        let difference = in_song.iter().zip(&alone).map(|(a, b)| (a - b).abs());
        assert!(difference.fold(0.0, f32::max) < 0.001);
    }
}
