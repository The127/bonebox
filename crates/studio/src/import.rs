use std::collections::BTreeMap;
use std::path::Path;

use bonebox_engine::MAX_TRACKS;
use bonebox_notes::{Score, ScorePart, read};
use bonebox_project::{Song, Tempo};

use crate::{Instrument, Refused, Settings, Socket};

/// Quieter than the band, because there are often many of them.
const KEYS_VOLUME: f32 = 3.0;

/// Makes a song from a MIDI file, with a track for each instrument.
pub(crate) fn song(path: &Path) -> Result<(Song, BTreeMap<u32, Settings>), Refused> {
    song_from(&std::fs::read(path).map_err(Refused::because)?)
}

/// The same for a file that was read already.
pub(crate) fn song_from(file: &[u8]) -> Result<(Song, BTreeMap<u32, Settings>), Refused> {
    let score = read(file).map_err(Refused::because)?;
    let mut song = Song::default().with_tempo(Tempo(score.tempo.0.clamp(40.0, 240.0)));
    let first = song.tracks[0].id;
    let mut settings = BTreeMap::new();
    for part in score.parts.iter().take(MAX_TRACKS) {
        let (with_track, track) = song.with_track(part.instrument);
        let named = with_track.with_track_name(track, &part.name);
        song = named.and_then(|song| fill(&song, track, part)).unwrap_or(with_track);
        let mut set = Settings::for_instrument(part.instrument, Socket::One);
        if part.instrument == Instrument::Keys {
            set.volume = KEYS_VOLUME;
        }
        if part.instrument == Instrument::Voice {
            set.input = Socket::Two;
        }
        settings.insert(track, set);
    }
    // Every song starts with a guitar. If the file has nothing that anyone can
    // record, it stays.
    let song = song.without_track(first).unwrap_or(song);
    Ok((song, settings))
}

/// Takes the notes that fit a track from a MIDI file.
pub(crate) fn notes(song: &Song, track: u32, path: &Path) -> Result<Song, Refused> {
    let target = song.track(track).ok_or_else(|| Refused("This track doesn't exist.".into()))?;
    let score = open(path)?;
    let fits = |part: &&ScorePart| {
        (part.instrument == Instrument::Drums) == (target.instrument == Instrument::Drums)
    };
    let same_name = |part: &&ScorePart| part.name.eq_ignore_ascii_case(&target.name);
    let same_instrument = |part: &&ScorePart| part.instrument == target.instrument;
    let candidates = || score.parts.iter().filter(fits);
    let only_one = || candidates().next().filter(|_| candidates().count() == 1);
    let part = candidates()
        .find(same_name)
        .or_else(|| candidates().find(same_instrument))
        .or_else(only_one)
        .ok_or_else(|| {
            let names: Vec<_> = score.parts.iter().map(|part| part.name.as_str()).collect();
            Refused(format!(
                "Nothing in this file fits {}. It has {}.",
                target.name,
                names.join(", ")
            ))
        })?;
    fill(song, track, part).ok_or_else(|| Refused("This track can't have notes.".into()))
}

fn fill(song: &Song, track: u32, part: &ScorePart) -> Option<Song> {
    if part.instrument == Instrument::Drums {
        return song.with_grooves(track, part.grooves.clone());
    }
    // Only keys keep the sound from the file. The amp of the track shapes the others.
    let is_keys = song.track(track)?.instrument == Instrument::Keys;
    song.with_notes(track, part.notes.clone(), is_keys.then_some(part.program))
}

fn open(path: &Path) -> Result<Score, Refused> {
    let file = std::fs::read(path).map_err(Refused::because)?;
    read(&file).map_err(Refused::because)
}
