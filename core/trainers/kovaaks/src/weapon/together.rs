//! Makes one weapon of those that shoot together, or picks the one that counts.

use crate::file::kinds::WEAPON;
use crate::file::names::split_names;
use crate::file::profiles::Profiles;
use crate::weapon::hits::{damage, falloff, knockback};
use crate::weapon::read::{is_projectile, projectile};
use crate::weapon::spread::{Growth, PLAYED_FRAME};
use contracts::scenario::profiles::Weapon;
use support::settings::{Settings, parse_number};

/// Distance in cm that a projectile must be able to fly, so that it can hit anybody.
const NEAREST: f64 = 100.0;

/// Part of the time between two shots that the time of another weapon may differ by without being a loss.
const SAME_PAUSE: f64 = 0.2;

/// Reason for a weapon that only shoots in the sights.
pub(crate) const NO_SIGHTS: &str = "it also shoots without aiming down the sights";

/// Reason for two weapons that become one.
pub(crate) const TOGETHER: &str =
    "it and the weapon that shoots with it are one, so a shot counts as one hit";

/// Tells whether the shots of a weapon hurt or push somebody. One that the file does not have may
/// do so.
fn harms(profiles: &Profiles, name: &str) -> bool {
    profiles.section(&WEAPON, name).is_none_or(|section| {
        let profile = WEAPON.read(Some(section));
        let explodes = profile.flag("Explosive") && profile.number("DamageAtCenter") != Some(0.0);
        damage(&profile).body > 0.0 || knockback(&profile).is_some() || explodes
    })
}

/// Returns the weapon that one with these settings shoots in the sights, if its own projectiles vanish before
/// they can hit anybody (docs/porting-followup.md, C-087).
pub(crate) fn only_in_sights<'s>(profiles: &Profiles, profile: &Settings<'s>) -> Option<&'s str> {
    let names = split_names(profile.text("ADSShoot"));
    let name = names
        .first()
        .copied()
        .filter(|name| harms(profiles, name))?;
    let other = WEAPON.read(Some(profiles.section(&WEAPON, name)?));
    let is_only = profile.flag("CanAimDownSight") && vanishes(profile) && !vanishes(&other);
    is_only.then_some(name)
}

/// Returns the weapons that shoot together with one with these settings, if they can become a single one with
/// it, and whether any other second weapon is lost.
pub(crate) fn second_weapons<'a>(
    profiles: &Profiles<'a>,
    profile: &Settings,
) -> (Vec<Settings<'a>>, bool) {
    let read = |key: &str| {
        let names = split_names(profile.text(key)).into_iter();
        let names = names.filter(|name| harms(profiles, name));
        let read = |name| {
            profiles
                .section(&WEAPON, name)
                .map(|it| WEAPON.read(Some(it)))
        };
        names.map(read).collect::<Option<Vec<_>>>()
    };
    let together =
        read("AlsoShoot").filter(|others| others.iter().all(|other| shoot_as_one(profile, other)));
    let is_same = !profile.flag("CanAimDownSight")
        || read("ADSShoot")
            .is_some_and(|others| others.iter().all(|other| do_the_same(profile, other)));
    let is_lost = together.is_none() || !is_same;
    (together.unwrap_or_default(), is_lost)
}

/// Tells whether the projectiles of a weapon vanish before they can hit anybody.
fn vanishes(profile: &Settings) -> bool {
    let time = profile.get("MaxTravelTime").and_then(parse_number);
    let reach = time.map(|time| projectile(profile).speed * time);
    is_projectile(profile) && reach.is_some_and(|reach| reach < NEAREST)
}

/// Tells whether a second weapon hits the same as another one with each of its shots, so that both can become one.
fn shoot_as_one(first: &Settings, second: &Settings) -> bool {
    let pause = |profile: &Settings| profile.number("TimeBetweenShots").unwrap_or_default();
    let is_straight = |key| Growth::read(second.text(key)).last(pause(first), PLAYED_FRAME) == 0.0;
    let are_plain = [first, second].into_iter().all(|profile| {
        !is_projectile(profile)
            && !profile.flag("Explosive")
            && profile.number("ShotsPerClick").unwrap_or(1.0) <= 1.0
            && falloff(profile).is_none()
    });
    let is_ready = pause(second) <= pause(first);
    are_plain && is_ready && ["SpreadSSH", "SpreadMSH"].into_iter().all(is_straight)
}

/// Tells whether the hits of a weapon do the same as those of another one, about as often.
fn do_the_same(first: &Settings, second: &Settings) -> bool {
    let pause = |profile: &Settings| profile.number("TimeBetweenShots").unwrap_or_default();
    let hits = |profile: &Settings| {
        let bullets = profile.number("ShotsPerClick").unwrap_or(1.0).max(1.0);
        (damage(profile), knockback(profile), bullets)
    };
    let are_plain = [first, second]
        .into_iter()
        .all(|profile| !is_projectile(profile) && !profile.flag("Explosive"));
    let is_as_fast = (pause(second) - pause(first)).abs() <= pause(first) * SAME_PAUSE;
    are_plain && is_as_fast && hits(first) == hits(second)
}

/// Adds the damage and the push of a second weapon to a weapon that shoots at the same time.
pub(crate) fn add_weapon(weapon: &mut Weapon, second: &Settings) {
    let damage = damage(second);
    weapon.damage.body += damage.body;
    weapon.damage.head += damage.head;
    weapon.knockback = match (weapon.knockback, knockback(second)) {
        (Some(own), Some(other)) => Some(own.and(other)),
        (own, other) => own.or(other),
    };
}
