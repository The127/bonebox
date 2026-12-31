use std::collections::HashMap;
use std::fmt;

use bonebox_project::{Beats, Groove, Instrument, Note, Tempo};
use midly::{MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};

use crate::drums::{self, DrumHit};

const DRUM_CHANNEL: u8 = 9;

/// What a MIDI file has in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Score {
    /// The speed at the start. Bonebox has one speed for the whole song.
    pub tempo: Tempo,
    /// Beats in a bar.
    pub beats_per_bar: u8,
    /// One for each instrument that plays something.
    pub parts: Vec<ScorePart>,
}

/// What one instrument plays.
#[derive(Clone, Debug, PartialEq)]
pub struct ScorePart {
    /// The name from the file, or else the name of the instrument.
    pub name: String,
    /// Our best guess what it's for.
    pub instrument: Instrument,
    /// The sound, as a General MIDI number from 0 to 127.
    pub program: u8,
    /// Sorted by time. Empty for drums.
    pub notes: Vec<Note>,
    /// Only for drums. The ids are 0.
    pub grooves: Vec<Groove>,
}

/// Why a MIDI file can't be used.
#[derive(Debug)]
pub enum MidiError {
    /// It isn't a MIDI file, or it's damaged.
    Damaged(midly::Error),
    /// Its times are for film and not for music.
    FilmTime,
    /// Nothing is played in it.
    Empty,
}

impl fmt::Display for MidiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Damaged(error) => write!(f, "This isn't a MIDI file that works: {error}."),
            Self::FilmTime => write!(f, "This MIDI file is timed for film and has no beats."),
            Self::Empty => write!(f, "There are no notes in this MIDI file."),
        }
    }
}

impl std::error::Error for MidiError {}

/// A file can put several instruments on one track, but never on one channel.
#[derive(Default)]
struct Voice {
    program: u8,
    notes: Vec<Note>,
    held: HashMap<u8, Vec<(f64, f64)>>,
}

/// Reads a MIDI file.
///
/// # Errors
///
/// Fails if it isn't a MIDI file or if there is nothing to play.
pub fn read(file: &[u8]) -> Result<Score, MidiError> {
    let file = Smf::parse(file).map_err(MidiError::Damaged)?;
    let Timing::Metrical(ticks) = file.header.timing else { return Err(MidiError::FilmTime) };
    let ticks_per_beat = f64::from(ticks.as_int().max(1));

    let mut score = Score { tempo: Tempo::default(), beats_per_bar: 4, parts: Vec::new() };
    let mut has_tempo = false;
    for track in &file.tracks {
        let mut name = String::new();
        // In the order in which they start to play.
        let mut voices: Vec<(u8, Voice)> = Vec::new();
        let mut time = 0_u32;
        for event in track {
            time = time.saturating_add(event.delta.as_int());
            let at = f64::from(time) / ticks_per_beat;
            match event.kind {
                TrackEventKind::Meta(MetaMessage::TrackName(text)) => {
                    String::from_utf8_lossy(text).trim().clone_into(&mut name);
                }
                TrackEventKind::Meta(MetaMessage::Tempo(micros)) if !has_tempo => {
                    let exact = 60_000_000.0 / f64::from(micros.as_int().max(1));
                    // The file counts microseconds, so 108 comes out as 107.9999.
                    score.tempo = Tempo((exact * 10.0).round() / 10.0);
                    has_tempo = true;
                }
                TrackEventKind::Meta(MetaMessage::TimeSignature(beats, 2, ..)) if time == 0 => {
                    score.beats_per_bar = beats;
                }
                TrackEventKind::Midi { channel, message } => {
                    let channel = channel.as_int();
                    let index = voices.iter().position(|(other, _)| *other == channel);
                    let index = index.unwrap_or_else(|| {
                        voices.push((channel, Voice::default()));
                        voices.len() - 1
                    });
                    voices[index].1.hear(message, at);
                }
                _ => {}
            }
        }
        let end = f64::from(time) / ticks_per_beat;
        for (channel, mut voice) in voices {
            voice.release_all(end);
            if !voice.notes.is_empty() {
                score.parts.push(part(&name, channel, voice));
            }
        }
    }
    if score.parts.is_empty() { Err(MidiError::Empty) } else { Ok(score) }
}

impl Voice {
    fn hear(&mut self, message: MidiMessage, at: f64) {
        match message {
            MidiMessage::ProgramChange { program } if self.notes.is_empty() => {
                self.program = program.as_int();
            }
            MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                let strength = f64::from(vel.as_int()) / 127.0;
                self.held.entry(key.as_int()).or_default().push((at, strength));
            }
            MidiMessage::NoteOn { key, .. } | MidiMessage::NoteOff { key, .. } => {
                self.release(key.as_int(), at);
            }
            _ => {}
        }
    }

    fn release(&mut self, pitch: u8, end: f64) {
        let Some(held) = self.held.get_mut(&pitch).filter(|held| !held.is_empty()) else { return };
        let (at, strength) = held.remove(0);
        // Drums often have no length at all.
        let length = Beats((end - at).max(0.05));
        self.notes.push(Note { pitch, at: Beats(at), length, strength });
    }

    fn release_all(&mut self, end: f64) {
        let pitches: Vec<u8> = self.held.keys().copied().collect();
        for pitch in pitches {
            while self.held.get(&pitch).is_some_and(|held| !held.is_empty()) {
                self.release(pitch, end);
            }
        }
        self.notes.sort_by(|a, b| a.at.0.total_cmp(&b.at.0).then(a.pitch.cmp(&b.pitch)));
    }
}

