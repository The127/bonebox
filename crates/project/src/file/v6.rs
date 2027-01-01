//! The format of today. See `docs/content/song-file.md` for the rules.
//!
//! - A new field gets `#[serde(default)]`, so that older files still open.
//! - A new kind of item or device is a new variant.
//! - If a song sounds wrong without something new, its name goes into `needs`.
//! - Every object has `extra`, so that nothing unknown gets lost.
//!
//! Only if none of that works, it's a new format. Then this file stays as it is and
//! gets a step to the next one, like `v5`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub(super) use super::leftovers::Extra;
use super::{FORMAT, Leftovers, Read, app_version};
use crate::{
    AmpModel, Beats, Clip, Drum, Drums, Effect, EffectKind, Groove, Instrument, KitName, LyricLine,
    Lyrics, Marker, Settings, Socket, Song, Tempo, Tuning,
};

const RECORDINGS: &str = "takes/";
const SAMPLES: &str = "samples/";
/// What this version can do beyond the format itself. Nothing yet.
const ABILITIES: [&str; 1] = [EFFECTS];
/// The song has effects, or an amp was removed or switched off.
const EFFECTS: &str = "effects";

#[derive(Debug, Deserialize, Serialize)]
pub(super) struct File {
    pub(super) format: u32,
    /// The version of the app that wrote it.
    #[serde(default)]
    pub(super) app: String,
    /// What an app has to be able to do to play this song right.
    #[serde(default)]
    pub(super) needs: Vec<String>,
    /// The highest id so far. An id is never used again.
    pub(super) last_id: u32,
    pub(super) tempo: Vec<Speed>,
    pub(super) meter: Vec<Meter>,
    /// Every sound file of the song, by its path in the folder.
    #[serde(default)]
    pub(super) media: BTreeMap<String, Media>,
    #[serde(default)]
    pub(super) sections: Vec<Section>,
    pub(super) tracks: Vec<Or<Track>>,
    #[serde(flatten)]
    pub(super) extra: Extra,
}

/// Something in a list that a newer version may have invented.
#[derive(Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub(super) enum Or<T> {
    Known(T),
    Unknown(Value),
}

/// The speed from a place on.
#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Speed {
    at: f64,
    bpm: f64,
    #[serde(flatten)]
    extra: Extra,
}

/// The time signature from a place on.
#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Meter {
    at: f64,
    beats: u32,
    unit: u32,
    #[serde(flatten)]
    extra: Extra,
}

#[derive(Debug, Default, Deserialize, Serialize)]
pub(super) struct Media {
    /// Frames per second.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) rate: Option<f64>,
    #[serde(flatten)]
    pub(super) extra: Extra,
}

#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Section {
    pub(super) number: u8,
    pub(super) at: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) name: Option<String>,
    #[serde(flatten)]
    pub(super) extra: Extra,
}

/// A line of the lyrics.
#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Line {
    text: String,
    /// Missing until somebody sets it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at: Option<f64>,
    /// The words that somebody put somewhere else than bonebox did.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    words: Vec<PlacedWord>,
    #[serde(flatten)]
    extra: Extra,
}

#[derive(Debug, Deserialize, Serialize)]
pub(super) struct PlacedWord {
    /// Its index in the line. The first word is 0, and has the place of the line.
    word: usize,
    at: f64,
    #[serde(flatten)]
    extra: Extra,
}

#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Track {
    pub(super) id: u32,
    pub(super) name: String,
    #[serde(rename = "for")]
    pub(super) instrument: Instrument,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) tuning: Option<Tuning>,
    /// Whether the app plays the notes where there is no recording.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) plays_notes: Option<bool>,
    /// Missing until somebody changed a setting, like the next one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) mixer: Option<Mixer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) input: Option<Input>,
    /// What makes the sound, in the order that it goes through.
    #[serde(default)]
    pub(super) chain: Vec<Or<Device>>,
    /// What is on the timeline.
    #[serde(default)]
    pub(super) items: Vec<Or<Item>>,
    /// What is sung on it, line by line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) lyrics: Vec<Line>,
    #[serde(flatten)]
    pub(super) extra: Extra,
}

