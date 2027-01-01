use std::collections::BTreeMap;
use std::ops::Range;

use crate::singing::{self, Sung, Word, melody, syllables};
use crate::{Beats, Marker, Note};

/// The words of a song, line by line like they are on paper. Headings like "[Chorus]" and
/// empty lines are lines too, so that the text stays as somebody wrote it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lyrics {
    /// From top to bottom.
    pub lines: Vec<LyricLine>,
}

/// A line of the lyrics.
#[derive(Clone, Debug, PartialEq)]
pub struct LyricLine {
    /// What is in it.
    pub text: String,
    /// Where it starts, if somebody set that.
    pub at: Option<Beats>,
    /// Where somebody put other words of it than the first one, by the index of the word.
    pub words: BTreeMap<usize, Beats>,
}

/// Where the lyrics are in the song.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LinePlace {
    /// Where the line starts, if anybody can tell.
    pub start: Option<LineStart>,
    /// The words in their order. It's empty for a line that nobody sings.
    pub words: Vec<WordPlace>,
}

/// A word and the notes that it's sung on.
#[derive(Clone, Debug, PartialEq)]
pub struct WordPlace {
    /// The word with its comma and everything.
    pub text: String,
    /// From the start of its first note to the end of its last one. Missing if it has no notes.
    pub sung: Option<(Beats, Beats)>,
    /// Whether somebody put it there.
    pub is_set: bool,
}

/// The singer breathes at the end of a line, so the words take only this part of it.
const SUNG_PART: f64 = 0.45;

/// Lines that find their notes together.
struct Group<'a> {
    lines: Range<usize>,
    melody: &'a [Sung],
    section: Option<(Beats, Beats)>,
}

/// Some lines and the section that their heading names.
struct Part {
    lines: Range<usize>,
    section: Option<(Beats, Beats)>,
}

/// Where a line starts in the song.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineStart {
    /// Somebody set it.
    Set(Beats),
    /// A guess from the lines and the sections around it.
    Guess(Beats),
}

impl LineStart {
    /// The place, however good it is.
    #[must_use]
    pub fn beats(self) -> Beats {
        match self {
            Self::Set(at) | Self::Guess(at) => at,
        }
    }
}

impl LyricLine {
    /// The name of a part, like "Chorus" in "[Chorus]".
    #[must_use]
    pub fn heading(&self) -> Option<&str> {
        self.text.trim().strip_prefix('[')?.strip_suffix(']').map(str::trim)
    }

    /// A line that nobody has put anywhere yet.
    #[must_use]
    pub fn new(text: &str) -> Self {
        Self { text: text.to_owned(), at: None, words: BTreeMap::new() }
    }

    /// Where somebody put a word. The first one has the place of the line.
    fn place(&self, word: usize) -> Option<Beats> {
        if word == 0 { self.at } else { self.words.get(&word).copied() }
    }

    fn put(&mut self, word: usize, at: Option<Beats>) {
        match at {
            _ if word == 0 => self.at = at,
            Some(at) => _ = self.words.insert(word, at),
            None => _ = self.words.remove(&word),
        }
    }

    /// Takes over what somebody set for the words that are in both lines, counted from the
    /// start and from the end.
    fn take_places_of(&mut self, before: &Self) {
        if !self.is_sung() {
            return;
        }
        self.at = before.at;
        let (old, new): (Vec<&str>, Vec<&str>) =
            (before.text.split_whitespace().collect(), self.text.split_whitespace().collect());
        let same_start = old.iter().zip(&new).take_while(|(old, new)| old == new).count();
        let same_end =
            old.iter().rev().zip(new.iter().rev()).take_while(|(old, new)| old == new).count();
        for (&word, &at) in &before.words {
            if word < same_start || old.len() == new.len() {
                self.words.insert(word, at);
            } else if word + same_end >= old.len() {
                // The new line has at least the words of `same_end`, so this stays above 0.
                self.words.insert(word + new.len() - old.len(), at);
            }
        }
        self.words.retain(|word, _| (1..new.len()).contains(word));
    }

    /// Whether somebody sings it.
    #[must_use]
    pub fn is_sung(&self) -> bool {
        !self.text.trim().is_empty() && self.heading().is_none()
    }
}

impl Lyrics {
    /// The longest lyrics. Nobody sings that much.
    pub const MOST_LINES: usize = 1_000;

