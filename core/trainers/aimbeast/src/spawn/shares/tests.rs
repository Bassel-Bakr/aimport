//! Tests for how spawn points are dealt out.

use super::*;

/// Returns points on a line, at these distances from its begin.
fn line(ways: &[f64]) -> Vec<Point> {
    ways.iter().map(|way| Point::new(*way, 0.0, 0.0)).collect()
}

/// As many places as possible get a point of their own, also if the first ones have to take another one for that, and it does not matter that a point is in the list twice.
#[test]
fn nobody_misses_a_point_that_is_left() {
    let points = line(&[0.0, 100.0, 200.0, 100.0]);
    let own = [vec![0, 1], vec![1, 2], vec![0, 3]];
    let found = Offer::new(&own, &points).matched();
    let mut places: Vec<_> = found
        .iter()
        .map(|it| it.map(|it| points[it].x as i32))
        .collect();
    places.sort_unstable();
    assert_eq!(places, [Some(0), Some(100), Some(200)]);
}

/// If there are too few, the last places get none.
#[test]
fn the_last_places_go_without() {
    let points = line(&[0.0, 100.0]);
    let own = vec![vec![0, 1]; 3];
    let offer = Offer::new(&own, &points);
    assert_eq!(offer.matched(), [Some(1), Some(0), None]);
    let shares = offer.deal(&[50.0, 0.0]);
    let counts: Vec<_> = shares.iter().map(Vec::len).collect();
    assert_eq!(counts, [1, 1, 0]);
}

/// All points are dealt out that are far enough from those of the others, and no place shares one. If the first distance leaves somebody without a point, the next one counts.
#[test]
fn points_keep_their_distance() {
    let points = line(&[0.0, 10.0, 100.0, 110.0, 200.0, 0.0]);
    let own = vec![(0..6).collect::<Vec<_>>(); 2];
    let offer = Offer::new(&own, &points);
    assert_eq!(offer.deal(&[50.0, 0.0]), [vec![0, 1, 4, 5], vec![2, 3]]);
    let near = offer.deal(&[1000.0, 0.0]);
    assert_eq!(near.iter().map(Vec::len).sum::<usize>(), 6);
    let places: Vec<Vec<f64>> = near
        .iter()
        .map(|share| share.iter().map(|it| points[*it].x).collect())
        .collect();
    assert!(places[0].iter().all(|it| !places[1].contains(it)));
}