#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Mixer {
    pub(super) volume: f32,
    pub(super) muted: bool,
    pub(super) solo: bool,
    #[serde(flatten)]
    pub(super) extra: Extra,
}

#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Input {
    pub(super) socket: Socket,
    pub(super) hear_yourself: bool,
    #[serde(flatten)]
    pub(super) extra: Extra,
}

/// The id of a device is unique in its track.
#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum Device {
    /// Plays notes with the sounds of macOS.
    GeneralMidi {
        id: String,
        program: u8,
        #[serde(flatten)]
        extra: Extra,
    },
    DrumKit {
        id: String,
        kit: KitName,
        /// Samples of your own, by the drum that they replace.
        #[serde(default)]
        own: BTreeMap<Drum, String>,
        #[serde(flatten)]
        extra: Extra,
    },
    /// If the sound of a model has to change, it gets a new name, and the old one stays.
    Amp {
        id: String,
        model: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gain: Option<f32>,
        #[serde(default = "yes", skip_serializing_if = "is_true")]
        on: bool,
        #[serde(default, skip_serializing_if = "Extra::is_empty")]
        knobs: Extra,
        #[serde(flatten)]
        extra: Extra,
    },
    /// A pedal. Like an amp, its model never changes its sound.
    Effect {
        id: String,
        model: String,
        #[serde(default = "yes", skip_serializing_if = "is_true")]
        on: bool,
        /// By their names, from 0 to 10.
        #[serde(default)]
        knobs: Extra,
        #[serde(flatten)]
        extra: Extra,
    },
}

fn yes() -> bool {
    true
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde wants it like this")]
fn is_true(value: &bool) -> bool {
    *value
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum Item {
    /// Everything that was tried at one place.
    Audio {
        id: u32,
        playing: u32,
        takes: Vec<Take>,
        #[serde(flatten)]
        extra: Extra,
    },
    Notes {
        notes: Vec<Note>,
        #[serde(flatten)]
        extra: Extra,
    },
    /// A pattern of drums that repeats.
    Beat {
        id: u32,
        at: f64,
        bars: u32,
        pattern: Pattern,
        #[serde(flatten)]
        extra: Extra,
    },
}

#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Take {
    pub(super) id: u32,
    pub(super) media: String,
    pub(super) first_frame: u64,
    pub(super) frames: u64,
    pub(super) at: f64,
    #[serde(flatten)]
    pub(super) extra: Extra,
}

#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Note {
    pub(super) pitch: u8,
    pub(super) at: f64,
    pub(super) length: f64,
    pub(super) strength: f64,
    #[serde(flatten)]
    pub(super) extra: Extra,
}

#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Pattern {
    pub(super) bars: u32,
    pub(super) hits: Vec<Hit>,
    #[serde(flatten)]
    pub(super) extra: Extra,
}

#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Hit {
    pub(super) drum: Drum,
    pub(super) at: f64,
    pub(super) strength: f64,
    #[serde(flatten)]
    pub(super) extra: Extra,
}

pub(super) fn recording(name: &str) -> String {
    format!("{RECORDINGS}{name}")
}

pub(super) fn sample(name: &str) -> String {
    format!("{SAMPLES}{name}")
}

/// The name of a file directly in this folder. A song from somebody else must not be
/// able to read other files.
fn name_in(folder: &str, path: &str) -> Option<String> {
    let name = path.strip_prefix(folder)?;
    let mut parts = Path::new(name).components();
    let is_plain = matches!(parts.next(), Some(Component::Normal(part)) if part == name);
    (is_plain && parts.next().is_none()).then(|| name.to_owned())
}

impl Speed {
    pub(super) fn constant(bpm: f64) -> Self {
        Self { at: 0.0, bpm, extra: Extra::new() }
    }
}

