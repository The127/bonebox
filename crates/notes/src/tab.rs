use bonebox_project::Note;

/// Notes that start this close together are one chord.
const SAME_TIME: f64 = 0.03;
const HIGHEST_FRET: u8 = 22;
/// How many frets a hand reaches without a stretch.
const REACH: u8 = 3;
/// How many ways to play a chord are compared with the next one.
const WAYS: usize = 48;

/// Where to play a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// Counted from the lowest string, which is 0.
    pub string: usize,
    /// 0 is the open string.
    pub fret: u8,
    /// How many octaves higher than written it's played, because the instrument
    /// doesn't go that low. Negative if it doesn't go that high.
    pub octaves: i8,
}

#[derive(Clone)]
struct Way {
    /// One for each note of the chord.
    places: Vec<Option<Place>>,
    effort: f64,
    /// The fret of the first finger. Four fingers cover four frets, so there is one
    /// way for every place where the hand can be. Open strings leave it where it is.
    hand: Option<u8>,
}

struct Step {
    way: Way,
    total: f64,
    hand: f64,
    from: usize,
}

/// Finds a way to play notes on strings that moves the hand as little as possible.
/// The notes have to be sorted by time. A note gets `None` if all strings are taken.
#[must_use]
pub fn tab(notes: &[Note], strings: &[u8]) -> Vec<Option<Place>> {
    if strings.is_empty() {
        return vec![None; notes.len()];
    }
    let chords: Vec<&[Note]> = notes.chunk_by(|a, b| (b.at.0 - a.at.0).abs() < SAME_TIME).collect();

    // For each way to play a chord, the best way to get there. This is the search
    // by Viterbi, which finds the easiest path through the whole song.
    let mut steps: Vec<Vec<Step>> = Vec::new();
    for chord in &chords {
        let mut next = Vec::new();
        for way in ways(chord, strings) {
            let step = match steps.last() {
                None => {
                    let hand = f64::from(way.hand.unwrap_or(1));
                    Step { total: way.effort, hand, from: 0, way }
                }
                Some(before) => {
                    let total = |step: &Step| {
                        let hand = way.hand.map_or(step.hand, f64::from);
                        step.total + way.effort + (hand - step.hand).abs()
                    };
                    let from = (0..before.len())
                        .min_by(|a, b| total(&before[*a]).total_cmp(&total(&before[*b])))
                        .unwrap_or(0);
                    let hand = way.hand.map_or(before[from].hand, f64::from);
                    Step { total: total(&before[from]), hand, from, way }
                }
            };
            next.push(step);
        }
        steps.push(next);
    }

    let last = steps.last().map_or(0, |last| {
        (0..last.len()).min_by(|a, b| last[*a].total.total_cmp(&last[*b].total)).unwrap_or(0)
    });
    let mut chosen = Vec::with_capacity(steps.len());
    let mut index = last;
    for step in steps.iter().rev() {
        chosen.push(&step[index].way.places);
        index = step[index].from;
    }
    chosen.into_iter().rev().flatten().copied().collect()
}

/// The easiest ways to play one chord.
fn ways(chord: &[Note], strings: &[u8]) -> Vec<Way> {
    let mut ways = vec![Vec::new()];
    for note in chord {
        let places = places(note.pitch, strings);
        let mut longer = Vec::new();
        for way in &ways {
            let is_free = |place: &Place| {
                way.iter().flatten().all(|other: &Place| other.string != place.string)
            };
            let mut found = false;
            for place in places.iter().filter(|place| is_free(place)) {
                let mut way: Vec<Option<Place>> = way.clone();
                way.push(Some(*place));
                longer.push(way);
                found = true;
            }
            if !found {
                let mut way = way.clone();
                way.push(None);
                longer.push(way);
            }
        }
        ways = longer;
    }
    let mut ways: Vec<Way> = ways.into_iter().flat_map(|places| rate(&places)).collect();
    ways.sort_by(|a, b| a.effort.total_cmp(&b.effort));
    ways.truncate(WAYS);
    ways
}

fn places(pitch: u8, strings: &[u8]) -> Vec<Place> {
    let lowest = strings.iter().copied().min().unwrap_or(0);
    let highest = strings.iter().copied().max().unwrap_or(0) + HIGHEST_FRET;
    let (mut pitch, mut octaves) = (pitch, 0);
    while pitch < lowest {
        pitch += 12;
        octaves += 1;
    }
    while pitch > highest {
        pitch -= 12;
        octaves -= 1;
    }
    let on_string = |(string, open): (usize, &u8)| {
        let fret = pitch.checked_sub(*open).filter(|fret| *fret <= HIGHEST_FRET)?;
        Some(Place { string, fret, octaves })
    };
    strings.iter().enumerate().filter_map(on_string).collect()
}

