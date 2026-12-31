use bonebox_project::{Beats, Instrument, Note};
use serde::Serialize;

/// Everything is written in 16ths, like most music is.
const STEPS_PER_BEAT: f64 = 4.0;
const STEPS_PER_BAR: usize = 16;
/// Where the two staves of a piano meet.
const MIDDLE_C: u8 = 60;
/// A shorter pause than this is only the way someone plays, and not a rest.
const LONGEST_BREATH: usize = 1;

/// Music on staves, like on paper.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sheet {
    /// How many sharps the key has. Negative for flats.
    pub sharps: i8,
    /// One, or two for a piano.
    pub staves: Vec<Staff>,
}

/// Five lines with notes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Staff {
    /// Says which note is on which line.
    pub clef: Clef,
    /// Notes and rests without gaps, up to the last note.
    pub symbols: Vec<Symbol>,
}

/// Says which note is on which line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Clef {
    /// For high voices and violins.
    Treble,
    /// The same, but it sounds an octave lower. For guitars and low voices.
    TrebleLow,
    /// For the left hand of a piano.
    Bass,
    /// The same, but it sounds an octave lower. For basses.
    BassLow,
}

/// A chord, a single note or a rest.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Symbol {
    /// Where it starts in the song.
    pub beat: f64,
    /// 1 is a whole note, 2 a half, 4 a quarter, and so on up to 16.
    pub value: u8,
    /// Whether it has a dot, which makes it half as long again.
    pub dotted: bool,
    /// Whether it's held into the next symbol.
    pub tied: bool,
    /// From low to high. Empty for a rest.
    pub heads: Vec<Head>,
}

/// The head of a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Head {
    /// Its name without a sign, from A to G.
    pub letter: char,
    /// 1 for a sharp and -1 for a flat, also if only the key says so.
    pub change: i8,
    /// Steps above the middle line. A line and the space next to it are one step.
    pub line: i8,
    /// The sign in front of it, if it needs one.
    pub sign: Option<Sign>,
}

/// Changes a note by a half step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Sign {
    /// Up.
    Sharp,
    /// Down.
    Flat,
    /// Neither, although the key or an earlier sign says so.
    Natural,
}

/// Finds the key that fits most notes. Returns its sharps, or its flats as a negative
/// number. Give it the notes of all instruments, because they share one key.
pub fn key<'a>(notes: impl Iterator<Item = &'a Note>) -> i8 {
    let mut time = [0.0; 12];
    for note in notes {
        time[usize::from(note.pitch % 12)] += note.length.0;
    }
    let fits = |sharps: i8| -> f64 {
        // The seven notes of a key lie next to each other in the circle of fifths.
        (-1..=5).map(|fifth| time[pitch_class(sharps + fifth)]).sum()
    };
    let mut best = 0;
    // From simple keys to hard ones, so that the simplest of equal ones wins.
    for sharps in [1, -1, 2, -2, 3, -3, 4, -4, 5, -5, 6] {
        if fits(sharps) > fits(best) + 0.001 {
            best = sharps;
        }
    }
    best
}

/// Writes notes down. They have to be sorted by time.
#[must_use]
pub fn sheet(notes: &[Note], instrument: Instrument, sharps: i8) -> Sheet {
    let staff = |clef: Clef, notes: &[Note]| Staff { clef, symbols: symbols(notes, clef, sharps) };
    let is_high = |note: &Note| note.pitch >= MIDDLE_C;
    let needs_two =
        instrument == Instrument::Keys && notes.iter().any(is_high) && !notes.iter().all(is_high);
    let staves = if needs_two {
        let (high, low): (Vec<Note>, Vec<Note>) = notes.iter().partition(|note| is_high(note));
        vec![staff(Clef::Treble, &high), staff(Clef::Bass, &low)]
    } else {
        vec![staff(clef(notes, instrument), notes)]
    };
    Sheet { sharps, staves }
}

