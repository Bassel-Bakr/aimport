//! Writes the movement of characters, and that of bots as dodge profiles (docs/kovaaks-sce-format.md,
//! sections 4.4 and 4.5).

#[cfg(test)]
mod tests;

use crate::file::sections::{Pair, Sections, show};
use crate::file::templates::DODGE;
use crate::file::text::{SHORTEST_DELAY, format_number};
use contracts::report::Report;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{
    Change, Crouching, First, Half, Held, Jumps, Movement, Pattern, Range, Reaction, Swing,
    WallTurn,
};

/// Seconds of fuel, and of new fuel in each second, that never runs out.
const ENDLESS: f64 = 999.0;

/// Lowest limit for the speed of falling that is written, because 0 means none.
const SLOWEST_FALL: f64 = 0.001;

/// Smallest way ahead for each part sideways that is written, because 0 means 1.
const SMALLEST_PART: f64 = 0.01;

/// Largest difference between two times that count as the same, as a share of the
/// longest one.
const NEAR: f64 = 0.01;

/// Shortest time in seconds in which a bot ignores hits after a reaction, as files have it. With
/// 0, it would ignore them forever.
const SHORTEST_COOLDOWN: f64 = 0.01;

/// Settings of a pattern that follows the path of the spawn point, and turns to the next waypoint at
/// once.
const FOLLOWS: [(&str, &str); 2] = [
    ("WaypointLogic", "FollowAimAtWaypoint"),
    ("WaypointTurnRate", "100000.0"),
];

/// Reason for a bot that follows the movement of the player until a hit.
const NO_FOLLOWER: &str =
    "hits do not change its direction, because it does not follow the player's movement here";

/// Returns the settings for how a character moves, and how far it does ahead or back for
/// each part sideways.
pub(crate) fn character(movement: &Movement, forward_part: f64) -> Vec<Pair> {
    let braking = movement.braking_deceleration;
    let numbers = [
        ("MaxSpeed", movement.speed),
        ("StrafeSpeedMult", movement.directions.sideways),
        ("BackSpeedMult", movement.directions.back),
        ("ForwardSpeedBias", forward_part.max(SMALLEST_PART)),
        ("MaxCrouchSpeed", movement.crouch_speed),
        ("Acceleration", movement.acceleration),
        ("CrouchingAcceleration", movement.acceleration),
        ("Friction", movement.friction),
        ("BrakingFrictionFactor", movement.braking_friction),
        ("BrakingDeceleration", braking),
        ("AirControl", movement.air_control),
        ("AerialFriction", movement.air_friction),
        ("Gravity", movement.gravity),
        ("JumpVelocityMin", movement.jump_speed),
        ("JumpVelocityMax", movement.jump_speed),
        ("StepUpHeight", movement.step_height),
    ];
    let mut pairs = numbers
        .map(|(key, value)| (key, format_number(value)))
        .to_vec();
    pairs.push(("CanPogoJump", movement.keeps_jumping.to_string()));
    pairs.push(("BounceOffWalls", movement.bounces.to_string()));
    if let Some(air) = movement.air_jumps {
        pairs.push(("AirJumpCount", air.count.to_string()));
        pairs.push(("AirJumpVelocity", format_number(air.speed)));
    }
    if let Some(speed) = movement.fall_speed {
        let speed = format_number(speed.max(SLOWEST_FALL));
        pairs.push(("TerminalVelocity", speed));
    }
    if let Some(flight) = movement.flight {
        pairs.extend([
            ("IsFlyer", true.to_string()),
            ("FlightVelocityUp", format_number(flight.up_speed)),
            ("FlightVelocityDown", format_number(flight.down_speed)),
            ("FlightAccelUp", format_number(flight.up_acceleration)),
            ("FlightAccelDown", format_number(flight.down_acceleration)),
        ]);
    }
    if let Some(jetpack) = movement.jetpack {
        pairs.extend([
            ("HasJetpack", true.to_string()),
            ("JetpackThrust", format_number(jetpack.acceleration)),
            ("JetpackMaxZVelocity", format_number(jetpack.speed)),
            (
                "JetpackAirControlWithThrust",
                format_number(jetpack.air_control),
            ),
            ("JetpackActivationDelay", format_number(SHORTEST_DELAY)),
            ("JetpackFullFuelTime", format_number(ENDLESS)),
            ("JetpackFuelIncPerSec", format_number(ENDLESS)),
            ("JetpackFuelRegensInAir", true.to_string()),
        ]);
    }
    pairs
}

