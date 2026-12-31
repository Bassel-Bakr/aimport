//! How the things of a map carry whoever stands on them, and where somebody has room among them.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::feet::Feet;
use super::role::Role;
use super::{Run, capsule, footing};
use crate::SIMULATION;
use geometry::maths::Maths;
use geometry::mesh::Placement;
use geometry::space::Point;
use physics::obstacles::{Capsule, Obstacles};

/// Returns the way of a point that something carries from one place to another. Its size does not count (0x142b3dec0).
fn carried(point: Point, [before, after]: [Placement; 2]) -> Point {
    if before.rotation == after.rotation {
        return after.position - before.position;
    }
    let way = point - before.position;
    let [x, y, z] = before.rotation.axes().map(|axis| axis.dot(way));
    after.position + after.rotation.apply(Point::new(x, y, z)) - point
}

/// Returns the speed that somebody takes along who leaves the thing with a number: how fast that moved in the last frame, and how fast it turned under the
/// lower end of the body (0x1429fb4f0, 0x142b3dfe0 and 0x142b3dd50).
pub(super) fn pull(obstacles: &Obstacles, base: usize, body: &Capsule) -> Point {
    let Some((pace, place)) = obstacles.pace(base).zip(obstacles.place(base)) else {
        return Point::default();
    };
    let turns = pace
        .turn
        .axes()
        .iter()
        .any(|part| part.abs() > SIMULATION.zones_crowd.slowest_turn);
    let turn = if turns { pace.turn } else { Point::default() };
    pace.speed + turn.cross(body.middle - Point::new(0.0, 0.0, body.half) - place.position)
}

/// Returns directions ahead and to the right after something has turned them from one place to another. Only the turn around the upright
/// axis counts (0x142a11280, 0x142e935b0).
pub(super) fn turned(front: [[f64; 2]; 2], [before, after]: [Placement; 2]) -> [[f64; 2]; 2] {
    let [ahead_x, ahead_y] = front[0];
    let ahead = Point::new(ahead_x, ahead_y, 0.0);
    let [x, y, z] = before.rotation.axes().map(|axis| axis.dot(ahead));
    let now = after.rotation.apply(Point::new(x, y, z));
    let long = now.x.hypotenuse(now.y);
    if before.rotation == after.rotation || long == 0.0 {
        return front;
    }
    let along = (now.x * ahead_x + now.y * ahead_y) / long;
    let aside = (now.y * ahead_x - now.x * ahead_y) / long;
    front.map(|[x, y]| [x * along - y * aside, x * aside + y * along])
}

impl Role<'_> {
    /// Returns the step to where a body has room that is put somewhere, among the solids of the map and some others, if there is such a place. It tries only one
    /// place to the side, because the bots of Aimbeast wait in a pool and have begun to play long before that (`AI_Spawner_Manager` 34 to 39, and
    /// 0x142d536bf for the number of places).
    pub(crate) fn room(&self, body: &Capsule, others: &[Capsule]) -> Option<Point> {
        self.traveler
            .obstacles
            .free_step(body, (others, &[]), false)
    }
}

impl Run<'_> {
    /// Begins a movement. If the thing that carries it has moved since the last one, it first goes along with that (0x1429ff9da), and this returns where
    /// that was and is. Its lower end stays at the same place of it, as far as nothing else and nobody of some others is in the way
    /// (0x142a10260, and 0x142b99290 for what the sweep leaves out). It still stands on it then.
    pub(super) fn ride(&mut self, others: &[Capsule]) -> Option<[Placement; 2]> {
        self.ways.clear();
        self.feet.iter_mut().for_each(Feet::forget);
        let (base, before) = self.carrier?;
        let obstacles = self.traveler.obstacles;
        let after = obstacles.place(base).filter(|after| *after != before)?;
        let (middle, body) = (self.middle(), self.shape());
        let places = [before, after];
        let way = carried(body.middle - Point::new(0.0, 0.0, body.half), places);
        if let Some(feet) = &mut self.feet {
            let middle = feet.go_along((obstacles, base), middle, way, &mut self.ways);
            self.shift(middle);
            return Some(places);
        }
        let way = way * obstacles.free_part_beside(base, &body, way, others);
        self.shift(body.middle + way);
        if let Some(tick) = &mut self.tick {
            tick.carry(way);
        }
        self.note(body.middle);
        Some(places)
    }

    /// Returns its capsule as it is now, with its size and as low as it crouches (0x142a10e58, 0x142a110f8).
    fn shape(&self) -> Capsule {
        let usual = || capsule(self.traveler.character, self.middle());
        self.feet
            .as_ref()
            .map_or_else(usual, |feet| feet.capsule(self.middle()))
    }

    /// Jumps with a speed up, unless it is already faster. What carries it does not take it along any more, but it keeps the speed of that (0x1429f9990,
    /// 0x1429fefff, 0x1429ff066).
    pub(super) fn jump(&mut self, speed: f64) {
        let speed = Point {
            z: self.climb.speed.max(speed),
            ..self.speed()
        };
        self.take_off(speed);
    }

    /// Takes the speed of a launch as its movement begins, if that is any at all (0x1429fc800).
    pub(super) fn leave(&mut self, speed: Point) {
        if speed != Point::default() {
            self.take_off(speed);
        }
    }

    /// Begins to fall with a speed, unless it already does, and takes the speed of what it stood on along (0x1429fefff, 0x1429ff066).
    fn take_off(&mut self, speed: Point) {
        let base = self.carrier.take().filter(|_| self.climb.stands);
        let pull = base.map_or_else(Point::default, |(base, _)| {
            pull(self.traveler.obstacles, base, &self.shape())
        });
        self.throw(speed + pull);
    }

    /// Lets its next movement begin with a jump. One that does not move as a capsule jumps at once.
    pub(super) fn press(&mut self, speed: f64) {
        if self.feet.is_some() {
            self.spring.press(speed);
        } else {
            self.jump(speed);
        }
    }

    /// Jumps if something wanted that since its last movement, before anything carries it (0x1429f8170, 0x142b33b90, 0x1429f9990). It has so many jumps until it
    /// walks again.
    pub(super) fn spring(&mut self, most: u32) {
        if let Some(speed) = self.spring.jumps(most, self.climb.stands) {
            self.jump(speed);
        }
    }

    /// Lets its next movement begin with a speed instead of its own. The last one counts (0x1429fd730).
    pub(super) fn send(&mut self, speed: Point) {
        self.pending = Some(speed);
    }

    /// Lets a thing of the map launch it, at once if it does not move as a capsule (`LaunchPad` 2248, `Teleporter` 1714).
    pub(super) fn fling(&mut self, speed: Point) {
        if self.feet.is_some() {
            self.send(speed);
        } else {
            self.throw(speed);
        }
    }

    /// Takes the speed with which something has launched it since its last movement, and falls from then on. One of 0 in all directions is none (0x1429fc800).
    pub(super) fn blast(&mut self) {
        if let Some(speed) = self.pending.take() {
            self.leave(speed);
        }
    }

    /// Ends a movement, and remembers which thing carries it from now on (0x142a00100).
    pub(super) fn rest(&mut self) {
        let obstacles = self.traveler.obstacles;
        self.carrier = None;
        if self.climb.stands && obstacles.can_change() {
            let base = obstacles.base(&self.shape(), footing(self.traveler.character));
            self.carrier = base.and_then(|base| Some((base, obstacles.place(base)?)));
        }
    }
}
