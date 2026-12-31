use std::sync::Arc;

use crate::{
    AmpModel, Beats, Drums, Effect, EffectKind, Groove, Instrument, Note, Pattern, Tempo, Track,
};

/// One state of the song. An edit makes a new one and leaves the old one as it
/// is, so undo only has to go back to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    /// The speed of the whole song.
    pub tempo: Tempo,
    /// Frames per second of all recordings. Missing until the first one.
    pub sample_rate: Option<f64>,
    /// From top to bottom. There is always at least one.
    pub tracks: Vec<Track>,
    /// Places to jump to, sorted by number.
    pub markers: Vec<Marker>,
    last_id: u32,
}

/// A place in the song that you can jump to. A section of the song starts there.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    /// From 1 to 20. It never changes, so that your fingers can learn it.
    pub number: u8,
    /// Where it is.
    pub start: Beats,
    /// What the section is called, like "Chorus".
    pub name: Option<String>,
}

/// A place in the song with everything that was tried there. One of the takes
/// plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// Stays the same for as long as the clip exists.
    pub id: u32,
    /// Oldest first.
    pub takes: Vec<Take>,
    /// The id of the take that plays.
    pub playing: u32,
}

/// A part of a recording at a place in the song.
#[derive(Clone, Debug, PartialEq)]
pub struct Take {
    /// Unique in the song.
    pub id: u32,
    /// The file name of the recording.
    pub recording: String,
    /// The first frame of the recording that belongs to the take.
    pub first_frame: u64,
    /// How many frames belong to the take.
    pub frames: u64,
    /// Where it starts in the song.
    pub start: Beats,
}

/// A take before it has a place in a clip.
#[derive(Clone, Debug, PartialEq)]
pub struct NewTake {
    /// The file name of the recording.
    pub recording: String,
    /// The first frame of the recording that belongs to the take.
    pub first_frame: u64,
    /// How many frames belong to the take.
    pub frames: u64,
    /// Where it starts in the song.
    pub start: Beats,
}

impl Default for Song {
    /// Every song starts with one guitar track.
    fn default() -> Self {
        let empty = Self::from_parts(Tempo::default(), None, Vec::new(), Vec::new(), 0);
        empty.with_track(Instrument::Guitar).0
    }
}

impl Marker {
    /// How many markers a song can have.
    pub const MOST: u8 = 20;
}

impl Clip {
    /// The take that plays.
    #[must_use]
    pub fn playing_take(&self) -> Option<&Take> {
        self.takes.iter().find(|take| take.id == self.playing)
    }
}

impl Song {
    /// A song from a file. `last_id` is the highest id in it.
    pub(crate) fn from_parts(
        tempo: Tempo,
        sample_rate: Option<f64>,
        tracks: Vec<Track>,
        markers: Vec<Marker>,
        last_id: u32,
    ) -> Self {
        Self { tempo, sample_rate, tracks, markers, last_id }
    }

    /// The same song, but it never gives out an id that `other` has used.
    #[must_use]
    pub fn with_ids_after(&self, other: &Self) -> Self {
        Self { last_id: self.last_id.max(other.last_id), ..self.clone() }
    }

    pub(crate) fn last_id(&self) -> u32 {
        self.last_id
    }

    /// Adds an empty track at the bottom. Returns its id too.
    #[must_use]
    pub fn with_track(&self, instrument: Instrument) -> (Self, u32) {
        let mut song = self.clone();
        let id = song.next_id();
        let name = song.free_name(instrument.name());
        let drums = (instrument == Instrument::Drums).then(Drums::default);
        song.tracks.push(Track {
            id,
            name,
            instrument,
            amp: AmpModel::newest(instrument),
            effects: vec![Effect::amp()],
            clips: Vec::new(),
            notes: Arc::default(),
            program: None,
            drums,
        });
        (song, id)
    }

