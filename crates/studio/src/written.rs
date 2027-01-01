use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

use bonebox_project::{
    Beats, Drum, Hit, LinePlace, LineStart, LyricLine, Lyrics, Note, Pattern, Track, WordPlace,
};
use serde::{Deserialize, Serialize};

use crate::Refused;
use crate::overview::with_decimals;
use crate::studio::{in_pattern, in_pattern_bars};

const USUAL_STRENGTH: f64 = 0.7;
/// A shorter note can't be seen or heard, in beats.
pub(crate) const SHORTEST: f64 = 0.05;
/// Sixteen bars, in beats.
const LONGEST: f64 = 64.0;

/// A note as an AI reads and writes it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct WrittenNote {
    /// Where it starts, in beats from the first of the bars. That one starts at 0, the next
    /// one at 4. A 16th is 0.25.
    pub beat: f64,
    /// How long it is, in beats.
    pub length: f64,
    /// As a MIDI number. 60 is the C in the middle of a piano.
    pub pitch: u8,
    /// How hard it's played, above 0 and up to 1. Normal is 0.7.
    #[serde(default = "usual_strength")]
    pub strength: f64,
}

/// The beat of a drum pattern as an AI writes it. `get_song` shows it in the same way.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct WrittenBeat {
    /// How many bars it has before it repeats, 1 or 2.
    pub pattern_bars: u32,
    /// For each drum its hits as `[beat, strength]`. The first beat is 0, and a 16th is 0.25.
    /// Soft is 0.3, normal 0.7, and 1 is the hardest.
    pub hits: BTreeMap<Drum, Vec<[f64; 2]>>,
}

impl WrittenBeat {
    pub(crate) fn to_pattern(&self) -> Result<Pattern, Refused> {
        let mut pattern = Pattern { bars: in_pattern_bars(self.pattern_bars)?, hits: Vec::new() };
        for (&drum, hits) in &self.hits {
            for &[beat, strength] in hits {
                let hit = Hit { drum, at: Beats(beat), strength };
                in_pattern(pattern.bars, hit)?;
                pattern.set(hit);
            }
        }
        Ok(pattern)
    }
}

/// Tells whether somebody changed the beat.
pub(crate) fn version_of_pattern(pattern: &Pattern) -> String {
    let mut hasher = DefaultHasher::new();
    pattern.bars.hash(&mut hasher);
    for hit in &pattern.hits {
        (hit.drum, [hit.at.0, hit.strength].map(f64::to_bits)).hash(&mut hasher);
    }
    format!("{:016x}", hasher.finish())
}

/// A line of the lyrics as an AI reads and writes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct WrittenLyric {
    /// What is sung. A heading is in square brackets, like "[Chorus]", and an empty text is an
    /// empty line.
    pub text: String,
    /// Where the line starts, in beats from the start of the song. The first beat is 0, and
    /// bar 2 starts at 4. Without it, the line gets a place in the section that its heading
    /// names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beat: Option<f64>,
    /// Single words that the app put on the wrong note, as `[index, beat]`. The first word of a
    /// line is 0 and belongs to `beat`. The words in between find their notes again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<(usize, f64)>,
}

/// The words of the song.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LyricsOverview {
    /// Changes whenever the lyrics do. An edit that replaces them has to name it.
    pub version: String,
    /// From top to bottom.
    pub lines: Vec<WrittenLyric>,
    /// Where the app puts each line for now: its index, and the beat of each word. A word without
    /// notes has none.
    pub places: Vec<(usize, Vec<Option<f64>>)>,
    /// Where the lines without a `beat` start for now, as `[index, beat]`.
    pub guesses: Vec<(usize, f64)>,
}

impl LyricsOverview {
    pub(crate) fn of(lyrics: &Lyrics, places: Vec<LinePlace>) -> Self {
        let line = |line: &LyricLine| WrittenLyric {
            text: line.text.clone(),
            beat: line.at.map(|at| with_decimals(at.0, 3)),
            words: line.words.iter().map(|(word, at)| (*word, with_decimals(at.0, 3))).collect(),
        };
        let guess = |(index, place): (usize, &LinePlace)| match place.start {
            Some(LineStart::Guess(at)) => Some((index, with_decimals(at.0, 3))),
            _ => None,
        };
        let guesses = places.iter().enumerate().filter_map(guess).collect();
        let words = |(index, place): (usize, LinePlace)| {
            let start = |word: &WordPlace| Some(with_decimals(word.sung?.0.0, 3));
            let starts: Vec<Option<f64>> = place.words.iter().map(start).collect();
            starts.iter().any(Option::is_some).then_some((index, starts))
        };
        Self {
            version: version_of_lyrics(lyrics),
            lines: lyrics.lines.iter().map(line).collect(),
            places: places.into_iter().enumerate().filter_map(words).collect(),
            guesses,
        }
    }
}

