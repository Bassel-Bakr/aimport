//! Tests for launch pads that mirror the speed of a player (docs/porting-followup.md, C-041).

use super::*;
use crate::common::blocks::Block;
use geometry::mesh::Placement;

/// Builds a moment at a wall whose face is at x = 500, for a body with a radius of 16 cm that comes and leaves at 45 degrees.
fn at(along: f64) -> Mirror {
    Mirror {
        place: Point::new(484.0, along, 100.0),
        out: Point::new(-1.0, 0.0, 0.0),
        speed: Point::new(-1000.0, 1000.0, -200.0),
    }
}

/// Returns where a block is.
fn placement(block: &Block) -> Placement {
    Placement {
        position: block.position,
        rotation: block.rotation,
        scale: block.scale,
    }
}

/// A pad of 20 cm stands right at the wall and gives the speed of the source. It is 3 m wide, around the middle of all places.
#[test]
fn pads_give_the_speed_of_the_source() {
    let own = [at(-10.0), at(30.0)];
    let pad = pad(&own, 16.0, [150.0, 250.0]).expect("there is room");
    assert_eq!(pad.speed, own[0].speed);
    let (middle, size) = PAD.filled(&placement(&pad.block));
    let expected = [
        Point::new(490.0, 10.0, 205.0),
        Point::new(20.0, 300.0, 90.0),
    ];
    assert!((middle - expected[0]).length() < 1e-9, "{middle:?}");
    assert!((size - expected[1]).length() < 1e-9, "{size:?}");
}

/// The player comes by on the ground too. So the pad only begins 10 cm above the head there, and there is none if that leaves less than 10 cm.
#[test]
fn pads_leave_the_way_back_free() {
    let own = [at(0.0)];
    let found = pad(&own, 16.0, [150.0, 250.0]).expect("there is room");
    let (middle, size) = PAD.filled(&placement(&found.block));
    assert!((middle.z - size.z / 2.0 - 160.0).abs() < 1e-9);
    assert!(pad(&own, 16.0, [150.0, 165.0]).is_none());
}

/// Moments at one wall in two directions are two groups, and a place where the player hardly ever is does not count.
#[test]
fn ways_are_told_apart() {
    let mut other = at(0.0);
    other.speed.y = -1000.0;
    let mut all = vec![at(0.0); 30];
    all.extend([other; 30]);
    all.push(at(900.0));
    let sizes: Vec<_> = groups(all).iter().map(Vec::len).collect();
    assert_eq!(sizes, [30, 30]);
}

/// A player who bounces off another place each time gets no launch pads.
#[test]
fn other_ways_each_time_get_no_pads() {
    let all: Vec<_> = (0..20).map(|step| at(200.0 * f64::from(step))).collect();
    assert!(groups(all).is_empty());
}
