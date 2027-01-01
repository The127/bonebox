use std::collections::HashMap;
use std::sync::Arc;

use bonebox_project::{Beats, Instrument, Note, Tempo, Tuning};

/// Notes that start this close together are one chord.
const SAME_TIME: f64 = 0.03;
const HIGHEST_FRET: u8 = 22;
/// How many ways to play a chord are compared with the next one.
const WAYS: usize = 64;
/// A rest this long starts a new phrase.
const PHRASE_REST: f64 = 1.5;

// All lengths are parts of a guitar string. Its frets get closer together towards
// the body, so a hand covers more of them there.
/// What the first and the last finger cover without a stretch: the frets 1 to 4.
const EASY_REACH: f64 = 0.155;
/// What most hands can't reach any more.
const FULL_REACH: f64 = 0.21;

// How hard things are, compared to moving the hand by one fret with time enough.
const STRETCH: f64 = 100.0;
const OUT_OF_REACH: f64 = 25.0;
const FIFTH_FINGER: f64 = 25.0;
const LEFT_OUT: f64 = 60.0;
/// Playing something in another way than the other times. Nobody learns a riff twice.
const NEW_HABIT: f64 = 4.0;
/// A note that is this much longer than the time to the next one should ring, in beats.
const RINGS: f64 = 0.2;
/// How many chords before and after a note say whether it's part of a line.
const AROUND: usize = 4;

/// How hard everything is that depends on the instrument and on taste.
#[derive(Clone, Copy, Debug)]
struct Taste {
    /// A string in the middle of a chord that must not sound.
    muted_string: f64,
    /// Moving the hand at all, because you have to look and aim.
    shift: f64,
    shift_by_a_fret: f64,
    /// Each fret away from the nut in a chord, because the strings feel and sound duller there.
    up_the_neck: f64,
    /// Where the hand likes to be in a line, and how hard each fret away from it is.
    line_hand: f64,
    away_from_line_hand: f64,
    /// An open string in a line rings on and can't be bent. The two lowest strings may. They
    /// are what a riff keeps coming back to.
    open_in_line: f64,
    /// The same, if the hand is high up the neck.
    open_up_the_neck: f64,
    /// Playing the next note on a string that should still ring.
    cut_off: f64,
    other_string: f64,
    skipped_string: f64,
    /// Each fret in a line that is further away than one for each finger.
    spread_in_line: f64,
}

/// Nobody measured how people play these, so it's what sounds right.
const BASS_AND_VIOLIN: Taste = Taste {
    muted_string: 1.5,
    shift: 1.0,
    shift_by_a_fret: 0.5,
    up_the_neck: 0.12,
    line_hand: 0.0,
    away_from_line_hand: 0.12,
    open_in_line: 0.0,
    open_up_the_neck: 2.5,
    cut_off: 5.0,
    other_string: 0.0,
    skipped_string: 0.4,
    spread_in_line: 0.0,
};
/// Learned from the recordings of six guitarists in
/// [GuitarSet](https://doi.org/10.5281/zenodo.3371780), so that it picks the same strings as
/// they do as often as possible. They play melodies in the middle of the neck, where a hand
/// reaches the most notes, and hardly ever on open strings.
const GUITAR: Taste = Taste {
    muted_string: 1.9,
    shift: 2.1,
    shift_by_a_fret: 1.8,
    up_the_neck: 0.12,
    line_hand: 4.0,
    away_from_line_hand: 0.075,
    open_in_line: 6.3,
    open_up_the_neck: 1.25,
    cut_off: 10.0,
    other_string: 0.4,
    skipped_string: 0.7,
    spread_in_line: 0.5,
};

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
    /// The fret where the first finger is.
    pub hand: u8,
}

/// The instrument in the hands of the player.
struct Neck {
    strings: Vec<u8>,
    /// How long the strings are, compared to a guitar.
    length: f64,
    taste: Taste,
}

/// A note with the pitch that is played, which can be in another octave.
#[derive(Clone, Copy)]
struct Played {
    pitch: u8,
    octaves: i8,
}

#[derive(Clone, Copy, PartialEq)]
struct Finger {
    string: usize,
    fret: u8,
}

/// One for each note of a chord.
type Grip = Arc<[Option<Finger>]>;

/// One way to play a chord.
struct Way {
    fingers: Grip,
    effort: f64,
    /// Missing if there are only open strings. Then the hand can be anywhere.
    hand: Option<u8>,
}

