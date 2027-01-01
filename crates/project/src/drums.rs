use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Beats;

/// Hits closer together than this are the same one. It's a 64th note.
const SAME_PLACE: f64 = 1.0 / 16.0;

/// A part of the drum kit, from the top row of the grid to the bottom one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Drum {
    /// The big cymbal for accents.
    Crash,
    /// The hi-hat, ringing.
    OpenHat,
    /// The hi-hat, closed.
    HiHat,
    /// The higher tom.
    HighTom,
    /// The lowest tom.
    FloorTom,
    /// The snare drum.
    Snare,
    /// The bass drum.
    Kick,
}

impl Drum {
    /// Every part of the kit.
    pub const ALL: [Self; 7] = [
        Self::Crash,
        Self::OpenHat,
        Self::HiHat,
        Self::HighTom,
        Self::FloorTom,
        Self::Snare,
        Self::Kick,
    ];
}

/// A drum kit that comes with the app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum KitName {
    /// A big old rock kit, played with sticks.
    #[default]
    Rusty,
    /// Mallets, a kick that rings and a crash with rivets.
    Ritual,
}

/// What a drum track has instead of recordings.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Drums {
    /// The kit that plays.
    pub kit: KitName,
    /// Your own samples, by the drum that they replace. They are file names in
    /// the folder of the song.
    pub own: BTreeMap<Drum, String>,
    /// The places where drums play. They never overlap.
    pub grooves: Vec<Groove>,
}

impl Drums {
    /// Makes a groove end where the next one starts. Returns `false` if it starts
    /// inside of another one.
    pub(crate) fn fit(&mut self, id: u32) -> bool {
        self.grooves.sort_by(|a, b| a.start.0.total_cmp(&b.start.0));
        let Some(index) = self.grooves.iter().position(|groove| groove.id == id) else {
            return false;
        };
        let starts_inside = |other: &Groove| {
            other.id != id
                && other.start <= self.grooves[index].start
                && other.end() > self.grooves[index].start
        };
        if self.grooves.iter().any(starts_inside) {
            return false;
        }
        if let Some(next) = self.grooves.get(index + 1).map(|next| next.start) {
            let groove = &mut self.grooves[index];
            while groove.bars > 1 && groove.end() > next {
                groove.bars -= 1;
            }
        }
        true
    }
}

/// A beat that repeats for some bars.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Groove {
    /// Unique in the song, also among clips.
    pub id: u32,
    /// Where it starts.
    pub start: Beats,
    /// How long it plays.
    pub bars: u32,
    /// What it plays.
    pub pattern: Pattern,
}

impl Groove {
    /// Where it ends.
    #[must_use]
    pub fn end(&self) -> Beats {
        self.start + Beats(f64::from(self.bars) * Beats::PER_BAR.0)
    }
}

fn is_same_place(one: Beats, other: Beats) -> bool {
    (one.0 - other.0).abs() < SAME_PLACE
}

/// The hits that a groove repeats.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pattern {
    /// Its length, 1 or 2 bars.
    pub bars: u32,
    /// Sorted by time.
    pub hits: Vec<Hit>,
}

/// One stroke. It keeps its exact time and strength, so that a real drummer isn't
/// squeezed into a grid.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Hit {
    /// What is hit.
    pub drum: Drum,
    /// When, from the start of the pattern.
    pub at: Beats,
    /// How hard, above 0 and up to 1.
    pub strength: f64,
}

impl Pattern {
    /// The longest pattern.
    pub const MOST_BARS: u32 = 2;

    /// How hard a drum is hit at a place, or 0 if it isn't.
    #[must_use]
    pub fn strength_at(&self, drum: Drum, at: Beats) -> f64 {
        let hit = self.hits.iter().find(|hit| hit.drum == drum && is_same_place(hit.at, at));
        hit.map_or(0.0, |hit| hit.strength)
    }

    /// Puts a hit into the pattern. It replaces one of the same drum at the same
    /// place, and a strength of 0 only takes that one out.
    pub fn set(&mut self, hit: Hit) {
        self.hits.retain(|old| old.drum != hit.drum || !is_same_place(old.at, hit.at));
        if hit.strength > 0.0 {
            self.hits.push(hit);
            self.hits.sort_by(|a, b| a.at.0.total_cmp(&b.at.0));
        }
    }

    /// Changes the length. A longer pattern starts with what is there twice, so
    /// that you only have to change the second half.
    pub fn set_bars(&mut self, bars: u32) {
        let old_length = Beats(f64::from(self.bars) * Beats::PER_BAR.0);
        if bars > self.bars {
            let again: Vec<_> =
                self.hits.iter().map(|hit| Hit { at: hit.at + old_length, ..*hit }).collect();
            self.hits.extend(again);
        }
        self.bars = bars;
        let length = f64::from(bars) * Beats::PER_BAR.0;
        self.hits.retain(|hit| hit.at.0 < length);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(drum: Drum, at: f64, strength: f64) -> Hit {
        Hit { drum, at: Beats(at), strength }
    }

    #[test]
    fn a_hit_replaces_the_one_at_its_place() {
        // arrange
        let mut pattern = Pattern { bars: 1, hits: vec![] };
        pattern.set(hit(Drum::Snare, 1.0, 0.7));
        pattern.set(hit(Drum::Kick, 1.0, 0.7));

        // act
        pattern.set(hit(Drum::Snare, 1.01, 1.0));
        pattern.set(hit(Drum::Kick, 1.0, 0.0));

        // assert
        assert_eq!(pattern.hits, [hit(Drum::Snare, 1.01, 1.0)]);
    }

    #[test]
    fn a_longer_pattern_starts_as_a_repetition() {
        // arrange
        let mut pattern = Pattern { bars: 1, hits: vec![hit(Drum::Kick, 0.5, 1.0)] };

        // act
        pattern.set_bars(2);
        let longer = pattern.clone();
        pattern.set_bars(1);

        // assert
        assert_eq!(longer.hits, [hit(Drum::Kick, 0.5, 1.0), hit(Drum::Kick, 4.5, 1.0)]);
        assert_eq!(pattern.hits, [hit(Drum::Kick, 0.5, 1.0)]);
    }
}
