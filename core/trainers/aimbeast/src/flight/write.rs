//! Writes how a bot flies up and down.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::events::write::NewEvent;
use crate::common::profiles::weights;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, text};
use crate::flight::floors;
use crate::flight::floors::{SLOWER, Way, fit};
use contracts::scenario::profiles::{Flight, Half, Movement, Pattern, Range, Start, Swing};
use geometry::maths::Maths;

/// Reason for a bot that flies up and down (docs/porting-followup.md, C-076).
pub(crate) const BEFORE_FLOORS: &str =
    "it turns around before a floor or a ceiling instead of waiting there";

/// Reason for a bot with little friction that pauses between up and down.
const DRIFTS: &str = "it goes on with its speed in its pauses between up and down, so they are a part of the times before them";

/// Reason for a bot that gravity pulls down in its pauses between up and down.
const SINKS: &str = "gravity does not make it sink in its pauses between up and down";

/// Reason for a bot that never holds its key for flying down.
const FALLS: &str =
    "gravity makes the speed of its flight down, because it only holds its key for up";

/// Reason for such a bot without gravity.
const RISES: &str = "it only holds its key for up, so each way down is a rest, and it climbs until a ceiling stops it";

/// Tells whether a flying bot can turn around with the acceleration of its next direction.
fn turns(flight: Flight) -> bool {
    flight.up_acceleration > 0.0 && flight.down_acceleration > 0.0
}

/// Returns the steady deceleration that stops a speed as soon as an acceleration with a friction on top
/// (docs/porting-followup.md, C-100).
fn braking(speed: f64, acceleration: f64, friction: f64) -> f64 {
    let share = friction * speed / acceleration;
    if share.is_finite() && share > 0.0 {
        slowed(
            acceleration * share / share.logarithm_with_one(),
            speed,
            acceleration,
        )
    } else {
        acceleration
    }
}

/// Returns a deceleration that does not stop a speed sooner than in the shortest time.
fn slowed(deceleration: f64, speed: f64, acceleration: f64) -> f64 {
    deceleration.min(acceleration.max(speed / AIMBEAST.flight_write.shortest))
}

/// Returns a movement up and down that pauses at each turn until the bot has stopped, if it slows down much faster than it
/// speeds up. In a pause, the game takes a speed to 0 but never past it, whether its frames are long or short
/// (docs/porting-followup.md, C-100). Nothing holds a bot in a pause below a sloped ceiling, so all others have none (C-076).
fn rested(swing: Swing, flight: Flight, slows: [f64; 2]) -> Swing {
    let ways = [
        (flight.up_speed, slows[0], flight.down_acceleration),
        (flight.down_speed, slows[1], flight.up_acceleration),
    ];
    let numbers = &AIMBEAST.flight_write;
    let jumps =
        |(speed, slow, gain)| (slow - gain) * numbers.long_frame > numbers.most_jump * speed;
    if !ways.into_iter().any(jumps) {
        return swing;
    }
    let stops = ways.into_iter().filter(|(_, slow, gain)| slow > gain);
    let rest = stops
        .map(|(speed, slow, _)| speed / slow)
        .fold(0.0, f64::max);
    let pause = Range {
        min: swing.pause.min.max(rest),
        max: swing.pause.max.max(rest),
    };
    let more = pause.mean() - swing.pause.mean();
    let less = |time: f64| (time - more).max(time.min(AIMBEAST.flight_write.shortest));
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
    friction.map_or(
        AIMBEAST.flight_write.air_braking * movement.air_friction,
        |friction| Flight::deceleration_like(friction, speed),
    )
}

/// Returns how fast a flying bot slows down in a pause after its way up and after its way down. Gravity stops it on its way
/// up. On its way down, only friction can, or what makes it turn around if there is less than gravity
/// (docs/porting-followup.md, C-100).
fn pauses(movement: &Movement, flight: Flight) -> [f64; 2] {
    let [up, down] =
        [flight.up_speed, flight.down_speed].map(|speed| drag(speed, movement, flight));
    let down = if down > flight.pull {
        down - flight.pull
    } else {
        brakes(flight, false)[1]
    };
    [
        slowed(up + flight.pull, flight.up_speed, 0.0),
        slowed(down, flight.down_speed, 0.0),
    ]
}