/// The easiest way through the song that ends with a way to play a chord.
struct Step {
    way: Way,
    total: f64,
    /// Missing until the first finger is down. Until then the hand can wait anywhere.
    hand: Option<u8>,
    from: usize,
}

/// Finds out how a good player would play the notes on strings. The notes have to
/// be sorted by time. A note gets `None` if the instrument has no strings, or if a
/// chord has more notes than strings.
#[must_use]
pub fn tab(
    notes: &[Note],
    instrument: Instrument,
    tuning: Tuning,
    tempo: Tempo,
) -> Vec<Option<Place>> {
    let taste = if instrument == Instrument::Guitar { GUITAR } else { BASS_AND_VIOLIN };
    with_taste(notes, instrument, tuning, tempo, taste)
}

fn with_taste(
    notes: &[Note],
    instrument: Instrument,
    tuning: Tuning,
    tempo: Tempo,
    taste: Taste,
) -> Vec<Option<Place>> {
    let strings = instrument.strings(tuning);
    if strings.is_empty() || notes.is_empty() {
        return vec![None; notes.len()];
    }
    let length = match instrument {
        Instrument::Bass => 1.33,
        Instrument::Violin => 0.5,
        _ => 1.0,
    };
    let neck = Neck { strings, length, taste };
    let played = into_range(notes, &neck);

    let chords: Vec<&[Note]> = notes.chunk_by(|a, b| (b.at.0 - a.at.0).abs() < SAME_TIME).collect();

    // First every bar for itself, and then again with what turned out most often.
    let first_try = search(&chords, &played, &neck, tempo, &[]);
    let habits = habits(&chords, &first_try);
    let chosen = search(&chords, &played, &neck, tempo, &habits);

    let fingers = chosen
        .iter()
        .flat_map(|(grip, hand)| grip.iter().map(|finger| finger.map(|finger| (finger, *hand))));
    let place = |(finger, played): (Option<(Finger, u8)>, &Played)| {
        let (Finger { string, fret }, hand) = finger?;
        Some(Place { string, fret, octaves: played.octaves, hand })
    };
    fingers.zip(&played).map(place).collect()
}

/// Finds the easiest path through all ways to play all chords, like Sayegh did it
/// first. Returns the grip and the place of the hand for each chord.
fn search(
    chords: &[&[Note]],
    played: &[Played],
    neck: &Neck,
    tempo: Tempo,
    habits: &[Grip],
) -> Vec<(Grip, u8)> {
    let mut steps: Vec<Vec<Step>> = Vec::new();
    let mut first = 0;
    let lines = lines(chords);
    for (index, chord) in chords.iter().enumerate() {
        let mut ways = neck.ways(&played[first..first + chord.len()], lines[index]);
        first += chord.len();
        if let Some(habit) = habits.get(index) {
            for way in ways.iter_mut().filter(|way| way.fingers != *habit) {
                way.effort += NEW_HABIT;
            }
        }
        let next = match steps.last() {
            Some(before) => {
                let mut link = Link::new(chords[index - 1], chord, tempo, neck.taste);
                link.is_line = lines[index];
                ways.into_iter().map(|way| link.best_step(before, way)).collect()
            }
            None => ways
                .into_iter()
                .map(|way| Step { total: way.effort, hand: way.hand, from: 0, way })
                .collect(),
        };
        steps.push(next);
    }

    let mut index = easiest(steps.last().map_or(&[], Vec::as_slice), |step| step.total);
    let mut chosen = Vec::with_capacity(steps.len());
    for step in steps.iter().rev() {
        // Before the first finger, the hand waits where it's needed next.
        let next = chosen.last().map_or(1, |(_, hand)| *hand);
        chosen.push((Arc::clone(&step[index].way.fingers), step[index].hand.unwrap_or(next)));
        index = step[index].from;
    }
    chosen.reverse();
    chosen
}

