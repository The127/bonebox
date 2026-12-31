use std::sync::Arc;

use crate::Song;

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
    before: Option<usize>,
    /// The branch that redo follows, which is the one used last.
    after: Option<usize>,
}

impl History {
    /// Starts with one state.
    #[must_use]
    pub fn new(song: Song) -> Self {
        Self { states: vec![State { song: Arc::new(song), before: None, after: None }], current: 0 }
    }

    /// The song as it is now.
    #[must_use]
    pub fn song(&self) -> &Arc<Song> {
        &self.states[self.current].song
    }

    /// Goes on with a changed song.
    pub fn change(&mut self, song: Song) {
        let next = self.states.len();
        self.states.push(State { song: Arc::new(song), before: Some(self.current), after: None });
        self.states[self.current].after = Some(next);
        self.current = next;
    }

    /// Changes the song without a step to undo.
    pub fn amend(&mut self, song: Song) {
        self.states[self.current].song = Arc::new(song);
    }

    /// Goes one step back. Returns `false` at the first state.
    pub fn undo(&mut self) -> bool {
        self.go(self.states[self.current].before)
    }

    /// Goes one step forward again. Returns `false` at the last state.
    pub fn redo(&mut self) -> bool {
        self.go(self.states[self.current].after)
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
            let before = Arc::clone(self.song());
            self.current = state;
            // Undo never turns a knob.
            let song = self.song().with_knobs_of(&before);
            self.amend(song);
        }
        state.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EffectKind, Tempo};

    fn at(tempo: f64) -> Song {
        Song::default().with_tempo(Tempo(tempo))
    }

    #[test]
    fn undo_and_redo_walk_through_the_changes() {
        // arrange
        let mut history = History::new(at(100.0));
        history.change(at(110.0));
        history.change(at(120.0));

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
    fn undo_brings_back_an_effect_and_never_turns_a_knob() {
        // arrange
        let song = Song::default();
        let track = song.tracks[0].id;
        let mut history = History::new(song);
        let (song, delay) = history.song().with_effect(track, EffectKind::Delay).unwrap();
        history.change(song);
        let (song, reverb) = history.song().with_effect(track, EffectKind::Reverb).unwrap();
        history.change(song);
        let turned = |effect: &mut crate::Effect| *effect.knob_mut("mix").unwrap() = 9.0;
        let song = history.song().with_changed_effect(track, delay, turned).unwrap();
        history.amend(song);
        history.change(history.song().without_effect(track, reverb).unwrap());

        // act
        history.undo();
        let with_reverb = history.song().tracks[0].effects.clone();
        history.undo();
        let without = history.song().tracks[0].effects.clone();

        // assert
        let ids = |effects: &[crate::Effect]| effects.iter().map(|e| e.id).collect::<Vec<_>>();
        assert_eq!(ids(&with_reverb), [crate::Effect::AMP, delay, reverb]);
        assert_eq!(ids(&without), [crate::Effect::AMP, delay]);
        assert_eq!(without[1].named_knobs().last(), Some(("mix", 9.0)));
    }

    #[test]
    fn redo_follows_the_newest_branch() {
        // arrange
        let mut history = History::new(at(100.0));
        history.change(at(110.0));
        history.undo();
        history.change(at(120.0));

        // act
        history.undo();
        history.redo();

        // assert
        assert_eq!(history.song().tempo, Tempo(120.0));
        assert!(!history.can_redo());
    }
}
