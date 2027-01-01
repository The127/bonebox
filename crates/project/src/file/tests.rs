use serde_json::{Value, json};

use super::*;
use crate::{AmpModel, Beats, Drum, Effect, EffectKind, Instrument, KitName, Socket, Tuning};

/// Files like the ones that people have. Never change them.
const OLD: [&str; 5] = [
    include_str!("songs/format-1.json"),
    include_str!("songs/format-2.json"),
    include_str!("songs/format-3.json"),
    include_str!("songs/format-4.json"),
    include_str!("songs/format-5.json"),
];
const NOW: &str = include_str!("songs/format-6.json");

fn open(json: &str) -> Read {
    read(json.as_bytes()).unwrap()
}

fn save(read: &Read) -> Value {
    let json = write(&read.song, &read.settings, &read.leftovers).unwrap();
    let mut json: Value = serde_json::from_slice(&json).unwrap();
    json["app"] = json!("");
    json
}

#[test]
fn every_old_format_opens_and_becomes_the_newest_one() {
    for old in OLD {
        // act
        let old = open(old);
        let again = open(&save(&old).to_string());

        // assert
        assert!(!old.is_locked && !old.leftovers.has_things(), "format {}", old.format);
        assert_eq!(again.song, old.song, "format {}", old.format);
        assert_eq!(again.settings, old.settings, "format {}", old.format);
    }
}

#[test]
fn the_first_format_becomes_a_guitar_track() {
    // act
    let Read { song, settings, .. } = open(OLD[0]);

    // assert
    let [track] = &song.tracks[..] else { panic!("one track expected") };
    assert_eq!((track.name.as_str(), track.clips[0].takes.len()), ("Guitar", 2));
    assert_eq!(track.clips[0].playing_take().unwrap().recording, "0002.wav");
    assert_eq!((settings[&track.id].gain, settings[&track.id].volume), (7.5, 2.0));
    assert_eq!(track.id, 4, "ids that are in use must not come again");
}

#[test]
fn nothing_of_the_fifth_format_gets_lost() {
    // act
    let Read { song, settings, .. } = open(OLD[4]);

    // assert
    assert_eq!((song.tempo.0, song.sample_rate, song.last_id()), (90.0, Some(44_100.0), 8));
    assert_eq!(song.markers[0].name.as_deref(), Some("Chorus"));
    let names: Vec<_> = song.tracks.iter().map(|track| (track.id, track.instrument)).collect();
    let (guitar, voice) = (Instrument::Guitar, Instrument::Voice);
    let (drums, keys) = (Instrument::Drums, Instrument::Keys);
    assert_eq!(names, [(4, guitar), (5, voice), (6, drums), (8, keys)]);
    let guitar = settings[&4];
    assert_eq!((guitar.gain, guitar.input, guitar.tuning), (7.5, Socket::Two, Tuning::DropD));
    assert!(!guitar.midi_playback);
    assert_eq!(settings.len(), 1, "the others were never changed");
    let kit = song.tracks[2].drums.as_ref().unwrap();
    assert_eq!((kit.kit, kit.own[&Drum::Snare].as_str()), (KitName::Ritual, "clap.wav"));
    assert_eq!((kit.grooves[0].id, kit.grooves[0].pattern.hits.len()), (7, 2));
    let organ = &song.tracks[3];
    assert_eq!((organ.program, organ.notes.len(), organ.notes[1].at), (Some(19), 2, Beats(0.5)));
}

/// If this fails, you changed what is on the disk. Is there really no other way?
#[test]
fn the_format_of_today_stays_as_it_is() {
    // arrange
    let now: Value = serde_json::from_str(NOW).unwrap();

    // act
    let upgraded = save(&open(OLD[4]));

    // assert
    assert_eq!(upgraded, now);
    assert_eq!(save(&open(NOW)), now);
}

/// Adds a field to every object, and something unknown to every list with kinds.
fn from_the_future(json: &mut Value) {
    match json {
        Value::Object(object) => {
            object.values_mut().for_each(from_the_future);
            for list in ["items", "chain", "tracks"] {
                if let Some(Value::Array(list)) = object.get_mut(list) {
                    list.insert(0, json!({"kind": "hologram", "for": "theremin", "id": 99}));
                }
            }
            // These hold things by their name, so a new field would be a thing.
            let is_map = object.keys().any(|key| key.contains('/')) || object.contains_key("snare");
            if !is_map {
                object.insert("future".to_owned(), json!({"deep": [1, 2.5, "x"]}));
            }
        }
        Value::Array(list) => list.iter_mut().for_each(from_the_future),
        _ => {}
    }
}

#[test]
fn everything_unknown_is_still_there_after_saving() {
    // arrange
    let mut future: Value = serde_json::from_str(NOW).unwrap();
    from_the_future(&mut future);

    // act
    let opened = open(&future.to_string());

    // assert
    assert!(!opened.is_locked);
    assert!(opened.leftovers.has_things());
    assert_eq!(opened.song.tracks.len(), 4, "everything that is known still works");
    assert_eq!(save(&opened), future);
}

#[test]
fn unknown_things_come_back_with_a_track_that_was_removed() {
    // arrange
    let mut future: Value = serde_json::from_str(NOW).unwrap();
    from_the_future(&mut future);
    let mut opened = open(&future.to_string());
    let all = opened.song.clone();

    // act
    opened.song = all.without_track(8).unwrap();
    let without = save(&opened);
    opened.song = all;

    // assert
    assert_eq!(without["tracks"].as_array().unwrap().len(), 4);
    assert_eq!(save(&opened), future);
}

