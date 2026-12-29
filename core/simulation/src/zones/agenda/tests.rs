//! Tests for the order of delays.

use super::*;

/// Delays that end together end in the order of their places, and the last place that became free is the next one to be used.
#[test]
fn delays_fill_free_places() {
    let mut queue = Queue::default();
    let some = |numbers: &[usize]| std::array::from_fn(|number| numbers.contains(&number));
    queue.note(some(&[0, 1, 2]));
    let over: Vec<_> = queue.end(some(&[1, 2])).into_iter().flatten().collect();
    assert_eq!(over, [DELAYED[1], DELAYED[2]]);
    queue.note(some(&[0, 14, 16]));
    let over: Vec<_> = queue.end(some(&[14, 16])).into_iter().flatten().collect();
    assert_eq!(over, [DELAYED[16], DELAYED[14]]);
}

/// What the parts of a bot say about a delay comes back at its place in the order of all.
#[test]
fn parts_keep_their_places() {
    for place in 0..DELAYS {
        let one = std::array::from_fn(|other| other == place);
        assert_eq!(Told::apart(one).all(), one, "{place}");
    }
}
