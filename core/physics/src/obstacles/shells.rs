//! Things that have nothing behind their flat sides, such as most meshes of KovaaKs: what a capsule or a ball meets of them on a way, and how
//! it gets out of them (0x180101720, 0x18010ebd0, 0x18010f090, 0x180033880 and 0x18012d750 in its `PhysX3Common_x64.dll`).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::pushes::{is_rolling, is_touching};
use super::sides::Side;
use super::{Body, Capsule, Filling, Room, sweep, way_to};
use crate::PHYSICS;
use geometry::gaps::{gap, gap_to};
use geometry::space::{Face, Point};

/// What something round meets of flat sides on a way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Contact {
    /// After which part of the way.
    pub time: f64,
    /// The direction out of what it meets there.
    pub normal: Point,
    /// The direction out of the side.
    pub side: Point,
    /// How far that leads up with the numbers of the engine.
    pub rise: f32,
    /// The place of the side that is the nearest there, on the way to which nothing is left.
    pub point: Point,
    /// How far it was in it before the way began, if it was.
    pub depth: Option<f64>,
}

/// Returns the least and the most of two distances.
pub(super) fn sorted([one, other]: [f64; 2]) -> [f64; 2] {
    [one.min(other), one.max(other)]
}

/// Tells whether the middles of the round ends of something can get to a side on a way, as far as its plane and the box around it tell.
pub(super) fn is_on_way(side: &Side, ends: &[Point; 2], radius: f64, way: Point) -> bool {
    let face = &side.face;
    let levels = sorted(ends.map(|end| face.normal.dot(end) - face.distance));
    let further = sorted([0.0, face.normal.dot(way)]);
    if levels[0] + further[0] > radius || levels[1] + further[1] < -radius {
        return false;
    }
    is_reached(&[side.low, side.high], ends, radius, way)
}

/// Tells the same for a box and only by that.
pub(super) fn is_reached([low, high]: &Room, ends: &[Point; 2], radius: f64, way: Point) -> bool {
    let (low, high, way) = (low.axes(), high.axes(), way.axes());
    let ends = ends.map(Point::axes);
    (0..3).all(|axis| {
        let [least, most] = sorted(ends.map(|end| end[axis]));
        let further = sorted([0.0, way[axis]]);
        least + further[0] - radius <= high[axis] && most + further[1] + radius >= low[axis]
    })
}

/// Returns the edges of a side.
pub(super) fn edges(face: &Face) -> impl Iterator<Item = [Point; 2]> {
    let nexts = face.corners.iter().cycle().skip(1);
    face.corners
        .iter()
        .zip(nexts)
        .map(|(from, to)| [*from, *to])
}

/// Tells whether a place in the plane of a side is in the side or this close to it.
fn is_in(face: &Face, place: Point, near: f64) -> bool {
    let depths =
        edges(face).map(|[from, to]| (to - from).unit().cross(place - from).dot(face.normal));
    let (least, most) = depths.fold(
        (f64::INFINITY, f64::NEG_INFINITY),
        |(least, most), depth| (least.min(depth), most.max(depth)),
    );
    least >= -near || most <= near
}

/// Tells whether a place in the plane of a triangle is in the triangle, or beyond its edges by this part of its height from there at most. Nothing is
/// in one without an area.
pub(super) fn is_on(face: &Face, place: Point, share: f64) -> bool {
    let area =
        |from: Point, to: Point, place: Point| (to - from).cross(place - from).dot(face.normal);
    let whole = area(face.corners[0], face.corners[1], face.corners[2]);
    whole > 0.0 && edges(face).all(|[from, to]| area(from, to, place) >= -share * whole)
}

/// How far something is from a triangle along a direction, and the place of the triangle there.
type Gap = (f64, Point);

/// Returns the smaller one of two distances, and the first one if both are the same.
fn nearer(one: Gap, other: Gap) -> Gap {
    if other.0 < one.0 { other } else { one }
}

/// Returns how far a capsule is from a triangle along a direction, less than 0 behind it, if one of the middles of its round ends is above or
/// below the triangle that way (0x18012c4a0).
fn far_ahead(face: &Face, ends: &[Point; 2], out: Point, reach: f64) -> Option<Gap> {
    let slope = out.dot(face.normal);
    let fars = ends.iter().filter_map(|end| {
        let level = face.normal.dot(*end) - face.distance;
        let far = if slope > 0.0 { level / slope } else { 0.0 };
        let place = *end - out * far;
        (level < reach && is_on(face, place, PHYSICS.obstacles_exits.crossed))
            .then_some((far, place))
    });
    fars.reduce(nearer)
}

