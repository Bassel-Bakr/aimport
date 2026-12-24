//! Tests for movement that somebody saves.

use super::*;

/// Returns the times, places and speeds along the x axis.
fn along(moves: &Moves) -> Vec<[f64; 3]> {
    let Moves::Places(spots) = moves else {
        panic!("these are places");
    };
    let spots = spots.iter();
    spots
        .map(|spot| [spot.time, spot.place.x, spot.speed.x])
        .collect()
}

/// Returns points on the x axis.
fn points(places: &[f64]) -> Vec<Point> {
    let places = places.iter();
    places.map(|x| Point::new(*x, 0.0, 0.0)).collect()
}

/// The same way back stops at the end for a moment, and ends at the start.
#[test]
fn places_lead_back_the_same_way() {
    let moves = Moves::places(&points(&[0.0, 10.0, 30.0]), 0.5, true);
    let expected = [
        [0.0, 0.0, 20.0],
        [0.5, 10.0, 30.0],
        [1.0, 30.0, 0.0],
        [1.5, 10.0, -30.0],
        [2.0, 0.0, -20.0],
    ];
    assert_eq!(along(&moves), expected);
}

/// The straight way back takes as long as it does with the mean speed.
#[test]
fn places_lead_straight_back() {
    let moves = Moves::places(&points(&[0.0, 30.0, 10.0]), 0.5, false);
    let times: Vec<_> = along(&moves).into_iter().map(|[time, ..]| time).collect();
    assert_eq!(times, [0.2, 0.7, 1.2]);
    let still = Moves::places(&points(&[5.0, 5.0]), 0.5, false);
    assert_eq!(along(&still), [[0.0, 5.0, 0.0], [0.5, 5.0, 0.0]]);
}
