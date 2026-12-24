//! Writes the bodies of the player and the bots as character profiles
//! (docs/kovaaks-sce-format.md, section 4.4).

use crate::HEALTH_STEP;
use crate::common::rise::Rise;
use crate::file::sections::Pair;
use crate::write::format_number;
use contracts::model::profiles::Character;
use contracts::model::profiles::ClearView;
use contracts::model::profiles::Hitbox;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Range;
use contracts::model::profiles::Shape;

/// Number of weapons that a character can carry.
const WEAPONS: usize = 8;

/// Shortest time in seconds before something happens that is written.
const SHORTEST_DELAY: f64 = 0.001;

/// Seconds of fuel, and of new fuel in each second, that never runs out.
const ENDLESS: f64 = 999.0;

/// Lowest limit for the speed of falling that is written, because 0 means none.
const SLOWEST_FALL: f64 = 0.001;

/// Smallest way ahead for each part sideways that is written, because 0 means 1.
const SMALLEST_PART: f64 = 0.01;

/// What a character profile says besides the character itself.
pub(crate) struct Role<'a> {
    /// Names of the weapons.
    pub weapons: &'a [String],
    /// Time before a spawn.
    pub respawn_delay: Range,
    /// Radius around other characters in which it does not appear.
    pub free_radius: f64,
    /// Part of the view of this character in which no other one appears.
    pub clear_view: Option<ClearView>,
    /// Whether hits on the body do nothing.
    pub only_headshots: bool,
    /// How far it moves ahead or back for each part sideways, if it does both at once.
    pub forward_part: f64,
    /// Whether the character can crouch.
    pub can_crouch: bool,
    /// Whether the profile says that nothing takes health away.
    pub invincible: bool,
}

/// Writes three distances.
pub(crate) fn vector([x, y, z]: [f64; 3]) -> String {
    format!("X={x:.3} Y={y:.3} Z={z:.3}")
}

/// Returns the settings of a character that differ from the template.
pub(crate) fn character(character: &Character, role: &Role) -> Vec<Pair> {
    let mut weapons = role.weapons.to_vec();
    weapons.resize(WEAPONS, String::new());
    let delay = |time: f64| format_number(time.max(SHORTEST_DELAY));
    let invincible = role.invincible.to_string();
    let rise = Rise::of(&character.hitbox);
    let offset = vector([0.0, 0.0, -rise.body()]);
    let mut pairs = vec![
        ("MaxHealth", format_number(character.health)),
        ("WeaponProfileNames", weapons.join(";")),
        ("MinRespawnDelay", delay(role.respawn_delay.min)),
        ("MaxRespawnDelay", delay(role.respawn_delay.max)),
        ("BlockedSpawnRadius", format_number(role.free_radius)),
        (
            "CameraOffset",
            vector([0.0, 0.0, character.eye_height - rise.camera()]),
        ),
        ("SpawnOffsetMin", offset.clone()),
        ("SpawnOffsetMax", offset),
        ("HeadshotOnly", role.only_headshots.to_string()),
        ("CanCrouch", role.can_crouch.to_string()),
        ("InvinciblePlayer", invincible.clone()),
        ("InvincibleBots", invincible),
        ("HealthRegenPerSec", format_number(character.regeneration)),
        ("HealthRegenDelay", format_number(regain_delay(character))),
        ("DamageKnockbackFactor", format_number(character.knockback)),
    ];
    if let Some(view) = role.clear_view {
        pairs.push(("BlockSpawnFOV", format_number(view.angle)));
        pairs.push(("BlockSpawnDistance", format_number(view.reach)));
    }
    pairs.extend(hitbox(&character.hitbox));
    pairs.extend(movement(&character.movement, role.forward_part));
    pairs
}

/// Returns the delay after a hit that costs a character as much of its gain of health. It only
/// counts for a gain, because hits never stop a loss in the model.
fn regain_delay(character: &Character) -> f64 {
    if character.regeneration > 0.0 {
        (character.hit_pause - HEALTH_STEP / 2.0).max(0.0)
    } else {
        0.0
    }
}