impl Meter {
    pub(super) fn four_four() -> Self {
        Self { at: 0.0, beats: 4, unit: 4, extra: Extra::new() }
    }
}

impl Device {
    pub(super) fn program(program: u8) -> Self {
        Self::GeneralMidi { id: "sound".to_owned(), program, extra: Extra::new() }
    }

    pub(super) fn kit(kit: KitName, own: BTreeMap<Drum, String>) -> Self {
        Self::DrumKit { id: "kit".to_owned(), kit, own, extra: Extra::new() }
    }

    pub(super) fn amp(instrument: Instrument, gain: Option<f32>) -> Self {
        let model = AmpModel::first(instrument).name().to_owned();
        Self::Amp {
            id: AMP_ID.to_owned(),
            model,
            gain,
            on: true,
            knobs: Extra::new(),
            extra: Extra::new(),
        }
    }
}

impl Item {
    pub(super) fn notes(notes: Vec<Note>) -> Self {
        Self::Notes { notes, extra: Extra::new() }
    }
}

const AMP_ID: &str = "amp";

/// The knobs of an effect by their names. Those that nobody touched are missing in an amp,
/// because most amps don't have them.
fn knobs_of(effect: &Effect) -> Extra {
    let is_untouched = *effect == Effect { is_on: effect.is_on, ..Effect::amp() };
    let knobs = effect.named_knobs().filter(|_| !is_untouched);
    knobs.map(|(name, value)| (name.to_owned(), Value::from(value))).collect()
}

/// Sets the knobs from a file. Returns those that this version doesn't know.
fn turn_knobs(effect: &mut Effect, knobs: Extra) -> Extra {
    let mut unknown = Extra::new();
    for (name, value) in knobs {
        match (effect.knob_mut(&name), value.as_f64()) {
            #[expect(clippy::cast_possible_truncation, reason = "from 0 to 10")]
            (Some(knob), Some(value)) => *knob = (value as f32).clamp(0.0, 10.0),
            _ => drop(unknown.insert(name, value)),
        }
    }
    unknown
}

/// Whether a chain is more than the amp that every track had before there were effects.
fn needs_effects(track: &crate::Track) -> bool {
    !matches!(&track.effects[..], [Effect { id: Effect::AMP, is_on: true, .. }])
}

/// Two notes are the same one if they start at the same time.
fn note_place(track: u32, pitch: u8, at: f64) -> String {
    format!("track/{track}/note/{pitch}/{at}")
}

/// A chorus has the same lines again, so the text alone isn't enough.
fn line_place(track: u32, index: usize, text: &str) -> String {
    format!("track/{track}/lyrics/{index}/{text}")
}

fn hit_place(beat: u32, drum: Drum, at: f64) -> String {
    format!("beat/{beat}/{drum:?}/{at}")
}

/// Takes a file apart into what this version knows and the rest.
#[derive(Default)]
struct Opening {
    leftovers: Leftovers,
    is_locked: bool,
    last_id: u32,
    /// Whether a track without an amp is meant like that.
    knows_effects: bool,
}