    /// The whole text.
    #[must_use]
    pub fn text(&self) -> String {
        let lines: Vec<&str> = self.lines.iter().map(|line| line.text.as_str()).collect();
        lines.join("\n")
    }

    /// Other words. Lines that are still there keep their place in the song, and so does a line
    /// that was only corrected.
    #[must_use]
    pub fn with_text(&self, text: &str) -> Self {
        let mut lines: Vec<LyricLine> = text.lines().map(LyricLine::new).collect();
        let (mut old, mut new) = (0, 0);
        let end = (self.lines.len(), lines.len());
        for (same_old, same_new) in self.same_lines(&lines).into_iter().chain([end]) {
            // As many lines as before between two that stayed means that they were corrected.
            if same_old - old == same_new - new {
                for (line, before) in lines[new..same_new].iter_mut().zip(&self.lines[old..]) {
                    line.take_places_of(before);
                }
            }
            if let (Some(line), Some(before)) = (lines.get_mut(same_new), self.lines.get(same_old))
            {
                line.take_places_of(before);
            }
            (old, new) = (same_old + 1, same_new + 1);
        }
        Self { lines }
    }

    /// The longest list of lines that are in both, in the same order, as pairs of indexes.
    fn same_lines(&self, other: &[LyricLine]) -> Vec<(usize, usize)> {
        let (olds, news) = (self.lines.len(), other.len());
        let is_same = |old: usize, new: usize| self.lines[old].text == other[new].text;
        // How many lines are the same from here to the end.
        let mut same = vec![vec![0_u32; news + 1]; olds + 1];
        for old in (0..olds).rev() {
            for new in (0..news).rev() {
                same[old][new] = if is_same(old, new) {
                    same[old + 1][new + 1] + 1
                } else {
                    same[old + 1][new].max(same[old][new + 1])
                };
            }
        }
        let (mut old, mut new, mut pairs) = (0, 0, Vec::new());
        while old < olds && new < news {
            if is_same(old, new) {
                pairs.push((old, new));
                (old, new) = (old + 1, new + 1);
            } else if same[old + 1][new] >= same[old][new + 1] {
                old += 1;
            } else {
                new += 1;
            }
        }
        pairs
    }

    /// Puts a word at a place, or lets it go again. The words stay in order: if another one would
    /// be on the wrong side, it loses its place. Returns `None` if nobody sings the word.
    #[must_use]
    pub fn with_word_at(&self, line: usize, word: usize, at: Option<Beats>) -> Option<Self> {
        let mut lyrics = self.clone();
        let sung = lyrics.lines.get(line).filter(|line| line.is_sung())?;
        sung.text.split_whitespace().nth(word)?;
        if let Some(at) = at {
            for (index, other) in lyrics.lines.iter_mut().enumerate() {
                let is_right = |other_word: usize, now: Beats| {
                    if (index, other_word) < (line, word) { now < at } else { now > at }
                };
                other.at = other.at.filter(|now| is_right(0, *now));
                other.words.retain(|other_word, now| is_right(*other_word, *now));
            }
        }
        lyrics.lines[line].put(word, at);
        Some(lyrics)
    }

    /// Where each line and each word is, as far as anybody can tell.
    ///
    /// A heading finds the section with its name. The words share out the notes that the singer
    /// has there, and without notes, the lines share its bars. `end` is where the song ends.
    #[must_use]
    pub fn places(&self, markers: &[Marker], notes: &[Note], end: Beats) -> Vec<LinePlace> {
        let melody = melody(notes);
        let parts = self.parts(markers, end);
        let mut places: Vec<LinePlace> = self.lines.iter().map(LyricLine::without_notes).collect();
        for group in groups(&self.lines, &parts, &melody) {
            self.sing(group, &mut places);
        }
        for (index, place) in places.iter_mut().enumerate() {
            let first = place.words.iter().find_map(|word| word.sung).map(|(start, _)| start);
            let set = self.lines[index].at.map(LineStart::Set);
            place.start = set.or(first.map(LineStart::Guess));
        }
        for Part { lines, section } in parts {
            let sung: Vec<usize> = lines.filter(|index| self.lines[*index].is_sung()).collect();
            let known: Vec<Option<Beats>> =
                sung.iter().map(|index| places[*index].start.map(LineStart::beats)).collect();
            let shares = self.shares(&sung);
            for (index, guess) in sung.into_iter().zip(shared_out(&known, &shares, section)) {
                places[index].start = places[index].start.or(guess.map(LineStart::Guess));
            }
        }
        places
    }