    /// Takes a track out of the song. Its recordings stay on disk. Returns
    /// `None` if it doesn't exist or if it's the only one that you can record on.
    #[must_use]
    pub fn without_track(&self, track: u32) -> Option<Self> {
        let mut song = self.clone();
        song.tracks.retain(|other| other.id != track);
        let can_record = song.tracks.iter().any(|track| track.instrument.is_recorded());
        (song.tracks.len() < self.tracks.len() && can_record).then_some(song)
    }

    /// Gives a track a name of its own. Returns `None` if it doesn't exist.
    #[must_use]
    pub fn with_track_name(&self, track: u32, name: &str) -> Option<Self> {
        let mut song = self.clone();
        let index = song.tracks.iter().position(|other| other.id == track)?;
        // It may keep the name that it has.
        song.tracks[index].name.clear();
        let name = song.free_name(name);
        song.tracks[index].name = name;
        Some(song)
    }

    /// Changes what a track is for. Returns `None` if it doesn't exist, or if it
    /// would become the only track that can't be recorded or if it's a drum track.
    #[must_use]
    pub fn with_instrument(&self, track: u32, instrument: Instrument) -> Option<Self> {
        let mut song = self.clone();
        let track = song.tracks.iter_mut().find(|other| other.id == track)?;
        let is_drums = |instrument| instrument == Instrument::Drums;
        // Recordings would have nowhere to go.
        let loses_clips = !track.clips.is_empty() && !instrument.is_recorded();
        if is_drums(track.instrument) || is_drums(instrument) || loses_clips {
            return None;
        }
        if track.instrument != instrument {
            track.amp = AmpModel::newest(instrument);
        }
        track.instrument = instrument;
        song.tracks.iter().any(|track| track.instrument.is_recorded()).then_some(song)
    }

    /// Lets a track use another amp. Returns `None` if the instrument can't use it.
    #[must_use]
    pub fn with_amp(&self, track: u32, amp: AmpModel) -> Option<Self> {
        let mut song = self.clone();
        let track = song.tracks.iter_mut().find(|other| other.id == track)?;
        if track.amp != amp && !AmpModel::choices(track.instrument).contains(&amp) {
            return None;
        }
        track.amp = amp;
        Some(song)
    }

    /// Adds an effect at its usual place in the chain. Returns its id too, or `None` if the
    /// track doesn't exist or already has an amp.
    #[must_use]
    pub fn with_effect(&self, track: u32, kind: EffectKind) -> Option<(Self, u32)> {
        let mut song = self.clone();
        let id = if kind == EffectKind::Amp { Effect::AMP } else { song.next_id() };
        let effects = song.effects_mut(track)?;
        if effects.iter().any(|effect| effect.id == id) {
            return None;
        }
        let place = effects.iter().position(|other| other.kind > kind).unwrap_or(effects.len());
        effects.insert(place, Effect::new(id, kind));
        Some((song, id))
    }

    /// Takes an effect out of the chain. Returns `None` if it doesn't exist.
    #[must_use]
    pub fn without_effect(&self, track: u32, effect: u32) -> Option<Self> {
        let mut song = self.clone();
        let effects = song.effects_mut(track)?;
        let place = effects.iter().position(|other| other.id == effect)?;
        effects.remove(place);
        Some(song)
    }

    /// Moves an effect to a place in the chain, counted from 0. Returns `None` if it doesn't
    /// exist.
    #[must_use]
    pub fn with_moved_effect(&self, track: u32, effect: u32, to: usize) -> Option<Self> {
        let mut song = self.clone();
        let effects = song.effects_mut(track)?;
        let from = effects.iter().position(|other| other.id == effect)?;
        let moved = effects.remove(from);
        effects.insert(to.min(effects.len()), moved);
        Some(song)
    }