fn part(name: &str, channel: u8, voice: Voice) -> ScorePart {
    let instrument =
        if channel == DRUM_CHANNEL { Instrument::Drums } else { guess(name, voice.program) };
    let name = if name.is_empty() { instrument.name() } else { name }.to_owned();
    let Voice { program, notes, .. } = voice;
    if instrument == Instrument::Drums {
        let hits = notes.iter().filter_map(DrumHit::from_midi).collect::<Vec<_>>();
        return ScorePart {
            name,
            instrument,
            program,
            notes: Vec::new(),
            grooves: drums::grooves(&hits),
        };
    }
    ScorePart { name, instrument, program, notes, grooves: Vec::new() }
}

/// The name says more than the sound, because people pick any sound for a singer.
fn guess(name: &str, program: u8) -> Instrument {
    let name = name.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|word| name.contains(word));
    if says(&["singer", "voice", "vocal", "vox"]) {
        Instrument::Voice
    } else if says(&["bass"]) {
        Instrument::Bass
    } else if says(&["guitar", "gitarre"]) {
        Instrument::Guitar
    } else if says(&["violin", "fiddle", "geige"]) {
        Instrument::Violin
    } else {
        match program {
            24..=31 => Instrument::Guitar,
            32..=39 => Instrument::Bass,
            40 | 110 => Instrument::Violin,
            _ => Instrument::Keys,
        }
    }
}

#[cfg(test)]
mod tests {
    use midly::num::{u4, u7, u15, u24, u28};
    use midly::{Format, Header, TrackEvent};

    use super::*;

    fn event(delta: u32, message: MidiMessage, channel: u8) -> TrackEvent<'static> {
        let channel = u4::new(channel);
        TrackEvent { delta: u28::new(delta), kind: TrackEventKind::Midi { channel, message } }
    }

    fn on(delta: u32, key: u8, channel: u8) -> TrackEvent<'static> {
        event(delta, MidiMessage::NoteOn { key: u7::new(key), vel: u7::new(127) }, channel)
    }

    fn off(delta: u32, key: u8, channel: u8) -> TrackEvent<'static> {
        event(delta, MidiMessage::NoteOff { key: u7::new(key), vel: u7::new(0) }, channel)
    }

    fn meta(message: MetaMessage<'static>) -> TrackEvent<'static> {
        TrackEvent { delta: u28::new(0), kind: TrackEventKind::Meta(message) }
    }

    fn file(tracks: Vec<Vec<TrackEvent<'static>>>) -> Vec<u8> {
        let header = Header::new(Format::Parallel, Timing::Metrical(u15::new(96)));
        let mut bytes = Vec::new();
        Smf { header, tracks }.write_std(&mut bytes).unwrap();
        bytes
    }

    #[test]
    fn reads_the_speed_and_the_notes_with_their_instrument() {
        // arrange
        let speed = vec![meta(MetaMessage::Tempo(u24::new(555_556)))];
        let guitar = vec![
            meta(MetaMessage::TrackName(b"Rhythm guitar")),
            on(96, 40, 3),
            on(0, 47, 3),
            off(48, 40, 3),
            off(48, 47, 3),
        ];

        // act
        let score = read(&file(vec![speed, guitar])).unwrap();

        // assert
        let note =
            |pitch, length| Note { pitch, at: Beats(1.0), length: Beats(length), strength: 1.0 };
        assert_eq!(score.tempo, Tempo(108.0));
        assert_eq!(score.parts.len(), 1);
        assert_eq!(score.parts[0].instrument, Instrument::Guitar);
        assert_eq!(score.parts[0].notes, [note(40, 0.5), note(47, 1.0)]);
    }

    #[test]
    fn drums_become_grooves() {
        // arrange
        let drums = vec![on(0, 36, 9), off(10, 36, 9), on(86, 38, 9), off(10, 38, 9)];

        // act
        let score = read(&file(vec![drums])).unwrap();

        // assert
        assert_eq!(score.parts[0].instrument, Instrument::Drums);
        assert_eq!(score.parts[0].notes, []);
        assert_eq!(score.parts[0].grooves[0].pattern.hits.len(), 2);
    }

    #[test]
    fn the_name_decides_before_the_sound() {
        // act
        let guesses = [("Singer", 85), ("Synth bass", 38), ("Choir", 52), ("", 27)]
            .map(|(name, program)| guess(name, program));

        // assert
        let expected = [Instrument::Voice, Instrument::Bass, Instrument::Keys, Instrument::Guitar];
        assert_eq!(guesses, expected);
    }

    #[test]
    fn refuses_what_isnt_music() {
        // act
        let noise = read(b"this is a letter");
        let silence = read(&file(vec![vec![]]));

        // assert
        assert!(matches!(noise, Err(MidiError::Damaged(_))));
        assert!(matches!(silence, Err(MidiError::Empty)));
    }
}
