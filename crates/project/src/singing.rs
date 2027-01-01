//! Finds out which notes each word of the lyrics is sung on.

use crate::{Beats, Note};

/// A word can go over this many notes.
const MOST_NOTES: usize = 16;
/// More than that takes too long to try out. Nobody sings that much in one section.
const MOST_WORK: usize = 2_000_000;
/// A shorter rest is only how somebody plays, in beats.
const SHORTEST_REST: f64 = 0.2;

/// How bad each thing is that can be wrong. They come from two songs where somebody compared
/// the result with the recording, once with clean notes and twice with a rough transcription.
mod badness {
    /// A syllable without a note of its own.
    pub(super) const MISSING: f64 = 1.3;
    /// A note more than there are syllables.
    pub(super) const EXTRA: f64 = 0.45;
    /// A word that is a whole line away from where it should come.
    pub(super) const AWAY: f64 = 0.8;
    /// A note between two lines that nobody sings.
    pub(super) const LEFT_OUT: f64 = 3.3;
    /// An answer in brackets without notes.
    pub(super) const NO_ANSWER: f64 = 0.25;
    /// Another word without notes, and more for each syllable.
    pub(super) const NO_WORD: f64 = 3.8;
    pub(super) const NO_SYLLABLE: f64 = 0.6;
    /// For each beat of a rest. A new line likes to start after one.
    pub(super) const BREATH_BEFORE_LINE: f64 = -1.4;
    pub(super) const BREATH_BEFORE_WORD: f64 = 1.3;
    pub(super) const BREATH_IN_WORD: f64 = 8.0;
}
/// A longer rest says no more than this one, in beats.
const LONGEST_REST: f64 = 2.5;
/// A shorter note is often only the way to the next one, so it counts less.
const SHORT_NOTE: f64 = 0.5;
const SHORT_NOTE_COUNTS: f64 = 0.8;

/// A word that has to find its notes.
#[derive(Clone, Debug)]
pub(crate) struct Word {
    pub(crate) syllables: usize,
    pub(crate) starts_line: bool,
    /// Somebody else may sing it, like an answer in brackets.
    pub(crate) is_optional: bool,
    /// Where somebody put it.
    pub(crate) at: Option<Beats>,
    /// About where it should come, in beats.
    pub(crate) expected: f64,
    /// About how long its line is, in beats.
    pub(crate) line_length: f64,
}

/// From where to where somebody sings. A chord counts once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sung {
    pub(crate) start: f64,
    pub(crate) end: f64,
    /// How long it's silent before it.
    rest: f64,
}

/// The notes of a melody in their order.
pub(crate) fn melody(notes: &[Note]) -> Vec<Sung> {
    let mut sorted: Vec<&Note> = notes.iter().collect();
    sorted.sort_by(|a, b| a.at.0.total_cmp(&b.at.0));
    let mut melody: Vec<Sung> = Vec::new();
    for note in sorted {
        let (start, end) = (note.at.0, note.at.0 + note.length.0);
        match melody.last_mut() {
            Some(last) if start - last.start < 0.05 => last.end = last.end.max(end),
            last => {
                let silent_since = last.map_or(f64::NEG_INFINITY, |last| last.end);
                melody.push(Sung {
                    start,
                    end,
                    rest: (start - silent_since).clamp(0.0, LONGEST_REST),
                });
            }
        }
    }
    melody
}

/// The notes of each word, as indexes of the melody. Some words can have none.
pub(crate) fn map(words: &[Word], melody: &[Sung]) -> Vec<Option<std::ops::Range<usize>>> {
    let nothing = vec![None; words.len()];
    if melody.is_empty() || words.len().saturating_mul(melody.len()) > MOST_WORK {
        return nothing;
    }
    let pins = pins(words, melody);
    // For a number of words that are done, and of notes that are used up: how bad that is at
    // least, and how many notes the last word took. Notes can also be left out.
    let width = melody.len() + 1;
    let mut best = vec![f64::INFINITY; (words.len() + 1) * width];
    let mut taken: Vec<Option<usize>> = vec![None; best.len()];
    best[0] = 0.0;
    for done in 0..=words.len() {
        for used in 0..width {
            let now = best[done * width + used];
            if now.is_infinite() {
                continue;
            }
            let word = words.get(done);
            if used < melody.len() && word.is_none_or(|word| word.starts_line) {
                improve(
                    &mut best,
                    &mut taken,
                    done * width + used + 1,
                    now + badness::LEFT_OUT,
                    None,
                );
            }
            let Some(word) = word else { continue };
            for count in 0..=MOST_NOTES.min(melody.len() - used) {
                if pins[done].is_some_and(|pin| pin != used || count == 0) {
                    continue;
                }
                let cost = now + cost_of(word, &melody[used..used + count]);
                let next = (done + 1) * width + used + count;
                improve(&mut best, &mut taken, next, cost, Some(count));
            }
        }
    }
    let (mut done, mut used, mut found) = (words.len(), melody.len(), nothing);
    while done > 0 || used > 0 {
        match taken[done * width + used] {
            Some(count) => {
                (done, used) = (done - 1, used - count);
                found[done] = (count > 0).then(|| used..used + count);
            }
            None => used -= 1,
        }
    }
    found
}

