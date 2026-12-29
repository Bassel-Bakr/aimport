//! Lists in which several parts of a simulation write down in which order they set and stop timers that run together (docs/logic.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use std::sync::{Arc, Mutex, PoisonError};

/// When a timer runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum When {
    /// At a time. That it never comes means that somebody has stopped the timer.
    At(f64),
    /// As soon as timers run again.
    Soon,
    /// It runs now, and then again at a time unless somebody stops it or sets it anew meanwhile.
    Again(f64),
    /// As before, but it belongs to the part with this number from now on.
    Passed(usize),
}

/// What a part has done with a timer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entry {
    /// The number of the part, and that of its timer.
    pub name: [usize; 2],
    /// When it runs.
    pub when: When,
}

/// What several parts have written.
#[derive(Debug, Default)]
struct Page {
    /// The entries, the first one first.
    entries: Vec<Entry>,
    /// How many timers without a name have got a number.
    count: usize,
}

/// A list that several parts share, each with a number of its own. The default one writes nothing down.
#[derive(Debug, Clone, Default)]
pub struct Ledger {
    /// What they have written, if somebody wants to know it.
    page: Option<Arc<Mutex<Page>>>,
    /// The number of the part that writes with this one.
    part: usize,
}

impl Ledger {
    /// Returns a new list.
    pub fn new() -> Self {
        Self {
            page: Some(Arc::default()),
            part: 0,
        }
    }

    /// Returns the same list for a part with another number.
    pub fn of(&self, part: usize) -> Self {
        Self {
            page: self.page.clone(),
            part,
        }
    }

    /// Does something with what is written, if somebody wants to know it.
    fn write(&self, act: impl FnOnce(&mut Page)) {
        if let Some(page) = &self.page {
            act(&mut page.lock().unwrap_or_else(PoisonError::into_inner));
        }
    }

    /// Writes down when a timer runs.
    fn note(&self, timer: usize, when: When) {
        let name = [self.part, timer];
        self.write(|page| page.entries.extend([Entry { name, when }]));
    }

    /// Sets a timer to a time, or stops it if that never comes.
    pub fn set(&self, timer: usize, due: f64) {
        self.note(timer, When::At(due));
    }

    /// Lets a timer that runs now run again at a time.
    pub fn again(&self, timer: usize, due: f64) {
        self.note(timer, When::Again(due));
    }

    /// Gives a timer to the part that writes with another one, in which it has the same number.
    pub fn pass(&self, timer: usize, to: &Self) {
        self.note(timer, When::Passed(to.part));
    }

    /// Lets a timer run as soon as timers run again.
    pub fn soon(&self, timer: usize) {
        self.note(timer, When::Soon);
    }

    /// Sets another timer that nobody can stop.
    pub fn add(&self, when: When) {
        self.write(|page| {
            page.count += 1;
            let name = [self.part, page.count];
            page.entries.extend([Entry { name, when }]);
        });
    }

    /// Takes everything out of the list.
    pub fn take(&self, tell: impl FnMut(Entry)) {
        self.write(|page| page.entries.drain(..).for_each(tell));
    }
}
