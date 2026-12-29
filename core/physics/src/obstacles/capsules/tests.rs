//! Tests for the ways out of solids.

use super::*;
use contracts::scenario::map::Map;
use geometry::maths::Maths;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;

/// A capsule touches a box only where its round body reaches it. It moves out over the nearest side if the line in it is above that, and else straight away from the
/// nearest place of the box, such as an edge. One that just touches it counts too, with a way of 0 (0x180024070 in the library of shapes).
#[test]
fn capsules_move_out_of_boxes() {
    let solid = Solid {
        shape: Shape::Box,
        position: Point::default(),
        rotation: Rotation::default(),
        size: Point::new(200.0, 200.0, 200.0),
        surface: Surface::Wall,
    };
    let obstacles = Obstacles::new([&solid]);
    let from_edge = 30.0 / 2.0_f64.sqrt() - 20.0;
    for (middle, expected) in [
        ([120.0, 0.0, 0.0], Some([10.0, 0.0, 0.0])),
        ([129.5, 0.0, 0.0], Some([0.5, 0.0, 0.0])),
        ([130.5, 0.0, 0.0], None),
        ([125.0, 125.0, 0.0], None),
        ([120.0, 120.0, 0.0], Some([from_edge, from_edge, 0.0])),
        ([0.0, 0.0, 150.0], Some([0.0, 0.0, 10.0])),
        ([0.0, 0.0, 160.0], Some([0.0; 3])),
        ([0.0, 0.0, 160.5], None),
    ] {
        let capsule = Capsule::upright(Point::from(middle), [30.0, 60.0]);
        let found = obstacles.ways_out(&capsule);
        let expected = Vec::from_iter(expected.map(Point::from));
        assert_eq!(found.len(), expected.len(), "{middle:?}: {found:?}");
        let mut pairs = found.iter().zip(&expected);
        assert!(
            pairs.all(|(found, expected)| (*found - *expected).length() < 1e-9),
            "{middle:?}: {found:?}"
        );
    }
}

/// A capsule can move until it touches a box, whatever its direction. One that already touches it can move away and along it.
#[test]
fn capsules_stop_at_boxes() {
    let solid = Solid {
        shape: Shape::Box,
        position: Point::default(),
        rotation: Rotation::default(),
        size: Point::new(200.0, 200.0, 200.0),
        surface: Surface::Wall,
    };
    let obstacles = Obstacles::new([&solid]);
    for (middle, way, expected) in [
        ([330.0, 0.0, 0.0], [-400.0, 0.0, 0.0], 0.5),
        ([330.0, 0.0, 0.0], [400.0, 0.0, 0.0], 1.0),
        ([330.0, 0.0, 0.0], [-100.0, 0.0, 0.0], 1.0),
        ([0.0, 0.0, 260.0], [0.0, 0.0, -400.0], 0.25),
        ([0.0, 0.0, 160.0], [500.0, 0.0, 0.0], 1.0),
        ([0.0, 0.0, 160.0], [0.0, 0.0, 500.0], 1.0),
        ([330.0, 0.0, 170.0], [-400.0, 0.0, 0.0], 1.0),
    ] {
        let capsule = Capsule::upright(Point::from(middle), [30.0, 60.0]);
        let part = obstacles.free_part(&capsule, Point::from(way));
        assert!((part - expected).abs() < 1e-9, "{middle:?}: {part}");
    }
}

/// A capsule that lies along the first axis is met at its round ends and its sides where these are then, by a point and by an upright one.
#[test]
fn capsules_that_lean_are_met_along_their_axis() {
    let axis = Point::new(1.0, 0.0, 0.0);
    let capsule = Capsule {
        axis,
        ..Capsule::upright(Point::default(), [30.0, 60.0])
    };
    let other = Capsule::upright(Point::new(300.0, 0.0, 0.0), [20.0, 50.0]);
    let far = |from: [f64; 3], way: [f64; 3]| {
        capsule
            .way(Point::from(from), Point::from(way))
            .unwrap_or(f64::NAN)
    };
    assert!((far([200.0, 0.0, 0.0], [-1.0, 0.0, 0.0]) - 140.0).abs() < 1e-9);
    assert!((far([10.0, 0.0, 200.0], [0.0, 0.0, -1.0]) - 170.0).abs() < 1e-9);
    let stop = capsule.stops(&other, axis * -300.0).unwrap_or(f64::NAN);
    assert!((stop - 220.0).abs() < 1e-3, "{stop}");
    assert_eq!(capsule.reach(), [60.0, 30.0, 30.0]);
}

/// The place at which a capsule meets a floor of triangles is below its feet, however tall it is and wherever its way leads (0x180156000 in the library of
/// shapes). For a ball, that is the same as the way of its radius from its middle.
#[test]
fn tall_capsules_meet_triangles_with_their_feet() {
    let solid = Solid {
        shape: Shape::Box,
        position: Point::default(),
        rotation: Rotation::default(),
        size: Point::new(20000.0, 20000.0, 200.0),
        surface: Surface::Wall,
    };
    let map = Map {
        solids: vec![solid],
        ..Map::default()
    };
    let obstacles = Obstacles::of(&map).emptied(&map, Surface::stops_characters, [&[None], &[]]);
    for (half, way) in [
        (200.0, [0.0, 0.0, -50.0]),
        (200.0, [400.0, -300.0, -50.0]),
        (72.0, [400.0, -300.0, -50.0]),
    ] {
        let middle = Point::new(500.0, 700.0, 100.0 + half + 20.0);
        let capsule = Capsule::upright(middle, [72.0, half]);
        let hit = obstacles.bodies.still[0]
            .hit(&capsule, Point::from(way))
            .expect("it falls onto the floor");
        assert!(
            (hit.point.z - 100.0).abs() < 1e-6,
            "{half}, {way:?}: {hit:?}"
        );
        let aside = hit.point - hit.place;
        assert!(
            aside.x.hypotenuse(aside.y) < 1e-6,
            "{half}, {way:?}: {hit:?}"
        );
        assert!(
            (hit.place.z - 100.0 - half).abs() < 1e-6,
            "{half}, {way:?}: {hit:?}"
        );
    }
}
