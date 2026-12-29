//! The ways out of things: what moves a capsule out of a thing that it stands in (0x180015860 in the `PhysX3Common_x64.dll` of both games), and
//! what a way tells that begins in a full body (0x18004beb0).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::pushes::{rolled, squeezed};
use super::shells::sorted;
use super::sides::Side;
use super::solids::place_at;
use super::{Body, Capsule};
use crate::PHYSICS;
use geometry::gaps::gap;
use geometry::space::Point;

/// Returns the shorter one of two ways with their lengths, and the first one if both are equally long.
fn shorter(best: (Point, f64), next: (Point, f64)) -> (Point, f64) {
    if next.1 < best.1 { next } else { best }
}

/// Tells whether a direction is more than nothing.
fn leads(out: &Point) -> bool {
    out.axes()
        .iter()
        .any(|part| part.abs() > PHYSICS.obstacles_exits.aside)
}

impl Body {
    /// Returns the shortest way that moves a capsule out of the body, if it reaches into it or just touches it, and its direction, which is there even if the way has no
    /// length (0x180024070 and 0x142b17630).
    pub(super) fn way_out(&self, capsule: &Capsule) -> Option<[Point; 2]> {
        let is_ball = capsule.half <= capsule.radius;
        if self.is_hollow() {
            return if is_ball {
                self.roll_out(capsule)
            } else {
                self.squeeze_out(capsule)
            };
        }
        let along = |(out, depth): (Point, f64)| [out * depth, out];
        if !self.is_box && !is_ball {
            return self.way_apart(capsule).map(along);
        }
        let gap = gap(&capsule.ends(Point::default()), &self.corners);
        let outside = gap.length();
        if outside > 0.0 {
            let into = capsule.radius - outside;
            return (into >= 0.0).then(|| [gap.unit() * -into, gap.unit() * -1.0]);
        }
        let through = if is_ball {
            self.nearest_side(capsule)
        } else {
            self.way_through(capsule)
        };
        through.map(along)
    }

    /// Returns the way out of the nearest side for a ball whose middle is in the body, and its length, which is never less than nothing. If several sides of a box are equally
    /// near, those above and below count first, then those forward and back, and of two opposite ones the second. The library forgets that
    /// something has stretched another body, but only knows that for sure of one that the game has prepared (0x180026960 and 0x180027060).
    fn nearest_side(&self, ball: &Capsule) -> Option<(Point, f64)> {
        let depth = |(normal, distance): &(Point, f64)| {
            (*normal, ball.radius - ball.beyond(*normal, *distance))
        };
        if !self.is_box {
            let sides = if self.unstretched.is_empty() {
                &self.sides
            } else {
                &self.unstretched
            };
            let nearest = sides.iter().map(depth).reduce(shorter);
            return nearest.map(|(out, depth)| (out, depth.max(0.0)));
        }
        let axes = self.sides.chunks(2).cycle().skip(2).take(3);
        axes.flat_map(|axis| axis.iter().rev())
            .map(depth)
            .reduce(shorter)
    }

