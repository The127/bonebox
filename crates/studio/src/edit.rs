use std::collections::BTreeMap;
use std::fmt::Display;
use std::ops::Range;

use bonebox_drums::Style;
use bonebox_project::{
    AmpModel, Beats, Drum, Effect, EffectKind, Groove, Hit, KitName, Marker, Note, Pattern,
    Settings, Song, Tempo, Track, Tuning,
};
use serde::{Deserialize, Serialize};

use crate::overview::{bar_of, name_of, sound_of};
use crate::session::{Session, end_of_song};
use crate::studio::{
    MOST_BONESHAKERS, MOST_EFFECTS, bar_at, bar_start, in_bars, in_pattern, in_pattern_bars,
    in_range, in_tempo_range, missing_marker, no_such_effect, no_such_pattern, no_such_track,
    singer, uses_boneshaker, with_new_track,
};
use crate::written::{notes_in, to_lyrics, version_of, version_of_lyrics, version_of_pattern};
use crate::{Instrument, Refused, WrittenBeat, WrittenLyric, WrittenNote};

/// Values are shown with one decimal, so `from` can be this far off.
const ROUNDING: f64 = 0.051;
/// How far one edit can turn up the volume or the gain. Somebody may wear headphones.
const MOST_LOUDER: f32 = 2.0;
const MOST_SEMITONES: i8 = 24;
/// The app keeps the sound of a whole drum track in memory, so a song can't be endless.
pub(crate) const LAST_BAR: u32 = 500;

