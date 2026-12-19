//! Reads the player from a `.char` file, and the weapon from a `.weap` file.

use super::{MINUTE, SPREAD_PER_DEGREE};
use crate::games::aimbeast::bots::knockback::SPEED;
use crate::games::aimbeast::files::{Files, Losses, Profile};
use crate::games::aimbeast::map::{EYE_HEIGHT, HALF_PLAYER};
use crate::games::aimbeast::presets::{CHARACTER_RECORDS, WEAPON_RECORDS};
use crate::games::aimbeast::schema::{CHARACTER, WEAPON};
use crate::model::profiles::{
    Character, Directions, Hitbox, Knockback, Magazine, Movement, Player, Projectile, Range,
    Recoil, Shape, Slowdown, Spread, Weapon,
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
        "what a hit does to the aim of a bot is not converted yet",
        &["AimPunchBody", "AimPunchHead"],
    ),
];

/// What the player can do besides standing and shooting from the hip.
#[derive(Debug, Clone, Copy)]
pub(in crate::games::aimbeast) struct Stances {
    /// Whether the player can aim down sights.
    pub aims: bool,
    /// Whether the player can crouch.
    pub crouches: bool,
}

/// Reads the player with the weapon, as the files have them.
pub(in crate::games::aimbeast) fn read(
    name: &str,
    stances: Stances,
    files: &mut Files,
) -> Sourced<Player> {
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
        weapons: vec![read_weapon(&weapon, stances, files)],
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
        knockback: 0.0,
        movement: Movement {
            speed: profile.number("MovSpeed"),
            directions: Directions::default(),
            crouch_speed: profile.number("CrouchMovSpeed"),
            acceleration: profile.number("MovAcceleration"),
            friction: profile.number("GroundFriction"),
            braking_friction: profile.number("BrakingFriction"),
            braking_deceleration: profile.number("BrakingDeceleration"),
            air_control: profile.number("AirControl"),
            keeps_direction: false,
            gravity: profile.number("GravityScale"),
            jump_speed: profile.number("JumpVelocity"),
            air_jumps: None,
            keeps_jumping: false,
            fall_speed: None,
            step_height: profile.number("MaxStepHeight"),
            flight: None,
            jetpack: None,
        },
    }
}

/// Reads a weapon. One without a file kills a new bot with one shot.
fn read_weapon(name: &str, stances: Stances, files: &mut Files) -> Sourced<Weapon> {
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
    caveats.extend(spread_caveat(profile, stances));
    let recoil = profile.flag("EnableRecoil?").then(|| recoil(profile));
    if recoil.is_some() {
        caveats.push("the strength of the recoil is an estimate");
    }
    let knockback = knockback(profile);
    if is_projectile && knockback.is_some() {
        caveats.push("how hard its projectiles push a bot is not known, so they do not");
    }
    if profile.flag("SlowEnemyOnHit?") && profile.number("SlowEnemyOnHitAmount") > 1.0 {
        caveats.push("hits do not make a bot faster");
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
        knockback: knockback.filter(|_| !is_projectile),
        stun: None,
        slowdown: slowdown(profile),
    };
    profile.sourced(weapon, caveats)
}

/// Reads how a hit pushes a bot, which does not depend on the damage.
fn knockback(profile: &Profile) -> Option<Knockback> {
    let knockback = Knockback {
        ground: SPEED * profile.signed("GroundKnockback"),
        air: SPEED * profile.signed("AirKnockback"),
        head_factor: 1.0,
        ..Knockback::default()
    };
    knockback.if_any()
}

/// Reads how a hit slows down a bot, if it does.
fn slowdown(profile: &Profile) -> Option<Slowdown> {
    let part = profile.number("SlowEnemyOnHitAmount");
    let time = profile.number("SlowEnemyOnHitDuration");
    let slows = profile.flag("SlowEnemyOnHit?") && part < 1.0 && time > 0.0;
    slows.then_some(Slowdown::Steady { part, time })
}

/// Makes the player's weapon push equally hard on the ground and in the air. Returns how
/// strongly it pushes a bot whose target appears at the height of its body, and any other
/// bot. Only that decides it in the game, wherever the bot is later (docs/porting-followup.md,
/// C-005).
pub(in crate::games::aimbeast) fn split_knockback(player: &mut Player) -> [f64; 2] {
    let mut weapons = player.weapons.iter_mut();
    let Some(knockback) = weapons.find_map(|weapon| weapon.value.knockback.as_mut()) else {
        return [1.0; 2];
    };
    let speeds = [knockback.ground, knockback.air];
    let speed = if speeds[0] == 0.0 {
        speeds[1]
    } else {
        speeds[0]
    };
    knockback.ground = speed;
    knockback.air = speed;
    speeds.map(|own| own / speed)
}

/// Says that the spread is always the same, if aiming down sights or crouching
/// changes it in Aimbeast (docs/porting-followup.md, C-003).
fn spread_caveat(profile: &Profile, stances: Stances) -> Option<&'static str> {
    let mut spreads = ["Spread", "SpreadMoving"].iter();
    let has_spread = spreads.any(|key| profile.number(key) > 0.0);
    let Stances { aims, crouches } = stances;
    let mut factors = [
        ("SpreadADS", aims),
        ("SpreadCrouch", crouches),
        ("SpreadADSCrouch", aims && crouches),
    ]
    .into_iter();
    let changes = factors.any(|(key, can_happen)| can_happen && profile.number(key) != 1.0);
    (has_spread && changes)
        .then_some("its spread does not change while aiming down sights or crouching yet")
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
