//! Writes what a bot shoots at the player as a weapon of its own (docs/porting-followup.md, C-056).

use std::error::Error;

use crate::body::write::weapon_records;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::Parts;
use crate::file::parts::number;
use crate::file::parts::scenario_text;
use crate::file::presets::WEAPON_RECORDS;
use crate::file::schema::WEAPON;
use crate::reaction::knockback::SPEED;
use crate::write::bots::FRAME;
use contracts::model::Sourced;
use contracts::model::profiles::Gun;
use contracts::model::profiles::Knockback;
use contracts::model::profiles::Range;
use contracts::report::Report;

/// Chance of a shot to hit in every known file, for a bot whose chance is not known.
const USUAL_CHANCE: f64 = 0.35;

/// Reason for a bot that first reacts to the sight of the player.
const AT_ONCE: &str =
    "an Aimbeast bot shoots as soon as it sees the player, without time to react or to turn";

/// Reason for a bot that always hits.
const NO_MISS: &str = "each shot hits, even while the player moves fast";

/// Reason for a bot that sometimes misses.
const GUESS: &str = "Aimbeast bots hit by chance, and how often this one does is a guess of 35%";

/// Reason for a weapon that pushes in another direction than along its shots.
const ALONG: &str = "its hits push the player along the shot, equally hard each time";

/// Reason for a weapon whose shots explode.
const EXPLOSIONS: &str = "its explosions do the same damage at any distance";

/// Writes the weapon of a bot, and returns the records with which the bot shoots it.
pub(crate) fn write(
    gun: &Sourced<Gun>,
    parts: &mut Parts,
    report: &mut Report,
) -> Result<Vec<NamedValue>, Box<dyn Error>> {
    let Gun { weapon, chance, .. } = &gun.value;
    let mut reasons = losses(&gun.value);
    let mut changes = weapon_records(weapon, &mut reasons);
    changes.extend(weapon.knockback.iter().flat_map(pushes));
    let name = parts.add(&WEAPON, &weapon.name, &WEAPON_RECORDS, changes)?;
    let target = format!("CanShoot? = true, {name}.{}", WEAPON.extension);
    report.add_value(gun, Some(target), &reasons);
    Ok(vec![
        ("CanShoot?", Value::Bool(true)),
        ("Weapon", scenario_text(&name)),
        (
            "AverageAccuracy",
            number(100.0 * chance.unwrap_or(USUAL_CHANCE)),
        ),
        ("AverageCritRate", number(0.0)),
    ])
}

/// Returns the records of a weapon for how hard its hits push the player.
fn pushes(knockback: &Knockback) -> [NamedValue; 2] {
    let level = knockback.level.mean();
    [
        (
            "GroundKnockback",
            number((knockback.ground + level) / SPEED),
        ),
        ("AirKnockback", number((knockback.air + level) / SPEED)),
    ]
}

/// Says what a bot cannot do like the one with this gun.
fn losses(gun: &Gun) -> Vec<&'static str> {
    let weapon = &gun.weapon;
    let pushes = weapon.knockback.unwrap_or_default();
    let has_other_way = [pushes.level, pushes.up]
        .iter()
        .any(|it| *it != Range::default());
    let bullet = weapon.projectile;
    let losses = [
        (gun.delay.max > FRAME, AT_ONCE),
        (gun.chance.is_some(), NO_MISS),
        (gun.chance.is_none(), GUESS),
        (has_other_way, ALONG),
        (
            bullet.is_some_and(|it| it.explosion_radius > 0.0),
            EXPLOSIONS,
        ),
    ];
    let losses = losses.into_iter().filter(|(is_lost, _)| *is_lost);
    losses.map(|(_, reason)| reason).collect()
}
