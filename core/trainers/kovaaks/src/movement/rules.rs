//! Reads what the movement rules of older games add to a character (docs/porting-followup.md, C-055).

use crate::KOVAAKS;
use contracts::scenario::profiles::{Movement, Rules, Terrain};
use support::settings::Settings;

/// Reason for a character that stops with another friction.
const STOPS: &str = "KovaaKs has no factor for the friction of a stop, so it stops in another time";

/// Reads what the movement rules of older games add for a character. Only `EnableQuakeMovement` gives it another highest speed in the
/// air, lets its keys make it faster than that, and lets `EnableQuakeJump` count (docs/porting-followup.md, C-055). A loss below 0 counts
/// as 0 (0x141041340).
pub(crate) fn read(profile: &Settings) -> Rules {
    let number = |key| profile.number(key).unwrap_or_default();
    let is_on = profile.flag("EnableQuakeMovement");
    let clamps = profile.flag("ClampVelocityToInputSpeed");
    Rules {
        ground: Terrain {
            loss: number("ContinuousGroundFriction").max(0.0),
            gain: number("ScaledGroundAcceleration"),
        },
        air: Terrain {
            loss: number("ContinuousAirFriction").max(0.0),
            gain: number("ScaledAirAcceleration"),
        },
        slow: number("StopSpeedThreshold"),
        slow_like: number("StopSpeed"),
        air_speed: is_on.then(|| number("MaxAirSpeed")),
        is_free: is_on && !clamps,
        keeps_fall: is_on && profile.flag("EnableQuakeJump"),
        skips_landing: profile.flag("JumpSkipsFriction"),
        keeps_control: false,
        aimed: None,
        ignores_keys: false,
        leap: None,
        ramp_jump: number("KtJump"),
        stretches: true,
        sweeps: true,
        drags: None,
    }
}

/// Returns the reason for a character that walks and had another factor for the friction while it stops.
pub(crate) fn stop_reason(movement: &Movement) -> Option<&'static str> {
    let has_friction = movement.speed > 0.0 && movement.friction > 0.0;
    (has_friction && movement.braking_friction != KOVAAKS.common_engine.braking).then_some(STOPS)
}
