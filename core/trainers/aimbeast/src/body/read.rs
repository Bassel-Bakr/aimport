//! Reads the body of the player or of a bot from its file.

use crate::AIMBEAST;
use crate::body::write::capsule_height;
use crate::common::bodies::HUMAN_HEAD;
use crate::common::engine::pull;
use crate::file::files::Profile;
use contracts::scenario::profiles::{Character, Directions, Head, Hitbox, Movement, Shape};

/// Reads the player's body. All players have the same size.
pub(crate) fn character(name: &str, profile: &Profile) -> Character {
    Character {
        name: name.to_owned(),
        hitbox: Hitbox {
            shape: Shape::Cylinder,
            radius: AIMBEAST.common_bodies.player_radius,
            height: 2.0 * AIMBEAST.common_bodies.half_player,
            head: None,
            only_headshots: false,
        },
        eye_height: AIMBEAST.common_bodies.eye_height,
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
            jump_key: None,
            fall_speed: None,
            drag: None,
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
            let radius = AIMBEAST.body_write.body_radius * size("SphereRadius");
            body(Shape::Sphere, radius, 2.0 * radius)
        }
        "BOX" => {
            let [width, length] = ["BoxWidth", "BoxLength"].map(size);
            if width != length {
                caveats.push("its body gets the same length and width");
            }
            let radius = AIMBEAST.body_write.body_radius * f64::midpoint(width, length);
            body(
                Shape::Box,
                radius,
                2.0 * AIMBEAST.body_write.body_radius * size("BoxHeight"),
            )
        }
        "HUMAN" => {
            caveats.push("its human body becomes a cylinder with a ball as its head, which look about as large");
            let scale = size("HumanBodyScale");
            Hitbox {
                head: Some(Head {
                    radius: HUMAN_HEAD.radius * scale,
                    offset: HUMAN_HEAD.offset * scale,
                }),
                ..body(
                    Shape::Cylinder,
                    AIMBEAST.common_bodies.human_radius * scale,
                    AIMBEAST.common_bodies.human_height * scale,
                )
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
    let radius = AIMBEAST.body_write.capsule_radius * width;
    let length = size("CapsuleHeight");
    let is_ball = length as f32 <= AIMBEAST.body_write.shortest as f32;
    if !is_ball {
        caveats.push("its body has round ends in Aimbeast");
    }
    let head_radius = AIMBEAST.body_write.head_radius * size("CapsuleHeadRadius");
    let full = capsule_height(radius, length);
    let (shape, height) = if is_ball {
        (Shape::Sphere, 2.0 * radius)
    } else {
        (Shape::Cylinder, full)
    };
    let gap = profile.signed("CapsuleHeadVerticalOffset") * AIMBEAST.body_write.head_step * width;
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
        return -health
            / profile
                .number("LifeTime")
                .max(AIMBEAST.body_read.shortest_life);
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

/// Reads the highest speed at which a bot falls with a factor of the gravity of the scenario, if something limits it. The game takes a share
/// of what is too much in each frame, so the bot stays faster by what its gravity adds meanwhile (docs/game-logic.md).
fn fall_speed(profile: &Profile, gravity: f64) -> Option<f64> {
    let pull = profile.number("GravityScale") * pull() * gravity;
    let drag = profile.number("TerminalVelocityDrag");
    let above = if drag > 0.0 { pull / drag } else { 0.0 };
    let limit = profile.number("TerminalVelocity") + above;
    profile.flag("LimitTerminalVelocity?").then_some(limit)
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
        jump_key: None,
        fall_speed: fall_speed(profile, gravity),
        drag: None,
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