/// Returns the same for the places where the line between these middles crosses the edges of the side that way (0x18012caa0).
fn far_across(face: &Face, [low, high]: &[Point; 2], out: Point, reach: f64) -> Option<Gap> {
    let fars = edges(face).filter_map(|[from, to]| {
        let edge = to - from;
        let aside = out.cross(edge);
        let [one, other] = [*low, *high].map(|end| aside.dot(end - from));
        if one * other > 0.0 || one == other {
            return None;
        }
        let place = *low + (*high - *low) * (one / (one - other));
        let across = out.cross(*high - *low);
        let part = (place - from).dot(across) / edge.dot(across);
        let nearest = from + edge * part.clamp(0.0, 1.0);
        let far = (place - nearest).dot(out);
        (far < reach).then_some((far, nearest))
    });
    fars.reduce(nearer)
}

/// Returns the direction away from a side, for the step from something round to its nearest place: out of the side, or straight from its edge
/// if the place is there and the edge sticks out (0x180094110).
pub(super) fn away(side: &Side, step: Point, place: Point) -> Point {
    let near = PHYSICS.obstacles.rounding;
    let mut sharp = edges(&side.face)
        .zip(&side.is_sharp)
        .filter(|(_, is_sharp)| **is_sharp);
    let is_beside = sharp.any(|([from, to], _)| gap(&[place], &[from, to]).length() <= near);
    if is_beside && step.length() > 0.0 {
        step.unit() * -1.0
    } else {
        side.face.normal
    }
}

/// Returns how far a capsule is from a triangle that is in its reach, the direction away from that, and the place where it is that far (0x18012d750).
fn touch(side: &Side, ends: &[Point; 2], reach: f64) -> Option<(f64, Point, Point)> {
    let face = &side.face;
    let (step, place) = gap_to(ends, &face.corners);
    if step.length() >= reach {
        return None;
    }
    let out = away(side, step, place);
    let fars = [
        far_ahead(face, ends, out, reach),
        far_across(face, ends, out, reach),
    ];
    fars.into_iter()
        .flatten()
        .reduce(nearer)
        .map(|(far, place)| (far, out, place))
}

impl Body {
    /// Tells whether it has nothing behind its sides.
    pub(super) fn is_hollow(&self) -> bool {
        self.filling != Filling::Full
    }

    /// Returns its flat sides without those that are in a group which is not near something.
    fn grouped(&self, is_near: impl Fn(&Room) -> bool) -> impl Iterator<Item = &Side> {
        let groups = self
            .faces
            .chunks(PHYSICS.obstacles_shells.group)
            .enumerate();
        let groups =
            groups.filter(move |(index, _)| self.groups[0].get(*index).is_none_or(&is_near));
        groups.flat_map(|(_, sides)| sides)
    }

    /// Returns how many of its triangles, or places on these, count at once. That only matters if their order is known (0x18007e620 in the library,
    /// 0x142b1a550 in the engine).
    pub(super) fn most(&self) -> usize {
        if self.around.is_empty() {
            usize::MAX
        } else {
            PHYSICS.obstacles_shells.most
        }
    }

    /// Returns those that something round can touch, in the order in which something asks for them that stays where it is.
    pub(super) fn nearby(
        &self,
        ends: [Point; 2],
        radius: f64,
    ) -> impl Iterator<Item = &Side> + Clone {
        let size = PHYSICS.obstacles_shells.group;
        let nowhere = Point::default();
        let count = if self.around.is_empty() {
            self.faces.len()
        } else {
            self.around.len()
        };
        let groups = (0..count.div_ceil(size)).filter(move |index| {
            let group = self.groups[1].get(*index);
            group.is_none_or(|group| is_reached(group, &ends, radius, nowhere))
        });
        let places = groups.flat_map(move |index| index * size..count.min((index + 1) * size));
        let sides =
            places.map(|place| &self.faces[self.around.get(place).copied().unwrap_or(place)]);
        sides.filter(move |side| is_on_way(side, &ends, radius, nowhere))
    }

