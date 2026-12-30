//! What brakes characters that are too fast in any direction (docs/porting-followup.md, C-103).

#[cfg(test)]
mod tests;

use crate::PHYSICS;
use crate::walking::{Body, Climb, dot, moved};
use contracts::scenario::profiles::{Drag, Movement};
use geometry::maths::Maths;

/// Brakes a character at the end of a frame if it was too fast in it. That takes back the way that it got too far. Its speed up
/// or down changed over the frame, so it got only half as far by that.
pub fn brake(movement: &Movement, body: &mut Body, climb: &mut Climb) {
    let Some(speed) = movement.drag.and_then(|drag| braked(drag, body, climb)) else {
        return;
    };
    let level = [speed[0], speed[1]];
    let bounce = if movement.bounces && !climb.stands {
        2.0
    } else {
        1.0
    };
    let level = body.touches.iter().flatten().fold(level, |level, &out| {
        moved(level, out, -bounce * dot(level, out).min(0.0))
    });
    let frame = body.frame;
    let back = moved(level, body.speed, -1.0);
    body.place = moved(body.place, back, frame);
    body.free -= back[0].hypotenuse(back[1]) * frame;
    body.speed = level;
    climb.height += (speed[2] - climb.speed) / 2.0 * frame;
    climb.speed = speed[2];
}

/// Takes a part of the speed of a character that is too fast, after it has moved in a frame of its game with this length. That does not make it
/// slower than the speed from which that counts, unless next to nothing would be left (0x141063610 in KovaaKs).
pub fn rein(movement: &Movement, body: &mut Body, climb: &mut Climb, frame: f64) {
    let Some(drag) = movement.drag else { return };
    let [x, y] = body.speed;
    let share = reined(drag, x.hypotenuse(y).hypotenuse(climb.speed), frame);
    body.speed = [x * share, y * share];
    climb.speed *= share;
}

/// Returns the share of its speed in all directions together that a character keeps in a frame with this length (0x141063610 in KovaaKs).
pub(crate) fn reined(drag: Drag, fast: f64, frame: f64) -> f64 {
    if fast <= drag.speed {
        return 1.0;
    }
    let left = 1.0 - drag.rate * frame;
    let rest = fast * left.abs();
    if rest >= drag.speed {
        left
    } else if rest * rest > PHYSICS.drag.nothing {
        (drag.speed / fast).copysign(left)
    } else {
        left * drag.speed
    }
}

/// Returns the speed of a character after a frame if it was too fast in it. That takes several steps, since it may get too fast
/// in the middle of a frame.
fn braked(drag: Drag, body: &Body, climb: &Climb) -> Option<[f64; 3]> {
    let (level, up) = (&body.drive, &climb.drive);
    let start = [level.from[0], level.from[1], up.from];
    let gain = [level.gain[0], level.gain[1], up.gain];
    let limits = [level.most, up.most];
    let end = limited(moved_on(start, gain), limits);
    if length(start).max(length(end)) <= drag.speed {
        return None;
    }
    let steps = PHYSICS.drag.steps;
    let taken = drag.rate * body.frame / f64::from(steps);
    let left = (-taken).exponential();
    let shares = [left, (1.0 - left) / taken];
    let gain = gain.map(|part| part / f64::from(steps));
    Some((0..steps).fold(start, |speed, _| step(drag, shares, speed, gain, limits)))
}

/// Returns a speed after a step that keeps a share of it and adds a share of what it gains, up to its limits. This is the same as
/// with endlessly many steps as long as it is too fast.
fn step(
    drag: Drag,
    [left, kept]: [f64; 2],
    speed: [f64; 3],
    gain: [f64; 3],
    limits: [f64; 2],
) -> [f64; 3] {
    let free = limited(moved_on(speed, gain), limits);
    if length(free) <= drag.speed {
        return free;
    }
    let speed = moved_on(speed.map(|part| part * left), gain.map(|part| part * kept));
    let speed = limited(speed, limits);
    let whole = length(speed);
    if whole >= drag.speed || whole == 0.0 {
        speed
    } else {
        speed.map(|part| part * drag.speed / whole)
    }
}

