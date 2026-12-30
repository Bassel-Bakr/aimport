//! Lists of things for tests.

use crate::common::blocks::Block;
use crate::common::places::structs;
use crate::common::portals::PORTAL;
use crate::file::parts::NamedValue;
use crate::zone::things::{Leading, PAD, PADS, PORTALS, pad, portal};
use geometry::space::{Point, Rotation};

/// Returns a list with one launch pad that has this speed and direction.
pub(crate) fn pads(rotation: Rotation, speed: f64, directions: [f64; 3]) -> NamedValue {
    let size = Point::new(1.0, 1.0, 1.0);
    let block = PAD.fill(Point::default(), rotation, size);
    structs(
        &PADS,
        vec![pad(&block, [speed; 2], [[0.0; 2]; 2], directions)],
    )
}

/// Returns a list with two teleporters. The first one leads to the second one, which has this place,
/// turn and scale.
pub(crate) fn portals(position: Point, rotation: Rotation, scale: f64) -> NamedValue {
    let size = Point::new(1.0, 1.0, 1.0);
    let leading = Leading {
        stops: true,
        is_random: false,
        is_seen: false,
    };
    let into = PORTAL.fill(Point::new(5000.0, 0.0, 0.0), Rotation::default(), size);
    let out = Block {
        position,
        rotation,
        scale: size * scale,
        ..into
    };
    structs(
        &PORTALS,
        vec![
            portal(&into, 1, &[2], leading),
            portal(&out, 2, &[], leading),
        ],
    )
}
