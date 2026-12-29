//! Tests for the way of a player whom others push around (docs/porting-followup.md, C-041).

use super::*;

/// A way with two bends between places that are written down 30 times in a second: the bends are found where they are, although no place is exactly there.
#[test]
fn bends_are_between_the_places() {
    let corners = [
        Point::new(0.0, 0.0, 0.0),
        Point::new(505.0, 0.0, 0.0),
        Point::new(505.0, 707.0, 100.0),
        Point::new(0.0, 900.0, 0.0),
    ];
    let speed = 600.0;
    let legs: Vec<_> = corners
        .windows(2)
        .map(|pair| {
            let way = pair[1] - pair[0];
            (pair[0], way.unit() * speed, way.length() / speed)
        })
        .collect();
    let at = |time: f64| {
        let mut left = time;
        for (from, speed, whole) in &legs {
            if left <= *whole {
                return *from + *speed * left;
            }
            left -= whole;
        }
        corners[3]
    };
    let whole: f64 = legs.iter().map(|(.., time)| time).sum();
    let count = (whole * 30.0) as usize;
    let track: Vec<_> = (0..count).map(|moment| at(moment as f64 / 30.0)).collect();
    let found = bends(&track, 30.0, 30.0);
    assert_eq!(found.len(), 3);
    for (bend, (from, speed, _)) in found.iter().zip(&legs) {
        assert!((bend.place - *from).length() < 1.0, "{bend:?}");
        assert!((bend.speed - *speed).length() < 1.0, "{bend:?}");
    }
}

/// Nobody who stands still has a bend.
#[test]
fn still_players_have_no_course() {
    assert!(bends(&[Point::new(1.0, 2.0, 3.0); 50], 30.0, 30.0).is_empty());
}