/// One part of an edit. `from` is the value that the AI saw. If somebody turned the knob
/// since then, the edit is refused and their value stays.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "change", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    /// Sets the loudness of a track.
    SetVolume {
        /// The id of the track.
        track: u32,
        /// The value now.
        from: f32,
        /// The new value, from 0, which is silent, to 10.
        to: f32,
    },
    /// Sets the distortion of a track, or how loud a voice goes in.
    SetGain {
        /// The id of the track.
        track: u32,
        /// The value now.
        from: f32,
        /// The new value, from 0, which is clean, to 10.
        to: f32,
    },
    /// Turns a knob of an effect.
    SetKnob {
        /// The id of the track.
        track: u32,
        /// The id of the effect. The amp has 0.
        effect: u32,
        /// The name of the knob, like "mix".
        knob: String,
        /// The value now.
        from: f32,
        /// The new value, from 0 to 10.
        to: f32,
    },
    /// Switches an effect on or off.
    SetEffectOn {
        /// The id of the track.
        track: u32,
        /// The id of the effect. The amp has 0.
        effect: u32,
        /// Whether the sound goes through it.
        on: bool,
    },
    /// Adds an effect to a track, at its usual place in the chain.
    AddEffect {
        /// The id of the track.
        track: u32,
        /// What it does. A track has only one amp.
        kind: EffectKind,
        /// Knobs that shouldn't start at their usual value, by their names.
        #[serde(default)]
        knobs: BTreeMap<String, f32>,
    },
    /// Takes an effect out of a track, or its amp.
    RemoveEffect {
        /// The id of the track.
        track: u32,
        /// The id of the effect. The amp has 0.
        effect: u32,
    },
    /// Moves an effect to another place in the chain.
    MoveEffect {
        /// The id of the track.
        track: u32,
        /// The id of the effect. The amp has 0.
        effect: u32,
        /// Its new place, counted from 0.
        to: usize,
    },
    /// Lets a track use another amp.
    SetAmp {
        /// The id of the track.
        track: u32,
        /// The amp now.
        from: AmpModel,
        /// One of the amps that the track can use.
        to: AmpModel,
    },
    /// Silences the recordings of a track.
    SetMuted {
        /// The id of the track.
        track: u32,
        /// Whether they are silent.
        on: bool,
    },
    /// Lets only this track play, together with others that have this on.
    SetSolo {
        /// The id of the track.
        track: u32,
        /// Whether it's on.
        on: bool,
    },
    /// Sets one hit in the beat of a drum pattern.
    SetHit {
        /// The id of the pattern.
        pattern: u32,
        /// What is hit.
        drum: Drum,
        /// When, in beats from the start of the pattern. The first beat is 0, and a 16th is
        /// 0.25.
        beat: f64,
        /// The strength now, or 0 if there is no hit.
        from: f64,
        /// The new strength, up to 1. Soft is 0.3, normal 0.7. 0 takes the hit out.
        to: f64,
    },
    /// Replaces the whole beat of a drum pattern. That's easier than many single hits.
    WritePattern {
        /// The id of the pattern.
        pattern: u32,
        /// The `version` of the pattern that `get_song` showed.
        from: String,
        /// The new beat.
        beat: WrittenBeat,
    },
    /// Adds a pattern to a drum track. It gets shorter if there is less room.
    AddPattern {
        /// The id of the track.
        track: u32,
        /// The bar where it starts. The first bar is 1.
        bar: u32,
        /// How many bars it plays, from 1 to 256.
        bars: u32,
        /// A beat that comes with the app. It needs this or `beat`.
        #[serde(default)]
        style: Option<Style>,
        /// A beat of your own.
        #[serde(default)]
        beat: Option<WrittenBeat>,
    },
    /// Sets how many bars a drum pattern plays.
    SetBars {
        /// The id of the pattern.
        pattern: u32,
        /// The value now.
        from: u32,
        /// The new value, from 1 to 256.
        to: u32,
    },
    /// Sets how many bars the beat of a pattern has before it repeats.
    SetPatternBars {
        /// The id of the pattern.
        pattern: u32,
        /// The value now.
        from: u32,
        /// 1 or 2. A second bar starts as a copy of the first.
        to: u32,
    },
    /// Chooses the drum kit of a track.
    SetKit {
        /// The id of the track.
        track: u32,
        /// The kit now.
        from: KitName,
        /// The new kit.
        to: KitName,
    },
    /// Lets another take of a clip play.
    ChooseTake {
        /// The id of the clip.
        clip: u32,
        /// The id of the take that plays now.
        from: u32,
        /// The id of the take that should play.
        to: u32,
    },
    /// Takes a clip or a drum pattern out of the song. Recordings stay on disk.
    RemoveClip {
        /// The id of the clip or the pattern.
        clip: u32,
    },
    /// Sets a section marker at a bar. The section goes on until the next marker.
    AddSectionMarker {
        /// The bar where it starts. The first bar is 1.
        bar: u32,
        /// What it's called, like "Chorus".
        #[serde(default)]
        name: Option<String>,
    },
    /// Takes only a section marker away, so that the section before goes on. Everything that
    /// is played there stays.
    RemoveSectionMarker {
        /// Its number, from 1 to 20.
        number: u8,
        /// The bar where it starts now.
        bar: u32,
    },
    /// Names a section marker.
    NameSectionMarker {
        /// Its number, from 1 to 20.
        number: u8,
        /// The name now, if it has one.
        from: Option<String>,
        /// The new name. An empty one takes the old one away.
        to: String,
    },
    /// Replaces the MIDI notes that start in some bars. The app plays them where the track has
    /// no recording. Drum tracks have patterns instead.
    WriteNotes {
        /// The id of the track.
        track: u32,
        /// The first bar. The first bar of the song is 1.
        bar: u32,
        /// How many bars.
        bars: u32,
        /// The `version` that `get_notes` showed for exactly these bars. It can only be left
        /// out if there are no notes yet.
        #[serde(default)]
        from: Option<String>,
        /// The new notes. None at all leaves the bars empty.
        notes: Vec<WrittenNote>,
    },
    /// Adds a track below the others. Drums start with a rock beat under the
    /// whole song, so add them after the notes of the same edit.
    AddTrack {
        /// What is played on it. For anything that isn't a guitar, a bass, a violin or a
        /// voice, take keys and choose a sound.
        instrument: Instrument,
        /// What it's called. Without this it's named after the instrument.
        #[serde(default)]
        name: Option<String>,
        /// The sound of its notes, as a General MIDI number from 0 to 127.
        #[serde(default)]
        sound: Option<u8>,
        /// The loudness, from 0 to 7. Without this it's 5, which is a lot for a background.
        #[serde(default)]
        volume: Option<f32>,
        /// The bar from which the beats of `notes` are counted. The first bar is 1.
        #[serde(default = "first_bar")]
        bar: u32,
        /// The MIDI notes that it starts with.
        #[serde(default)]
        notes: Vec<WrittenNote>,
        /// Its amp. Without this it gets the usual one.
        #[serde(default)]
        amp: Option<AmpModel>,
        /// The effects that it starts with, at their usual places in the chain.
        #[serde(default)]
        effects: Vec<NewEffect>,
        /// Its drum kit. Only drums have one.
        #[serde(default)]
        kit: Option<KitName>,
        /// The lyrics that a voice sings. Headings with the names of sections find their bars.
        #[serde(default)]
        lyrics: Vec<WrittenLyric>,
        /// Its drum patterns, instead of the rock beat. Only drums have some.
        #[serde(default)]
        patterns: Vec<NewPattern>,
    },
    /// Gives a track another name. It gets a number if another track has that name.
    RenameTrack {
        /// The id of the track.
        track: u32,
        /// The name now.
        from: String,
        /// The new name.
        to: String,
    },
    /// Takes a track with everything on it out of the song. Its recordings stay on disk.
    RemoveTrack {
        /// The id of the track.
        track: u32,
        /// Its name, so that it's surely the right one.
        name: String,
    },
    /// Sets how the strings of a guitar or a bass are tuned. The tab changes, but not the notes.
    SetTuning {
        /// The id of the track.
        track: u32,
        /// The tuning now.
        from: Tuning,
        /// The new tuning.
        to: Tuning,
    },
    /// Chooses the sound of the MIDI notes of a track.
    SetSound {
        /// The id of the track.
        track: u32,
        /// The sound now.
        from: u8,
        /// A General MIDI number from 0 to 127. 0 is a piano, 19 a church organ, 52 a choir.
        to: u8,
    },
    /// Copies the MIDI notes and drum patterns of some bars to another place, like for a second
    /// chorus. Recordings aren't copied. The new bars have to be empty on these tracks. The
    /// copy is on its own, so a later change to one doesn't change the other.
    CopyBars {
        /// The ids of the tracks. For a whole section, take all that have notes or patterns.
        tracks: Vec<u32>,
        /// The first bar to copy. The first bar of the song is 1.
        bar: u32,
        /// How many bars.
        bars: u32,
        /// The bar where the copy starts.
        to: u32,
    },
    /// Moves the MIDI notes that start in some bars up or down, like for a key change. Drums
    /// and recordings have no MIDI notes, so they stay as they are.
    TransposeNotes {
        /// The id of the track.
        track: u32,
        /// The first bar. The first bar of the song is 1.
        bar: u32,
        /// How many bars.
        bars: u32,
        /// How far, from -24 to 24. Negative is down, and 12 is an octave.
        semitones: i8,
    },
    /// Replaces the lyrics of a voice track, with the places where the lines start.
    WriteLyrics {
        /// The id of the track.
        track: u32,
        /// The `version` that `get_lyrics` showed.
        from: String,
        /// All lines from top to bottom, also those that stay the same.
        lines: Vec<WrittenLyric>,
    },
    /// Sets the speed of the song. Recordings aren't stretched.
    SetTempo {
        /// The value now.
        from: f64,
        /// The new value in beats per minute, from 40 to 240.
        to: f64,
    },
}

