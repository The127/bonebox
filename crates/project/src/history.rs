use std::collections::BTreeMap;
use std::sync::Arc;

use crate::{Settings, Song};

/// All states the song had since it was opened, as a tree. If you undo and do
/// something else, the first attempt stays as another branch.
#[derive(Debug)]
pub struct History {
    states: Vec<State>,
    current: usize,
}

#[derive(Debug)]
struct State {
    song: Arc<Song>,
    /// By the id of the track.
    settings: BTreeMap<u32, Settings>,
    before: Option<usize>,
    /// The branch that redo follows, which is the one used last.
    after: Option<usize>,
}

impl History {
    /// Starts with one state. The settings are by the id of the track.
    #[must_use]
    pub fn new(song: Song, settings: BTreeMap<u32, Settings>) -> Self {
        Self {
            states: vec![State { song: Arc::new(song), settings, before: None, after: None }],
            current: 0,
        }
    }

    /// The song as it is now.
    #[must_use]
    pub fn song(&self) -> &Arc<Song> {
        &self.states[self.current].song
    }

    /// How the tracks are set now, by their id.
    #[must_use]
    pub fn settings(&self) -> &BTreeMap<u32, Settings> {
        &self.states[self.current].settings
    }

    /// Goes on with a changed song.
    pub fn change(&mut self, song: Arc<Song>, settings: BTreeMap<u32, Settings>) {
        let next = self.states.len();
        self.states.push(State { song, settings, before: Some(self.current), after: None });
        self.states[self.current].after = Some(next);
        self.current = next;
    }

    /// Changes the song without a step to undo.
    pub fn amend(&mut self, song: Arc<Song>, settings: BTreeMap<u32, Settings>) {
        let current = &mut self.states[self.current];
        current.song = song;
        current.settings = settings;
    }

    /// Goes one step back. Returns `false` at the first state.
    pub fn undo(&mut self) -> bool {
        self.go(self.states[self.current].before)
    }

    /// Goes one step forward again. Returns `false` at the last state.
    pub fn redo(&mut self) -> bool {
        self.go(self.states[self.current].after)
    }

    /// A number for the state that the song is in. Each change gets a new one.
    #[must_use]
    pub fn state(&self) -> usize {
        self.current
    }

    /// Whether there is a step back.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.states[self.current].before.is_some()
    }

    /// Whether there is a step forward.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.states[self.current].after.is_some()
    }

    fn go(&mut self, state: Option<usize>) -> bool {
        if let Some(state) = state {
            self.current = state;
        }
        state.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Instrument, Socket, Tempo};

    fn starting_at(tempo: f64) -> History {
        History::new(Song::default().with_tempo(Tempo(tempo)), BTreeMap::new())
    }

    fn change_tempo(history: &mut History, tempo: f64) {
        let song = history.song().with_tempo(Tempo(tempo));
        history.change(Arc::new(song), history.settings().clone());
    }

    #[test]
    fn undo_and_redo_walk_through_the_changes() {
        // arrange
        let mut history = starting_at(100.0);
        change_tempo(&mut history, 110.0);
        change_tempo(&mut history, 120.0);

        // act
        history.undo();
        history.undo();
        let further = history.undo();
        history.redo();

        // assert
        assert!(!further);
        assert_eq!(history.song().tempo, Tempo(110.0));
    }

    #[test]
    fn undo_brings_back_the_settings() {
        // arrange
        let track = 1;
        let quiet = Settings::for_instrument(Instrument::Guitar, Socket::One);
        let loud = Settings { volume: 9.0, ..quiet };
        let mut history = History::new(Song::default(), BTreeMap::from([(track, quiet)]));
        history.change(Arc::clone(history.song()), BTreeMap::from([(track, loud)]));

        // act
        history.undo();

        // assert
        assert_eq!(history.settings()[&track], quiet);
    }

    #[test]
    fn redo_follows_the_newest_branch() {
        // arrange
        let mut history = starting_at(100.0);
        change_tempo(&mut history, 110.0);
        history.undo();
        change_tempo(&mut history, 120.0);

        // act
        history.undo();
        history.redo();

        // assert
        assert_eq!(history.song().tempo, Tempo(120.0));
        assert!(!history.can_redo());
    }
}