    /// How much of the time each line takes, all together 1. Most lines are equally long in the
    /// music, but a line with many words takes longer, so it's something in between.
    fn shares(&self, lines: &[usize]) -> Vec<f64> {
        #[expect(clippy::cast_precision_loss, reason = "there are at most 1000 lines")]
        let count = |number: usize| number as f64;
        let syllables: Vec<f64> =
            lines.iter().map(|index| self.lines[*index].syllables()).collect();
        let all: f64 = syllables.iter().sum();
        let share = |own: f64| f64::midpoint(1.0 / count(lines.len()), own / all);
        syllables.into_iter().map(share).collect()
    }

    /// Gives the words of some lines their notes.
    fn sing(&self, Group { lines, melody, section }: Group, places: &mut [LinePlace]) {
        let Some((first, last)) = melody.first().zip(melody.last()) else { return };
        let (from, to) = section.map_or((first.start, last.end), |(from, to)| (from.0, to.0));
        let sung: Vec<usize> = lines.filter(|index| self.lines[*index].is_sung()).collect();
        let (mut words, mut owners, mut line_start) = (Vec::new(), Vec::new(), from);
        for (share, index) in self.shares(&sung).into_iter().zip(sung) {
            let line_length = share * (to - from);
            let all = self.lines[index].syllables();
            let (mut before, mut is_in_brackets) = (0.0, false);
            for (number, word) in places[index].words.iter().enumerate() {
                is_in_brackets |= word.text.starts_with('(');
                let syllables = syllables(&word.text);
                words.push(Word {
                    syllables,
                    starts_line: number == 0,
                    is_optional: is_in_brackets || !word.text.contains(char::is_alphanumeric),
                    at: self.lines[index].place(number),
                    expected: line_start + line_length * SUNG_PART * before / all,
                    line_length,
                });
                owners.push((index, number));
                is_in_brackets &= !word.text.contains(')');
                #[expect(clippy::cast_precision_loss, reason = "a small number")]
                let own = syllables as f64;
                before += own;
            }
            line_start += line_length;
        }
        for ((line, word), notes) in owners.into_iter().zip(singing::map(&words, melody)) {
            let time = |notes: Range<usize>| (melody[notes.start].start, melody[notes.end - 1].end);
            places[line].words[word].sung =
                notes.map(time).map(|(start, end)| (Beats(start), Beats(end)));
        }
    }

    /// The lines from each heading to the next one, with the place of their section.
    fn parts(&self, markers: &[Marker], end: Beats) -> Vec<Part> {
        let mut markers: Vec<&Marker> = markers.iter().collect();
        markers.sort_by(|a, b| a.start.0.total_cmp(&b.start.0));
        let mut next_marker = 0;
        let headings: Vec<usize> =
            (0..self.lines.len()).filter(|index| self.lines[*index].heading().is_some()).collect();
        let first = headings.first().copied().unwrap_or(self.lines.len());
        let mut parts = vec![Part { lines: 0..first, section: None }];
        for (number, &heading) in headings.iter().enumerate() {
            let last = headings.get(number + 1).copied().unwrap_or(self.lines.len());
            let name = self.lines[heading].heading().unwrap_or_default();
            // The same name again means the next section with it.
            let has_name = |marker: &&Marker| {
                marker.name.as_deref().is_some_and(|other| is_same_name(other, name))
            };
            let found = markers[next_marker..].iter().position(has_name);
            let section = found.map(|found| {
                let index = next_marker + found;
                next_marker = index + 1;
                let start = markers[index].start;
                let next = markers.get(index + 1).map_or(end, |next| next.start);
                // Until there is something in the last section, it has four bars.
                (start, if next > start { next } else { start + Beats(4.0 * Beats::PER_BAR.0) })
            });
            parts.push(Part { lines: heading + 1..last, section });
        }
        parts
    }
}

impl LyricLine {
    fn syllables(&self) -> f64 {
        let all: usize = self.text.split_whitespace().map(syllables).sum();
        #[expect(clippy::cast_precision_loss, reason = "a small number")]
        let all = all as f64;
        all
    }

