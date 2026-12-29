//! Reads how a bot jumps with its movement profiles and by events.

use crate::AIMBEAST;
use crate::common::events::read::{Event, take};

use crate::jump::counts::{Stays, fit, only_at_start};
use crate::jump::tries::Tries;
use crate::jump::write::ON_JUMP;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{AirJumps, Boost, Held, Jumps, Movement, Pattern, Range, stay};

/// Names of an event that makes a new bot jump, wherever it is.
pub(crate) const ON_SPAWN: [&str; 2] = ["ON SPAWN", "JUMP (IN AIR)"];

/// Reason for a bot that does not jump equally often in the air with all its profiles.
const MOST_JUMPS: &str = "it has as many jumps in the air with each movement profile";

/// Reason for a bot that has a jetpack and also jumps by itself.
const WITH_JETPACK: &str =
    "it jumps off the ground whenever its jetpack starts there, and not at its own times";

/// Reason for a bot that soon no longer jumps by itself.
const AT_START: &str =
    "its own jumps at the start are left out, because its pushes up soon come first each time";

/// Returns when a bot holds its jump key with each of its movement profiles, of which those without
/// an own time have the usual one. It takes them in their order or at random.
fn held_keys(
    tries: &[Option<Tries>],
    (patterns, usual, in_order): (&[Sourced<Pattern>], Range, bool),
    keeps_jumping: bool,
) -> Vec<Option<Jumps>> {
    let mut patterns = patterns.to_vec();
    for _ in 0..AIMBEAST.jump_read.rounds {
        let jumps = tries.iter().zip(&patterns).map(|(tries, pattern)| {
            let stay = stay(&patterns, usual, in_order, &pattern.value);
            let jumps = (*tries)?.jumps(keeps_jumping, stay);
            Some(damped(jumps, pattern.value.jumps))
        });
        let jumps: Vec<_> = jumps.collect();
        for (pattern, jumps) in patterns.iter_mut().zip(jumps) {
            pattern.value.jumps = jumps;
        }
    }
    let jumps = patterns.into_iter().map(|pattern| pattern.value.jumps);
    jumps.collect()
}

/// Returns how a bot jumps with an interval between the new and the last one. Without that, the
/// intervals of profiles in order would swing, because a longer one shortens the next one.
fn damped(jumps: Jumps, last: Option<Jumps>) -> Jumps {
    let last = last.map_or(jumps.interval, |last| last.interval);
    let time = (jumps.interval.mean() + last.mean()) / 2.0;
    Jumps {
        interval: Range::new(time, time),
        ..jumps
    }
}

/// Reads when a bot holds its jump key with each movement profile, and adds to its movement
/// how it jumps. The events that belong to that are taken out of the list. The movement profiles
/// come with the time of those without an own one, and whether they follow each other in their order. The tries
/// come with how long the bot keeps each profile in the game. A timer may also push the bot up.
pub(crate) fn read(
    (tries, in_game): (&[Option<Tries>], &Stays),
    patterns: (&[Sourced<Pattern>], Range, bool),
    push: Option<&Boost>,
    events: &mut Vec<Event>,
    movement: &mut Movement,
    caveats: &mut Vec<&'static str>,
) -> Vec<Option<Jumps>> {
    let used = || tries.iter().flatten();
    let Some(most) = used().map(|tries| tries.air_jumps).max() else {
        return vec![None; tries.len()];
    };
    if movement.jetpack.is_some() {
        caveats.push(WITH_JETPACK);
        return vec![None; tries.len()];
    }
    if used().any(|tries| tries.air_jumps != most) {
        caveats.push(MOST_JUMPS);
    }
    let speed = movement.jump_speed.max;
    movement.air_jumps = (most > 0).then_some(AirJumps {
        count: most,
        speed,
        turn: 0.0,
    });
    movement.keeps_jumping = most == 0 && used().any(|tries| tries.keeps_jumping());
    let off_ground = |event: &Event| event.powers_of(ON_JUMP).filter(|_| event.chance == 1.0);
    if let Some(powers) = take(events, off_ground) {
        movement.jump_speed = powers;
    }
    if only_at_start(tries, in_game, (movement, push)) {
        caveats.push(AT_START);
        return vec![None; tries.len()];
    }
    let keeps_jumping = movement.keeps_jumping;
    let mut jumps = held_keys(tries, patterns, keeps_jumping);
    let stays = Stays::new(patterns.0, patterns.1, patterns.2);
    fit(tries, [in_game, &stays], (movement, push), &mut jumps);
    if !keeps_jumping {
        read_start(&mut jumps, events, speed, most > 0);
    }
    for jumps in &mut jumps {
        *jumps = jumps.filter(|jumps| jumps.held != Held::ByChance(0.0));
    }
    jumps
}

/// Takes the event for the first decision of a bot out of a list, and gives its chance to the
/// movement profiles that have that one or its opposite. A bot that cannot jump in the air
/// only has such an event if it never lets go of its key.
fn read_start(
    jumps: &mut [Option<Jumps>],
    events: &mut Vec<Event>,
    speed: f64,
    has_air_jumps: bool,
) {
    let fits = |jumps: &Jumps, chance: f64| match jumps.held {
        Held::InTurns { .. } => has_air_jumps && chance == 1.0,
        Held::ByChance(own) => {
            let mut chances = [chance, 1.0 - chance].into_iter();
            let is_same =
                chances.any(|chance| (chance - own).abs() < AIMBEAST.common_lifts.rounding);
            is_same && (has_air_jumps || chance == 1.0)
        }
    };
    let start = |event: &Event| {
        let is_start = event.power_of(ON_SPAWN) == Some(speed);
        let is_used = is_start && jumps.iter().flatten().any(|it| fits(it, event.chance));
        is_used.then_some(event.chance)
    };
    let Some(chance) = take(events, start) else {
        return;
    };
    for jumps in jumps.iter_mut().flatten() {
        if matches!(jumps.held, Held::ByChance(_)) && fits(jumps, chance) {
            jumps.held = Held::ByChance(chance);
        }
    }
}
