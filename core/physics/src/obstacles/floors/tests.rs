//! Tests for floors below the round end of a capsule.

use super::*;
use geometry::maths::Maths;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::Rotation;

/// What a body with a step of 16 cm can stand on.
const FOOTING: Footing = Footing {
    step: 16.0,
    least: 0.7,
};

/// Returns a block with a place, a size and a turn around the axis to the side in degrees.
fn block(position: [f64; 3], size: [f64; 3], turn: f64) -> Solid {
    let half = turn.to_radians() / 2.0;
    Solid {
        shape: Shape::Box,
        position: Point::from(position),
        rotation: Rotation {
            x: 0.0,
            y: half.sine(),
            z: 0.0,
            w: half.cosine(),
        },
        size: Point::from(size),
        surface: Surface::Wall,
    }
}

/// Returns how high the lower end of a body with a radius of 15 cm rests that is at a height over a place.
fn rest(solids: &[Solid], place: [f64; 2], height: f64) -> Option<f64> {
    let capsule = Capsule::upright(Point::new(place[0], place[1], height + 50.0), [15.0, 50.0]);
    let found = Obstacles::new(solids).floor(&capsule, FOOTING);
    found.map(|(way, _)| capsule.middle.z - way)
}

/// A body stands above a gap that is narrower than itself, a little lower than its edges, and falls through a wider one.
#[test]
fn gaps_carry_wider_bodies() {
    let sides = |gap: f64| [1.0, -1.0].map(|side| [side * (50.0 + gap / 2.0), 0.0, -5.0]);
    let floor = |gap: f64| sides(gap).map(|place| block(place, [100.0, 100.0, 10.0], 0.0));
    let deep = 15.0 - (15.0_f64.whole_power(2) - 4.0_f64.whole_power(2)).sqrt();
    let found = rest(&floor(8.0), [0.0; 2], 1.0).expect("the edges carry it");
    assert!((found + deep).abs() < 1e-3, "{found}");
    assert_eq!(rest(&floor(31.0), [0.0; 2], 1.0), None);
}

/// A body gets lower over an edge until its middle is a radius away from it. It gets onto a step from the side, but not onto
/// something higher.
#[test]
fn edges_carry_bodies() {
    let floor = [block([0.0, 0.0, -5.0], [100.0, 100.0, 10.0], 0.0)];
    assert_eq!(rest(&floor, [50.0, 0.0], 0.0), Some(0.0));
    for (away, expected) in [(9.0, -3.0), (12.0, -6.0)] {
        let found = rest(&floor, [50.0 + away, 0.0], 0.0).expect("the edge carries it");
        assert!((found - expected).abs() < 1e-3, "{found}");
    }
    assert_eq!(rest(&floor, [65.1, 0.0], 0.0), None);
    let found = rest(&floor, [59.0, 0.0], -15.0).expect("a step is low enough");
    assert!((found + 3.0).abs() < 1e-3, "{found}");
    assert_eq!(rest(&floor, [59.0, 0.0], -30.0), None);
}

/// A body stands higher on a slope than the floor below its middle. A steep one only counts right below.
#[test]
fn slopes_carry_bodies_beside_their_middle() {
    let height = |turn: f64| {
        let slope = [block([0.0; 3], [400.0, 400.0, 10.0], turn)];
        let floor = 5.0 / turn.to_radians().cosine();
        rest(&slope, [0.0; 2], floor).expect("it is above the slope") - floor
    };
    let expected = 15.0 * (1.0 / 30.0_f64.to_radians().cosine() - 1.0);
    assert!((height(30.0) - expected).abs() < 1e-3, "{}", height(30.0));
    assert!(height(60.0).abs() < 1e-9);
}