fn rate(places: &[Option<Place>]) -> Vec<Way> {
    let fretted = || places.iter().flatten().map(|place| place.fret).filter(|fret| *fret > 0);
    let mut effort = 0.0;
    let mut hands = vec![None];
    if let (Some(low), Some(high)) = (fretted().min(), fretted().max()) {
        hands = (high.saturating_sub(REACH).clamp(1, low)..=low).map(Some).collect();
        let stretch = (high - low).saturating_sub(REACH);
        effort += f64::from(stretch) * 8.0 + f64::from(high - low) * 0.5;
        // High up the neck is harder to see and sounds duller on low strings.
        effort += f64::from(low) * 0.15;
    }
    let left_out = places.iter().filter(|place| place.is_none()).count();
    effort += f64::from(u32::try_from(left_out).unwrap_or(u32::MAX)) * 50.0;
    // Skipped strings in the middle of a chord have to be muted.
    let mut used: Vec<usize> = places.iter().flatten().map(|place| place.string).collect();
    used.sort_unstable();
    let skipped: usize = used.windows(2).map(|pair| pair[1] - pair[0] - 1).sum();
    effort += f64::from(u32::try_from(skipped).unwrap_or(0)) * 1.5;
    hands.into_iter().map(|hand| Way { places: places.to_vec(), effort, hand }).collect()
}

#[cfg(test)]
mod tests {
    use bonebox_project::{Beats, Instrument, Tuning};

    use super::*;

    fn notes(chords: &[&[u8]]) -> Vec<Note> {
        let mut at = -1.0;
        let mut notes = Vec::new();
        for chord in chords {
            at += 1.0;
            notes.extend(chord.iter().map(|pitch| Note {
                pitch: *pitch,
                at: Beats(at),
                length: Beats(1.0),
                strength: 1.0,
            }));
        }
        notes
    }

    /// Writes "string/fret", with the lowest string as 0.
    fn play(chords: &[&[u8]], instrument: Instrument, tuning: Tuning) -> String {
        let places = tab(&notes(chords), &instrument.strings(tuning));
        let text = |place: &Option<Place>| {
            place.map_or("-".to_owned(), |place| format!("{}/{}", place.string, place.fret))
        };
        places.iter().map(text).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_power_chord_lies_under_one_hand() {
        // act
        let e5_then_g5 =
            play(&[&[40, 47, 52], &[43, 50, 55]], Instrument::Guitar, Tuning::Standard);

        // assert
        assert_eq!(e5_then_g5, "0/0 1/2 2/2 0/3 1/5 2/5");
    }

    #[test]
    fn a_melody_stays_in_one_place_of_the_neck() {
        // act
        let places = tab(
            &notes(&[&[69], &[71], &[72], &[74], &[76]]),
            &Instrument::Guitar.strings(Tuning::Standard),
        );

        // assert
        let frets: Vec<u8> = places.iter().flatten().map(|p| p.fret).filter(|f| *f > 0).collect();
        let reach = frets.iter().max().unwrap() - frets.iter().min().unwrap();
        assert!(reach <= 4, "{places:?}");
    }

    #[test]
    fn a_lower_tuning_changes_the_frets() {
        // act
        let standard = play(&[&[40]], Instrument::Guitar, Tuning::Standard);
        let drop_d = play(&[&[38, 45, 50]], Instrument::Guitar, Tuning::DropD);

        // assert
        assert_eq!((standard.as_str(), drop_d.as_str()), ("0/0", "0/0 1/0 2/0"));
    }

    #[test]
    fn a_note_below_the_lowest_string_is_played_an_octave_higher() {
        // act
        let places = tab(&notes(&[&[24]]), &Instrument::Bass.strings(Tuning::Standard));

        // assert
        assert_eq!(places, [Some(Place { string: 1, fret: 3, octaves: 1 })]);
    }

    #[test]
    fn more_notes_than_strings_leave_some_out() {
        // act
        let places = play(&[&[55, 57, 59, 60, 62]], Instrument::Violin, Tuning::Standard);

        // assert
        assert!(places.contains('-'), "{places}");
    }

    #[test]
    fn a_voice_has_no_tab() {
        // act
        let places = play(&[&[60]], Instrument::Voice, Tuning::Standard);

        // assert
        assert_eq!(places, "-");
    }
}
