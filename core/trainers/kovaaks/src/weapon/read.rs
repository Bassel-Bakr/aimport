//! Reads the weapons of the player and the bots (docs/kovaaks-sce-format.md, section 4.6).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::common::engine::pull;
use crate::file::kinds::WEAPON;
use crate::file::profiles::Profiles;
use crate::file::text::parse_vector;
use crate::weapon::aiming;
use crate::weapon::hits::{damage, falloff, knockback, shot_pause, slowdown};
use crate::weapon::spread::Growth;
use crate::weapon::together::{NO_SIGHTS, TOGETHER, add_weapon, only_in_sights, second_weapons};
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Magazine, Projectile, Range, Recoil, Spread, Weapon};
use support::settings::Settings;

/// Reason for a weapon whose projectiles take over the speed of who shoots them.
pub(crate) const CARRIED: &str =
    "its projectiles do not take over the speed of the one who shoots them";

/// Reason for a weapon that never has a shot.
const EMPTY: &str =
    "its magazine has room for less than no shots, so it never shoots in the source";

/// Reason for a weapon whose reload never ends.
const UNLOADED: &str =
    "its reload never ends in the source, so it only has the shots of one magazine there";

/// Reason for a weapon whose shots never come.
const NEVER: &str =
    "its shots wait for a time below 0, which never ends, so it never shoots in the source";

/// Reason for a weapon that shoots to the back.
const BEHIND: &str = "its shots end behind the shooter in the source, so they hit nobody in front";

/// Returns the reasons for a weapon with a magazine, a delay or a reach below 0 (0x1410954d0, 0x141089360 and 0x14108cee0).
fn failures(profile: &Settings) -> impl Iterator<Item = &'static str> {
    let is_below = |key| profile.signed(key) < 0.0;
    let loads = profile.signed("MagazineMax") > 0.0 && profile.signed("AmmoPerShot") > 0.0;
    let failures = [
        (is_below("MagazineMax"), EMPTY),
        (loads && is_below("ReloadTimeFromEmpty"), UNLOADED),
        (is_below("DelayBeforeShot"), NEVER),
        (
            !is_projectile(profile) && is_below("MaxHitscanRange"),
            BEHIND,
        ),
    ];
    failures
        .into_iter()
        .filter_map(|(is_so, reason)| is_so.then_some(reason))
}

/// Tells whether the projectiles of a weapon take over the speed of a character that can have one.
pub(crate) fn is_carried(weapon: &Settings, body: &Settings) -> bool {
    let share = weapon.number("InheritOwnerVelocity").unwrap_or_default();
    is_projectile(weapon) && share != 0.0 && body.number("MaxSpeed") != Some(0.0)
}