/// Writes the patterns of a bot, which follows the path of its spawn point if it has one, and
/// returns their names.
pub(crate) fn write(
    patterns: &[Sourced<Pattern>],
    follows: bool,
    sections: &mut Sections,
    report: &mut Report,
) -> Vec<String> {
    let names = patterns.iter().map(|pattern| {
        let mut reasons = Vec::new();
        let mut pairs = dodge(&pattern.value, &mut reasons);
        if follows {
            pairs.extend(FOLLOWS.map(|(key, value)| (key, value.to_owned())));
        }
        let name = sections.add(&DODGE, &pattern.value.name, pairs);
        report.add_value(pattern, Some(show(&DODGE, &name)), &reasons);
        name
    });
    names.collect()
}

/// Returns the settings of a pattern that differ from the template.
fn dodge(pattern: &Pattern, reasons: &mut Vec<&'static str>) -> Vec<Pair> {
    let mut pairs = vec![
        ("ToggleLeftRight", pattern.sideways.is_some().to_string()),
        ("ToggleForwardBack", pattern.forward.is_some().to_string()),
    ];
    if let Some(swing) = &pattern.sideways {
        let times = ["MinLRTimeChange", "MaxLRTimeChange"];
        let factors = ["LeftStrafeTimeMult", "RightStrafeTimeMult"];
        pairs.extend(changes(swing, times, factors, reasons));
        let pauses = ["StrafeSwapMinPause", "StrafeSwapMaxPause"];
        pairs.extend(range(pauses, swing.pause));
    }
    if let Some(swing) = &pattern.forward {
        let times = ["MinFBTimeChange", "MaxFBTimeChange"];
        let factors = ["ForwardTimeMult", "BackTimeMult"];
        pairs.extend(changes(swing, times, factors, reasons));
        if swing.pause.max > 0.0 {
            reasons.push("KovaaKs has no pause between the movement ahead and back");
        }
    }
    let jumps = pattern.jumps.map(|it| (it.interval, it.held));
    let keys = jumps.or(pattern.crouching.map(|it| (it.interval, it.held)));
    if let Some(swing) = pattern.upward.or(keys.and_then(turns)) {
        pairs.extend(upward(&swing, reasons));
    }
    if let Some(Crouching {
        interval,
        held: Held::ByChance(chance),
        ..
    }) = pattern.crouching
    {
        let keys = ["CrouchOnGroundFrequency", "CrouchInAirFrequency"];
        pairs.extend(keys.map(|key| (key, format_number(chance))));
        pairs.extend(range(["MinCrouchTime", "MaxCrouchTime"], interval));
    }
    if let Some(Jumps {
        interval,
        held: Held::ByChance(chance),
    }) = pattern.jumps
    {
        pairs.push(("JumpFrequency", format_number(chance)));
        pairs.extend(range(["MinJumpTime", "MaxJumpTime"], interval));
    }
    if let Some(distance) = pattern.distance {
        pairs.extend(range(["MinTargetDistance", "MaxTargetDistance"], distance));
    }
    if let Some(time) = pattern.time {
        pairs.extend(range(
            ["MinProfileChangeTime", "MaxProfileChangeTime"],
            time,
        ));
    }
    pairs.extend(at_walls(pattern.walls));
    if let Some(reaction) = pattern.reaction {
        pairs.extend(at_hits(reaction, reasons));
    }
    let First {
        sideways, forward, ..
    } = pattern.first;
    let starts = [
        (
            sideways,
            ["Left", "Right"],
            "InitialRightMovementState",
            "InitialLeftRightStrafeResetBehavior",
        ),
        (
            forward,
            ["Forward", "Back"],
            "InitialForwardMovementState",
            "InitialForwardBackStrafeResetBehavior",
        ),
    ];
    for (start, [there, back], direction, reset) in starts {
        if let Some(start) = start {
            let name = match start.half {
                Half::There => there,
                Half::Back => back,
            };
            pairs.push((direction, name.to_owned()));
        }
        if pattern.turns || start.is_some_and(|start| start.returns) {
            pairs.push((reset, "EverySpawn".to_owned()));
        }
    }
    pairs
}

