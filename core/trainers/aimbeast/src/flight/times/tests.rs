//! Tests of the times with which bots fly like in the game.

use super::*;
use contracts::scenario::profiles::Flight;

/// Returns a bot that flies at 200 cm/s and gets there in half a second.
fn flying() -> Movement {
    Movement {
        flight: Some(Flight {
            up_speed: 200.0,
            down_speed: 200.0,
            up_acceleration: 400.0,
            down_acceleration: 400.0,
            ..Flight::default()
        }),
        ..Movement::default()
    }
}

/// Returns a swing with these times in both directions.
fn both(min: f64, max: f64) -> Swing {
    let time = Range::new(min, max);
    Swing {
        there: time,
        back: time,
        ..Swing::default()
    }
}

/// Returns a room that is 20 m high, with a bot that lives so many seconds.
fn rooms(life: f64) -> Rooms {
    let start = Start {
        place: Point::default(),
        room: [-1000.0, 1000.0],
    };
    Rooms {
        starts: vec![start],
        life,
    }
}

/// A rest does not end a way, and each direction has its own time.
#[test]
fn rests_do_not_end_ways() {
    let mut flown = Flown::default();
    for direction in [1.0, 0.0, 1.0, -1.0, 0.0, 1.0] {
        flown.add(direction, 0.5);
    }
    assert_eq!((flown.ways, flown.times), ([2, 1], [1.5, 0.5, 1.0]));
}

/// A bot whose real flight has other times gets some with which it flies like that.
#[test]
fn bots_get_times_that_fly_alike() {
    let (rooms, movement) = (rooms(40.0), flying());
    let real = rooms.turn(both(1.8, 2.2), &movement);
    let found = rooms.better(both(0.5, 1.0), &real, &movement);
    let found = found.expect("there are better ones");
    assert!((1.8..2.2).contains(&found.there.mean()), "{found:?}");
    assert!(likeness(style(&real), style(&rooms.turn(found, &movement))) > 0.95);
}

/// A bot that already flies like in the game keeps its times, and so does one with too few ways.
#[test]
fn others_keep_their_times() {
    let (own, movement) = (both(0.5, 1.0), flying());
    for (life, real) in [(40.0, own), (0.4, both(1.8, 2.2))] {
        let rooms = rooms(life);
        let real = rooms.turn(real, &movement);
        assert_eq!(rooms.better(own, &real, &movement), None, "{life}");
    }
}
