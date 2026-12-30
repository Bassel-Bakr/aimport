//! Writes the body of the player or of a bot as records of its file (docs/aimbeast-sgo-format.md,
//! sections 6 and 7).

use crate::AIMBEAST;
use crate::common::bodies::{is_capsule, is_fixed, is_still};
use crate::common::engine::pull;
use crate::common::steering::{DRIFTS, Steering};
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, scenario_text, text};
use contracts::scenario::profiles::{Character, Directions, Hitbox, Movement, Player, Shape};

/// Tells whether a character is as big as every player, with the eyes as high.
pub(crate) fn is_as_big(character: &Character) -> bool {
    let Hitbox { radius, height, .. } = character.hitbox;
    [radius, height, character.eye_height]
        == [
            AIMBEAST.common_bodies.player_radius,
            2.0 * AIMBEAST.common_bodies.half_player,
            AIMBEAST.common_bodies.eye_height,
        ]
}

/// Returns what a player loses because those of the game cannot do it.
pub(crate) fn player_losses(player: &Player) -> Vec<&'static str> {
    let character = &player.character;
    let movement = &character.movement;
    let is_still = is_still(player);
    let mut reasons = Vec::new();
    if character.regeneration != 0.0 {
        reasons.push("the health of an Aimbeast player does not change by itself");
    }
    if movement.flight.is_some() || movement.jetpack.is_some() {
        reasons.push("an Aimbeast player cannot fly");
    }
    if movement.fall_speed.is_some() && !movement.floats() && !is_still {
        reasons.push("an Aimbeast player has no highest speed of falling");
    }
    if movement.directions != Directions::default() && !is_still {
        reasons.push("an Aimbeast player moves equally fast ahead, back and to the sides");
    }
    let jumps = movement.jump_speed.max > 0.0 && !is_fixed(player);
    if jumps && movement.air_jumps.is_some() {
        reasons.push("an Aimbeast player cannot jump in the air");
    }
    let is_led = player.possession.is_some();
    if jumps && movement.keeps_jumping && !is_led {
        reasons.push("the player has to press the key again for each jump");
    }
    if jumps && movement.jump_speed.min < movement.jump_speed.max && !is_led {
        reasons.push("all jumps of an Aimbeast player are as high as the highest one");
    }
    let is_in_air = movement.floats() || movement.jump_speed.max > 0.0;
    if movement.air_friction > 0.0 && movement.floats() && !is_still {
        reasons.push(DRIFTS);
    }
    if movement.bounces && is_in_air && !is_still {
        reasons.push("walls do not throw an Aimbeast player back");
    }
    reasons
}

/// Returns the records of a player with this weapon, who moves at a part of its speed while it aims
/// down sights.
pub(crate) fn player_records(
    character: &Character,
    in_sights: f64,
    weapon: &str,
) -> Vec<NamedValue> {
    let movement = &character.movement;
    vec![
        ("Health", number(character.health)),
        ("MovSpeed", number(movement.speed)),
        ("ADSMovSpeed", number(movement.speed * in_sights)),
        ("CrouchMovSpeed", number(movement.crouch_speed)),
        (
            "ADSCrouchMovSpeed",
            number(movement.crouch_speed * in_sights),
        ),
        ("MovAcceleration", number(movement.acceleration)),
        ("JumpVelocity", number(movement.jump_speed.max)),
        ("AirControl", number(Steering::player_control(movement))),
        ("GroundFriction", number(movement.friction)),
        ("BrakingFriction", number(movement.braking_friction)),
        ("BrakingDeceleration", number(movement.braking_deceleration)),
        ("GravityScale", number(movement.gravity / pull())),
        ("MaxStepHeight", number(movement.step_height)),
        ("MaxWalkableAngle", number(movement.steepest_slope)),
        ("Invincible?", Value::Bool(character.invincible)),
        ("Weapon", scenario_text(weapon)),
    ]
}

/// Returns the records for the shape and size of a bot.
pub(crate) fn body_records(hitbox: &Hitbox, reasons: &mut Vec<&'static str>) -> Vec<NamedValue> {
    let radius = number(hitbox.radius / AIMBEAST.body_write.body_radius);
    match hitbox.shape {
        Shape::Sphere if !is_capsule(hitbox) => vec![
            ("BotType", text("SPHERE")),
            ("SphereRadiusMin", radius.clone()),
            ("SphereRadiusMax", radius),
        ],
        Shape::Box if !is_capsule(hitbox) => {
            let height = number(hitbox.height / 2.0 / AIMBEAST.body_write.body_radius);
            vec![
                ("BotType", text("BOX")),
                ("BoxWidthMin", radius.clone()),
                ("BoxWidthMax", radius.clone()),
                ("BoxLengthMin", radius.clone()),
                ("BoxLengthMax", radius),
                ("BoxHeightMin", height.clone()),
                ("BoxHeightMax", height),
            ]
        }
        _ => capsule_records(hitbox, reasons),
    }
}