fn clef(notes: &[Note], instrument: Instrument) -> Clef {
    let mut pitches: Vec<u8> = notes.iter().map(|note| note.pitch).collect();
    pitches.sort_unstable();
    let middle = pitches.get(pitches.len() / 2).copied().unwrap_or(MIDDLE_C);
    match instrument {
        Instrument::Guitar => Clef::TrebleLow,
        Instrument::Bass => Clef::BassLow,
        Instrument::Voice if (50..MIDDLE_C).contains(&middle) => Clef::TrebleLow,
        _ if middle < MIDDLE_C => Clef::Bass,
        _ => Clef::Treble,
    }
}

/// A chord on the grid of 16ths.
struct Chord {
    start: usize,
    end: usize,
    pitches: Vec<u8>,
}

fn symbols(notes: &[Note], clef: Clef, sharps: i8) -> Vec<Symbol> {
    let chords = on_grid(notes);
    let mut signs = Signs::new(sharps);
    let mut symbols = Vec::new();
    let mut now = 0;
    for chord in &chords {
        write(&mut symbols, now, chord.start, &[], clef, &mut signs);
        write(&mut symbols, chord.start, chord.end, &chord.pitches, clef, &mut signs);
        now = chord.end;
    }
    symbols
}

fn on_grid(notes: &[Note]) -> Vec<Chord> {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "never negative")]
    let step = |beats: Beats| (beats.0 * STEPS_PER_BEAT).round().max(0.0) as usize;
    let mut chords: Vec<Chord> = Vec::new();
    for note in notes {
        let start = step(note.at);
        let end = step(note.at + note.length).max(start + 1);
        match chords.last_mut() {
            Some(chord) if chord.start == start => {
                chord.end = chord.end.max(end);
                if !chord.pitches.contains(&note.pitch) {
                    chord.pitches.push(note.pitch);
                }
            }
            _ => chords.push(Chord { start, end, pitches: vec![note.pitch] }),
        }
    }
    for index in 0..chords.len() {
        chords[index].pitches.sort_unstable();
        if let Some(next) = chords.get(index + 1).map(|next| next.start) {
            let chord = &mut chords[index];
            // One line can't show that a note rings into the next one.
            if chord.end + LONGEST_BREATH >= next {
                chord.end = next;
            }
        }
    }
    chords
}

/// Writes a chord or a rest from one step to another. It needs several symbols if it
/// goes over a bar line or if there is no single one of this length.
fn write(
    symbols: &mut Vec<Symbol>,
    start: usize,
    end: usize,
    pitches: &[u8],
    clef: Clef,
    signs: &mut Signs,
) {
    let mut now = start;
    while now < end {
        let in_bar = now % STEPS_PER_BAR;
        let left = (end - now).min(STEPS_PER_BAR - in_bar);
        let (steps, value, dotted) = longest_value(in_bar, left);
        let is_held = now > start;
        signs.go_to_bar(now / STEPS_PER_BAR);
        let heads = pitches.iter().map(|pitch| signs.head(*pitch, clef, is_held)).collect();
        #[expect(clippy::cast_precision_loss, reason = "a song has few steps")]
        let beat = now as f64 / STEPS_PER_BEAT;
        now += steps;
        symbols.push(Symbol { beat, value, dotted, tied: !pitches.is_empty() && now < end, heads });
    }
}

/// The longest symbol that may stand at a place in the bar. It must not hide where
/// the beats are, except for the few off-beat rhythms that everybody knows.
fn longest_value(place: usize, left: usize) -> (usize, u8, bool) {
    let on_beat = place.is_multiple_of(4);
    let on_eighth = place.is_multiple_of(2);
    let after_16th = place % 4 == 1;
    let choices = [
        (16, 1, false, place == 0),
        (12, 2, true, place == 0 || place == 4),
        (8, 2, false, place == 0 || place == 4 || place == 8),
        (6, 4, true, on_beat || place % 8 == 2),
        (4, 4, false, on_eighth),
        (3, 8, true, on_beat || after_16th),
        (2, 8, false, on_eighth || after_16th),
    ];
    let fits = choices.iter().find(|(steps, .., may)| *steps <= left && *may);
    fits.map_or((1, 16, false), |(steps, value, dotted, _)| (*steps, *value, *dotted))
}