    /// Tells whether a line meets one of its sides at a place in the plane of that (0x180109820 and 0x1800ef630).
    fn has(&self, side: &Side, place: Point) -> bool {
        if self.border == 0.0 {
            return is_in(&side.face, place, PHYSICS.obstacles.rounding);
        }
        side.triangles()
            .iter()
            .any(|side| is_on(&side.face, place, self.border))
    }

    /// Returns how far a point is from the first side in a direction that stops it there, and the direction back from that.
    pub(super) fn cross(&self, from: Point, direction: Point) -> Option<(f64, Point)> {
        let inverse = Point::from(direction.axes().map(f64::recip));
        let sides = self.grouped(|group| !way_to(*group, from, inverse).is_nan());
        let faces = sides.filter_map(|side| {
            let face = &side.face;
            let speed = face.normal.dot(direction);
            let far = (face.distance - face.normal.dot(from)) / speed;
            let is_stopped = speed < 0.0 || self.filling == Filling::Closed && speed > 0.0;
            let is_met = is_stopped && far > 0.0 && self.has(side, from + direction * far);
            is_met.then(|| {
                (
                    far,
                    if speed < 0.0 {
                        face.normal
                    } else {
                        face.normal * -1.0
                    },
                )
            })
        });
        faces.min_by(|(one, _), (other, _)| one.total_cmp(other))
    }

    /// Returns how far the side leads up that stops a line at a place, with the numbers of the library, if one of its flat sides does.
    pub(super) fn rise_at(&self, place: Point, out: Point) -> Option<f32> {
        let mut sides = self.faces.iter().filter(|side| {
            let normal = side.face.normal;
            (normal == out || normal * -1.0 == out) && self.has(side, place)
        });
        let side = sides.next()?;
        let mut triangles = side.triangles().iter();
        let triangle = triangles.find(|side| is_on(&side.face, place, self.border));
        let rise = self
            .frame
            .rise_for_line(&triangle.unwrap_or(&side.triangles()[0]).own);
        Some(if side.face.normal == out { rise } else { -rise })
    }

    /// Tells whether something round touches one of its sides, from wherever.
    pub(super) fn is_grazed(&self, capsule: &Capsule) -> bool {
        let ends = capsule.ends(Point::default());
        self.nearby(ends, capsule.radius)
            .any(|side| gap(&ends, &side.face.corners).length() < capsule.radius)
    }

    /// Tells whether a capsule or a ball touches one of its sides, from wherever, with the numbers of the library (0x18010a5a0 and 0x18010a530).
    pub(super) fn is_touched(&self, capsule: &Capsule) -> bool {
        let near = self.nearby(
            capsule.ends(Point::default()),
            capsule.radius + PHYSICS.obstacles_pushes.aside,
        );
        let near = near.flat_map(Side::triangles).map(|side| &side.own);
        if capsule.half <= capsule.radius {
            is_rolling(&self.frame, capsule, near)
        } else {
            is_touching(&self.frame, capsule, near)
        }
    }

    /// Tells whether something round touches one of its sides that does not look along a direction (0x180112500).
    pub(super) fn is_grazed_against(&self, capsule: &Capsule, direction: Point) -> bool {
        let ends = capsule.ends(Point::default());
        let near = self.nearby(ends, capsule.radius);
        let mut near = near.filter(|side| {
            self.filling == Filling::Closed || side.face.normal.dot(direction) <= 0.0
        });
        near.any(|side| gap(&ends, &side.face.corners).length() <= capsule.radius)
    }

