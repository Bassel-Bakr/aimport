//! Writes how a bot flies up and down.

#[cfg(test)]
mod tests;

use crate::common::profiles::weights;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, text};
use crate::flight::floors;
use crate::flight::floors::{SLOWER, Way, fit};
use contracts::scenario::profiles::{Flight, Movement, Pattern, Range, Swing};

/// How many cm/s² a flying body loses for each part of friction in the air while it presses no key.
const AIR_BRAKING: f64 = 1000.0;

/// Shortest time in seconds in which a flying bot stops, and which it flies up or down.
const SHORTEST: f64 = 0.001;

/// Reason for a bot that flies up and down (docs/porting-followup.md, C-076).
pub(crate) const BEFORE_FLOORS: &str =
    "it turns around before a floor or a ceiling instead of waiting there";

/// Reason for a bot with little friction that pauses between up and down.
const DRIFTS: &str = "it goes on with its speed in its pauses between up and down, so they are a part of the times before them";

/// Tells whether a flying bot can turn around with the acceleration of its next direction.
fn turns(flight: Flight) -> bool {
    flight.up_acceleration > 0.0 && flight.down_acceleration > 0.0
}

/// Returns the steady deceleration that stops a speed as soon as an acceleration with a friction on top
/// (docs/porting-followup.md, C-100).
fn braking(speed: f64, acceleration: f64, friction: f64) -> f64 {
    let share = friction * speed / acceleration;
    if share.is_finite() && share > 0.0 {
        slowed(acceleration * share / share.ln_1p(), speed, acceleration)
    } else {
        acceleration
    }
}

/// Returns a deceleration that does not stop a speed sooner than in the shortest time.
fn slowed(deceleration: f64, speed: f64, acceleration: f64) -> f64 {
    deceleration.min(acceleration.max(speed / SHORTEST))
}

/// Returns a movement up and down that pauses at each turn until the bot has stopped, if it slows down faster than it
/// speeds up. In a pause, the game takes a speed to 0 but never past it, whether its frames are long or short
/// (docs/porting-followup.md, C-100).
fn rested(swing: Swing, flight: Flight, slows: [f64; 2]) -> Swing {
    let ways = [
        (flight.up_speed, slows[0], flight.down_acceleration),
        (flight.down_speed, slows[1], flight.up_acceleration),
    ];
    let stops = ways.into_iter().filter(|(_, slow, gain)| slow > gain);
    let rest = stops
        .map(|(speed, slow, _)| speed / slow)
        .fold(0.0, f64::max);
    let pause = Range {
        min: swing.pause.min.max(rest),
        max: swing.pause.max.max(rest),
    };
    let more = pause.mean() - swing.pause.mean();
    let less = |time: f64| (time - more).max(time.min(SHORTEST));
    let shorter = |time: Range| Range {
        min: less(time.min),
        max: less(time.max),
    };
    Swing {
        there: shorter(swing.there),
        back: shorter(swing.back),
        pause,
        ..swing
    }
}

/// Returns how fast a flying body slows down while it presses no key.
fn drag(speed: f64, movement: &Movement, flight: Flight) -> f64 {
    let friction = flight.stopping;
    friction.map_or(AIR_BRAKING * movement.air_friction, |friction| {
        Flight::deceleration_like(friction, speed)
    })
}

/// Tells whether a flying bot goes on with most of its speed in its pauses between up and down, because only friction
/// in the air slows it down.
fn drifts(swing: &Swing, movement: &Movement, flight: Flight) -> bool {
    let speed = f64::midpoint(flight.up_speed, flight.down_speed);
    let lost = drag(speed, movement, flight) * swing.pause.mean();
    swing.pause.max > 0.0 && turns(flight) && lost < speed / 2.0
}