/// Remembers which signs count in the current bar.
struct Signs {
    sharps: i8,
    bar: usize,
    /// The line, counted from the C in octave 0, and by how much it's changed.
    changed: Vec<(i16, i8)>,
}

impl Signs {
    fn new(sharps: i8) -> Self {
        Self { sharps, bar: 0, changed: Vec::new() }
    }

    fn go_to_bar(&mut self, bar: usize) {
        if bar != self.bar {
            self.bar = bar;
            self.changed.clear();
        }
    }

    fn head(&mut self, pitch: u8, clef: Clef, is_held: bool) -> Head {
        let fifth = spell(pitch, self.sharps);
        let change = fifth_change(fifth);
        let letter = letter(fifth);
        let natural = i16::from(pitch) - i16::from(change);
        // MIDI counts octaves from C, and 60 is the C in octave 4.
        let step = (natural.div_euclid(12) - 1) * 7 + letter;
        let middle = match clef {
            Clef::Treble => 34,
            Clef::TrebleLow => 27,
            Clef::Bass => 22,
            Clef::BassLow => 15,
        };
        let line = i8::try_from(step - middle).unwrap_or(0);

        let now = self.changed.iter().find(|(other, _)| *other == step).map(|(_, now)| *now);
        let now = now.unwrap_or_else(|| self.change_in_key(letter));
        let mut sign = None;
        if now != change && !is_held {
            sign = Some(match change {
                1.. => Sign::Sharp,
                0 => Sign::Natural,
                ..0 => Sign::Flat,
            });
            self.changed.retain(|(other, _)| *other != step);
            self.changed.push((step, change));
        }
        let letter = ['C', 'D', 'E', 'F', 'G', 'A', 'B'][usize::try_from(letter).unwrap_or(0)];
        Head { letter, change, line, sign }
    }

    /// How much the key changes a letter.
    fn change_in_key(&self, wanted: i16) -> i8 {
        let in_key = (self.sharps - 1..=self.sharps + 5).find(|fifth| letter(*fifth) == wanted);
        in_key.map_or(0, fifth_change)
    }
}

/// Every note has a place in the circle of fifths: F is -1, C is 0, G is 1. It says
/// if a black key is called F sharp or G flat, and this picks the closest to the key.
fn spell(pitch: u8, sharps: i8) -> i8 {
    let class = usize::from(pitch % 12);
    (sharps - 3..=sharps + 8).find(|fifth| pitch_class(*fifth) == class).unwrap_or(0)
}

fn pitch_class(fifth: i8) -> usize {
    usize::try_from((i16::from(fifth) * 7).rem_euclid(12)).unwrap_or(0)
}

fn fifth_change(fifth: i8) -> i8 {
    (fifth + 1).div_euclid(7)
}

