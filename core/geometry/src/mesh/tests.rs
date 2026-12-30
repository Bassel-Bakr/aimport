//! Tests for the parts of meshes.

use super::*;

/// A block that is turned, moved and stretched.
fn block() -> Placement {
    Placement {
        position: Point::new(10.0, 20.0, 30.0),
        rotation: Rotation::from_degrees(20.0, 40.0, 70.0),
        scale: Point::new(2.0, 3.0, 4.0),
    }
}

/// Axes that would mirror a shape are refused.
#[test]
#[should_panic(expected = "a turn does not mirror")]
fn shapes_are_not_mirrored() {
    let quarter = Part::new(Shape::Quarter, [0.0; 3], [1.0, 2.0, 3.0]);
    let _ = quarter.turned([Axis::Y, Axis::X, Axis::Z]);
}

/// The block for a solid has the same corners, also if the shape of the mesh
/// is the same after a turn.
#[test]
fn blocks_are_found() {
    let ramp = Part::extruded(Axis::X, [0.0, 1.0], &[[0.0, 0.0], [0.0, 1.0], [1.0, 0.0]]);
    let other = Part::extruded(Axis::Z, [0.0, 2.0], &[[5.0, 5.0], [5.0, 1.0], [9.0, 5.0]]);
    let quarter = Part::new(Shape::Quarter, [0.0; 3], [1.0, 2.0, 3.0]);
    let turned = quarter.clone().turned([Axis::Y, Axis::Z, Axis::X]);
    let left = quarter.clone().turned([Axis::Left, Axis::X, Axis::Z]);
    for (part, source) in [
        (&ramp, &ramp),
        (&ramp, &other),
        (&other, &ramp),
        (&quarter, &turned),
        (&turned, &left),
        (&left, &quarter),
    ] {
        let solid = source.place(&block(), Surface::Wall);
        let found = part.find(&solid).expect("the shapes are the same");
        let rebuilt = part.place(&found, Surface::Wall);
        let [expected, rebuilt] = [solid, rebuilt].map(|solid| solid.bodies().concat());
        for corner in &expected {
            let mut corners = rebuilt.iter();
            assert!(corners.any(|other| (*other - *corner).length() < 1e-6));
        }
        assert!(found.scale.axes().iter().all(|length| *length > 0.0));
    }
}

/// A box or a round part of a mirrored block is on the other side of the origin, and as large as without the mirror.
#[test]
fn even_parts_can_be_mirrored() {
    let place = |scale: [f64; 3]| Placement {
        position: Point::new(10.0, 20.0, 30.0),
        rotation: Rotation::from_degrees(0.0, 0.0, 90.0),
        scale: scale.into(),
    };
    for shape in [Shape::Box, Shape::Cylinder, Shape::Tube(0.5), Shape::Ball] {
        let part = Part::new(shape, [0.0; 3], [2.0, 4.0, 6.0]);
        assert!(part.is_even());
        let solid = part.place(&place([-10.0, 10.0, 10.0]), Surface::Wall);
        assert_eq!(solid.size, Point::new(20.0, 40.0, 60.0));
        let expected = Point::new(-10.0, 10.0, 60.0);
        assert!((solid.position - expected).length() < 1e-9, "{solid:?}");
    }
    for shape in [Shape::Quarter, Shape::Cove] {
        assert!(!Part::new(shape, [0.0; 3], [1.0; 3]).is_even());
    }
}

/// A cone or a dome of a block that is mirrored in its height stands on its head, and has its corners where the mirror has them.
#[test]
fn round_parts_can_stand_on_their_head() {
    for shape in [Shape::Cone, Shape::Dome(0.9), Shape::Bowl(0.5)] {
        let part = Part::round(shape, 1.0, 0.0, 1.0);
        assert!(part.is_even());
        let [upright, mirrored] = [1.0, -1.0].map(|height| {
            let place = Placement {
                position: Point::default(),
                rotation: Rotation::default(),
                scale: Point::new(-20.0, 30.0, 40.0 * height),
            };
            part.place(&place, Surface::Wall).bodies().concat()
        });
        for corner in upright {
            let wanted = corner.scaled(Point::new(1.0, 1.0, -1.0));
            let mut corners = mirrored.iter();
            assert!(corners.any(|other| (*other - wanted).length() < 1e-9));
        }
    }
}

/// Other shapes do not fill a solid.
#[test]
fn other_shapes_are_not_found() {
    let ramp = Part::extruded(Axis::X, [0.0, 1.0], &[[0.0, 0.0], [0.0, 1.0], [1.0, 0.0]]);
    let cube = Part::new(Shape::Box, [0.0; 3], [1.0; 3]);
    assert_eq!(ramp.find(&cube.place(&block(), Surface::Wall)), None);
    assert_eq!(cube.find(&ramp.place(&block(), Surface::Wall)), None);
}

/// A shape with other directions has its lengths along them.
#[test]
fn shapes_are_turned() {
    let part = Part::new(Shape::Cove, [0.0, -2.0, 0.0], [1.0, 0.0, 3.0]);
    let part = part.turned([Axis::Left, Axis::X, Axis::Z]);
    let place = Placement {
        position: Point::default(),
        rotation: Rotation::default(),
        scale: Point::new(100.0, 100.0, 100.0),
    };
    let solid = part.place(&place, Surface::Wall);
    assert!((solid.size - Point::new(200.0, 100.0, 300.0)).length() < 1e-9);
    let corner = solid.place(Point::new(-0.5, -0.5, -0.5));
    assert!(corner.length() < 1e-9, "{corner:?}");
}