/// The note of each word that somebody put somewhere. If its note is gone, it takes the nearest
/// one, and if another word has that already, it's mapped like all others.
fn pins(words: &[Word], melody: &[Sung]) -> Vec<Option<usize>> {
    let mut free = 0;
    let pin = |word: &Word| {
        let pin = nearest(melody, word.at?.0).filter(|pin| *pin >= free)?;
        free = pin + 1;
        Some(pin)
    };
    words.iter().map(pin).collect()
}

fn improve(
    best: &mut [f64],
    taken: &mut [Option<usize>],
    place: usize,
    cost: f64,
    count: Option<usize>,
) {
    if cost < best[place] {
        (best[place], taken[place]) = (cost, count);
    }
}

/// How unlikely it is that a word is sung on these notes.
fn cost_of(word: &Word, notes: &[Sung]) -> f64 {
    use badness::{
        AWAY, BREATH_BEFORE_LINE, BREATH_BEFORE_WORD, BREATH_IN_WORD, EXTRA, MISSING, NO_ANSWER,
        NO_SYLLABLE, NO_WORD,
    };
    #[expect(clippy::cast_precision_loss, reason = "small numbers")]
    let syllables = word.syllables as f64;
    let Some((first, others)) = notes.split_first() else {
        return if word.is_optional { NO_ANSWER } else { NO_WORD + NO_SYLLABLE * syllables };
    };
    let weight = |note: &Sung| {
        if note.end - note.start < SHORT_NOTE { SHORT_NOTE_COUNTS } else { 1.0 }
    };
    let count = 1.0 + others.iter().map(weight).sum::<f64>();
    let fit =
        if count < syllables { MISSING * (syllables - count) } else { EXTRA * (count - syllables) };
    let rest = |note: &Sung| if note.rest < SHORTEST_REST { 0.0 } else { note.rest };
    let before = if word.starts_line { BREATH_BEFORE_LINE } else { BREATH_BEFORE_WORD };
    let inside: f64 = others.iter().map(rest).sum();
    let away = (first.start - word.expected).abs() / word.line_length.max(1.0);
    fit + before * rest(first) + BREATH_IN_WORD * inside + AWAY * away
}

/// The first note that belongs to a section. Singers often start a bit before the bar, so it's
/// the one after the longest breath around the start.
pub(crate) fn entry(melody: &[Sung], start: f64) -> usize {
    const UPBEAT: f64 = 3.0;
    let usual = melody.partition_point(|note| note.start < start - 0.1);
    let early = melody.partition_point(|note| note.start < start - UPBEAT);
    let rest = |index: usize| melody.get(index).map_or(0.0, |note| note.rest);
    let mut entry = usual;
    for index in (early..usual).rev() {
        if rest(index) >= SHORTEST_REST && rest(index) > rest(entry) {
            entry = index;
        }
    }
    entry
}

/// The first note from a beat on.
pub(crate) fn first_from(melody: &[Sung], beat: f64) -> usize {
    melody.partition_point(|note| note.start < beat - 0.1)
}

/// The note where a word starts that somebody put at `at`.
fn nearest(melody: &[Sung], at: f64) -> Option<usize> {
    let distance = |index: &usize| (melody[*index].start - at).abs();
    (0..melody.len()).min_by(|a, b| distance(a).total_cmp(&distance(b)))
}