    /// Returns the shortest way that moves a capsule out of a body that is no box, and its length: out of a side, or across an edge and the
    /// capsule at once. There is none if one of these directions has room between both. The corners do not count, so somebody who is only close to
    /// one is moved too (0x180024560 and 0x180140250).
    fn way_apart(&self, capsule: &Capsule) -> Option<(Point, f64)> {
        let ends = capsule.ends(Point::default());
        let along = ends[1] - ends[0];
        let depth = |out: Point| {
            let levels = self.corners.iter().map(|corner| out.dot(*corner));
            let (from, to) = levels
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(from, to), level| {
                    (from.min(level), to.max(level))
                });
            let [least, most] = sorted(ends.map(|end| out.dot(end)));
            (most + capsule.radius >= from && to >= least - capsule.radius)
                .then_some((out, to - least + capsule.radius))
        };
        let edges = self
            .core
            .edges
            .iter()
            .map(|[from, to]| (self.corners[*to] - self.corners[*from]).cross(along));
        let edges = edges
            .filter(|out| out.dot(*out) >= PHYSICS.obstacles_exits.crossed)
            .map(Point::unit);
        let mut outs = self
            .sides
            .iter()
            .map(|(out, _)| *out)
            .chain(edges)
            .map(depth);
        let first = outs.next()??;
        outs.try_fold(first, |best, next| Some(shorter(best, next?)))
    }

    /// Returns the way that moves a capsule out of the flat sides that it touches, and its direction (0x18007e620). A side that it hardly misses is
    /// asked too, because the library has other numbers.
    fn squeeze_out(&self, capsule: &Capsule) -> Option<[Point; 2]> {
        let near = self.nearby(
            capsule.ends(Point::default()),
            capsule.radius + PHYSICS.obstacles_pushes.aside,
        );
        let triangles = near.flat_map(Side::triangles).map(|side| &side.own);
        squeezed(&self.frame, capsule, triangles, self.most())
    }

    /// Returns the same for a ball (0x1800275b0).
    fn roll_out(&self, ball: &Capsule) -> Option<[Point; 2]> {
        let near = self.nearby(
            [ball.middle; 2],
            ball.radius + PHYSICS.obstacles_pushes.aside,
        );
        rolled(
            &self.frame,
            ball,
            near.flat_map(Side::triangles).map(|side| &side.own),
            self.most(),
        )
    }

    /// Returns the direction and the length of the shortest way out for a capsule that is so deep in the body that even the line between the
    /// middles of its round ends is: out of a side, or across an edge (0x1800228b0, and 0x1800a7080 for ways).
    fn way_through(&self, capsule: &Capsule) -> Option<(Point, f64)> {
        let [low, high] = capsule.ends(Point::default());
        let axis = (high - low).unit();
        let sides = self.sides.iter();
        let sides = sides.map(|(normal, distance)| {
            (*normal, capsule.radius - capsule.beyond(*normal, *distance))
        });
        let nearest = sides.reduce(shorter)?;
        let edges = self.sides.iter().enumerate().flat_map(|(count, (one, _))| {
            let others = self.sides.iter().skip(count + 1);
            others.map(|(other, _)| one.cross(*other).unit())
        });
        let outs = edges
            .map(|edge| edge.cross(axis))
            .filter(leads)
            .map(Point::unit);
        let outs = outs.flat_map(|out| [out, out * -1.0]).map(|out| {
            let end = self
                .corners
                .iter()
                .map(|corner| out.dot(*corner))
                .fold(f64::NEG_INFINITY, f64::max);
            (out, capsule.radius - capsule.beyond(out, end))
        });
        Some(outs.fold(nearest, shorter))
    }

    /// Returns the direction out of the body, how far a capsule is in it, and the place where both touch, for a way that begins in it (0x18004beb0 and
    /// 0x18003b350). The edges of the body are round for that. If these leave no depth, larger capsules tell the way.
    pub(super) fn exit(&self, capsule: &Capsule) -> Option<(Point, f64, Point)> {
        let ends = capsule.ends(Point::default());
        if gap(&ends, &self.corners).length() >= capsule.radius {
            return None;
        }
        let step = gap(&ends, &self.core.corners);
        let far = step.length();
        if far == 0.0 {
            let through = self.way_through(capsule);
            return through.map(|(out, depth)| {
                (
                    out,
                    depth,
                    place_at(&self.corners, capsule.ends(out * depth), out),
                )
            });
        }
        let (out, depth) = (step.unit() * -1.0, self.core.margin + capsule.radius - far);
        let place = place_at(&self.core.corners, ends, out) + out * self.core.margin;
        let (out, depth) = if depth > 0.0 {
            (out, depth)
        } else {
            self.way_away(capsule)
        };
        Some((out, depth, place))
    }
}
