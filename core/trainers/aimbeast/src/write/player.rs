//! Writes the player as a `.char` file, with a `.weap` file for the weapon
//! (docs/aimbeast-sgo-format.md, sections 7 and 8).

use crate::body::write::is_as_big;
use crate::common::bodies::is_still;
use crate::common::steering as drag;
use crate::common::steering::Steering;
use crate::file::format::Value;
use crate::file::parts::Parts;
use crate::file::parts::number;
use crate::file::parts::scenario_text;
use crate::file::presets::CHARACTER_RECORDS;
use crate::file::presets::WEAPON_RECORDS;
use crate::file::schema::CHARACTER;
use crate::file::schema::WEAPON;
use crate::reaction::knockback;
use crate::reaction::slowing;
use crate::weapon;
use contracts::model::Scenario;
use contracts::model::Sourced;
use contracts::model::profiles::Directions;
use contracts::model::profiles::Player;
use contracts::model::profiles::Weapon;
use contracts::report::Report;
use std::error::Error;

/// Writes the player of a scenario and the first weapon, and returns the character's name.
pub(crate) fn write(
    model: &Scenario,
    player: &Sourced<Player>,
    parts: &mut Parts,
    report: &mut Report,
) -> Result<String, Box<dyn Error>> {
    let Player {
        character,
        weapons,
        clear_view: _,
    } = &player.value;
    let mut reasons = Vec::new();
    if !is_still(&player.value) && !is_as_big(character) {
        reasons.push("every Aimbeast player has the same size and eye height");
    }
    let weapon = match weapons.first() {
        Some(weapon) => write_weapon(model, weapon, parts, report)?,
        None => {
            reasons.push("Aimbeast needs a weapon, so the player gets one that does no damage");
            parts.add(&WEAPON, "no weapon", &WEAPON_RECORDS, Vec::new())?
        }
    };
    for weapon in weapons.iter().skip(1) {
        report.add_value(weapon, None, &["an Aimbeast character only has one weapon"]);
    }
    let movement = &character.movement;
    if character.regeneration != 0.0 {
        reasons.push("the health of an Aimbeast player does not change by itself");
    }
    if movement.flight.is_some() || movement.jetpack.is_some() {
        reasons.push("an Aimbeast player cannot fly");
    }
    if movement.fall_speed.is_some() && !movement.floats() && !is_still(&player.value) {
        reasons.push("an Aimbeast player has no highest speed of falling");
    }
    if movement.directions != Directions::default() && !is_still(&player.value) {
        reasons.push("an Aimbeast player moves equally fast ahead, back and to the sides");
    }
    let jumps = movement.jump_speed > 0.0 && !is_still(&player.value);
    if jumps && movement.air_jumps.is_some() {
        reasons.push("an Aimbeast player cannot jump in the air");
    }
    if jumps && movement.keeps_jumping {
        reasons.push("the player has to press the key again for each jump");
    }
    let is_in_air = movement.floats() || movement.jump_speed > 0.0;
    if movement.air_friction > 0.0 && is_in_air && !is_still(&player.value) {
        reasons.push(drag::DRIFTS);
    }
    if movement.bounces && is_in_air && !is_still(&player.value) {
        reasons.push("walls do not throw an Aimbeast player back");
    }
    let weapon_in_hand = weapons.first().map(|weapon| &weapon.value);
    let in_sights = weapon_in_hand.map_or(1.0, |weapon| weapon.aiming.sights.speed);
    let changes = vec![
        ("Health", number(character.health)),
        ("MovSpeed", number(movement.speed)),
        ("ADSMovSpeed", number(movement.speed * in_sights)),
        ("CrouchMovSpeed", number(movement.crouch_speed)),
        (
            "ADSCrouchMovSpeed",
            number(movement.crouch_speed * in_sights),
        ),
        ("MovAcceleration", number(movement.acceleration)),
        ("JumpVelocity", number(movement.jump_speed)),
        ("AirControl", number(Steering::player_control(movement))),
        ("GroundFriction", number(movement.friction)),
        ("BrakingFriction", number(movement.braking_friction)),
        ("BrakingDeceleration", number(movement.braking_deceleration)),
        ("GravityScale", number(movement.gravity)),
        ("MaxStepHeight", number(movement.step_height)),
        ("MaxWalkableAngle", number(movement.steepest_slope)),
        ("Invincible?", Value::Bool(character.invincible)),
        ("Weapon", scenario_text(&weapon)),
    ];
    let name = parts.add(&CHARACTER, &character.name, &CHARACTER_RECORDS, changes)?;
    let mut target = format!("{name}.{}", CHARACTER.extension);
    if is_still(&player.value) {
        target.push_str(", DisablePlayerMovement? = true");
    }
    report.add_value(player, Some(target), &reasons);
    Ok(name)
}

/// Writes a weapon for the bots of a scenario and returns its name.
fn write_weapon(
    model: &Scenario,
    weapon: &Sourced<Weapon>,
    parts: &mut Parts,
    report: &mut Report,
) -> Result<String, Box<dyn Error>> {
    let mut reasons = Vec::new();
    let mut changes = weapon::write::records(&weapon.value, &mut reasons);
    changes.extend(knockback::records(&weapon.value, model, &mut reasons));
    changes.extend(slowing::records(&weapon.value, model, &mut reasons));
    let name = parts.add(&WEAPON, &weapon.value.name, &WEAPON_RECORDS, changes)?;
    let target = format!("{name}.{}", WEAPON.extension);
    report.add_value(weapon, Some(target), &reasons);
    Ok(name)
}
