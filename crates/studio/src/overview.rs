use std::collections::BTreeMap;

use bonebox_project::{AmpModel, Beats, Clip, Drum, Effect, EffectKind, Groove, KitName, Track};
use serde::Serialize;

use crate::session::Session;
use crate::written::version_of_pattern;
use crate::{Activity, Instrument, Tuning};

/// The open song for an AI. It's short, has the names that people see, and counts bars
/// from 1 like the window does.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Overview {
    /// The name of the song.
    pub song: String,
    /// What the song is doing.
    pub activity: Activity,
    /// Beats per minute.
    pub tempo: f64,
    /// How many bars have something in them.
    pub bars: u32,
    /// The bar where playing and recording start.
    pub playhead_bar: u32,
    /// The id of the track that the person works on.
    pub active_track: u32,
    /// Where each part of the song starts, like a verse. It goes on until the next marker.
    pub section_markers: Vec<SectionMarkerOverview>,
    /// The tracks from top to bottom.
    pub tracks: Vec<TrackOverview>,
}

/// The start of a part of the song.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SectionMarkerOverview {
    /// Its number, from 1 to 20.
    pub number: u8,
    /// What it's called.
    pub name: Option<String>,
    /// The bar where the part starts.
    pub bar: u32,
}

/// A track with its sound and what is on it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TrackOverview {
    /// The id for changes.
    pub id: u32,
    /// What it's called.
    pub name: String,
    /// What is played on it.
    pub instrument: Instrument,
    /// The loudness, from 0 to 10.
    pub volume: f64,
    /// The distortion, or how loud a voice goes in. From 0 to 10.
    pub gain: f64,
    /// Whether its recordings are silent.
    pub muted: bool,
    /// Whether only this track plays, together with others that have this on.
    pub solo: bool,
    /// How the strings are tuned, if it has some.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tuning: Option<Tuning>,
    /// The amp that it goes through.
    pub amp: AmpModel,
    /// The amps that it can use.
    pub amps: Vec<AmpModel>,
    /// What the sound goes through, in this order.
    pub effects: Vec<EffectOverview>,
    /// The places where something was recorded.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub clips: Vec<ClipOverview>,
    /// Whether it has notes that the app can play.
    pub has_notes: bool,
    /// How many lines are sung on it. `get_lyrics` shows them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sung_lines: Option<usize>,
    /// The sound of its notes, as a General MIDI number from 0 to 127. Drums have none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sound: Option<u8>,
    /// Only a drum track has this.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drums: Option<DrumsOverview>,
}

/// An effect of a track.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EffectOverview {
    /// The id for changes.
    pub id: u32,
    /// What it does.
    pub kind: EffectKind,
    /// What the window calls it. The amp has its model instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<&'static str>,
    /// Whether the sound goes through it.
    pub on: bool,
    /// From 0 to 10, by their names.
    pub knobs: BTreeMap<&'static str, f64>,
}

/// A place in the song with its takes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ClipOverview {
    /// The id for changes.
    pub id: u32,
    /// The bar where the take that plays starts.
    pub bar: u32,
    /// The id of the take that plays.
    pub playing: u32,
    /// The ids of all takes, oldest first.
    pub takes: Vec<u32>,
}

/// The drums of a track.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DrumsOverview {
    /// The kit that plays.
    pub kit: KitName,
    /// The places where drums play.
    pub patterns: Vec<PatternOverview>,
}

/// A beat that repeats for some bars.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PatternOverview {
    /// The id for changes.
    pub id: u32,
    /// The bar where it starts.
    pub bar: u32,
    /// How many bars it plays.
    pub bars: u32,
    /// How many bars the beat has before it repeats, 1 or 2.
    pub pattern_bars: u32,
    /// Changes whenever the beat does. An edit that replaces it has to name it.
    pub version: String,
    /// For each drum its hits as `[beat, strength]`. The first beat is 0.
    pub hits: BTreeMap<Drum, Vec<[f64; 2]>>,
}

pub(crate) fn of_track(session: &Session, track: &Track, amps: Vec<AmpModel>) -> TrackOverview {
    let settings = session.settings(track.id);
    TrackOverview {
        id: track.id,
        name: track.name.clone(),
        instrument: track.instrument,
        volume: rounded(settings.volume),
        gain: rounded(settings.gain),
        muted: settings.muted,
        solo: settings.solo,
        tuning: (!track.instrument.tunings().is_empty()).then_some(settings.tuning),
        amp: track.amp,
        amps,
        effects: track.effects.iter().map(of_effect).collect(),
        clips: track.clips.iter().map(of_clip).collect(),
        has_notes: !track.notes.is_empty(),
        sung_lines: Some(track.lyrics.lines.iter().filter(|line| line.is_sung()).count())
            .filter(|lines| *lines > 0),
        sound: track.drums.is_none().then(|| sound_of(track)),
        drums: track.drums.as_ref().map(|drums| DrumsOverview {
            kit: drums.kit,
            patterns: drums.grooves.iter().map(of_groove).collect(),
        }),
    }
}

pub(crate) fn sound_of(track: &Track) -> u8 {
    track.program.unwrap_or(track.instrument.program())
}

fn of_effect(effect: &Effect) -> EffectOverview {
    EffectOverview {
        id: effect.id,
        kind: effect.kind,
        name: name_of(effect.kind),
        on: effect.is_on,
        knobs: effect.named_knobs().map(|(name, value)| (name, rounded(value))).collect(),
    }
}

fn of_clip(clip: &Clip) -> ClipOverview {
    ClipOverview {
        id: clip.id,
        bar: clip.playing_take().map_or(1, |take| bar_of(take.start)),
        playing: clip.playing,
        takes: clip.takes.iter().map(|take| take.id).collect(),
    }
}

fn of_groove(groove: &Groove) -> PatternOverview {
    let mut hits: BTreeMap<Drum, Vec<[f64; 2]>> = BTreeMap::new();
    for hit in &groove.pattern.hits {
        let place = [with_decimals(hit.at.0, 3), with_decimals(hit.strength, 2)];
        hits.entry(hit.drum).or_default().push(place);
    }
    PatternOverview {
        id: groove.id,
        bar: bar_of(groove.start),
        bars: groove.bars,
        pattern_bars: groove.pattern.bars,
        version: version_of_pattern(&groove.pattern),
        hits,
    }
}

/// What the window calls an effect. `EffectKind` in `Effects.swift` has the same names.
pub(crate) fn name_of(kind: EffectKind) -> Option<&'static str> {
    Some(match kind {
        EffectKind::Gate => "Rest in Peace",
        EffectKind::Compressor => "Backbone",
        EffectKind::Overdrive => "Funny Bone",
        EffectKind::Distortion => "Skullcrusher",
        EffectKind::Amp => return None,
        EffectKind::Chorus => "Wishbone",
        EffectKind::Delay => "Phantom Limb",
        EffectKind::Reverb => "Catacomb",
    })
}

/// The bar as the window counts it, from 1.
pub(crate) fn bar_of(beats: Beats) -> u32 {
    crate::studio::bar_at(beats) + 1
}

fn rounded(value: f32) -> f64 {
    with_decimals(f64::from(value), 1)
}

pub(crate) fn with_decimals(value: f64, decimals: i32) -> f64 {
    let factor = 10_f64.powi(decimals);
    (value * factor).round() / factor
}