/// Returns the settings of both hitboxes: for shots that hit at once and for
/// projectiles.
fn hitbox(hitbox: &Hitbox) -> Vec<Pair> {
    let shape = match hitbox.shape {
        Shape::Sphere => "Spheroid",
        Shape::Cylinder => "Cylindrical",
        Shape::Box => "Cuboid",
    };
    let mut pairs = Vec::new();
    for [kind, height, radius, has_head] in [
        [
            "MainBBType",
            "MainBBHeight",
            "MainBBRadius",
            "MainBBHasHead",
        ],
        [
            "ProjBBType",
            "ProjBBHeight",
            "ProjBBRadius",
            "ProjBBHasHead",
        ],
    ] {
        pairs.extend([
            (kind, shape.to_owned()),
            (height, format_number(hitbox.height)),
            (radius, format_number(hitbox.radius)),
            (has_head, hitbox.head.is_some().to_string()),
        ]);
    }
    if let Some(head) = hitbox.head {
        for [radius, offset] in [
            ["MainBBHeadRadius", "MainBBHeadOffset"],
            ["ProjBBHeadRadius", "ProjBBHeadOffset"],
        ] {
            pairs.push((radius, format_number(head.radius)));
            pairs.push((offset, format_number(head.offset - head.radius)));
        }
    }
    pairs
}

/// Returns the settings for how a character moves, and how far it does ahead or back for
/// each part sideways.
fn movement(movement: &Movement, forward_part: f64) -> Vec<Pair> {
    let braking = movement.braking_deceleration;
    let numbers = [
        ("MaxSpeed", movement.speed),
        ("StrafeSpeedMult", movement.directions.sideways),
        ("BackSpeedMult", movement.directions.back),
        ("ForwardSpeedBias", forward_part.max(SMALLEST_PART)),
        ("MaxCrouchSpeed", movement.crouch_speed),
        ("Acceleration", movement.acceleration),
        ("CrouchingAcceleration", movement.acceleration),
        ("Friction", movement.friction),
        ("BrakingFrictionFactor", movement.braking_friction),
        ("BrakingDeceleration", braking),
        ("AirControl", movement.air_control),
        ("AerialFriction", movement.air_friction),
        ("Gravity", movement.gravity),
        ("JumpVelocityMin", movement.jump_speed),
        ("JumpVelocityMax", movement.jump_speed),
        ("StepUpHeight", movement.step_height),
    ];
    let mut pairs = numbers
        .map(|(key, value)| (key, format_number(value)))
        .to_vec();
    pairs.push(("CanPogoJump", movement.keeps_jumping.to_string()));
    pairs.push(("BounceOffWalls", movement.bounces.to_string()));
    if let Some(air) = movement.air_jumps {
        pairs.push(("AirJumpCount", air.count.to_string()));
        pairs.push(("AirJumpVelocity", format_number(air.speed)));
    }
    if let Some(speed) = movement.fall_speed {
        let speed = format_number(speed.max(SLOWEST_FALL));
        pairs.push(("TerminalVelocity", speed));
    }
    if let Some(flight) = movement.flight {
        pairs.extend([
            ("IsFlyer", true.to_string()),
            ("FlightVelocityUp", format_number(flight.up_speed)),
            ("FlightVelocityDown", format_number(flight.down_speed)),
            ("FlightAccelUp", format_number(flight.up_acceleration)),
            ("FlightAccelDown", format_number(flight.down_acceleration)),
        ]);
    }
    if let Some(jetpack) = movement.jetpack {
        pairs.extend([
            ("HasJetpack", true.to_string()),
            ("JetpackThrust", format_number(jetpack.acceleration)),
            ("JetpackMaxZVelocity", format_number(jetpack.speed)),
            (
                "JetpackAirControlWithThrust",
                format_number(jetpack.air_control),
            ),
            ("JetpackActivationDelay", format_number(SHORTEST_DELAY)),
            ("JetpackFullFuelTime", format_number(ENDLESS)),
            ("JetpackFuelIncPerSec", format_number(ENDLESS)),
            ("JetpackFuelRegensInAir", true.to_string()),
        ]);
    }
    pairs
}
