//! Reads the body of the player or of a bot from its file.

use crate::AIMBEAST;
use crate::body::write::capsule_height;
use crate::common::bodies::{HUMAN_HEAD, mover};
use crate::common::engine::pull;
use crate::file::files::Profile;
use contracts::scenario::profiles::{
    Character, CrouchKey, Directions, Head, Hitbox, Movement, Range, Rules, Shape, Tuning,
};
use simulation::zones::gait::Build;

/// Reads a number that counts as 0 below that also in a run, because the game or its engine cuts it there: the frictions and the braking (`CalcVelocity` 0x1429f2e6f and `ApplyVelocityBraking`
/// 0x1429f22a3 to 0x1429f22bb). Sizes of a body below 0 are not followed, so they count as 0 too.
fn least(profile: &Profile, key: &str) -> f64 {
    profile.number(key).max(0.0)
}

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
            friction: least(profile, "GroundFriction"),
            braking_friction: least(profile, "BrakingFriction"),
            braking_deceleration: least(profile, "BrakingDeceleration"),
            air_control: profile.number("AirControl"),
            air_friction: 0.0,
            first_step: None,
            keeps_direction: false,
            gravity: profile.number("GravityScale") * pull(),
            can_jump: true,
            tick: None,
            jump_speed: profile.range("JumpVelocity", "JumpVelocity"),
            air_jumps: None,
            keeps_jumping: false,
            jump_key: None,
            fall_speed: None,
            drag: None,
            step_height: profile.number("MaxStepHeight"),
            steepest_slope: least(profile, "MaxWalkableAngle").min(AIMBEAST.common_bodies.steepest),
            bounces: false,
            rebound: None,
            tuning: Tuning::default(),
            flight: None,
            jetpack: None,
            rules: Rules::default(),
            stumble: None,
            pace: 0.0,
            crouch: CrouchKey::default(),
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
    let size = |name: &str| mean_size(profile, switch, name);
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

/// Reads the mean size of a part of a body, which chance draws between two if a switch is on.
fn mean_size(profile: &Profile, switch: &str, name: &str) -> f64 {
    let [min, max] = ["Min", "Max"].map(|end| least(profile, &format!("{name}{end}")));
    if profile.flag(switch) {
        Range::new(min, max).mean()
    } else {
        min
    }
}

