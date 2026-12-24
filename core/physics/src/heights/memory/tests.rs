//! Tests for what is worked out again.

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
