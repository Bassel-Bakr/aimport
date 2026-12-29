//! What a body of Aimbeast meets among the solids of a map and the bodies of others. It can stand with a flat base instead of its round end
//! (0x1429fa870).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::{Body, Capsule, Solids, sweep};
use crate::PHYSICS;
use crate::ground::{Ground, Hit, Way};
use geometry::gaps::{gap, gap_to};
use geometry::maths::Maths;
use geometry::space::Point;
use std::array;

/// What is solid for somebody who may stand with a flat base.
#[derive(Debug)]
pub struct Soles<'a> {
    /// What is solid for its capsule.
    pub solids: Solids<'a>,
    /// Whether it stands with a flat base (`bUseFlatBaseForFloorChecks`, the bit 2 at +0x389).
    pub is_flat: bool,
}

/// The box with which somebody looks for a floor.
struct Base {
    /// Its corners.
    corners: [Point; 8],
    /// Three of the directions out of its sides. The others are opposite.
    outs: [Point; 3],
}

impl Base {
    /// Returns the box of a capsule, which is as high as that and turned by an angle in degrees.
    fn new(capsule: &Capsule, turn: f64) -> Self {
        let half = PHYSICS.obstacles_floors.flat * capsule.radius;
        let (sin, cos) = turn.to_radians().sine_cosine();
        let outs = [
            Point::new(cos, sin, 0.0),
            Point::new(-sin, cos, 0.0),
            Point::new(0.0, 0.0, 1.0),
        ];
        let sizes = [half, half, capsule.half];
        let corner = |index: usize| {
            (0..3).fold(capsule.middle, |corner, axis| {
                let side = if index >> axis & 1 == 0 {
                    sizes[axis]
                } else {
                    -sizes[axis]
                };
                corner + outs[axis] * side
            })
        };
        Self {
            corners: array::from_fn(corner),
            outs,
        }
    }

    /// Returns the box after a step.
    fn after(&self, step: Point) -> [Point; 8] {
        self.corners.map(|corner| corner + step)
    }

    /// Returns the way out of other corners through one of the sides of the box, or of those with other directions out of them, whichever is
    /// the shortest.
    fn way_out(&self, others: &[Point], sides: impl Iterator<Item = Point>) -> Point {
        let own = self.outs.into_iter().flat_map(|out| [out, out * -1.0]);
        let ways = own.chain(sides).map(|out| {
            let far = |corners: &[Point]| {
                corners
                    .iter()
                    .map(|corner| corner.dot(out))
                    .fold(f64::NEG_INFINITY, f64::max)
            };
            let near = self
                .corners
                .iter()
                .map(|corner| corner.dot(out))
                .fold(f64::INFINITY, f64::min);
            out * (far(others) - near).max(0.0)
        });
        let least = ways.reduce(|one, other| {
            if other.length() < one.length() {
                other
            } else {
                one
            }
        });
        least.unwrap_or_default()
    }

    /// Returns what it is in, with the shortest way out of that.
    fn inside(capsule: &Capsule, point: Point, out: Point, other: Option<usize>) -> Hit {
        let up = Point::new(0.0, 0.0, 1.0);
        let normal = if out.length() > 0.0 { out.unit() } else { up };
        Hit {
            is_inside: true,
            time: 0.0,
            place: capsule.middle,
            point,
            normal,
            side: normal,
            rise: normal.z as f32,
            depth: out.length(),
            can_step: other.is_none(),
            other,
        }
    }

    /// Returns where it meets a body on a way, or that it is in it before that.
    fn meet(&self, body: &Body, capsule: &Capsule, way: Point) -> Option<Hit> {
        if !body.is_on_way(capsule, way) {
            return None;
        }
        let (step, point) = gap_to(&self.corners, &body.corners);
        if step.length() <= 0.0 {
            let out = self.way_out(&body.corners, body.sides.iter().map(|(out, _)| *out));
            return Some(Self::inside(capsule, point, out, None));
        }
        let (time, normal) = sweep(|step| self.after(step), &body.corners, 0.0, way)?;
        let (_, point) = gap_to(&self.after(way * time), &body.corners);
        let side = body.side(way, normal, point);
        Some(Hit {
            is_inside: false,
            time,
            place: capsule.middle + way * time,
            point,
            normal,
            side,
            rise: side.z as f32,
            depth: 0.0,
            can_step: true,
            other: None,
        })
    }

