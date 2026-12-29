//! How a capsule moves among what is solid as the engine of KovaaKs does it. It walks here, with its steps, slopes and walls (0x142b3f7f0,
//! 0x141043640 and 0x142b4b790). What is solid around it comes from outside.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

mod air;
mod legs;
#[cfg(test)]
mod tests;

use crate::PHYSICS;
use crate::obstacles::{Capsule, is_clear, sweep};
pub use air::Air;
use geometry::gaps::gap;
use geometry::maths::Maths;
use geometry::space::Point;
pub use legs::{Legs, Soaring};

/// What a capsule meets on its way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// Whether it was already in it before.
    pub is_inside: bool,
    /// The part of the way after which it meets it.
    pub time: f64,
    /// Where its middle is then.
    pub place: Point,
    /// Where both touch.
    pub point: Point,
    /// The direction away from the place where both touch.
    pub normal: Point,
    /// The direction out of the side that it meets.
    pub side: Point,
    /// How far that direction leads up with the numbers of the engine, whose rounding decides who can stand there.
    pub rise: f32,
    /// How far it was in it, or nothing.
    pub depth: f64,
    /// Whether characters can step on it (0x142b31240 and 0x142b58fe0).
    pub can_step: bool,
    /// The place of whom it meets among the others, if it is somebody else.
    pub other: Option<usize>,
}

/// A floor below a capsule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Floor {
    /// Whether it carries somebody.
    pub walks: bool,
    /// Whether only the line below the middle has found it.
    pub is_line: bool,
    /// Whether something is there, also if it carries nobody. The line tells that even if the capsule is already in something.
    pub blocks: bool,
    /// How far the capsule is above it.
    pub distance: f64,
    /// How far that line shows it to be below the lower end of the capsule.
    pub line: f64,
    /// Where the capsule would meet it.
    pub hit: Hit,
}

/// What is around a capsule.
pub trait Ground {
    /// Tells whether anything is solid for the capsule at all (0x142efebb0).
    fn is_solid(&self) -> bool;

    /// Passes on each solid that a capsule is already in, and the first other one that it meets on a way.
    fn meet(&self, capsule: &Capsule, way: Point, tell: impl FnMut(Hit));

    /// Returns the first solid that a capsule meets this far below it, also if it moves out of that. Some stand with another shape than their
    /// capsule (0x142b372b0, and 0x1429fa870 in Aimbeast).
    fn below(&self, capsule: &Capsule, depth: f64) -> Option<Hit> {
        first_below(self, capsule, depth)
    }

    /// Tells whether a capsule touches something solid.
    fn touches(&self, capsule: &Capsule) -> bool;

    /// Returns the first solid that a line meets this far below a place (0x142b1fc90).
    fn line(&self, from: Point, depth: f64) -> Option<Hit>;

    /// Notices that a capsule was stopped (0x142b391c0).
    fn bump(&mut self, hit: &Hit);

    /// Notices what a capsule hears about at the end of its frame, because it has met it on a way (0x142b81740).
    fn tell(&mut self, hit: &Hit, way: Point);

    /// Notices a way of a capsule, on which it touches what is not solid.
    fn pass(&mut self, way: Way);

    /// Returns how much it has met by now, and how many ways it went.
    fn told(&self) -> [usize; 2];

    /// Forgets all of both but the first ones, because the way there did not count.
    fn forget(&mut self, counts: [usize; 2]);
}

/// Something that a capsule has met.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Meeting {
    /// The direction away from the place where both touch.
    pub normal: Point,
    /// The direction out of the side that it met.
    pub side: Point,
    /// The way on which it met that.
    pub way: Point,
    /// The place of whom it met among the others, if that was somebody else.
    pub other: Option<usize>,
}

impl Meeting {
    /// Tells whether the side looks back along the way, with more than this cosine of the angle between both.
    pub fn looks_back(&self, cosine: f64) -> bool {
        -self.way.unit().dot(self.side) > cosine
    }
}

/// A way of a capsule until something stopped it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Way {
    /// The capsule at its start.
    pub capsule: Capsule,
    /// Where it led from there.
    pub step: Point,
}

impl Way {
    /// Returns the part of the way after which the capsule touches a convex body, if it does. That is nothing if it touches it from the start.
    pub fn touches(&self, corners: &[Point]) -> Option<f64> {
        let (capsule, step) = (&self.capsule, self.step);
        let nowhere = Point::default();
        if is_clear(
            [&capsule.ends(nowhere), &capsule.ends(step)],
            corners,
            capsule.radius,
        ) {
            return None;
        }
        if gap(&capsule.ends(Point::default()), corners).length() <= capsule.radius {
            return Some(0.0);
        }
        let ends = |step| capsule.ends(step);
        sweep(ends, corners, capsule.radius, step).map(|(part, _)| part)
    }
}

/// What changes the speed of a capsule for some time by its keys.
pub trait Motor {
    /// Changes it on the ground.
    fn walk(&mut self, speed: &mut Point, time: f64);

    /// Begins to fall with a speed, and tells whether its keys do anything then (0x142b379f0 and 0x142b47840).
    fn begin_fall(&mut self, speed: Point) -> bool;

