//! Remembers results that take long to work out.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

/// Results by everything that they depend on, written as text.
pub struct Memory<V>(Mutex<BTreeMap<String, Arc<OnceLock<V>>>>);

impl<V: Clone> Default for Memory<V> {
    /// Starts with nothing.
    fn default() -> Self {
        Self::new()
    }
}

impl<V: Clone> Memory<V> {
    /// Starts with nothing.
    pub const fn new() -> Self {
        Self(Mutex::new(BTreeMap::new()))
    }

    /// Returns the result for a key. Only the first one who asks for it does the work, and others who
    /// ask at the same time wait for that.
    pub fn get(&self, key: String, work: impl FnOnce() -> V) -> V {
        self.place(key).get_or_init(work).clone()
    }

    /// Returns the place for the result for a key.
    fn place(&self, key: String) -> Arc<OnceLock<V>> {
        let mut places = self.0.lock().expect("nothing here panics");
        Arc::clone(places.entry(key).or_default())
    }
}

#[cfg(test)]
mod tests;
