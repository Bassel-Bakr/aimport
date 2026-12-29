//! A body that moves up and down between a floor and a ceiling.
//!
//! It goes from one event to the next: an edge is reached, a speed is reached, or the time is over.
//! Between two events its way has a formula, so nothing has to be played frame by frame.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]
use crate::PHYSICS;
use crate::numbers::{Clock, HeightsBody};
use geometry::maths::Maths;

/// What moves a body until the next event. All numbers are accelerations upwards but for the speed.
#[derive(Debug, Clone, Copy)]
pub struct Drive {
    /// What always pulls at it, which is negative if that is down.
    pub pull: f64,
    /// What a jetpack adds, or 0 if it is off.
    pub thrust: f64,
    /// Speed up to which the jetpack adds something.
    pub fastest: f64,
    /// How much of its speed a falling body loses in each second while the jetpack is on.
    pub braking: f64,
}

impl Drive {
    /// Tells whether the jetpack brakes a body that falls.
    fn brakes(&self) -> bool {
        self.braking > 0.0 && self.thrust > 0.0
    }

    /// Returns the acceleration of a body with this speed, without the braking. The jetpack holds one
    /// at its top speed there, and does nothing for a faster one.
    fn force(&self, speed: f64) -> f64 {
        let extra = speed - self.fastest;
        let past = PHYSICS.heights_body.past;
        if extra < -past {
            self.pull + self.thrust
        } else if extra <= past {
            (self.pull + self.thrust).min(0.0).max(self.pull)
        } else {
            self.pull
        }
    }

    /// Returns how a body with this speed moves.
    fn motion(&self, speed: f64) -> Motion {
        let force = self.force(speed);
        let falls = speed < 0.0 || speed == 0.0 && force < 0.0;
        let braking = if falls && self.brakes() {
            self.braking
        } else {
            0.0
        };
        Motion {
            speed,
            force,
            braking,
        }
    }

    /// Returns the time until a fall starts or ends, if the jetpack brakes it.
    fn time_to_turn(&self, motion: &Motion) -> f64 {
        if self.brakes() && motion.speed * motion.force < 0.0 {
            motion.time_to_speed(0.0)
        } else {
            f64::INFINITY
        }
    }

    /// Returns the time until a body with this speed and acceleration has the top speed of the
    /// jetpack, if that changes anything.
    fn time_to_top(&self, speed: f64, force: f64) -> f64 {
        let extra = speed - self.fastest;
        let past = PHYSICS.heights_body.past;
        let comes = extra < -past && force > 0.0 || extra > past && force < 0.0;
        if self.thrust > 0.0 && comes {
            (self.fastest - speed) / force
        } else {
            f64::INFINITY
        }
    }
}

/// How a body moves from now on, as long as nothing happens.
#[derive(Debug, Clone, Copy)]
struct Motion {
    /// Its speed up now.
    speed: f64,
    /// Its acceleration up without the braking.
    force: f64,
    /// Share of the speed that it loses in each second, at any moment. It is 0 unless it falls.
    braking: f64,
}

impl Motion {
    /// Returns its acceleration now.
    fn acceleration(&self) -> f64 {
        self.force - self.speed * self.braking
    }

    /// Returns the speed that a braked fall comes closer and closer to.
    fn last_speed(&self) -> f64 {
        self.force / self.braking
    }

    /// Returns the way up and the speed after some time.
    fn after(&self, time: f64) -> (f64, f64) {
        if self.braking == 0.0 {
            let way = (self.speed + self.force * time / 2.0) * time;
            return (way, self.speed + self.force * time);
        }
        let last = self.last_speed();
        let extra = self.speed - last;
        let lost = -(-self.braking * time).exponential_less_one();
        (
            last * time + extra * lost / self.braking,
            self.speed - extra * lost,
        )
    }

    /// Returns the time until it has another speed, which may be never.
    fn time_to_speed(&self, speed: f64) -> f64 {
        let time = if self.braking == 0.0 {
            (speed - self.speed) / self.force
        } else {
            let last = self.last_speed();
            ((self.speed - last) / (speed - last)).logarithm() / self.braking
        };
        if time >= 0.0 { time } else { f64::INFINITY }
    }

    /// Returns the time until it has gone a way, which must be down for a braked fall, if that takes
    /// less than the given time.
    fn time_to_way(&self, way: f64, most: f64) -> Option<f64> {
        if self.braking > 0.0 {
            return (self.after(most).0 < way).then(|| self.time_of_fall(way, most));
        }
        let root = (self.speed * self.speed + 2.0 * self.force * way).sqrt();
        let time = 2.0 * way / (self.speed + way.signum() * root);
        (time > 0.0 && time < most).then_some(time)
    }

    /// Returns the time in which a braked fall goes a way that it reaches in the given time. The
    /// speed only rises or only drops on that way, so each step comes closer from the same side.
    fn time_of_fall(&self, way: f64, most: f64) -> f64 {
        let mut time = if self.speed < 0.0 {
            (way / self.speed).min(most)
        } else {
            most
        };
        let HeightsBody { steps, same, .. } = PHYSICS.heights_body;
        for _ in 0..steps {
            let (gone, speed) = self.after(time);
            let step = (way - gone) / speed;
            time += step;
            if step.abs() < same {
                break;
            }
        }
        time
    }
}