/// For each chord, whether it's a note of a melody or a riff. A single note between chords
/// belongs to them, and notes that ring into each other are a chord too.
fn lines(chords: &[&[Note]]) -> Vec<bool> {
    let rings = |index: usize| {
        let next = chords.get(index + 1).map_or(f64::INFINITY, |next| next[0].at.0);
        chords[index].iter().any(|note| note.at.0 + note.length.0 > next + RINGS)
    };
    let is_single: Vec<bool> =
        (0..chords.len()).map(|index| chords[index].len() == 1 && !rings(index)).collect();
    let is_line = |index: usize| {
        let around = &is_single[index.saturating_sub(AROUND)..chords.len().min(index + AROUND + 1)];
        let single = around.iter().filter(|is_single| **is_single).count();
        chords[index].len() == 1 && single * 4 >= around.len() * 3
    };
    (0..chords.len()).map(is_line).collect()
}

/// For each chord, the grip that its bar has most often when it comes again.
fn habits(chords: &[&[Note]], tries: &[(Grip, u8)]) -> Vec<Grip> {
    let bar_of = |chord: &[Note]| (chord[0].at.0 / Beats::PER_BAR.0).floor();
    let mut bars = Vec::new();
    let mut first = 0;
    for bar in chords.chunk_by(|a, b| bar_of(a).total_cmp(&bar_of(b)).is_eq()) {
        let range = first..first + bar.len();
        first = range.end;
        let start = bar_of(bar[0]) * Beats::PER_BAR.0;
        #[expect(clippy::cast_possible_truncation, reason = "a bar is short")]
        let place = |note: &Note| (((note.at.0 - start) * 24.0).round() as i64, note.pitch);
        let content: Vec<_> = bar.iter().flat_map(|chord| chord.iter().map(place)).collect();
        bars.push((content, range));
    }

    let grips = |range: &std::ops::Range<usize>| -> Vec<&Grip> {
        tries[range.clone()].iter().map(|(grip, _)| grip).collect()
    };
    let mut counts: HashMap<_, Vec<(Vec<&Grip>, usize)>> = HashMap::new();
    for (content, range) in &bars {
        let known = counts.entry(content).or_default();
        let grips = grips(range);
        match known.iter_mut().find(|(other, _)| *other == grips) {
            Some((_, count)) => *count += 1,
            None => known.push((grips, 1)),
        }
    }
    let usual = |content| {
        // The first of equally common ones, so that it's always the same.
        let known = counts[content].iter();
        let most = known.reduce(|best, next| if next.1 > best.1 { next } else { best });
        most.map_or(&[][..], |(grips, _)| grips)
    };
    bars.iter().flat_map(|(content, _)| usual(content)).map(|grip| Arc::clone(grip)).collect()
}

/// The tuning in which the fewest notes are too low, if that isn't the current one.
#[must_use]
pub fn better_tuning(notes: &[Note], instrument: Instrument, current: Tuning) -> Option<Tuning> {
    let too_low = |tuning: Tuning| {
        let lowest = instrument.strings(tuning).into_iter().min().unwrap_or(0);
        notes.iter().filter(|note| note.pitch < lowest).count()
    };
    let now = too_low(current);
    // The first of equally good ones, because it's closer to the standard tuning.
    let best = instrument.tunings().iter().copied().min_by_key(|tuning| too_low(*tuning))?;
    (too_low(best) < now).then_some(best)
}

/// Moves phrases that are too low or too high by octaves. A phrase always moves as a
/// whole, so that a riff keeps its shape.
fn into_range(notes: &[Note], neck: &Neck) -> Vec<Played> {
    let lowest = neck.strings.iter().copied().min().unwrap_or(0);
    let highest = neck.strings.iter().copied().max().unwrap_or(0) + HIGHEST_FRET;
    let mut played = Vec::with_capacity(notes.len());
    let mut end = f64::NEG_INFINITY;
    let goes_on = |note: &Note, next: &Note| {
        end = end.max(note.at.0 + note.length.0);
        next.at.0 - end < PHRASE_REST
    };
    for phrase in notes.chunk_by(goes_on) {
        let low = phrase.iter().map(|note| note.pitch).min().unwrap_or(lowest);
        let high = phrase.iter().map(|note| note.pitch).max().unwrap_or(highest);
        let mut octaves = 0;
        while i16::from(low) + octaves * 12 < i16::from(lowest) {
            octaves += 1;
        }
        while octaves <= 0 && i16::from(high) + octaves * 12 > i16::from(highest) {
            octaves -= 1;
        }
        for note in phrase {
            // A phrase can have more range than the neck. Then single notes move back.
            let mut own = octaves;
            while i16::from(note.pitch) + own * 12 > i16::from(highest) {
                own -= 1;
            }
            while i16::from(note.pitch) + own * 12 < i16::from(lowest) {
                own += 1;
            }
            let pitch = u8::try_from(i16::from(note.pitch) + own * 12).unwrap_or(note.pitch);
            played.push(Played { pitch, octaves: i8::try_from(own).unwrap_or(0) });
        }
    }
    played
}

