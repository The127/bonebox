use std::collections::HashMap;

use bonebox_project::{Beats, Drum, Drums, Tempo};

use crate::Kit;

/// How fast a closing hi-hat cuts off the open one.
const CHOKE_SECONDS: f64 = 0.02;

struct Stroke {
    frame: usize,
    drum: Drum,
    strength: f64,
}

/// Plays a whole drum track into one recording that starts with the song. It ends
/// when the last cymbal has died away.
#[must_use]
pub fn render(drums: &Drums, kit: &Kit, tempo: Tempo, sample_rate: f64) -> Vec<f32> {
    let strokes = strokes(drums, tempo, sample_rate);
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a short time")]
    let choke = (CHOKE_SECONDS * sample_rate) as usize;

    let mut song: Vec<f32> = Vec::new();
    let mut counts: HashMap<Drum, usize> = HashMap::new();
    for (index, stroke) in strokes.iter().enumerate() {
        let count = counts.entry(stroke.drum).or_default();
        let Some((sound, level)) = kit.hit(stroke.drum, stroke.strength, *count) else { continue };
        *count += 1;

        let is_hat = |drum| matches!(drum, Drum::HiHat | Drum::OpenHat);
        let next_hat = strokes[index + 1..].iter().find(|next| is_hat(next.drum));
        let closes = next_hat.filter(|_| is_hat(stroke.drum)).map(|next| next.frame - stroke.frame);
        let frames = closes.map_or(sound.len(), |closes| sound.len().min(closes + choke));

        let end = stroke.frame + frames;
        if song.len() < end {
            song.resize(end, 0.0);
        }
        for (frame, (out, sample)) in song[stroke.frame..end].iter_mut().zip(&*sound).enumerate() {
            let fade = closes.map_or(1.0, |closes| fade(frame, closes, choke));
            *out += sample * level * fade;
        }
    }
    song
}

fn strokes(drums: &Drums, tempo: Tempo, sample_rate: f64) -> Vec<Stroke> {
    let mut strokes = Vec::new();
    for groove in &drums.grooves {
        let length = Beats(f64::from(groove.pattern.bars.max(1)) * Beats::PER_BAR.0);
        let mut start = groove.start;
        while start < groove.end() {
            for hit in &groove.pattern.hits {
                let at = start + hit.at;
                if at < groove.end() {
                    let frame = usize::try_from(tempo.to_frames(at, sample_rate)).unwrap_or(0);
                    strokes.push(Stroke { frame, drum: hit.drum, strength: hit.strength });
                }
            }
            start = start + length;
        }
    }
    strokes.sort_by_key(|stroke| stroke.frame);
    strokes
}

fn fade(frame: usize, closes: usize, choke: usize) -> f32 {
    let over = frame.saturating_sub(closes).min(choke);
    #[expect(clippy::cast_precision_loss, reason = "a short time")]
    let fade = 1.0 - over as f32 / choke.max(1) as f32;
    fade
}

#[cfg(test)]
mod tests {
    use bonebox_project::{Groove, Hit, KitName, Pattern};

    use super::*;

    const RATE: f64 = 44_100.0;
    /// Half a second.
    const BEAT: usize = 22_050;

    fn track(bars: u32, hits: &[(Drum, f64)]) -> Drums {
        let hit = |&(drum, at)| Hit { drum, at: Beats(at), strength: 1.0 };
        let pattern = Pattern { bars: 1, hits: hits.iter().map(hit).collect() };
        let groove = Groove { id: 1, start: Beats(4.0), bars, pattern };
        Drums { grooves: vec![groove], ..Drums::default() }
    }

    fn loudness(song: &[f32], from: usize, frames: usize) -> f32 {
        song[from..from + frames].iter().fold(0.0, |peak, sample| peak.max(sample.abs()))
    }

    #[test]
    fn the_pattern_repeats_for_the_length_of_the_groove() {
        // arrange
        let kit = Kit::load(KitName::Rusty, RATE);

        // act
        let song = render(&track(2, &[(Drum::Kick, 1.0)]), &kit, Tempo(120.0), RATE);

        // assert
        let kicks = [5, 9].map(|beat| loudness(&song, beat * BEAT, 2_000));
        assert!(kicks.iter().all(|kick| *kick > 0.5), "{kicks:?}");
        assert!(loudness(&song, 0, 5 * BEAT) < 0.001);
        assert!(song.len() < 13 * BEAT, "nothing plays after the end");
    }

    #[test]
    fn a_closed_hi_hat_stops_the_open_one() {
        // arrange
        let kit = Kit::load(KitName::Rusty, RATE);
        let ringing = track(1, &[(Drum::OpenHat, 0.0)]);
        let closed = track(1, &[(Drum::OpenHat, 0.0), (Drum::HiHat, 1.0)]);

        // act
        let [ringing, closed] =
            [ringing, closed].map(|drums| render(&drums, &kit, Tempo(120.0), RATE));

        // assert
        let later = 4 * BEAT + BEAT + BEAT * 9 / 10;
        assert!(loudness(&closed, later, 1_000) < loudness(&ringing, later, 1_000) / 2.0);
    }
}