    fn without_notes(&self) -> LinePlace {
        if !self.is_sung() {
            return LinePlace::default();
        }
        let word = |(index, text): (usize, &str)| WordPlace {
            text: text.to_owned(),
            sung: None,
            is_set: self.place(index).is_some(),
        };
        LinePlace {
            start: None,
            words: self.text.split_whitespace().enumerate().map(word).collect(),
        }
    }
}

/// Lines that are mapped together, and their notes. Each section is on its own, and the lines
/// without one share the notes up to the next one.
fn groups<'a>(all: &[LyricLine], parts: &[Part], melody: &'a [Sung]) -> Vec<Group<'a>> {
    let mut groups = Vec::new();
    let mut from = 0;
    let mut waiting: Option<Range<usize>> = None;
    for (number, Part { lines, section }) in parts.iter().enumerate() {
        let Some((start, end)) = section else {
            waiting = Some(waiting.map_or(lines.start, |waiting| waiting.start)..lines.end);
            continue;
        };
        let first = entry(all, lines, melody, start.0).max(from);
        let after = parts.get(number + 1).map_or(&(0..0), |part| &part.lines);
        let last = entry(all, after, melody, end.0).max(first);
        if let Some(waiting) = waiting.take() {
            groups.push(Group { lines: waiting, melody: &melody[from..first], section: None });
        }
        let melody = &melody[first..last];
        groups.push(Group { lines: lines.clone(), melody, section: *section });
        from = last;
    }
    let rest = &melody[from..];
    groups.extend(waiting.map(|lines| Group { lines, melody: rest, section: None }));
    groups
}

/// The first note of a section. If somebody put its first line before that, it's the note there.
fn entry(all: &[LyricLine], lines: &Range<usize>, melody: &[Sung], start: f64) -> usize {
    let usual = singing::entry(melody, start);
    let set = all[lines.clone()].iter().find(|line| line.is_sung()).and_then(|line| line.at);
    set.map_or(usual, |at| usual.min(singing::first_from(melody, at.0)))
}

/// People number the parts on paper, but call every chorus in the song just "Chorus".
fn is_same_name(one: &str, other: &str) -> bool {
    let name = |text: &str| {
        text.trim().trim_end_matches(|c: char| c.is_ascii_digit()).trim_end().to_lowercase()
    };
    name(one) == name(other)
}

