//! Writes how a bot moves: a `.lmp` file for each movement profile, and the
//! records of the bot that all its profiles share. It also reads them.

use std::error::Error;

use super::format::Value;
use super::parts::{NamedValue, Parts, number, text};
use super::presets::MOVEMENT_RECORDS;
use super::schema::MOVEMENT;
use crate::model::Sourced;
use crate::model::profiles::{Bot, Jetpack, Jumps, Movement, Pattern, Range, weighted_mean};
use crate::report::Report;

mod read;

pub(super) use read::read;

/// Shortest time in seconds between two decisions to jump that a known file has.
const SHORTEST_JUMP: f64 = 0.05;

/// Time in seconds after which a bot that left its distance decides again.
const NOTICE: f64 = 0.1;

/// Reason for a bot whose movement profiles differ in what they share.
const ALIKE: &str = "flight, pauses, distance and turns at walls are the same for all its \
                     movement profiles";

/// Reason for a bot whose speed depends on the direction.
const ONE_SPEED: &str =
    "an Aimbeast bot is equally fast in every direction, so some directions get another speed";

/// Records of a bot for the name and the weight of each movement profile.
const PROFILES: [[&str; 2]; 10] = [
    ["MovementProfile01", "MovementProfileWeight01"],
    ["MovementProfile02", "MovementProfileWeight02"],
    ["MovementProfile03", "MovementProfileWeight03"],
    ["MovementProfile04", "MovementProfileWeight04"],
    ["MovementProfile05", "MovementProfileWeight05"],
    ["MovementProfile06", "MovementProfileWeight06"],
    ["MovementProfile07", "MovementProfileWeight07"],
    ["MovementProfile08", "MovementProfileWeight08"],
    ["MovementProfile09", "MovementProfileWeight09"],
    ["MovementProfile10", "MovementProfileWeight10"],
];

/// Writes the movement profiles of a bot, and returns the records of the bot for
/// its movement and its speed. One without profiles stays where it is. The start is
/// how far from a player who does not move it appears, if that is known.
pub(super) fn write(
    bot: &Bot,
    start: Option<Range>,
    parts: &mut Parts,
    report: &mut Report,
    reasons: &mut Vec<&'static str>,
) -> Result<Vec<NamedValue>, Box<dyn Error>> {
    let patterns = most_common(&bot.patterns, report);
    let main = patterns.iter().copied().reduce(heavier);
    let movement = &bot.character.movement;
    let Some(main) = main.map(|pattern| &pattern.value) else {
        return Ok(vec![("MovementSpeed", number(movement.speed))]);
    };
    let speed = only_speed(&patterns, movement, reasons);
    let mut records = shared_records(main, movement, reasons);
    if let Some(distance) = main.distance {
        records.extend(distance_records(
            main, distance, movement, speed, start, reasons,
        ));
    }
    let share = |pattern: &Pattern| {
        let pause = pattern.sideways.map(|swing| swing.pause);
        let jumps = pattern.jumps.filter(|_| movement.jetpack.is_some());
        let turns = pattern.wall_delay.is_some();
        (pattern.upward, pattern.distance, pause, jumps, turns)
    };
    if patterns
        .iter()
        .any(|other| share(&other.value) != share(main))
    {
        reasons.push(ALIKE);
    }
    for (pattern, [profile, weight]) in patterns.iter().zip(PROFILES) {
        let changes = pattern_records(&pattern.value, movement);
        let name = parts.add(&MOVEMENT, &pattern.value.name, &MOVEMENT_RECORDS, changes)?;
        let target = format!("{name}.{}", MOVEMENT.extension);
        let mut reasons = vec!["Aimbeast may choose directions and pauses in another way"];
        if pattern.value.wall_delay.is_some() {
            reasons.push("it turns around shortly before a wall in Aimbeast, not at the wall");
        }
        report.add_value(pattern, Some(target), &reasons);
        records.push((profile, text(&name)));
        records.push((weight, number(pattern.value.weight)));
    }
    let several = patterns.len() > 1;
    if patterns.iter().any(|other| other.value.turns != main.turns) {
        reasons.push("it turns around at every change of its movement profile or at none");
    }
    let looks = main.wall_delay.is_some() || main.distance.is_some();
    if main.wall_delay.is_none() && main.distance.is_some() {
        reasons.push("it also turns around before a wall, like every Aimbeast bot with a distance");
    }
    let in_order = several && bot.patterns_in_order;
    records.extend([
        ("MovementSpeed", number(speed)),
        (
            "ForwardAngleMultiplier",
            number(movement.directions.ahead_part),
        ),
        ("BackAngleMultiplier", number(movement.directions.back_part)),
        ("EnableBotMovement?", Value::Bool(true)),
        ("MovementProfilesCount", number(patterns.len() as f64)),
        ("SwapMovementProfiles?", Value::Bool(several)),
        ("CycleMovementProfiles?", Value::Bool(in_order)),
        (
            "RandomizeProfileOnSpawn?",
            Value::Bool(several && !in_order),
        ),
        ("FinishDodgeBeforeSwap?", Value::Bool(!main.turns)),
        ("DisableWallDetection?", Value::Bool(!looks)),
        ("SwapProfileTimeMin", number(bot.pattern_time.min)),
        ("SwapProfileTimeMax", number(bot.pattern_time.max)),
    ]);
    Ok(records)
}

