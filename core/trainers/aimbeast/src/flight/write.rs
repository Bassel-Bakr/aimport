//! Writes how a bot flies up and down.

use crate::common::profiles::weights;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use crate::file::parts::text;
use crate::flight::floors;
use crate::flight::floors::SLOWER;
use crate::flight::floors::Way;
use crate::flight::floors::fit;
use contracts::model::profiles::Flight;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Range;
use contracts::model::profiles::Swing;

/// How many cm/s² a flying body loses for each part of friction in the air while it presses no key.
const AIR_BRAKING: f64 = 1000.0;

/// Reason for a bot that flies up and down (docs/porting-followup.md, C-076).
pub(crate) const BEFORE_FLOORS: &str =
    "it turns around before a floor or a ceiling instead of waiting there";

/// Reason for a bot with little friction that pauses between up and down.
const DRIFTS: &str = "it goes on with its speed in its pauses between up and down, so they are a part of the times before them";

/// Tells whether a flying bot can turn around with the acceleration of its next direction.
fn turns(flight: Flight) -> bool {
    flight.up_acceleration > 0.0 && flight.down_acceleration > 0.0
}

/// Tells whether a flying bot goes on with most of its speed in its pauses between up and down, because only friction
/// in the air slows it down.
fn drifts(swing: &Swing, movement: &Movement, flight: Flight) -> bool {
    let lost = AIR_BRAKING * movement.air_friction * swing.pause.mean();
    let speed = f64::midpoint(flight.up_speed, flight.down_speed);
    swing.pause.max > 0.0 && turns(flight) && lost < speed / 2.0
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
        pause: Range::default(),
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
    let stops = swing.pause.max > 0.0;
    let slows = if stops {
        let friction = AIR_BRAKING * movement.air_friction;
        let usual = movement.braking_deceleration;
        [if turns(flight) { friction } else { usual }; 2]
    } else {
        [flight.down_acceleration, flight.up_acceleration]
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
    if stops {
        records.extend([
            ("FlyPauseSwap", Value::Bool(true)),
            ("FlyPauseTimeMin", number(swing.pause.min)),
            ("FlyPauseTimeMax", number(swing.pause.max)),
        ]);
    }
    records
}
