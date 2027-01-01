//! The formats 1 to 5. Never change these types, because people have such files.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::v6;
use crate::{Drum, Instrument, KitName, Socket, Tuning};

/// The first format, from when a song had a single guitar.
#[derive(Deserialize)]
pub(super) struct File1 {
    sound: Sound1,
    song: Song1,
}

#[derive(Deserialize)]
struct Sound1 {
    gain: f32,
    volume: f32,
}

#[derive(Deserialize)]
struct Song1 {
    tempo: f64,
    sample_rate: Option<f64>,
    clips: Vec<Clip>,
    #[serde(default)]
    markers: Vec<Marker>,
    last_id: u32,
}

#[derive(Deserialize)]
pub(super) struct File {
    settings: BTreeMap<u32, Settings>,
    song: Song,
}

#[expect(clippy::struct_excessive_bools, reason = "that is what these files have")]
#[derive(Deserialize)]
struct Settings {
    gain: f32,
    volume: f32,
    input: Socket,
    hear_yourself: bool,
    muted: bool,
    solo: bool,
    #[serde(default)]
    tuning: Tuning,
    #[serde(default = "yes")]
    plays_notes: bool,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
struct Song {
    tempo: f64,
    sample_rate: Option<f64>,
    tracks: Vec<Track>,
    markers: Vec<Marker>,
    last_id: u32,
}

#[derive(Deserialize)]
struct Marker {
    number: u8,
    start: f64,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
struct Track {
    id: u32,
    name: String,
    instrument: Instrument,
    clips: Vec<Clip>,
    #[serde(default)]
    notes: Vec<Note>,
    #[serde(default)]
    program: Option<u8>,
    #[serde(default)]
    drums: Option<Drums>,
}

#[derive(Deserialize)]
struct Clip {
    id: u32,
    takes: Vec<Take>,
    playing: u32,
}

#[derive(Deserialize)]
struct Take {
    id: u32,
    recording: String,
    first_frame: u64,
    frames: u64,
    start: f64,
}

#[derive(Deserialize)]
struct Note {
    pitch: u8,
    at: f64,
    length: f64,
    strength: f64,
}

#[derive(Deserialize)]
struct Drums {
    kit: KitName,
    own: BTreeMap<Drum, String>,
    grooves: Vec<Groove>,
}

#[derive(Deserialize)]
struct Groove {
    id: u32,
    start: f64,
    bars: u32,
    pattern: Pattern,
}

#[derive(Deserialize)]
struct Pattern {
    bars: u32,
    hits: Vec<Hit>,
}

#[derive(Deserialize)]
struct Hit {
    drum: Drum,
    at: f64,
    strength: f64,
}

impl From<File1> for File {
    fn from(File1 { sound, song }: File1) -> Self {
        let id = song.last_id + 1;
        let guitar = Track {
            id,
            name: "Guitar".to_owned(),
            instrument: Instrument::Guitar,
            clips: song.clips,
            notes: Vec::new(),
            program: None,
            drums: None,
        };
        let settings = Settings {
            gain: sound.gain,
            volume: sound.volume,
            input: Socket::One,
            hear_yourself: true,
            muted: false,
            solo: false,
            tuning: Tuning::Standard,
            plays_notes: true,
        };
        Self {
            settings: BTreeMap::from([(id, settings)]),
            song: Song {
                tempo: song.tempo,
                sample_rate: song.sample_rate,
                tracks: vec![guitar],
                markers: song.markers,
                last_id: id,
            },
        }
    }
}

impl From<File> for v6::File {
    fn from(File { mut settings, song }: File) -> Self {
        let mut media = BTreeMap::new();
        for take in song.tracks.iter().flat_map(|track| &track.clips).flat_map(|clip| &clip.takes) {
            let recording = v6::Media { rate: song.sample_rate, ..v6::Media::default() };
            media.insert(v6::recording(&take.recording), recording);
        }
        let sections = song.markers.into_iter().map(|marker| v6::Section {
            number: marker.number,
            at: marker.start,
            name: marker.name,
            extra: v6::Extra::new(),
        });
        let sections = sections.collect();
        let mut tracks = Vec::new();
        for track in song.tracks {
            for file in track.drums.iter().flat_map(|drums| drums.own.values()) {
                media.insert(v6::sample(file), v6::Media::default());
            }
            let settings = settings.remove(&track.id);
            tracks.push(v6::Or::Known(track.upgrade(settings.as_ref())));
        }
        Self {
            format: super::FORMAT,
            app: String::new(),
            needs: Vec::new(),
            last_id: song.last_id,
            tempo: vec![v6::Speed::constant(song.tempo)],
            meter: vec![v6::Meter::four_four()],
            media,
            sections,
            lyrics: Vec::new(),
            tracks,
            extra: v6::Extra::new(),
        }
    }
}

impl Track {
    fn upgrade(self, settings: Option<&Settings>) -> v6::Track {
        let mut chain = Vec::new();
        let mut items: Vec<v6::Item> = self.clips.into_iter().map(Clip::upgrade).collect();
        if !self.notes.is_empty() {
            let notes = self.notes.into_iter().map(|note| v6::Note {
                pitch: note.pitch,
                at: note.at,
                length: note.length,
                strength: note.strength,
                extra: v6::Extra::new(),
            });
            items.push(v6::Item::notes(notes.collect()));
        }
        if let Some(program) = self.program {
            chain.push(v6::Device::program(program));
        }
        if let Some(drums) = self.drums {
            let own = drums.own.into_iter().map(|(drum, file)| (drum, v6::sample(&file)));
            chain.push(v6::Device::kit(drums.kit, own.collect()));
            items.extend(drums.grooves.into_iter().map(Groove::upgrade));
        }
        chain.push(v6::Device::amp(self.instrument, settings.map(|s| s.gain)));
        v6::Track {
            id: self.id,
            name: self.name,
            instrument: self.instrument,
            tuning: settings.map(|settings| settings.tuning),
            plays_notes: settings.map(|settings| settings.plays_notes),
            mixer: settings.map(|settings| v6::Mixer {
                volume: settings.volume,
                muted: settings.muted,
                solo: settings.solo,
                extra: v6::Extra::new(),
            }),
            input: settings.map(|settings| v6::Input {
                socket: settings.input,
                hear_yourself: settings.hear_yourself,
                extra: v6::Extra::new(),
            }),
            chain: chain.into_iter().map(v6::Or::Known).collect(),
            items: items.into_iter().map(v6::Or::Known).collect(),
            extra: v6::Extra::new(),
        }
    }
}

impl Clip {
    fn upgrade(self) -> v6::Item {
        let takes = self.takes.into_iter().map(|take| v6::Take {
            id: take.id,
            media: v6::recording(&take.recording),
            first_frame: take.first_frame,
            frames: take.frames,
            at: take.start,
            extra: v6::Extra::new(),
        });
        let (takes, extra) = (takes.collect(), v6::Extra::new());
        v6::Item::Audio { id: self.id, playing: self.playing, takes, extra }
    }
}

impl Groove {
    fn upgrade(self) -> v6::Item {
        let hits = self.pattern.hits.into_iter().map(|hit| v6::Hit {
            drum: hit.drum,
            at: hit.at,
            strength: hit.strength,
            extra: v6::Extra::new(),
        });
        let (hits, extra) = (hits.collect(), v6::Extra::new());
        let pattern = v6::Pattern { bars: self.pattern.bars, hits, extra };
        let extra = v6::Extra::new();
        v6::Item::Beat { id: self.id, at: self.start, bars: self.bars, pattern, extra }
    }
}
