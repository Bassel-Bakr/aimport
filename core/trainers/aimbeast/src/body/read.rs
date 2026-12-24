//! Reads the player from a `.char` file, and the weapon from a `.weap` file.

use crate::body::write::MINUTE;
use crate::body::write::REFILLS;
use crate::body::write::SPREAD_PER_DEGREE;
use crate::file::files::Files;
use crate::file::files::Losses;
use crate::file::files::Profile;
use crate::file::presets::CHARACTER_RECORDS;
use crate::file::presets::WEAPON_RECORDS;
use crate::file::schema::CHARACTER;
use crate::file::schema::WEAPON;
use crate::map::write::EYE_HEIGHT;
use crate::map::write::HALF_PLAYER;
use crate::reaction::knockback::SPEED;
use contracts::model::HitDamage;
use contracts::model::Sourced;
use contracts::model::profiles::Character;
use contracts::model::profiles::Directions;
use contracts::model::profiles::Hitbox;
use contracts::model::profiles::Knockback;
use contracts::model::profiles::Magazine;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Player;
use contracts::model::profiles::Projectile;
use contracts::model::profiles::Range;
use contracts::model::profiles::Recoil;
use contracts::model::profiles::Shape;
use contracts::model::profiles::Slowdown;
use contracts::model::profiles::Spread;
use contracts::model::profiles::Weapon;

/// Radius of every player.
pub(crate) const PLAYER_RADIUS: f64 = 26.0;

/// Radius of a projectile with a scale of 1. Its ball looks as big as it is.
pub(crate) const PROJECTILE_RADIUS: f64 = 50.0;

/// Damage of a weapon without a file, which is the health of a new bot.
const PLAIN_DAMAGE: f64 = 100.0;

/// Version of a weapon from which it takes another time to reload each time, as files store it.
const RELOAD_RANGE: f64 = 2.1_f32 as f64;

/// Records of a character that the model has no place for.
const CHARACTER_LOSSES: Losses = &[
    ("the player's leaps are not converted yet", &["EnableLeap?"]),
    (
        "the player cannot take over a bot anymore",
        &["EnablePossession?"],
    ),
];

/// Records of a weapon that the model has no place for.
const WEAPON_LOSSES: Losses = &[(
    "what a hit does to the aim of a bot is not converted yet",
    &["AimPunchBody", "AimPunchHead"],
)];

/// What the player can do besides standing and shooting from the hip.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stances {
    /// Whether the player can aim down sights.
    pub aims: bool,
    /// Whether the player can crouch.
    pub crouches: bool,
}

/// Reads the player with the weapon, as the files have them.
pub(crate) fn read(name: &str, stances: Stances, files: &mut Files) -> Sourced<Player> {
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
        clear_view: None,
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
        hit_pause: 0.0,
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
            air_friction: 0.0,
            keeps_direction: false,
            gravity: profile.number("GravityScale"),
            jump_speed: profile.number("JumpVelocity"),
            air_jumps: None,
            keeps_jumping: false,
            fall_speed: None,
            step_height: profile.number("MaxStepHeight"),
            steepest_slope: profile.number("MaxWalkableAngle"),
            bounces: false,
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
    let is_automatic = category == "FULL AUTO";
    let bullets = profile.number("BulletsPerShot").round().max(1.0);
    let rounds = if is_automatic { 1.0 } else { bullets };
    let aiming = crate::weapon::aiming::read::read(profile, rounds);
    let (bullets, rounds) = match aiming.places.len() {
        0 => (bullets, rounds),
        places => (places as f64, places as f64),
    };
    let magazine = (!profile.flag("InfiniteAmmo?")).then(|| magazine(profile, rounds));
    let reload = reload_time(profile);
    if magazine.is_some() && reload.min != reload.max {
        caveats.push("it takes another time to reload each time in Aimbeast");
    }
    let spread = Spread {
        standing: profile.number("Spread") / SPREAD_PER_DEGREE,
        moving: profile.number("SpreadMoving") / SPREAD_PER_DEGREE,
    };
    caveats.extend(spread_caveat(profile, stances));
    let has_recoil = profile.flag("EnableRecoil?") && aiming.pattern.is_none();
    let recoil = has_recoil.then(|| recoil(profile));
    let knockback = knockback(profile);
    let is_explosive = is_projectile && profile.number("ProjectileSplashRange") > 0.0;
    if is_explosive && knockback.is_some() && profile.flag("ProjectileScaleKnockbackForce?") {
        caveats.push("its explosions push as hard at any distance");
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
        bullets,
        shot_interval: MINUTE / profile.number("FireRate").max(1.0),
        is_automatic,
        magazine,
        projectile: is_projectile.then(|| Projectile {
            speed: profile.number("ProjectileVelocity"),
            gravity: profile.number("ProjectileGravityScale"),
            radius: PROJECTILE_RADIUS * profile.number("ProjectileBulletRenderScale"),
            explosion_radius: profile.number("ProjectileSplashRange"),
            has_trail: profile.flag("ProjectileShowTrails?"),
        }),
        spread,
        recoil,
        knockback,
        stun: None,
        slowdown: slowdown(profile),
        aiming,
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
/// C-005). Projectiles stay as they are, because for them the place of the bot decides.
pub(crate) fn split_knockback(player: &mut Player) -> [f64; 2] {
    let weapons = player.weapons.iter_mut().map(|weapon| &mut weapon.value);
    let mut rays = weapons.filter(|weapon| weapon.projectile.is_none());
    let Some(knockback) = rays.find_map(|weapon| weapon.knockback.as_mut()) else {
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

/// Reads the magazine of a weapon whose shots take a number of rounds. A hit or a kill may fill all
/// of it again, or put back some bullets.
fn magazine(profile: &Profile, rounds: f64) -> Magazine {
    let shots = (profile.number("AmmoCount") / rounds).round().max(1.0);
    let [shots_per_hit, shots_per_kill] = REFILLS.map(|[switch, amount]| {
        if profile.flag(switch) {
            shots
        } else {
            profile.number(amount) / rounds
        }
    });
    Magazine {
        shots,
        reload_time: reload_time(profile).mean(),
        shots_per_hit,
        shots_per_kill,
    }
}

/// Reads how long it takes to reload. Older weapons always take the shortest time.
fn reload_time(profile: &Profile) -> Range {
    let is_range = profile.number("GameVersion") >= RELOAD_RANGE;
    let max = if is_range {
        "ReloadTimeMax"
    } else {
        "ReloadTime"
    };
    profile.range("ReloadTime", max)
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