/// Reads a weapon of a character with these settings.
pub(crate) fn read(
    profiles: &Profiles,
    name: &str,
    named_by: &[String],
    player: &Settings,
) -> Sourced<Weapon> {
    let found = profiles.find(&WEAPON, name, named_by);
    let profile = &found.value;
    if let Some(other) = only_in_sights(profiles, profile) {
        let other = read(profiles, other, named_by, player);
        return other.with(&found).caveat(NO_SIGHTS);
    }
    let is_projectile = is_projectile(profile);
    let number = |key| profile.number(key).unwrap_or_default();
    let shots = |key| number(key) / number("AmmoPerShot").max(1.0);
    let reach = number("MaxHitscanRange").max(0.0);
    let pause = shot_pause(profile);
    let recoil = recoil(profile, pause);
    let has_recoil = recoil.up != Range::default() || recoil.sideways != Range::default();
    let growths = |keys: [&str; 2]| {
        let [standing, moving] = keys.map(|key| Growth::read(profile.text(key)));
        [standing, moving.or_standing(standing)]
    };
    let angles = |growths: &[Growth; 2]| {
        growths
            .each_ref()
            .map(|it| it.last(pause, KOVAAKS.weapon_spread.played_frame))
    };
    let upright = growths(["SpreadSSH", "SpreadMSH"]);
    let [standing, moving] = angles(&upright);
    let crouched = angles(&growths(["SpreadSCH", "SpreadMCH"]));
    let in_sights = angles(&growths(["SpreadSSA", "SpreadMSA"]));
    let spreads =
        [[standing, moving], in_sights].map(|[standing, moving]| Spread { standing, moving });
    let aiming = aiming::read(profile, profiles.section(&WEAPON, name), spreads);
    let (seconds, loses_other) = second_weapons(profiles, profile);
    let aiming_losses = aiming::losses(profile, &aiming, spreads, loses_other);
    let mut weapon = Weapon {
        name: name.to_owned(),
        damage: damage(profile),
        falloff: falloff(profile),
        reach: (!is_projectile && reach < KOVAAKS.weapon.out_of_reach).then_some(reach),
        bullets: number("ShotsPerClick").max(1.0),
        shot_interval: pause,
        is_automatic: profile.text("Category").eq_ignore_ascii_case("FullyAuto"),
        magazine: (shots("MagazineMax") > 0.0 && number("AmmoPerShot") > 0.0).then(|| Magazine {
            shots: shots("MagazineMax"),
            reload_time: number("ReloadTimeFromEmpty").max(0.0),
            shots_per_hit: 0.0,
            shots_per_kill: shots("AmmoReloadedOnKill").max(0.0),
        }),
        projectile: is_projectile.then(|| projectile(profile)),
        spread: spreads[0],
        recoil: has_recoil.then_some(recoil),
        knockback: knockback(profile),
        stun: Some(number("StunDuration")).filter(|time| *time > 0.0),
        slowdown: slowdown(profile),
        aiming,
    };
    for second in &seconds {
        add_weapon(&mut weapon, second);
    }
    let is_charged = profile.text("Category") == "Charge";
    let grows = upright
        .iter()
        .any(|it| it.last(pause, KOVAAKS.weapon_spread.played_frame) > it.first());
    let has_spread = weapon.spread != Spread::default();
    let is_square = has_spread && !profile.flag("CircularSpread");
    let can_walk = player.number("MaxSpeed") != Some(0.0);
    let mut factors = ["AccelSpeedModifier", "MaxSpeedModifier"].into_iter();
    let slows = can_walk && factors.any(|key| !profile.is_default(key));
    let carried = is_carried(profile, player);
    let failures: Vec<_> = failures(profile).collect();
    let mut weapon = aiming_losses
        .into_iter()
        .chain(failures)
        .fold(found.map(|_| weapon), Sourced::caveat);
    if !seconds.is_empty() {
        weapon = weapon.caveat(TOGETHER);
    }
    if is_charged {
        weapon = weapon.caveat("it shoots at once instead of charging first");
    }
    if grows {
        let caveat = "the spread is always as large as after many shots instead of growing";
        weapon = weapon.caveat(caveat);
    }
    if is_square {
        weapon = weapon.caveat("the spread is a circle instead of a square");
    }
    if player.flag("CanCrouch") && crouched != [standing, moving] {
        weapon = weapon.caveat("the spread stays the same while the player crouches");
    }
    if slows {
        weapon = weapon.caveat("how it changes the player's speed is not converted yet");
    }
    if carried {
        weapon = weapon.caveat(CARRIED);
    }
    weapon
}

/// Reads the recoil of a weapon with this time between its shots. A new shot drops what is left of
/// the last kick.
fn recoil(profile: &Settings, pause: f64) -> Recoil {
    let peak = profile.number("TimeToRecoilPeak").unwrap_or_default();
    let share = if peak > pause { pause / peak } else { 1.0 };
    Recoil {
        up: profile.range("MinRecoilUp", "MaxRecoilUp").times(share),
        sideways: profile
            .range("MinRecoilHoriz", "MaxRecoilHoriz")
            .times(share),
        returns: profile.flag("RecoilAutoReset"),
    }
}

/// Reads what a weapon shoots.
pub(crate) fn projectile(profile: &Settings) -> Projectile {
    let number = |key| profile.number(key).unwrap_or_default();
    let speeds = ["MuzzleVelocityMin", "MuzzleVelocityMax"];
    let speeds = speeds.map(|key| parse_vector(profile.text(key)).length());
    let trails = ["ParticleProjectileTrail", "ProjectileTrail"].map(|key| profile.text(key));
    Projectile {
        speed: Range::new(speeds[0], speeds[1]).mean(),
        gravity: number("GravityScale") * pull(),
        radius: number("ProjectileEnemyHitRadius"),
        explosion_radius: if profile.flag("Explosive") && profile.flag("ExplodesOnContactWithEnemy")
        {
            number("Radius").max(0.0)
        } else {
            0.0
        },
        has_trail: trails
            .into_iter()
            .any(|trail| !["", "None"].contains(&trail)),
    }
}

/// Tells whether a weapon shoots projectiles that take time to fly.
pub(crate) fn is_projectile(profile: &Settings) -> bool {
    profile.text("Type").eq_ignore_ascii_case("Projectile")
}

/// Tells whether a weapon hits nobody: what it shoots does not fly, does not explode, and does not
/// reach far enough.
pub(crate) fn reaches_nobody(weapon: &Settings) -> bool {
    let flies = weapon.text("Type").eq_ignore_ascii_case("Projectile");
    let reach = weapon.number("MaxHitscanRange").unwrap_or_default();
    !flies && !weapon.flag("Explosive") && reach < KOVAAKS.weapon_read.no_reach
}
