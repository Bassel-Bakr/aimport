//! Lists of things for tests.

use crate::common::blocks::Block;
use crate::common::places::structs;
use crate::file::parts::NamedValue;
use crate::zone::things::PAD;
use crate::zone::things::PADS;
use crate::zone::things::PORTAL;
use crate::zone::things::PORTALS;
use crate::zone::things::pad;
use crate::zone::things::portal;
use geometry::space::Point;
use geometry::space::Rotation;

/// Returns a list with one launch pad that has this speed and direction.
pub fn pads(rotation: Rotation, speed: f64, directions: [f64; 3]) -> NamedValue {
    let size = Point::new(1.0, 1.0, 1.0);
    let block = PAD.fill(Point::default(), rotation, size);
    structs(&PADS, vec![pad(&block, speed, directions)])
}

/// Returns a list with two teleporters. The first one leads to the second one, which has this place,
/// turn and scale.
pub fn portals(position: Point, rotation: Rotation, scale: f64) -> NamedValue {
    let size = Point::new(1.0, 1.0, 1.0);
    let into = PORTAL.fill(Point::new(5000.0, 0.0, 0.0), Rotation::default(), size);
    let out = Block {
        position,
        rotation,
        scale: size * scale,
        ..into
    };
    structs(
        &PORTALS,
        vec![portal(&into, 1, Some(2)), portal(&out, 2, None)],
    )
}