    /// Changes the settings of an effect. Returns `None` if it doesn't exist.
    #[must_use]
    pub fn with_changed_effect(
        &self,
        track: u32,
        effect: u32,
        change: impl FnOnce(&mut Effect),
    ) -> Option<Self> {
        let mut song = self.clone();
        change(song.effects_mut(track)?.iter_mut().find(|other| other.id == effect)?);
        Some(song)
    }

    /// The same song, but with the knobs of another state of it.
    #[must_use]
    pub fn with_knobs_of(&self, other: &Self) -> Self {
        let mut song = self.clone();
        for track in &mut song.tracks {
            let Some(others) = other.track(track.id).map(|other| &other.effects) else { continue };
            for effect in &mut track.effects {
                if let Some(other) = others.iter().find(|other| other.id == effect.id) {
                    effect.clone_from(other);
                }
            }
        }
        song
    }

    fn effects_mut(&mut self, track: u32) -> Option<&mut Vec<Effect>> {
        self.tracks.iter_mut().find(|other| other.id == track).map(|track| &mut track.effects)
    }

    /// Replaces the notes of a track, and their sound. Returns `None` if the track
    /// doesn't exist.
    #[must_use]
    pub fn with_notes(&self, track: u32, notes: Vec<Note>, program: Option<u8>) -> Option<Self> {
        let mut song = self.clone();
        let track = song.tracks.iter_mut().find(|other| other.id == track)?;
        track.notes = notes.into();
        track.program = program;
        Some(song)
    }

    /// Adds notes to the ones that a track has. Returns `None` if the track doesn't
    /// exist.
    #[must_use]
    pub fn with_more_notes(&self, track: u32, more: &[Note]) -> Option<Self> {
        let old = self.track(track)?;
        let mut notes: Vec<Note> = old.notes.iter().chain(more).copied().collect();
        notes.sort_by(|a, b| a.at.0.total_cmp(&b.at.0).then(a.pitch.cmp(&b.pitch)));
        self.with_notes(track, notes, old.program)
    }

    /// Replaces all grooves of a drum track, and gives them ids. Returns `None` if
    /// it isn't a drum track.
    #[must_use]
    pub fn with_grooves(&self, track: u32, mut grooves: Vec<Groove>) -> Option<Self> {
        let mut song = self.clone();
        for groove in &mut grooves {
            groove.id = song.next_id();
        }
        song.drums_mut(track)?.grooves = grooves;
        Some(song)
    }

    /// Finds a track.
    #[must_use]
    pub fn track(&self, id: u32) -> Option<&Track> {
        self.tracks.iter().find(|track| track.id == id)
    }

    /// Adds the passes of one recording to a track. Returns the id of their clip
    /// too, or `None` if the track doesn't exist. `playing` is the index of the one that
    /// plays. They join a clip if they mostly cover the same place as that clip,
    /// and make a new one if not.
    #[must_use]
    pub fn with_takes(
        &self,
        track: u32,
        sample_rate: f64,
        new: Vec<NewTake>,
        playing: usize,
    ) -> Option<(Self, u32)> {
        let mut song = self.clone();
        song.sample_rate = Some(sample_rate);
        let takes: Vec<Take> = new.into_iter().map(|take| song.numbered(take)).collect();
        let playing = takes.get(playing)?.clone();
        let index = song.tracks.iter().position(|other| other.id == track)?;

        let same_place = song.tracks[index].clips.iter().position(|clip| {
            clip.playing_take().is_some_and(|take| self.mostly_overlap(take, &playing, sample_rate))
        });
        let mut clip = match same_place {
            Some(place) => song.tracks[index].clips.remove(place),
            None => Clip { id: song.next_id(), takes: Vec::new(), playing: 0 },
        };
        clip.takes.extend(takes);
        clip.playing = playing.id;
        // Where clips overlap a little, the last one in the list plays.
        let id = clip.id;
        song.tracks[index].clips.push(clip);
        Some((song, id))
    }

