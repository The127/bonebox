use std::collections::BTreeMap;
use std::fmt::Display;

use bonebox_project::{AmpModel, Effect, EffectKind, Settings, Song, Tempo, Track};
use serde::Deserialize;

use crate::Refused;
use crate::session::Session;
use crate::studio::{
    MOST_BONESHAKERS, MOST_EFFECTS, in_range, in_tempo_range, no_such_effect, no_such_track,
    uses_boneshaker,
};

/// Values are shown with one decimal, so `from` can be this far off.
const ROUNDING: f64 = 0.051;
/// How far one edit can turn up the volume or the gain. Somebody may wear headphones.
const MOST_LOUDER: f32 = 2.0;

/// One part of an edit. `from` is the value that the AI saw. If somebody turned the knob
/// since then, the edit is refused and their value stays.
#[derive(Clone, Debug, PartialEq, Deserialize)]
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
    /// Sets the speed of the song. Recordings aren't stretched.
    SetTempo {
        /// The value now.
        from: f64,
        /// The new value in beats per minute, from 40 to 240.
        to: f64,
    },
}

/// A copy of the song that takes the changes, so that the song itself gets all or none.
pub(crate) struct Draft {
    pub(crate) song: Song,
    pub(crate) settings: BTreeMap<u32, Settings>,
}

impl Draft {
    /// The open song with all changes, or the reason why one of them isn't possible.
    pub(crate) fn new(session: &Session, changes: &[Change]) -> Result<Self, Refused> {
        let song = Song::clone(session.song());
        let boneshakers = count_boneshakers(&song);
        let settings = session.all_settings();
        let mut draft = Self { song, settings: settings.clone() };
        for (index, change) in changes.iter().enumerate() {
            draft.apply(change).map_err(|refused| {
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
        // A value is shown with one decimal, so 2 steps up from there can be a bit more.
        let is_far = |from: f32, to: f32| f64::from(to - from) > f64::from(MOST_LOUDER) + ROUNDING;
        let jumps = self.settings.iter().any(|(track, now)| {
            before.get(track).is_some_and(|before| {
                is_far(before.volume, now.volume) || is_far(before.gain, now.gain)
            })
        });
        if jumps {
            return Err(Refused::because(format!(
                "One edit can turn up the volume or the gain by at most {MOST_LOUDER}, because \
                 somebody may wear headphones. Nothing was changed."
            )));
        }
        Ok(())
    }

    fn apply(&mut self, change: &Change) -> Result<(), Refused> {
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
                let refused = || Refused::because("This track can't use that amp.");
                self.song = self.song.with_amp(track, to).ok_or_else(refused)?;
            }
            Change::SetTempo { from, to } => {
                still("The tempo", self.song.tempo.0, from)?;
                self.song = self.song.with_tempo(Tempo(in_tempo_range(to)?));
            }
        }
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

fn count_boneshakers(song: &Song) -> usize {
    song.tracks.iter().filter(|track| uses_boneshaker(track)).count()
}