/// Gives the lines without a place one between their neighbours, on a beat. Without a section,
/// nobody knows about the lines before the first place and after the last one.
fn shared_out(
    places: &[Option<Beats>],
    shares: &[f64],
    section: Option<(Beats, Beats)>,
) -> Vec<Option<Beats>> {
    let mut known: Vec<(usize, Beats)> =
        places.iter().enumerate().filter_map(|(index, at)| Some((index, (*at)?))).collect();
    if let Some((start, end)) = section {
        if places.first().is_some_and(Option::is_none) && known.iter().all(|(_, at)| *at > start) {
            known.insert(0, (0, start));
        }
        if known.last().is_some_and(|(_, at)| *at < end) {
            known.push((places.len(), end));
        }
    }
    let mut guesses = vec![None; places.len()];
    for pair in known.windows(2) {
        let [(first, from), (last, to)] = [pair[0], pair[1]];
        // Somebody can set a line after the end of its section.
        let to = if to < from { from } else { to };
        let all: f64 = shares[first..last].iter().sum();
        let mut before = 0.0;
        for (guess, share) in guesses[first..last].iter_mut().zip(&shares[first..last]) {
            *guess = Some(Beats((from.0 + (to.0 - from.0) * before / all).round()));
            before += share;
        }
    }
    guesses
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lyrics(lines: &[(&str, Option<f64>)]) -> Lyrics {
        let line = |(text, at): &(&str, Option<f64>)| LyricLine {
            at: at.map(Beats),
            ..LyricLine::new(text)
        };
        Lyrics { lines: lines.iter().map(line).collect() }
    }

    fn marker(number: u8, start: f64, name: &str) -> Marker {
        Marker { number, start: Beats(start), name: Some(name.to_owned()) }
    }

    fn places(lyrics: &Lyrics) -> Vec<Option<f64>> {
        lyrics.lines.iter().map(|line| line.at.map(|at| at.0)).collect()
    }

    fn guessed(lyrics: &Lyrics, markers: &[Marker], end: f64) -> Vec<Option<f64>> {
        let places = lyrics.places(markers, &[], Beats(end));
        places.into_iter().map(|place| place.start.map(|start| start.beats().0)).collect()
    }

    #[test]
    fn a_corrected_line_keeps_its_place() {
        // arrange
        let before = lyrics(&[("one", Some(0.0)), ("tow", Some(4.0)), ("three", Some(8.0))]);

        // act
        let after = before.with_text("one\ntwo\nthree");

        // assert
        assert_eq!(after.text(), "one\ntwo\nthree");
        assert_eq!(places(&after), [Some(0.0), Some(4.0), Some(8.0)]);
    }

    #[test]
    fn a_new_line_moves_no_other_line() {
        // arrange
        let before = lyrics(&[("one", Some(0.0)), ("two", Some(4.0))]);

        // act
        let after = before.with_text("zero\none\nand\ntwo");

        // assert
        assert_eq!(places(&after), [None, Some(0.0), None, Some(4.0)]);
    }

    #[test]
    fn a_line_that_becomes_a_heading_loses_its_place() {
        // arrange
        let before = lyrics(&[("chorus", Some(4.0))]);

        // act
        let after = before.with_text("[chorus]");

        // assert
        assert_eq!(places(&after), [None]);
    }

    #[test]
    fn lines_never_start_in_the_wrong_order() {
        // arrange
        let before = lyrics(&[("one", Some(0.0)), ("two", Some(4.0)), ("three", Some(8.0))]);

        // act
        let after = before.with_word_at(1, 0, Some(Beats(9.0))).unwrap();

        // assert
        assert_eq!(places(&after), [Some(0.0), Some(9.0), None]);
    }

    #[test]
    fn nobody_sings_a_heading() {
        // arrange
        let lyrics = lyrics(&[("[Verse]", None), ("", None)]);

        // act
        let results = [0, 1, 2].map(|index| lyrics.with_word_at(index, 0, Some(Beats(1.0))));

        // assert
        assert_eq!(results, [None, None, None]);
    }

    #[test]
    fn lines_share_the_section_that_their_heading_names() {
        // arrange
        let lyrics = lyrics(&[("[chorus]", None), ("one", None), ("", None), ("two", None)]);

        // act
        let starts = guessed(&lyrics, &[marker(1, 16.0, "Chorus"), marker(2, 48.0, "Outro")], 64.0);

        // assert
        assert_eq!(starts, [None, Some(16.0), None, Some(32.0)]);
    }

    #[test]
    fn the_same_heading_again_is_the_next_section_with_that_name() {
        // arrange
        let lyrics =
            lyrics(&[("[Chorus]", None), ("one", None), ("[Chorus]", None), ("two", None)]);
        // A marker gets the lowest free number, so they aren't sorted by their place.
        let markers = [marker(1, 32.0, "Chorus"), marker(2, 8.0, "Chorus")];

        // act
        let starts = guessed(&lyrics, &markers, 64.0);

        // assert
        assert_eq!(starts, [None, Some(8.0), None, Some(32.0)]);
    }

    #[test]
    fn a_heading_with_a_number_finds_the_section_without_one() {
        // arrange
        let lyrics =
            lyrics(&[("[Verse 1]", None), ("one", None), ("[Verse 2]", None), ("two", None)]);

        // act
        let starts = guessed(&lyrics, &[marker(1, 0.0, "Verse"), marker(2, 32.0, "Verse")], 64.0);

        // assert
        assert_eq!(starts, [None, Some(0.0), None, Some(32.0)]);
    }

    #[test]
    fn a_line_between_two_others_is_guessed_without_a_section() {
        // arrange
        let lyrics =
            lyrics(&[("one", None), ("two", Some(8.0)), ("three", None), ("four", Some(16.0))]);

        // act
        let places = lyrics.places(&[], &[], Beats(64.0));

        // assert
        let (set, guess) = (LineStart::Set, LineStart::Guess);
        let expected = [None, Some(set(Beats(8.0))), Some(guess(Beats(12.0)))];
        let starts: Vec<_> = places.iter().map(|place| place.start).collect();
        assert_eq!(starts[..3], expected);
    }

    #[test]
    fn a_line_that_was_set_moves_the_guesses_after_it() {
        // arrange
        let lyrics = lyrics(&[("[A]", None), ("one", None), ("two", Some(12.0)), ("three", None)]);

        // act
        let starts = guessed(&lyrics, &[marker(1, 0.0, "A")], 16.0);

        // assert
        assert_eq!(starts, [None, Some(0.0), Some(12.0), Some(14.0)]);
    }

    fn sung_at(starts: &[f64]) -> Vec<Note> {
        let note = |at: &f64| Note { pitch: 60, at: Beats(*at), length: Beats(0.9), strength: 0.7 };
        starts.iter().map(note).collect()
    }

    fn word_starts(places: &[LinePlace], line: usize) -> Vec<Option<f64>> {
        let start = |word: &WordPlace| word.sung.map(|(start, _)| start.0);
        places[line].words.iter().map(start).collect()
    }

    #[test]
    fn words_find_the_notes_of_their_section_also_with_an_upbeat() {
        // arrange
        let lyrics = lyrics(&[
            ("[Verse]", None),
            ("stay here", None),
            ("[Chorus]", None),
            ("the light", None),
        ]);
        let notes = sung_at(&[0.0, 1.0, 15.0, 16.0]);

        // act
        let markers = [marker(1, 0.0, "Verse"), marker(2, 16.0, "Chorus")];
        let places = lyrics.places(&markers, &notes, Beats(32.0));

        // assert
        assert_eq!(word_starts(&places, 1), [Some(0.0), Some(1.0)]);
        assert_eq!(word_starts(&places, 3), [Some(15.0), Some(16.0)]);
        assert_eq!(places[3].start, Some(LineStart::Guess(Beats(15.0))));
    }

    #[test]
    fn a_line_that_was_set_before_its_section_takes_the_notes_from_there() {
        // arrange
        let lyrics =
            lyrics(&[("[A]", None), ("stay here", None), ("[B]", None), ("and the", Some(14.0))]);
        // There is no breath between the two sections.
        let notes = sung_at(&[12.0, 13.0, 14.0, 15.0, 16.0, 17.0]);

        // act
        let places =
            lyrics.places(&[marker(1, 0.0, "A"), marker(2, 16.0, "B")], &notes, Beats(32.0));

        // assert
        assert_eq!(word_starts(&places, 3)[0], Some(14.0));
        assert!(word_starts(&places, 1).iter().all(|start| start.is_some_and(|at| at < 14.0)));
    }

    #[test]
    fn words_find_their_notes_without_any_section() {
        // arrange
        let lyrics = lyrics(&[("one two", None), ("three four", None)]);

        // act
        let places = lyrics.places(&[], &sung_at(&[4.0, 5.0, 8.0, 9.0]), Beats(32.0));

        // assert
        assert_eq!(word_starts(&places, 0), [Some(4.0), Some(5.0)]);
        assert_eq!(word_starts(&places, 1), [Some(8.0), Some(9.0)]);
    }

    #[test]
    fn a_word_that_was_moved_keeps_its_place_when_the_line_gets_longer() {
        // arrange
        let before = lyrics(&[("leave the light on", Some(0.0))]);
        let before = before.with_word_at(0, 2, Some(Beats(3.0))).unwrap();

        // act
        let at_the_end = before.with_text("leave the light on darling");
        let at_the_start = before.with_text("please leave the light on");

        // assert
        assert_eq!(at_the_end.lines[0].words, [(2, Beats(3.0))].into());
        assert_eq!(at_the_start.lines[0].words, [(3, Beats(3.0))].into());
    }

    #[test]
    fn a_line_that_gets_shorter_forgets_the_words_that_are_gone() {
        // arrange
        let before = lyrics(&[("leave the light on", None)]);
        let before = before.with_word_at(0, 3, Some(Beats(3.0))).unwrap();

        // act
        let after = before.with_text("leave");

        // assert
        assert!(after.lines[0].words.is_empty());
    }

    #[test]
    fn moving_a_word_past_another_lets_that_one_go() {
        // arrange
        let before = lyrics(&[("leave the light on", None)]);
        let before = before.with_word_at(0, 2, Some(Beats(3.0))).unwrap();

        // act
        let after = before.with_word_at(0, 1, Some(Beats(5.0))).unwrap();

        // assert
        assert_eq!(after.lines[0].words, [(1, Beats(5.0))].into());
    }
}
