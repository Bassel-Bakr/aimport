//! How a projectile flies through a frame, bounces, slides and stops (0x142b9cf00 and what it calls in KovaaKs).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::super::bodies::Part;
use super::{Arena, Flight};
use crate::SIMULATION;
use geometry::space::Point;
use physics::obstacles::{Halt, Stop};

/// What a projectile hit on a way.
#[derive(Debug, Clone, Copy)]
pub(super) struct Hit {
    /// After which part of the way.
    part: f64,
    /// The direction out of it.
    out: Point,
    /// The direction out of the side of it that stops the projectile.
    side: Point,
    /// How far the projectile was in it before the way began, if it was.
    depth: Option<f64>,
    /// Who that is, and whether it was the head, or nobody if it is a wall.
    pub(super) victim: Option<(usize, bool)>,
    /// The place of the hit as the projectile notes it.
    pub(super) mark: Point,
}

impl Hit {
    /// Returns a hit on a way.
    fn new((part, out): (f64, Point), victim: Option<(usize, bool)>) -> Self {
        Self {
            part,
            out,
            side: out,
            depth: None,
            victim,
            mark: Point::default(),
        }
    }

    /// Returns the hit of a wall.
    fn at_wall(stop: Stop) -> Self {
        Self {
            side: stop.side,
            depth: stop.depth,
            ..Self::new((stop.part, stop.out), None)
        }
    }

    /// Returns the hit of something in which the projectile already is, for the shortest way out of that.
    fn inside(exit: Point, victim: Option<(usize, bool)>) -> Self {
        Self {
            depth: Some(exit.length()),
            ..Self::new((0.0, exit.unit()), victim)
        }
    }

    /// Returns the hit of a part of a character, or nothing if the projectile does not meet it on its way.
    fn at_limb(part: &Part, victim: (usize, bool), place: Point, way: Point) -> Option<Self> {
        let radius = SIMULATION.arena_darts.radius;
        let (far, out) = part.stop(place, radius, way)?;
        Some(Self {
            side: part.side(place + way * far, radius, way, out),
            ..Self::new((far, out), Some(victim))
        })
    }

    /// Returns the way that leads out of what the projectile was in before, and a little farther (0x142b664b0).
    fn exit(&self) -> Option<Point> {
        let numbers = &SIMULATION.arena_darts;
        let depth = self.depth?;
        let depth = if depth > 0.0 {
            depth
        } else {
            numbers.unknown_depth
        };
        Some(self.out * (depth + numbers.apart))
    }
}

impl Flight {
    /// Tells whether it is so slow that it stops.
    fn is_slow(&self) -> bool {
        self.speed.length() < SIMULATION.arena_darts.slowest
    }

    /// Lets it lie still from now on (0x142b9cb40).
    fn stop(&mut self) {
        self.speed = Point::default();
        self.is_still = true;
    }

    /// Bounces off what it hit in some time, and returns how much of that is left. It does not if it stops, or if it was in there before
    /// (0x142b8f900, 0x142b90160 and 0x142b88dd0).
    fn bounce(&mut self, hit: &Hit, time: f64) -> Option<f64> {
        let into = self.speed.dot(hit.out);
        if into <= 0.0 {
            let back = self.dart().bounce.max(0.0) * -into;
            self.speed = self.speed - hit.out * into + hit.out * back;
        }
        if self.is_slow() {
            self.stop();
        }
        (!self.is_still && hit.depth.is_none()).then_some((1.0 - hit.part) * time)
    }

    /// Slides along what it hit, or along the edge between that and what it hit just before, if it does not bounce off it. It had another
    /// speed before the hit. Returns whether it slides (0x142b8fa60).
    fn turn_aside(&mut self, hit: &Hit, before: Point) -> bool {
        let numbers = &SIMULATION.arena_darts;
        let (part, out) = self.last;
        let is_again = part < 1.0 && hit.part <= numbers.least_part;
        let along = out.dot(hit.out);
        let is_same = is_again && along >= numbers.nearly_same;
        if !is_same && self.speed.unit().dot(hit.out) > numbers.flat {
            return false;
        }
        self.speed = if is_again && along <= 0.0 {
            let edge = hit.out.cross(out).unit();
            let speed = edge * edge.dot(self.speed);
            if speed.dot(before) < 0.0 {
                speed * -1.0
            } else {
                speed
            }
        } else {
            self.speed - hit.out * self.speed.dot(hit.out)
        };
        if self.is_slow() {
            self.stop();
        }
        !self.is_still
    }
}

