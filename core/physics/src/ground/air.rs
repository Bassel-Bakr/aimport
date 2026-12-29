//! How a capsule falls, lands and flies as the engine of KovaaKs does it, with the changes of the game (0x141044200 and 0x142b3e4b0).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::{
    Floor, Gait, Ground, Hit, Mode, Motor, Rest, Walker, along, between, is_nothing, is_over,
    level, slip, unit,
};
use crate::PHYSICS;
use geometry::space::Point;

/// What the air does to somebody.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Air {
    /// How fast it gets faster down.
    pub pull: f64,
    /// Its highest speed down.
    pub fastest: f64,
    /// Whether nothing pulls it down in the next part of its fall (+0xba4).
    pub is_light: bool,
    /// Whether it gets on by its new speed alone, and keeps its speed along the floor as it lands (0x141045850).
    pub keeps_fall: bool,
    /// Whether it does nothing any more in the frame in which it lands (+0xb03).
    pub skips_landing: bool,
    /// How many times the highest point of a jump has divided a fall in this frame (+0x298).
    pub peaks: usize,
}

impl Air {
    /// Returns a speed up after some time. Its limit only counts along what pulls it, and only while that does (0x142b3b650).
    fn pulled(&self, up: f64, time: f64) -> f64 {
        let next = up - self.pull * time;
        let way = -unit(Point::new(0.0, 0.0, self.pull)).z;
        if time > 0.0 && next * way > self.fastest {
            self.fastest * way
        } else {
            next
        }
    }

    /// Returns the time in which something pulls it down in a part of its fall.
    fn weighs(&mut self, time: f64) -> f64 {
        if std::mem::take(&mut self.is_light) {
            0.0
        } else {
            time
        }
    }
}

/// A part of a fall.
#[derive(Debug, Clone, Copy)]
struct Part {
    /// How long it lasts.
    time: f64,
    /// How long it still moves after that.
    rest: f64,
    /// For how much of that something pulls down.
    pulled: f64,
    /// The speed at its start.
    speed: Point,
    /// Whether the keys do anything.
    has_keys: bool,
}

/// Returns what the keys of somebody who falls add to its speed against something (0x142b3a2b0).
fn limited(gain: Point, hit: &Hit) -> Point {
    let into = gain.dot(hit.normal);
    if hit.is_inside {
        return if into > 0.0 { gain } else { Point::default() };
    }
    if hit.normal.z > PHYSICS.ground.leans && into < 0.0 {
        let out = unit(level(hit.normal));
        gain - out * gain.dot(out)
    } else {
        gain
    }
}

/// Returns a way along a side, which does not lead farther up than the way did before (0x142b34580 and 0x142b393c0).
fn unboosted(way: Point, part: f64, normal: Point) -> Point {
    let slide = along(way, part, normal);
    let limit = way.z * part;
    if slide.z <= 0.0 || slide.z - limit <= PHYSICS.ground.flat {
        return slide;
    }
    let kept = if limit > 0.0 {
        slide * (limit / slide.z)
    } else {
        Point::default()
    };
    let rest = level(slide - kept);
    let out = unit(level(normal));
    kept + (rest - out * rest.dot(out))
}

impl Walker {
    /// Moves for some time in the way that it moves now, and tells whether it has landed (0x142b4b130).
    pub fn act(
        &mut self,
        (gait, air): (&Gait, &mut Air),
        ground: &mut impl Ground,
        motor: &mut impl Motor,
        time: f64,
    ) -> bool {
        let mut landing = self.act_until_landing((gait, air), ground, motor, Rest::whole(time));
        let has_landed = landing.is_some();
        while let Some(rest) = landing {
            self.land(gait, air, ground, motor);
            let goes_on = !air.skips_landing;
            landing = goes_on
                .then(|| self.act_until_landing((gait, air), ground, motor, rest))
                .flatten();
        }
        has_landed
    }

    /// Moves for the rest of a frame until it reaches a floor, and returns what is left then. It only begins to walk there with [`Walker::land`]
    /// (0x142b4b130, and 0x142a0e180 and 0x142a04a00 in Aimbeast).
    pub fn act_until_landing(
        &mut self,
        (gait, air): (&Gait, &mut Air),
        ground: &mut impl Ground,
        motor: &mut impl Motor,
        mut rest: Rest,
    ) -> Option<Rest> {
        self.slip = Point::default();
        while rest.time >= PHYSICS.ground.shortest && rest.rounds < gait.most {
            let walks = self.mode == Mode::Walking;
            let Rest { time, rounds } = &mut rest;
            *time = match self.mode {
                Mode::Walking => self.walk(gait, ground, motor, *time, rounds),
                Mode::Falling => self.fall((gait, air), ground, motor, *time, rounds),
                Mode::Flying => self.fly(gait, ground, motor, *time),
            }?;
            if !walks {
                return Some(rest);
            }
        }
        None
    }

