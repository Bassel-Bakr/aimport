//! Leads a player whom bots of the source push along the way of one run there (docs/porting-followup.md, C-041).
//!
//! A launch pad sets the player off. Without gravity, they fly straight on until they get into a teleporter so small that nobody notices it. They leave another one at the same place with the speed that they had, in the direction of the next part of the way. Where the source also changes the speed, a small launch pad takes the place of both.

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
        let speeds = course.iter().enumerate().map(|(index, bend)| {
            let way = legs.get(index).map(|leg| leg.end - leg.start);
            way.map_or(bend.speed, |way| way.unit() * bend.speed.length())
        });
        let speeds: Vec<_> = speeds.collect();
        let mut route = Self::default();
        for (index, (place, speed)) in places.iter().zip(&speeds).enumerate() {
            let before = index.checked_sub(1).map(|index| speeds[index]);
            let others = legs.iter().enumerate();
            let others = others.filter(|(leg, _)| *leg != index && leg + 1 != index);
            let others: Vec<_> = others.map(|(_, leg)| *leg).collect();
            let spot = spot(*place, before.map(Point::unit), &others);
            route.bend((*place, spot), before, *speed);
        }
        route
    }

    /// Adds what gives a body another speed when its middle is at a place, where it begins to touch a spot. What it touches is not smaller than a point, so it is a bit farther ahead.
    fn bend(&mut self, (place, spot): (Point, Point), before: Option<Point>, speed: Point) {
        let numbers = &AIMBEAST.zone_route;
        let size = Point::new(numbers.spot, numbers.spot, numbers.spot);
        let onward = before.map_or(Point::default(), Point::unit) * (numbers.spot / 2.0);
        let spot = spot + onward;
        let alike = numbers.alike * speed.length();
        let keeps = before.is_some_and(|it| (it.length() - speed.length()).abs() <= alike);
        if !keeps {
            self.pads.push(Pad {
                block: PAD.fill(spot, Rotation::default(), size),
                speed,
                range: 0.0,
                spreads: [0.0; 2],
                is_straight: false,
            });
            return;
        }
        let out = self.portals.len() + 1;
        self.portals.push(Portal {
            block: PORTAL.fill(spot, Rotation::default(), size),
            outs: vec![out],
            is_random: false,
        });
        self.portals.push(Portal {
            block: way_out(place, ahead(speed)),
            outs: Vec::new(),
            is_random: false,
        });
    }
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
    Some(Bend { place, speed })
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

/// Returns the point on the body of a player at a place that is farthest from where the body gets on other parts of its way. The body begins to touch it there if it comes from a direction, so the point is on the side that looks ahead. Where the way begins, it is well inside of the body, which appears there and does not come from anywhere.
fn spot(place: Point, way: Option<Point>, others: &[Leg]) -> Point {
    let least = AIMBEAST.zone_route.least_ahead;
    let depth = if way.is_some() {
        1.0
    } else {
        AIMBEAST.zone_route.inside
    };
    let points = surface(depth).filter(|(_, out)| way.is_none_or(|way| way.dot(*out) >= least));
    let points = points.map(|(point, _)| place + point);
    let room = |point: &Point| {
        let ways = others.iter().map(|leg| leg.room(*point));
        ways.fold(f64::INFINITY, f64::min)
    };
    let found = points.map(|point| (room(&point), point));
    let best = found.reduce(|best, next| if next.0 > best.0 { next } else { best });
    best.map_or(place, |(_, point)| point)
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
