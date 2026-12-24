//! Writes the weapon of the player as records of a `.weap` file (docs/aimbeast-sgo-format.md, section 8).

use crate::common::weapons::SHORTEST_INTERVAL;
use crate::common::weapons::merged_bullets;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use crate::file::parts::text;
use crate::weapon::aiming;
use crate::weapon::read::PROJECTILE_RADIUS;
use contracts::model::profiles::Magazine;
use contracts::model::profiles::Weapon;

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

/// Returns the records of a weapon that differ from the table, and adds the
/// reasons for what is not the same.
pub(crate) fn records(weapon: &Weapon, reasons: &mut Vec<&'static str>) -> Vec<NamedValue> {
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
    records.extend(aiming::write::records(weapon, reasons));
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
