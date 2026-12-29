//! Tests for how bots make up for walls that do not throw them back.

use super::*;
use contracts::scenario::Sourced;
use contracts::scenario::map::Map;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Point, Rotation};

/// Returns a scenario with one wall that is turned like this.
fn scenario(rotation: Rotation) -> Scenario {
    let wall = Solid {
        shape: Shape::Box,
        position: Point::default(),
        rotation,
        size: Point::new(1000.0, 100.0, 1000.0),
        surface: Surface::Wall,
    };
    let map = Map {
        solids: vec![wall],
        ..Map::default()
    };
    Scenario {
        geometry: Some(Sourced::unsourced(map)),
        ..Scenario::default()
    }
}

/// Only something that leans can throw a bot up. Other bots may do that too, but nobody makes up for them here. So upright walls and level ground never count, however
/// they are turned around, and a map that nobody knows may have something that leans.
#[test]
fn only_what_leans_throws_bots_up() {
    CONVERT.load();
    for (rotation, expected) in [
        ([0.0, 0.0, 0.0], false),
        ([0.0, 0.0, 30.0], false),
        ([90.0, 0.0, 0.0], false),
        ([18.0, 0.0, 0.0], true),
        ([0.0, -54.0, 20.0], true),
    ] {
        let [roll, pitch, yaw] = rotation;
        let scenario = scenario(Rotation::from_degrees(roll, pitch, yaw));
        assert_eq!(leans(&scenario), expected, "{rotation:?}");
    }
    assert!(leans(&Scenario::default()));
}
