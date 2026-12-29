//! Tests for players who touch bots (docs/porting-followup.md, C-118).

use super::*;

/// Builds the bends of something that begins at a place and then goes back and forth between two others with 1000 cm/s.
fn ways(begin: f64, ends: [f64; 2]) -> Vec<Bend> {
    let turns = ends.into_iter().cycle().take(6);
    let places: Vec<_> = [begin].into_iter().chain(turns).collect();
    let bends = places.windows(2).map(|pair| Bend {
        place: Point::new(pair[0], 0.0, 50.0),
        speed: Point::new(1000.0 * (pair[1] - pair[0]).signum(), 0.0, 0.0),
    });
    bends.collect()
}

/// Something that begins between its ends, 300 cm before the first one, waits there for the 0.3 s that it needs in the source, and then takes 2 s for each way of 2000 cm.
#[test]
fn movers_turn_when_the_source_does() {
    let mover = mover(&ways(700.0, [1000.0, -1000.0]), 0.0, 52.0).expect("it goes back and forth");
    let [first, second] = mover.ends;
    assert_eq!([first.x, second.x], [1000.0, -1000.0]);
    assert!((mover.wait - 0.3).abs() < 1e-9 && (mover.time - 2.0).abs() < 1e-9);
    assert_eq!(mover.reach, 52.0);
}

/// What turns at a third place does not go back and forth, and neither does what turns only once.
#[test]
fn other_ways_are_no_movers() {
    let mut bends = ways(700.0, [1000.0, -1000.0]);
    bends[4].place.y = 500.0;
    assert!(mover(&bends, 0.0, 52.0).is_none());
    assert!(mover(&bends[..2], 0.0, 52.0).is_none());
}

/// A block that would wait 100 cm beside a player who starts at 0 and runs 500 cm/s waits at its other end, one way of 2 s longer. If it leaves before the player can get there, it stays.
#[test]
fn movers_do_not_wait_in_the_way() {
    let waiting = |wait: f64| Mover {
        ends: [Point::new(100.0, 0.0, 0.0), Point::new(2100.0, 0.0, 0.0)],
        wait,
        time: 2.0,
        reach: 52.0,
    };
    let moved = aside(waiting(0.5), Point::default(), 500.0);
    assert_eq!((moved.ends[0].x, moved.wait), (2100.0, 2.5));
    let left = aside(waiting(0.05), Point::default(), 500.0);
    assert_eq!(left, waiting(0.05));
}

/// A bot that begins in the middle, needs 1 s for each way and 0.2 s for each turn, has a rhythm of 1.2 s, and is in the middle of its first turn after 0.6 s.
#[test]
fn turns_take_time() {
    let at = |time: f64| {
        let part = (time + 0.6) % 2.4;
        let way = |part: f64| ((part - 0.1) / 1.0).clamp(0.0, 1.0);
        let place = if part < 1.2 {
            way(part)
        } else {
            1.0 - way(part - 1.2)
        };
        Point::new(1000.0 * place, 0.0, 0.0)
    };
    let places: Vec<_> = (0..1200).map(|index| at(f64::from(index) / 60.0)).collect();
    let mover = Mover {
        ends: [Point::new(1000.0, 0.0, 0.0), Point::default()],
        wait: 0.5,
        time: 1.0,
        reach: 52.0,
    };
    let timed = timed(mover, &places, 0.0, 60.0);
    assert!((timed.time - 1.2).abs() < 1e-6, "{timed:?}");
    assert!((timed.wait - 0.6).abs() < 1e-2, "{timed:?}");
}
