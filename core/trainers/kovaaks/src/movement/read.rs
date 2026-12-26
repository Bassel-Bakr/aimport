//! Reads how a character moves by itself (docs/kovaaks-sce-format.md, section 4.4).

#[cfg(test)]
mod tests;

use crate::common::engine::PULL;
use crate::movement::rules;
use crate::movement::slopes::STEEPEST_SLOPE;
use contracts::scenario::profiles::{AirJumps, Bot, Directions, Flight, Jetpack, Movement, Range};
use support::settings::Settings;

/// Delay in seconds that nobody notices.
const FRAME: f64 = 0.02;

/// Seconds of fuel that last for a whole run.
const ENDLESS: f64 = 100.0;

/// Reads how a character moves. One that cannot jump off the ground has no jumps in the air
/// either, and a flying one has all of its acceleration whatever its control in the air is
/// (docs/porting-followup.md, C-002).
pub(crate) fn read(profile: &Settings) -> Movement {
    let flies = profile.flag("IsFlyer");
    let number = |key| profile.number(key).unwrap_or_default();
    let jump_speed = profile.number("JumpVelocity").map_or_else(
        || profile.range("JumpVelocityMin", "JumpVelocityMax"),
        |speed| Range::new(speed, speed),
    );
    let air_jumps = AirJumps {
        count: number("AirJumpCount") as u32,
        speed: number("AirJumpVelocity"),
    };
    let movement = Movement {
        speed: number("MaxSpeed"),
        directions: directions(profile),
        crouch_speed: number("MaxCrouchSpeed"),
        acceleration: number("Acceleration"),
        friction: number("Friction"),
        braking_friction: number("BrakingFrictionFactor"),
        braking_deceleration: number("BrakingDeceleration"),
        air_control: if flies { 1.0 } else { number("AirControl") },
        air_friction: number("AerialFriction"),
        keeps_direction: false,
        gravity: number("Gravity") * PULL,
        jump_speed,
        air_jumps: Some(air_jumps).filter(|air| air.count > 0 && jump_speed.max > 0.0),
        keeps_jumping: profile.flag("CanPogoJump"),
        fall_speed: Some(number("TerminalVelocity")).filter(|speed| *speed > 0.0),
        step_height: number("StepUpHeight"),
        steepest_slope: STEEPEST_SLOPE,
        bounces: profile.flag("BounceOffWalls"),
        flight: flies.then(|| Flight {
            up_speed: number("FlightVelocityUp"),
            down_speed: number("FlightVelocityDown"),
            up_acceleration: number("FlightAccelUp"),
            down_acceleration: number("FlightAccelDown"),
        }),
        jetpack: has_jetpack(profile).then(|| Jetpack {
            acceleration: number("JetpackThrust"),
            speed: number("JetpackMaxZVelocity"),
            air_control: number("JetpackAirControlWithThrust"),
            delay: number("JetpackActivationDelay"),
        }),
    };
    rules::apply(profile, movement)
}

/// Tells whether a character has a jetpack that can lift it. One whose fuel does not even last for a frame, and
/// does not come back in the air, does nothing (docs/porting-followup.md, C-097).
fn has_jetpack(profile: &Settings) -> bool {
    let fuel = profile.number("JetpackFullFuelTime");
    let has_fuel = fuel.is_none_or(|time| time > FRAME) || profile.flag("JetpackFuelRegensInAir");
    profile.flag("HasJetpack") && has_fuel
}

/// Reads how the direction changes the speed and the way of a character. Ahead,
/// nothing does, and on a way back and sideways a third of what is lost on the way
/// back comes again (docs/porting-followup.md, C-008).
fn directions(profile: &Settings) -> Directions {
    let factor = |key| profile.number(key).unwrap_or(1.0);
    let back = factor("BackSpeedMult");
    let part = match factor("ForwardSpeedBias") {
        bias if bias > 0.0 => bias,
        _ => 1.0,
    };
    Directions {
        sideways: factor("StrafeSpeedMult"),
        back,
        back_sideways: back + (1.0 - back) / 3.0,
        ahead_part: part,
        back_part: part,
    }
}

/// Says what is lost if the jumps in the air also turn the movement of a bot.
pub(crate) fn air_jump_caveat(bot: &Bot, body: &Settings) -> Option<&'static str> {
    let mut patterns = bot.patterns.iter();
    let has_jumps = bot.character.movement.air_jumps.is_some()
        && patterns.any(|pattern| pattern.value.jumps.is_some());
    let turns = has_jumps && bot.moves_level() && body.signed("AirJumpExtraControl") != 0.0;
    turns.then_some("its jumps in the air do not turn it to its new direction at once")
}

/// Says what is lost of the jetpack of a bot, if it uses one.
pub(crate) fn jetpack_caveats(
    bot: &Bot,
    body: &Settings,
) -> impl Iterator<Item = &'static str> + use<> {
    let mut patterns = bot.patterns.iter();
    let is_used = bot.character.movement.jetpack.is_some()
        && patterns.any(|pattern| pattern.value.jumps.is_some());
    let number = |key| body.number(key).unwrap_or_default();
    let starts_late = number("JetpackActivationDelay") > FRAME;
    let ends = number("JetpackFullFuelTime") < ENDLESS;
    [
        (starts_late, "its jetpack starts without a delay"),
        (ends, "the fuel of its jetpack never ends"),
    ]
    .into_iter()
    .filter(move |(is_lost, _)| is_used && *is_lost)
    .map(|(_, caveat)| caveat)
}