/// Reads how large the body of a bot is, as parts of its hitbox.
pub(crate) fn build(profile: &Profile, hitbox: &Hitbox) -> Build {
    let numbers = &AIMBEAST.body_write;
    let kind = profile.text("BotType").to_ascii_uppercase();
    let read = |name: &str, step: f64| {
        let [min, max] = ["Min", "Max"].map(|end| step * least(profile, &format!("{name}{end}")));
        Range::new(min, max)
    };
    let none = Range::new(0.0, 0.0);
    let is_restless = matches!(kind.as_str(), "SPHERE" | "BOX" | "HUMAN");
    let (switch, wide, long, round) = match kind.as_str() {
        "SPHERE" => (
            "SphereRandomRadius?",
            read("SphereRadius", numbers.body_radius),
            none,
            2.0,
        ),
        "BOX" => {
            let long = read("BoxHeight", 2.0 * numbers.body_radius);
            (
                "BoxRandomDimensions?",
                read("BoxWidth", numbers.body_radius),
                long,
                0.0,
            )
        }
        "HUMAN" => {
            let bodies = &AIMBEAST.common_bodies;
            let wide = read("HumanBodyScale", bodies.human_radius);
            (
                "HumanRandomDimensions?",
                wide,
                none,
                bodies.human_height / bodies.human_radius,
            )
        }
        _ => {
            let long = match hitbox.shape {
                Shape::Sphere => none,
                _ => read("CapsuleHeight", numbers.capsule_length),
            };
            (
                "CapsuleRandomDimensions?",
                read("CapsuleRadius", numbers.capsule_radius),
                long,
                2.0,
            )
        }
    };
    let part = |range: Range, whole: f64| Range::new(range.min / whole, range.max / whole);
    let has_size = hitbox.radius > 0.0 && hitbox.height > 0.0;
    let round = if has_size {
        round * hitbox.radius / hitbox.height
    } else {
        0.0
    };
    let is_random = profile.flag(switch) && has_size;
    let head = hitbox
        .head
        .as_ref()
        .filter(|_| is_random && kind != "HUMAN");
    let head = head.filter(|head| head.radius > 0.0);
    let is_box = kind == "BOX" && has_size;
    let [wide, long] = if is_random || is_box {
        [part(wide, hitbox.radius), part(long, hitbox.height)]
    } else {
        [1.0, 1.0 - round].map(|part| Range::new(part, part))
    };
    Build {
        wide,
        across: is_box.then(|| part(read("BoxLength", numbers.body_radius), hitbox.radius)),
        long,
        round,
        head: head.map(|head| part(read("CapsuleHeadRadius", numbers.head_radius), head.radius)),
        is_random,
        is_restless,
        bends: !is_restless && round < 1.0,
        capsule: (kind == "HUMAN").then(|| mover(true, hitbox)),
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
    let [top, gap] = head_foot(profile, size);
    Hitbox {
        shape,
        radius,
        height,
        head: (!profile.flag("CapsuleHideHead?")).then_some(Head {
            radius: head_radius,
            offset: gap + (top - height / 2.0) + head_radius,
        }),
        only_headshots: false,
    }
}

/// Returns how far the top of a capsule is above its middle, and the lowest point of its head above that, even if nobody sees the head.
fn head_foot(profile: &Profile, size: impl Fn(&str) -> f64) -> [f64; 2] {
    let width = size("CapsuleRadius");
    let radius = AIMBEAST.body_write.capsule_radius * width;
    let gap = profile.signed("CapsuleHeadVerticalOffset") * AIMBEAST.body_write.head_step * width;
    [capsule_height(radius, size("CapsuleHeight")) / 2.0, gap]
}

/// Returns how far above its middle the shots of a bot begin (AB_M_BOT `Get Shooting Start Point` 197 to 443): the top of a capsule, and
/// how far the lowest point of its head is above that, because the head is placed by this point. The place of the weapon in the hands of a
/// human is only in the model, so it is not known.
pub(crate) fn muzzle(profile: &Profile) -> Option<[f64; 2]> {
    match profile.text("BotType").to_ascii_uppercase().as_str() {
        "SPHERE" | "BOX" => Some([0.0; 2]),
        "HUMAN" => None,
        _ => Some(head_foot(profile, |name| {
            mean_size(profile, "CapsuleRandomDimensions?", name)
        })),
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
/// gravity of the scenario is only a factor for one that walks like the player (`Load Bot Config` in `AB_M_BOT`).
pub(crate) fn physics(
    profile: &Profile,
    player: &Movement,
    gravity: f64,
    stays_up: bool,
) -> Movement {
    let copies_player = profile.flag("UseCharMovSettings?");
    let gravity = if copies_player { gravity } else { 1.0 };
    let own = Movement {
        speed: profile.number("MovementSpeed"),
        directions: Directions::default(),
        crouch_speed: profile.number("MovementSpeed"),
        acceleration: profile.number("MovementAcceleration"),
        friction: least(profile, "GroundFriction"),
        braking_friction: least(profile, "BrakingFriction"),
        braking_deceleration: least(profile, "BrakingDeceleration"),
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
        can_jump: true,
        tick: None,
        first_step: None,
        jump_speed: profile.range("JumpVelocity", "JumpVelocity"),
        air_jumps: None,
        keeps_jumping: false,
        jump_key: None,
        fall_speed: fall_speed(profile, gravity),
        drag: None,
        step_height: profile.number("MaxStepHeight"),
        steepest_slope: least(profile, "MaxWalkableFloorAngle")
            .min(AIMBEAST.common_bodies.steepest),
        bounces: false,
        rebound: None,
        tuning: Tuning::default(),
        flight: None,
        jetpack: None,
        rules: Rules::default(),
        stumble: None,
        pace: 0.0,
        crouch: CrouchKey::default(),
    };
    if !copies_player {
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
