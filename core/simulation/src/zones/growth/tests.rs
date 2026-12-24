//! Tests for sizes.

use super::*;

/// A bot goes through its sizes evenly, and then does what its end says.
#[test]
fn sizes_follow_each_other() {
    let growth = |end| Growth {
        sizes: [1.0, 2.0, 6.0],
        times: [1.0, 2.0, 5.0],
        end,
    };
    let after = |end, times: [f64; 4]| times.map(|time| growth(end).size(time));
    assert_eq!(
        after(End::Stays, [0.5, 2.0, 4.0, 9.0]),
        [1.5, 4.0, 5.0, 1.0]
    );
    assert_eq!(
        after(End::Repeats, [0.5, 8.5, 10.0, 12.0]),
        [1.5, 1.5, 4.0, 5.0]
    );
    assert_eq!(
        after(End::Returns, [0.5, 12.0, 14.0, 15.5]),
        [1.5, 5.0, 4.0, 1.5]
    );
}