impl Neck {
    /// How far apart two frets are.
    fn distance(&self, low: u8, high: u8) -> f64 {
        let place = |fret: u8| 1.0 - (-f64::from(fret) / 12.0).exp2();
        (place(high) - place(low)) * self.length
    }

    /// The easiest ways to play one chord.
    fn ways(&self, chord: &[Played], is_line: bool) -> Vec<Way> {
        let mut grips: Vec<Vec<Option<Finger>>> = vec![Vec::new()];
        for note in chord {
            let mut longer = Vec::new();
            for grip in &grips {
                let is_free =
                    |string: usize| grip.iter().flatten().all(|other| other.string != string);
                let strings = self.strings.iter().enumerate();
                let places =
                    strings.filter(|(string, _)| is_free(*string)).filter_map(|(string, open)| {
                        let fret = note.pitch.checked_sub(*open)?;
                        (fret <= HIGHEST_FRET).then_some(Finger { string, fret })
                    });
                let before = longer.len();
                longer.extend(places.map(|finger| with(grip, Some(finger))));
                if longer.len() == before {
                    longer.push(with(grip, None));
                }
            }
            grips = longer;
        }
        let mut ways: Vec<Way> =
            grips.into_iter().flat_map(|grip| self.rate(grip.into(), is_line)).collect();
        ways.sort_by(|a, b| a.effort.total_cmp(&b.effort));
        ways.truncate(WAYS);
        ways
    }

    /// Says how hard a grip is, for every place where the hand can be.
    fn rate(&self, fingers: Grip, is_line: bool) -> Vec<Way> {
        let used: Vec<Finger> = fingers.iter().flatten().copied().collect();
        let fretted = || used.iter().filter(|finger| finger.fret > 0);
        let mut effort = as_effort(fingers.len() - used.len()) * LEFT_OUT;
        effort += muted_strings(&used) * self.taste.muted_string;
        if is_line && used.iter().any(|finger| finger.fret == 0 && finger.string > 1) {
            effort += self.taste.open_in_line;
        }
        let low = fretted().map(|finger| finger.fret).min();
        let high = fretted().map(|finger| finger.fret).max();
        let (Some(low), Some(high)) = (low, high) else {
            return vec![Way { fingers, effort, hand: None }];
        };

        let reach = self.distance(low, high);
        effort += (reach - EASY_REACH).max(0.0) * STRETCH;
        if reach > FULL_REACH {
            effort += OUT_OF_REACH;
        }
        // The first finger can lie flat across several strings.
        let at_low = fretted().filter(|finger| finger.fret == low).count();
        if fretted().count() - at_low + 1 > 4 {
            effort += FIFTH_FINGER;
        }
        let hands =
            (1..=low).filter(|hand| *hand == low || self.distance(*hand, high) <= EASY_REACH);
        let place = |hand: u8| {
            let fret = f64::from(hand);
            if is_line {
                (fret - self.taste.line_hand).abs() * self.taste.away_from_line_hand
                    + f64::from(high.saturating_sub(hand + 3)) * self.taste.spread_in_line
            } else {
                fret * self.taste.up_the_neck
            }
        };
        let way = |hand: u8| Way {
            fingers: Arc::clone(&fingers),
            effort: effort + place(hand),
            hand: Some(hand),
        };
        hands.map(way).collect()
    }
}

/// What happens between two chords.
struct Link {
    /// Above 1 if there is little time, and below 1 if there is plenty.
    hurry: f64,
    /// For each note of the first chord, whether it should ring into the second.
    rings: Vec<bool>,
    is_melody: bool,
    is_line: bool,
    taste: Taste,
}

impl Link {
    fn new(before: &[Note], after: &[Note], tempo: Tempo, taste: Taste) -> Self {
        let at = after[0].at.0;
        let seconds = (at - before[0].at.0) * 60.0 / tempo.0;
        Self {
            hurry: (0.4 / seconds.max(0.01)).clamp(0.4, 4.0),
            rings: before.iter().map(|note| note.at.0 + note.length.0 > at + RINGS).collect(),
            is_melody: before.len() == 1 && after.len() == 1,
            is_line: false,
            taste,
        }
    }

