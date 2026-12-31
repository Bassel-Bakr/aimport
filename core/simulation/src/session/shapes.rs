//! Where rays and balls meet the shapes of bots and of the player.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::zones::actor::Actor;
use contracts::scenario::profiles::{Head, Hitbox, Shape};
use geometry::space::Point;
use physics::walls::Rule;

/// The shape that a bot shows, with its size now.
pub(super) struct Form {
    /// That without the sides of a box.
    pub hitbox: Hitbox,
    /// How far a box reaches ahead and to the sides from its middle.
    pub wide: [f64; 2],
}

impl Form {
    /// Returns where the middle of what a bot shows is, and its shape.
    pub fn of<R: Rule>(actor: &Actor<R>) -> (Point, Self) {
        let (middle, hitbox) = actor.target();
        (
            middle,
            Self {
                hitbox,
                wide: actor.sides(),
            },
        )
    }

    /// Returns how far the sides of a box are from its middle.
    pub fn sides(&self) -> [f64; 3] {
        let [ahead, aside] = self.wide;
        [ahead, aside, self.hitbox.height / 2.0]
    }
}

/// Returns how far a point moves in a direction of length 1 until it gets into an upright capsule around the origin.
pub(super) fn entry(from: Point, way: Point, hitbox: &Hitbox) -> Option<f64> {
    rounded(from, way, 0.0, hitbox)
        .into_iter()
        .flatten()
        .reduce(f64::min)
}

/// Returns the same for a ray or a ball with a radius and the shape that a bot shows, first for the body and then for the head. These have only an outside, so what begins in
/// one of them leaves it (flags 0x607 at 0x142b4eb28 and 0x142b4efed, 0x180030350 of `PhysX3Common_x64.dll` for a ray and 0x180112500 for a ball).
pub(super) fn faces(from: Point, way: Point, radius: f64, form: &Form) -> [Option<f64>; 2] {
    let [body, head] = parts(from, way, radius, form);
    let [in_body, in_head] = nearest(from, form)
        .map(|place| place.is_some_and(|place| (place - from).length() <= radius));
    [body.filter(|_| !in_body), head.filter(|_| !in_head)]
}

/// Returns the same for the middle of a ball with a radius, first until it touches the body and then until it touches the head. A box has
/// no head (AB_M_BOT 8898, 9216), and is not turned here.
fn parts(from: Point, way: Point, radius: f64, form: &Form) -> [Option<f64>; 2] {
    if form.hitbox.shape == Shape::Box {
        return [boxed(from, way, radius, form.sides()), None];
    }
    rounded(from, way, radius, &form.hitbox)
}

/// Returns that for a shape that is no box.
fn rounded(from: Point, way: Point, radius: f64, hitbox: &Hitbox) -> [Option<f64>; 2] {
    let head = hitbox.head.as_ref();
    [
        capsule(from, way, half(hitbox), hitbox.radius + radius),
        head.and_then(|head| meets(from - top(hitbox, head), way, head.radius + radius)),
    ]
}

/// Returns the places on the body and on the head that are nearest to a place. One that is inside is the nearest itself (0x142b34cd0).
pub(super) fn nearest(place: Point, form: &Form) -> [Option<Point>; 2] {
    let hitbox = &form.hitbox;
    if hitbox.shape == Shape::Box {
        let mut axes = place.axes();
        axes.iter_mut()
            .zip(form.sides())
            .for_each(|(part, side)| *part = part.clamp(-side, side));
        return [Some(Point::from(axes)), None];
    }
    let half = half(hitbox);
    let middle = Point::new(0.0, 0.0, place.z.clamp(-half, half));
    let head = hitbox.head.as_ref();
    [
        Some(on_ball(place, middle, hitbox.radius)),
        head.map(|head| on_ball(place, top(hitbox, head), head.radius)),
    ]
}

/// Returns the place in a ball that is nearest to a place.
fn on_ball(place: Point, middle: Point, radius: f64) -> Point {
    let way = place - middle;
    if way.length() <= radius {
        place
    } else {
        middle + way.unit() * radius
    }
}

/// Returns how far the middle of a round end of a body is above the middle of the body.
fn half(hitbox: &Hitbox) -> f64 {
    (hitbox.height / 2.0 - hitbox.radius).max(0.0)
}

/// Returns the middle of a head.
fn top(hitbox: &Hitbox, head: &Head) -> Point {
    Point::new(0.0, 0.0, hitbox.height / 2.0 + head.offset)
}

/// Returns how far a point moves in a direction until it gets into an upright capsule around the origin.
fn capsule(from: Point, way: Point, half: f64, radius: f64) -> Option<f64> {
    let level = |point: Point| Point::new(point.x, point.y, 0.0);
    let side = meets(level(from), level(way), radius);
    let side = side.filter(|far| (from.z + far * way.z).abs() <= half);
    let ends = [-half, half].map(|height| {
        let middle = Point::new(0.0, 0.0, height);
        meets(from - middle, way, radius)
    });
    [side, ends[0], ends[1]]
        .into_iter()
        .flatten()
        .reduce(f64::min)
}

/// Returns how far the middle of a ball moves in a direction until it touches a box around the origin whose sides are so far away.
fn boxed(from: Point, way: Point, radius: f64, sides: [f64; 3]) -> Option<f64> {
    if radius == 0.0 {
        return pierced(from, way, sides);
    }
    let flat = (0..3).filter_map(|axis| {
        let mut wide = sides;
        wide[axis] += radius;
        pierced(from, way, wide)
    });
    let edges = (0..3).flat_map(|axis| {
        [[-1.0, -1.0], [-1.0, 1.0], [1.0, -1.0], [1.0, 1.0]].map(|ends| (axis, ends))
    });
    let round = edges.filter_map(|(axis, ends)| {
        let [one, other] = [(axis + 1) % 3, (axis + 2) % 3];
        let turned = |point: [f64; 3]| Point::new(point[one], point[other], point[axis]);
        let edge = Point::new(ends[0] * sides[one], ends[1] * sides[other], 0.0);
        capsule(
            turned(from.axes()) - edge,
            turned(way.axes()),
            sides[axis],
            radius,
        )
    });
    flat.chain(round).reduce(f64::min)
}

/// Returns how far a point moves in a direction until it gets into a box around the origin whose sides are so far away.
fn pierced(from: Point, way: Point, sides: [f64; 3]) -> Option<f64> {
    let (from, way) = (from.axes(), way.axes());
    let (mut enters, mut leaves) = (0.0_f64, f64::INFINITY);
    for axis in 0..3 {
        if way[axis] == 0.0 {
            if from[axis].abs() > sides[axis] {
                return None;
            }
            continue;
        }
        let ends = [-1.0, 1.0].map(|side| (side * sides[axis] - from[axis]) / way[axis]);
        enters = enters.max(ends[0].min(ends[1]));
        leaves = leaves.min(ends[0].max(ends[1]));
    }
    (enters <= leaves).then_some(enters)
}

/// Returns after how many times a way a point gets into a ball around the origin.
fn meets(from: Point, way: Point, radius: f64) -> Option<f64> {
    let (square, along) = (way.dot(way), from.dot(way));
    let root = along * along - square * (from.dot(from) - radius * radius);
    let far = (-along - root.max(0.0).sqrt()) / square;
    (root >= 0.0 && far >= 0.0).then_some(far)
}
