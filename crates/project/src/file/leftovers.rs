use std::collections::HashMap;

use serde_json::{Map, Value};

pub(super) type Extra = Map<String, Value>;

/// What a newer version of the app wrote and this one doesn't know.
///
/// It's kept by the place where it was. If you undo something, it's still here, so it
/// comes back together with what it belongs to.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Leftovers {
    fields: HashMap<String, Extra>,
    /// Whole things in a list, with their place in it.
    things: HashMap<String, Vec<(usize, Value)>>,
}

impl Leftovers {
    pub(super) fn keep_fields(&mut self, place: String, extra: Extra) {
        if !extra.is_empty() {
            self.fields.insert(place, extra);
        }
    }

    pub(super) fn keep_thing(&mut self, list: &str, index: usize, thing: Value) {
        self.things.entry(list.to_owned()).or_default().push((index, thing));
    }

    pub(super) fn fields(&self, place: &str) -> Extra {
        self.fields.get(place).cloned().unwrap_or_default()
    }

    /// Puts the unknown things back to where they were in a list.
    pub(super) fn put_back<T>(&self, list: &str, into: &mut Vec<T>, wrap: impl Fn(Value) -> T) {
        for (index, thing) in self.things.get(list).into_iter().flatten() {
            into.insert((*index).min(into.len()), wrap(thing.clone()));
        }
    }

    /// Adds what is in another state of the same song. Where both have something, the other
    /// one counts.
    pub(crate) fn absorb(&mut self, other: Self) {
        self.fields.extend(other.fields);
        self.things.extend(other.things);
    }

    /// Whether something is missing on the screen or in the sound.
    pub(crate) fn has_things(&self) -> bool {
        !self.things.is_empty()
    }
}
