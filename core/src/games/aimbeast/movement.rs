//! Writes how a bot moves: a `.lmp` file for each movement profile, and the
//! records of the bot that all its profiles share. It also reads them.

use std::error::Error;

use super::format::Value;
use super::parts::{NamedValue, Parts, number, text};
use super::presets::MOVEMENT_RECORDS;
use super::schema::MOVEMENT;
use crate::model::Sourced;
use crate::model::profiles::{Bot, Jumps, Movement, Pattern};
use crate::report::Report;

mod read;

pub(super) use read::read;

/// Shortest time in seconds between two decisions to jump that a known file has.
const SHORTEST_JUMP: f64 = 0.05;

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
/// its movement. One without profiles stays where it is.
pub(super) fn write(
    bot: &Bot,
    parts: &mut Parts,
    report: &mut Report,
    reasons: &mut Vec<&'static str>,
) -> Result<Vec<NamedValue>, Box<dyn Error>> {
    let patterns = most_common(&bot.patterns, report);
    let main = patterns.iter().copied().reduce(heavier);
    let Some(main) = main.map(|pattern| &pattern.value) else {
        return Ok(Vec::new());
    };
    let movement = &bot.character.movement;
    let mut records = shared_records(main, movement, reasons);
    let share = |pattern: &Pattern| {
        let pause = pattern.sideways.map(|swing| swing.pause);
        let jumps = pattern.jumps.filter(|_| movement.jetpack.is_some());
        (pattern.upward, pattern.distance, pause, jumps)
    };
    if patterns
        .iter()
        .any(|other| share(&other.value) != share(main))
    {
        reasons.push("flight, pauses and distance are the same for all its movement profiles");
    }
    for (pattern, [profile, weight]) in patterns.iter().zip(PROFILES) {
        let changes = pattern_records(&pattern.value, movement);
        let name = parts.add(&MOVEMENT, &pattern.value.name, &MOVEMENT_RECORDS, changes)?;
        let target = format!("{name}.{}", MOVEMENT.extension);
        let reason = "Aimbeast may choose directions and pauses in another way";
        report.add_value(pattern, Some(target), &[reason]);
        records.push((profile, text(&name)));
        records.push((weight, number(pattern.value.weight)));
    }
    let several = patterns.len() > 1;
    let in_order = several && bot.patterns_in_order;
    records.extend([
        ("EnableBotMovement?", Value::Bool(true)),
        ("MovementProfilesCount", number(patterns.len() as f64)),
        ("SwapMovementProfiles?", Value::Bool(several)),
        ("CycleMovementProfiles?", Value::Bool(in_order)),
        (
            "RandomizeProfileOnSpawn?",
            Value::Bool(several && !in_order),
        ),
        ("SwapProfileTimeMin", number(bot.pattern_time.min)),
        ("SwapProfileTimeMax", number(bot.pattern_time.max)),
    ]);
    Ok(records)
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

/// Returns the records of a bot that count for all its movement profiles.
fn shared_records(
    pattern: &Pattern,
    movement: &Movement,
    reasons: &mut Vec<&'static str>,
) -> Vec<NamedValue> {
    let mut records = Vec::new();
    let mut pause = pattern.sideways.unwrap_or_default().pause;
    if let Some(distance) = pattern.distance {
        reasons.push("how it keeps its distance to the player is an estimate");
        records.extend([
            ("KeepDistanceFromPlayer?", Value::Bool(true)),
            ("DistanceFromPlayerMin", number(distance.min)),
            ("DistanceFromPlayerMax", number(distance.max)),
        ]);
    }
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
        reasons.push("how the jetpack starts and stops is an estimate, and its fuel never ends");
        let Jumps { interval, chance } = jumps;
        records.extend([
            ("Fly System", text("JETPACK")),
            ("JetpackActivationIntervalMin", number(interval.min)),
            ("JetpackActivationIntervalMax", number(interval.max)),
            ("JetpackActivationChance", number(chance)),
            ("JetpackForceMin", number(jetpack.acceleration)),
            ("JetpackForceMax", number(jetpack.acceleration)),
            ("JetpackTimeToFullForce", number(0.0)),
            ("JetpackForceDurationMin", number(interval.min)),
            ("JetpackForceDurationMax", number(interval.max)),
            ("JetpackMaxSpeed", number(jetpack.speed)),
        ]);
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
        ("ForcedFB?", Value::Bool(pattern.forward.is_some())),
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
