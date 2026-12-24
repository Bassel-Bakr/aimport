//! Reads the player from a `.char` file, and the weapon from a `.weap` file.

use crate::common::bodies::EYE_HEIGHT;
use crate::common::bodies::HALF_PLAYER;
use crate::common::bodies::PLAYER_RADIUS;
use crate::file::files::Profile;
use contracts::model::profiles::Character;
use contracts::model::profiles::Directions;
use contracts::model::profiles::Hitbox;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Shape;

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