    /// Changes the level part of its speed in the air. Its keys may do nothing.
    fn fall(&mut self, speed: &mut Point, has_keys: bool, time: f64);

    /// Changes it while it flies along its view.
    fn fly(&mut self, speed: &mut Point, time: f64);

    /// Returns the speed with which it leaves somebody on whom it stands with a speed, if nobody carries others. It gets the number of the body on which it
    /// stands among those of others, the place where it touches that, and the one of its own feet.
    fn leave(&mut self, _speed: Point, _other: usize, _places: [Point; 2]) -> Option<Point> {
        None
    }

    /// Returns the speed that it takes along from what it stood on with its middle here, now that it has lost that floor (0x141043d50, and
    /// 0x1429fefff in Aimbeast).
    fn lose(&mut self, _capsule: &Capsule, _before: Point) -> Point {
        Point::default()
    }
}

/// How somebody moves (+0x168).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    /// On the ground (1).
    Walking,
    /// In the air (3).
    #[default]
    Falling,
    /// Along its view (5).
    Flying,
}

/// What somebody who walks can do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gait {
    /// How high it can step.
    pub step: f64,
    /// Least part up of the direction out of a floor that carries it.
    pub least: f64,
    /// Whether it keeps its level speed on slopes and steps, instead of its whole one (the first bit of +0x38b).
    pub keeps_level: bool,
    /// The longest time that it walks at once.
    pub longest: f64,
    /// How many such times there are at most in a frame.
    pub most: usize,
    /// How many times in a frame the highest point of a jump divides its fall (+0x2a4 in both games).
    pub peaks: usize,
}

/// What is left of a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rest {
    /// How long it still lasts.
    time: f64,
    /// How many parts of it are over.
    rounds: usize,
}

impl Rest {
    /// Returns a whole frame that is this long.
    pub fn whole(time: f64) -> Self {
        Self { time, rounds: 0 }
    }
}

/// A capsule that moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Walker {
    /// Its capsule.
    pub capsule: Capsule,
    /// How wide and how high its body is, compared to that.
    pub build: [f64; 2],
    /// How it moves.
    pub mode: Mode,
    /// Its speed.
    pub speed: Point,
    /// The floor below it.
    pub floor: Option<Floor>,
    /// Its speed along the floor (+0xb8c).
    pub along: Point,
    /// Its speed after its keys last changed it, before anything stopped it.
    pub wanted: Point,
    /// Whether it gets out of something as players do, for whom the engine has another way than the game has for bots (0x142e7f4b0).
    pub is_player: bool,
    /// What the game adds to its speed by rounding, because it takes that from its way in numbers of 32 bits.
    slip: Point,
    /// Whether it was just put somewhere, so that its way says nothing about its speed.
    has_jumped: bool,
    /// Whether it has got out of something since this was cleared. In KovaaKs the physics then does not see its whole movement as a way
    /// (0x141043190, 0x142b73e10, 0x142b96690, 0x142b94650 and 0x142b8c3c0).
    pub was_put: bool,
}

/// Tells whether a capsule has to do with one hit instead of another one on the same way: with one that it is already in, of which the one
/// that is most against its way counts, and else with the first one (0x142b6e5d0).
fn comes_first(way: Point, hit: &Hit, other: &Hit) -> bool {
    match (hit.is_inside, other.is_inside) {
        (true, true) => hit.side.dot(way) < other.side.dot(way),
        (false, false) => hit.time < other.time,
        (is_inside, _) => is_inside,
    }
}

/// Returns the way out of something that a capsule is in, and a little more. It is only so long, which is less for a way out of somebody
/// else (0x142b664b0 and 0x142b38a30).
fn way_out(hit: &Hit) -> Point {
    let [least, more] = PHYSICS.ground.out;
    let [longest, beside] = PHYSICS.ground.farthest;
    let depth = if hit.depth > 0.0 { hit.depth } else { least };
    let most = if hit.other.is_some() { beside } else { longest };
    hit.normal * (depth + more).min(most)
}

/// Returns the body of a capsule, which is what moves and what others meet. It is this wide and this high compared to the capsule, because it does not
/// follow small changes (0x142e8a520). It has a least radius, but is never wider than high, also if the capsule has another size than at first
/// (0x142b17120 and 0x142e731e0).
pub fn body(capsule: Capsule, [wide, high]: [f64; 2]) -> Capsule {
    let half = capsule.half * high;
    Capsule {
        radius: (capsule.radius * wide)
            .max(PHYSICS.ground.thinnest)
            .min(half),
        half,
        ..capsule
    }
}

/// Tells whether a step is nothing along each axis.
fn is_nothing(step: Point) -> bool {
    step.axes()
        .iter()
        .all(|axis| axis.abs() <= PHYSICS.ground.flat)
}

/// Returns the first solid that a capsule meets this far below it, also if it moves out of that (0x142b372b0).
pub(crate) fn first_below(
    ground: &(impl Ground + ?Sized),
    capsule: &Capsule,
    depth: f64,
) -> Option<Hit> {
    let mut first: Option<Hit> = None;
    ground.meet(capsule, Point::new(0.0, 0.0, -depth), |hit| {
        if first.is_none_or(|first| hit.time < first.time) {
            first = Some(hit);
        }
    });
    first
}

