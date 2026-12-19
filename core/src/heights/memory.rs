//! Remembers results that take long to work out.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

/// Results by everything that they depend on, written as text.
pub struct Memory<V>(Mutex<BTreeMap<String, Arc<OnceLock<V>>>>);

impl<V: Copy> Memory<V> {
    /// Starts with nothing.
    pub const fn new() -> Self {
        Self(Mutex::new(BTreeMap::new()))
    }

    /// Returns the result for a key. Only the first one who asks for it does the work, and others who
    /// ask at the same time wait for that.
    pub fn get(&self, key: String, work: impl FnOnce() -> V) -> V {
        *self.place(key).get_or_init(work)
    }

    /// Returns the place for the result for a key.
    fn place(&self, key: String) -> Arc<OnceLock<V>> {
        let mut places = self.0.lock().expect("nothing here panics");
        Arc::clone(places.entry(key).or_default())
    }
}

/// Tests for what is worked out again.
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::thread;

    /// Each result is worked out once, also if many ask for it at the same time.
    #[test]
    fn results_are_worked_out_once() {
        let (memory, count) = (Memory::new(), AtomicU32::new(0));
        let ask = |key: &str, result: u32| {
            memory.get(key.to_owned(), || {
                count.fetch_add(1, Ordering::Relaxed);
                thread::sleep(std::time::Duration::from_millis(5));
                result
            })
        };
        thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| assert_eq!(ask("one", 1), 1));
            }
        });
        assert_eq!([ask("two", 2), ask("one", 3)], [2, 1]);
        assert_eq!(count.into_inner(), 2);
    }
}