impl File {
    /// Returns `None` if there is no track that this version knows.
    pub(super) fn open(self, format: u32) -> Option<Read> {
        let mut opening = Opening { last_id: self.last_id, ..Opening::default() };
        opening.knows_effects = self.needs.iter().any(|need| need == EFFECTS);
        opening.is_locked = self.needs.iter().any(|need| !ABILITIES.contains(&need.as_str()));

        // This version only has one speed and four beats in a bar.
        let is_steady = matches!(&self.tempo[..], [speed] if speed.at == 0.0);
        let is_four_four = matches!(&self.meter[..], [Meter { at: 0.0, beats: 4, unit: 4, .. }]);
        opening.is_locked |= !is_steady || !is_four_four;
        let tempo = Tempo(self.tempo.first()?.bpm);

        let mut markers = Vec::new();
        for Section { number, at, name, extra } in self.sections {
            opening.leftovers.keep_fields(format!("section/{number}"), extra);
            markers.push(Marker { number, start: Beats(at), name });
        }

        let (mut tracks, mut settings) = (Vec::new(), BTreeMap::new());
        for (index, track) in self.tracks.into_iter().enumerate() {
            match track {
                Or::Known(track) => {
                    let (track, own_settings) = opening.track(track);
                    settings.extend(own_settings.map(|settings| (track.id, settings)));
                    tracks.push(track);
                }
                Or::Unknown(track) => opening.leftovers.keep_thing("tracks", index, track),
            }
        }
        if tracks.is_empty() {
            return None;
        }

        let used: BTreeSet<String> = tracks
            .iter()
            .flat_map(|track| &track.clips)
            .flat_map(|clip| &clip.takes)
            .map(|take| recording(&take.recording))
            .collect();
        let rates: Vec<f64> = used.iter().filter_map(|path| self.media.get(path)?.rate).collect();
        let sample_rate = rates.first().copied();
        opening.is_locked |= rates.iter().any(|rate| Some(*rate) != sample_rate);
        for (path, media) in self.media {
            opening.leftovers.keep_fields(format!("media/{path}"), media.extra);
        }

        for (place, extra) in [
            ("file", self.extra),
            ("tempo", self.tempo.into_iter().next().map_or_default(|speed| speed.extra)),
            ("meter", self.meter.into_iter().next().map_or_default(|meter| meter.extra)),
        ] {
            opening.leftovers.keep_fields(place.to_owned(), extra);
        }
        let song = Song::from_parts(tempo, sample_rate, tracks, markers, opening.last_id);
        let Opening { leftovers, is_locked, .. } = opening;
        Some(Read { format, song, settings, leftovers, is_locked })
    }

    pub(super) fn new(
        song: &Song,
        settings: &BTreeMap<u32, Settings>,
        leftovers: &Leftovers,
    ) -> Self {
        let needs = song.tracks.iter().any(needs_effects).then_some(EFFECTS);
        let mut media = BTreeMap::new();
        for track in &song.tracks {
            for take in track.clips.iter().flat_map(|clip| &clip.takes) {
                media.insert(recording(&take.recording), song.sample_rate);
            }
            for file in track.drums.iter().flat_map(|drums| drums.own.values()) {
                media.insert(sample(file), None);
            }
        }
        let media = media.into_iter().map(|(path, rate)| {
            let extra = leftovers.fields(&format!("media/{path}"));
            (path, Media { rate, extra })
        });
        let sections = song.markers.iter().map(|marker| Section {
            number: marker.number,
            at: marker.start.0,
            name: marker.name.clone(),
            extra: leftovers.fields(&format!("section/{}", marker.number)),
        });
        let tracks = song.tracks.iter();
        let tracks =
            tracks.map(|track| Or::Known(Track::new(track, settings.get(&track.id), leftovers)));
        let mut tracks = tracks.collect();
        leftovers.put_back("tracks", &mut tracks, Or::Unknown);
        Self {
            format: FORMAT,
            app: app_version().to_owned(),
            needs: needs.map(str::to_owned).into_iter().collect(),
            last_id: song.last_id(),
            tempo: vec![Speed {
                extra: leftovers.fields("tempo"),
                ..Speed::constant(song.tempo.0)
            }],
            meter: vec![Meter { extra: leftovers.fields("meter"), ..Meter::four_four() }],
            media: media.collect(),
            sections: sections.collect(),
            tracks,
            extra: leftovers.fields("file"),
        }
    }
}

/// What the chain of a track says.
struct Sound {
    drums: Option<Drums>,
    program: Option<u8>,
    gain: Option<f32>,
    amp: AmpModel,
    effects: Vec<Effect>,
}

impl Opening {
    fn uses(&mut self, id: u32) -> u32 {
        self.last_id = self.last_id.max(id);
        id
    }

