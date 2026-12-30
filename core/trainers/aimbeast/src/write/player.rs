//! Writes the player as a `.char` file, with a `.weap` file for the weapon
//! (docs/aimbeast-sgo-format.md, sections 7 and 8).

use std::error::Error;

use crate::body::write::{is_as_big, player_losses, player_records};
use crate::common::bodies::{is_fixed, is_still};
use crate::dash::rockets::Leap;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, Parts, number, scenario_text};
use crate::file::presets::{CHARACTER_RECORDS, WEAPON_RECORDS};
use crate::file::schema::{CHARACTER, RECORDING, WEAPON};
use crate::jump::air::time_in_air;
use crate::movement::takes;
use crate::reaction::{knockback, slowing};
use crate::weapon;
use contracts::choices::{Choice, Choices};
use contracts::report::Report;
use contracts::scenario::profiles::{Character, Player, Possession, Range, Weapon};
use contracts::scenario::{Scenario, Sourced};

/// Writes the player of a scenario and the first weapon, and returns the character's name.
pub(crate) fn write(
    scenario: &Scenario,
    player: &Sourced<Player>,
    choices: Choices,
    parts: &mut Parts,
    report: &mut Report,
) -> Result<String, Box<dyn Error>> {
    let Player {
        character,
        weapons,
        clear_view: _,
        possession,
        above: _,
        rocket,
        course: _,
        mirrors: _,
        touches: _,
        bite: _,
    } = &player.value;
    let mut reasons = Vec::new();
    if !is_still(&player.value) && !is_as_big(character) {
        reasons.push("every Aimbeast player has the same size and eye height");
    }
    let weapon = match weapons.first() {
        Some(weapon) => write_weapon(scenario, weapon, parts, report)?,
        None => {
            reasons.push("Aimbeast needs a weapon, so the player gets one that does no damage");
            parts.add(&WEAPON, "no weapon", &WEAPON_RECORDS, Vec::new())?
        }
    };
    for weapon in weapons.iter().skip(1) {
        report.add_value(weapon, None, &["an Aimbeast character only has one weapon"]);
    }
    reasons.extend(player_losses(&player.value));
    let weapon_in_hand = weapons.first().map(|weapon| &weapon.value);
    let in_sights = weapon_in_hand.map_or(1.0, |weapon| weapon.aiming.sights.speed);
    let mut changes = player_records(character, in_sights, &weapon);
    if let Some(possession) = possession {
        if possession.value.stands.is_some() {
            replace(&mut changes, "JumpVelocity", character.movement.jump_speed);
        }
        changes.extend(write_possession(possession, character, parts, report)?);
    }
    if let Some(leap) = rocket.and_then(|rocket| Leap::new(rocket, character)) {
        leap.change(&mut changes);
        report.note(leap.note(choices.has(Choice::Leap)));
        report.offer(Choice::Leap);
    }
    let name = parts.add(&CHARACTER, &character.name, &CHARACTER_RECORDS, changes)?;
    let mut target = format!("{name}.{}", CHARACTER.extension);
    if is_fixed(&player.value) {
        target.push_str(", DisablePlayerMovement? = true");
    }
    report.add_value(player, Some(target), &reasons);
    Ok(name)
}

/// Writes a weapon for the bots of a scenario and returns its name.
fn write_weapon(
    scenario: &Scenario,
    weapon: &Sourced<Weapon>,
    parts: &mut Parts,
    report: &mut Report,
) -> Result<String, Box<dyn Error>> {
    let mut reasons = Vec::new();
    let mut changes = weapon::write::records(&held(scenario, &weapon.value), &mut reasons);
    changes.extend(knockback::records(
        &weapon.value,
        scenario,
        time_in_air,
        &mut reasons,
    ));
    changes.extend(slowing::records(&weapon.value, scenario, &mut reasons));
    let name = parts.add(&WEAPON, &weapon.value.name, &WEAPON_RECORDS, changes)?;
    let target = format!("{name}.{}", WEAPON.extension);
    report.add_value(weapon, Some(target), &reasons);
    Ok(name)
}

/// Returns the weapon as the player of a scenario holds it. The shots of one who cannot walk always have the
/// spread for moving in Aimbeast, so that becomes the one for standing (docs/porting-followup.md, C-003).
fn held(scenario: &Scenario, weapon: &Weapon) -> Weapon {
    let mut weapon = weapon.clone();
    let player = scenario.player.as_ref();
    if player.is_some_and(|player| is_still(&player.value)) {
        weapon.spread.moving = weapon.spread.standing;
    }
    weapon
}

/// Sets a speed of jumps to the one that gets as high as others between two ends do on average.
fn replace(changes: &mut [NamedValue], name: &str, Range { min, max }: Range) {
    let speed = ((min * min + min * max + max * max) / 3.0).sqrt();
    let found = changes.iter_mut().filter(|(found, _)| *found == name);
    found.for_each(|(_, value)| *value = number(speed));
}

/// Writes the recording that moves the player, and returns the records of the character for it.
fn write_possession(
    possession: &Sourced<Possession>,
    character: &Character,
    parts: &mut Parts,
    report: &mut Report,
) -> Result<Vec<NamedValue>, Box<dyn Error>> {
    let (records, reasons) =
        takes::possession(&possession.value, character.movement.jump_speed.max > 0.0);
    let name = parts.add_records(&RECORDING, &possession.value.name, records)?;
    let target = format!("{name}.{}, EnablePossession? = true", RECORDING.extension);
    report.add_value(possession, Some(target), &reasons);
    Ok(vec![
        ("EnablePossession?", Value::Bool(true)),
        ("PossessionMovProfile", scenario_text(&name)),
    ])
}
