//! Which changes have put something into a map, and which have taken spawn points for bots away (docs/builder.md).

use std::collections::BTreeMap;

use crate::file::format::{FString, Tag};

/// An item of a map without its list.
#[derive(Debug, Clone)]
pub(crate) struct Host {
    /// Its class, if the map names one.
    pub class: Option<FString>,
    /// The fields that say where it is.
    pub place: Vec<Tag>,
    /// The group of its bots, if it is a spawn point for them.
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

/// What a change has copied.
#[derive(Debug, Clone)]
pub(crate) struct Copied {
    /// The position of the change.
    pub by: usize,
    /// The list of the item.
    pub list: String,
    /// The item.
    pub host: Host,
}

/// What the changes of a copy have done with its map.
#[derive(Debug, Default)]
pub(crate) struct Marks {
    /// The position of the change that is made now.
    pub now: usize,
    /// The change that has made each item of a list. The ones behind the end of such a row were made in another way.
    made: BTreeMap<String, Vec<Option<usize>>>,
    /// What changes have copied.
    pub models: Vec<Copied>,
    /// Those that are gone because others took their place.
    gone: Vec<Gone>,
}

impl Marks {
    /// Returns the change that has made an item of a list.
    pub fn of(&self, list: &str, index: usize) -> Option<usize> {
        self.made.get(list)?.get(index).copied().flatten()
    }

    /// Remembers that a change has made an item, which is the last one of its list.
    pub fn make(&mut self, list: &str, index: usize, change: Option<usize>) {
        let made = self.made.entry(list.to_owned()).or_default();
        made.truncate(index);
        made.resize(index, None);
        made.push(change);
    }

    /// Forgets an item of a list.
    pub fn forget(&mut self, list: &str, index: usize) {
        let made = self.made.get_mut(list);
        if let Some(made) = made.filter(|made| index < made.len()) {
            made.remove(index);
        }
    }

    /// Remembers what a spawn point was that the change now takes away.
    pub fn retire(&mut self, list: &str, index: usize, host: Host) {
        self.gone.push(Gone {
            host,
            made: self.of(list, index),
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