/// Returns the jetpack of a bot, if its most common movement profile uses it.
pub(super) fn used_jetpack(bot: &Bot) -> Option<Jetpack> {
    let main = bot.patterns.iter().reduce(heavier)?;
    main.value.jumps.and(bot.character.movement.jetpack)
}

/// Returns the movement profile that a bot uses more often, or the first one.
fn heavier<'a>(one: &'a Sourced<Pattern>, other: &'a Sourced<Pattern>) -> &'a Sourced<Pattern> {
    if other.value.weight > one.value.weight {
        other
    } else {
        one
    }
}

/// Returns the most common movement profiles in their order, as many as a bot
/// can have.
fn most_common<'a>(
    patterns: &'a [Sourced<Pattern>],
    report: &mut Report,
) -> Vec<&'a Sourced<Pattern>> {
    let mut patterns: Vec<_> = patterns.iter().enumerate().collect();
    patterns.sort_by(|(_, one), (_, other)| other.value.weight.total_cmp(&one.value.weight));
    let left_out = patterns.split_off(patterns.len().min(PROFILES.len()));
    for (_, pattern) in left_out {
        let reason = "an Aimbeast bot has at most 10 movement profiles";
        report.add_value(pattern, None, &[reason]);
    }
    patterns.sort_by_key(|(index, _)| *index);
    patterns.into_iter().map(|(_, pattern)| pattern).collect()
}

/// Returns the only speed that a bot has in the game: the mean of those in the
/// directions that it takes, by how long it does.
fn only_speed(
    patterns: &[&Sourced<Pattern>],
    movement: &Movement,
    reasons: &mut Vec<&'static str>,
) -> f64 {
    let speeds = patterns.iter();
    let speeds: Vec<_> = speeds
        .flat_map(|pattern| speeds_in_use(&pattern.value, movement))
        .collect();
    if speeds.iter().any(|(speed, _)| *speed != speeds[0].0) {
        reasons.push(ONE_SPEED);
    }
    weighted_mean(&speeds).unwrap_or(movement.speed)
}

/// Returns the speed in each direction that a bot takes, with how often it does.
fn speeds_in_use(
    pattern: &Pattern,
    movement: &Movement,
) -> impl Iterator<Item = (f64, f64)> + use<> {
    let is_diagonal = pattern.sideways.is_some();
    let [level, ahead, back] = pattern.shares();
    let speed = movement.speed;
    let weight = pattern.weight;
    [
        (
            speed * movement.directions.sideways,
            level.filter(|_| is_diagonal),
        ),
        (speed, ahead),
        (speed * back_factor(movement, is_diagonal), back),
    ]
    .into_iter()
    .filter_map(move |(speed, share)| Some((speed, weight * share?)))
}

