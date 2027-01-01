//! Changes single notes of a track.

use std::collections::HashSet;

use bonebox_project::{Beats, Note};

use crate::Refused;
use crate::written::{SHORTEST, WrittenNote};

/// JSON can change the last digit of a number.
const ROUNDING: f64 = 1e-6;
/// Notes of one pitch that start closer together than this are the same, in parts of a beat.
const PARTS_OF_A_BEAT: f64 = 1_000.0;

/// Takes some notes out and puts others in. A new note replaces one that starts at the same
/// place with the same pitch, because nobody could see that there are two.
///
/// # Errors
///
/// Fails if a note to take out isn't there anymore, or if a new one is out of range.
pub(crate) fn replace(
    notes: &[Note],
    remove: &[WrittenNote],
    add: &[WrittenNote],
    end: Beats,
) -> Result<Vec<Note>, Refused> {
    let removed = find(notes, remove)?;
    let add = add.iter().map(|note| in_song(note, end)).collect::<Result<Vec<_>, _>>()?;
    let mut taken = HashSet::new();
    // From the last one, because that one counts if two of the new notes are the same.
    let mut new: Vec<Note> =
        add.into_iter().rev().filter(|note| taken.insert(spot(note))).collect();
    let others = notes.iter().enumerate().filter(|(index, _)| !removed.contains(index));
    new.extend(others.map(|(_, note)| *note).filter(|note| !taken.contains(&spot(note))));
    sort(&mut new);
    Ok(new)
}

/// Moves notes towards a grid. A strength of 1 puts them right on it. Their length stays. If
/// there is an equal note already, a note stays where it is, so that none gets lost.
///
/// # Errors
///
/// Fails if a note isn't there anymore, or if the grid or the strength is out of range.
pub(crate) fn quantize(
    notes: &[Note],
    chosen: &[WrittenNote],
    grid: f64,
    strength: f64,
) -> Result<Vec<Note>, Refused> {
    if !(SHORTEST..=Beats::PER_BAR.0).contains(&grid) || !(0.0..=1.0).contains(&strength) {
        return Err(Refused::because(
            "The grid goes from 0.05 to 4 beats, and the strength from 0 to 1.",
        ));
    }
    let chosen = find(notes, chosen)?;
    let mut new = notes.to_vec();
    let mut taken: HashSet<_> = notes.iter().map(spot).collect();
    for (index, note) in new.iter_mut().enumerate() {
        if !chosen.contains(&index) {
            continue;
        }
        let on_grid = (note.at.0 / grid).round() * grid;
        let moved = Note { at: Beats(note.at.0 + (on_grid - note.at.0) * strength), ..*note };
        if spot(&moved) == spot(note) || taken.insert(spot(&moved)) {
            *note = moved;
        }
    }
    sort(&mut new);
    Ok(new)
}

/// Where some notes are in the list, which is sorted by time.
fn find(notes: &[Note], wanted: &[WrittenNote]) -> Result<HashSet<usize>, Refused> {
    let mut found = HashSet::new();
    for wanted in wanted {
        let first = notes.partition_point(|note| note.at.0 < wanted.beat - ROUNDING);
        let near = notes[first..].iter().take_while(|note| note.at.0 <= wanted.beat + ROUNDING);
        let index = near
            .enumerate()
            .map(|(steps, note)| (first + steps, note))
            .find(|(index, note)| is_same(note, wanted) && !found.contains(index))
            .map(|(index, _)| index);
        let gone = || Refused::because("These notes have changed meanwhile, so nothing was done.");
        found.insert(index.ok_or_else(gone)?);
    }
    Ok(found)
}

fn is_same(note: &Note, wanted: &WrittenNote) -> bool {
    note.pitch == wanted.pitch
        && (note.length.0 - wanted.length).abs() <= ROUNDING
        && (note.strength - wanted.strength).abs() <= ROUNDING
}

fn in_song(note: &WrittenNote, end: Beats) -> Result<Note, Refused> {
    let &WrittenNote { beat, length, pitch, strength } = note;
    let is_in_range = (0.0..end.0).contains(&beat)
        && length > 0.0
        && length <= end.0
        && pitch <= 127
        && strength > 0.0
        && strength <= 1.0;
    if !is_in_range {
        return Err(Refused::because("A note can't go there."));
    }
    Ok(Note { pitch, at: Beats(beat), length: Beats(length.max(SHORTEST)), strength })
}

fn spot(note: &Note) -> (u8, i64) {
    #[expect(clippy::cast_possible_truncation, reason = "a song is much shorter")]
    let place = (note.at.0 * PARTS_OF_A_BEAT).round() as i64;
    (note.pitch, place)
}

fn sort(notes: &mut [Note]) {
    notes.sort_by(|a, b| a.at.0.total_cmp(&b.at.0).then(a.pitch.cmp(&b.pitch)));
}
