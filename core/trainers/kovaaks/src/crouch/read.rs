//! Reads how a bot crouches (docs/porting-followup.md, C-022).
//!
//! A bot decides anew after each interval whether it holds its crouch key, or it holds that key in
//! turns with the one for jumping. A ball never crouches, and nobody does so in the air without a
//! setting for that. The feet stay where they are.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::common::turns::turns;
use contracts::scenario::profiles::{
    Character, Crouching, Held, Hitbox, Lowering, Movement, Range, Swing,
};
use support::settings::Settings;

/// Reason for a bot that crouches in another way while it is in the air or jumps.
const IN_AIR: &str = "jumps and being in the air do not change when it crouches";

/// Reason for a bot that accelerates in another way while it crouches.
const ACCELERATION: &str = "it accelerates as well while it crouches as when it stands";

/// Reason for a bot that only moves while it crouches.
const NO_SPEED: &str = "it does not move while it crouches";

/// Tells whether a bot always crouches with a dodge profile, with which it may also jump.
pub(crate) fn is_constant(dodge: &Settings, body: &Settings, jumps: bool) -> bool {
    let held = keys(dodge, body).map(|(_, held)| held);
    held == Some(Held::ByChance(1.0)) && !(jumps && depends_on_air(dodge, body))
}

/// Gives a character that always crouches the speed and the acceleration for that. How low it is
/// stays with its patterns.
pub(crate) fn slow_down(movement: &mut Movement, body: &Settings) {
    movement.speed = movement.crouch_speed;
    movement.acceleration = acceleration(body).unwrap_or(movement.acceleration);
}

/// Reads how a bot crouches with a dodge profile, with which it may also jump, and what is lost of
/// that. One that only crouches without a change does not count.
pub(crate) fn read(
    dodge: &Settings,
    body: &Settings,
    character: &Character,
    jumps: bool,
) -> (
    Option<Crouching>,
    impl Iterator<Item = &'static str> + use<>,
) {
    let movement = &character.movement;
    let keys = keys(dodge, body);
    let found = keys.map(|(interval, held)| Crouching {
        interval,
        held,
        speed: part(movement.crouch_speed, movement.speed),
        acceleration: acceleration(body).map_or(1.0, |it| part(it, movement.acceleration)),
        height: height(body, &character.hitbox),
        lowering: lowering(body),
    });
    let found = found.filter(|it| [it.speed, it.acceleration, it.height] != [1.0; 3]);
    let changes = found.is_some();
    let accelerates = acceleration(body).is_some_and(|it| it != movement.acceleration);
    let moves = movement.speed > 0.0 || movement.crouch_speed == 0.0;
    let losses = [
        (changes && jumps && depends_on_air(dodge, body), IN_AIR),
        (keys.is_some() && accelerates, ACCELERATION),
        (keys.is_some() && !moves, NO_SPEED),
    ];
    let losses = losses.into_iter().filter(|(is_lost, _)| *is_lost);
    (found, losses.map(|(_, reason)| reason))
}

/// Reads when a bot holds its crouch key, if that lets it crouch.
fn keys(dodge: &Settings, body: &Settings) -> Option<(Range, Held)> {
    let floats = body.flag("IsFlyer") || body.number("Gravity") == Some(0.0);
    let is_ball = body.text("MainBBType") == "Spheroid";
    let in_air = body.flag("CanCrouchInAir");
    if !body.flag("CanCrouch") || is_ball || (floats && !in_air) {
        return None;
    }
    if let Some(Swing { there, pause, .. }) = turns(dodge) {
        return Some((there, Held::InTurns { pause }));
    }
    let chance = chances(dodge)[usize::from(floats)];
    let interval = dodge.range("MinCrouchTime", "MaxCrouchTime");
    (chance > 0.0).then_some((interval, Held::ByChance(chance)))
}

/// Reads the chance to hold the crouch key on the ground and in the air.
fn chances(dodge: &Settings) -> [f64; 2] {
    let keys = ["CrouchOnGroundFrequency", "CrouchInAirFrequency"];
    keys.map(|key| dodge.number(key).unwrap_or_default().min(1.0))
}

/// Tells whether a jump changes when a bot crouches. It stands up to jump if it cannot do that
/// while it crouches, unless its keys take turns.
fn depends_on_air(dodge: &Settings, body: &Settings) -> bool {
    let [ground, air] = chances(dodge);
    let by_chance = turns(dodge).is_none();
    let stands_up = !body.flag("CanJumpFromCrouch") || ground != air;
    !body.flag("CanCrouchInAir") || (by_chance && stands_up)
}

/// Returns which part of its usual number a character has while it crouches.
fn part(crouching: f64, usual: f64) -> f64 {
    if usual > 0.0 { crouching / usual } else { 1.0 }
}

/// Reads the acceleration while a character crouches, which old files do not have.
fn acceleration(body: &Settings) -> Option<f64> {
    body.number("CrouchingAcceleration")
}

/// Reads how a body goes down and up. The setting is the rate at which it plays the curve of the game.
fn lowering(body: &Settings) -> Lowering {
    let rate = body.number("CrouchAnimationSpeed").unwrap_or(1.0);
    Lowering {
        time: KOVAAKS.crouch_read.time / rate,
        is_smooth: KOVAAKS.crouch_read.is_smooth,
    }
}

/// Returns the part of its height that a body has while it crouches. It never gets lower than its
/// width.
fn height(body: &Settings, hitbox: &Hitbox) -> f64 {
    let part = body.number("CrouchHeightModifier").unwrap_or(1.0);
    let lowest = 2.0 * hitbox.radius;
    if hitbox.height > lowest {
        part.max(lowest / hitbox.height)
    } else {
        1.0
    }
}