fn first_bar() -> u32 {
    1
}

/// An effect that a new track starts with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct NewEffect {
    /// What it does. The track has its amp already.
    pub kind: EffectKind,
    /// Knobs that shouldn't start at their usual value, by their names.
    #[serde(default)]
    pub knobs: BTreeMap<String, f32>,
}

/// A drum pattern that a new track starts with. It needs a `style` or a `beat`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct NewPattern {
    /// The bar where it starts. The first bar is 1.
    pub bar: u32,
    /// How many bars it plays, from 1 to 256.
    pub bars: u32,
    /// A beat that comes with the app.
    #[serde(default)]
    pub style: Option<Style>,
    /// A beat of your own.
    #[serde(default)]
    pub beat: Option<WrittenBeat>,
}

impl NewPattern {
    fn pattern(&self) -> Result<Pattern, Refused> {
        match (self.style, &self.beat) {
            (Some(style), None) => Ok(style.pattern()),
            (None, Some(beat)) => beat.to_pattern(),
            _ => Err(Refused::because("A new pattern needs either a style or a beat.")),
        }
    }
}

/// A copy of the song that takes the changes, so that the song itself gets all or none.
pub(crate) struct Draft {
    pub(crate) song: Song,
    pub(crate) settings: BTreeMap<u32, Settings>,
}

/// What the changes are about, for the person at the window.
pub(crate) fn describe(song: &Song, changes: &[Change]) -> String {
    if let ([Change::AddTrack { .. }], Some(added)) = (changes, song.tracks.last()) {
        return format!("AI added the track {}.", added.name);
    }
    let mut things: Vec<String> = Vec::new();
    for change in changes {
        let thing = change.thing(song);
        if !things.contains(&thing) {
            things.push(thing);
        }
    }
    match things.as_slice() {
        [one] => format!("AI changed {one}."),
        [one, other] => format!("AI changed {one} and {other}."),
        _ => format!("AI made {} changes.", changes.len()),
    }
}

impl Change {
    /// The tracks whose notes it changes. An overview doesn't show the notes.
    #[must_use]
    pub fn tracks_with_new_notes(&self) -> Vec<u32> {
        match self {
            Self::TransposeNotes { track, .. } | Self::WriteNotes { track, .. } => vec![*track],
            Self::CopyBars { tracks, .. } => tracks.clone(),
            _ => Vec::new(),
        }
    }

