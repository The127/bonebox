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
            self.current = state;
        }
        state.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Tempo;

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
