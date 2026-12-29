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

/// Returns the speeds that a character gets in two directions at right angles which it uses together, from those that it
/// wants and its accelerations there.
pub fn reached(drag: Option<Drag>, wanted: [f64; 2], accelerations: [f64; 2]) -> [f64; 2] {
    let whole = |speeds: [f64; 2]| speeds[0].hypotenuse(speeds[1]);
    let Some(drag) = drag.filter(|drag| whole(wanted) > drag.speed) else {
        return wanted;
    };
    let held = [0, 1].map(|axis| wanted[axis].min(accelerations[axis] / drag.rate));
    if whole(held) >= drag.speed {
        held
    } else {
        wanted.map(|speed| speed * drag.speed / whole(wanted))
    }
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
    reached(movement.drag, [movement.speed, 0.0], [acceleration, 0.0])[0]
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
