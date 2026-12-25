//! Shares work between cores.
//!
//! Work may share out parts of itself again. All of it together never uses more threads than there
//! are cores for, and a core whose work is done helps with what others share out from then on.

use std::num::NonZero;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, OnceLock};
use std::{iter, thread};

/// Number of cores that are left free for others.
const FREE_CORES: usize = 2;

/// Number of helpers that nobody uses now.
static HELPERS: LazyLock<AtomicUsize> = LazyLock::new(|| {
    let cores = thread::available_parallelism().map_or(1, NonZero::get);
    AtomicUsize::new(cores.saturating_sub(FREE_CORES + 1))
});

/// The right to use one more core, which ends when this is dropped.
struct Helper;

impl Helper {
    /// Returns a helper if there is one that nobody uses.
    fn take() -> Option<Self> {
        let one_less = |free: usize| free.checked_sub(1);
        let taken = HELPERS.try_update(Ordering::Relaxed, Ordering::Relaxed, one_less);
        taken.ok().map(|_| Self)
    }
}

impl Drop for Helper {
    /// Lets others use it.
    fn drop(&mut self) {
        HELPERS.fetch_add(1, Ordering::Relaxed);
    }
}

/// Does the same work for each item on all cores that are free, and returns the results in the order
/// of the items.
pub fn in_parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let most = items.len().saturating_sub(1);
    let helpers = iter::from_fn(Helper::take).take(most).collect();
    share_out(items, helpers, work)
}

/// Does some work on all cores that are free, and everything that waits for it in a topological order:
/// each step as soon as the last work that it needs is done. Every step comes with the places of what
/// it needs. Those that need nothing come last. The results are in the order of the steps.
pub fn in_order<W: Sync, S: Sync, R: Send + Sync>(
    all: &[W],
    steps: &[(S, Vec<usize>)],
    work: impl Fn(&W) + Sync,
    finish: impl Fn(&S) -> R + Sync,
) -> Vec<R> {
    let mut waiting = vec![Vec::new(); all.len()];
    for (step, (_, needs)) in steps.iter().enumerate() {
        needs.iter().for_each(|need| waiting[*need].push(step));
    }
    let missing = steps.iter().map(|(_, needs)| AtomicUsize::new(needs.len()));
    let missing: Vec<_> = missing.collect();
    let results: Vec<_> = steps.iter().map(|_| OnceLock::new()).collect();
    let places: Vec<_> = (0..all.len()).collect();
    in_parallel(&places, |place| {
        work(&all[*place]);
        let waiting = waiting[*place].iter().copied();
        let ready = waiting.filter(|step| missing[*step].fetch_sub(1, Ordering::AcqRel) == 1);
        in_parallel(&ready.collect::<Vec<_>>(), |step| {
            results[*step].get_or_init(|| finish(&steps[*step].0));
        });
    });
    let results = results.into_iter().map(OnceLock::into_inner).zip(steps);
    let results = results.map(|(result, (step, _))| result.unwrap_or_else(|| finish(step)));
    results.collect()
}

/// Does the same work for each item, with one more thread for each helper. Each takes the next item
/// as soon as it is done with its last one, and a helper is free again when there is none.
fn share_out<T: Sync, R: Send, H: Send>(
    items: &[T],
    helpers: Vec<H>,
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let take = || {
        let places = iter::repeat_with(|| next.fetch_add(1, Ordering::Relaxed));
        let own = places.map_while(|place| Some((place, work(items.get(place)?))));
        own.collect::<Vec<_>>()
    };
    let help = |helper: H| {
        let found = take();
        drop(helper);
        found
    };
    let mut found = thread::scope(|scope| {
        let threads = helpers.into_iter().map(|one| scope.spawn(|| help(one)));
        let threads: Vec<_> = threads.collect();
        let mut found = take();
        for thread in threads {
            found.extend(thread.join().expect("the work does not panic"));
        }
        found
    });
    found.sort_by_key(|(place, _)| *place);
    found.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests;
