//! Reads the player from a `.char` file, and the weapon from a `.weap` file.

use super::{MINUTE, SPREAD_PER_DEGREE};
use crate::games::aimbeast::files::{Files, Losses, Profile};
use crate::games::aimbeast::map::{EYE_HEIGHT, HALF_PLAYER};
use crate::games::aimbeast::presets::{CHARACTER_RECORDS, WEAPON_RECORDS};
use crate::games::aimbeast::schema::{CHARACTER, WEAPON};
use crate::model::profiles::{
    Character, Hitbox, Magazine, Movement, Player, Projectile, Range, Recoil, Shape, Spread, Weapon,
};
use crate::model::{HitDamage, Sourced};

/// Radius of every player.
const PLAYER_RADIUS: f64 = 26.0;

/// Radius that stands for the one of projectiles, which is not known.
const PROJECTILE_RADIUS: f64 = 10.0;

/// Damage of a weapon without a file, which is the health of a new bot.
const PLAIN_DAMAGE: f64 = 100.0;

/// Records of a character that the model has no place for.
const CHARACTER_LOSSES: Losses = &[
    ("the player's leaps are not converted yet", &["EnableLeap?"]),
    (
        "the player cannot take over a bot anymore",
        &["EnablePossession?"],
    ),
    (
        "which slopes the player can walk up is not converted yet",
        &["MaxWalkableAngle"],
    ),
];

/// Records of a weapon that the model has no place for.
const WEAPON_LOSSES: Losses = &[
    (
        "bullets that a hit puts back are not converted yet",
        &["RefillAmmoOnHit?"],
    ),
    (
        "what a hit does to the aim or speed of a bot is not converted yet",
        &["AimPunchBody", "AimPunchHead", "SlowEnemyOnHit?"],
    ),
    (
        "bots are not pushed away by hits yet",
        &["GroundKnockback", "AirKnockback"],
    ),
];

/// Reads the player with the weapon, as the files have them.
pub(in crate::games::aimbeast) fn read(name: &str, files: &mut Files) -> Sourced<Player> {
    let profile = files.load(&CHARACTER, &CHARACTER_RECORDS, name);
    let mut caveats = profile.losses(CHARACTER_LOSSES);
    if ["", "Crouch"].iter().any(|kind| {
        let [walking, aiming] = [format!("{kind}MovSpeed"), format!("ADS{kind}MovSpeed")];
        profile.number(&walking) != profile.number(&aiming)
    }) {
        caveats.push("the player does not slow down while aiming down sights yet");
    }
    let weapon = profile.text("Weapon");
    let player = Player {
        character: character(name, &profile),
        weapons: vec![read_weapon(&weapon, files)],
    };
    profile.sourced(player, caveats)
}

/// Reads the player's body. All players have the same size.
fn character(name: &str, profile: &Profile) -> Character {
    Character {
        name: name.to_owned(),
        hitbox: Hitbox {
            shape: Shape::Cylinder,
            radius: PLAYER_RADIUS,
            height: 2.0 * HALF_PLAYER,
            head: None,
            only_headshots: false,
        },
        eye_height: EYE_HEIGHT,
        health: profile.number("Health"),
        regeneration: 0.0,
        invincible: profile.flag("Invincible?"),
        movement: Movement {
            speed: profile.number("MovSpeed"),
            crouch_speed: profile.number("CrouchMovSpeed"),
            acceleration: profile.number("MovAcceleration"),
            friction: profile.number("GroundFriction"),
            braking_friction: profile.number("BrakingFriction"),
            braking_deceleration: profile.number("BrakingDeceleration"),
            air_control: profile.number("AirControl"),
            gravity: profile.number("GravityScale"),
            jump_speed: profile.number("JumpVelocity"),
            step_height: profile.number("MaxStepHeight"),
            flight: None,
            jetpack: None,
        },
    }
}

/// Reads a weapon. One without a file kills a new bot with one shot.
fn read_weapon(name: &str, files: &mut Files) -> Sourced<Weapon> {
    let profile = &files.load(&WEAPON, &WEAPON_RECORDS, name);
    let damage = |key| {
        if profile.is_plain() {
            PLAIN_DAMAGE
        } else {
            profile.number(key)
        }
    };
    let mut caveats = profile.losses(WEAPON_LOSSES);
    let is_projectile = profile
        .text("WeaponType")
        .eq_ignore_ascii_case("PROJECTILE");
    let category = profile.text("WeaponCategory").to_ascii_uppercase();
    if !["FULL AUTO", "SEMI AUTO"].contains(&category.as_str()) {
        caveats.push("it does not shoot several times for a click yet");
    }
    if is_projectile {
        caveats.push("the size of its projectiles is an estimate");
    }
    let magazine = (!profile.flag("InfiniteAmmo?")).then(|| magazine(profile, &mut caveats));
    let spread = Spread {
        standing: profile.number("Spread") / SPREAD_PER_DEGREE,
        moving: profile.number("SpreadMoving") / SPREAD_PER_DEGREE,
    };
    if spread != Spread::default() {
        caveats.push("the strength of the spread is an estimate");
    }
    let recoil = profile.flag("EnableRecoil?").then(|| recoil(profile));
    if recoil.is_some() {
        caveats.push("the strength of the recoil is an estimate");
    }
    let weapon = Weapon {
        name: name.to_owned(),
        damage: HitDamage {
            body: damage("BodyDamage"),
            head: damage("HeadDamage"),
        },
        falloff: None,
        reach: None,
        bullets: profile.number("BulletsPerShot").round().max(1.0),
        shot_interval: MINUTE / profile.number("FireRate").max(1.0),
        is_automatic: category == "FULL AUTO",
        magazine,
        projectile: is_projectile.then(|| Projectile {
            speed: profile.number("ProjectileVelocity"),
            gravity: profile.number("ProjectileGravityScale"),
            radius: PROJECTILE_RADIUS,
            explosion_radius: profile.number("ProjectileSplashRange"),
        }),
        spread,
        recoil,
    };
    profile.sourced(weapon, caveats)
}

/// Reads the magazine. A kill fills it again if it does anything.
fn magazine(profile: &Profile, caveats: &mut Vec<&'static str>) -> Magazine {
    let shots = profile.number("AmmoCount").floor().max(1.0);
    let refills = profile.flag("RefillAmmoOnKill?");
    if refills {
        caveats.push("that a kill fills the whole magazine is an estimate");
    }
    Magazine {
        shots,
        reload_time: profile.number("ReloadTime"),
        shots_per_kill: if refills { shots } else { 0.0 },
    }
}

/// Reads the recoil.
fn recoil(profile: &Profile) -> Recoil {
    let range = |axis: &str| {
        let [min, max] = ["Min", "Max"].map(|end| format!("{end}Recoil{axis}Strength"));
        Range::new(profile.signed(&min), profile.signed(&max))
    };
    Recoil {
        up: range("Vertical"),
        sideways: range("Horizontal"),
        returns: profile.flag("ResetRecoil?"),
    }
}
