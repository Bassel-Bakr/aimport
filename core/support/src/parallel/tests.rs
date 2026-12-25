//! Tests for the order of the results and the number of threads.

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

/// Each step comes once, after everything that it needs.
#[test]
fn steps_come_after_what_they_need() {
    let done: Vec<_> = (0..20).map(|_| AtomicUsize::new(0)).collect();
    let needs = |step: usize| vec![step % 20, step * 7 % 20, step * 3 % 20];
    let steps: Vec<_> = (0..200).map(|step| (step, needs(step))).collect();
    let finished = AtomicUsize::new(0);
    let work = |place: &usize| {
        done[*place].fetch_add(1, Ordering::SeqCst);
    };
    let finish = |step: &usize| {
        finished.fetch_add(1, Ordering::SeqCst);
        let counts = needs(*step).into_iter();
        let counts: Vec<_> = counts
            .map(|need| done[need].load(Ordering::SeqCst))
            .collect();
        (*step, counts)
    };
    let found = in_order(&(0..20).collect::<Vec<_>>(), &steps, work, finish);
    let expected: Vec<_> = (0..200).map(|step| (step, vec![1; 3])).collect();
    assert_eq!(found, expected);
    assert_eq!(finished.into_inner(), steps.len());
}

/// A step that needs nothing is done too.
#[test]
fn steps_may_need_nothing() {
    let steps = [("one", vec![0]), ("none", vec![])];
    assert_eq!(
        in_order(&[()], &steps, |()| (), |step| *step),
        ["one", "none"]
    );
}
