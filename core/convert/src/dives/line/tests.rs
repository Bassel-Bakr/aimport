//! Tests for the way through a cave (docs/porting-followup.md, C-121).

use super::*;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;

/// The body of a player.
const BODY: Figure = Figure {
    height: 170.0,
    eyes: 160.0,
    radius: 26.0,
};

/// Builds a box from its middle and its size.
fn solid(place: [f64; 3], size: [f64; 3]) -> Solid {
    Solid {
        shape: Shape::Box,
        position: Point::from(place),
        rotation: Rotation::default(),
        size: Point::from(size),
        surface: Surface::Wall,
    }
}

/// The ball that has to be empty for a wide place holds the whole body, so that no other test is needed there.
#[test]
fn wide_places_hold_the_body() {
    CONVERT.load();
    assert!(CONVERT.dives.wide >= BODY.height / 2.0);
}

/// The way leads over a wall, has room for the body everywhere, and is never too steep. Without a gap, there is none.
#[test]
fn ways_lead_over_walls() {
    CONVERT.load();
    let room = |high: f64| {
        let solids = vec![
            solid([0.0, 0.0, -50.0], [3000.0, 800.0, 100.0]),
            solid([0.0, 0.0, 1050.0], [3000.0, 800.0, 100.0]),
            solid([0.0, 450.0, 500.0], [3000.0, 100.0, 1200.0]),
            solid([0.0, -450.0, 500.0], [3000.0, 100.0, 1200.0]),
            solid([1550.0, 0.0, 500.0], [100.0, 1000.0, 1200.0]),
            solid([-1550.0, 0.0, 500.0], [100.0, 1000.0, 1200.0]),
            solid([0.0, 0.0, high / 2.0], [100.0, 800.0, high]),
        ];
        let map = Map {
            solids,
            ..Map::default()
        };
        Cave::new(&map, BODY).expect("it is small enough")
    };
    let [from, to] = [-1200.0, 1200.0].map(|x| Point::new(x, 0.0, 300.0));
    let mut cave = room(500.0);
    let line = cave.line(from, &[to]).expect("there is a gap");
    assert!((line[0] - from).length() < 2.0 * CONVERT.dives.cube);
    let last = line[line.len() - 1];
    assert!((last - to).length() <= CONVERT.dives.reach + CONVERT.dives.landing);
    for ends in line.windows(2) {
        assert!(cave.space.is_free([ends[0], ends[1]]), "{ends:?}");
    }
    let highest = line.iter().map(|place| place.z).fold(0.0, f64::max);
    assert!(highest > 500.0 + BODY.height / 2.0);
    assert!(room(1000.0).line(from, &[to]).is_none());
}