/// Returns the settings for what a bot does at a wall. One that turns around before the wall does it at
/// once when it touches the wall, because it is already late then.
fn at_walls(walls: Option<WallTurn>) -> Vec<Pair> {
    let speed = walls.and_then(|walls| walls.speed);
    let is_touch = walls.is_some() && speed.is_none();
    let late = walls.filter(|walls| walls.gap == 0.0);
    let delay = late.map(|walls| walls.delay).unwrap_or_default();
    let mut pairs = vec![
        (
            "BlockedMovementPercent",
            format_number(speed.unwrap_or(0.0)),
        ),
        ("CounterStrafeOnCollision", is_touch.to_string()),
    ];
    let times = ["BlockedMovementReactionMin", "BlockedMovementReactionMax"];
    pairs.extend(range(times, delay));
    pairs
}

/// Returns the settings for how a bot reacts to hits. A change of the profile is a kind of change
/// of the direction.
fn at_hits(reaction: Reaction, reasons: &mut Vec<&'static str>) -> Vec<Pair> {
    let switches: &[&str] = match reaction.change {
        Change::Sideways => &["DamageReactionChangesDirection"],
        Change::Forward => &["DamageReactionChangesFB"],
        Change::Pattern => &[
            "DamageReactionChangesDirection",
            "DamageReactionTriggersProfileChange",
        ],
        Change::Unfollow => {
            reasons.push(NO_FOLLOWER);
            return Vec::new();
        }
    };
    let mut pairs: Vec<_> = switches
        .iter()
        .map(|key| (*key, true.to_string()))
        .collect();
    let cooldown = reaction.cooldown.max(SHORTEST_COOLDOWN);
    let numbers = [
        ("DamageReactionChanceToIgnore", 1.0 - reaction.chance),
        ("DamageReactionCooldown", cooldown),
        ("DamageReactionThreshold", reaction.damage),
        ("DamageReactionResetTimer", reaction.memory),
    ];
    pairs.extend(numbers.map(|(key, number)| (key, format_number(number))));
    let delays = ["DamageReactionMinimumDelay", "DamageReactionMaximumDelay"];
    pairs.extend(range(delays, reaction.delay));
    pairs
}

/// Returns the times of a bot that holds its keys for jumping and crouching in turns.
fn turns((interval, held): (Range, Held)) -> Option<Swing> {
    match held {
        Held::ByChance(_) => None,
        Held::InTurns { pause } => Some(Swing {
            there: interval,
            back: interval,
            pause,
        }),
    }
}

/// Returns the settings for flying up and down in turn, or for jumping and crouching.
fn upward(swing: &Swing, reasons: &mut Vec<&'static str>) -> Vec<Pair> {
    if swing.there != swing.back {
        reasons.push("it flies up as long as down, because KovaaKs has one time for both");
    }
    let time = Range::new(
        f64::midpoint(swing.there.min, swing.back.min),
        f64::midpoint(swing.there.max, swing.back.max),
    );
    let mut pairs = vec![("AlterateJumpCrouchInput", true.to_string())];
    pairs.extend(range(["ToggleUpDownMinTime", "ToggleUpDownMaxTime"], time));
    let pauses = ["UpDownSwapPauseMinTime", "UpDownSwapPauseMaxTime"];
    pairs.extend(range(pauses, swing.pause));
    pairs
}

/// Returns the settings for the ends of a range.
fn range([min, max]: [&'static str; 2], range: Range) -> [Pair; 2] {
    [
        (min, format_number(range.min)),
        (max, format_number(range.max)),
    ]
}

/// Returns the settings for the times in two directions: those of the longer one
/// and a factor for each.
fn changes(
    swing: &Swing,
    times: [&'static str; 2],
    factors: [&'static str; 2],
    reasons: &mut Vec<&'static str>,
) -> Vec<Pair> {
    let both = [swing.there, swing.back];
    let longest = both[usize::from(both[0].mean() < both[1].mean())];
    let mut pairs = range(times, longest).to_vec();
    for (key, time) in factors.into_iter().zip(both) {
        let factor = if longest.mean() > 0.0 {
            time.mean() / longest.mean()
        } else {
            1.0
        };
        let kept = longest.times(factor);
        let step = (kept.min - time.min).abs().max((kept.max - time.max).abs());
        if step > NEAR * longest.max {
            reasons.push("KovaaKs has the same spread of times for both directions");
        }
        pairs.push((key, format_number(factor)));
    }
    pairs
}
