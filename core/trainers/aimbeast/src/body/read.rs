//! Reads the player from a `.char` file, and the weapon from a `.weap` file.

use crate::body::write::BODY_RADIUS;
use crate::body::write::CAPSULE_RADIUS;
use crate::body::write::HEAD_RADIUS;
use crate::body::write::HEAD_STEP;
use crate::body::write::SHORTEST;
use crate::body::write::capsule_height;
use crate::common::bodies::EYE_HEIGHT;
use crate::common::bodies::HALF_PLAYER;
use crate::common::bodies::PLAYER_RADIUS;
use crate::file::files::Profile;
use contracts::model::profiles::Character;
use contracts::model::profiles::Directions;
use contracts::model::profiles::Head;
use contracts::model::profiles::Hitbox;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Shape;

/// Radius that stands for the one of a human body.
const HUMAN_RADIUS: f64 = 45.0;

/// Height that stands for the one of a human body.
const HUMAN_HEIGHT: f64 = 180.0;

/// Reads the player's body. All players have the same size.
pub(crate) fn character(name: &str, profile: &Profile) -> Character {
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

/// Reads the shape and size of a bot.
pub(crate) fn hitbox(profile: &Profile, caveats: &mut Vec<&'static str>) -> Hitbox {
    let kind = profile.text("BotType").to_ascii_uppercase();
    let switch = match kind.as_str() {
        "SPHERE" => "SphereRandomRadius?",
        "BOX" => "BoxRandomDimensions?",
        "HUMAN" => "HumanRandomDimensions?",
        _ => "CapsuleRandomDimensions?",
    };
    if profile.flag(switch) {
        caveats.push("its size is the mean of the random ones in Aimbeast");
    }
    let size = |name: &str| {
        let [min, max] = ["Min", "Max"].map(|end| format!("{name}{end}"));
        profile.switched_range(switch, &min, &max).mean()
    };
    let body = |shape, radius, height| Hitbox {
        shape,
        radius,
        height,
        head: None,
        only_headshots: false,
    };
    match kind.as_str() {
        "SPHERE" => {
            let radius = BODY_RADIUS * size("SphereRadius");
            body(Shape::Sphere, radius, 2.0 * radius)
        }
        "BOX" => {
            let [width, length] = ["BoxWidth", "BoxLength"].map(size);
            if width != length {
                caveats.push("its body gets the same length and width");
            }
            let radius = BODY_RADIUS * f64::midpoint(width, length);
            body(Shape::Box, radius, 2.0 * BODY_RADIUS * size("BoxHeight"))
        }
        "HUMAN" => {
            caveats.push("its human body becomes a cylinder of about the same size");
            let scale = size("HumanBodyScale");
            body(Shape::Cylinder, HUMAN_RADIUS * scale, HUMAN_HEIGHT * scale)
        }
        _ => capsule(profile, size, caveats),
    }
}

/// Reads a capsule, which is a ball if it has no straight part.
fn capsule(
    profile: &Profile,
    size: impl Fn(&str) -> f64,
    caveats: &mut Vec<&'static str>,
) -> Hitbox {
    let width = size("CapsuleRadius");
    let radius = CAPSULE_RADIUS * width;
    let length = size("CapsuleHeight");
    let is_ball = length as f32 <= SHORTEST as f32;
    if !is_ball {
        caveats.push("its body has round ends in Aimbeast");
    }
    let head_radius = HEAD_RADIUS * size("CapsuleHeadRadius");
    let full = capsule_height(radius, length);
    let (shape, height) = if is_ball {
        (Shape::Sphere, 2.0 * radius)
    } else {
        (Shape::Cylinder, full)
    };
    let gap = profile.signed("CapsuleHeadVerticalOffset") * HEAD_STEP * width;
    Hitbox {
        shape,
        radius,
        height,
        head: (!profile.flag("CapsuleHideHead?")).then_some(Head {
            radius: head_radius,
            offset: gap + (full - height) / 2.0 + head_radius,
        }),
        only_headshots: false,
    }
}

/// Reads how much health a bot gains in a second. One with a life time loses all
/// of it until then.
pub(crate) fn regeneration(profile: &Profile, health: f64) -> f64 {
    let life = profile.number("LifeTime");
    if profile.flag("LifeTime?") && life > 0.0 {
        return -health / life;
    }
    let interval = profile.number("HealthRegenInterval");
    if profile.flag("EnableHealthRegen?") && interval > 0.0 {
        return profile.number("HealthRegenAmount") / interval;
    }
    0.0
}

/// Reads what moves or stops a bot. Some bots walk like the player. Those whose target stays up
/// above the ground float, but their body below it moves as well as on the ground. Any other one
/// only takes new directions in the air if its file says so (docs/porting-followup.md, C-012). The
/// gravity of the scenario is a factor.
pub(crate) fn physics(
    profile: &Profile,
    player: &Movement,
    gravity: f64,
    stays_up: bool,
) -> Movement {
    let own = Movement {
        speed: profile.number("MovementSpeed"),
        directions: Directions::default(),
        crouch_speed: profile.number("MovementSpeed"),
        acceleration: profile.number("MovementAcceleration"),
        friction: profile.number("GroundFriction"),
        braking_friction: profile.number("BrakingFriction"),
        braking_deceleration: profile.number("BrakingDeceleration"),
        air_control: if stays_up {
            1.0
        } else {
            profile.number("AirControl")
        },
        air_friction: 0.0,
        keeps_direction: !stays_up && !profile.flag("ForceMaxAirAcceleration?"),
        gravity: if stays_up {
            0.0
        } else {
            profile.number("GravityScale") * gravity
        },
        jump_speed: profile.number("JumpVelocity"),
        air_jumps: None,
        keeps_jumping: false,
        fall_speed: profile
            .flag("LimitTerminalVelocity?")
            .then(|| profile.number("TerminalVelocity")),
        step_height: profile.number("MaxStepHeight"),
        steepest_slope: profile.number("MaxWalkableFloorAngle"),
        bounces: false,
        flight: None,
        jetpack: None,
    };
    if !profile.flag("UseCharMovSettings?") {
        return own;
    }
    Movement {
        speed: player.speed,
        crouch_speed: player.crouch_speed,
        acceleration: player.acceleration,
        friction: player.friction,
        braking_friction: player.braking_friction,
        braking_deceleration: player.braking_deceleration,
        ..own
    }
}