/// C is 0, D is 1, and so on up to B.
fn letter(fifth: i8) -> i16 {
    [3, 0, 4, 1, 5, 2, 6][usize::try_from((fifth + 1).rem_euclid(7)).unwrap_or(0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Notes as pitch, start and length in beats.
    fn notes(notes: &[(u8, f64, f64)]) -> Vec<Note> {
        let note = |&(pitch, at, length): &(u8, f64, f64)| Note {
            pitch,
            at: Beats(at),
            length: Beats(length),
            strength: 1.0,
        };
        notes.iter().map(note).collect()
    }

    fn scale(pitches: &[u8]) -> Vec<Note> {
        pitches.iter().zip(0_u8..).map(|(p, i)| notes(&[(*p, f64::from(i), 1.0)])[0]).collect()
    }

    /// Writes values like "4", "8." and "r2", with "~" for a tie.
    fn rhythm(notes: &[Note]) -> String {
        let sheet = sheet(notes, Instrument::Violin, 0);
        let text = |symbol: &Symbol| {
            let rest = if symbol.heads.is_empty() { "r" } else { "" };
            let dot = if symbol.dotted { "." } else { "" };
            let tie = if symbol.tied { "~" } else { "" };
            format!("{rest}{}{dot}{tie}", symbol.value)
        };
        sheet.staves[0].symbols.iter().map(text).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn finds_the_key() {
        // arrange
        let e_minor = scale(&[64, 66, 67, 69, 71, 72, 74, 76]);
        let d_minor = scale(&[62, 64, 65, 67, 69, 70, 61, 62]);

        // act
        let keys = (key(e_minor.iter()), key(d_minor.iter()));

        // assert
        assert_eq!(keys, (1, -1));
    }

    #[test]
    fn writes_rhythms_like_a_musician_expects_them() {
        // act
        let quarters = rhythm(&notes(&[(69, 0.0, 1.0), (69, 1.0, 1.0), (69, 2.0, 2.0)]));
        let dotted = rhythm(&notes(&[(69, 0.0, 1.5), (69, 1.5, 0.5), (69, 3.0, 1.0)]));
        let off_beat = rhythm(&notes(&[(69, 0.0, 0.5), (69, 0.5, 1.0), (69, 1.5, 0.5)]));
        let over_the_bar = rhythm(&notes(&[(69, 3.0, 2.0)]));
        let sloppy = rhythm(&notes(&[(69, 0.02, 0.8), (69, 1.01, 0.9)]));

        // assert
        assert_eq!(quarters, "4 4 2");
        assert_eq!(dotted, "4. 8 r4 4");
        assert_eq!(off_beat, "8 4 8");
        assert_eq!(over_the_bar, "r2. 4~ 4");
        assert_eq!(sloppy, "4 4");
    }

    #[test]
    fn puts_notes_on_the_right_line() {
        // act
        let line = |pitch, instrument| {
            let sheet = sheet(&notes(&[(pitch, 0.0, 1.0)]), instrument, 0);
            (sheet.staves[0].clef, sheet.staves[0].symbols[0].heads[0].line)
        };

        // assert
        assert_eq!(line(71, Instrument::Violin), (Clef::Treble, 0), "B is on the middle line");
        assert_eq!(line(64, Instrument::Violin), (Clef::Treble, -4), "E is on the lowest line");
        assert_eq!(line(40, Instrument::Guitar), (Clef::TrebleLow, -11), "the lowest string");
        assert_eq!(line(28, Instrument::Bass), (Clef::BassLow, -6), "the lowest string");
    }

    #[test]
    fn a_sign_counts_until_the_end_of_the_bar() {
        // arrange
        // F sharp twice in a key without sharps, then F, and F sharp in the next bar.
        let line = notes(&[(66, 0.0, 1.0), (66, 1.0, 1.0), (65, 2.0, 2.0), (66, 4.0, 1.0)]);

        // act
        let without = sheet(&line, Instrument::Violin, 0);
        let in_g = sheet(&line, Instrument::Violin, 1);

        // assert
        let signs = |sheet: &Sheet| -> Vec<_> {
            sheet.staves[0].symbols.iter().map(|symbol| symbol.heads[0].sign).collect()
        };
        let (sharp, natural) = (Some(Sign::Sharp), Some(Sign::Natural));
        assert_eq!(signs(&without), [sharp, None, natural, sharp]);
        assert_eq!(signs(&in_g), [None, None, natural, None]);
    }

    #[test]
    fn names_black_keys_after_the_key() {
        // act
        let sign = |pitch, sharps| {
            sheet(&notes(&[(pitch, 0.0, 1.0)]), Instrument::Violin, sharps).staves[0].symbols[0]
                .heads[0]
        };

        // assert
        let (sharp, flat) = (Some(Sign::Sharp), Some(Sign::Flat));
        let head = |letter, change, line, sign| Head { letter, change, line, sign };
        assert_eq!(sign(68, 0), head('G', 1, -2, sharp), "G sharp in A minor");
        assert_eq!(sign(70, 0), head('B', -1, 0, flat), "B flat in C major");
        assert_eq!(sign(61, -1), head('C', 1, -6, sharp), "C sharp in D minor");
    }

    #[test]
    fn a_piano_gets_two_staves() {
        // act
        let sheet = sheet(&notes(&[(45, 0.0, 4.0), (64, 0.0, 1.0)]), Instrument::Keys, 0);

        // assert
        let clefs: Vec<_> = sheet.staves.iter().map(|staff| staff.clef).collect();
        assert_eq!(clefs, [Clef::Treble, Clef::Bass]);
    }
}
