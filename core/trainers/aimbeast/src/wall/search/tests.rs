//! Tests for the search for turns at walls.

use crate::wall::search::closest;

/// The first choice stays unless another one is much closer.
#[test]
fn clear_mistakes_are_overruled() {
    for (gaps, expected) in [
        (&[0.5, 0.4, 0.35][..], 0),
        (&[0.5, 0.25, 0.2], 2),
        (&[f64::INFINITY, 0.3], 1),
        (&[0.1], 0),
        (&[], 0),
    ] {
        assert_eq!(closest(gaps), expected, "{gaps:?}");
    }
}