/// Returns the direction of a step, which is nothing for one that is too short.
fn unit(step: Point) -> Point {
    if step.dot(step) < PHYSICS.ground.nothing {
        Point::default()
    } else {
        step.unit()
    }
}

/// Returns what the game adds to the speed that somebody gets from the way of a frame. It has all places in numbers of 32 bits, so a place is a bit beside where
/// the way ends, and it multiplies the way between both by one over the time (the ends of 0x142b3f7f0 and 0x142b3e4b0).
fn slip(from: Point, to: Point, time: f64) -> Point {
    let way = to - from;
    let part = 1.0 / time as f32;
    let axis = |from: f64, way: f64| {
        let from = from as f32;
        let to = from + way as f32;
        f64::from((to - from) * part) - way / time
    };
    Point::new(
        axis(from.x, way.x),
        axis(from.y, way.y),
        axis(from.z, way.z),
    )
}

/// Returns the level part of a step.
fn level(step: Point) -> Point {
    Point::new(step.x, step.y, 0.0)
}

/// Returns the part of a way that is left along a side (0x142b5c300).
fn along(way: Point, part: f64, normal: Point) -> Point {
    (way - normal * way.dot(normal)) * part
}

/// Returns the part of a way of this length by which everything counts as met earlier than it is (0x142b6e5d0).
fn back(way: f64) -> f64 {
    let [back, more] = PHYSICS.ground.back;
    back.max(back / way).min((1.0 / way).max(back / way)) + more
}

/// Returns the part of a way after which a capsule stops that meets something after another one, which is a bit earlier (0x142b6e5d0).
fn set_back(time: f64, way: f64) -> f64 {
    (time - back(way)).clamp(0.0, 1.0)
}

/// Tells whether a capsule with this radius is over a place that it touches, and not beside it (0x142b39ee0).
fn is_over(radius: f64, place: Point, point: Point) -> bool {
    let [beside, least] = PHYSICS.obstacles_floors.beside;
    level(point - place).length() < (radius - beside).max(least)
}

/// Returns where a way leads between two sides, given where it leads along the second one alone (0x142b7a850).
fn between(way: Point, slide: Point, hit: &Hit, other: Point) -> Point {
    let left = 1.0 - hit.time;
    if other.dot(hit.normal) > 0.0 {
        let is_same = (hit.normal.dot(other) - 1.0).abs() < PHYSICS.ground.flat;
        return if slide.dot(way) <= 0.0 {
            Point::default()
        } else if is_same {
            slide + hit.normal * PHYSICS.ground.apart
        } else {
            slide
        };
    }
    let edge = unit(hit.normal.cross(other));
    let slide = edge * (way.dot(edge) * left);
    if slide.dot(way) < 0.0 {
        slide * -1.0
    } else {
        slide
    }
}

impl Gait {
    /// Returns how somebody walks who can step so high, and whom floors with this least part up carry (0x142b2c560).
    pub fn new(step: f64, least: f64) -> Self {
        Self {
            step,
            least,
            keeps_level: PHYSICS.ground.keeps_level,
            longest: PHYSICS.ground.longest,
            most: PHYSICS.ground.most,
            peaks: PHYSICS.ground.peaks,
        }
    }

    /// Tells whether what it meets carries it (0x142b39e20, and 0x1429fd320 in Aimbeast). Both numbers have 32 bits, and equal ones are enough.
    pub fn carries(&self, hit: &Hit) -> bool {
        !hit.is_inside && hit.rise >= self.least.max(PHYSICS.ground.flat) as f32
    }

    /// Tells whether something is a slope that carries it.
    fn is_slope(&self, hit: &Hit) -> bool {
        let flat = PHYSICS.ground.flat;
        hit.side.z < PHYSICS.ground.level
            && hit.side.z > flat
            && hit.normal.z > flat
            && self.carries(hit)
    }

    /// Returns a level way as one along a slope, which is as long unless it keeps its level speed (0x142b34580).
    fn ramp(&self, way: Point, hit: &Hit, is_line: bool) -> Point {
        if is_line || !self.is_slope(hit) {
            return way;
        }
        let ramp = Point::new(way.x, way.y, -way.dot(hit.side) / hit.side.z);
        if self.keeps_level {
            ramp
        } else {
            unit(ramp) * way.length()
        }
    }

    /// Returns the part of a speed that is along a slope (0x1410422c0).
    fn flattened(&self, speed: Point, hit: &Hit, is_line: bool) -> Point {
        if is_line || !self.is_slope(hit) {
            speed
        } else {
            speed - hit.side * speed.dot(hit.side)
        }
    }