    /// Returns what something round meets of its sides on a way. The way must lead against those that only stop things from outside. If it
    /// touches one of these before, it is stopped at once, and if nothing pushes it out of the sides, the direction leads back. Otherwise the place is the
    /// one of the side that is the nearest to all of it at the end of its way, such as below its feet (0x180156000). If it touches one before, that is where it does
    /// after the push, and without any push the engine takes the middle of the capsule (0x142af0d30).
    pub(super) fn graze(&self, capsule: &Capsule, way: Point) -> Option<Contact> {
        let (ends, radius) = (capsule.ends(Point::default()), capsule.radius);
        let sides = || {
            self.grouped(|group| is_reached(group, &ends, radius, way))
                .filter(|side| {
                    let is_against =
                        self.filling == Filling::Closed || side.face.normal.dot(way) <= 0.0;
                    is_against && is_on_way(side, &ends, radius, way)
                })
        };
        let faces = || sides().map(|side| &side.face);
        if faces().any(|face| gap(&ends, &face.corners).length() < radius) {
            let back = way.unit() * -1.0;
            let push = self.push_out(capsule);
            let point = push.map_or(capsule.middle, |(.., place)| place);
            let (normal, depth, _) = push
                .filter(|(_, depth, _)| *depth > 0.0)
                .unwrap_or((back, 0.0, point));
            return Some(Contact {
                time: 0.0,
                normal,
                side: normal,
                rise: normal.z as f32,
                point,
                depth: Some(depth),
            });
        }
        let contacts = sides()
            .filter(|side| side.face.normal != Point::default())
            .filter_map(|side| {
                let face = &side.face;
                let (time, normal) = sweep(|step| capsule.ends(step), &face.corners, radius, way)?;
                let against = face.normal.dot(way);
                let contact = Contact {
                    time,
                    normal,
                    point: capsule.middle,
                    side: if against > 0.0 {
                        face.normal * -1.0
                    } else {
                        face.normal
                    },
                    rise: 0.0,
                    depth: None,
                };
                Some((contact, side))
            });
        let (length, direction) = (way.length(), way.unit());
        let first = contacts.fold(
            None,
            |best: Option<((Contact, &Side), f64)>, next| match best {
                Some(((old, _), far)) if !is_before(&next.0, &old, far, length, direction) => best,
                _ => Some((
                    next,
                    best.map_or(f64::INFINITY, |(_, far)| far)
                        .min(next.0.time * length),
                )),
            },
        );
        first.map(|((best, side), _)| {
            let (point, triangle) = side.place(capsule, way, best.time);
            let rise = self.frame.rise(&triangle.own);
            Contact {
                rise: if best.side == side.face.normal {
                    rise
                } else {
                    -rise
                },
                point,
                ..best
            }
        })
    }

    /// Pushes something round out of the side in which it is the deepest, a few times, and returns the direction of the whole way, its length, if there
    /// is any, and the place of the side that it touches last. One that it only nearly touches counts too, but does not push it. Sides that only stop things
    /// from outside push nothing whose middle is behind them (0x180033880).
    pub(super) fn push_out(&self, capsule: &Capsule) -> Option<(Point, f64, Point)> {
        let (numbers, radius) = (&PHYSICS.obstacles_shells, capsule.radius);
        let reach = radius * numbers.reach;
        let (mut exit, mut last) = (Point::default(), None);
        for round in 0..numbers.pushes {
            let ends = capsule.ends(exit);
            let middle = capsule.middle + exit;
            let sides = self.nearby(ends, reach);
            let sides = sides.filter(|side| {
                self.filling == Filling::Closed
                    || side.face.normal.dot(middle) >= side.face.distance
            });
            let touches = sides
                .flat_map(Side::triangles)
                .filter_map(|side| touch(side, &ends, reach));
            let Some((far, out, place)) =
                touches.min_by(|(one, ..), (other, ..)| one.total_cmp(other))
            else {
                break;
            };
            last = Some(place);
            if far > radius {
                if round == 0 {
                    return Some((out, 0.0, place));
                }
                break;
            }
            exit = exit + out * (radius - far);
        }
        last.map(|place| (exit.unit(), exit.length(), place))
    }

    /// Returns the direction out of the side in front of which the middle of something round is the farthest, among those that it touches from
    /// wherever (0x142b086b0).
    pub(super) fn ahead_of(&self, capsule: &Capsule) -> Option<Point> {
        let ends = capsule.ends(Point::default());
        let near = self.nearby(ends, capsule.radius);
        let near = near
            .map(|side| &side.face)
            .filter(|face| gap(&ends, &face.corners).length() < capsule.radius);
        let ahead = near
            .take(self.most())
            .map(|face| (face.normal.dot(capsule.middle) - face.distance, face.normal));
        ahead
            .reduce(|best, next| if best.0 < next.0 { next } else { best })
            .map(|(_, normal)| normal)
    }
}

/// Tells whether something round meets a side before the best one until now, whose distance is given. If both are equally far, the one that
/// is more against the way wins (0x18010ebd0).
fn is_before(next: &Contact, best: &Contact, far: f64, length: f64, direction: Point) -> bool {
    let own = next.time * length;
    let near = PHYSICS.obstacles_shells.alike * own.max(far).max(1.0);
    let [new, old] = [next, best].map(|contact| -contact.side.dot(direction).abs());
    own < far - near || own < far + near && new < old || new == old && own < far
}
