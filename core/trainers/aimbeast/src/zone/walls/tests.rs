//! Tests for launch pads that throw a player back from walls (docs/porting-followup.md, C-094).

use super::*;

/// Builds a rebound at a wall whose face is at x = 500, for a body with a radius of 35 cm and a height of 120 cm.
fn at(along: f64, feet: f64, speed: Point) -> Rebound {
    Rebound {
        place: Point::new(465.0, along, feet + 60.0),
        out: Point::new(-1.0, 0.0, 0.0),
        speed,
    }
}

/// A wall gets one launch pad above the other, so that a body of 170 cm always touches one and never two for long. They throw as fast as the wall did, out of it.
#[test]
fn walls_get_layers() {
    let own = [
        at(-300.0, 0.0, Point::new(-400.0, 100.0, 800.0)),
        at(300.0, 0.0, Point::new(-600.0, -100.0, -800.0)),
        at(0.0, 400.0, Point::new(-500.0, 0.0, 100.0)),
    ];
    let pads = wall(&own, [35.0, 60.0]);
    assert_eq!(pads.len(), 3);
    let heights: Vec<_> = pads.iter().map(|pad| pad.block.position.z).collect();
    let step = heights[1] - heights[0];
    assert!((170.0..=180.0).contains(&step) && (heights[2] - heights[1] - step).abs() < 1e-6);
    let [low, .., high] = pads.as_slice() else {
        panic!("there are three");
    };
    assert!((low.speed - Point::new(-500.0, 0.0, 0.0)).length() < 1e-6);
    assert!((low.range - 100.0 * 3.0_f64.sqrt()).abs() < 1e-6);
    assert_eq!((low.spreads, high.spreads), ([800.0, 100.0], [100.0, 0.0]));
}

/// The new body touches the launch pads where the old one touched the wall, and always before the wall itself. If a wall is uneven, its foremost part counts.
#[test]
fn pads_stand_before_the_wall() {
    let mut own = [at(-300.0, 0.0, Point::new(-400.0, 0.0, 0.0)); 2];
    own[1].place.x -= 20.0;
    for (radius, reached) in [(35.0, 445.0), (20.0, 445.0 + 10.0 - 26.0 + 10.0)] {
        let pad = wall(&own, [radius, 60.0])[0];
        let inner = pad.block.position.x - AIMBEAST.zone_walls.thickness / 2.0;
        let middle = inner - AIMBEAST.common_bodies.player_radius;
        assert!(
            (middle - reached).abs() <= 26.0 && inner < 445.0 + radius,
            "{radius}: {middle}"
        );
    }
}

/// Walls in other directions, or at other places, are others.
#[test]
fn walls_are_told_apart() {
    let one = at(0.0, 0.0, Point::default());
    let mut far = one;
    far.place.x -= 200.0;
    let mut turned = one;
    turned.out = Point::new(0.0, 1.0, 0.0);
    assert!(is_same_wall(one, at(900.0, 300.0, Point::default())));
    assert!(!is_same_wall(one, far) && !is_same_wall(one, turned));
}