    /// Returns the floor below a capsule, if there is one. It looks for that upright, also if it moves aslant (0x144cba5a0 in 0x1429fa870 of Aimbeast). What it has just met on its way down can be that. Somebody who walks looks deeper
    /// (0x142b36920 and 0x142b33de0).
    fn floor(
        &self,
        ground: &impl Ground,
        capsule: &Capsule,
        below: Option<&Hit>,
        mode: Mode,
    ) -> Option<Floor> {
        let capsule = &capsule.stood_up();
        let [_, _, most] = PHYSICS.ground.heights;
        let is_walking = mode == Mode::Walking;
        let deeper = if is_walking {
            PHYSICS.ground.deeper
        } else {
            -most
        };
        let depth = (self.step + deeper).max(most);
        let known =
            below.filter(|hit| !hit.is_inside && is_over(capsule.radius, hit.place, hit.point));
        let floor = match known {
            Some(hit) => Floor {
                walks: self.carries(hit),
                is_line: false,
                blocks: true,
                distance: capsule.middle.z - hit.place.z,
                line: 0.0,
                hit: *hit,
            },
            None => self.probe(ground, capsule, depth)?,
        };
        Some(if floor.walks {
            floor
        } else {
            self.line(ground, capsule, depth, floor)
        })
    }

    /// Looks for a floor with a capsule that is lower, and then with a narrower one if it only touches something with its side and has a
    /// radius left (0x142b3415e to 0x142b341a0).
    fn probe(&self, ground: &impl Ground, capsule: &Capsule, depth: f64) -> Option<Floor> {
        let [little, much] = PHYSICS.ground.shrinks;
        let [_, _, most] = PHYSICS.ground.heights;
        let straight = capsule.half - capsule.radius;
        let mut shrink = straight * little;
        let mut lower = Capsule {
            half: capsule.half - shrink,
            ..*capsule
        };
        let mut hit = ground.below(&lower, depth + shrink)?;
        let [beside, _] = PHYSICS.obstacles_floors.beside;
        let narrow = (capsule.radius - beside - PHYSICS.ground.flat).max(0.0);
        let is_apart = hit.is_inside || !is_over(capsule.radius, capsule.middle, hit.point);
        if is_apart && narrow > PHYSICS.ground.flat {
            shrink = straight * much;
            lower.radius = narrow;
            lower.half = (capsule.half - shrink).max(lower.radius);
            hit = ground.below(&lower, depth + shrink)?;
        }
        let distance = (hit.time * (depth + shrink) - shrink).max(-capsule.radius.max(most));
        Some(Floor {
            walks: self.carries(&hit) && distance <= depth,
            is_line: false,
            blocks: !hit.is_inside,
            distance,
            line: 0.0,
            hit,
        })
    }

    /// Looks for a floor right below the middle of a capsule that stands on something that does not carry it (0x142b46220).
    fn line(&self, ground: &impl Ground, capsule: &Capsule, depth: f64, floor: Floor) -> Floor {
        let [_, _, most] = PHYSICS.ground.heights;
        let whole = capsule.half + depth;
        let hit = ground
            .line(capsule.middle, whole)
            .filter(|hit| hit.time > 0.0);
        let Some(hit) = hit else {
            return floor;
        };
        let floor = Floor {
            blocks: true,
            ..floor
        };
        let line = (hit.time * whole - capsule.half).max(-capsule.radius.max(most));
        if line > depth || !self.carries(&hit) {
            return floor;
        }
        Floor {
            walks: true,
            is_line: true,
            line,
            hit: Hit {
                time: floor.hit.time,
                place: floor.hit.place,
                point: floor.hit.point,
                ..hit
            },
            ..floor
        }
    }

    /// Returns how long it walks at once, and the time that is left (0x142b3f7f0).
    fn share(&self, rest: f64, round: usize) -> [f64; 2] {
        let is_long = self.longest < rest && round + 1 < self.most;
        let time = if is_long {
            self.longest.min(rest * PHYSICS.ground.half)
        } else {
            rest
        };
        let time = time.max(PHYSICS.ground.shortest);
        [time, rest - time]
    }
}

impl Walker {
    /// Returns somebody who falls somewhere.
    pub fn new(capsule: Capsule) -> Self {
        Self {
            capsule,
            build: [1.0; 2],
            mode: Mode::default(),
            speed: Point::default(),
            floor: None,
            along: Point::default(),
            wanted: Point::default(),
            is_player: false,
            slip: Point::default(),
            has_jumped: false,
            was_put: false,
        }
    }

    /// Returns what rounding has added to its speed in the game since it last moved on the ground or on its wings.
    pub fn slip(&self) -> Point {
        self.slip
    }

    /// Returns the floor below it.
    fn find(&self, gait: &Gait, ground: &impl Ground, below: Option<&Hit>) -> Option<Floor> {
        gait.floor(ground, &self.capsule, below, self.mode)
    }

    /// Returns the floor that carries it.
    fn carrier(&self) -> Option<Floor> {
        self.floor.filter(|floor| floor.walks)
    }

    /// Tells whether it is over a place that it touches, and not beside it.
    fn is_over(&self, hit: &Hit) -> bool {
        is_over(self.capsule.radius, hit.place, hit.point)
    }

