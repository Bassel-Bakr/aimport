//! Writes the player as a `.char` file, with a `.weap` file for the weapon
//! (docs/aimbeast-sgo-format.md, sections 7 and 8).

use std::error::Error;

use crate::body::write::{is_as_big, player_losses, player_records};
use crate::common::bodies::is_still;
use crate::file::parts::Parts;
use crate::file::presets::{CHARACTER_RECORDS, WEAPON_RECORDS};
use crate::file::schema::{CHARACTER, WEAPON};
use crate::jump::air::time_in_air;
use crate::reaction::{knockback, slowing};
use crate::weapon;
use contracts::report::Report;
use contracts::scenario::profiles::{Player, Weapon};
use contracts::scenario::{Scenario, Sourced};

/// Writes the player of a scenario and the first weapon, and returns the character's name.
pub(crate) fn write(
    scenario: &Scenario,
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
    let changes = player_records(character, in_sights, &weapon);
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
    scenario: &Scenario,
    weapon: &Sourced<Weapon>,
    parts: &mut Parts,
    report: &mut Report,
) -> Result<String, Box<dyn Error>> {
    let mut reasons = Vec::new();
    let mut changes = weapon::write::records(&weapon.value, &mut reasons);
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