    /// Begins to walk after it has landed (0x141045780, 0x141045940 and 0x141043d50).
    pub fn land(
        &mut self,
        gait: &Gait,
        air: &Air,
        ground: &mut impl Ground,
        motor: &mut impl Motor,
    ) {
        if !air.keeps_fall {
            self.speed.z = 0.0;
        }
        self.stand(gait, ground, motor);
    }

    /// Reaches a floor. Who keeps its speed only loses the part that leads into it (0x141045940).
    fn reach(&mut self, air: &Air, hit: Option<&Hit>) {
        if air.keeps_fall {
            let out = hit.map(|hit| hit.side).unwrap_or_default();
            self.speed = self.speed - out * self.speed.dot(out);
            self.along = self.speed;
        }
    }

    /// Tells whether it can land where it is after it has met something on a way (0x142b39cd0).
    fn can_land(&self, gait: &Gait, ground: &impl Ground, hit: &Hit, way: Point) -> bool {
        let radius = self.capsule.radius;
        let is_good = if hit.is_inside {
            hit.normal.z >= PHYSICS.ground.flat
        } else {
            let lowest = hit.place.z - self.capsule.half + radius.min(self.capsule.half);
            gait.carries(hit) && hit.point.z < lowest && is_over(radius, hit.place, hit.point)
        };
        let is_down = way.z < 0.0 && level(way).dot(level(way)) <= PHYSICS.ground.flat;
        is_good
            && self
                .find(gait, ground, is_down.then_some(hit))
                .is_some_and(|floor| floor.walks)
    }

    /// Returns the floor that it stands on after it has met an edge, if it can land there (0x142b475f0).
    fn edge(&self, gait: &Gait, ground: &impl Ground, hit: &Hit) -> Option<Floor> {
        let is_edge = !hit.is_inside
            && hit.normal.z > PHYSICS.ground.flat
            && !is_nothing(hit.normal - hit.side)
            && is_over(self.capsule.radius, self.capsule.middle, hit.point);
        let floor = is_edge.then(|| self.find(gait, ground, None))??;
        let down = Point::new(0.0, 0.0, -1.0);
        (floor.walks && self.can_land(gait, ground, &floor.hit, down)).then_some(floor)
    }

    /// Falls for some time. It counts its parts. If it lands, this returns the time that is left then (0x141044200).
    fn fall(
        &mut self,
        (gait, air): (&Gait, &mut Air),
        ground: &mut impl Ground,
        motor: &mut impl Motor,
        time: f64,
        rounds: &mut usize,
    ) -> Option<f64> {
        let mut rest = time;
        let has_keys = motor.begin_fall(self.speed);
        while rest >= PHYSICS.ground.shortest && *rounds < gait.most {
            let [time, left] = gait.share(rest, *rounds);
            self.has_jumped = false;
            let mut part = Part {
                time,
                rest: left,
                pulled: air.weighs(time),
                speed: self.speed,
                has_keys,
            };
            let up = part.speed.z;
            motor.fall(&mut self.speed, true, time);
            self.speed.z = air.pulled(up, part.pulled);
            self.wanted = self.speed;
            let peak = self.peak(&part).filter(|_| air.peaks < gait.peaks);
            if let Some(peak) = peak {
                self.stop_at(&part, peak);
                (part.time, air.peaks) = (peak, air.peaks + 1);
                part.rest += time - peak;
            } else {
                *rounds += 1;
            }
            rest = part.rest;
            if let Some(left) = self.drop((gait, air), ground, motor, &part) {
                return Some(left);
            }
            if level(self.speed).dot(level(self.speed)) <= PHYSICS.ground.at_rest {
                (self.speed.x, self.speed.y) = (0.0, 0.0);
            }
        }
        None
    }

    /// Returns the time after which it is at the highest point of a jump, if that is in a part of its fall.
    fn peak(&self, part: &Part) -> Option<f64> {
        let (up, next) = (part.speed.z, self.speed.z);
        if up <= 0.0 || next > 0.0 {
            return None;
        }
        let gain = (next - up) / part.time;
        let peak = -up / gain;
        let is_in = (PHYSICS.ground.soonest_peak..part.time).contains(&peak);
        (gain.abs() > PHYSICS.ground.nothing && is_in).then_some(peak)
    }

    /// Takes the speed that it has at the highest point of its jump.
    fn stop_at(&mut self, part: &Part, peak: f64) {
        let gain = (self.speed - part.speed) * (1.0 / part.time);
        self.speed = level(part.speed + gain * peak);
    }