/// Tells whether a flying bot goes on with most of the speed that it reaches in its pauses between up and down, because only friction
/// in the air slows it down. What gravity changes in a pause has to be less than what a stop would, which is wrong for each
/// way down. Both limits are choices of the conversion, not rules of a game (docs/porting-followup.md, C-100).
fn drifts(swing: &Swing, movement: &Movement, flight: Flight) -> bool {
    let speed = f64::midpoint(flight.up_speed, flight.down_speed);
    let pause = swing.pause.mean();
    let kept = 1.0 - drag(speed, movement, flight) * pause / speed;
    let is_slow = kept > AIMBEAST.flight_write.drifting;
    swing.pause.max > 0.0 && turns(flight) && is_slow && flight.pull * pause / 2.0 < speed
}

/// A way up or down in turns with another one.
#[derive(Debug, Clone, Copy)]
struct Turn {
    /// How fast the bot gains speed.
    gain: f64,
    /// How fast it slows down at the end of it.
    slow: f64,
    /// How long it goes on.
    time: Range,
}

impl Turn {
    /// Returns the highest speed that the bot reaches on this way. If it begins with the speed of the last one, it first has
    /// to brake that, so the longest way after the shortest one is the fastest (docs/porting-followup.md, C-076).
    fn fastest(self, last: Self) -> f64 {
        let from_rest = self.gain * self.time.max;
        let left = 1.0 - self.gain * last.gain / (self.slow * last.slow);
        let fastest = self.gain * (self.time.max - last.gain * last.time.min / last.slow) / left;
        let before = last.gain * (last.time.min - fastest / self.slow);
        if left > 0.0 && before > 0.0 {
            fastest.min(from_rest)
        } else {
            from_rest
        }
    }
}

/// Returns how fast a bot slows down before it turns around without a pause. Only gravity brakes the way up of one that falls then.
fn brakes(flight: Flight, falls: bool) -> [f64; 2] {
    let turning = if falls { 0.0 } else { flight.turning };
    [
        braking(flight.up_speed, flight.down_acceleration, turning),
        braking(flight.down_speed, flight.up_acceleration, flight.turning),
    ]
}

/// Returns a flight whose highest speeds are not above those that the bot reaches on its ways up and down. Some bots have
/// such a high one in their file that only their acceleration limits them.
fn reached(flight: Flight, swing: &Swing, falls: bool) -> Flight {
    let least = |speed: f64, most: f64| if most > 0.0 { speed.min(most) } else { speed };
    let up = Turn {
        gain: flight.up_acceleration,
        slow: f64::INFINITY,
        time: swing.there,
    };
    let down = Turn {
        gain: flight.down_acceleration,
        slow: f64::INFINITY,
        time: swing.back,
    };
    let limited = |[up, down]: [Turn; 2]| Flight {
        up_speed: least(flight.up_speed, up.fastest(down)),
        down_speed: least(flight.down_speed, down.fastest(up)),
        ..flight
    };
    let from_rest = limited([up, down]);
    if swing.pause.max > 0.0 || !turns(flight) {
        return from_rest;
    }
    let slows = brakes(from_rest, falls);
    limited([
        Turn {
            slow: slows[0],
            ..up
        },
        Turn {
            slow: slows[1],
            ..down
        },
    ])
}

/// Returns a flight whose ways down are its falls, if nothing but gravity leads it down: because its key for down does nothing, or because it never holds that. Without gravity, they are
/// rests, for which it stops within a frame.
fn with_fall(flight: Flight, falls: bool) -> Flight {
    if falls && flight.pull <= 0.0 {
        return Flight {
            down_speed: 0.0,
            down_acceleration: flight.up_speed / AIMBEAST.common_engine.frame,
            ..flight
        };
    }
    if flight.down_speed > 0.0 && !falls || flight.pull <= 0.0 {
        return flight;
    }
    Flight {
        down_speed: f64::INFINITY,
        down_acceleration: flight.pull,
        ..flight
    }
}

/// Returns how long the first way of a flight lasts that begins with some half, if it is shorter than later ones.
fn first_time(swing: Swing, half: Half) -> Option<f64> {
    let whole = match half {
        Half::There => swing.there,
        Half::Back => swing.back,
    };
    let first = swing.first.filter(|first| first.max < whole.min)?;
    Some(first.mean())
}

/// Tells whether an event leads a bot over its first way up or down.
pub(crate) fn begins_shorter(pattern: &Pattern) -> bool {
    let first = pattern.upward.zip(pattern.first.upward);
    first.is_some_and(|(swing, start)| first_time(swing, start.half).is_some())
}