/// Returns a speed after it has gained something.
fn moved_on(speed: [f64; 3], gain: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|axis| speed[axis] + gain[axis])
}

/// Returns a speed that is no higher to the sides, and up or down, than something allows.
fn limited(speed: [f64; 3], [level, up]: [f64; 2]) -> [f64; 3] {
    let share = (level / speed[0].hypotenuse(speed[1])).min(1.0);
    [speed[0] * share, speed[1] * share, speed[2].clamp(-up, up)]
}

/// Returns the length of a speed.
fn length(speed: [f64; 3]) -> f64 {
    speed[0].hypotenuse(speed[1]).hypotenuse(speed[2])
}

/// Returns the highest speed that a character gets in one direction, from the one that it wants and its acceleration.
pub fn reached(drag: Option<Drag>, wanted: f64, acceleration: f64) -> f64 {
    drag.map_or(wanted, |drag| {
        wanted.min(drag.speed.max(acceleration / drag.rate))
    })
}

/// A direction in which a character goes there and back in turns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Way {
    /// The highest speed.
    pub speed: f64,
    /// The acceleration.
    pub acceleration: f64,
    /// Seconds until it turns, or 0 if it never does.
    pub time: f64,
}

impl Way {
    /// Returns the acceleration at a time.
    fn gain(&self, now: f64) -> f64 {
        let is_back = self.time > 0.0 && (now / self.time).floor() % 2.0 == 1.0;
        if is_back {
            -self.acceleration
        } else {
            self.acceleration
        }
    }

    /// Returns the highest speed with which nothing but its turns makes the mean speed this low. A turn from one highest speed to the other loses
    /// `speed² / (acceleration · time)` of the mean one.
    fn reaching(&self, mean: f64) -> f64 {
        let half = self.acceleration * self.time / 2.0;
        let most = if half > 0.0 {
            half - (half * (half - 2.0 * mean)).max(0.0).sqrt()
        } else {
            mean
        };
        most.min(self.speed)
    }
}

/// Returns the highest speeds with which a character that nothing brakes is as fast on average in two directions at right angles as one that uses both
/// together and gets too fast by that. Both directions are played against each other for that.
pub fn shared(drag: Drag, ways: [Way; 2]) -> [f64; 2] {
    let steps = PHYSICS.drag.steps as usize;
    let beat = PHYSICS.clock.frame / steps as f64;
    let taken = drag.rate * beat;
    let left = (-taken).exponential();
    let shares = [left, (1.0 - left) / taken];
    let limits = ways.map(|way| way.speed);
    let half = (PHYSICS.clock.frames * steps / 2) as u32;
    let mut speed = [0.0; 3];
    let mut sums = [0.0; 2];
    for number in 0..2 * half {
        let now = f64::from(number) * beat;
        let [level, up] = ways.map(|way| way.gain(now) * beat);
        speed = step(drag, shares, speed, [level, 0.0, up], limits);
        if number >= half {
            sums = [sums[0] + speed[0].abs(), sums[1] + speed[2].abs()];
        }
    }
    [0, 1].map(|index| ways[index].reaching(sums[index] / f64::from(half)))
}

/// Returns the highest level speed that a character gets if it only moves there. One that flies along its view does not need any control in the air.
pub fn top_speed(movement: &Movement) -> f64 {
    let is_whole = movement.flight.is_some_and(|flight| flight.whole.is_some());
    let control = if movement.floats() && !is_whole {
        movement.air_control
    } else {
        1.0
    };
    let acceleration = movement.drive() * control;
    reached(movement.drag, movement.speed, acceleration)
}

/// Returns the speed of a jump that gets as high without a drag as another one gets with it, under a gravity.
pub fn jump_speed(drag: Drag, speed: f64, gravity: f64) -> f64 {
    if speed <= drag.speed || gravity <= 0.0 {
        return speed;
    }
    let rate = drag.rate / gravity;
    let share = ((1.0 + rate * speed) / (1.0 + rate * drag.speed)).logarithm() / rate;
    let height =
        (speed - drag.speed - share) / drag.rate + drag.speed * drag.speed / (2.0 * gravity);
    (2.0 * gravity * height).sqrt()
}
