//! A body that moves up and down between a floor and a ceiling.
//!
//! It goes from one event to the next: an edge is reached, a speed is reached, or the time is over.
//! Between two events its way has a formula, so nothing has to be played frame by frame.

use super::{LENGTH, STEP};

/// Distance by which a body passes an edge, so that it is on the other side. Speeds that are closer
/// than this are the same.
pub const PAST: f64 = 1e-6;

/// Two times that are closer than this are the same.
const SAME: f64 = 1e-10;

/// Most steps to find a time. Usually 3 to 5 are enough.
const STEPS: usize = 30;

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
        if extra < -PAST {
            self.pull + self.thrust
        } else if extra <= PAST {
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
        let comes = extra < -PAST && force > 0.0 || extra > PAST && force < 0.0;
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
        let lost = -(-self.braking * time).exp_m1();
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
            ((self.speed - last) / (speed - last)).ln() / self.braking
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
        for _ in 0..STEPS {
            let (gone, speed) = self.after(time);
            let step = (way - gone) / speed;
            time += step;
            if step.abs() < SAME {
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
        self.height += PAST;
    }

    /// Returns how much time of its run is left.
    pub fn time_left(&self) -> f64 {
        STEP * LENGTH as f64 - self.now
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
        } else if self.speed <= PAST - self.terminal && force < 0.0 {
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
        while self.seen < LENGTH && self.seen as f64 * STEP < end {
            let (way, _) = motion.after(self.seen as f64 * STEP - self.now);
            self.pattern.push((self.height + way) as f32);
            self.seen += 1;
        }
    }

    /// Goes the next part of the way, which may end at an edge.
    fn go(&mut self, time: f64, motion: &Motion, edge: Option<f64>) {
        let (way, speed) = motion.after(time);
        self.height += way;
        self.speed = if speed.abs() < PAST { 0.0 } else { speed };
        self.now += time;
        if let Some(edge) = edge {
            self.height = edge + self.speed.signum() * PAST;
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
mod tests {
    use super::{Body, Drive, PAST};
    use crate::heights::{LENGTH, STEP};

    /// Edges that are never reached.
    const NO_EDGES: [f64; 2] = [f64::NEG_INFINITY, f64::INFINITY];

    /// A jetpack that is off, and a pull down of 100 cm/s².
    const FALL: Drive = Drive {
        pull: -100.0,
        thrust: 0.0,
        fastest: f64::INFINITY,
        braking: 0.0,
    };

    /// Lets a body start at a height with a speed, and moves it with the same drive to the end of
    /// its run. It returns the pattern.
    fn play(bounds: [f64; 2], terminal: f64, [height, speed]: [f64; 2], drive: &Drive) -> Vec<f32> {
        let mut pattern = Vec::new();
        let mut body = Body::new(bounds, terminal, height, &mut pattern);
        body.jump(speed);
        while body.time_left() > PAST {
            body.advance(drive, NO_EDGES, body.time_left());
        }
        pattern
    }

    /// Asserts that a pattern has the height that a function gives for each time.
    #[track_caller]
    fn assert_way(pattern: &[f32], height: impl Fn(f64) -> f64) {
        assert_eq!(pattern.len(), LENGTH);
        for (index, found) in pattern.iter().enumerate() {
            let time = index as f64 * STEP;
            let expected = height(time);
            let gap = (f64::from(*found) - expected).abs();
            assert!(gap < 0.01, "{found} instead of {expected} after {time} s");
        }
    }

    /// A body falls on a parabola until it lies on the floor, and one that rises comes back.
    #[test]
    fn free_falls_end_at_the_floor() {
        let found = play([50.0, 9000.0], f64::INFINITY, [5050.0, 0.0], &FALL);
        assert_way(&found, |time| (5050.0 - 50.0 * time * time).max(50.0));
        let found = play([0.0, 9000.0], f64::INFINITY, [0.0, 500.0], &FALL);
        assert_way(&found, |time| ((500.0 - 50.0 * time) * time).max(0.0));
    }

    /// A falling body gets no faster than its highest speed down.
    #[test]
    fn falls_have_a_highest_speed() {
        let found = play([0.0, 9000.0], 200.0, [8000.0, 0.0], &FALL);
        let way = |time: f64| {
            let gone = if time < 2.0 {
                50.0 * time * time
            } else {
                200.0 * time - 200.0
            };
            (8000.0 - gone).max(0.0)
        };
        assert_way(&found, way);
    }

    /// A jetpack lifts a body up to its top speed, and the body then stays below the ceiling.
    #[test]
    fn jetpacks_have_a_top_speed() {
        let drive = Drive {
            thrust: 300.0,
            fastest: 400.0,
            ..FALL
        };
        let found = play([0.0, 9000.0], f64::INFINITY, [0.0, 0.0], &drive);
        let way = |time: f64| {
            let gone = if time < 2.0 {
                100.0 * time * time
            } else {
                400.0 * time - 400.0
            };
            gone.min(9000.0)
        };
        assert_way(&found, way);
    }

    /// A body that something else has made faster than the top speed of its jetpack gets slower
    /// until it has that speed, and from then on the jetpack holds it there.
    #[test]
    fn jetpacks_hold_faster_bodies_at_their_top_speed() {
        let drive = Drive {
            thrust: 300.0,
            fastest: 100.0,
            ..FALL
        };
        let found = play([0.0, 90_000.0], f64::INFINITY, [0.0, 500.0], &drive);
        let way = |time: f64| {
            if time < 4.0 {
                500.0 * time - 50.0 * time * time
            } else {
                1200.0 + 100.0 * (time - 4.0)
            }
        };
        assert_way(&found, way);
    }

    /// While a jetpack brakes a fall, the speed comes close to the one at which both are equal.
    #[test]
    fn jetpacks_brake_falls() {
        let drive = Drive {
            thrust: 50.0,
            braking: 5.0,
            ..FALL
        };
        let mut pattern = Vec::new();
        let mut body = Body::new([0.0, 9000.0], f64::INFINITY, 9000.0, &mut pattern);
        while body.time_left() > 50.0 {
            body.advance(&drive, NO_EDGES, 1.0);
        }
        assert!((body.speed + 10.0).abs() < 0.01, "{}", body.speed);
    }

    /// A body that turns around inside a zone leaves it with the speed with which it came, and is
    /// exactly at an edge at each event.
    #[test]
    fn bodies_turn_around_inside_a_zone() {
        let mut pattern = Vec::new();
        let mut body = Body::new([0.0, 9000.0], f64::INFINITY, 1000.0, &mut pattern);
        let edges = [800.0, 9500.0];
        let fall = body.advance(&FALL, edges, 60.0);
        assert!((fall - 2.0).abs() < 1e-6, "{fall}");
        assert!((body.height - 800.0).abs() <= PAST && body.height < 800.0);
        let push = Drive {
            pull: 400.0,
            ..FALL
        };
        let turn = body.advance(&push, edges, 60.0);
        assert!((turn - 1.0).abs() < 1e-4, "{turn}");
        assert!((body.speed - 200.0).abs() < 1e-2, "{}", body.speed);
        assert!(body.height > 800.0);
    }

    /// Each run has its own heights, also if its last event ends after the last one.
    #[test]
    fn each_run_has_its_own_heights() {
        let mut pattern = Vec::new();
        for start in [1000.0, 2000.0] {
            let mut body = Body::new([0.0, 9000.0], f64::INFINITY, start, &mut pattern);
            while body.time_left() > PAST {
                body.advance(&FALL, NO_EDGES, 7.0);
            }
        }
        assert_eq!(pattern.len(), 2 * LENGTH);
        assert_eq!([pattern[0], pattern[LENGTH]], [1000.0, 2000.0]);
    }

    /// A jetpack that is weaker than the pull and brakes a fall.
    const WEAK: Drive = Drive {
        thrust: 40.0,
        braking: 0.5,
        ..FALL
    };

    /// Returns the way of a fall from rest that a jetpack brakes: the speed comes closer and closer to
    /// 120 cm/s.
    fn braked_way(time: f64) -> f64 {
        120.0 * time - 240.0 * (1.0 - (-0.5 * time).exp())
    }

    /// A jetpack takes away the same share of the speed of a fall at any moment.
    #[test]
    fn braked_falls_lose_a_share_of_their_speed() {
        let found = play([0.0, 9000.0], f64::INFINITY, [8000.0, 0.0], &WEAK);
        assert_way(&found, |time| 8000.0 - braked_way(time));
        let strong = Drive {
            thrust: 200.0,
            ..WEAK
        };
        let found = play([0.0, 9e6], f64::INFINITY, [5000.0, -300.0], &strong);
        let fall = |time: f64| 5000.0 + 200.0 * time - 1000.0 * (1.0 - (-0.5 * time).exp());
        let stop = 2.0 * 2.5_f64.ln();
        assert_way(&found, |time| {
            let rest = (time - stop).max(0.0);
            fall(time.min(stop)) + 50.0 * rest * rest
        });
    }

    /// The braking begins at the top of the way of a body that still rises.
    #[test]
    fn braking_begins_with_the_fall() {
        let found = play([0.0, 9000.0], f64::INFINITY, [7000.0, 300.0], &WEAK);
        assert_way(&found, |time| {
            let rise = time.min(5.0);
            7000.0 + (300.0 - 30.0 * rise) * rise - braked_way(time - rise)
        });
    }

    /// A braked fall gets no faster than the highest speed down, and reaches it.
    #[test]
    fn braked_falls_have_a_highest_speed() {
        let found = play([0.0, 9000.0], 90.0, [8000.0, 0.0], &WEAK);
        let until = 2.0 * 4.0_f64.ln();
        assert_way(&found, |time| {
            let rest = (time - until).max(0.0);
            8000.0 - braked_way(time.min(until)) - 90.0 * rest
        });
    }
}