/// Returns the factor of the speed of a bot that moves back, and may move sideways at
/// the same time.
fn back_factor(movement: &Movement, is_diagonal: bool) -> f64 {
    if is_diagonal {
        movement.directions.back_sideways
    } else {
        movement.directions.back
    }
}

/// Returns the records of a bot that count for all its movement profiles.
fn shared_records(
    pattern: &Pattern,
    movement: &Movement,
    reasons: &mut Vec<&'static str>,
) -> Vec<NamedValue> {
    let mut records = Vec::new();
    let mut pause = pattern.sideways.unwrap_or_default().pause;
    if let (Some(flight), Some(swing)) = (movement.flight, pattern.upward) {
        if pause.max == 0.0 {
            pause = swing.pause;
        }
        let braking = number(movement.braking_deceleration);
        records.extend([
            ("Fly System", text("V2 (LMP)")),
            ("FlyUpMinTime", number(swing.there.min)),
            ("FlyUpMaxTime", number(swing.there.max)),
            ("FlyDownMinTime", number(swing.back.min)),
            ("FlyDownMaxTime", number(swing.back.max)),
            ("FlyUpSpeed", number(flight.up_speed)),
            ("FlyDownSpeed", number(flight.down_speed)),
            ("FlyUpAcceleration", number(flight.up_acceleration)),
            ("FlyDownAcceleration", number(flight.down_acceleration)),
            ("FlyUpDeceleration", braking.clone()),
            ("FlyDownDeceleration", braking),
        ]);
    }
    if let (Some(jetpack), Some(jumps)) = (movement.jetpack, pattern.jumps) {
        records.extend(jetpack_records(jetpack, jumps));
        if movement.jump_speed > 0.0 {
            reasons.push("it does not jump off the ground before its jetpack starts");
        }
        if jetpack.air_control != movement.air_control {
            records.extend([
                ("JetpackOverrideAirControl", Value::Bool(true)),
                ("JetpackAirControl", number(jetpack.air_control)),
            ]);
        }
    }
    if pause.max > 0.0 {
        records.extend([
            ("EnableMovement/FlyDodgeCooldown", Value::Bool(true)),
            ("Movement/FlyDodgeCooldownMin", number(pause.min)),
            ("Movement/FlyDodgeCooldownMax", number(pause.max)),
        ]);
    }
    records
}

/// Returns the records of a jetpack. A bot in the model decides again after each
/// interval whether it is on, so in the game it starts by that chance, and else
/// stops (docs/porting-open-questions.md, question 8).
fn jetpack_records(jetpack: Jetpack, Jumps { interval, chance }: Jumps) -> [NamedValue; 12] {
    let longest = interval.max.max(SHORTEST_JUMP);
    [
        ("Fly System", text("JETPACK")),
        ("JetpackActivationIntervalMin", number(interval.min)),
        ("JetpackActivationIntervalMax", number(longest)),
        ("JetpackActivationChance", number(chance)),
        ("JetpackDeactivationChance", number(1.0 - chance)),
        ("JetpackForceMin", number(jetpack.acceleration)),
        ("JetpackForceMax", number(jetpack.acceleration)),
        ("JetpackTimeToFullForce", number(0.0)),
        ("JetpackForceDurationMin", number(interval.min)),
        ("JetpackForceDurationMax", number(longest)),
        ("JetpackMaxSpeed", number(jetpack.speed)),
        ("JetpackRandomizeForce", Value::Bool(false)),
    ]
}

