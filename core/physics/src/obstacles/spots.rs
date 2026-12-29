//! Looks for a free place next to one where a body has no room, as Unreal does (0x142d45350, 0x142d431e0 and 0x142d40e60 in
//! KovaaKs, docs/porting-followup.md, C-107).

use std::ptr;

use super::{Body, Capsule, Obstacles, Probe, Trunk};
use crate::PHYSICS;
use geometry::gaps::gap;
use geometry::space::Point;

/// Returns the shortest way that moves a capsule out of another one, if it reaches into it or just touches it. If both have nearly the same middle, that is
/// forward (0x18001f490, 0x180024300 and 0x180026f10 in the library of shapes), or back if only the other one is a ball.
fn way_past(capsule: &Capsule, other: &Capsule) -> Option<Point> {
    let none = Point::default();
    let gap = gap(&capsule.ends(none), &other.ends(none));
    let into = capsule.radius + other.radius - gap.length();
    let is_round = |one: &Capsule| one.half <= one.radius;
    let ahead = if is_round(other) && !is_round(capsule) {
        -1.0
    } else {
        1.0
    };
    let is_apart = gap.dot(gap) >= PHYSICS.obstacles_exits.shared;
    let out = if is_apart {
        gap.unit() * -1.0
    } else {
        Point::new(ahead, 0.0, 0.0)
    };
    (into >= 0.0).then(|| out * into)
}

/// Returns a step with 32 bits, as the game adds them.
fn rounded(step: Point) -> Point {
    Point::from(step.axes().map(|part| f64::from(part as f32)))
}

/// Returns the way out of something for a whole body and whether that counts, or nothing if there is none. Without a way worth the name, that of
/// the smaller body comes on top, and only counts if there is one.
fn past(
    way_out: impl Fn(&Capsule) -> Option<Point>,
    [whole, small]: [&Capsule; 2],
) -> Option<(Point, bool)> {
    let way = way_out(whole)?;
    if way.length() > PHYSICS.obstacles_spots.nothing {
        return Some((way, true));
    }
    let rest = way_out(small);
    Some((rounded(way + rest.unwrap_or_default()), rest.is_some()))
}

/// Returns the steps to the sides that a body tries, in their order. One that already moves only tries the first.
fn sideways([x, y]: [f64; 2]) -> [[f64; 2]; 8] {
    if x == 0.0 || y == 0.0 {
        let one = if y == 0.0 { x } else { y };
        [
            [x, y],
            [-x, -y],
            [y, x],
            [-y, -x],
            [one, one],
            [one, -one],
            [-one, one],
            [-one, -one],
        ]
    } else {
        [
            [x, y],
            [-x, y],
            [x, -y],
            [-x, -y],
            [y, x],
            [-y, x],
            [y, -x],
            [-y, -x],
        ]
    }
}

impl Obstacles {
    /// Tells whether the way out of a body counts. If the bodies of a solid are one together, only the shortest way does with which a capsule is in none
    /// of them. If there is no such way, all of them count.
    fn counts(&self, body: &Body, [whole, small]: [&Capsule; 2]) -> bool {
        if !self.is_joined {
            return true;
        }
        let parts = || {
            let bodies = self.bodies.iter();
            bodies.filter(|part| part.place == body.place)
        };
        let is_out = |way: Point| {
            let moved = Capsule {
                middle: small.middle + way,
                ..*small
            };
            !parts().any(|part| part.holds(&moved))
        };
        let ways = parts().filter(|part| part.holds(small)).filter_map(|part| {
            let [way, _] = part.way_out(whole)?;
            Some((part, way))
        });
        let least = ways
            .filter(|(_, way)| is_out(*way))
            .min_by(|(_, one), (_, other)| one.length().total_cmp(&other.length()));
        least.is_none_or(|(first, _)| ptr::eq(&*first, body))
    }

    /// Returns the way out of everything that a capsule after a step reaches into, or nothing if it has room. It may touch things a
    /// little. If one of them has no way out, there is none at all. What only touches it does not count, unless it still holds the smaller body
    /// (0x142d40e60).
    fn squeeze(
        &self,
        capsule: &Capsule,
        step: Point,
        (others, trunks): (&[Capsule], &[Trunk]),
    ) -> Option<Point> {
        let less = |size: f64| f64::from(size as f32 - PHYSICS.obstacles_spots.shrink as f32);
        let whole = Capsule {
            middle: capsule.middle + step,
            ..*capsule
        };
        let small = Capsule {
            radius: less(whole.radius),
            half: less(whole.half),
            ..whole
        };
        let search = self.search(|| Probe::staying(&small));
        let bodies = self
            .bodies
            .iter()
            .enumerate()
            .filter(|(index, _)| self.opens((false, *index), search.as_ref()));
        let bodies = bodies
            .map(|(_, body)| body)
            .filter(|body| body.holds(&small))
            .filter(|body| self.counts(body, [&whole, &small]));
        let bodies_of = trunks.iter().filter_map(|trunk| {
            trunk.near(small.middle, Point::default(), small.half + small.radius)
        });
        let trunks = bodies_of.filter(|body| body.holds(&small));
        let others = others.iter();
        let others = others.filter(|other| way_past(&small, other).is_some());
        let ways = bodies.map(|body| {
            past(
                |capsule| body.way_out(capsule).map(|[way, _]| way),
                [&whole, &small],
            )
        });
        let ways = ways
            .chain(others.map(|other| past(|capsule| way_past(capsule, other), [&whole, &small])));
        let ways = ways.chain(trunks.map(|body| {
            past(
                |capsule| body.way_out(capsule).map(|[way, _]| way),
                [&whole, &small],
            )
        }));
        let none = (Point::default(), false);
        let sum = ways.into_iter().try_fold(none, |(sum, is_in), way| {
            way.map(|(way, counts)| (rounded(sum + way), is_in || counts))
        });
        let (sum, is_in) = sum.unwrap_or((Point::default(), true));
        is_in.then_some(sum)
    }

    /// Returns the step to the first free place for a capsule among other ones and bodies with flat sides, which is none if it already has room. A body that
    /// is new tries more steps than one that already moves. There may be no such place.
    pub fn free_step(
        &self,
        capsule: &Capsule,
        others: (&[Capsule], &[Trunk]),
        is_new: bool,
    ) -> Option<Point> {
        let none = Point::default();
        let Some(out) = self.squeeze(capsule, none, others) else {
            return Some(none);
        };
        let counts = |way: f64| {
            if way.abs() > PHYSICS.obstacles_spots.least {
                way
            } else {
                0.0
            }
        };
        let [x, y, z] = out.axes().map(counts);
        let has_room = |step: &Point| self.squeeze(capsule, *step, others).is_none();
        let up = (z != 0.0).then_some(Point::new(0.0, 0.0, z));
        if let Some(step) = up.filter(has_room) {
            return Some(step);
        }
        if x == 0.0 && y == 0.0 {
            return None;
        }
        let tries = if is_new { 8 } else { 1 };
        let sideways = sideways([x, y]);
        let sideways = sideways.iter().take(tries);
        let level = sideways.clone().map(|[x, y]| Point::new(*x, *y, 0.0));
        let both = sideways
            .map(|[x, y]| Point::new(*x, *y, z))
            .filter(|_| z != 0.0);
        level.chain(both).find(has_room)
    }
}
