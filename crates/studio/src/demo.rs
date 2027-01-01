//! The song that comes with the app. It shows what you can do with the effects.

use std::collections::BTreeMap;

use bonebox_project::{AmpModel, Beats, Effect, EffectKind, Song};

use crate::{Refused, Settings, import};

pub(crate) const NAME: &str = "Skeleton Crew";
/// Made by `demo/make-demo.py`.
static NOTES: &[u8] = include_bytes!("../demo/skeleton-crew.mid");

/// The sections, with the bar in which each one starts.
const SECTIONS: [(f64, &str); 7] = [
    (0.0, "Intro"),
    (4.0, "Riff"),
    (12.0, "Chorus"),
    (20.0, "Break"),
    (28.0, "Solo"),
    (36.0, "Chorus"),
    (44.0, "Outro"),
];

/// How a track sounds.
struct Sound {
    track: &'static str,
    amp: Option<AmpModel>,
    gain: f32,
    volume: f32,
    /// With the knobs that aren't where they usually start.
    effects: &'static [(EffectKind, &'static [(&'static str, f32)])],
}

const SOUNDS: [Sound; 6] = [
    Sound {
        track: "Rhythm guitar",
        amp: Some(AmpModel::Boneshaker1),
        gain: 6.0,
        volume: 4.5,
        effects: &[(EffectKind::Gate, &[]), (EffectKind::Overdrive, &[("drive", 2.0)])],
    },
    Sound {
        track: "Lead guitar",
        amp: Some(AmpModel::Boneshaker1),
        gain: 6.5,
        volume: 5.5,
        effects: &[(EffectKind::Delay, &[]), (EffectKind::Reverb, &[])],
    },
    Sound {
        track: "Clean guitar",
        amp: None,
        gain: 1.0,
        volume: 2.7,
        effects: &[
            (EffectKind::Compressor, &[]),
            (EffectKind::Chorus, &[]),
            (EffectKind::Reverb, &[("mix", 4.0)]),
        ],
    },
    Sound {
        track: "Bass",
        amp: None,
        gain: 3.0,
        volume: 3.3,
        effects: &[(EffectKind::Compressor, &[])],
    },
    Sound {
        track: "Organ",
        amp: None,
        gain: 0.0,
        volume: 3.6,
        effects: &[(EffectKind::Reverb, &[])],
    },
    Sound {
        track: "Drums",
        amp: None,
        gain: 0.0,
        volume: 9.0,
        effects: &[(EffectKind::Compressor, &[("level", 7.0)])],
    },
];

pub(crate) fn song() -> Result<(Song, BTreeMap<u32, Settings>), Refused> {
    let (mut song, mut settings) = import::song_from(NOTES)?;
    for sound in &SOUNDS {
        song = with_sound(&song, &mut settings, sound).ok_or_else(broken)?;
    }
    for (bar, name) in SECTIONS {
        let start = Beats(bar * Beats::PER_BAR.0);
        song = song.with_marker_toggled(start).ok_or_else(broken)?;
        let number = song.markers.iter().find(|marker| marker.start == start).map(|m| m.number);
        song = number.and_then(|number| song.with_marker_named(number, name)).ok_or_else(broken)?;
    }
    Ok((song, settings))
}

fn with_sound(song: &Song, settings: &mut BTreeMap<u32, Settings>, sound: &Sound) -> Option<Song> {
    let track = song.tracks.iter().find(|track| track.name == sound.track)?.id;
    let set = settings.get_mut(&track)?;
    (set.gain, set.volume) = (sound.gain, sound.volume);
    let mut song = song.clone();
    if let Some(amp) = sound.amp {
        song = song.with_amp(track, amp)?;
    }
    for (kind, knobs) in sound.effects {
        let (with_effect, effect) = song.with_effect(track, *kind)?;
        let turn = |effect: &mut Effect| {
            for (name, value) in *knobs {
                if let Some(knob) = effect.knob_mut(name) {
                    *knob = *value;
                }
            }
        };
        song = with_effect.with_changed_effect(track, effect, turn)?;
    }
    Some(song)
}

fn broken() -> Refused {
    Refused("The demo song in this app is broken.".into())
}
