//! A body that moves up and down between a floor and a ceiling.
//!
//! It goes from one event to the next: an edge is reached, a speed is reached, or the time is over.
//! Between two events its way is a parabola, so nothing has to be played frame by frame.

use super::{LENGTH, STEP};

/// Distance by which a body passes an edge, so that it is on the other side. Speeds that are closer
/// than this are the same.
pub const PAST: f64 = 1e-6;

/// Longest time to the next event while a fall is braked, because that depends on the speed.
const FRAME: f64 = 1.0 / 60.0;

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
    /// Tells whether the jetpack brakes a body with this speed.
    fn brakes(&self, speed: f64) -> bool {
        self.braking > 0.0 && self.thrust > 0.0 && speed < 0.0
    }

    /// Returns the acceleration of a body with this speed. The jetpack holds one at its top speed
    /// there, and does nothing for a faster one.
    fn force(&self, speed: f64) -> f64 {
        let extra = speed - self.fastest;
        let force = if extra < -PAST {
            self.pull + self.thrust
        } else if extra <= PAST {
            (self.pull + self.thrust).min(0.0).max(self.pull)
        } else {
            self.pull
        };
        if self.brakes(speed) {
            force - speed * self.braking
        } else {
            force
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
        let most = if drive.brakes(self.speed) {
            most.min(FRAME)
        } else {
            most
        };
        let force = self.settle(drive.force(self.speed));
        let most = most
            .min(self.time_to_terminal(force))
            .min(drive.time_to_top(self.speed, force));
        let (time, edge) = self.next_edge(force, edges, most);
        self.record(time, force);
        self.go(time, force, edge);
        time
    }

    /// Stops the body at the floor, at the ceiling and at its highest speed down, and returns the
    /// acceleration that is left.
    fn settle(&mut self, force: f64) -> f64 {
        let rests = |at: f64, way: f64| {
            let parts = [self.height - at, self.speed, force];
            parts.iter().all(|part| part * way >= 0.0)
        };
        if rests(self.bounds[0], -1.0) || rests(self.bounds[1], 1.0) {
            self.speed = 0.0;
            return 0.0;
        }
        if self.speed <= -self.terminal && force < 0.0 {
            self.speed = -self.terminal;
            return 0.0;
        }
        force
    }

    /// Returns the time until it falls as fast as it can.
    fn time_to_terminal(&self, force: f64) -> f64 {
        if force < 0.0 && self.terminal.is_finite() {
            (-self.terminal - self.speed) / force
        } else {
            f64::INFINITY
        }
    }

    /// Returns the time until it reaches the next edge, and the edge. If it does not in the given
    /// time, that is the time.
    fn next_edge(&self, force: f64, edges: [f64; 2], most: f64) -> (f64, Option<f64>) {
        let all = [self.bounds[0], self.bounds[1], edges[0], edges[1]];
        let below = all.iter().copied().filter(|edge| *edge < self.height);
        let above = all.iter().copied().filter(|edge| *edge > self.height);
        let nearest = [
            (below.fold(f64::NEG_INFINITY, f64::max), -1.0),
            (above.fold(f64::INFINITY, f64::min), 1.0),
        ];
        let mut next = (most, None);
        for (edge, side) in nearest {
            let way = edge - self.height;
            let root = (self.speed * self.speed + 2.0 * force * way).sqrt();
            let time = 2.0 * way / (self.speed + side * root);
            if time > 0.0 && time < next.0 {
                next = (time, Some(edge));
            }
        }
        next
    }

    /// Writes down the heights of the next part of the way.
    fn record(&mut self, time: f64, force: f64) {
        let end = self.now + time;
        while self.seen < LENGTH && self.seen as f64 * STEP < end {
            let time = self.seen as f64 * STEP - self.now;
            let height = self.height + (self.speed + force * time / 2.0) * time;
            self.pattern.push(height as f32);
            self.seen += 1;
        }
    }

    /// Goes the next part of the way, which may end at an edge.
    fn go(&mut self, time: f64, force: f64, edge: Option<f64>) {
        self.height += (self.speed + force * time / 2.0) * time;
        self.speed += force * time;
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
}
