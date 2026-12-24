//! Reads how a bot crouches (docs/porting-followup.md, C-022).
//!
//! A bot decides anew after each interval whether it holds its crouch key, or it holds that key in
//! turns with the one for jumping. A ball never crouches, and nobody does so in the air without a
//! setting for that. The feet stay where they are.

use super::profiles::turns;
use crate::model::profiles::{Character, Crouching, Held, Hitbox, Movement, Range, Swing};
use crate::settings::Settings;

/// Reason for a bot that crouches in another way while it is in the air or jumps.
const IN_AIR: &str = "jumps and being in the air do not change when it crouches";

/// Reason for a bot that accelerates in another way while it crouches.
const ACCELERATION: &str = "it accelerates as well while it crouches as when it stands";

/// Reason for a bot that takes its time to crouch.
const AT_ONCE: &str = "it goes down and up faster when it crouches";

/// Reason for a bot that only moves while it crouches.
const NO_SPEED: &str = "it does not move while it crouches";

/// Tells whether a bot always crouches with a dodge profile, with which it may also jump.
pub(super) fn is_constant(dodge: &Settings, body: &Settings, jumps: bool) -> bool {
    let held = keys(dodge, body).map(|(_, held)| held);
    held == Some(Held::ByChance(1.0)) && !(jumps && depends_on_air(dodge, body))
}

/// Gives a character that always crouches the speed and the acceleration for that. How low it is
/// stays with its patterns.
pub(super) fn slow_down(movement: &mut Movement, body: &Settings) {
    movement.speed = movement.crouch_speed;
    movement.acceleration = acceleration(body).unwrap_or(movement.acceleration);
}

/// Reads how a bot crouches with a dodge profile, with which it may also jump, and what is lost of
/// that. One that only crouches without a change does not count.
pub(super) fn read(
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
        speed: if movement.speed > 0.0 {
            movement.crouch_speed / movement.speed
        } else {
            1.0
        },
        height: height(body, &character.hitbox),
    });
    let found = found.filter(|it| it.speed != 1.0 || it.height != 1.0);
    let changes = found.is_some();
    let accelerates = acceleration(body).is_some_and(|it| it != movement.acceleration);
    let is_slow = body.number("CrouchAnimationSpeed").unwrap_or(1.0) < 1.0;
    let moves = movement.speed > 0.0 || movement.crouch_speed == 0.0;
    let losses = [
        (changes && jumps && depends_on_air(dodge, body), IN_AIR),
        (keys.is_some() && accelerates, ACCELERATION),
        (changes && is_slow, AT_ONCE),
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

/// Reads the acceleration while a character crouches, which old files do not have.
fn acceleration(body: &Settings) -> Option<f64> {
    body.number("CrouchingAcceleration")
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

/// Tests with the recorded tables.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::kovaaks::kinds::{CHARACTER, DODGE};
    use crate::games::kovaaks::recorded::{Finding, Table, compare_key};

    /// A bot holds its crouch key by one chance on the ground and by another one in the air.
    #[test]
    fn bots_hold_their_crouch_key_by_chance() {
        Table::read("c010_c022_keys").check(&[], 0, |row| {
            let dodge = row.settings(&DODGE, &[]);
            let places = [("on the ground", "3"), ("in the air", "0")];
            let found = places.map(|(place, gravity)| {
                let can = [
                    ("CanCrouch", "true"),
                    ("CanCrouchInAir", "true"),
                    ("Gravity", gravity),
                ];
                let key = keys(&dodge, &row.settings(&CHARACTER, &can));
                let times = ["MinCrouchTime", "MaxCrouchTime"];
                compare_key(row, &format!("crouch key {place}"), times, key)
            });
            let [ground, air] = found;
            if ground == Finding::Same { air } else { ground }
        });
    }
}