/// A body, and the pattern of its heights.
pub struct Body<'a> {
    /// Lowest and highest place.
    bounds: [f64; 2],
    /// Highest speed down, which may be infinite.
    terminal: f64,
    /// Its height now.
    pub height: f64,
    /// Its speed up now.
    speed: f64,
    /// Time since its start.
    now: f64,
    /// Heights of all runs so far.
    pattern: &'a mut Vec<f32>,
    /// Number of heights of this run so far.
    seen: usize,
}

impl<'a> Body<'a> {
    /// Puts a body somewhere, at rest. Its heights are added to the pattern.
    pub fn new(bounds: [f64; 2], terminal: f64, height: f64, pattern: &'a mut Vec<f32>) -> Self {
        Self {
            bounds,
            terminal,
            height,
            speed: 0.0,
            now: 0.0,
            pattern,
            seen: 0,
        }
    }

    /// Tells whether it is on the floor.
    pub fn stands(&self) -> bool {
        self.height <= self.bounds[0]
    }

    /// Throws it up from where it is. That lifts it a bit, because it could not come back to an
    /// edge on which it starts.
    pub fn jump(&mut self, speed: f64) {
        self.speed = speed;
        self.height += PHYSICS.heights_body.past;
    }

    /// Returns its speed up.
    pub fn speed(&self) -> f64 {
        self.speed
    }

    /// Leaves it only a share of its speed.
    pub fn slow(&mut self, share: f64) {
        self.speed *= share;
    }

    /// Returns how much time of its run is left.
    pub fn time_left(&self) -> f64 {
        PHYSICS.clock.step * PHYSICS.clock.length as f64 - self.now
    }

    /// Moves on to the next event, but at most for some time, and returns how long that took. Two
    /// edges besides the floor and the ceiling are events, too.
    pub fn advance(&mut self, drive: &Drive, edges: [f64; 2], most: f64) -> f64 {
        let motion = self.settle(drive.motion(self.speed));
        let most = most
            .min(self.time_to_terminal(&motion))
            .min(drive.time_to_top(self.speed, motion.force))
            .min(drive.time_to_turn(&motion));
        let (time, edge) = self.next_edge(&motion, edges, most);
        self.record(time, &motion);
        self.go(time, &motion, edge);
        time
    }

    /// Stops the body at the floor, at the ceiling and at its highest speed down, and returns how it
    /// moves then.
    fn settle(&mut self, motion: Motion) -> Motion {
        let force = motion.acceleration();
        let rests = |at: f64, way: f64| {
            let parts = [self.height - at, self.speed, force];
            parts.iter().all(|part| part * way >= 0.0)
        };
        if rests(self.bounds[0], -1.0) || rests(self.bounds[1], 1.0) {
            self.speed = 0.0;
        } else if self.speed <= PHYSICS.heights_body.past - self.terminal && force < 0.0 {
            self.speed = -self.terminal;
        } else {
            return motion;
        }
        Motion {
            speed: self.speed,
            force: 0.0,
            braking: 0.0,
        }
    }

    /// Returns the time until it falls as fast as it can.
    fn time_to_terminal(&self, motion: &Motion) -> f64 {
        if motion.acceleration() < 0.0 && self.terminal.is_finite() {
            motion.time_to_speed(-self.terminal)
        } else {
            f64::INFINITY
        }
    }

    /// Returns the time until it reaches the next edge, and the edge. If it does not in the given
    /// time, that is the time.
    fn next_edge(&self, motion: &Motion, edges: [f64; 2], most: f64) -> (f64, Option<f64>) {
        let all = [self.bounds[0], self.bounds[1], edges[0], edges[1]];
        let below = all.iter().copied().filter(|edge| *edge < self.height);
        let above = all.iter().copied().filter(|edge| *edge > self.height);
        let nearest = [
            below.fold(f64::NEG_INFINITY, f64::max),
            above.fold(f64::INFINITY, f64::min),
        ];
        let ways = if motion.braking > 0.0 { 1 } else { 2 };
        let mut next = (most, None);
        for edge in nearest.into_iter().take(ways) {
            if let Some(time) = motion.time_to_way(edge - self.height, next.0) {
                next = (time, Some(edge));
            }
        }
        next
    }

    /// Writes down the heights of the next part of the way.
    fn record(&mut self, time: f64, motion: &Motion) {
        let end = self.now + time;
        let Clock { step, length, .. } = PHYSICS.clock;
        while self.seen < length && self.seen as f64 * step < end {
            let (way, _) = motion.after(self.seen as f64 * step - self.now);
            self.pattern.push((self.height + way) as f32);
            self.seen += 1;
        }
    }

    /// Goes the next part of the way, which may end at an edge.
    fn go(&mut self, time: f64, motion: &Motion, edge: Option<f64>) {
        let (way, speed) = motion.after(time);
        self.height += way;
        self.speed = if speed.abs() < PHYSICS.heights_body.past {
            0.0
        } else {
            speed
        };
        self.now += time;
        if let Some(edge) = edge {
            self.height = edge + self.speed.signum() * PHYSICS.heights_body.past;
        }
        let [floor, ceiling] = self.bounds;
        if self.height > floor && self.height < ceiling {
            return;
        }
        self.height = self.height.clamp(floor, ceiling);
        if (self.height <= floor) == (self.speed < 0.0) {
            self.speed = 0.0;
        }
    }
}

#[cfg(test)]
mod tests;
