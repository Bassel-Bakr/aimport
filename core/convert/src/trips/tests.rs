//! Tests for the way of a bot along its path (docs/porting-followup.md, C-051).

use super::*;

/// Returns the track of a bot with a place for each moment. It is not there where the place is nothing.
fn track(places: &[Option<f32>]) -> Vec<f32> {
    let moments = places.iter().flat_map(|place| match place {
        Some(x) => [0.0, *x, 2.0, 3.0, 1.0, 0.0],
        None => [-1.0; 6],
    });
    moments.collect()
}

/// Returns the trip of a bot that is at the next place each 1/30 s.
fn walked(places: Vec<Point>) -> Trip {
    Trip {
        places,
        step: 1.0 / 30.0,
        loose: 0.2,
        look: 0.1,
        begin: 0.0,
    }
}

/// The trip has all places from the first one on, and its steps are in seconds of the game.
#[test]
fn trips_begin_where_the_bot_appears() {
    let places: Vec<_> = (0..20_u8).map(|x| (x > 0).then(|| f32::from(x))).collect();
    let trip = trip(&track(&places), 10.0, 1.5).expect("it is there all the time");
    assert_eq!(trip.places.len(), 19);
    assert_eq!(trip.places[0], Point::new(1.0, 2.0, 3.0));
    assert_eq!(trip.step, 0.15);
}

/// A bot that dies during the run begins anew, so its way is no trip.
#[test]
fn short_lives_have_no_trip() {
    let places: Vec<_> = (0..20_u8)
        .map(|x| (x != 10).then(|| f32::from(x)))
        .collect();
    assert_eq!(trip(&track(&places), 10.0, 1.0), None);
}

/// A bot that goes round a square after it has come from its middle has that square as its round, from the corner on that is nearest to the middle of the first side.
#[test]
fn rounds_are_found() {
    let corner = |number: usize| {
        [
            (100.0, 100.0),
            (-100.0, 100.0),
            (-100.0, -100.0),
            (100.0, -100.0),
        ][number % 4]
    };
    let along = |step: usize| {
        let ((x, y), (to_x, to_y)) = (corner(step / 20), corner(step / 20 + 1));
        let share = (step % 20) as f64 / 20.0;
        Point::new(x + (to_x - x) * share, y + (to_y - y) * share, 0.0)
    };
    let lead = (0..10).map(|step| Point::new(10.0, 10.0, 0.0) * f64::from(step));
    let places: Vec<_> = lead.chain((0..400).map(along)).collect();
    let trip = walked(places.clone());
    let round = round(&trip).expect("it goes round");
    assert!((78..=82).contains(&round.len()), "{}", round.len());
    assert!(
        round
            .iter()
            .all(|place| place.x.abs().max(place.y.abs()) > 99.9)
    );
    assert!(
        places
            .iter()
            .skip(10)
            .all(|place| round.iter().any(|other| (*other - *place).length() < 11.0))
    );
}

/// A way that never comes back has no round.
#[test]
fn open_ways_have_no_round() {
    let places: Vec<_> = (0..400)
        .map(|step| Point::new(f64::from(step), 0.0, 0.0))
        .collect();
    assert_eq!(round(&walked(places)), None);
}
