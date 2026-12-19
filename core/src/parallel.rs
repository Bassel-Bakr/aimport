//! Shares work between cores.
//!
//! Work may share out parts of itself again. All of it together never uses more threads than there
//! are cores for, and a core whose work is done helps with what others share out from then on.

use std::iter;
use std::num::NonZero;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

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

/// Tests for the order of the results and the number of threads.
#[cfg(test)]
mod tests {
    use super::*;

    /// The results are in the order of the items with any number of threads.
    #[test]
    fn threads_do_not_change_the_order() {
        let items: Vec<_> = (0..100).collect();
        let expected: Vec<_> = items.iter().map(|item| item * 2).collect();
        for helpers in [0, 1, 6] {
            let found = share_out(&items, vec![(); helpers], |item| item * 2);
            assert_eq!(found, expected);
        }
        assert!(share_out(&[], vec![()], |item: &i32| *item).is_empty());
    }

    /// Work that shares out parts of itself gives the same results, and never runs on more threads
    /// than there are cores for.
    #[test]
    fn parts_of_work_share_the_cores() {
        let [now, most] = [const { AtomicUsize::new(0) }; 2];
        let count = |item: &usize| {
            most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            thread::sleep(std::time::Duration::from_micros(200));
            now.fetch_sub(1, Ordering::SeqCst);
            item + 1
        };
        let items: Vec<_> = (0..40).collect();
        let sums = in_parallel(&items, |_| in_parallel(&items, count).iter().sum::<usize>());
        assert_eq!(sums, vec![820; 40]);
        let cores = thread::available_parallelism().map_or(1, NonZero::get);
        assert!(most.into_inner() <= cores);
    }
}