/// About how many syllables a word has. That's good enough, because the rests in the melody say
/// more.
pub(crate) fn syllables(word: &str) -> usize {
    let word: Vec<char> = word.to_lowercase().chars().filter(|c| c.is_alphabetic()).collect();
    let is_vowel = |c: char| "aeiouyàáâãäåæèéêëìíîïòóôõöøùúûüœ".contains(c);
    let starts_group = |index: &usize| {
        is_vowel(word[*index]) && index.checked_sub(1).is_none_or(|before| !is_vowel(word[before]))
    };
    let groups = (0..word.len()).filter(starts_group).count();
    let is_silent = match word[..] {
        // "table", but not "smile"
        [.., before, 'l', 'e'] if !is_vowel(before) => false,
        [.., before, 'e'] => !is_vowel(before),
        // "wiped", but not "wanted"
        [.., before, 'e', 'd'] => !is_vowel(before) && !"td".contains(before),
        // "hooves", but not "roses"
        [.., before, 'e', 's'] => !is_vowel(before) && !"sxzhcg".contains(before),
        _ => false,
    };
    (groups - usize::from(is_silent && groups > 1)).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes(starts: &[(f64, f64)]) -> Vec<Sung> {
        let note = |&(at, length): &(f64, f64)| Note {
            pitch: 60,
            at: Beats(at),
            length: Beats(length),
            strength: 0.7,
        };
        melody(&starts.iter().map(note).collect::<Vec<_>>())
    }

    /// One line for each text, with the first beat of each word, or -1.
    #[expect(clippy::cast_precision_loss, reason = "small numbers")]
    fn mapped(lines: &[&str], pins: &[(usize, f64)], melody: &[Sung]) -> Vec<f64> {
        let mut words: Vec<Word> = Vec::new();
        let line_length = melody[melody.len() - 1].end / lines.len() as f64;
        for (number, line) in lines.iter().enumerate() {
            let count = line.split_whitespace().count() as f64;
            for (index, text) in line.split_whitespace().enumerate() {
                words.push(Word {
                    syllables: syllables(text),
                    starts_line: index == 0,
                    is_optional: text.starts_with('('),
                    at: None,
                    expected: (number as f64 + index as f64 / count) * line_length,
                    line_length,
                });
            }
        }
        for (word, at) in pins {
            words[*word].at = Some(Beats(*at));
        }
        let found = map(&words, melody);
        found
            .into_iter()
            .map(|notes| notes.map_or(-1.0, |notes| melody[notes.start].start))
            .collect()
    }

    #[test]
    fn syllables_are_counted_about_right() {
        // act
        let counts = ["lucifer", "heaven", "wiped", "hooves", "roses", "wanted", "three", "i've"]
            .map(syllables);

        // assert
        assert_eq!(counts, [3, 2, 1, 1, 2, 2, 1, 1]);
    }

    #[test]
    fn a_word_takes_as_many_notes_as_it_has_syllables() {
        // arrange
        let melody = notes(&[(0.0, 1.0), (1.0, 1.0), (2.0, 1.0), (3.0, 1.0)]);

        // act
        let starts = mapped(&["lucifer stay"], &[], &melody);

        // assert
        assert_eq!(starts, [0.0, 3.0]);
    }

    #[test]
    fn a_line_starts_after_a_breath_also_if_a_word_was_held_longer() {
        // arrange
        let melody =
            notes(&[(0.0, 1.0), (1.0, 1.0), (2.0, 0.5), (2.5, 0.5), (5.0, 1.0), (6.0, 1.0)]);

        // act
        let starts = mapped(&["light on", "stay here"], &[], &melody);

        // assert
        assert_eq!(starts[0], 0.0);
        assert_eq!(starts[2..], [5.0, 6.0]);
    }

    #[test]
    fn a_word_that_somebody_moved_stays_and_the_others_make_room() {
        // arrange
        let melody = notes(&[(0.0, 1.0), (1.0, 1.0), (2.0, 1.0), (3.0, 1.0), (4.0, 1.0)]);

        // act
        let starts = mapped(&["leave a light on"], &[(2, 3.0)], &melody);

        // assert
        assert_eq!(starts[2..], [3.0, 4.0]);
        assert!(starts[0] < starts[1] && starts[1] < 3.0, "{starts:?}");
    }

    #[test]
    fn an_answer_that_nobody_plays_gets_no_notes() {
        // arrange
        let melody = notes(&[(0.0, 1.0), (1.0, 1.0), (2.0, 1.0), (6.0, 1.0), (7.0, 1.0)]);

        // act
        let starts = mapped(&["lucifer (lucifer, (lucifer)", "stay here"], &[], &melody);

        // assert
        assert_eq!(starts, [0.0, -1.0, -1.0, 6.0, 7.0]);
    }

    #[test]
    fn if_two_words_are_on_one_note_the_first_one_stays() {
        // arrange
        let melody = notes(&[(0.0, 1.0), (1.0, 1.0), (2.0, 1.0)]);

        // act
        let starts = mapped(&["one two"], &[(0, 1.0), (1, 1.0)], &melody);

        // assert
        assert_eq!(starts, [1.0, 2.0]);
    }

    #[test]
    fn a_chord_is_one_note() {
        // act
        let melody = notes(&[(0.0, 1.0), (0.0, 2.0), (4.0, 1.0)]);

        // assert
        let places: Vec<_> = melody.iter().map(|note| (note.start, note.end)).collect();
        assert_eq!(places, [(0.0, 2.0), (4.0, 5.0)]);
    }

    #[test]
    fn a_line_without_notes_does_not_push_the_others_away() {
        // arrange
        // The second of three lines is missing in the notes.
        let melody = notes(&[
            (0.0, 1.0),
            (1.0, 1.0),
            (2.0, 1.0),
            (3.0, 1.0),
            (16.0, 1.0),
            (17.0, 1.0),
            (18.0, 1.0),
            (19.0, 1.0),
        ]);

        // act
        let lines = ["leave the light on", "(nobody wrote this)", "we left it on"];
        let starts = mapped(&lines, &[], &melody);

        // assert
        assert_eq!(starts[..4], [0.0, 1.0, 2.0, 3.0]);
        assert_eq!(starts[7..], [16.0, 17.0, 18.0, 19.0]);
    }
}