    /// The song is the one after the changes, except for what they took out.
    fn thing(&self, song: &Song) -> String {
        let on = |what: &str, track: u32| match song.track(track) {
            Some(track) => format!("{what} on {}", track.name),
            None => what.to_owned(),
        };
        let effect = |track: u32, effect: u32| {
            let effects = song.track(track).map_or(&[][..], |track| &track.effects);
            let kind = effects.iter().find(|other| other.id == effect).map(|effect| effect.kind);
            on(kind.map_or("the effects", effect_name), track)
        };
        match *self {
            Self::SetVolume { track, .. } => on("Volume", track),
            Self::SetGain { track, .. } => {
                let amp = song.track(track).map(|track| track.amp);
                let is_clean = matches!(amp, Some(AmpModel::Clean1 | AmpModel::Drums1));
                on(if is_clean { "Gain" } else { "Distortion" }, track)
            }
            Self::SetKnob { track, effect: id, .. }
            | Self::SetEffectOn { track, effect: id, .. }
            | Self::MoveEffect { track, effect: id, .. } => effect(track, id),
            Self::AddEffect { track, kind, .. } => on(effect_name(kind), track),
            Self::RemoveEffect { track, .. } => on("the effects", track),
            Self::SetAmp { track, .. } => on("the amp", track),
            Self::SetMuted { track, .. } => on("Mute", track),
            Self::SetSolo { track, .. } => on("Solo", track),
            Self::SetHit { .. }
            | Self::WritePattern { .. }
            | Self::AddPattern { .. }
            | Self::SetBars { .. }
            | Self::SetPatternBars { .. } => "the drum patterns".to_owned(),
            Self::SetKit { track, .. } => on("the kit", track),
            Self::ChooseTake { .. } => "which take plays".to_owned(),
            Self::RemoveClip { .. } => "the clips".to_owned(),
            Self::AddSectionMarker { .. }
            | Self::RemoveSectionMarker { .. }
            | Self::NameSectionMarker { .. } => "the sections".to_owned(),
            Self::TransposeNotes { track, .. } | Self::WriteNotes { track, .. } => {
                on("the MIDI notes", track)
            }
            Self::CopyBars { bars: 1, to, .. } => format!("bar {to}"),
            Self::CopyBars { bars, to, .. } => {
                format!("bars {to} to {}", to.saturating_add(bars).saturating_sub(1))
            }
            Self::AddTrack { .. } | Self::RemoveTrack { .. } => "the tracks".to_owned(),
            Self::RenameTrack { track, .. } => on("the name", track),
            Self::SetTuning { track, .. } => on("the tuning", track),
            Self::SetSound { track, .. } => on("the sound of the notes", track),
            Self::WriteLyrics { track, .. } => on("the lyrics", track),
            Self::SetTempo { .. } => "the tempo".to_owned(),
        }
    }
}

fn effect_name(kind: EffectKind) -> &'static str {
    name_of(kind).unwrap_or("the amp")
}

impl Draft {
    /// The open song with all changes, or the reason why one of them isn't possible.
    pub(crate) fn new(session: &Session, changes: &[Change]) -> Result<Self, Refused> {
        let song = Song::clone(session.song());
        let boneshakers = count_boneshakers(&song);
        let settings = session.all_settings();
        let mut draft = Self { song, settings: settings.clone() };
        for (index, change) in changes.iter().enumerate() {
            draft.apply(session, change).map_err(|refused| {
                Refused::because(format!("Change {}: {refused} Nothing was changed.", index + 1))
            })?;
        }
        draft.stays_gentle(&settings)?;
        // An edit can move a Boneshaker from one track to another, so only the end counts.
        let wanted = count_boneshakers(&draft.song);
        if wanted > MOST_BONESHAKERS && wanted > boneshakers {
            return Err(Refused::because(format!(
                "Only {MOST_BONESHAKERS} tracks can use the Boneshaker at once. \
                 Nothing was changed."
            )));
        }
        Ok(draft)
    }

    fn stays_gentle(&self, before: &BTreeMap<u32, Settings>) -> Result<(), Refused> {
        for (track, now) in &self.settings {
            if let Some(before) = before.get(track) {
                stays_near(before.volume, now.volume)?;
                stays_near(before.gain, now.gain)?;
            }
        }
        Ok(())
    }