    /// Finds the easiest way to get to a grip.
    fn best_step(&self, before: &[Step], way: Way) -> Step {
        let total = |step: &Step| step.total + way.effort + self.effort(step, &way);
        let from = easiest(before, total);
        let hand = way.hand.or(before[from].hand);
        Step { total: total(&before[from]), hand, from, way }
    }

    fn effort(&self, before: &Step, way: &Way) -> f64 {
        let mut effort = 0.0;
        if let (Some(hand), Some(last)) = (way.hand, before.hand)
            && hand != last
        {
            // Open strings give the hand time to move.
            let hurry = if before.way.hand.is_none() { self.hurry / 2.0 } else { self.hurry };
            effort += (self.taste.shift
                + f64::from(hand.abs_diff(last)) * self.taste.shift_by_a_fret)
                * hurry;
        }
        let used = || way.fingers.iter().flatten();
        for (finger, rings) in before.way.fingers.iter().zip(&self.rings) {
            let Some(finger) = finger.filter(|_| *rings) else { continue };
            if used().any(|next| next.string == finger.string) {
                effort += self.taste.cut_off;
            }
        }
        if self.is_melody
            && let (Some(Some(last)), Some(next)) = (before.way.fingers.first(), used().next())
        {
            let strings = last.string.abs_diff(next.string).saturating_sub(1);
            effort += as_effort(strings) * self.taste.skipped_string * self.hurry;
            if self.is_line && last.string != next.string {
                effort += self.taste.other_string;
            }
            if next.fret == 0 && next.string > 1 && before.hand > Some(4) {
                effort += self.taste.open_up_the_neck;
            }
        }
        effort
    }
}

fn with(grip: &[Option<Finger>], finger: Option<Finger>) -> Vec<Option<Finger>> {
    let mut grip = grip.to_vec();
    grip.push(finger);
    grip
}

/// Strings in the middle of a chord that must not sound.
fn muted_strings(used: &[Finger]) -> f64 {
    let lowest = used.iter().map(|finger| finger.string).min().unwrap_or(0);
    let highest = used.iter().map(|finger| finger.string).max().unwrap_or(0);
    as_effort((highest - lowest + 1).saturating_sub(used.len()))
}

