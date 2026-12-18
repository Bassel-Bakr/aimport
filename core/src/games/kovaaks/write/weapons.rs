//! Writes the weapons (docs/kovaaks-sce-format.md, section 4.6).

use super::bodies::vector;
use super::format_number;
use super::sections::{Pair, Sections, show};
use super::templates::WEAPON;
use crate::games::kovaaks::OUT_OF_REACH;
use crate::model::Sourced;
use crate::model::profiles::{Falloff, Projectile, Weapon};
use crate::report::Report;

/// Shortest time in seconds between two shots that is written.
const SHORTEST_INTERVAL: f64 = 0.001;

/// Tells whether a weapon only does damage to heads.
pub(super) fn hits_only_heads(weapon: &Weapon) -> bool {
    weapon.damage.body == 0.0 && weapon.damage.head > 0.0
}

/// Writes the weapons of the player and returns their names. They can hit heads
/// if that matters, also because bots only take headshots.
pub(super) fn write(
    weapons: &[Sourced<Weapon>],
    only_headshots: bool,
    sections: &mut Sections,
    report: &mut Report,
) -> Vec<String> {
    let names = weapons.iter().map(|weapon| {
        let pairs = settings(&weapon.value, only_headshots);
        let name = sections.add(&WEAPON, &weapon.value.name, pairs);
        report.add_value(weapon, Some(show(&WEAPON, &name)), &[]);
        name
    });
    names.collect()
}

/// Returns the settings of a weapon that differ from the template.
fn settings(weapon: &Weapon, only_headshots: bool) -> Vec<Pair> {
    let category = if weapon.is_automatic {
        "FullyAuto"
    } else {
        "SemiAuto"
    };
    let interval = weapon.shot_interval.max(SHORTEST_INTERVAL);
    let reach = weapon.reach.unwrap_or(OUT_OF_REACH);
    let mut pairs = vec![
        ("Category", category.to_owned()),
        ("ShotsPerClick", whole(weapon.bullets.max(1.0))),
        ("TimeBetweenShots", format_number(interval)),
        ("MaxHitscanRange", format_number(reach)),
    ];
    pairs.extend(damage(weapon, only_headshots));
    pairs.extend(aim(weapon));
    if let Some(magazine) = weapon.magazine {
        let reload_time = format_number(magazine.reload_time);
        pairs.extend([
            ("MagazineMax", whole(magazine.shots.max(1.0))),
            ("ReloadTimeFromEmpty", reload_time.clone()),
            ("ReloadTimeFromPartial", reload_time),
            ("AmmoReloadedOnKill", whole(magazine.shots_per_kill)),
        ]);
    }
    if let Some(bullet) = weapon.projectile {
        pairs.extend(projectile(bullet, weapon.damage.body));
    }
    pairs
}

/// Writes a number without a fraction.
fn whole(number: f64) -> String {
    format!("{:.0}", number.round())
}

/// Returns the settings for bullets that fly and may explode.
fn projectile(bullet: Projectile, damage: f64) -> Vec<Pair> {
    let speed = vector([bullet.speed, 0.0, 0.0]);
    let explodes = (bullet.explosion_radius > 0.0).to_string();
    let mut pairs = vec![
        ("Type", "Projectile".to_owned()),
        ("MuzzleVelocityMin", speed.clone()),
        ("MuzzleVelocityMax", speed),
        ("Explosive", explodes.clone()),
        ("ExplodesOnContactWithEnemy", explodes.clone()),
        ("ExplodesOnContactWithWorld", explodes),
    ];
    let numbers = [
        ("GravityScale", bullet.gravity),
        ("ProjectileEnemyHitRadius", bullet.radius),
        ("Radius", bullet.explosion_radius),
        ("DamageAtCenter", damage),
        ("DamageAtEdge", damage),
    ];
    pairs.extend(numbers.map(|(key, value)| (key, format_number(value))));
    pairs
}

/// Returns the settings for the damage. If only the head takes any, the bots say
/// so.
fn damage(weapon: &Weapon, only_headshots: bool) -> Vec<Pair> {
    let damage = weapon.damage;
    let body = if hits_only_heads(weapon) {
        damage.head
    } else {
        damage.body
    };
    let factor = if body > 0.0 { damage.head / body } else { 1.0 };
    let falloff = weapon.falloff.unwrap_or(Falloff {
        start: OUT_OF_REACH,
        end: OUT_OF_REACH,
        damage: body,
    });
    let hits_heads = only_headshots || factor != 1.0;
    let numbers = [
        ("DamagePerShot", body),
        ("HeadshotMultiplier", factor),
        ("DamageFalloffStartDistance", falloff.start),
        ("DamageFalloffStopDistance", falloff.end),
        ("DamageAtMaxRange", falloff.damage),
    ];
    let mut pairs = numbers
        .map(|(key, value)| (key, format_number(value)))
        .to_vec();
    pairs.push(("HeadshotCapable", hits_heads.to_string()));
    pairs
}

/// Returns the settings for where shots go, which does not depend on crouching or
/// on aiming down the sights.
fn aim(weapon: &Weapon) -> Vec<Pair> {
    let spread = |angle: f64| {
        if angle > 0.0 {
            let angle = format_number(angle);
            format!("1.0,1.0,{angle},{angle}")
        } else {
            "1.0,1.0,-1.0,0.0".to_owned()
        }
    };
    let standing = ["SpreadSSA", "SpreadSCA", "SpreadSSH", "SpreadSCH"];
    let moving = ["SpreadMSA", "SpreadMCA", "SpreadMSH", "SpreadMCH"];
    let standing = standing.map(|key| (key, spread(weapon.spread.standing)));
    let moving = moving.map(|key| (key, spread(weapon.spread.moving)));
    let mut pairs = [standing, moving].concat();
    if let Some(recoil) = weapon.recoil {
        pairs.extend([
            ("MinRecoilUp", format_number(recoil.up.min)),
            ("MaxRecoilUp", format_number(recoil.up.max)),
            ("MinRecoilHoriz", format_number(recoil.sideways.min)),
            ("MaxRecoilHoriz", format_number(recoil.sideways.max)),
            ("RecoilAutoReset", recoil.returns.to_string()),
        ]);
    }
    pairs
}