    /// Moves it until it meets something, which this returns. If it is already in something, that is ignored as long as the way leads out of
    /// it, and it stays where it is otherwise. A first try ignores nothing, and does not tell that. It passes what it touches before what stops
    /// it, but if it does not move at all, only what counts as met at the start of its way (0x142b6e5d0 and 0x142b78d80).
    fn shift(&mut self, ground: &mut impl Ground, way: Point, is_first: bool) -> Option<Hit> {
        let length = way.length();
        if length * length <= PHYSICS.ground.still {
            return None;
        }
        let mut found: Option<Hit> = None;
        let capsule = body(self.capsule, self.build);
        ground.meet(&capsule, way, |hit| {
            let is_ignored = hit.is_inside && !is_first && way.dot(hit.side) > 0.0;
            if !is_ignored && found.is_none_or(|found| comes_first(way, &hit, &found)) {
                found = Some(hit);
            }
        });
        let Some(mut hit) = found else {
            ground.pass(Way { capsule, step: way });
            self.capsule.middle = self.capsule.middle + way;
            return None;
        };
        let mut reach = if hit.is_inside { 1.0 } else { hit.time };
        hit.time = set_back(hit.time, length);
        if (hit.time * length).whole_power(2) <= PHYSICS.ground.still {
            reach = reach.min(back(length));
            hit.time = 0.0;
        }
        ground.pass(Way {
            capsule,
            step: way * reach,
        });
        self.capsule.middle = self.capsule.middle + way * hit.time;
        if !(is_first && hit.is_inside) {
            ground.tell(&hit, way);
        }
        Some(hit)
    }

    /// Moves it until it meets something, which this returns. If it is already in something, it first gets out of that (0x142b742c0).
    fn go(&mut self, ground: &mut impl Ground, way: Point) -> Option<Hit> {
        let hit = self.shift(ground, way, true)?;
        if hit.is_inside && self.get_out(ground, way_out(&hit), way) {
            self.shift(ground, way, false)
        } else {
            Some(hit)
        }
    }

    /// Moves it some way as far as it gets, and tells whether it has moved and what has stopped it. A way that is too short to count is done at
    /// once (0x142b6e5d0).
    fn budge(&mut self, ground: &mut impl Ground, way: Point) -> (bool, Option<Hit>) {
        let before = self.capsule.middle;
        let hit = self.shift(ground, way, false);
        let is_short = way.dot(way) <= PHYSICS.ground.still;
        (is_short || self.capsule.middle != before, hit)
    }

    /// Gets out of something by a way out of it, and tells whether it has moved, or already did so before in this part of its frame. Its speed does not
    /// follow from its way then (0x141045870 and 0x142b42c60, and 0x142a05dd0 in Aimbeast).
    fn get_out(&mut self, ground: &mut impl Ground, out: Point, way: Point) -> bool {
        let before = self.capsule.middle;
        self.has_jumped |= self.resolve(ground, out, way);
        self.was_put |= self.capsule.middle != before;
        self.has_jumped
    }

    /// Goes along with what carries it, as far as nothing else is in the way (0x142a110f8 in Aimbeast).
    pub fn ride(&mut self, ground: &mut impl Ground, way: Point) {
        self.shift(ground, way, false);
    }

    /// Gets out of something by a way out of it, and tells whether it has moved. If nothing else works, a bot goes on its own way through all
    /// that is there (0x141043190), and a player only as far as it gets, if that leads out at all (0x142b73e10).
    fn resolve(&mut self, ground: &mut impl Ground, out: Point, way: Point) -> bool {
        if out == Point::default() {
            return false;
        }
        let more = PHYSICS.ground.larger;
        let larger = Capsule {
            middle: self.capsule.middle + out,
            radius: self.capsule.radius + more,
            half: self.capsule.half + more,
            ..self.capsule
        };
        if !ground.touches(&larger) {
            self.capsule.middle = larger.middle;
            return true;
        }
        let (has_moved, hit) = self.budge(ground, out);
        let second = hit.filter(|hit| hit.is_inside).map(|hit| way_out(&hit));
        let both = second
            .filter(|second| *second != out)
            .map(|second| out + second);
        let is_player = self.is_player;
        let is_none = |both| {
            if is_player {
                both == Point::default()
            } else {
                is_nothing(both)
            }
        };
        let both = both.filter(|both| !has_moved && !is_none(*both));
        if has_moved || both.is_some_and(|both| self.budge(ground, both).0) {
            return true;
        }
        if way == Point::default() {
            return false;
        }
        if self.budge(ground, out + way).0 {
            return true;
        }
        if is_player {
            return way.dot(out) > 0.0 && self.budge(ground, way).0;
        }
        self.capsule.middle = self.capsule.middle + way;
        true
    }

    /// Makes its speed level, which stays as high unless it keeps its level one (0x142b3a580).
    fn flatten(&mut self, gait: &Gait) {
        if self.speed.z == 0.0 {
            return;
        }
        let flat = level(self.speed);
        self.speed = if gait.keeps_level {
            flat
        } else {
            unit(flat) * self.speed.length()
        };
    }

