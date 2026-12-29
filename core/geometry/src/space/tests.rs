//! Tests for turns and convex bodies.

use super::*;

/// The axis forward.
const X: Point = Point::new(1.0, 0.0, 0.0);

/// The axis to the right.
const Y: Point = Point::new(0.0, 1.0, 0.0);

/// The axis up.
const Z: Point = Point::new(0.0, 0.0, 1.0);

/// Asserts that two points are nearly the same.
#[track_caller]
fn assert_near(found: Point, expected: Point) {
    assert!((found - expected).length() < 1e-9, "{found:?} {expected:?}");
}

/// Each angle turns the way that the engine documents, and they are applied
/// in its order.
#[test]
fn angles_turn_like_the_engine() {
    let yaw = Rotation::from_degrees(0.0, 0.0, 90.0);
    assert_near(yaw.apply(X), Y);
    assert_near(yaw.apply(Y), X * -1.0);
    let pitch = Rotation::from_degrees(0.0, 90.0, 0.0);
    assert_near(pitch.apply(X), Z);
    let roll = Rotation::from_degrees(90.0, 0.0, 0.0);
    assert_near(roll.apply(Y), Z * -1.0);
    let all = Rotation::from_degrees(30.0, 40.0, 50.0);
    let steps = [(0.0, 0.0, 50.0), (0.0, 40.0, 0.0), (30.0, 0.0, 0.0)];
    let [yaw, pitch, roll] = steps.map(|(r, p, y)| Rotation::from_degrees(r, p, y));
    let point = Point::new(1.0, 2.0, 3.0);
    assert_near(all.apply(point), yaw.apply(pitch.apply(roll.apply(point))));
}

/// A turn can be rebuilt from its axes, combined and undone.
#[test]
fn turns_can_be_combined() {
    for angles in [
        [0.0, 0.0, 0.0],
        [180.0, 0.0, 0.0],
        [0.0, 0.0, 180.0],
        [0.0, 180.0, 0.0],
        [10.0, 20.0, 150.0],
        [-100.0, 70.0, -20.0],
    ] {
        let turn = Rotation::from_degrees(angles[0], angles[1], angles[2]);
        let point = Point::new(1.0, 2.0, 3.0);
        let rebuilt = Rotation::from_axes([X, Y, Z].map(|axis| turn.apply(axis)));
        assert_near(rebuilt.apply(point), turn.apply(point));
        assert_near(turn.inverse().apply(turn.apply(point)), point);
        let other = Rotation::from_degrees(5.0, -30.0, 80.0);
        let both = other.after(turn);
        assert_near(both.apply(point), other.apply(turn.apply(point)));
    }
}

/// Two directions are enough to build a turn.
#[test]
fn two_directions_build_a_turn() {
    for angles in [[0.0, 0.0, 0.0], [10.0, 20.0, 150.0], [-100.0, 70.0, -20.0]] {
        let turn = Rotation::from_degrees(angles[0], angles[1], angles[2]);
        let [ahead, right, up] = turn.axes();
        for built in [Rotation::lying(ahead, right), Rotation::standing(ahead, up)] {
            for (axis, direction) in [(X, ahead), (Y, right), (Z, up)] {
                assert_near(built.apply(axis), direction);
            }
        }
    }
}

/// The angles of a turn build it again, also if it looks straight up or down.
#[test]
fn turns_have_angles() {
    for angles in [
        [0.0, 0.0, 0.0],
        [10.0, 20.0, 150.0],
        [-100.0, 70.0, -20.0],
        [170.0, -35.0, 100.0],
        [30.0, 90.0, 40.0],
        [0.0, -90.0, 0.0],
        [180.0, 0.0, 180.0],
    ] {
        let turn = Rotation::from_degrees(angles[0], angles[1], angles[2]);
        let [roll, pitch, yaw] = turn.degrees();
        let rebuilt = Rotation::from_degrees(roll, pitch, yaw);
        for axis in [X, Y, Z] {
            assert!(
                (rebuilt.apply(axis) - turn.apply(axis)).length() < 1e-6,
                "{angles:?}"
            );
        }
    }
    let [roll, pitch, yaw] = Rotation::from_degrees(-100.0, 70.0, -20.0).degrees();
    assert_near(
        Point::new(roll, pitch, yaw),
        Point::new(-100.0, 70.0, -20.0),
    );
}

