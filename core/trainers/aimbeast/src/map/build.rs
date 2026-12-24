//! Builds solids from the blocks of the map editor.
//!
//! The size and origin of each block are measured in the game's own meshes. Only boxes can be invisible, so other invisible
//! shapes become hollow shells of thin boxes. Visible shapes without a block of their own are tiled with triangular ones,
//! which is exact.

use crate::common::blocks::BALL;
use crate::common::blocks::Block;
use crate::common::blocks::COVE;
use crate::common::blocks::CUBE;
use crate::common::blocks::CYLINDER;
use crate::common::blocks::HOLE;
use crate::common::blocks::INVISIBLE;
use crate::common::blocks::Kind;
use crate::common::blocks::QUARTER;
use crate::common::blocks::QUARTER_CONE;
use crate::common::blocks::TUBE;
use crate::map::shells::TINY;
use crate::map::shells::TINY_SHARE;
use crate::map::shells::boxed;
use crate::map::shells::tiled;
use geometry::solid::Shape;
use geometry::solid::Solid;
use geometry::solid::Surface;
use geometry::space::Face;
use geometry::space::Point;
use geometry::space::Rotation;
use geometry::space::hull;
use std::f64::consts::SQRT_2;

/// Widths of the boxes that fill the tip of an invisible cone, as shares of its own. The sides leave
/// a hole there that is smaller than the first one.
const TIP: [f64; 7] = [0.32, 0.16, 0.08, 0.04, 0.02, 0.01, 0.005];

/// Builds a solid. What nobody sees gets invisible blocks.
pub(crate) fn build(solid: &Solid) -> Vec<Block> {
    if solid.surface != Surface::Wall {
        return build_invisible(solid);
    }
    let Solid {
        position,
        rotation,
        size,
        ..
    } = *solid;
    match solid.shape {
        Shape::Box => vec![CUBE.fill(position, rotation, size)],
        Shape::Cylinder => vec![CYLINDER.fill(position, rotation, size)],
        Shape::Ball => vec![BALL.fill(position, rotation, size)],
        Shape::Tube(hole) if hole <= HOLE => rings(solid, hole),
        Shape::Tube(_) => slabs(solid, CUBE),
        Shape::Cone => (0..4).map(|turn| quarter_cone(solid, turn)).collect(),
        Shape::Quarter => vec![turned(solid, QUARTER)],
        Shape::Cove => vec![turned(solid, COVE)],
        Shape::Convex(_) => {
            let bodies = solid.bodies().into_iter();
            bodies.flat_map(|corners| tiled(&hull(&corners))).collect()
        }
    }
}

/// Builds a solid from invisible boxes.
fn build_invisible(solid: &Solid) -> Vec<Block> {
    match solid.shape {
        Shape::Box => vec![INVISIBLE.fill(solid.position, solid.rotation, solid.size)],
        Shape::Tube(_) => slabs(solid, INVISIBLE),
        _ => {
            let bodies = solid.bodies().into_iter();
            bodies.flat_map(|corners| boxed(&hull(&corners))).collect()
        }
    }
}

/// Fills the tip of an invisible cone, where its sides leave a hole, with boxes from its base up to
/// its sides. Other solids have none.
pub(crate) fn tip(solid: &Solid) -> impl Iterator<Item = Block> {
    let widths = TIP.into_iter().filter(|width| {
        let is_hollow = matches!(solid.surface, Surface::Glass | Surface::CharacterClip);
        is_hollow && solid.shape == Shape::Cone && width * solid.size.x.min(solid.size.y) > TINY
    });
    widths.map(|width| {
        let height = 1.0 - SQRT_2 * width;
        let middle = solid.place(Point::new(0.0, 0.0, (height - 1.0) / 2.0));
        let size = solid.size.scaled(Point::new(width, width, height));
        INVISIBLE.fill(middle, solid.rotation, size)
    })
}

/// Builds a round wall from walls in each other, because the share of the width
/// that is empty in a block cannot change.
fn rings(solid: &Solid, hole: f64) -> Vec<Block> {
    let hole = hole.max(0.05);
    let mut widths = vec![1.0];
    while let Some(width) = widths
        .last()
        .filter(|width| *width * HOLE > hole + TINY_SHARE)
    {
        widths.push((width * HOLE).max(hole / HOLE));
    }
    let widths = widths.into_iter().map(|width| {
        let size = solid.size.scaled(Point::new(width, width, 1.0));
        TUBE.fill(solid.position, solid.rotation, size)
    });
    widths.collect()
}

/// Builds a round wall from a flat box for each part of the circle. They overlap
/// at the outside.
fn slabs(solid: &Solid, kind: Kind) -> Vec<Block> {
    let bodies = solid.bodies().into_iter();
    let boxes = bodies.filter_map(|corners| smallest_box(&hull(&corners), &corners));
    let boxes = boxes.map(|(middle, rotation, size)| kind.fill(middle, rotation, size));
    boxes.collect()
}

/// Finds the smallest box around a body that has a side of the body, as its
/// middle, turn and size.
fn smallest_box(faces: &[Face], corners: &[Point]) -> Option<(Point, Rotation, Point)> {
    let turns = faces.iter().flat_map(|face| {
        let next = face.corners.iter().cycle().skip(1);
        let edges = face.corners.iter().zip(next);
        edges.map(|(from, to)| along(*to - *from, face.normal))
    });
    let boxes = turns.map(|rotation| {
        let ends = rotation.axes().map(|axis| {
            let distances = corners.iter().map(|corner| corner.dot(axis));
            let low = distances.clone().fold(f64::INFINITY, f64::min);
            (low, distances.fold(f64::NEG_INFINITY, f64::max))
        });
        let middle = Point::from(ends.map(|(low, high)| f64::midpoint(low, high)));
        let size = Point::from(ends.map(|(low, high)| high - low));
        (rotation.apply(middle), rotation, size)
    });
    let volume = |size: Point| size.axes().iter().product::<f64>();
    boxes.min_by(|a, b| volume(a.2).total_cmp(&volume(b.2)))
}

/// Returns the turn of a box with its length along a step and its top along a
/// normal, which must be at right angles to the step.
pub(crate) fn along(step: Point, normal: Point) -> Rotation {
    let x = (step - normal * step.dot(normal)).unit();
    Rotation::from_axes([x, normal.cross(x), normal])
}

/// Returns a turn about the axis up by some quarters of a circle, after which
/// the solid is turned.
fn quarter_turn(solid: &Solid, turns: u8) -> Rotation {
    let turn = Rotation::from_degrees(0.0, 0.0, 90.0 * f64::from(turns));
    solid.rotation.after(turn)
}

/// Returns the size of a box after a quarter turn about the axis up.
fn sideways(size: Point) -> Point {
    Point::new(size.y, size.x, size.z)
}

/// Builds a solid that has its full corner where the block has it after a
/// quarter turn.
fn turned(solid: &Solid, kind: Kind) -> Block {
    kind.fill(solid.position, quarter_turn(solid, 1), sideways(solid.size))
}

/// Builds one quarter of a cone.
fn quarter_cone(solid: &Solid, turns: u8) -> Block {
    let rotation = quarter_turn(solid, turns);
    let size = if turns.is_multiple_of(2) {
        solid.size
    } else {
        sideways(solid.size)
    };
    let size = size.scaled(Point::new(0.5, 0.5, 1.0));
    let middle = Point::new(size.x / 2.0, -size.y / 2.0, 0.0);
    let middle = solid.position + rotation.apply(middle);
    QUARTER_CONE.fill(middle, rotation, size)
}
