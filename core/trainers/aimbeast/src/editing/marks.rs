//! Which changes have put spawn points for bots into a map, and which have taken some away (docs/builder.md).

use crate::file::format::{FString, Tag};

/// A spawn point for bots.
#[derive(Debug, Clone)]
pub(crate) struct Host {
    /// Its class, if the map names one.
    pub class: Option<FString>,
    /// The fields that say where it is.
    pub place: Vec<Tag>,
    /// The group of its bots.
    pub group: i32,
}

/// A spawn point that is gone.
#[derive(Debug, Clone)]
struct Gone {
    /// What it was.
    host: Host,
    /// The change that has made it.
    made: Option<usize>,
    /// The change that has taken it away.
    by: usize,
}

/// What the changes of a copy have done with the spawn points for bots.
#[derive(Debug, Default)]
pub(crate) struct Marks {
    /// The position of the change that is made now.
    pub now: usize,
    /// The change that has made each spawn point. The ones behind the end of this list were made in another way.
    made: Vec<Option<usize>>,
    /// Those that are gone because others took their place.
    gone: Vec<Gone>,
}

impl Marks {
    /// Returns the change that has made a spawn point.
    pub fn of(&self, index: usize) -> Option<usize> {
        self.made.get(index).copied().flatten()
    }

    /// Remembers that a change has made a spawn point.
    pub fn make(&mut self, index: usize, change: Option<usize>) {
        self.made.truncate(index);
        self.made.resize(index, None);
        self.made.push(change);
    }

    /// Forgets a spawn point.
    pub fn forget(&mut self, index: usize) {
        if index < self.made.len() {
            self.made.remove(index);
        }
    }

    /// Remembers what a spawn point was that the change now takes away.
    pub fn retire(&mut self, index: usize, host: Host) {
        self.gone.push(Gone {
            host,
            made: self.of(index),
            by: self.now,
        });
    }

    /// Returns the spawn points that a change has taken away in the order that they had, each with the change that has
    /// made it. Those that it had made itself are gone for good.
    pub fn take_back(&mut self, change: usize) -> Vec<(Host, Option<usize>)> {
        self.gone.retain(|gone| gone.made != Some(change));
        let gone = std::mem::take(&mut self.gone);
        let (back, others) = gone.into_iter().partition(|gone| gone.by == change);
        self.gone = others;
        let back: Vec<Gone> = back;
        back.into_iter()
            .rev()
            .map(|gone| (gone.host, gone.made))
            .collect()
    }
}