/// Returns the event that leads a bot over its first way up or down, if that is shorter than later ones. It flies as far as that way is long from rest. Then the game chooses the other
/// direction for its whole time (`Force Fly Up/Down V2` and `UpdateNextMovementUD` in `AB_M_BOT`, 102834 and 23998). A change of the movement profile does nothing to a flight.
fn shorter(swing: Swing, half: Half, [up, down]: [Way; 2]) -> Option<NewEvent> {
    let (way, sign) = match half {
        Half::There => (up, 1.0),
        Half::Back => (down, -1.0),
    };
    let time = first_time(swing, half)?;
    let gains = (way.speed / way.acceleration).min(time);
    let length = way.acceleration * gains * (time - gains / 2.0);
    Some(NewEvent {
        names: ["ON SPAWN", "FLY UP/DOWN"],
        chance: 1.0,
        power: Some(Range::new(sign * length, sign * length)),
        interval: None,
    })
}

/// Returns the records for how fast a bot speeds up and slows down on its ways up and down. If an event sends it down, they are rates for the share of its speed instead, which come out the same. Otherwise the game would
/// never count how far it has flown down, because it asks whether an acceleration is below 0 that never is (`AB_M_BOT` 78812, `Update Fly V2 Acceleration` 874 and 1953 to 2241).
fn rates(ways: [Way; 2], is_sent_down: bool) -> Vec<NamedValue> {
    let names = [
        ["FlyUpAcceleration", "FlyUpDeceleration"],
        ["FlyDownAcceleration", "FlyDownDeceleration"],
    ];
    let each = names.into_iter().zip(ways).flat_map(|(names, way)| {
        let share = if is_sent_down {
            AIMBEAST.flight_read.speed_of_whole / way.speed
        } else {
            1.0
        };
        let values = [way.acceleration, way.deceleration].map(|rate| number(rate * share));
        names.into_iter().zip(values)
    });
    let is_scaled = Value::Bool(!is_sent_down);
    each.chain([("FlySpeedScaledAccelerationDeceleration", is_scaled)])
        .collect()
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
/// direction, as in the source. It turns around in time before the floor and the ceiling of its room, unless it never gets there. Its first direction is only
/// the same in each life if it is known.
pub(crate) fn records(
    pattern: &Pattern,
    movement: &Movement,
    known: Option<Start>,
    (height, is_free): (Option<f64>, bool),
    events: &mut Vec<NewEvent>,
    reasons: &mut Vec<&'static str>,
) -> Vec<NamedValue> {
    let (Some(flight), Some(swing)) = (movement.flight, pattern.upward) else {
        return Vec::new();
    };
    let falls = pattern.falls();
    reasons.extend(falls.then_some(if flight.pull > 0.0 { FALLS } else { RISES }));
    let drifts = drifts(&swing, movement, reached(flight, &swing, falls));
    reasons.extend(drifts.then_some(DRIFTS));
    let swing = if drifts { joined(&swing) } else { swing };
    let flight = reached(with_fall(flight, falls), &swing, falls);
    let stops = swing.pause.max > 0.0;
    let sinks = stops && flight.pull > 0.0;
    reasons.extend(sinks.then_some(SINKS));
    let slows = if stops && (turns(flight) || flight.pull > 0.0) {
        pauses(movement, flight)
    } else if stops {
        [movement.braking_deceleration; 2]
    } else {
        brakes(flight, falls)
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
    let height = height.filter(|_| !is_free);
    let own = fit(ways, height);
    reasons.extend((own != ways).then_some(SLOWER));
    let start = pattern.first.upward.map(|start| start.half);
    let begun = start.and_then(|half| shorter(pattern.upward?, half, own));
    let is_begun = begun.is_some();
    let is_sent_down = is_begun && start == Some(Half::Back);
    events.extend(begun);
    let [up, down] = match pattern.upward {
        Some(own) if falls => [own.there, own.back].map(Range::mean),
        own => weights(own, known.or(pattern.first.upward.filter(|_| is_begun))),
    };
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
        (
            "FlyNormalizeMovementSpeed",
            Value::Bool(flight.resting.is_some()),
        ),
    ];
    records.extend(rates(own, is_sent_down));
    records.extend(if is_free {
        floors::blind()
    } else {
        floors::records(own, height)
    });
    records.extend(is_begun.then(|| ("MinimumDistanceThreshold", number(0.0))));
    if swing.pause.max > 0.0 {
        records.extend([
            ("FlyPauseSwap", Value::Bool(true)),
            ("FlyPauseTimeMin", number(swing.pause.min)),
            ("FlyPauseTimeMax", number(swing.pause.max)),
        ]);
    }
    records
}
