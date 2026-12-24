//! Tests for the props.

use super::*;
use contracts::model::map::Map;
use geometry::mesh::Placement;
use geometry::solid::Surface;
use geometry::space::Point;
use geometry::space::Rotation;
use physics::obstacles::Obstacles;

/// Returns the heights between which a prop is at a place, in centimetres.
fn heights(name: &str, x: f64, y: f64) -> Vec<[f64; 2]> {
    let prop = Placement {
        position: Point::default(),
        rotation: Rotation::default(),
        scale: Point::new(1.0, 1.0, 1.0),
    };
    let parts = parts(name).expect("the prop is known");
    let map = Map {
        solids: parts
            .iter()
            .map(|part| part.place(&prop, Surface::Wall))
            .collect(),
        ..Map::default()
    };
    let column = Obstacles::of(&map).column(x, y);
    column
        .iter()
        .map(|it| [it.min, it.max].map(f64::round))
        .collect()
}

/// Props are where their meshes are, with a free door in a frame and a ridge on a roof.
#[test]
fn props_have_the_right_shape() {
    assert_eq!(heights("Window", 100.0, 0.0), [[0.0, 300.0]]);
    assert_eq!(heights("CookiePathCross", -100.0, 100.0), [[-6.0, 6.0]]);
    assert_eq!(heights("CookiePathCross", 100.0, 100.0).len(), 0);
    assert_eq!(heights("HellSingleDoorFrame", 0.0, 0.0), [[350.0, 408.0]]);
    assert_eq!(heights("HellSingleDoorFrame", 130.0, 0.0), [[0.0, 399.0]]);
    assert_eq!(heights("AnimeTilesStraight", -10.0, 332.0)[0][0], -18.0);
    assert_eq!(heights("AnimeTilesStraight", -10.0, -1.0)[0][1], 199.0);
    assert_eq!(heights("AnimeTilesStraight", 10.0, 0.0).len(), 0);
    assert_eq!(heights("Barrel", 0.0, 60.0), [[0.0, 150.0]]);
    assert_eq!(heights("Tree", 0.0, 0.0), [[0.0, 215.0]]);
    assert_eq!(heights("CookieDoorFrameA", -128.0, 0.0), [[101.0, 142.0]]);
    assert_eq!(heights("CookieDoorFrameA", -50.0, 0.0), [[-5.0, 142.0]]);
    assert_eq!(parts("SomethingElse"), None);
}

/// Each line of the table is a prop with boxes that have a size.
#[test]
fn all_props_have_boxes() {
    assert_eq!(BOXES.lines().count(), 201);
    for line in BOXES.lines() {
        let (name, _) = line.split_once(": ").expect("a line has a name");
        let boxes = boxes(name).unwrap_or_else(|| panic!("{name} has boxes"));
        let prop = Placement {
            position: Point::default(),
            rotation: Rotation::default(),
            scale: Point::new(1.0, 1.0, 1.0),
        };
        for part in boxes {
            let size = part.place(&prop, Surface::Wall).size;
            assert!(size.axes().into_iter().all(|side| side > 0.0), "{name}");
        }
    }
}

/// Only the trunk of a tall tree stops something.
#[test]
fn leaves_stop_nothing() {
    assert_eq!(stopping_parts("TallTree").map(|parts| parts.len()), Some(2));
    assert_eq!(stopping_parts("Window"), None);
}
