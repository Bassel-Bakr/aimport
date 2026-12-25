//! Looks at all scenarios, so that the page can compare them (docs/app.md, "Similar").

use super::catalog::Found;
use contracts::scene::Traits;
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;
use std::{fs, thread};

/// What a scenario looks like.
#[derive(Debug, Clone, Serialize)]
pub struct Look {
    /// What the player sees.
    pub traits: Traits,
    /// Its tags for a search.
    pub tags: Vec<String>,
}

/// What a file looked like, and when it was changed before that.
type Known = (Option<SystemTime>, Option<Look>);

/// Remembers what all files look like.
#[derive(Default)]
pub struct Likes(Mutex<HashMap<PathBuf, Known>>);

impl Likes {
    /// Returns what each scenario looks like, if that is known. Only new files and those that have changed are looked at.
    pub fn of(
        &self,
        all: &[Arc<Found>],
        look: impl Fn(&Found) -> Option<Look> + Sync,
    ) -> Vec<Option<Look>> {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let times: Vec<_> = all.iter().map(|found| changed(found)).collect();
        let is_new = |(found, time): &(&Arc<Found>, &Option<SystemTime>)| {
            known.get(&found.path).is_none_or(|(old, _)| old != *time)
        };
        let fresh: Vec<_> = all.iter().zip(&times).filter(is_new).collect();
        for (index, look) in spread(&fresh, |(found, _)| look(found)) {
            let (found, time) = fresh[index];
            known.insert(found.path.clone(), (*time, look));
        }
        let looks = all.iter().map(|found| known.get(&found.path));
        looks.map(|look| look?.1.clone()).collect()
    }
}

/// Returns when a file was changed, if that is known.
fn changed(found: &Found) -> Option<SystemTime> {
    fs::metadata(&found.path).ok()?.modified().ok()
}

/// Does the same with everything in a list, on half of the processor, and returns the results with their positions.
fn spread<T: Sync, U: Send>(all: &[T], work: impl Fn(&T) -> U + Sync) -> Vec<(usize, U)> {
    let threads = thread::available_parallelism().map_or(1, |all| all.get().div_ceil(2));
    let next = AtomicUsize::new(0);
    let run = || {
        let numbers = std::iter::repeat_with(|| next.fetch_add(1, Ordering::Relaxed));
        let mine = numbers.map_while(|index| Some((index, work(all.get(index)?))));
        mine.collect::<Vec<_>>()
    };
    thread::scope(|scope| {
        let threads: Vec<_> = (0..threads).map(|_| scope.spawn(run)).collect();
        let done = threads
            .into_iter()
            .flat_map(|it| it.join().unwrap_or_default());
        done.collect()
    })
}