/// Only the tilt to a side is taken out of a direction.
#[test]
fn directions_can_be_upright() {
    let turn = Rotation::from_degrees(25.0, 40.0, 130.0);
    let upright = turn.upright();
    assert_near(upright.apply(X), turn.apply(X));
    assert!(upright.apply(Y).z.abs() < 1e-9);
}

/// A level direction has the same right side, however far up it looked. Where it looks up straight, a roll turns it like a yaw.
#[test]
fn directions_can_be_level() {
    let turn = Rotation::from_degrees(0.0, 40.0, 130.0);
    let level = Rotation::from_degrees(0.0, 0.0, 130.0);
    assert_near(turn.level().apply(X), level.apply(X));
    for (roll, yaw, expected) in [(0.0, 0.0, 0.0), (-90.0, 0.0, 90.0), (104.0, 14.0, -90.0)] {
        let up = Rotation::from_degrees(roll, 90.0, yaw).level();
        let expected = Rotation::from_degrees(0.0, 0.0, expected);
        assert!((up.apply(X) - expected.apply(X)).length() < 1e-6, "{roll}");
    }
}

/// A wedge has five sides that face away from it, with ordered corners.
#[test]
fn wedges_have_five_sides() {
    let outline = [(0.0, 0.0), (300.0, 0.0), (0.0, 100.0)];
    let points: Vec<_> = [0.0, 50.0]
        .into_iter()
        .flat_map(|y| outline.map(|(x, z)| Point::new(x, y, z)))
        .collect();
    let faces = hull(&points);
    let mut counts: Vec<_> = faces.iter().map(|face| face.corners.len()).collect();
    counts.sort_unstable();
    assert_eq!(counts, [3, 3, 4, 4, 4]);
    for face in &faces {
        let heights = points.iter().map(|point| point.dot(face.normal));
        assert!(heights.fold(f64::MIN, f64::max) <= face.distance + 1e-9);
        let corners = &face.corners;
        let turn = (corners[1] - corners[0]).cross(corners[2] - corners[1]);
        assert!(turn.dot(face.normal) > 0.0);
    }
}

/// A long body keeps all of its sides, even if it is much thinner than long.
#[test]
fn long_bodies_are_not_flat() {
    let size = Point::new(1_000_000.0, 3000.0, 64.0);
    let corners = [0.0, 1.0].into_iter().flat_map(|x| {
        [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
            .map(|(y, z)| Point::new(x, y, z).scaled(size))
    });
    let faces = hull(&corners.collect::<Vec<_>>());
    let mut distances: Vec<_> = faces.iter().map(|face| face.distance.round()).collect();
    distances.sort_by(f64::total_cmp);
    assert_eq!(distances, [0.0, 0.0, 0.0, 64.0, 3000.0, 1_000_000.0]);
    assert!(faces.iter().all(|face| face.corners.len() == 4));
}

/// Points in the middle of a side or an edge are no corners, a flat body has two equal
/// sides, and a line or a point has none.
#[test]
fn odd_bodies_are_found() {
    let square = [
        (0.0, 0.0),
        (50.0, 0.0),
        (100.0, 0.0),
        (100.0, 90.0),
        (0.0, 90.0),
        (48.0, 36.0),
    ];
    let square = square.map(|(x, y)| Point::new(x, y, 7.0));
    let faces = hull(&square);
    assert_eq!(faces.len(), 2);
    assert!(faces.iter().all(|face| face.corners.len() == 4));
    assert_eq!(faces[0].normal, faces[1].normal * -1.0);
    assert_eq!(hull(&square[..3]), []);
    assert_eq!(hull(&[square[0]; 4]), []);
    assert_eq!(hull(&[]), []);
}
