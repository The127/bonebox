use bonebox_project::{Beats, Drum, Hit, Pattern};
use serde::{Deserialize, Serialize};

const STEPS_PER_BEAT: f64 = 4.0;

/// A beat to start from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Style {
    /// The beat that fits under most riffs.
    Rock,
    /// Feels half as fast, for heavy parts.
    HalfTime,
    /// The kick on every beat.
    Dance,
    /// The snare twice as often.
    Fast,
    /// A snare that marches.
    March,
    /// Only toms and kick.
    Toms,
    /// Nothing yet.
    Empty,
}

impl Style {
    /// The hits of the beat.
    #[must_use]
    pub fn pattern(self) -> Pattern {
        // One letter for each 16th: X is loud, x is normal and o is soft.
        let rows: &[(Drum, &str)] = match self {
            Self::Rock => &[
                (Drum::HiHat, "X.x.X.x.X.x.X.x.X.x.X.x.X.x.X.x."),
                (Drum::Snare, "....X.......X..o....X..o....X..."),
                (Drum::Kick, "X.....x.X.x.....X.....x.X.....x."),
            ],
            Self::HalfTime => &[
                (Drum::HiHat, "X...x...X...x...X...x...X...x..."),
                (Drum::Snare, "........X..............oX......."),
                (Drum::Kick, "X.........x.....X..x......x....."),
            ],
            Self::Dance => &[
                (Drum::OpenHat, "..x...x...x...x."),
                (Drum::Snare, "....X.......X..."),
                (Drum::Kick, "X...X...X...X..."),
            ],
            Self::Fast => &[
                (Drum::HiHat, "X...X...X...X..."),
                (Drum::Snare, "..X...X...X...X."),
                (Drum::Kick, "X...X...X...X.x."),
            ],
            Self::March => &[
                (Drum::Snare, "X..oX.o.X..oXoxoX..oX.o.XoxoXxXx"),
                (Drum::Kick, "X.......X.......X.......X......."),
            ],
            Self::Toms => &[
                (Drum::HighTom, "......x.......x.......x...x.x.x."),
                (Drum::FloorTom, "X..x....X..x....X..x....X......."),
                (Drum::Kick, "X.......X.......X.......X......."),
            ],
            Self::Empty => &[],
        };
        let mut pattern = Pattern { bars: 1, hits: Vec::new() };
        for (drum, row) in rows {
            if row.len() > 16 {
                pattern.bars = 2;
            }
            let mut at = 0.0;
            for step in row.chars() {
                let strength = match step {
                    'X' => 1.0,
                    'x' => 0.7,
                    'o' => 0.3,
                    _ => 0.0,
                };
                pattern.set(Hit { drum: *drum, at: Beats(at / STEPS_PER_BEAT), strength });
                at += 1.0;
            }
        }
        pattern
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_beat_fits_into_its_bars() {
        for style in [
            Style::Rock,
            Style::HalfTime,
            Style::Dance,
            Style::Fast,
            Style::March,
            Style::Toms,
            Style::Empty,
        ] {
            // act
            let pattern = style.pattern();

            // assert
            let length = f64::from(pattern.bars) * Beats::PER_BAR.0;
            assert!(pattern.hits.iter().all(|hit| hit.at.0 < length), "{style:?}");
            assert_eq!(pattern.hits.is_empty(), style == Style::Empty, "{style:?}");
        }
    }
}