/// Returns a flight whose highest speeds are not above those that the bot reaches within its longest ways up and down. Some
/// bots have such a high one in their file that only their acceleration limits them.
fn reached(flight: Flight, swing: &Swing) -> Flight {
    let least = |speed: f64, acceleration: f64, time: f64| {
        let most = acceleration * time;
        if most > 0.0 { speed.min(most) } else { speed }
    };
    Flight {
        up_speed: least(flight.up_speed, flight.up_acceleration, swing.there.max),
        down_speed: least(flight.down_speed, flight.down_acceleration, swing.back.max),
        ..flight
    }
}

/// Returns a movement up and down whose pauses are a part of the times before them.
fn joined(swing: &Swing) -> Swing {
    let with_pause = |time: Range| Range {
        min: time.min + swing.pause.min,
        max: time.max + swing.pause.max,
    };
    Swing {
        there: with_pause(swing.there),
        back: with_pause(swing.back),
        ..Swing::default()
    }
}

/// Returns the records of a bot for its flight, which count for all its movement profiles. It takes up
/// and down in turns (docs/porting-followup.md, C-075). Before it turns around, a flying bot of the
/// game first slows down. One that makes no pause does so with the acceleration of its next
/// direction, as in the source. It turns around in time before the floor and the ceiling of its room.
pub(crate) fn records(
    pattern: &Pattern,
    movement: &Movement,
    height: Option<f64>,
    reasons: &mut Vec<&'static str>,
) -> Vec<NamedValue> {
    let (Some(flight), Some(swing)) = (movement.flight, pattern.upward) else {
        return Vec::new();
    };
    let drifts = drifts(&swing, movement, flight);
    reasons.extend(drifts.then_some(DRIFTS));
    let swing = if drifts { joined(&swing) } else { swing };
    let flight = reached(flight, &swing);
    let stops = swing.pause.max > 0.0;
    let slows = if stops && turns(flight) {
        [flight.up_speed, flight.down_speed]
            .map(|speed| slowed(drag(speed, movement, flight), speed, 0.0))
    } else if stops {
        [movement.braking_deceleration; 2]
    } else {
        [
            braking(flight.up_speed, flight.down_acceleration, flight.turning),
            braking(flight.down_speed, flight.up_acceleration, flight.turning),
        ]
    };
    let swing = if turns(flight) {
        rested(swing, flight, slows)
    } else {
        swing
    };
    let ways = [
        Way {
            speed: flight.up_speed,
            acceleration: flight.up_acceleration,
            deceleration: slows[0],
        },
        Way {
            speed: flight.down_speed,
            acceleration: flight.down_acceleration,
            deceleration: slows[1],
        },
    ];
    let own = fit(ways, height);
    reasons.extend((own != ways).then_some(SLOWER));
    let [up, down] = weights(pattern.upward, pattern.first.upward);
    let mut records = vec![
        ("Fly System", text("V2 (LMP)")),
        ("FlyAvoidRepeatingDodgeDirections", Value::Bool(true)),
        ("FlyUpWeight", number(up)),
        ("FlyDownWeight", number(down)),
        ("FlyUpMinTime", number(swing.there.min)),
        ("FlyUpMaxTime", number(swing.there.max)),
        ("FlyDownMinTime", number(swing.back.min)),
        ("FlyDownMaxTime", number(swing.back.max)),
        ("FlyUpSpeed", number(own[0].speed)),
        ("FlyDownSpeed", number(own[1].speed)),
        ("FlyUpAcceleration", number(flight.up_acceleration)),
        ("FlyDownAcceleration", number(flight.down_acceleration)),
        ("FlyUpDeceleration", number(slows[0])),
        ("FlyDownDeceleration", number(slows[1])),
        ("FlySpeedScaledAccelerationDeceleration", Value::Bool(true)),
    ];
    records.extend(floors::records(own, height));
    if swing.pause.max > 0.0 {
        records.extend([
            ("FlyPauseSwap", Value::Bool(true)),
            ("FlyPauseTimeMin", number(swing.pause.min)),
            ("FlyPauseTimeMax", number(swing.pause.max)),
        ]);
    }
    records
}