#[test]
fn a_song_that_would_play_wrong_is_locked() {
    // arrange
    let speeds = json!([{"at": 0.0, "bpm": 90.0}, {"at": 16.0, "bpm": 120.0}]);
    let cases = [
        ("/needs", json!(["time-travel"])),
        ("/tempo", speeds),
        ("/meter", json!([{"at": 0.0, "beats": 3, "unit": 4}])),
        ("/tracks/0/chain/0/model", json!("guitar-from-the-future")),
        ("/media/takes~10001.wav/rate", json!(96_000.0)),
        ("/tracks/0/items/0/takes/0/media", json!("takes/../../secret.wav")),
        ("/tracks/2/chain/0/own/snare", json!("/etc/passwd")),
    ];

    for (place, value) in cases {
        let mut song: Value = serde_json::from_str(NOW).unwrap();
        *song.pointer_mut(place).unwrap() = value;

        // act
        let opened = open(&song.to_string());

        // assert
        assert!(opened.is_locked, "{place}");
    }
}

#[test]
fn a_new_guitar_has_the_newest_amp_and_an_old_one_keeps_its_own() {
    // arrange
    let mut opened = open(NOW);
    let (song, _) = opened.song.with_track(Instrument::Guitar);
    opened.song = song;

    // act
    let again = open(&save(&opened).to_string());

    // assert
    assert!(!again.is_locked);
    let guitars = again.song.tracks.iter().filter(|track| track.instrument == Instrument::Guitar);
    let amps: Vec<AmpModel> = guitars.map(|track| track.amp).collect();
    assert_eq!((amps.first(), amps.last()), (Some(&AmpModel::Guitar1), Some(&AmpModel::Guitar2)));
}

/// A song with a guitar that has effects, an amp with other knobs, and a voice without an amp.
fn with_effects() -> Read {
    let mut opened = open(NOW);
    let (song, guitar) = Song::default().with_track(Instrument::Guitar);
    let song = song.with_amp(guitar, AmpModel::Boneshaker1).unwrap();
    let (song, _) = song.with_effect(guitar, EffectKind::Overdrive).unwrap();
    let (song, delay) = song.with_effect(guitar, EffectKind::Delay).unwrap();
    let turned = |effect: &mut Effect| {
        *effect.knob_mut("mix").unwrap() = 7.5;
        effect.is_on = false;
    };
    let song = song.with_changed_effect(guitar, delay, turned).unwrap();
    let more_bass = |effect: &mut Effect| *effect.knob_mut("bass").unwrap() = 8.0;
    let song = song.with_changed_effect(guitar, Effect::AMP, more_bass).unwrap();
    let song = song.with_moved_effect(guitar, delay, 0).unwrap();
    let (song, voice) = song.with_track(Instrument::Voice);
    opened.song = song.without_effect(voice, Effect::AMP).unwrap();
    opened
}

#[test]
fn effects_come_back_in_their_order_and_with_their_knobs() {
    // arrange
    let before = with_effects();

    // act
    let saved = save(&before);
    let after = open(&saved.to_string());

    // assert
    assert!(!after.is_locked);
    assert_eq!(after.song.tracks, before.song.tracks);
    assert_eq!(saved["needs"], json!(["effects"]), "an older app can't play this right");
}

#[test]
fn everything_unknown_in_an_effect_is_still_there_after_saving() {
    // arrange
    let mut future = save(&with_effects());
    for effect in [0, 2] {
        future["tracks"][1]["chain"][effect]["future"] = json!([1, 2]);
        future["tracks"][1]["chain"][effect]["knobs"]["sparkle"] = json!(3.0);
    }

    // act
    let opened = open(&future.to_string());

    // assert
    assert!(!opened.is_locked);
    assert_eq!(save(&opened), future);
}

#[test]
fn an_effect_that_would_sound_different_locks_the_song() {
    // arrange
    let mut future = save(&with_effects());
    future["tracks"][1]["chain"][0]["model"] = json!("delay-9");

    // act
    let opened = open(&future.to_string());

    // assert
    assert!(opened.is_locked);
}

#[test]
fn a_song_without_a_track_that_we_know_needs_a_newer_app() {
    // arrange
    let mut song: Value = serde_json::from_str(NOW).unwrap();
    song["tracks"] = json!([{"id": 1, "for": "theremin"}]);

    // act
    let result = read(song.to_string().as_bytes());

    // assert
    assert!(matches!(result, Err(FolderError::NewerFormat)));
}

#[test]
fn the_file_says_which_app_wrote_it() {
    // act
    let version = app_version();

    // assert
    assert!(version.split('.').count() == 3, "{version}");
}

#[test]
fn lyrics_come_back_also_what_a_newer_app_wrote_into_them() {
    // arrange
    let mut with_lyrics: Value = serde_json::from_str(NOW).unwrap();
    with_lyrics["tracks"][0]["lyrics"] = json!([
        {"text": "[Chorus]"},
        {"text": "leave the light on", "at": 16.0, "future": 1,
            "words": [{"word": 2, "at": 18.0, "future": 2}]},
        {"text": "leave the light on"}
    ]);

    // act
    let opened = open(&with_lyrics.to_string());

    // assert
    let places: Vec<_> = opened.song.tracks[0].lyrics.lines.iter().map(|line| line.at).collect();
    assert_eq!(places, [None, Some(Beats(16.0)), None]);
    assert!(!opened.is_locked);
    assert_eq!(save(&opened), with_lyrics);
}