    /// Lets another take of a clip play. Returns `None` if it doesn't exist.
    #[must_use]
    pub fn with_playing(&self, clip: u32, take: u32) -> Option<Self> {
        let mut song = self.clone();
        let clip =
            song.tracks.iter_mut().flat_map(|t| &mut t.clips).find(|other| other.id == clip)?;
        clip.takes.iter().find(|other| other.id == take)?;
        clip.playing = take;
        Some(song)
    }

    /// Adds a groove to a drum track. It gets shorter if another one starts before
    /// its end. Returns its id too, or `None` if there is no room.
    #[must_use]
    pub fn with_groove(
        &self,
        track: u32,
        start: Beats,
        bars: u32,
        pattern: Pattern,
    ) -> Option<(Self, u32)> {
        let mut song = self.clone();
        let id = song.next_id();
        let drums = song.drums_mut(track)?;
        drums.grooves.push(Groove { id, start, bars, pattern });
        song.drums_mut(track)?.fit(id).then_some((song, id))
    }

    /// Changes a groove. Returns `None` if it doesn't exist or has no room.
    #[must_use]
    pub fn with_changed_groove(
        &self,
        groove: u32,
        change: impl FnOnce(&mut Groove),
    ) -> Option<Self> {
        let mut song = self.clone();
        let mut all = song.tracks.iter_mut().filter_map(|track| track.drums.as_mut());
        let drums = all.find(|drums| drums.grooves.iter().any(|other| other.id == groove))?;
        change(drums.grooves.iter_mut().find(|other| other.id == groove)?);
        drums.fit(groove).then_some(song)
    }

    /// Changes the kit of a drum track. Returns `None` if it isn't one.
    #[must_use]
    pub fn with_changed_drums(&self, track: u32, change: impl FnOnce(&mut Drums)) -> Option<Self> {
        let mut song = self.clone();
        change(song.drums_mut(track)?);
        Some(song)
    }

    /// Finds a groove and its track.
    #[must_use]
    pub fn groove(&self, id: u32) -> Option<(&Track, &Groove)> {
        self.tracks.iter().find_map(|track| {
            let grooves = &track.drums.as_ref()?.grooves;
            Some((track, grooves.iter().find(|groove| groove.id == id)?))
        })
    }

    fn drums_mut(&mut self, track: u32) -> Option<&mut Drums> {
        self.tracks.iter_mut().find(|other| other.id == track)?.drums.as_mut()
    }

    /// Takes a clip or a groove out of the song. Its recordings stay on disk. Returns `None`
    /// if it doesn't exist.
    #[must_use]
    pub fn without_clip(&self, clip: u32) -> Option<Self> {
        let mut song = self.clone();
        let mut found = false;
        for track in &mut song.tracks {
            let grooves = track.drums.iter_mut().flat_map(|drums| &mut drums.grooves);
            found |= track.clips.iter().any(|other| other.id == clip);
            found |= grooves.into_iter().any(|other| other.id == clip);
            track.clips.retain(|other| other.id != clip);
            if let Some(drums) = &mut track.drums {
                drums.grooves.retain(|other| other.id != clip);
            }
        }
        found.then_some(song)
    }

    /// Gives a marker a name, or takes it away if the new one is empty. Returns
    /// nothing if there is no such marker.
    #[must_use]
    pub fn with_marker_named(&self, number: u8, name: &str) -> Option<Self> {
        let mut song = self.clone();
        let marker = song.markers.iter_mut().find(|marker| marker.number == number)?;
        let name = name.trim();
        marker.name = (!name.is_empty()).then(|| name.to_owned());
        Some(song)
    }

    /// Sets a marker with the lowest free number, or removes the one that is
    /// already there. Returns `None` if all numbers are used.
    #[must_use]
    pub fn with_marker_toggled(&self, start: Beats) -> Option<Self> {
        let mut song = self.clone();
        song.markers.retain(|marker| marker.start != start);
        if song.markers.len() == self.markers.len() {
            let is_free = |number: &u8| self.markers.iter().all(|m| m.number != *number);
            let number = (1..=Marker::MOST).find(is_free)?;
            song.markers.push(Marker { number, start, name: None });
            song.markers.sort_by_key(|marker| marker.number);
        }
        Some(song)
    }