/// Returns the records for a capsule. One that stands for a ball has no straight
/// part.
fn capsule_records(hitbox: &Hitbox, reasons: &mut Vec<&'static str>) -> Vec<NamedValue> {
    let radius = number(hitbox.radius / AIMBEAST.body_write.capsule_radius);
    match hitbox.shape {
        Shape::Sphere => {}
        Shape::Cylinder => reasons.push("a cylinder gets round ends"),
        Shape::Box => reasons.push("a box becomes a capsule"),
    }
    let length = (hitbox.height - 2.0 * hitbox.radius) / AIMBEAST.body_write.capsule_length;
    if length < 0.0 {
        reasons.push("a body that is wider than high becomes a ball");
    }
    let length = length.max(AIMBEAST.body_write.shortest);
    let mut records = vec![
        ("BotType", text("CAPSULE")),
        ("CapsuleRadiusMin", radius.clone()),
        ("CapsuleRadiusMax", radius),
        ("CapsuleHeightMin", number(length)),
        ("CapsuleHeightMax", number(length)),
    ];
    if let Some(head) = hitbox.head {
        let longer = capsule_height(hitbox.radius, length) - hitbox.height;
        let gap = head.offset - head.radius - longer / 2.0;
        let size = hitbox.radius.max(f64::EPSILON) / AIMBEAST.body_write.capsule_radius;
        let offset = gap / (size * AIMBEAST.body_write.head_step);
        let radius = number(head.radius / AIMBEAST.body_write.head_radius);
        records.extend([
            ("CapsuleHideHead?", Value::Bool(false)),
            ("CapsuleHeadRadiusMin", radius.clone()),
            ("CapsuleHeadRadiusMax", radius),
            ("CapsuleHeadVerticalOffset", number(offset)),
        ]);
    }
    records
}

/// Returns the height of a capsule with this radius and size of its straight part.
pub(crate) fn capsule_height(radius: f64, length: f64) -> f64 {
    2.0 * radius + AIMBEAST.body_write.capsule_length * length
}

/// Returns the records for the health of a bot. One that loses its health by
/// itself has a life time instead.
pub(crate) fn health_records(character: &Character) -> Vec<NamedValue> {
    let gain = character.regeneration;
    let mut records = vec![
        ("Invincible?", Value::Bool(character.invincible)),
        ("Health", number(character.health)),
    ];
    if let Some(life) = character.life() {
        records.extend([("LifeTime?", Value::Bool(true)), ("LifeTime", number(life))]);
    }
    if gain > 0.0 {
        records.extend([
            ("EnableHealthRegen?", Value::Bool(true)),
            (
                "HealthRegenAmount",
                number(gain * AIMBEAST.body_write.health_interval),
            ),
            (
                "HealthRegenInterval",
                number(AIMBEAST.body_write.health_interval),
            ),
        ]);
    }
    records
}

/// Returns the reason for a bot whose gain of health stops for another time after a hit, if it can
/// survive one. Less than a step of the gain makes no difference.
pub(crate) fn gain_loss(character: &Character, can_hurt: bool) -> Option<&'static str> {
    let gains = character.regeneration > 0.0 && !character.invincible && can_hurt;
    let is_same = (character.hit_pause - AIMBEAST.body_write.hit_pause).abs()
        < AIMBEAST.body_write.health_interval;
    (gains && !is_same).then_some(if character.hit_pause > 0.0 {
        "each hit stops its gain of health for 0.25 s instead of the time in its profile"
    } else {
        "each hit stops its gain of health for 0.25 s instead of not at all"
    })
}

/// Returns the records for what moves or stops a bot, besides its speed. Nothing pulls
/// down a flying one. Any bot keeps its last direction in the air unless
/// `ForceMaxAirAcceleration?` is on (docs/porting-followup.md, C-012).
pub(crate) fn physics_records(movement: &Movement, steering: Steering) -> Vec<NamedValue> {
    let floats = movement.floats();
    let gravity = if floats {
        0.0
    } else {
        movement.gravity / pull()
    };
    let mut records = vec![
        ("JumpVelocity", number(movement.jump_speed.max)),
        ("MovementAcceleration", number(steering.acceleration)),
        ("GroundFriction", number(steering.friction)),
        ("BrakingFriction", number(steering.braking_friction)),
        ("BrakingDeceleration", number(movement.braking_deceleration)),
        ("MaxStepHeight", number(movement.step_height)),
        ("MaxWalkableFloorAngle", number(movement.steepest_slope)),
        ("AirControl", number(steering.air_control)),
        ("GravityScale", number(gravity)),
        (
            "ForceMaxAirAcceleration?",
            Value::Bool(!movement.keeps_direction),
        ),
    ];
    let limit = movement.fall_speed.map(|speed| [speed, 0.0]);
    if let Some([speed, brake]) = movement.tuning.brake.map(|brake| [0.0, brake]).or(limit) {
        records.extend([
            ("LimitTerminalVelocity?", Value::Bool(true)),
            ("TerminalVelocity", number(speed)),
            ("TerminalVelocityDrag", number(brake)),
        ]);
    }
    records
}