    #[expect(clippy::too_many_lines, reason = "it's a list of all changes")]
    fn apply(&mut self, session: &Session, change: &Change) -> Result<(), Refused> {
        match *change {
            Change::SetVolume { track, from, to } => {
                let settings = self.settings_of(track)?;
                still("The volume", settings.volume, from)?;
                settings.volume = in_range("Volume", to)?;
            }
            Change::SetGain { track, from, to } => {
                let settings = self.settings_of(track)?;
                still("The gain", settings.gain, from)?;
                settings.gain = in_range("Gain", to)?;
            }
            Change::SetMuted { track, on } => self.settings_of(track)?.muted = on,
            Change::SetSolo { track, on } => self.settings_of(track)?.solo = on,
            Change::SetKnob { track, effect, ref knob, from, to } => {
                let effect = self.effect(track, effect)?;
                still(&format!("The knob \"{knob}\""), *find_knob(effect, knob)?, from)?;
                *find_knob(effect, knob)? = in_range("A knob", to)?;
            }
            Change::SetEffectOn { track, effect, on } => self.effect(track, effect)?.is_on = on,
            Change::AddEffect { track, kind, ref knobs } => self.add_effect(track, kind, knobs)?,
            Change::RemoveEffect { track, effect } => {
                self.song = self.song.without_effect(track, effect).ok_or_else(no_such_effect)?;
            }
            Change::MoveEffect { track, effect, to } => {
                let moved = self.song.with_moved_effect(track, effect, to);
                self.song = moved.ok_or_else(no_such_effect)?;
            }
            Change::SetAmp { track, from, to } => {
                if self.track(track)?.amp != from {
                    return Err(Refused::because("The track has another amp now."));
                }
                self.set_amp(track, to)?;
            }
            Change::SetHit { pattern, drum, beat, from, to } => {
                self.set_hit(pattern, Hit { drum, at: Beats(beat), strength: to }, from)?;
            }
            Change::WritePattern { pattern, ref from, ref beat } => {
                if version_of_pattern(&self.groove(pattern)?.pattern) != *from {
                    return Err(Refused::because(
                        "The pattern has another beat now. Look at it with get_song first.",
                    ));
                }
                let beat = beat.to_pattern()?;
                self.change_groove(pattern, |groove| groove.pattern = beat)?;
            }
            Change::AddPattern { track, bar, bars, style, ref beat } => {
                self.add_pattern(track, &NewPattern { bar, bars, style, beat: beat.clone() })?;
            }
            Change::SetBars { pattern, from, to } => {
                same("The length of the pattern", self.groove(pattern)?.bars, from)?;
                let bars = in_bars(to)?;
                self.change_groove(pattern, |groove| groove.bars = bars)?;
            }
            Change::SetPatternBars { pattern, from, to } => {
                same("The length of the beat", self.groove(pattern)?.pattern.bars, from)?;
                let bars = in_pattern_bars(to)?;
                self.change_groove(pattern, |groove| groove.pattern.set_bars(bars))?;
            }
            Change::SetKit { track, from, to } => {
                let now = self.track(track)?.drums.as_ref().ok_or_else(no_drums)?.kit;
                if now != from {
                    return Err(Refused::because("The track has another kit now."));
                }
                self.set_kit(track, to)?;
            }
            Change::ChooseTake { clip, from, to } => {
                let mut clips = self.song.tracks.iter().flat_map(|track| &track.clips);
                let now = clips.find(|other| other.id == clip).ok_or_else(no_such_clip)?;
                same("The take that plays", now.playing, from)?;
                let refused = || Refused::because("This take doesn't exist.");
                self.song = self.song.with_playing(clip, to).ok_or_else(refused)?;
            }
            Change::RemoveClip { clip } => {
                self.song = self.song.without_clip(clip).ok_or_else(no_such_clip)?;
            }
            Change::AddSectionMarker { bar, ref name } => {
                self.add_section_marker(bar, name.as_deref())?;
            }
            Change::RemoveSectionMarker { number, bar } => {
                let start = self.section_marker(number)?.start;
                same("The bar of the section marker", bar_of(start), bar)?;
                let removed = self.song.with_marker_toggled(start);
                self.song = removed.ok_or_else(|| missing_marker(number))?;
            }
            Change::NameSectionMarker { number, ref from, ref to } => {
                if self.section_marker(number)?.name != *from {
                    return Err(Refused::because("The section marker has another name now."));
                }
                let named = self.song.with_marker_named(number, to);
                self.song = named.ok_or_else(|| missing_marker(number))?;
            }
            Change::WriteNotes { track, bar, bars, ref from, ref notes } => {
                self.write_notes(track, &place_of(bar, bars)?, from.as_deref(), notes)?;
            }
            Change::AddTrack {
                instrument,
                ref name,
                sound,
                volume,
                bar,
                ref notes,
                amp,
                ref effects,
                kit,
                ref lyrics,
                ref patterns,
            } => {
                let track = self.add_track(instrument, name.as_deref(), sound)?;
                let mut settings = session.first_settings(instrument);
                if let Some(volume) = volume {
                    stays_near(settings.volume, volume)?;
                    settings.volume = in_range("Volume", volume)?;
                }
                self.settings.insert(track, settings);
                if !notes.is_empty() {
                    let bars = (LAST_BAR + 1).saturating_sub(bar);
                    self.write_notes(track, &place_of(bar, bars)?, None, notes)?;
                }
                if let Some(amp) = amp {
                    self.set_amp(track, amp)?;
                }
                for NewEffect { kind, knobs } in effects {
                    self.add_effect(track, *kind, knobs)?;
                }
                if let Some(kit) = kit {
                    self.set_kit(track, kit)?;
                }
                if !lyrics.is_empty() {
                    singer(&self.song, track)?;
                    self.write_lyrics(track, lyrics)?;
                }
                if !patterns.is_empty() {
                    self.replace_patterns(track, patterns)?;
                }
            }
            Change::RenameTrack { track, ref from, ref to } => {
                self.is_still_called(track, from)?;
                let name = to.trim();
                if name.is_empty() {
                    return Err(Refused::because("A track needs a name."));
                }
                self.song = self.song.with_track_name(track, name).ok_or_else(no_such_track)?;
            }
            Change::RemoveTrack { track, ref name } => {
                self.is_still_called(track, name)?;
                let refused = || Refused::because("A song needs at least one track to record on.");
                self.song = self.song.without_track(track).ok_or_else(refused)?;
            }
            Change::SetTuning { track, from, to } => {
                if !self.track(track)?.instrument.tunings().contains(&to) {
                    return Err(Refused::because("This instrument doesn't have that tuning."));
                }
                let settings = self.settings_of(track)?;
                if settings.tuning != from {
                    return Err(Refused::because("The track has another tuning now."));
                }
                settings.tuning = to;
            }
            Change::SetSound { track, from, to } => {
                let now = sound_of(self.track(track)?);
                same("The sound", now.into(), from.into())?;
                self.set_sound(track, to)?;
            }
            Change::CopyBars { ref tracks, bar, bars, to } => {
                self.copy_bars(tracks, &place_of(bar, bars)?, &place_of(to, bars)?)?;
            }
            Change::TransposeNotes { track, bar, bars, semitones } => {
                self.transpose(track, bar, bars, semitones)?;
            }
            Change::WriteLyrics { track, ref from, ref lines } => {
                if version_of_lyrics(&singer(&self.song, track)?.lyrics) != *from {
                    return Err(Refused::because(
                        "The lyrics are different now. Look at them with get_lyrics first.",
                    ));
                }
                self.write_lyrics(track, lines)?;
            }
            Change::SetTempo { from, to } => {
                still("The tempo", self.song.tempo.0, from)?;
                self.song = self.song.with_tempo(Tempo(in_tempo_range(to)?));
            }
        }
        Ok(())
    }

