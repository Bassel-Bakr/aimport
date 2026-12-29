//! Leads a player whom bots of the source push along the way of one run there (docs/porting-followup.md, C-041).
//!
//! A launch pad sets the player off. Without gravity, they fly straight on until they get into a teleporter so small that nobody notices it. They leave another one at the same place with the speed that they had, in the direction of the next part of the way. A launch pad as small right
//! behind it gives them the speed with which they get to the next bend at the same time as in the source. There is none if the player turns back so sharply that they would touch it before they get to the bend, or if they pass there on another part of the way.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::portals::{PORTAL, Portal, way_out};
use crate::zone::things::{PAD, Pad};
use contracts::scenario::profiles::Bend;
use geometry::gaps::gap;
use geometry::space::{Point, Rotation};

/// The launch pads and teleporters along a way.
#[derive(Debug, Clone, Default)]
pub(crate) struct Route {
    /// The launch pads.
    pub pads: Vec<Pad>,
    /// The teleporters, two for each bend.
    pub portals: Vec<Portal>,
}

/// A straight part of the way of the middle of a body.
#[derive(Debug, Clone, Copy)]
struct Leg {
    /// Where it begins.
    start: Point,
    /// Where it ends.
    end: Point,
}

/// A bend of the way of a body, with the points where the body begins to touch something.
#[derive(Debug, Clone, Copy)]
struct Turn {
    /// Where the middle of the body is.
    place: Point,
    /// The direction of the way after it.
    way: Point,
    /// The point for a teleporter, unless the way begins there or the body is too slow.
    gate: Option<Point>,
    /// The point for a launch pad, if there is one.
    pad: Option<Point>,
}

impl Turn {
    /// Finds the points for one of the bends of a way.
    fn new(index: usize, place: Point, course: &[Bend], legs: &[Leg]) -> Self {
        let numbers = &AIMBEAST.zone_route;
        let way = |index: usize| {
            let leg = legs.get(index).map(|leg| leg.end - leg.start);
            leg.unwrap_or(course[index].speed).unit()
        };
        let others = legs.iter().enumerate();
        let others = others.filter(|(leg, _)| *leg != index && leg + 1 != index);
        let others: Vec<_> = others.map(|(_, leg)| *leg).collect();
        let ways: Vec<_> = [index.checked_sub(1), Some(index)]
            .into_iter()
            .flatten()
            .map(way)
            .collect();
        let before = index
            .checked_sub(1)
            .map(|index| course[index].speed.length());
        let new = Self {
            place,
            way: way(index),
            gate: None,
            pad: None,
        };
        let Some(before) = before else {
            let pad = spot(place, &[], &others).map_or(place, |(_, spot)| spot);
            return Self {
                pad: Some(pad),
                ..new
            };
        };
        let front = spot(place, &ways[..1], &others).map_or(place, |(_, spot)| spot);
        if before < numbers.slowest {
            return Self {
                pad: Some(front),
                ..new
            };
        }
        let pad = spot(place, &ways, &others).filter(|(room, _)| *room >= numbers.clear);
        Self {
            gate: Some(front),
            pad: pad.map(|(_, spot)| spot + ways[0] * numbers.behind),
            ..new
        }
    }
}

impl Route {
    /// Builds what leads a player along a way, whose eyes a function keeps inside of the room.
    pub fn along(course: &[Bend], within: impl Fn(Point) -> Point) -> Self {
        let up = Point::new(0.0, 0.0, AIMBEAST.common_bodies.eye_height);
        let mut course: Vec<_> = course
            .iter()
            .map(|bend| Bend {
                place: within(bend.place),
                ..*bend
            })
            .collect();
        let back = back(&course, within);
        course.extend(back);
        let places: Vec<_> = course.iter().map(|bend| bend.place - up).collect();
        let again = back.map(|_| places[1]);
        let ends: Vec<_> = places.iter().copied().chain(again).collect();
        let legs = ends.windows(2).map(|ends| Leg {
            start: ends[0],
            end: ends[1],
        });
        let legs: Vec<_> = legs.collect();
        let turns: Vec<_> = (0..places.len())
            .map(|index| Turn::new(index, places[index], &course, &legs))
            .collect();
        let mut route = Self::default();
        let mut before: Option<Point> = None;
        let mut now = 0.0;
        for (index, turn) in turns.iter().enumerate() {
            let speed = course[index].speed.length();
            let later = &turns[index + 1..];
            let count = later.iter().position(|turn| turn.pad.is_some());
            let next = index + 1 + count.unwrap_or(later.len());
            let length: f64 = legs[index.min(legs.len())..next.min(legs.len())]
                .iter()
                .map(Leg::length)
                .sum();
            let left = course.get(next).map(|next| next.time - now);
            let speed = route.turn(turn, before, punctual(speed, length, left));
            now += legs
                .get(index)
                .map_or(0.0, |leg| leg.length() / speed.length());
            before = Some(speed);
        }
        route
    }

    /// Adds what turns a body, and returns the speed that it has then: its own one if there is no launch pad, or another one.
    fn turn(&mut self, turn: &Turn, before: Option<Point>, wanted: f64) -> Point {
        let wanted = turn.way * wanted;
        if let Some((before, gate)) = before.zip(turn.gate) {
            self.add_gate((turn.place, gate), before, wanted);
        }
        match (turn.pad, before) {
            (Some(pad), _) => {
                self.add_pad(pad, before, wanted);
                wanted
            }
            (None, before) => turn.way * before.map_or(0.0, Point::length),
        }
    }

