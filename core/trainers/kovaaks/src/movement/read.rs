//! Reads how a character moves by itself (docs/kovaaks-sce-format.md, section 4.4).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::common::engine::pull;
use crate::common::times::hidden;
use crate::movement::{penalty, rules};
use contracts::scenario::profiles::{
    AirJumps, CrouchKey, Directions, Drag, Flight, Fuel, Jetpack, JumpKey, Movement, Range, Tuning,
    Whole,
};
use support::settings::Settings;

/// Reads how a character moves. One that cannot jump off the ground has no jumps in the air
/// either (docs/porting-followup.md, C-002). Friction and braking below 0 count as 0 (0x141041340).
pub(crate) fn read(profile: &Settings) -> Movement {
    let number = |key| profile.number(key).unwrap_or_default();
    let flight = profile.flag("IsFlyer").then(|| {
        if profile.flag("FlightObeysPitch") {
            whole_flight(profile)
        } else {
            own_flight(profile)
        }
    });
    let jump_speed = profile.number("JumpVelocity").map_or_else(
        || profile.range("JumpVelocityMin", "JumpVelocityMax"),
        |speed| Range::new(speed, speed),
    );
    let air_jumps = AirJumps {
        count: number("AirJumpCount") as u32,
        speed: number("AirJumpVelocity"),
        turn: profile.signed("AirJumpExtraControl"),
    };
    Movement {
        speed: number("MaxSpeed"),
        directions: directions(profile),
        crouch_speed: number("MaxCrouchSpeed"),
        acceleration: number("Acceleration"),
        friction: number("Friction").max(0.0),
        braking_friction: KOVAAKS.common_engine.braking,
        braking_deceleration: number("BrakingDeceleration").max(0.0),
        air_control: number("AirControl"),
        air_friction: number("AerialFriction").max(0.0),
        keeps_direction: false,
        gravity: number("Gravity") * pull(),
        can_jump: number("Gravity") != 0.0,
        tick: tick(profile),
        first_step: Some(KOVAAKS.movement_read.first_step),
        jump_speed,
        air_jumps: Some(air_jumps).filter(|air| air.count > 0 && jump_speed.max > 0.0),
        keeps_jumping: profile.flag("CanPogoJump"),
        jump_key: Some(jump_key(profile)),
        fall_speed: None,
        drag: drag(profile),
        step_height: number("StepUpHeight"),
        steepest_slope: KOVAAKS.movement_slopes.steepest_slope,
        bounces: profile.flag("BounceOffWalls"),
        rebound: None,
        tuning: Tuning::default(),
        flight,
        jetpack: profile.flag("HasJetpack").then(|| Jetpack {
            acceleration: number("JetpackThrust"),
            speed: number("JetpackMaxZVelocity"),
            air_control: number("JetpackAirControlWithThrust"),
            delay: jetpack_delay(profile),
            fuel: fuel(profile),
        }),
        rules: rules::read(profile),
        stumble: penalty::read(profile),
        pace: KOVAAKS.movement_read.pace,
        crouch: CrouchKey::default(),
    }
}

/// Reads the length of the frames in which a character moves, if it has its own (docs/porting-followup.md, C-106).
fn tick(profile: &Settings) -> Option<f64> {
    let tick = profile.signed("MovementPhysicsTickInterval");
    let [least, most] = KOVAAKS.movement_read.tick;
    let has_own = profile.flag("MovementPhysicsTickEnabled") && tick != 0.0;
    has_own.then(|| tick.clamp(least, most))
}

/// Reads the fuel of a jetpack, if it has an end (docs/porting-followup.md, C-096).
fn fuel(profile: &Settings) -> Option<Fuel> {
    let size = profile.number("JetpackFullFuelTime");
    size.map(|size| Fuel {
        size,
        refill: profile.signed("JetpackFuelIncPerSec"),
        debt: -KOVAAKS.flight_fuel.dry,
        block: KOVAAKS.flight_fuel.block,
        deepest: KOVAAKS.flight_fuel.deepest,
        refills_in_air: profile.flag("JetpackFuelRegensInAir"),
    })
}

/// Reads for how long a jump switches the jetpack off. The timer that switches it on again ignores a time of 0, so then it
/// stays off (docs/porting-followup.md, C-096).
fn jetpack_delay(profile: &Settings) -> f64 {
    let delay = profile.number("JetpackActivationDelay");
    delay.map_or(0.0, |delay| if delay > 0.0 { delay } else { f64::INFINITY })
}

/// Reads what brakes a character that is too fast, if something does (docs/porting-followup.md, C-103).
fn drag(profile: &Settings) -> Option<Drag> {
    let speed = profile.number("TerminalVelocity")?;
    let rate = profile.number("DragCoefficient")?;
    (speed > 0.0 && rate > 0.0).then_some(Drag { speed, rate })
}

/// Reads how a held jump key counts, and from when on (docs/porting-followup.md, C-011).
fn jump_key(profile: &Settings) -> JumpKey {
    let numbers = &KOVAAKS.movement_read;
    let appears = numbers.settling + numbers.unblocking;
    JumpKey {
        remembers: profile.flag("AllowBufferedJumps"),
        blocked: [appears, hidden(profile) + appears],
        counts: numbers.jump_counts,
    }
}

/// Returns the flight of a character with `FlightObeysPitch`, which is in the flying mode of the engine and has one speed for all
/// directions together (docs/porting-followup.md, C-100).
fn whole_flight(profile: &Settings) -> Flight {
    let numbers = &KOVAAKS.movement_read;
    let friction = profile.number("AerialFriction").unwrap_or_default();
    Flight {
        whole: Some(Whole {
            friction: numbers.fluid_friction * numbers.fluid_share,
            braking: numbers.air_braking * friction.max(0.0),
            gain: numbers.flight_gain,
        }),
        ..Flight::default()
    }
}

/// Returns the flight of another character, which has its own speeds up and down. Without `UseAerialVerticalFriction`, each way up
/// or down starts from rest, and only a character without gravity stops when it lets its keys go. With it, gravity does nothing in
/// a frame in which a key leads up or down (docs/porting-followup.md, C-100). An acceleration below 0 only counts with it (0x141060b10
/// and 0x1410620e0).
fn own_flight(profile: &Settings) -> Flight {
    let number = |key| profile.number(key).unwrap_or_default();
    let has_friction = profile.flag("UseAerialVerticalFriction");
    let gravity = number("Gravity") * pull();
    let gain = |key| {
        if has_friction {
            number(key)
        } else {
            number(key).max(0.0)
        }
    };
    Flight {
        up_speed: number("FlightVelocityUp"),
        down_speed: number("FlightVelocityDown"),
        up_acceleration: gain("FlightAccelUp"),
        down_acceleration: gain("FlightAccelDown"),
        turning: if has_friction {
            profile
                .number("AerialVerticalTurningFriction")
                .unwrap_or(KOVAAKS.movement_read.at_once)
        } else {
            KOVAAKS.movement_read.at_once
        },
        stopping: Some(if has_friction {
            number("AerialVerticalBreakingFriction")
        } else if gravity == 0.0 {
            KOVAAKS.movement_read.at_once
        } else {
            0.0
        }),
        whole: None,
        lands: true,
        pull: gravity,
        restarts: !has_friction,
        start: KOVAAKS.movement_read.leaving,
        is_cut: true,
        resting: None,
    }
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