    fn is_still_called(&self, track: u32, name: &str) -> Result<(), Refused> {
        let now = &self.track(track)?.name;
        if now == name {
            return Ok(());
        }
        Err(Refused::because(format!("The track is called \"{now}\" now.")))
    }

    fn add_section_marker(&mut self, bar: u32, name: Option<&str>) -> Result<(), Refused> {
        let start = place_of(bar, 1)?.start;
        let at_start = |song: &Song| song.markers.iter().find(|m| m.start == start).cloned();
        if let Some(other) = at_start(&self.song) {
            let reason = format!("The section marker {} is there already.", other.number);
            return Err(Refused::because(reason));
        }
        let too_many = || Refused::because("A song has 20 section markers at most.");
        self.song = self.song.with_marker_toggled(start).ok_or_else(too_many)?;
        if let (Some(name), Some(added)) = (name, at_start(&self.song)) {
            let named = self.song.with_marker_named(added.number, name);
            self.song = named.ok_or_else(|| missing_marker(added.number))?;
        }
        Ok(())
    }

    fn section_marker(&self, number: u8) -> Result<&Marker, Refused> {
        let found = self.song.markers.iter().find(|marker| marker.number == number);
        found.ok_or_else(|| missing_marker(number))
    }

    fn add_track(
        &mut self,
        instrument: Instrument,
        name: Option<&str>,
        sound: Option<u8>,
    ) -> Result<u32, Refused> {
        let (song, track) = with_new_track(&self.song, instrument, end_of_song(&self.song))?;
        let name = name.map(str::trim).filter(|name| !name.is_empty());
        let named = name.and_then(|name| song.with_track_name(track, name));
        self.song = named.unwrap_or(song);
        if let Some(sound) = sound {
            self.set_sound(track, sound)?;
        }
        Ok(track)
    }

    fn set_amp(&mut self, track: u32, amp: AmpModel) -> Result<(), Refused> {
        let refused = || Refused::because("This track can't use that amp.");
        self.song = self.song.with_amp(track, amp).ok_or_else(refused)?;
        Ok(())
    }

    fn write_lyrics(&mut self, track: u32, lines: &[WrittenLyric]) -> Result<(), Refused> {
        let lyrics = to_lyrics(lines, bar_start(LAST_BAR))?;
        self.song = self.song.with_lyrics(track, lyrics).ok_or_else(no_such_track)?;
        Ok(())
    }

    fn set_kit(&mut self, track: u32, kit: KitName) -> Result<(), Refused> {
        let changed = self.song.with_changed_drums(track, |drums| drums.kit = kit);
        self.song = changed.ok_or_else(no_drums)?;
        Ok(())
    }

    fn replace_patterns(&mut self, track: u32, patterns: &[NewPattern]) -> Result<(), Refused> {
        self.song = self.song.with_grooves(track, Vec::new()).ok_or_else(no_drums)?;
        for pattern in patterns {
            self.add_pattern(track, pattern)?;
        }
        Ok(())
    }

    fn add_pattern(&mut self, track: u32, new: &NewPattern) -> Result<(), Refused> {
        let start = place_of(new.bar, new.bars)?.start;
        let refused =
            || Refused::because("There is a pattern already, or this isn't a drum track.");
        let added = self.song.with_groove(track, start, in_bars(new.bars)?, new.pattern()?);
        (self.song, _) = added.ok_or_else(refused)?;
        Ok(())
    }

    fn write_notes(
        &mut self,
        track: u32,
        place: &Range<Beats>,
        from: Option<&str>,
        new: &[WrittenNote],
    ) -> Result<(), Refused> {
        let now = self.pitched_track(track)?;
        let nothing = version_of([].iter());
        if version_of(notes_in(now, place)) != from.unwrap_or(&nothing) {
            return Err(Refused::because(
                "These bars have other notes now. Look at them with get_notes first.",
            ));
        }
        let program = now.program;
        let others = now.notes.iter().filter(|note| !place.contains(&note.at)).copied();
        let mut notes: Vec<Note> = others.collect();
        for note in new {
            notes.push(note.to_note(place)?);
        }
        notes.sort_by(|a, b| a.at.0.total_cmp(&b.at.0).then(a.pitch.cmp(&b.pitch)));
        self.song = self.song.with_notes(track, notes, program).ok_or_else(no_such_track)?;
        Ok(())
    }

