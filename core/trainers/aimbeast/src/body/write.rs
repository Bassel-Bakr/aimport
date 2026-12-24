//! Writes the player as a `.char` file, with a `.weap` file for the weapon
//! (docs/aimbeast-sgo-format.md, sections 7 and 8), and reads such files.

use std::error::Error;

use crate::common::steering as drag;
use crate::common::steering::Steering;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::Parts;
use crate::file::parts::number;
use crate::file::parts::scenario_text;
use crate::file::parts::text;
use crate::file::presets::CHARACTER_RECORDS;
use crate::file::presets::WEAPON_RECORDS;
use crate::file::schema::CHARACTER;
use crate::file::schema::WEAPON;
use crate::map::write::EYE_HEIGHT;
use crate::map::write::HALF_PLAYER;
use crate::reaction::knockback;
use crate::reaction::slowing;
use contracts::model::Scenario;
use contracts::model::Sourced;
use contracts::model::profiles::Character;
use contracts::model::profiles::Directions;
use contracts::model::profiles::Hitbox;
use contracts::model::profiles::Magazine;
use contracts::model::profiles::Player;
use contracts::model::profiles::Weapon;
use contracts::report::Report;

use crate::body::read::PROJECTILE_RADIUS;

pub(crate) use crate::body::read::PLAYER_RADIUS;
pub(crate) use crate::body::read::Stances;
pub(crate) use crate::body::read::read;
pub(crate) use crate::body::read::split_knockback;

/// Records of a weapon for the bullets that a hit and a kill put back: the switch for all of them,
/// and the number that counts without it.
pub(crate) const REFILLS: [[&str; 2]; 2] = [
    ["RefillAmmoOnHit?", "RefillAmmoOnHitAmount"],
    ["RefillAmmoOnKill?", "RefillAmmoOnKillAmount"],
];

/// Number that Aimbeast divides a spread by to get degrees.
pub(crate) const SPREAD_PER_DEGREE: f64 = 20.0;

/// Seconds in a minute, for which a fire rate counts the shots.
pub(crate) const MINUTE: f64 = 60.0;

/// Shortest time between two shots.
pub(crate) const SHORTEST_INTERVAL: f64 = 0.001;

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

/// Tells whether a character is as big as every player, with the eyes as high.
fn is_as_big(character: &Character) -> bool {
    let Hitbox { radius, height, .. } = character.hitbox;
    [radius, height, character.eye_height] == [PLAYER_RADIUS, 2.0 * HALF_PLAYER, EYE_HEIGHT]
}

/// Tells whether the player cannot walk.
pub(crate) fn is_still(player: &Player) -> bool {
    player.character.movement.speed == 0.0
}

/// Returns the only weapon that the new player has, if it is known.
pub(crate) fn first_weapon(model: &Scenario) -> Option<&Weapon> {
    let player = &model.player.as_ref()?.value;
    Some(&player.weapons.first()?.value)
}

/// Returns how many bullets of a shot become one. Automatic weapons here only
/// shoot single ones, unless each has its own place.
pub(crate) fn merged_bullets(weapon: &Weapon) -> f64 {
    if weapon.is_automatic && weapon.aiming.places.is_empty() {
        weapon.bullets
    } else {
        1.0
    }
}

/// Writes a weapon for the bots of a scenario and returns its name.
fn write_weapon(
    model: &Scenario,
    weapon: &Sourced<Weapon>,
    parts: &mut Parts,
    report: &mut Report,
) -> Result<String, Box<dyn Error>> {
    let mut reasons = Vec::new();
    let mut changes = weapon_records(&weapon.value, &mut reasons);
    changes.extend(knockback::records(&weapon.value, model, &mut reasons));
    changes.extend(slowing::records(&weapon.value, model, &mut reasons));
    let name = parts.add(&WEAPON, &weapon.value.name, &WEAPON_RECORDS, changes)?;
    let target = format!("{name}.{}", WEAPON.extension);
    report.add_value(weapon, Some(target), &reasons);
    Ok(name)
}