/// Returns the records for the distance that a bot keeps. One that left it
/// crosses all of it before it turns around, or stops at once if it has no own
/// movement ahead and back. So it only gets the part that it reaches from the end
/// where it starts (docs/porting-open-questions.md, question 6). With its new speed,
/// it must not cross that before it decides again.
fn distance_records(
    pattern: &Pattern,
    distance: Range,
    movement: &Movement,
    new_speed: f64,
    start: Option<Range>,
    reasons: &mut Vec<&'static str>,
) -> [NamedValue; 3] {
    if distance.min < distance.max {
        reasons.push(if pattern.forward.is_some() {
            "once it has left its distance, Aimbeast moves it from one end of its distance to the other, whatever its times are"
        } else {
            "Aimbeast moves it back to its distance in short pushes, which takes longer"
        });
    }
    let swing = pattern.forward.unwrap_or_default();
    let is_diagonal = pattern.sideways.is_some();
    let reach = |time: Range, factor: f64, part: f64| {
        let part = is_diagonal.then_some(part);
        let own = speed_ahead(movement.speed * factor, part) * time.mean();
        own.max(speed_ahead(new_speed, part) * NOTICE)
    };
    let ahead = reach(swing.there, 1.0, movement.directions.ahead_part);
    let back = reach(
        swing.back,
        back_factor(movement, is_diagonal),
        movement.directions.back_part,
    );
    let Range { min, max } = distance;
    let kept = match start {
        Some(start) if start.min >= max => Range::new(min.max(max - ahead), max),
        Some(start) if start.max <= min => Range::new(min, max.min(min + back)),
        _ => distance,
    };
    [
        ("KeepDistanceFromPlayer?", Value::Bool(true)),
        ("DistanceFromPlayerMin", number(kept.min)),
        ("DistanceFromPlayerMax", number(kept.max)),
    ]
}

/// Returns how fast a bot moves ahead or back. If it moves sideways at the same
/// time, the factor is how far it moves ahead for each part of that.
fn speed_ahead(speed: f64, factor: Option<f64>) -> f64 {
    factor.map_or(speed, |factor| speed * factor / factor.hypot(1.0))
}

/// Tells whether a bot moves ahead and back without a pause when it left its
/// distance: by its own pattern, or because it never reaches a single distance.
fn is_forced(pattern: &Pattern) -> bool {
    let is_single = |distance: Range| distance.min == distance.max;
    pattern.forward.is_some() || pattern.distance.is_some_and(is_single)
}

/// Returns the records of a movement profile.
fn pattern_records(pattern: &Pattern, movement: &Movement) -> Vec<NamedValue> {
    let sideways = pattern.sideways.unwrap_or_default();
    let forward = pattern.forward.unwrap_or_default();
    let weight = |on: bool| number(f64::from(on));
    let mut records = vec![
        ("LeftWeight", weight(pattern.sideways.is_some())),
        ("RightWeight", weight(pattern.sideways.is_some())),
        ("ForwardWeight", weight(pattern.forward.is_some())),
        ("BackWeight", weight(pattern.forward.is_some())),
        ("LeftMinTime", number(sideways.there.min)),
        ("LeftMaxTime", number(sideways.there.max)),
        ("RightMinTime", number(sideways.back.min)),
        ("RightMaxTime", number(sideways.back.max)),
        ("ForwardMinTime", number(forward.there.min)),
        ("ForwardMaxTime", number(forward.there.max)),
        ("BackMinTime", number(forward.back.min)),
        ("BackMaxTime", number(forward.back.max)),
        ("ForcedLR?", Value::Bool(pattern.sideways.is_some())),
        ("ForcedFB?", Value::Bool(is_forced(pattern))),
    ];
    if let (Some(jumps), None) = (pattern.jumps, movement.jetpack) {
        let timer = jumps.interval.mean().max(SHORTEST_JUMP);
        records.extend([
            ("CanJump?", Value::Bool(true)),
            ("JumpTimer", number(timer)),
            ("JumpChance", number(jumps.chance)),
        ]);
    }
    records
}