impl Arena<'_> {
    /// Moves a projectile for a frame (0x142b9cf00).
    pub(super) fn fly(&mut self, index: usize) {
        let numbers = &SIMULATION.arena_darts;
        let (mut left, mut rounds, mut hits) = (self.stage.beat, 0, 0);
        while left >= numbers.instant && rounds < numbers.rounds && !self.darts[index].is_still {
            rounds += 1;
            let pull = self.pull(index);
            let is_split =
                self.is_pulled(index) && left > numbers.longest && rounds < numbers.rounds;
            let time = if is_split {
                numbers.longest.min(left / 2.0)
            } else {
                left
            };
            left -= time;
            let before = self.darts[index].speed;
            let hit = self.go(index, before * time + pull * (time * time / 2.0));
            let pull = self.pull(index);
            let dart = &mut self.darts[index];
            let is_same = dart.speed == before;
            let Some(hit) = hit else {
                dart.last = (1.0, Point::default());
                dart.speed = if is_same {
                    dart.speed + pull * time
                } else {
                    dart.speed
                };
                continue;
            };
            if is_same && hit.part > numbers.least_part {
                dart.speed = dart.speed + pull * (hit.part * time);
            }
            hits += 1;
            let Some(rest) = dart.bounce(&hit, time) else {
                return;
            };
            let rest = self.deflect(index, &hit, before, rest);
            if rest >= numbers.instant {
                left += rest;
                rounds -= u32::from(hits <= numbers.bounces);
            }
        }
    }

    /// Returns how much faster a projectile falls in a second (0x142b8dc30).
    fn sink(&self, index: usize) -> f64 {
        let dart = &self.darts[index];
        let factor = if dart.is_over {
            0.0
        } else {
            dart.dart().gravity
        };
        -self.stage.pull * factor
    }

    /// Tells whether something changes the speed of a projectile on its way, which only its gravity does (0x142b9c5c0).
    fn is_pulled(&self, index: usize) -> bool {
        self.sink(index) != 0.0
    }

    /// Returns how much its speed changes in a second. It only falls, because it never has anybody to follow (0x142b88ce0).
    fn pull(&self, index: usize) -> Point {
        Point::new(0.0, 0.0, self.sink(index))
    }

    /// Lets a projectile go on after a hit, with some time left, and returns how much of that is left then (0x142b8fa60).
    fn deflect(&mut self, index: usize, hit: &Hit, before: Point, rest: f64) -> f64 {
        let dart = &mut self.darts[index];
        let slides = dart.turn_aside(hit, before);
        dart.last = (hit.part, hit.out);
        if slides && rest > SIMULATION.arena_darts.least_part {
            self.slide(index, hit, rest)
        } else {
            rest
        }
    }

    /// Lets a projectile slide along what it hit for some time, and returns how much of that is left (0x142b902f0).
    fn slide(&mut self, index: usize, hit: &Hit, time: f64) -> f64 {
        let next = self.go(index, self.darts[index].speed * time);
        let pull = self.pull(index);
        let dart = &mut self.darts[index];
        if let Some(next) = next {
            dart.last = (next.part, next.out);
            dart.bounce(&next, time);
            return (1.0 - next.part) * time;
        }
        let gain = pull * time;
        dart.last = (1.0, Point::default());
        dart.speed = dart.speed + gain - hit.out * gain.dot(hit.out).min(0.0);
        if dart.is_slow() {
            dart.stop();
        }
        0.0
    }

    /// Moves a projectile along a way until it hits something. If it is in something before, it first gets out of that, which nobody
    /// notices (0x142b742c0).
    fn go(&mut self, index: usize, way: Point) -> Option<Hit> {
        let hit = self.cross(index, way, true)?;
        let Some(exit) = hit.exit() else {
            return Some(hit);
        };
        if self.leave(index, exit, way) {
            self.cross(index, way, false)
        } else {
            Some(hit)
        }
    }

    /// Lets a projectile leave something in which it wants to go a way: at once if nothing is there, and otherwise until it hits something.
    /// If it cannot move at all, it tries that together with the way out of what it hit then, and at last with the way that it wants to go.
    /// Returns whether it moved (0x142b73e10).
    fn leave(&mut self, index: usize, exit: Point, way: Point) -> bool {
        let numbers = &SIMULATION.arena_darts;
        let place = self.darts[index].place + exit;
        if !self.is_held(index, place, numbers.radius + numbers.room) {
            self.darts[index].place = place;
            return true;
        }
        let (moved, next) = self.try_way(index, exit);
        let other = next
            .and_then(|next| next.exit())
            .filter(|other| *other != exit);
        moved
            || other.is_some_and(|other| self.try_way(index, exit + other).0)
            || self.try_way(index, exit + way).0
            || way.dot(exit) > 0.0 && self.try_way(index, way).0
    }

    /// Moves a projectile along a way, and returns whether it moved at all, and what it hit.
    fn try_way(&mut self, index: usize, way: Point) -> (bool, Option<Hit>) {
        let from = self.darts[index].place;
        let hit = self.cross(index, way, false);
        (self.darts[index].place != from, hit)
    }

    /// Moves a projectile along a way until something stops it, a little before it touches that (0x142b6e5d0).
    fn cross(&mut self, index: usize, way: Point, is_first: bool) -> Option<Hit> {
        let numbers = &SIMULATION.arena_darts;
        if way.dot(way) <= numbers.least_way {
            return None;
        }
        let Some(mut hit) = self.trace(index, way, is_first) else {
            let dart = &mut self.darts[index];
            dart.place = dart.place + way;
            return None;
        };
        let dart = &mut self.darts[index];
        hit.mark = dart.place + way * hit.part + hit.side;
        let [part, least, most, more] = numbers.back;
        let length = way.length();
        let back = part.clamp(least / length, most / length) + more;
        hit.part = (hit.part - back).clamp(0.0, 1.0);
        let step = way * hit.part;
        if step.dot(step) > numbers.least_way {
            dart.place = dart.place + step;
        } else {
            hit.part = 0.0;
        }
        if !is_first || hit.depth.is_none() {
            self.meet(index, &hit);
        }
        Some(hit)
    }

    /// Returns what a projectile hits first on a way. What it is already in counts before all others, but only on the first try if the way
    /// leads out of it (0x142b78d80).
    fn trace(&self, index: usize, way: Point, is_first: bool) -> Option<Hit> {
        let dart = &self.darts[index];
        let radius = SIMULATION.arena_darts.radius;
        let limbs = self
            .limbs(index)
            .enumerate()
            .filter_map(|(number, (_, part))| match part.exit(dart.place, radius) {
                Some(_) => Some((number, None)),
                None => part
                    .stop(dart.place, radius, way)
                    .map(|(far, _)| (number, Some(far))),
            });
        let around = (!dart.is_over).then(|| {
            self.stage
                .walls
                .screens
                .halts(dart.place, radius, way, limbs)
        });
        let around = around.into_iter().flatten().filter_map(|halt| match halt {
            Halt::Wall(stop) => Some(Hit::at_wall(stop)),
            Halt::Other(number) => {
                let (victim, part) = self.limbs(index).nth(number)?;
                Some(Hit::inside(part.exit(dart.place, radius)?, Some(victim)))
            }
        });
        let around =
            around.filter(|hit| hit.depth.is_some() && (is_first || hit.out.dot(way) <= 0.0));
        let around = around.min_by(|one, other| one.out.dot(way).total_cmp(&other.out.dot(way)));
        around.or_else(|| {
            let wall = (!dart.is_over)
                .then(|| self.stage.walls.screens.next_halt(dart.place, radius, way))
                .flatten();
            let walls = wall.into_iter().map(Hit::at_wall);
            let limbs = self.limbs(index);
            let bodies =
                limbs.filter_map(|(victim, part)| Hit::at_limb(part, victim, dart.place, way));
            walls
                .chain(bodies)
                .min_by(|one, other| one.part.total_cmp(&other.part))
        })
    }

    /// Returns all parts of characters that a ball with some radius is in at a place, if a projectile can hit them.
    fn holders(&self, index: usize, place: Point, radius: f64) -> impl Iterator<Item = Hit> {
        let limbs = self.limbs(index);
        limbs.filter_map(move |(victim, part)| {
            Some(Hit::inside(part.exit(place, radius)?, Some(victim)))
        })
    }

    /// Tells whether a ball with some radius touches something at a place that a projectile can hit.
    fn is_held(&self, index: usize, place: Point, radius: f64) -> bool {
        let is_walled = !self.darts[index].is_over && self.stage.walls.screens.holds(place, radius);
        is_walled || self.holders(index, place, radius).next().is_some()
    }

    /// Returns all parts of characters that a projectile can hit: whose they are, whether they are heads, and what they are.
    fn limbs(&self, index: usize) -> impl Iterator<Item = ((usize, bool), &Part)> {
        let dart = &self.darts[index];
        let all = self.seen.iter().enumerate();
        let all = all.filter(|(victim, seen)| *victim != dart.by && !seen.is_gone && !dart.is_over);
        all.flat_map(|(victim, seen)| {
            let limbs = seen.all_limbs().chain(seen.all_husks()).flatten();
            let limbs = limbs.map(move |limb| ((victim, limb.is_head), &limb.part));
            let pieces = self.all[victim].skin.pieces.iter();
            limbs.chain(pieces.map(move |piece| ((victim, piece.is_head[1]), &piece.part)))
        })
    }
}