    /// Returns where it meets the capsule of somebody else, who has a place among the others, on a way, or that it is in it before that.
    fn meet_other(
        &self,
        (place, other): (usize, &Capsule),
        capsule: &Capsule,
        way: Point,
    ) -> Option<Hit> {
        let ends = other.ends(Point::default());
        let step = gap(&self.corners, &ends);
        if step.length() < other.radius {
            let away = if step.length() > 0.0 {
                step.unit() * -1.0
            } else {
                Point::new(0.0, 0.0, 1.0)
            };
            let out = away * (other.radius - step.length());
            return Some(Self::inside(capsule, capsule.middle, out, Some(place)));
        }
        let (time, normal) = sweep(|step| self.after(step), &ends, other.radius, way)?;
        let (_, point) = gap_to(&self.after(way * time), &ends);
        Some(Hit {
            is_inside: false,
            time,
            place: capsule.middle + way * time,
            point: point + normal * other.radius,
            normal,
            side: normal,
            rise: normal.z as f32,
            depth: 0.0,
            can_step: false,
            other: Some(place),
        })
    }
}

impl Soles<'_> {
    /// Returns the first solid that the flat base of a capsule meets this far below it. The game tries that turned by 45 degrees first, and
    /// only takes the other one if this meets nothing (0x1429fa870).
    fn flat_below(&self, capsule: &Capsule, depth: f64) -> Option<Hit> {
        let way = Point::new(0.0, 0.0, -depth);
        PHYSICS.obstacles_floors.turns.iter().find_map(|turn| {
            let base = Base::new(capsule, *turn);
            let bodies = self.solids.obstacles.bodies.iter().enumerate();
            let bodies = bodies
                .filter_map(|(index, body)| base.meet(&body, capsule, way).map(|hit| (index, hit)));
            let others = self.solids.numbered();
            let others = others.filter_map(|(index, other)| {
                base.meet_other(other, capsule, way).map(|hit| (index, hit))
            });
            let hits = bodies.chain(others);
            let hits = hits.map(|(index, hit)| {
                (
                    index,
                    if hit.is_inside {
                        -hit.depth
                    } else {
                        hit.time * depth
                    },
                    hit,
                )
            });
            self.solids.obstacles.bodies.order.first(way, hits)
        })
    }
}

impl Ground for Soles<'_> {
    /// Tells whether anything is solid for it.
    fn is_solid(&self) -> bool {
        self.solids.is_solid()
    }

    /// Passes on what a capsule meets.
    fn meet(&self, capsule: &Capsule, way: Point, tell: impl FnMut(Hit)) {
        self.solids.meet(capsule, way, tell);
    }

    /// Returns the first solid that a capsule or its flat base meets below it.
    fn below(&self, capsule: &Capsule, depth: f64) -> Option<Hit> {
        if self.is_flat && self.is_solid() {
            self.flat_below(capsule, depth)
        } else {
            self.solids.below(capsule, depth)
        }
    }

    /// Tells whether a capsule touches something or somebody.
    fn touches(&self, capsule: &Capsule) -> bool {
        self.solids.touches(capsule)
    }

    /// Returns what a line down meets first.
    fn line(&self, from: Point, depth: f64) -> Option<Hit> {
        self.solids
            .line_by(from, depth, (Body::entry, Capsule::entry))
    }

    /// Notices the side that has stopped a capsule.
    fn bump(&mut self, hit: &Hit) {
        self.solids.bump(hit);
    }

    /// Notices what a capsule has met on a way.
    fn tell(&mut self, hit: &Hit, way: Point) {
        self.solids.tell(hit, way);
    }

    /// Notices a way of the capsule.
    fn pass(&mut self, way: Way) {
        self.solids.pass(way);
    }

    /// Returns how much it has met and how many ways it went.
    fn told(&self) -> [usize; 2] {
        self.solids.told()
    }

    /// Forgets all of both but the first ones.
    fn forget(&mut self, [met, ways]: [usize; 2]) {
        self.solids.forget([met, ways]);
    }
}