    /// Returns the direction out of a side along which it slides on the ground, where only a floor leads up (0x142b48b70).
    fn guide(&self, gait: &Gait, way: Point, normal: Point, hit: &Hit) -> Point {
        let [least, ..] = PHYSICS.ground.heights;
        if self.mode != Mode::Walking {
            return normal;
        }
        if normal.z > 0.0 {
            return if gait.carries(hit) {
                normal
            } else {
                unit(level(normal))
            };
        }
        let near = self.floor.filter(|floor| floor.distance < least);
        let Some(floor) = near.filter(|_| normal.z < -PHYSICS.ground.flat) else {
            return normal;
        };
        let out = floor.hit.normal;
        let is_against = out.dot(way) < 0.0 && out.z < PHYSICS.ground.upright;
        unit(level(if is_against { out } else { normal }))
    }

    /// Returns where a way leads that meets a second side on the ground (0x142b4c7e0).
    fn turn(&self, gait: &Gait, way: Point, hit: &Hit, other: Point) -> Point {
        let slide = between(way, along(way, 1.0 - hit.time, hit.normal), hit, other);
        let [least, ..] = PHYSICS.ground.heights;
        if self.mode != Mode::Walking {
            return slide;
        }
        if slide.z <= 0.0 {
            let is_near = self.floor.is_some_and(|floor| floor.distance < least);
            return if is_near { level(slide) } else { slide };
        }
        let leads = hit.normal.z >= gait.least || gait.carries(hit);
        if !leads || hit.normal.z <= PHYSICS.ground.flat {
            return level(slide);
        }
        let left = 1.0 - hit.time;
        let up = unit(slide).z * way.length() / hit.normal.z * left;
        let rise = Point::new(way.x * left, way.y * left, up);
        if up > gait.step {
            rise * (gait.step / up)
        } else {
            rise
        }
    }

    /// Slides along what has stopped it, and returns the part of the way that it gets on (0x142b48b70 and 0x142b79190).
    fn slide(
        &mut self,
        gait: &Gait,
        ground: &mut impl Ground,
        way: Point,
        part: f64,
        hit: &Hit,
    ) -> f64 {
        let normal = self.guide(gait, way, hit.normal, hit);
        let slide = along(way, part, normal);
        if slide.dot(way) <= 0.0 {
            return 0.0;
        }
        let Some(second) = self.go(ground, slide) else {
            return 1.0;
        };
        if second.is_inside {
            return second.time;
        }
        ground.bump(&second);
        let turned = self.turn(gait, slide, &second, normal);
        let is_worth = turned
            .axes()
            .iter()
            .any(|axis| axis.abs() > PHYSICS.ground.worth);
        if !is_worth || turned.dot(way) <= 0.0 {
            return second.time;
        }
        let third = self.go(ground, turned);
        if let Some(third) = &third {
            ground.bump(third);
        }
        let last = third.map_or(1.0, |third| third.time);
        (second.time + (1.0 - second.time) * last).clamp(0.0, 1.0)
    }

    /// Steps on what has stopped it, and returns the floor that it finds there if it looks for one. Without a step, it stays where it
    /// was, and this returns nothing (0x142b4b790).
    fn step_up(
        &mut self,
        gait: &Gait,
        ground: &mut impl Ground,
        way: Point,
        hit: &Hit,
    ) -> Option<Option<Floor>> {
        let (before, was_put, told) = (self.capsule, self.was_put, ground.told());
        let floor = self.climb(gait, ground, way, hit);
        if floor.is_none() {
            (self.capsule, self.was_put) = (before, was_put);
            ground.forget(told);
        } else {
            self.has_jumped |= !gait.keeps_level;
        }
        floor
    }

    /// Returns how far it goes up and down for a step, and between which heights the step has to be: above the first one and up to the
    /// highest step above the second one.
    fn steps(&self, gait: &Gait, hit: &Hit) -> ([f64; 2], [f64; 2]) {
        let base = self.capsule.middle.z - self.capsule.half;
        let Some(floor) = self.carrier() else {
            return ([gait.step; 2], [base; 2]);
        };
        let gap = if floor.is_line {
            floor.line
        } else {
            floor.distance
        }
        .max(0.0);
        let point = if !floor.is_line && self.is_over(hit) {
            floor.hit.point.z
        } else {
            base - floor.distance
        };
        let ways = [(gait.step - gap).max(0.0), gait.step + PHYSICS.ground.lower];
        (ways, [base - gap, point])
    }