    fn copy_bars(
        &mut self,
        tracks: &[u32],
        source: &Range<Beats>,
        target: &Range<Beats>,
    ) -> Result<(), Refused> {
        let mut copied_any = false;
        for &track in tracks {
            copied_any |= self.copy_notes(track, source, target)?;
            copied_any |= self.copy_patterns(track, source, target)?;
        }
        if copied_any {
            return Ok(());
        }
        Err(Refused::because("There are no MIDI notes or drum patterns in these bars to copy."))
    }

    fn copy_notes(
        &mut self,
        track: u32,
        source: &Range<Beats>,
        target: &Range<Beats>,
    ) -> Result<bool, Refused> {
        let now = self.track(track)?;
        let moved = |note: &Note| Note { at: target.start + (note.at - source.start), ..*note };
        let copies: Vec<Note> = notes_in(now, source).map(moved).collect();
        if copies.is_empty() {
            return Ok(false);
        }
        if notes_in(now, target).next().is_some() {
            return Err(not_empty(now));
        }
        self.song = self.song.with_more_notes(track, &copies).ok_or_else(no_such_track)?;
        Ok(true)
    }

    fn copy_patterns(
        &mut self,
        track: u32,
        source: &Range<Beats>,
        target: &Range<Beats>,
    ) -> Result<bool, Refused> {
        let now = self.track(track)?;
        let patterns = now.drums.iter().flat_map(|drums| &drums.grooves);
        let copies: Vec<Groove> = patterns.clone().filter_map(|p| part_of(p, source)).collect();
        if copies.is_empty() {
            return Ok(false);
        }
        if patterns.clone().any(|pattern| part_of(pattern, target).is_some()) {
            return Err(not_empty(now));
        }
        for copy in copies {
            let start = target.start + (copy.start - source.start);
            let added = self.song.with_groove(track, start, copy.bars, copy.pattern);
            (self.song, _) = added.ok_or_else(no_such_track)?;
        }
        Ok(true)
    }

    fn set_sound(&mut self, track: u32, sound: u8) -> Result<(), Refused> {
        if sound > 127 {
            return Err(Refused::because("A sound is a number from 0 to 127."));
        }
        let notes = self.pitched_track(track)?.notes.to_vec();
        let changed = self.song.with_notes(track, notes, Some(sound));
        self.song = changed.ok_or_else(no_such_track)?;
        Ok(())
    }

    fn pitched_track(&self, track: u32) -> Result<&Track, Refused> {
        let found = self.track(track)?;
        if found.drums.is_some() {
            return Err(Refused::because("A drum track has patterns and no MIDI notes."));
        }
        Ok(found)
    }

    fn transpose(&mut self, track: u32, bar: u32, bars: u32, semitones: i8) -> Result<(), Refused> {
        let place = place_of(bar, bars)?;
        if !(-MOST_SEMITONES..=MOST_SEMITONES).contains(&semitones) {
            let reason = format!("Notes can move by {MOST_SEMITONES} semitones at most.");
            return Err(Refused::because(reason));
        }
        let now = self.track(track)?;
        let (program, mut notes) = (now.program, now.notes.to_vec());
        let mut moved = 0;
        for note in notes.iter_mut().filter(|note| place.contains(&note.at)) {
            let pitch = note.pitch.checked_add_signed(semitones).filter(|pitch| *pitch <= 127);
            let too_far = || Refused::because("Some notes would be too low or too high for MIDI.");
            note.pitch = pitch.ok_or_else(too_far)?;
            moved += 1;
        }
        if moved == 0 {
            return Err(Refused::because("There are no MIDI notes in these bars of the track."));
        }
        self.song = self.song.with_notes(track, notes, program).ok_or_else(no_such_track)?;
        Ok(())
    }

    fn set_hit(&mut self, pattern: u32, hit: Hit, from: f64) -> Result<(), Refused> {
        let now = &self.groove(pattern)?.pattern;
        in_pattern(now.bars, hit)?;
        still("The strength of the hit", now.strength_at(hit.drum, hit.at), from)?;
        self.change_groove(pattern, |groove| groove.pattern.set(hit))
    }

    fn groove(&self, pattern: u32) -> Result<&Groove, Refused> {
        self.song.groove(pattern).map(|(_, groove)| groove).ok_or_else(no_such_pattern)
    }

    fn change_groove(
        &mut self,
        pattern: u32,
        change: impl FnOnce(&mut Groove),
    ) -> Result<(), Refused> {
        let changed = self.song.with_changed_groove(pattern, change);
        self.song = changed.ok_or_else(no_such_pattern)?;
        Ok(())
    }

