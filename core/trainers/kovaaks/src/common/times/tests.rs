//! Tests for times that never run.

use super::*;

/// Times of 0 or less are all the same, and a quarter of those from -1 to 3 are such ones.
#[test]
fn only_times_above_zero_run() {
    assert_eq!(counted(Range::new(-1.0, 3.0)), Range::new(0.0, 3.0));
    assert_eq!(counted(Range::new(-2.0, -1.0)), Range::default());
    assert_eq!(share(Range::new(-1.0, 3.0)), 0.75);
    assert_eq!(
        [share(Range::new(0.0, 3.0)), share(Range::default())],
        [1.0; 2]
    );
}