    fn track(&mut self, track: Track) -> (crate::Track, Option<Settings>) {
        let id = self.uses(track.id);
        let place = |part: &str| format!("track/{id}/{part}");
        self.leftovers.keep_fields(place(""), track.extra);

        let Sound { mut drums, program, gain, amp, effects } =
            self.sound(id, track.instrument, track.chain);

        let (mut clips, mut notes, mut parts) = (Vec::new(), Vec::new(), 0);
        for (index, item) in track.items.into_iter().enumerate() {
            match item {
                Or::Known(Item::Audio { id, playing, takes, extra }) => {
                    self.leftovers.keep_fields(format!("audio/{id}"), extra);
                    let takes = takes.into_iter().filter_map(|take| self.take(take)).collect();
                    clips.push(Clip { id: self.uses(id), takes, playing });
                }
                Or::Known(Item::Notes { notes: more, extra }) => {
                    parts += 1;
                    self.leftovers.keep_fields(place("notes"), extra);
                    for Note { pitch, at, length, strength, extra } in more {
                        self.leftovers.keep_fields(note_place(id, pitch, at), extra);
                        let (at, length) = (Beats(at), Beats(length));
                        notes.push(crate::Note { pitch, at, length, strength });
                    }
                }
                Or::Known(Item::Beat { id, at, bars, pattern, extra }) => {
                    self.leftovers.keep_fields(format!("beat/{id}"), extra);
                    self.leftovers.keep_fields(format!("beat/{id}/pattern"), pattern.extra);
                    let hits = pattern.hits.into_iter().map(|hit| {
                        let place = hit_place(id, hit.drum, hit.at);
                        self.leftovers.keep_fields(place, hit.extra);
                        crate::Hit { drum: hit.drum, at: Beats(hit.at), strength: hit.strength }
                    });
                    let pattern = crate::Pattern { bars: pattern.bars, hits: hits.collect() };
                    let groove = Groove { id: self.uses(id), start: Beats(at), bars, pattern };
                    drums.get_or_insert_default().grooves.push(groove);
                }
                Or::Unknown(item) => self.leftovers.keep_thing(&place("items"), index, item),
            }
        }
        // This version would write them as a single one.
        self.is_locked |= parts > 1;

        let settings = track.mixer.map(|mixer| {
            self.leftovers.keep_fields(place("mixer"), mixer.extra);
            let first = Settings::for_instrument(track.instrument, Socket::One);
            let input = track.input.map(|input| {
                self.leftovers.keep_fields(place("input"), input.extra);
                (input.socket, input.hear_yourself)
            });
            let (input, hear_yourself) = input.unwrap_or((first.input, first.monitoring));
            Settings {
                gain: gain.unwrap_or(first.gain),
                volume: mixer.volume,
                input,
                monitoring: hear_yourself,
                muted: mixer.muted,
                solo: mixer.solo,
                tuning: track.tuning.unwrap_or_default(),
                midi_playback: track.plays_notes.unwrap_or(first.midi_playback),
            }
        });
        let mut lines = Vec::new();
        for (index, Line { text, at, words, extra }) in track.lyrics.into_iter().enumerate() {
            let place = line_place(track.id, index, &text);
            let mut line = LyricLine { at: at.map(Beats), ..LyricLine::new(&text) };
            for PlacedWord { word, at, extra } in words {
                self.leftovers.keep_fields(format!("{place}/{word}"), extra);
                line.words.insert(word, Beats(at));
            }
            self.leftovers.keep_fields(place, extra);
            lines.push(line);
        }

        let track = crate::Track {
            id,
            name: track.name,
            instrument: track.instrument,
            amp,
            effects,
            clips,
            notes: notes.into(),
            program,
            drums,
            lyrics: Lyrics { lines },
        };
        (track, settings)
    }