    fn add_effect(
        &mut self,
        track: u32,
        kind: EffectKind,
        knobs: &BTreeMap<String, f32>,
    ) -> Result<(), Refused> {
        if self.track(track)?.effects.len() >= MOST_EFFECTS {
            let reason = format!("A track has room for {MOST_EFFECTS} effects.");
            return Err(Refused::because(reason));
        }
        let refused = || Refused::because("This track already has an amp.");
        let (song, id) = self.song.with_effect(track, kind).ok_or_else(refused)?;
        self.song = song;
        let effect = self.effect(track, id)?;
        for (knob, value) in knobs {
            *find_knob(effect, knob)? = in_range("A knob", *value)?;
        }
        Ok(())
    }

    fn track(&self, track: u32) -> Result<&Track, Refused> {
        self.song.track(track).ok_or_else(no_such_track)
    }

    fn settings_of(&mut self, track: u32) -> Result<&mut Settings, Refused> {
        self.track(track)?;
        self.settings.get_mut(&track).ok_or_else(no_such_track)
    }

    fn effect(&mut self, track: u32, effect: u32) -> Result<&mut Effect, Refused> {
        let found = self.song.tracks.iter_mut().find(|other| other.id == track);
        let effects = &mut found.ok_or_else(no_such_track)?.effects;
        effects.iter_mut().find(|other| other.id == effect).ok_or_else(no_such_effect)
    }
}

fn not_empty(track: &Track) -> Refused {
    Refused::because(format!("{} has something in the new bars already.", track.name))
}

/// What a groove plays in some bars, or nothing if it isn't there.
fn part_of(groove: &Groove, place: &Range<Beats>) -> Option<Groove> {
    let (first, last) = (bar_at(groove.start), bar_at(groove.end()));
    let (start, end) = (first.max(bar_at(place.start)), last.min(bar_at(place.end)));
    let bars = end.checked_sub(start).filter(|bars| *bars > 0)?;
    let pattern = starting_at(&groove.pattern, start - first);
    Some(Groove { id: groove.id, start: bar_start(start), bars, pattern })
}

/// The same beat, but it begins with another of its bars.
fn starting_at(pattern: &Pattern, bar: u32) -> Pattern {
    let length = bar_start(pattern.bars).0;
    let skipped = bar_start(bar % pattern.bars).0;
    let mut turned = Pattern { bars: pattern.bars, hits: Vec::new() };
    for hit in &pattern.hits {
        turned.set(Hit { at: Beats((hit.at.0 - skipped).rem_euclid(length)), ..*hit });
    }
    turned
}

fn no_drums() -> Refused {
    Refused::because("This isn't a drum track.")
}

fn find_knob<'a>(effect: &'a mut Effect, name: &str) -> Result<&'a mut f32, Refused> {
    let names: Vec<&str> = effect.kind.knobs().iter().map(|(name, _)| *name).collect();
    let reason = format!("There is no knob called \"{name}\". It has: {}.", names.join(", "));
    effect.knob_mut(name).ok_or_else(|| Refused::because(reason))
}

/// Refuses if somebody changed the value since the AI saw it.
fn still<V: Into<f64> + Display + Copy>(what: &str, now: V, seen: V) -> Result<(), Refused> {
    if (now.into() - seen.into()).abs() <= ROUNDING {
        return Ok(());
    }
    let now = (now.into() * 10.0).round() / 10.0;
    Err(Refused::because(format!("{what} is {now} now, and not {seen}.")))
}

/// Where some bars are in the song. The first bar is 1.
pub(crate) fn place_of(bar: u32, bars: u32) -> Result<Range<Beats>, Refused> {
    let first = bar.checked_sub(1).ok_or_else(|| Refused::because("The first bar is 1."))?;
    let end = first.saturating_add(bars);
    if end > LAST_BAR {
        return Err(Refused::because(format!("An edit can only reach the first {LAST_BAR} bars.")));
    }
    Ok(bar_start(first)..bar_start(end))
}

/// Where the last bar ends that somebody can write into.
pub(crate) fn end_of_last_bar() -> Beats {
    bar_start(LAST_BAR)
}

/// A value is shown with one decimal, so the last step can be a bit more.
fn stays_near(from: f32, to: f32) -> Result<(), Refused> {
    if f64::from(to - from) <= f64::from(MOST_LOUDER) + ROUNDING {
        return Ok(());
    }
    Err(Refused::because(format!(
        "One edit can turn up the volume or the gain by at most {MOST_LOUDER}, because somebody \
         may wear headphones."
    )))
}

fn same(what: &str, now: u32, seen: u32) -> Result<(), Refused> {
    if now == seen {
        return Ok(());
    }
    Err(Refused::because(format!("{what} is {now} now, and not {seen}.")))
}

fn no_such_clip() -> Refused {
    Refused::because("This clip doesn't exist.")
}

fn count_boneshakers(song: &Song) -> usize {
    song.tracks.iter().filter(|track| uses_boneshaker(track)).count()
}