    /// Goes up, ahead and down again, and returns the floor there if that is a step that it can take. Who flies does not look for a floor there
    /// (0x142b3e4b0).
    fn climb(
        &mut self,
        gait: &Gait,
        ground: &mut impl Ground,
        way: Point,
        hit: &Hit,
    ) -> Option<Option<Floor>> {
        let start = self.capsule.middle.z;
        let ([up, down], [lowest, point]) = self.steps(gait, hit);
        let top = start + self.capsule.half - self.capsule.radius;
        let is_reachable = hit.point.z > lowest && hit.point.z <= top;
        if hit.is_inside || !hit.can_step || gait.step <= 0.0 || !is_reachable {
            return None;
        }
        let above = self.shift(ground, Point::new(0.0, 0.0, up), false);
        if above.is_some_and(|above| above.is_inside)
            || !self.pass(gait, ground, way, above.as_ref())
        {
            return None;
        }
        let Some(below) = self.shift(ground, Point::new(0.0, 0.0, -down), false) else {
            return Some(None);
        };
        let height = below.point.z - point;
        let is_higher = below.place.z > start;
        let is_steep = !gait.carries(&below) && (way.dot(below.side) < 0.0 || is_higher);
        let is_barred = height > 0.0 && !below.can_step;
        if below.is_inside || height > gait.step || is_steep || !self.is_over(&below) || is_barred {
            return None;
        }
        if self.mode == Mode::Flying {
            return Some(None);
        }
        let floor = self.find(gait, ground, Some(&below));
        let has_floor = floor.is_some_and(|floor| floor.blocks);
        let hangs = is_higher && !has_floor && hit.side.z < PHYSICS.ground.against;
        (!hangs).then_some(floor)
    }

    /// Goes ahead over a step, and tells whether it gets on.
    fn pass(
        &mut self,
        gait: &Gait,
        ground: &mut impl Ground,
        way: Point,
        above: Option<&Hit>,
    ) -> bool {
        let Some(ahead) = self.shift(ground, way, false) else {
            return true;
        };
        if ahead.is_inside {
            return false;
        }
        if let Some(above) = above {
            ground.bump(above);
        }
        ground.bump(&ahead);
        let slid = self.slide(gait, ground, way, 1.0 - ahead.time, &ahead);
        ahead.time != 0.0 || slid != 0.0
    }

    /// Moves along the floor for some time, and returns the floor of a step that it took on the way (0x141043640).
    fn advance(&mut self, gait: &Gait, ground: &mut impl Ground, time: f64) -> Option<Floor> {
        let floor = self.carrier()?;
        let whole = level(self.speed) * time;
        let way = gait.ramp(whole, &floor.hit, floor.is_line);
        let flat = gait.flattened(self.speed, &floor.hit, floor.is_line);
        self.along = Point::new(way.x / time, way.y / time, flat.z);
        let mut hit = self.go(ground, way)?;
        if hit.is_inside {
            ground.bump(&hit);
            self.slide(gait, ground, whole, 1.0, &hit);
            return None;
        }
        let mut done = hit.time;
        if hit.time > 0.0 && hit.normal.z > PHYSICS.ground.flat && gait.carries(&hit) {
            let left = 1.0 - done;
            let way = gait.ramp(whole * left, &hit, false);
            let flat = gait.flattened(self.speed * left, &hit, false);
            self.along = Point::new(way.x / time, way.y / time, flat.z);
            hit = self.go(ground, way)?;
            done = (done + left * hit.time).clamp(0.0, 1.0);
        }
        if hit.is_inside {
            return None;
        }
        let left = 1.0 - done;
        let before = self.capsule.middle;
        let Some(floor) = self.step_up(gait, ground, whole * left, &hit) else {
            ground.bump(&hit);
            self.slide(gait, ground, whole, left, &hit);
            return None;
        };
        if !gait.keeps_level && left * time >= PHYSICS.ground.flat {
            self.speed = level(self.capsule.middle - before) * (1.0 / (left * time));
        }
        floor
    }

    /// Goes up or down until it is as far above its floor as the engine wants (0x142b2d710).
    fn hover(&mut self, gait: &Gait, ground: &mut impl Ground) {
        let [least, mean, most] = PHYSICS.ground.heights;
        let Some(mut floor) = self.carrier() else {
            return;
        };
        let is_near = floor.is_line && floor.distance < least && floor.line >= least;
        let gap = if floor.is_line {
            floor.line
        } else {
            floor.distance
        };
        if is_near || (least..=most).contains(&gap) {
            return;
        }
        let (start, way) = (self.capsule.middle.z, mean - gap);
        let hit = self.go(ground, Point::new(0.0, 0.0, way));
        let end = self.capsule.middle.z;
        match hit.filter(|hit| !hit.is_inside) {
            None => floor.distance += way,
            Some(_) if way > 0.0 => floor.distance += end - start,
            Some(hit) => {
                floor.distance = end - hit.place.z;
                if gait.carries(&hit) {
                    (floor.hit, floor.is_line) = (hit, false);
                }
            }
        }
        self.floor = Some(floor);
        self.has_jumped |= !gait.keeps_level || gap < 0.0;
    }

    /// Returns the time in which it falls after it has lost its floor on a way (0x142b4b030).
    fn left(&self, before: Point, way: Point, [time, rest]: [f64; 2]) -> f64 {
        let length = way.length();
        if length < PHYSICS.ground.flat {
            return 0.0;
        }
        let share = level(self.capsule.middle - before).length() / length;
        rest + (1.0 - share.min(1.0)) * time
    }