/// Tells whether somebody changed the lyrics.
pub(crate) fn version_of_lyrics(lyrics: &Lyrics) -> String {
    let mut hasher = DefaultHasher::new();
    for line in &lyrics.lines {
        (&line.text, line.at.map(|at| at.0.to_bits())).hash(&mut hasher);
        for (word, at) in &line.words {
            (word, at.0.to_bits()).hash(&mut hasher);
        }
    }
    format!("{:016x}", hasher.finish())
}

/// The lyrics that an AI wrote, if their lines are in order.
pub(crate) fn to_lyrics(lines: &[WrittenLyric], end: Beats) -> Result<Lyrics, Refused> {
    if lines.len() > Lyrics::MOST_LINES {
        return Err(Refused::because(format!("Lyrics have {} lines at most.", Lyrics::MOST_LINES)));
    }
    let mut last = None;
    let mut lyrics = Lyrics::default();
    for WrittenLyric { text, beat, words } in lines {
        let mut line = LyricLine { at: beat.map(Beats), ..LyricLine::new(text) };
        let refused =
            |reason: &str| Err(Refused::because(format!("The line \"{text}\" {reason}.")));
        if text.contains(['\n', '\r']) {
            return refused("has to be split into single lines");
        }
        let count = if line.is_sung() { text.split_whitespace().count() } else { 0 };
        for (word, beat) in beat.iter().map(|beat| (0, *beat)).chain(words.iter().copied()) {
            if word >= count {
                return refused("has no such word that is sung");
            }
            if !(0.0..end.0).contains(&beat) {
                return refused("is too far away");
            }
            if last.is_some_and(|last| beat <= last) {
                return refused("has something that doesn't start after what is before it");
            }
            last = Some(beat);
            if word > 0 {
                line.words.insert(word, Beats(beat));
            }
        }
        lyrics.lines.push(line);
    }
    Ok(lyrics)
}

/// The notes of some bars of a track.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NotesOverview {
    /// Changes whenever these notes do. An edit that replaces them has to name it.
    pub version: String,
    /// The pitches of the open strings from the lowest to the highest, if it has some.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub open_strings: Vec<u8>,
    /// The notes that start in these bars, sorted by time.
    pub notes: Vec<WrittenNote>,
}

fn usual_strength() -> f64 {
    USUAL_STRENGTH
}

pub(crate) fn notes_in<'a>(
    track: &'a Track,
    place: &'a Range<Beats>,
) -> impl Iterator<Item = &'a Note> {
    track.notes.iter().filter(|note| place.contains(&note.at))
}

/// Tells whether somebody changed the notes, without sending them all back.
pub(crate) fn version_of<'a>(notes: impl Iterator<Item = &'a Note>) -> String {
    let mut hasher = DefaultHasher::new();
    for note in notes {
        let times = [note.at.0, note.length.0, note.strength].map(f64::to_bits);
        (note.pitch, times).hash(&mut hasher);
    }
    format!("{:016x}", hasher.finish())
}

impl WrittenNote {
    pub(crate) fn of(note: &Note, start: Beats) -> Self {
        Self {
            beat: with_decimals((note.at - start).0, 3),
            length: with_decimals(note.length.0, 3),
            pitch: note.pitch,
            strength: with_decimals(note.strength, 2),
        }
    }

    /// The note at its place in the song, if it starts in these bars.
    pub(crate) fn to_note(self, place: &Range<Beats>) -> Result<Note, Refused> {
        let at = place.start + Beats(self.beat);
        let refused = |reason: &str| {
            Err(Refused::because(format!("The note at beat {} {reason}.", self.beat)))
        };
        if !place.contains(&at) {
            return refused("isn't in these bars");
        }
        if !(SHORTEST..=LONGEST).contains(&self.length) {
            return refused("needs a length from 0.05 to 64 beats");
        }
        if self.pitch > 127 {
            return refused("needs a pitch from 0 to 127");
        }
        if self.strength <= 0.0 || self.strength > 1.0 {
            return refused("needs a strength above 0 and up to 1");
        }
        Ok(Note { pitch: self.pitch, at, length: Beats(self.length), strength: self.strength })
    }
}