    /// Falls for a part of its time, after its speed has changed. If it lands, this returns the time that is left then.
    fn drop(
        &mut self,
        (gait, air): (&Gait, &Air),
        ground: &mut impl Ground,
        motor: &mut impl Motor,
        part: &Part,
    ) -> Option<f64> {
        let mean = if air.keeps_fall {
            self.speed
        } else {
            (part.speed + self.speed) * 0.5
        };
        let way = mean * part.time;
        let hit = self.go(ground, way)?;
        let left = part.time * (1.0 - hit.time);
        if self.can_land(gait, ground, &hit, way) {
            self.reach(air, Some(&hit));
            return Some(left + part.rest);
        }
        if let Some(floor) = self.edge(gait, ground, &hit) {
            self.reach(air, Some(&floor.hit));
            return Some(left + part.rest);
        }
        ground.bump(&hit);
        let (free, gain) = self.free(air, motor, part);
        let wanted = if part.has_keys {
            (free + limited(gain, &hit) * part.time) * part.time
        } else {
            self.speed * part.time
        };
        let slide = unboosted(wanted, 1.0 - hit.time, hit.normal);
        self.take(slide, left);
        if left <= PHYSICS.ground.flat || slide.dot(wanted) <= 0.0 {
            return None;
        }
        let second = self.go(ground, slide)?;
        let rest = left * (1.0 - second.time);
        if self.can_land(gait, ground, &second, slide) {
            self.reach(air, Some(&second));
            return Some(rest + part.rest);
        }
        ground.bump(&second);
        let slide = if part.has_keys && second.normal.z > PHYSICS.ground.leans {
            unboosted(free * left, 1.0, hit.normal)
        } else {
            slide
        };
        let both = unboosted(slide, 1.0 - second.time, second.normal);
        let mut turned = between(slide, both, &second, hit.normal);
        let gain = limited(gain, &second) * rest;
        if part.has_keys && gain.dot(hit.normal) > 0.0 {
            turned = turned + gain * rest;
        }
        self.take(turned, rest);
        self.squeeze((gait, air), ground, turned, [&hit, &second])
    }

    /// Returns the speed that a part of its fall gives it without its keys, and how fast these make it faster.
    fn free(&self, air: &Air, motor: &mut impl Motor, part: &Part) -> (Point, Point) {
        let mut free = part.speed;
        motor.fall(&mut free, false, part.time);
        free.z = air.pulled(part.speed.z, part.pulled);
        (free, (self.speed - free) * (1.0 / part.time))
    }

    /// Takes the speed of a way that it goes in some time, if that is long enough.
    fn take(&mut self, way: Point, time: f64) {
        if time > PHYSICS.ground.flat && !self.has_jumped {
            self.speed = way * (1.0 / time);
        }
    }

    /// Goes on between two sides, and lands at once if it is stuck between them.
    fn squeeze(
        &mut self,
        (gait, air): (&Gait, &Air),
        ground: &mut impl Ground,
        way: Point,
        [first, second]: [&Hit; 2],
    ) -> Option<f64> {
        let is_ditch = first.side.z > 0.0
            && second.side.z > 0.0
            && way.z.abs() <= PHYSICS.ground.flat
            && second.side.dot(first.side) < 0.0;
        let (mut last, mut taken) = (self.go(ground, way), way);
        if let Some(hit) = last.filter(|hit| hit.time == 0.0) {
            let both = unit(level(first.normal + hit.side));
            let aside = Point::new(first.normal.y, -first.normal.x, 0.0);
            taken = if is_nothing(both) { unit(aside) } else { both };
            last = self.go(ground, taken);
        }
        let is_stuck = last.is_some_and(|hit| hit.time == 0.0);
        let lands = |hit: Hit| self.can_land(gait, ground, &hit, taken);
        if !is_ditch && !is_stuck && !last.is_some_and(lands) {
            return None;
        }
        self.reach(air, last.as_ref());
        Some(0.0)
    }

    /// Flies for some time along its view, and steps over low walls on its way down (0x142b3e4b0).
    fn fly(
        &mut self,
        gait: &Gait,
        ground: &mut impl Ground,
        motor: &mut impl Motor,
        time: f64,
    ) -> Option<f64> {
        self.has_jumped = false;
        motor.fly(&mut self.speed, time);
        self.wanted = self.speed;
        let mut before = self.capsule.middle;
        let way = self.speed * time;
        if let Some(hit) = self.go(ground, way) {
            let [least, most] = PHYSICS.ground.downward;
            let down = -unit(self.speed).z;
            let is_wall = hit.side.z.abs() < PHYSICS.ground.wall && down < most && down > least;
            let left = 1.0 - hit.time;
            let height = self.capsule.middle.z;
            if is_wall && hit.can_step && self.step_up(gait, ground, way * left, &hit).is_some() {
                before.z += self.capsule.middle.z - height;
            } else {
                ground.bump(&hit);
                self.slide(gait, ground, way, left, &hit);
            }
        }
        if !self.has_jumped {
            self.speed = (self.capsule.middle - before) * (1.0 / time);
            self.slip = slip(before, self.capsule.middle, time);
        }
        None
    }
}