    fn sound(&mut self, id: u32, instrument: Instrument, chain: Vec<Or<Device>>) -> Sound {
        let place = |part: &str| format!("track/{id}/{part}");
        let mut drums = (instrument == Instrument::Drums).then(Drums::default);
        let (mut program, mut gain) = (None, None);
        let mut amp = AmpModel::first(instrument);
        let mut effects = Vec::new();
        for (index, device) in chain.into_iter().enumerate() {
            match device {
                Or::Known(Device::GeneralMidi { program: number, extra, .. }) => {
                    program = Some(number);
                    self.leftovers.keep_fields(place("sound"), extra);
                }
                Or::Known(Device::DrumKit { kit, own, extra, .. }) => {
                    let drums = drums.get_or_insert_default();
                    drums.kit = kit;
                    for (drum, path) in own {
                        match name_in(SAMPLES, &path) {
                            Some(name) => drop(drums.own.insert(drum, name)),
                            None => self.is_locked = true,
                        }
                    }
                    self.leftovers.keep_fields(place("kit"), extra);
                }
                Or::Known(Device::Effect { id, model, on, knobs, extra }) => {
                    let (Ok(id), Some(kind)) = (id.parse(), EffectKind::of_model(&model)) else {
                        self.is_locked = true;
                        continue;
                    };
                    let mut effect = Effect { is_on: on, ..Effect::new(self.uses(id), kind) };
                    let unknown = turn_knobs(&mut effect, knobs);
                    self.leftovers.keep_fields(place(&format!("effect/{id}/knobs")), unknown);
                    self.leftovers.keep_fields(place(&format!("effect/{id}")), extra);
                    effects.push(effect);
                }
                Or::Known(Device::Amp { model: name, gain: value, on, knobs, extra, .. }) => {
                    let mut effect = Effect { is_on: on, ..Effect::amp() };
                    let unknown = turn_knobs(&mut effect, knobs);
                    self.leftovers.keep_fields(place("amp/knobs"), unknown);
                    effects.push(effect);
                    gain = value;
                    match AmpModel::named(&name, instrument) {
                        Some(model) => amp = model,
                        None => self.is_locked = true,
                    }
                    self.leftovers.keep_fields(place("amp"), extra);
                }
                Or::Unknown(device) => {
                    self.leftovers.keep_thing(&place("chain"), index, device);
                }
            }
        }

        if effects.is_empty() && !self.knows_effects {
            effects.push(Effect::amp());
        }
        Sound { drums, program, gain, amp, effects }
    }

    fn take(&mut self, take: Take) -> Option<crate::Take> {
        let Some(recording) = name_in(RECORDINGS, &take.media) else {
            self.is_locked = true;
            return None;
        };
        self.leftovers.keep_fields(format!("take/{}", take.id), take.extra);
        Some(crate::Take {
            id: self.uses(take.id),
            recording,
            first_frame: take.first_frame,
            frames: take.frames,
            start: Beats(take.at),
        })
    }
}

