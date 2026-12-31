use bonebox_project::{Beats, Drum, Groove, Hit, Note, Pattern};

const BARS: u32 = Pattern::MOST_BARS;

/// A hit somewhere in the song.
#[derive(Clone, Copy)]
pub(crate) struct DrumHit {
    drum: Drum,
    at: f64,
    strength: f64,
}

impl DrumHit {
    /// Every number stands for a drum in General MIDI. Returns `None` for things
    /// that our kits don't have, like a whistle.
    pub(crate) fn from_midi(note: &Note) -> Option<Self> {
        let drum = match note.pitch {
            35 | 36 => Drum::Kick,
            37..=40 => Drum::Snare,
            42 | 44 | 51 | 53 | 54 | 59 => Drum::HiHat,
            46 => Drum::OpenHat,
            49 | 52 | 55 | 57 => Drum::Crash,
            41 | 43 | 45 => Drum::FloorTom,
            47 | 48 | 50 => Drum::HighTom,
            _ => return None,
        };
        Some(Self { drum, at: note.at.0, strength: note.strength })
    }
}

/// Cuts a whole song into beats of two bars. The same beat again and again becomes
/// one longer groove.
pub(crate) fn grooves(hits: &[DrumHit]) -> Vec<Groove> {
    let length = f64::from(BARS) * Beats::PER_BAR.0;
    let mut grooves: Vec<Groove> = Vec::new();
    let mut rest = hits;
    while let Some(first) = rest.first() {
        let start = (first.at / length).floor() * length;
        let count = rest.iter().take_while(|hit| hit.at < start + length).count();
        let (now, later) = rest.split_at(count);
        rest = later;

        let mut pattern = Pattern { bars: BARS, hits: Vec::new() };
        for hit in now {
            pattern.set(Hit { drum: hit.drum, at: Beats(hit.at - start), strength: hit.strength });
        }
        match grooves.last_mut() {
            Some(last) if last.end() == Beats(start) && last.pattern == pattern => {
                last.bars += BARS;
            }
            _ => grooves.push(Groove { id: 0, start: Beats(start), bars: BARS, pattern }),
        }
    }
    grooves
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repeated_beat_is_one_groove() {
        // arrange
        let kick = |at| DrumHit { drum: Drum::Kick, at, strength: 1.0 };
        let hits = [kick(0.0), kick(8.0), kick(16.0), kick(17.0), kick(32.0)];

        // act
        let grooves = grooves(&hits);

        // assert
        let places: Vec<_> = grooves.iter().map(|g| (g.start.0, g.bars)).collect();
        assert_eq!(places, [(0.0, 4), (16.0, 2), (32.0, 2)]);
    }
}