    /// Is somewhere else at once, and tells whether it still walks there. That needs a floor that carries it and is near, and no speed up
    /// (0x142b3be40 and 0x142b4e570).
    pub fn jump(&mut self, gait: &Gait, ground: &impl Ground) -> bool {
        let [_, _, most] = PHYSICS.ground.heights;
        let floor = self.find(gait, ground, None);
        self.floor =
            floor.filter(|floor| floor.walks && floor.distance <= most && self.speed.z <= 0.0);
        self.floor.is_some()
    }

    /// Tells whether a floor carries it where it is, without any regard to the last one (0x141044070).
    pub fn is_carried(&self, gait: &Gait, ground: &impl Ground) -> bool {
        self.find(gait, ground, None)
            .is_some_and(|floor| floor.walks)
    }

    /// Begins to walk, on the floor that is there (0x141043d50, and 0x1429fede0 in Aimbeast). If that is somebody, it jumps off at once.
    pub fn stand(&mut self, gait: &Gait, ground: &mut impl Ground, motor: &mut impl Motor) {
        self.settle(gait, ground);
        self.jump_off(motor);
    }

    /// Walks on the floor that is there, even if that is somebody.
    pub fn settle(&mut self, gait: &Gait, ground: &mut impl Ground) {
        self.mode = Mode::Walking;
        self.floor = self.find(gait, ground, None);
        self.hover(gait, ground);
    }

    /// Begins a life where it is: It walks if a floor carries it, and else falls with its speed (0x142a09240 in Aimbeast). The same body as in
    /// the last life goes on walking if it did so when that ended, also without a floor (0x140b719c0).
    pub fn wake(
        &mut self,
        gait: &Gait,
        ground: &mut impl Ground,
        motor: &mut impl Motor,
        has_walked: bool,
    ) {
        let up = std::mem::take(&mut self.speed.z);
        self.stand(gait, ground, motor);
        if self.mode == Mode::Walking && self.carrier().is_none() && !has_walked {
            (self.speed.z, self.mode, self.floor) = (up, Mode::Falling, None);
        }
    }

    /// Leaves somebody on whom it stands, if nobody carries others, and tells whether it did (0x142b31c80 in Aimbeast).
    fn jump_off(&mut self, motor: &mut impl Motor) -> bool {
        let base = self
            .carrier()
            .and_then(|floor| Some((floor.hit.other?, floor.hit.point)));
        let feet = self.capsule.middle - Point::new(0.0, 0.0, self.capsule.half);
        let speed = base.and_then(|(other, place)| motor.leave(self.speed, other, [place, feet]));
        let Some(speed) = speed else {
            return false;
        };
        (self.speed, self.mode, self.floor) = (speed, Mode::Falling, None);
        true
    }

    /// Gets out of a floor that it is in, at the end of its time.
    fn leave_floor(&mut self, ground: &mut impl Ground, floor: &Floor) {
        let [_, _, most] = PHYSICS.ground.heights;
        self.get_out(ground, way_out(&floor.hit), Point::new(0.0, 0.0, most));
    }

    /// Begins to fall with the speed of what it stood on while its middle was here (0x142b4b030, and 0x142a0e14d in Aimbeast).
    fn lose_floor(&mut self, motor: &mut impl Motor, before: Point) {
        self.speed = self.speed + motor.lose(&self.capsule, before);
        (self.mode, self.floor) = (Mode::Falling, None);
    }

    /// Walks for some time, in which its keys change its speed for each part of it. It counts these parts. If it loses its floor, it falls then, and this
    /// returns the time that is left for that. It does nothing at all while nothing is solid for it (0x142b3f7f0).
    fn walk(
        &mut self,
        gait: &Gait,
        ground: &mut impl Ground,
        motor: &mut impl Motor,
        time: f64,
        rounds: &mut usize,
    ) -> Option<f64> {
        if !ground.is_solid() {
            return None;
        }
        let mut rest = time;
        while rest >= PHYSICS.ground.shortest && *rounds < gait.most {
            let [time, left] = gait.share(rest, *rounds);
            *rounds += 1;
            self.has_jumped = false;
            let before = self.capsule.middle;
            self.flatten(gait);
            motor.walk(&mut self.speed, time);
            self.wanted = self.speed;
            let way = self.speed * time;
            let is_still = way
                .axes()
                .iter()
                .all(|axis| axis.abs() <= PHYSICS.ground.flat);
            rest = if is_still { 0.0 } else { left };
            let stepped = if is_still {
                None
            } else {
                self.advance(gait, ground, time)
            };
            self.floor = stepped.or_else(|| self.find(gait, ground, None));
            self.hover(gait, ground);
            if self.jump_off(motor) {
                return None;
            }
            if self.carrier().is_none() {
                let Some(floor) = self.floor.filter(|floor| floor.hit.is_inside) else {
                    let left = self.left(before, way, [time, rest]);
                    self.lose_floor(motor, before);
                    return Some(left);
                };
                if rest <= 0.0 {
                    self.leave_floor(ground, &floor);
                }
            }
            if !self.has_jumped {
                self.speed = (self.capsule.middle - before) * (1.0 / time);
                self.slip = level(slip(before, self.capsule.middle, time));
                self.flatten(gait);
            }
            if self.capsule.middle == before {
                break;
            }
        }
        self.flatten(gait);
        None
    }
}