    /// Changes the speed. Recordings keep their bar but aren't stretched.
    #[must_use]
    pub fn with_tempo(&self, tempo: Tempo) -> Self {
        Self { tempo, ..self.clone() }
    }

    /// "Guitar", and then "Guitar 2" and so on.
    fn free_name(&self, name: &str) -> String {
        let is_free = |name: &String| self.tracks.iter().all(|track| track.name != *name);
        let mut free = name.to_owned();
        let mut number = 2;
        while !is_free(&free) {
            free = format!("{name} {number}");
            number += 1;
        }
        free
    }

    fn numbered(&mut self, take: NewTake) -> Take {
        Take {
            id: self.next_id(),
            recording: take.recording,
            first_frame: take.first_frame,
            frames: take.frames,
            start: take.start,
        }
    }

    fn next_id(&mut self) -> u32 {
        self.last_id += 1;
        self.last_id
    }

    fn mostly_overlap(&self, a: &Take, b: &Take, sample_rate: f64) -> bool {
        let range = |take: &Take| {
            let start = self.tempo.to_frames(take.start, sample_rate);
            (start, start + take.frames.cast_signed())
        };
        let ((a_start, a_end), (b_start, b_end)) = (range(a), range(b));
        let shared = a_end.min(b_end) - a_start.max(b_start);
        let shorter = (a_end - a_start).min(b_end - b_start);
        shared * 2 >= shorter
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;
    /// Two seconds, which is a bar at the standard tempo.
    const BAR: u64 = 96_000;

    fn take(bar: f64, bars: u64) -> NewTake {
        let start = Beats(bar * 4.0);
        NewTake { recording: "1.wav".to_owned(), first_frame: 0, frames: bars * BAR, start }
    }

    /// Records on the first track.
    fn record(song: &Song, takes: Vec<NewTake>, playing: usize) -> Song {
        song.with_takes(song.tracks[0].id, RATE, takes, playing).unwrap().0
    }

    #[test]
    fn a_second_try_at_the_same_place_joins_the_clip_and_plays() {
        // arrange
        let song = record(&Song::default(), vec![take(0.0, 4)], 0);

        // act
        let song = record(&song, vec![take(0.0, 3)], 0);

        // assert
        assert_eq!(song.tracks[0].clips.len(), 1);
        assert_eq!(song.tracks[0].clips[0].takes.len(), 2);
        assert_eq!(song.tracks[0].clips[0].playing, song.tracks[0].clips[0].takes[1].id);
    }

    #[test]
    fn a_recording_somewhere_else_makes_a_new_clip() {
        // arrange
        let song = record(&Song::default(), vec![take(0.0, 4)], 0);

        // act
        let song = record(&song, vec![take(3.0, 4)], 0);

        // assert
        assert_eq!(song.tracks[0].clips.len(), 2);
    }

    #[test]
    fn an_older_take_can_play_again() {
        // arrange
        let song = record(&Song::default(), vec![take(0.0, 4), take(0.0, 4)], 1);
        let (clip, first) = (song.tracks[0].clips[0].id, song.tracks[0].clips[0].takes[0].id);

        // act
        let changed = song.with_playing(clip, first).unwrap();
        let unknown = song.with_playing(clip, 99);

        // assert
        assert_eq!(changed.tracks[0].clips[0].playing, first);
        assert_eq!(unknown, None);
    }

    #[test]
    fn a_marker_keeps_its_number_when_others_come_and_go() {
        // arrange
        let toggle = |song: Song, beat| song.with_marker_toggled(Beats(beat)).unwrap();
        let song = toggle(toggle(Song::default(), 16.0), 32.0);

        // act
        let song = toggle(toggle(song, 16.0), 0.0);

        // assert
        let marker = |number, beat| Marker { number, start: Beats(beat), name: None };
        assert_eq!(song.markers, [marker(1, 0.0), marker(2, 32.0)]);
    }

    #[test]
    fn a_marker_can_have_a_name() {
        // arrange
        let song = Song::default().with_marker_toggled(Beats(32.0)).unwrap();

        // act
        let named = song.with_marker_named(1, "  Chorus ").unwrap();
        let nameless = named.with_marker_named(1, " ").unwrap();

        // assert
        assert_eq!(named.markers[0].name.as_deref(), Some("Chorus"));
        assert_eq!(nameless, song);
        assert_eq!(song.with_marker_named(2, "Verse"), None);
    }

    #[test]
    fn there_are_twenty_markers_at_most() {
        // arrange
        let full = (0..20_u8).fold(Song::default(), |song, bar| {
            song.with_marker_toggled(Beats(f64::from(bar))).unwrap()
        });

        // act
        let one_more = full.with_marker_toggled(Beats(99.0));

        // assert
        assert_eq!(one_more, None);
    }

    #[test]
    fn a_second_guitar_gets_a_name_of_its_own() {
        // act
        let (song, _) = Song::default().with_track(Instrument::Guitar);
        let (song, _) = song.with_track(Instrument::Bass);
        let (song, _) = song.with_track(Instrument::Guitar);

        // assert
        let names: Vec<_> = song.tracks.iter().map(|track| track.name.as_str()).collect();
        assert_eq!(names, ["Guitar", "Guitar 2", "Bass", "Guitar 3"]);
    }

    #[test]
    fn takes_on_another_track_dont_join() {
        // arrange
        let song = record(&Song::default(), vec![take(0.0, 4)], 0);
        let (song, bass) = song.with_track(Instrument::Bass);

        // act
        let (song, _) = song.with_takes(bass, RATE, vec![take(0.0, 4)], 0).unwrap();

        // assert
        let takes = song.tracks.iter().map(|track| track.clips[0].takes.len());
        assert!(takes.eq([1, 1]));
    }

    fn beat() -> Pattern {
        Pattern { bars: 1, hits: vec![] }
    }

    #[test]
    fn a_groove_ends_where_the_next_one_starts() {
        // arrange
        let (song, drums) = Song::default().with_track(Instrument::Drums);
        let (song, _) = song.with_groove(drums, Beats(16.0), 4, beat()).unwrap();

        // act
        let (song, first) = song.with_groove(drums, Beats(0.0), 8, beat()).unwrap();
        let inside = song.with_groove(drums, Beats(20.0), 1, beat());
        let longer = song.with_changed_groove(first, |groove| groove.bars = 9).unwrap();

        // assert
        assert_eq!(song.groove(first).unwrap().1.bars, 4);
        assert_eq!(inside, None);
        assert_eq!(longer.groove(first).unwrap().1.bars, 4);
    }

    #[test]
    fn a_song_keeps_a_track_to_record_on() {
        // arrange
        let (song, _) = Song::default().with_track(Instrument::Drums);

        // act
        let result = song.without_track(song.tracks[0].id);

        // assert
        assert_eq!(result, None);
    }

    #[test]
    fn the_last_track_stays() {
        // arrange
        let song = Song::default();

        // act
        let result = song.without_track(song.tracks[0].id);

        // assert
        assert_eq!(result, None);
    }

    #[test]
    fn ids_are_never_used_twice() {
        // arrange
        let song = record(&Song::default(), vec![take(0.0, 4)], 0);
        let removed = song.tracks[0].clips[0].id;

        // act
        let song = song.without_clip(removed).unwrap();
        let song = record(&song, vec![take(0.0, 4)], 0);

        // assert
        assert_ne!(song.tracks[0].clips[0].id, removed);
    }
}