fn as_effort(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

fn easiest(steps: &[Step], effort: impl Fn(&Step) -> f64) -> usize {
    (0..steps.len()).min_by(|a, b| effort(&steps[*a]).total_cmp(&effort(&steps[*b]))).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use bonebox_project::Beats;

    use super::*;

    const TEMPO: Tempo = Tempo(120.0);

    /// Chords one after the other, each as long as `beats`.
    fn notes(chords: &[&[u8]], beats: f64) -> Vec<Note> {
        let mut at = -beats;
        let mut notes = Vec::new();
        for chord in chords {
            at += beats;
            notes.extend(chord.iter().map(|pitch| Note {
                pitch: *pitch,
                at: Beats(at),
                length: Beats(beats),
                strength: 1.0,
            }));
        }
        notes
    }

    /// Writes "string/fret", with the lowest string as 0.
    fn text(places: &[Option<Place>]) -> String {
        let text = |place: &Option<Place>| {
            place.map_or("-".to_owned(), |place| format!("{}/{}", place.string, place.fret))
        };
        places.iter().map(text).collect::<Vec<_>>().join(" ")
    }

    fn play(chords: &[&[u8]], instrument: Instrument, tuning: Tuning) -> String {
        text(&tab(&notes(chords, 1.0), instrument, tuning, TEMPO))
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
    fn a_full_barre_chord_needs_only_four_fingers() {
        // act
        let f_major = play(&[&[41, 48, 53, 57, 60, 65]], Instrument::Guitar, Tuning::Standard);

        // assert
        assert_eq!(f_major, "0/1 1/3 2/3 3/2 4/1 5/1");
    }

    #[test]
    fn a_fast_melody_stays_in_one_place_of_the_neck() {
        // act
        let line = notes(&[&[69], &[71], &[72], &[74], &[76], &[74], &[72]], 0.25);
        let places = tab(&line, Instrument::Guitar, Tuning::Standard, TEMPO);

        // assert
        let hands: Vec<u8> = places.iter().flatten().map(|place| place.hand).collect();
        assert!(hands.iter().all(|hand| *hand == hands[0]), "{places:?}");
    }

    #[test]
    fn a_repeated_riff_is_always_played_the_same_way() {
        // arrange
        let riff: [&[u8]; 8] = [&[45], &[57], &[60], &[57], &[64], &[60], &[57], &[45]];
        let high: [&[u8]; 8] = [&[76], &[79], &[81], &[79], &[76], &[79], &[81], &[83]];
        let line = notes(&[riff, high, riff, riff, high, riff].concat(), 0.5);

        // act
        let places = tab(&line, Instrument::Guitar, Tuning::Standard, TEMPO);

        // assert
        let bar = |index: usize| text(&places[index * 8..index * 8 + 8]);
        assert!([2, 3, 5].iter().all(|index| bar(*index) == bar(0)), "{}", text(&places));
        assert_eq!(bar(1), bar(4));
    }

    #[test]
    fn a_ringing_arpeggio_uses_a_string_for_each_note() {
        // arrange
        let mut arpeggio = notes(&[&[48], &[52], &[55], &[60]], 0.5);
        for note in &mut arpeggio {
            note.length = Beats(2.0);
        }

        // act
        let places = tab(&arpeggio, Instrument::Guitar, Tuning::Standard, TEMPO);

        // assert
        assert_eq!(text(&places), "1/3 2/2 3/0 4/1", "that's a C major chord");
    }

    fn play_line(pitches: &[u8], beats: f64) -> String {
        let line: Vec<&[u8]> = pitches.iter().map(std::slice::from_ref).collect();
        text(&tab(&notes(&line, beats), Instrument::Guitar, Tuning::Standard, TEMPO))
    }

    #[test]
    fn a_fast_riff_comes_back_to_the_open_string() {
        // act
        let gallop = play_line(&[45, 45, 45, 48, 45, 45, 50, 45, 45, 51, 50, 48], 0.25);

        // assert
        assert_eq!(gallop, "1/0 1/0 1/0 1/3 1/0 1/0 1/5 1/0 1/0 1/6 1/5 1/3");
    }

    #[test]
    fn a_pentatonic_scale_lies_in_the_box_that_everybody_learns() {
        // act
        let scale = play_line(&[45, 48, 50, 52, 55, 57, 60, 62, 64, 67, 69, 72], 0.5);

        // assert
        assert_eq!(scale, "0/5 0/8 1/5 1/7 2/5 2/7 3/5 3/7 4/5 4/8 5/5 5/8");
    }

    #[test]
    fn a_solo_stays_away_from_open_strings() {
        // act
        let solo = play_line(&[76, 79, 81, 79, 76, 74, 76, 71, 74, 76], 0.5);

        // assert
        assert!(!solo.contains("/0"), "{solo}");
    }

    #[test]
    fn a_riff_that_is_too_low_moves_as_a_whole() {
        // arrange
        let riff = notes(&[&[36], &[36], &[43], &[41]], 0.5);

        // act
        let places = tab(&riff, Instrument::Guitar, Tuning::Standard, TEMPO);

        // assert
        let octaves: Vec<i8> = places.iter().flatten().map(|place| place.octaves).collect();
        assert_eq!(octaves, [1, 1, 1, 1]);
    }

    #[test]
    fn suggests_the_tuning_that_a_riff_was_written_for() {
        // arrange
        let low = notes(&[&[36, 43, 48], &[39, 46, 51]], 1.0);
        let normal = notes(&[&[40, 47, 52]], 1.0);

        // act
        let for_low = better_tuning(&low, Instrument::Guitar, Tuning::Standard);
        let for_normal = better_tuning(&normal, Instrument::Guitar, Tuning::Standard);
        let one_finger = play(&[&[36, 43, 48], &[39, 46, 51]], Instrument::Guitar, Tuning::DropC);

        // assert
        assert_eq!((for_low, for_normal), (Some(Tuning::DropC), None));
        assert_eq!(one_finger, "0/0 1/0 2/0 0/3 1/3 2/3");
    }

    #[test]
    fn a_violin_reaches_a_fifth_without_moving() {
        // act
        let scale = notes(&[&[69], &[71], &[73], &[74], &[76]], 0.5);
        let places = tab(&scale, Instrument::Violin, Tuning::Standard, TEMPO);

        // assert
        assert!(places.iter().flatten().all(|place| place.hand <= 2), "{places:?}");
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
