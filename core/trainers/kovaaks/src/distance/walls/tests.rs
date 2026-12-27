//! Tests for walls ahead of a bot and behind it.

use super::*;

/// The nearest and the farthest distances do not count for the room that a bot uses. One that stays in place uses none.
#[test]
fn rare_distances_do_not_count() {
    let distances: Vec<_> = (0..=100).rev().map(|step| step as f32).collect();
    let unused = 100.0 * KOVAAKS.distance_walls.unused;
    assert_eq!(used(&distances), Some(Range::new(unused, 100.0 - unused)));
    assert_eq!(used(&[5.0; 10]), None);
    assert_eq!(used(&[]), None);
}

/// Something else that decides how far from the player a bot is comes before walls.
#[test]
fn only_free_patterns_need_ends() {
    let free = Pattern {
        forward: Some(Swing::default()),
        trail: Some(Trail([1.0, 2.0].into())),
        ..Pattern::default()
    };
    assert!(trail(&free).is_some());
    let distance = Some(Range::new(1.0, 2.0));
    let keeper = Pattern {
        distance,
        ..free.clone()
    };
    let still = Pattern {
        forward: None,
        ..free
    };
    assert!(trail(&keeper).is_none());
    assert!(trail(&still).is_none());
}