/// Returns the records of a weapon that differ from the table, and adds the
/// reasons for what is not the same.
pub(crate) fn weapon_records(weapon: &Weapon, reasons: &mut Vec<&'static str>) -> Vec<NamedValue> {
    let merged = merged_bullets(weapon);
    let for_each_point = if weapon.aiming.places.is_empty() {
        weapon.bullets / merged
    } else {
        1.0
    };
    if weapon.falloff.is_some() || weapon.reach.is_some() {
        reasons.push("Aimbeast bullets go on forever and do the same damage everywhere");
    }
    if merged > 1.0 {
        reasons.push("an automatic Aimbeast weapon shoots single bullets, so one does all damage");
    }
    let category = if weapon.is_automatic {
        "FULL AUTO"
    } else {
        "SEMI AUTO"
    };
    let interval = weapon.shot_interval.max(SHORTEST_INTERVAL);
    let mut records = vec![
        ("WeaponCategory", text(category)),
        ("FireRate", number(MINUTE / interval)),
        ("BulletsPerShot", number(for_each_point)),
        ("BodyDamage", number(weapon.damage.body * merged)),
        ("HeadDamage", number(weapon.damage.head * merged)),
    ];
    if let Some(magazine) = weapon.magazine {
        records.extend(magazine_records(magazine, weapon.bullets / merged, reasons));
    }
    if let Some(projectile) = weapon.projectile {
        records.extend([
            ("WeaponType", text("PROJECTILE")),
            ("ProjectileVelocity", number(projectile.speed)),
            ("ProjectileGravityScale", number(projectile.gravity)),
            ("ProjectileSplashRange", number(projectile.explosion_radius)),
            ("ProjectileShowTrails?", Value::Bool(projectile.has_trail)),
            (
                "ProjectileBulletRenderScale",
                number(projectile.radius / PROJECTILE_RADIUS),
            ),
        ]);
    }
    records.extend(aim_records(weapon));
    records.extend(crate::weapon::aiming::write::records(weapon, reasons));
    records
}

/// Returns the records of a magazine for shots with a number of bullets, which all take one round.
/// A hit or a kill fills all of it again if its switch is on, and else puts back a whole number of
/// bullets.
fn magazine_records(
    magazine: Magazine,
    bullets: f64,
    reasons: &mut Vec<&'static str>,
) -> Vec<NamedValue> {
    let rounds = magazine.shots.floor().max(1.0) * bullets;
    let mut records = vec![
        ("InfiniteAmmo?", Value::Bool(false)),
        ("AmmoCount", number(rounds)),
        ("ReloadTime", number(magazine.reload_time)),
    ];
    let refills = [magazine.shots_per_hit, magazine.shots_per_kill];
    for (back, [switch, amount]) in refills.into_iter().zip(REFILLS) {
        let back = back * bullets;
        let is_all = back >= rounds;
        records.push((switch, Value::Bool(is_all)));
        if back > 0.0 && !is_all {
            records.push((amount, Value::Int(back.round() as i32)));
            if back.fract() != 0.0 {
                reasons.push("Aimbeast only puts back whole bullets");
            }
        }
    }
    records
}

/// Returns the records for the spread and the recoil of a weapon that has any.
fn aim_records(weapon: &Weapon) -> Vec<NamedValue> {
    let mut records = Vec::new();
    if weapon.spread.standing > 0.0 || weapon.spread.moving > 0.0 {
        let spread = |degrees: f64| number(degrees * SPREAD_PER_DEGREE);
        records.extend([
            ("Spread", spread(weapon.spread.standing)),
            ("SpreadMoving", spread(weapon.spread.moving)),
            ("SpreadCrouch", number(1.0)),
        ]);
    }
    if let Some(recoil) = weapon.recoil {
        records.extend([
            ("EnableRecoil?", Value::Bool(true)),
            ("MinRecoilVerticalStrength", number(recoil.up.min)),
            ("MaxRecoilVerticalStrength", number(recoil.up.max)),
            ("MinRecoilHorizontalStrength", number(recoil.sideways.min)),
            ("MaxRecoilHorizontalStrength", number(recoil.sideways.max)),
            ("ResetRecoil?", Value::Bool(recoil.returns)),
        ]);
    }
    records
}
