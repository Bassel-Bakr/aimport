//! Cuts off the corners of the walls along which zones throw a player, because each corner takes a part of the speed in
//! Aimbeast (docs/porting-followup.md, C-041).

#[cfg(test)]
mod tests;

use crate::spawn::hole::Hole;
use contracts::scenario::map::Map;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Point, Rotation, bounds};

/// Way in centimetres from a corner to where the new side begins.
const CUT: f64 = 50.0;

/// Thickness in centimetres of a new side.
const PLATE: f64 = 10.0;

/// An upright edge of a wall, from its lowest to its highest point.
type Edge = [Point; 2];

/// Returns an invisible box for each corner of the round walls that guide the player on the way through a hole.
pub(crate) fn cut_corners(map: &Map, hole: &Hole) -> Vec<Solid> {
    let (low, high) = bounds(&hole.space.bodies().concat());
    let is_near = |[_, corner, _]: &[Edge; 3]| {
        let Point { x, y, .. } = corner[0];
        (low.x..=high.x).contains(&x) && (low.y..=high.y).contains(&y)
    };
    let guides = map.solids.iter().filter(|solid| {
        let is_round = matches!(solid.shape, Shape::Tube(_));
        is_round && solid.surface.stops_characters() && hole.keeps(solid)
    });
    let corners = guides.flat_map(inner_corners);
    corners.filter(is_near).filter_map(side).collect()
}

/// Returns the inner edges of a round wall, each with those before and after it.
fn inner_corners(wall: &Solid) -> Vec<[Edge; 3]> {
    let bodies = wall.bodies();
    let edges: Vec<Edge> = bodies.iter().map(|body| [body[0], body[4]]).collect();
    let count = edges.len();
    let corner = |at: usize| [(at + count - 1) % count, at, (at + 1) % count].map(|at| edges[at]);
    (0..count).map(corner).collect()
}

/// Returns the box that cuts off a corner, if it is upright.
fn side([before, corner, after]: [Edge; 3]) -> Option<Solid> {
    let [low, high] = corner;
    let level = |to: Point| Point::new(to.x, to.y, 0.0);
    let ends = [before, after].map(|edge| level(edge[0] - low).unit() * CUT);
    let inward = (ends[0] + ends[1]).unit();
    let width = ends[1] - ends[0];
    let is_upright = level(high - low) == Point::default();
    let yaw = inward.y.atan2(inward.x).to_degrees();
    is_upright.then(|| Solid {
        shape: Shape::Box,
        position: (low + high) * 0.5 + (ends[0] + ends[1]) * 0.5 - inward * (PLATE / 2.0),
        rotation: Rotation::from_degrees(0.0, 0.0, yaw),
        size: Point::new(PLATE, width.length(), high.z - low.z),
        surface: Surface::CharacterClip,
    })
}
