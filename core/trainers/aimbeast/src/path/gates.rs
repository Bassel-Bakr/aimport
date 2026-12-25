//! The gates of a track: launch pads across the way of a bot, each of which sends it on to the next one.

use crate::common::pads::TrackPad;
use geometry::space::{Point, Rotation};
use physics::heights::search::Genes;

/// Drift in centimetres from the path that the check allows, which is also half the width and height of
/// a gate.
pub(crate) const ALLOWED: f64 = 10.0;

/// Thickness in centimetres of a gate along the way to it.
const THICKNESS: f64 = 20.0;

/// Shortest way in centimetres between two pads.
const SPACING: f64 = 40.0;

/// Fewest frames a second, during each of which the bot must not cross a whole pad.
pub(crate) const SLOWEST_FRAMES: f64 = 60.0;

/// Share by which the time of a frame varies in the check.
pub(crate) const JITTER: f64 = 0.1;

/// Untuned gates: they stand at their points and aim straight at the next one.
pub(crate) const UNTUNED: Genes<2> = [0.0, 0.0];

/// Builds the gate at a point that the bot comes to from a direction, which it touches when its middle
/// is there, and which sends it on in another direction.
fn gate(point: Point, before: Point, after: Point, radius: f64, speed: f64) -> TrackPad {
    TrackPad {
        middle: point + before * (radius + THICKNESS / 2.0),
        rotation: facing(before),
        size: Point::new(THICKNESS, 2.0 * ALLOWED, 2.0 * ALLOWED),
        speed: after * speed,
    }
}

/// Returns the point of a gate: where the middle of a body with this radius is when it touches it.
pub(crate) fn turn(gate: &TrackPad, radius: f64) -> Point {
    let before = gate.rotation.apply(Point::new(1.0, 0.0, 0.0));
    gate.middle - before * (radius + THICKNESS / 2.0)
}

/// Builds the gates at the points of a closed path for a body with a radius and a speed on each way, tuned by how
/// far each one stands before its point and how much it aims to the inside of its bend.
pub(crate) fn gates(
    points: &[Point],
    radius: f64,
    paces: &[f64],
    [lead, bend]: Genes<2>,
) -> Vec<TrackPad> {
    let count = points.len() - 1;
    let way = |index: usize| direction(points[index + 1] - points[index]);
    let gates = (0..count).map(|index| {
        let before = way((index + count - 1) % count);
        let after = way(index);
        let aim = direction(after + (after - before) * bend);
        gate(
            points[index] - before * lead,
            before,
            aim,
            radius,
            paces[index],
        )
    });
    gates.collect()
}

/// Returns the turn whose first axis leads in a direction of length 1.
fn facing(along: Point) -> Rotation {
    let pitch = along.z.clamp(-1.0, 1.0).asin().to_degrees();
    let yaw = along.y.atan2(along.x).to_degrees();
    Rotation::from_degrees(0.0, pitch, yaw)
}

/// Returns the way between two gates for a body of a radius and a speed: at least the way of the longest
/// frame of the check at the fewest frames, so that no frame crosses two gates, and at least the width of
/// the body and the thickness of a gate with room to spare, so that it never touches two at once.
pub(crate) fn spacing(radius: f64, speed: f64) -> f64 {
    let frame = speed * (1.0 + JITTER) / SLOWEST_FRAMES;
    SPACING.max(frame).max(2.0 * radius + THICKNESS + ALLOWED)
}

/// Returns how far from its path a body of a radius may reach a gate: its drift and radius, and the
/// half width and thickness of the gate.
pub(crate) fn reach(radius: f64) -> f64 {
    2.0 * (radius + ALLOWED) + THICKNESS
}

/// Returns a way of length 1, or ahead along x if it has no length.
pub(crate) fn direction(way: Point) -> Point {
    let length = way.length();
    if length > 0.0 {
        way * (1.0 / length)
    } else {
        Point::new(1.0, 0.0, 0.0)
    }
}