impl Track {
    fn new(track: &crate::Track, settings: Option<&Settings>, leftovers: &Leftovers) -> Self {
        let id = track.id;
        let fields = |part: &str| leftovers.fields(&format!("track/{id}/{part}"));

        let mut chain = Vec::new();
        if let Some(program) = track.program {
            chain.push(Device::GeneralMidi { id: "sound".into(), program, extra: fields("sound") });
        }
        if let Some(Drums { kit, own, .. }) = &track.drums {
            let own = own.iter().map(|(drum, file)| (*drum, sample(file))).collect();
            chain.push(Device::DrumKit { id: "kit".into(), kit: *kit, own, extra: fields("kit") });
        }
        chain.extend(track.effects.iter().map(|effect| {
            let mut knobs = knobs_of(effect);
            if effect.kind == EffectKind::Amp {
                knobs.extend(fields("amp/knobs"));
                return Device::Amp {
                    id: AMP_ID.into(),
                    model: track.amp.name().to_owned(),
                    gain: settings.map(|settings| settings.gain),
                    on: effect.is_on,
                    knobs,
                    extra: fields("amp"),
                };
            }
            knobs.extend(fields(&format!("effect/{}/knobs", effect.id)));
            Device::Effect {
                id: effect.id.to_string(),
                model: effect.kind.model().to_owned(),
                on: effect.is_on,
                knobs,
                extra: fields(&format!("effect/{}", effect.id)),
            }
        }));
        let mut chain = chain.into_iter().map(Or::Known).collect();
        leftovers.put_back(&format!("track/{id}/chain"), &mut chain, Or::Unknown);

        let clips = track.clips.iter().map(|clip| Item::Audio {
            id: clip.id,
            playing: clip.playing,
            takes: clip.takes.iter().map(|take| Take::new(take, leftovers)).collect(),
            extra: leftovers.fields(&format!("audio/{}", clip.id)),
        });
        let notes = (!track.notes.is_empty()).then(|| Item::Notes {
            notes: track.notes.iter().map(|note| Note::new(id, note, leftovers)).collect(),
            extra: fields("notes"),
        });
        let grooves = track.drums.iter().flat_map(|drums| &drums.grooves);
        let grooves = grooves.map(|groove| Item::beat(groove, leftovers));
        let mut items = clips.chain(notes).chain(grooves).map(Or::Known).collect();
        leftovers.put_back(&format!("track/{id}/items"), &mut items, Or::Unknown);

        let lyrics = track.lyrics.lines.iter().enumerate().map(|(index, line)| {
            let place = line_place(id, index, &line.text);
            let words = line.words.iter().map(|(&word, at)| PlacedWord {
                word,
                at: at.0,
                extra: leftovers.fields(&format!("{place}/{word}")),
            });
            Line {
                text: line.text.clone(),
                at: line.at.map(|at| at.0),
                words: words.collect(),
                extra: leftovers.fields(&place),
            }
        });
        Self {
            id,
            name: track.name.clone(),
            instrument: track.instrument,
            tuning: settings.map(|settings| settings.tuning),
            plays_notes: settings.map(|settings| settings.midi_playback),
            mixer: settings.map(|settings| Mixer {
                volume: settings.volume,
                muted: settings.muted,
                solo: settings.solo,
                extra: fields("mixer"),
            }),
            input: settings.map(|settings| Input {
                socket: settings.input,
                hear_yourself: settings.monitoring,
                extra: fields("input"),
            }),
            chain,
            lyrics: lyrics.collect(),
            items,
            extra: fields(""),
        }
    }
}

impl Take {
    fn new(take: &crate::Take, leftovers: &Leftovers) -> Self {
        Self {
            id: take.id,
            media: recording(&take.recording),
            first_frame: take.first_frame,
            frames: take.frames,
            at: take.start.0,
            extra: leftovers.fields(&format!("take/{}", take.id)),
        }
    }
}

impl Note {
    fn new(track: u32, note: &crate::Note, leftovers: &Leftovers) -> Self {
        Self {
            pitch: note.pitch,
            at: note.at.0,
            length: note.length.0,
            strength: note.strength,
            extra: leftovers.fields(&note_place(track, note.pitch, note.at.0)),
        }
    }
}

impl Item {
    fn beat(groove: &Groove, leftovers: &Leftovers) -> Self {
        let id = groove.id;
        let hits = groove.pattern.hits.iter().map(|hit| Hit {
            drum: hit.drum,
            at: hit.at.0,
            strength: hit.strength,
            extra: leftovers.fields(&hit_place(id, hit.drum, hit.at.0)),
        });
        Self::Beat {
            id,
            at: groove.start.0,
            bars: groove.bars,
            pattern: Pattern {
                bars: groove.pattern.bars,
                hits: hits.collect(),
                extra: leftovers.fields(&format!("beat/{id}/pattern")),
            },
            extra: leftovers.fields(&format!("beat/{id}")),
        }
    }
}