    /// Adds a launch pad at a point that a body with a speed gets to. The pad is not smaller than a point, so it is a bit farther ahead.
    fn add_pad(&mut self, spot: Point, before: Option<Point>, speed: Point) {
        self.pads.push(Pad {
            block: PAD.fill(onward(spot, before), Rotation::default(), size()),
            speed,
            range: 0.0,
            spreads: [0.0; 2],
            is_straight: false,
        });
    }

    /// Adds two teleporters, which turn a body with a speed to another way at a place, where it begins to touch a point.
    fn add_gate(&mut self, (place, spot): (Point, Point), before: Point, way: Point) {
        let out = self.portals.len() + 1;
        self.portals.push(Portal {
            block: PORTAL.fill(onward(spot, Some(before)), Rotation::default(), size()),
            outs: vec![out],
            is_random: false,
        });
        self.portals.push(Portal {
            block: way_out(place, ahead(way)),
            outs: Vec::new(),
            is_random: false,
        });
    }
}

/// Returns the size of what a body touches at a bend.
fn size() -> Point {
    let size = AIMBEAST.zone_route.spot;
    Point::new(size, size, size)
}

/// Returns where the middle of something of that size is, if a body with a speed first touches it at a point.
fn onward(spot: Point, before: Option<Point>) -> Point {
    let way = before.map_or(Point::default(), Point::unit);
    spot + way * (AIMBEAST.zone_route.spot / 2.0)
}

/// Returns the speed with which a player goes some way in the time that is left, if that is not much different from the speed there.
fn punctual(speed: f64, length: f64, left: Option<f64>) -> f64 {
    let range = AIMBEAST.zone_route.faster;
    let left = left.filter(|left| *left > 0.0);
    left.map_or(speed, |left| {
        (length / left).clamp(speed * (1.0 - range), speed * (1.0 + range))
    })
}

/// Returns the bend at the wall behind the last one of a way, which leads back to the second one, so that the way never ends. There is none if the way leaves no room or has a single bend.
fn back(course: &[Bend], within: impl Fn(Point) -> Point) -> Option<Bend> {
    let [_, second, ..] = course else {
        return None;
    };
    let last = course.last()?;
    let numbers = &AIMBEAST.zone_route;
    let at = |time: f64| last.place + last.speed * time;
    let is_inside = |time: f64| (within(at(time)) - at(time)).length() < numbers.spot;
    if is_inside(numbers.longest) {
        return None;
    }
    let halves = (0..numbers.halves).fold([0.0, numbers.longest], |[low, high], _| {
        let middle = f64::midpoint(low, high);
        if is_inside(middle) {
            [middle, high]
        } else {
            [low, middle]
        }
    });
    let place = at(halves[0]);
    let speed = (second.place - place).unit() * last.speed.length();
    let time = last.time + halves[0];
    Some(Bend { place, speed, time })
}

/// Returns the turn that looks along a way without leaning to a side.
fn ahead(way: Point) -> Rotation {
    let way = way.unit();
    let level = Point::new(-way.y, way.x, 0.0);
    let right = if level.length() > 0.0 {
        level.unit()
    } else {
        Point::new(0.0, 1.0, 0.0)
    };
    Rotation::lying(way, right)
}

/// Returns the point on the body of a player at a place that is farthest from where the body gets on other parts of its way. The point looks ahead on each of some ways, so the body begins to touch it there if it comes from there. There is none if these ways lead apart. Where the way of the player begins, it is well inside of the body, which appears there and does
/// not come from anywhere. The first number says how far the point is from the other parts.
fn spot(place: Point, ways: &[Point], others: &[Leg]) -> Option<(f64, Point)> {
    let numbers = &AIMBEAST.zone_route;
    let least = if ways.len() > 1 {
        numbers.least_between
    } else {
        numbers.least_ahead
    };
    let depth = if ways.is_empty() { numbers.inside } else { 1.0 };
    let points = surface(depth).filter(|(_, out)| ways.iter().all(|way| way.dot(*out) >= least));
    let points = points.map(|(point, _)| place + point);
    let room = |point: &Point| {
        let ways = others.iter().map(|leg| leg.room(*point));
        ways.fold(f64::INFINITY, f64::min)
    };
    let found = points.map(|point| (room(&point), point));
    found.reduce(|best, next| if next.0 > best.0 { next } else { best })
}

/// Returns points all over the body of a player, seen from its middle, each with the direction out of the body there. A share of its radius says how thick this body is.
fn surface(depth: f64) -> impl Iterator<Item = (Point, Point)> {
    let numbers = &AIMBEAST.zone_route;
    let bodies = &AIMBEAST.common_bodies;
    let straight = bodies.half_player - bodies.player_radius;
    let turns = (0..numbers.turns).map(|turn| 360.0 * turn as f64 / numbers.turns as f64);
    turns.flat_map(move |turn| {
        numbers.rows.iter().map(move |[height, rise]| {
            let [out, ..] = Rotation::from_degrees(0.0, *rise, turn).axes();
            let middle = Point::new(0.0, 0.0, height * straight);
            (middle + out * (bodies.player_radius * depth), out)
        })
    })
}

impl Leg {
    /// Returns how long it is.
    fn length(&self) -> f64 {
        (self.end - self.start).length()
    }

    /// Returns how far a point is from the body of a player on this part of the way.
    fn room(&self, point: Point) -> f64 {
        let bodies = &AIMBEAST.common_bodies;
        let up = Point::new(0.0, 0.0, bodies.half_player - bodies.player_radius);
        let body = [
            self.start - up,
            self.start + up,
            self.end - up,
            self.end + up,
        ];
        gap(&[point], &body).length() - bodies.player_radius
    }
}
