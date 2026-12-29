//! Reads what a hit does to its target: its damage, and how it pushes and slows it down.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::common::ability::Stream;
use crate::file::kinds::{CHARACTER, WEAPON};
use crate::file::names::split_names;
use crate::file::profiles::Profiles;

use contracts::scenario::HitDamage;
use contracts::scenario::profiles::{Falloff, Knockback, Slowdown};
use support::settings::{Settings, parse_signed};

/// Returns the time between two shots of a weapon, which the game limits as it reads the weapon (0x1411bb960).
pub(crate) fn shot_pause(profile: &Settings) -> f64 {
    let pause = profile.signed("TimeBetweenShots");
    pause.max(KOVAAKS.weapon.shortest_pause)
}

/// Reads the damage of a bullet.
pub(crate) fn damage(profile: &Settings) -> HitDamage {
    let body = profile.number("DamagePerShot").unwrap_or_default();
    let factor = if profile.flag("HeadshotCapable") {
        profile.number("HeadshotMultiplier").unwrap_or(1.0)
    } else {
        1.0
    };
    HitDamage {
        body,
        head: body * factor,
    }
}

/// Reads how a weapon loses damage, if that starts within reach.
pub(crate) fn falloff(profile: &Settings) -> Option<Falloff> {
    let number = |key| profile.number(key).unwrap_or_default();
    let falloff = Falloff {
        start: number("DamageFalloffStartDistance"),
        end: number("DamageFalloffStopDistance"),
        damage: profile.number("DamageAtMaxRange")?,
    };
    let matters =
        falloff.start < KOVAAKS.weapon.out_of_reach && falloff.damage != number("DamagePerShot");
    matters.then_some(falloff)
}

/// Reads how a hit pushes its target. Only a part of that depends on the damage
/// (docs/porting-followup.md, C-009).
pub(crate) fn knockback(profile: &Settings) -> Option<Knockback> {
    let damage = damage(profile);
    let level = ["FlatKnockbackHorizontalMin", "FlatKnockbackHorizontal"];
    let up = ["FlatKnockbackVerticalMin", "FlatKnockbackVertical"];
    let knockback = Knockback {
        ground: damage.body * profile.signed("KnockbackFactor"),
        air: damage.body * profile.signed("KnockbackFactorAir"),
        head_factor: if damage.body != 0.0 {
            damage.head / damage.body
        } else {
            1.0
        },
        level: profile.range(level[0], level[1]),
        up: profile.range(up[0], up[1]),
    };
    knockback.if_any()
}

/// Reads how a hit slows down its target. It only does that if both factors are below 1.
pub(crate) fn slowdown(profile: &Settings) -> Option<Slowdown> {
    let time = profile.number("TaggingDuration")?;
    let factor = profile.number("TaggingHitFactor")?;
    let least = profile.number("TaggingMaxFactor")?;
    let slows = time > 0.0 && factor < 1.0 && least < 1.0;
    slows.then_some(Slowdown::Gradual {
        factor,
        least,
        time,
    })
}

/// Returns how the first weapon of the player shoots while the button is held, if it goes on then.
pub(crate) fn stream(profiles: &Profiles, top: &Settings) -> Option<Stream> {
    let weapon = first_weapon(profiles, top)?;
    let number = |key| weapon.number(key).unwrap_or_default();
    is_held(&weapon).then(|| Stream {
        damage: number("DamagePerShot") * number("ShotsPerClick").max(1.0),
        interval: shot_pause(&weapon),
    })
}

/// Tells whether misses right after a kill do not count, which only automatic weapons have
/// (docs/porting-followup.md, C-028).
pub(crate) fn forgives_misses(profiles: &Profiles, top: &Settings) -> bool {
    let time = top.number("OvershotProtectionTimer").unwrap_or_default();
    time > 0.0 && first_weapon(profiles, top).is_some_and(|weapon| is_held(&weapon))
}

/// Tells whether a weapon goes on shooting while the button is held.
fn is_held(weapon: &Settings) -> bool {
    weapon.text("Category").eq_ignore_ascii_case("FullyAuto")
}

/// Returns the settings of the first weapon of the player.
fn first_weapon<'a>(profiles: &Profiles<'a>, top: &Settings<'a>) -> Option<Settings<'a>> {
    let name = top.text("PlayerProfile");
    let character = CHARACTER.read(Some(profiles.section(&CHARACTER, name)?));
    let weapons = split_names(character.text("WeaponProfileNames"));
    Some(WEAPON.read(Some(profiles.section(&WEAPON, weapons.first()?)?)))
}

/// Tells whether the first hit of the player always kills a target with so much health.
pub(crate) fn kills_at_once(profiles: &Profiles, top: &Settings, health: f64) -> bool {
    hit_damage(profiles, top).is_some_and(|damage| damage.body >= health)
}

/// Returns the damage of the player's hits, if it is always the same: one
/// weapon, no abilities, no explosions, no charging and no damage lost to
/// distance.
pub(crate) fn hit_damage(profiles: &Profiles, top: &Settings) -> Option<HitDamage> {
    let name = top.text("PlayerProfile");
    let character = CHARACTER.read(Some(profiles.section(&CHARACTER, name)?));
    let weapons = split_names(character.text("WeaponProfileNames"));
    let name = weapons.first()?;
    let weapon = WEAPON.read(Some(profiles.section(&WEAPON, name)?));
    let number = |key| weapon.get(key).and_then(parse_signed);
    let body = number("DamagePerShot")?;
    let one_weapon = weapons.iter().all(|other| other.eq_ignore_ascii_case(name))
        && split_names(character.text("AbilityProfileNames")).is_empty()
        && split_names(weapon.text("AlsoShoot")).is_empty()
        && split_names(weapon.text("ADSShoot")).is_empty();
    let loses_damage = number("DamageAtMaxRange") != Some(body)
        && number("DamageFalloffStartDistance")
            .is_none_or(|start| start < KOVAAKS.weapon.out_of_reach);
    let varies = weapon.flag("Explosive") || weapon.text("Category") == "Charge";
    let head = if weapon.flag("HeadshotCapable") {
        body * number("HeadshotMultiplier")?
    } else {
        body
    };
    (one_weapon && !loses_damage && !varies).then_some(HitDamage { body, head })
}
