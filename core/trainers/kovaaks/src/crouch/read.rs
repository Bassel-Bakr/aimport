//! Reads how a bot crouches (docs/porting-followup.md, C-022).
//!
//! A bot decides anew after each interval whether it holds its crouch key, or it holds that key in
//! turns with the one for jumping. A ball holds the key too, so it cannot jump meanwhile, but it never crouches
//! (0x1410421c0). Nobody crouches in the air without a setting for that. The feet stay where they are.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::common::times::times;
use crate::common::turns::turns;
use contracts::scenario::profiles::{
    Character, CrouchKey, Crouching, Held, Hitbox, Low, Lowering, Movement, Range, Shape, Swing,
};
use support::settings::Settings;

/// Reads what the crouch key of a character does (docs/porting-followup.md, C-022).
pub(crate) fn key(body: &Settings, movement: &Movement, hitbox: &Hitbox) -> CrouchKey {
    let can_crouch = body.flag("CanCrouch");
    let has_speed = movement.speed != 0.0;
    let own_acceleration = if movement.acceleration == 0.0 {
        acceleration(body).unwrap_or_default()
    } else {
        0.0
    };
    CrouchKey {
        only_on_ground: !body.flag("CanCrouchInAir"),
        stops_jumps: !body.flag("CanJumpFromCrouch"),
        both_lead_up: body.flag("IsFlyUpOnJumpAndCrouch"),
        shrinks_body: true,
        is_idle: hitbox.shape == Shape::Sphere,
        low: can_crouch.then(|| Low {
            speed: part(movement.crouch_speed, movement.speed),
            own_speed: if has_speed {
                0.0
            } else {
                movement.crouch_speed
            },
            acceleration: acceleration(body).map_or(1.0, |it| part(it, movement.acceleration)),
            own_acceleration,
            height: height(body, hitbox),
            lowering: lowering(body),
        }),
        nod: None,
    }
}

/// Reads how a bot crouches with a dodge profile, with which it may also jump. One that only crouches without a change does not
/// count, unless its crouch key stops its jumps. One that flies is never on the ground (0x1410421c0), so there it may only be the key that leads it down.
pub(crate) fn read(dodge: &Settings, character: &Character, jumps: bool) -> Option<Crouching> {
    let key = character.movement.crouch;
    let flies = character.movement.flight.is_some();
    let is_idle = key.is_idle || flies && key.only_on_ground;
    let low = key
        .low
        .map(|low| if is_idle { upright(low) } else { low })?;
    let (interval, [held, in_air]) = keys(dodge)?;
    let changes = [low.speed, low.acceleration, low.height] != [1.0; 3] || low.own_speed > 0.0;
    (changes || jumps && key.stops_jumps).then_some(Crouching {
        interval,
        held,
        held_in_air: Some(in_air).filter(|in_air| *in_air != held),
        speed: low.speed,
        own_speed: low.own_speed,
        acceleration: low.acceleration,
        height: low.height,
        lowering: low.lowering,
    })
}

/// Returns how a character is that holds its crouch key without crouching.
fn upright(low: Low) -> Low {
    Low {
        speed: 1.0,
        own_speed: 0.0,
        acceleration: 1.0,
        own_acceleration: 0.0,
        height: 1.0,
        ..low
    }
}

/// Reads when a bot holds its crouch key, on the ground and in the air, if it ever does.
fn keys(dodge: &Settings) -> Option<(Range, [Held; 2])> {
    if let Some(Swing { there, pause, .. }) = turns(dodge) {
        return Some((there, [Held::InTurns { pause }; 2]));
    }
    let chances = chances(dodge);
    let interval = times(dodge, "MinCrouchTime", "MaxCrouchTime");
    (chances != [0.0; 2]).then(|| (interval, chances.map(Held::ByChance)))
}

/// Reads the chance to hold the crouch key on the ground and in the air.
fn chances(dodge: &Settings) -> [f64; 2] {
    let keys = ["CrouchOnGroundFrequency", "CrouchInAirFrequency"];
    keys.map(|key| dodge.number(key).unwrap_or_default().min(1.0))
}

/// Returns which part of its usual number a character has while it crouches.
fn part(crouching: f64, usual: f64) -> f64 {
    if usual == 0.0 { 1.0 } else { crouching / usual }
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
