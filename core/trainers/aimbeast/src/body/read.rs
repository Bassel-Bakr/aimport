//! Reads the body of the player or of a bot from its file.

use crate::body::write::{
    BODY_RADIUS, CAPSULE_RADIUS, HEAD_RADIUS, HEAD_STEP, SHORTEST, capsule_height,
};
use crate::common::bodies::{
    EYE_HEIGHT, HALF_PLAYER, HUMAN_HEAD, HUMAN_HEIGHT, HUMAN_RADIUS, PLAYER_RADIUS,
};
use crate::common::engine::pull;
use crate::file::files::Profile;
use contracts::scenario::profiles::{Character, Directions, Head, Hitbox, Movement, Shape};

/// Time in seconds after which a bot with a life time of 0 or less is gone.
const SHORTEST_LIFE: f64 = 0.01;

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
            gravity: profile.number("GravityScale") * pull(),
            jump_speed: profile.range("JumpVelocity", "JumpVelocity"),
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
            caveats.push("its human body becomes a cylinder with a ball as its head, which look about as large");
            let scale = size("HumanBodyScale");
            Hitbox {
                head: Some(Head {
                    radius: HUMAN_HEAD.radius * scale,
                    offset: HUMAN_HEAD.offset * scale,
                }),
                ..body(Shape::Cylinder, HUMAN_RADIUS * scale, HUMAN_HEIGHT * scale)
            }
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
    if profile.flag("LifeTime?") {
        return -health / profile.number("LifeTime").max(SHORTEST_LIFE);
    }
    let interval = profile.number("HealthRegenInterval");
    if profile.flag("EnableHealthRegen?") && interval > 0.0 {
        return profile.number("HealthRegenAmount") / interval;
    }
    0.0
}

/// Returns the reason for a bot that loses more health once a hit has taken some.
pub(crate) fn decay_caveat(profile: &Profile) -> Option<&'static str> {
    let decays = profile.flag("EnableHealthRegen?") && profile.signed("HealthRegenAmount") < 0.0;
    decays.then_some("it loses more and more health after a hit in Aimbeast, but keeps it here")
}

/// Reads what moves or stops a bot. Some bots walk like the player. Those whose target stays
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
            profile.number("GravityScale") * pull() * gravity
        },
        jump_speed: profile.range("JumpVelocity", "JumpVelocity"),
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
