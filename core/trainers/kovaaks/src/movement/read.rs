//! Reads how a character moves by itself (docs/kovaaks-sce-format.md, section 4.4).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::common::engine::pull;
use crate::movement::rules;

use contracts::scenario::Sourced;

use contracts::scenario::profiles::{
    AirJumps, Bot, Directions, Drag, Flight, Fuel, Jetpack, JumpKey, Movement, Pattern, Range,
};
use support::settings::Settings;

/// Reason for a bot whose speed counts for all its directions together.
const SHARED: &str = "its speed is the same share in each direction that it uses at once, not one for all of them together";

/// Reads how a character moves. One that cannot jump off the ground has no jumps in the air
/// either (docs/porting-followup.md, C-002).
pub(crate) fn read(profile: &Settings) -> Movement {
    let number = |key| profile.number(key).unwrap_or_default();
    let speed = number("MaxSpeed");
    let is_whole = profile.flag("IsFlyer") && profile.flag("FlightObeysPitch");
    let acceleration = number("Acceleration") + if is_whole { speed } else { 0.0 };
    let flight = profile.flag("IsFlyer").then(|| {
        if is_whole {
            whole_flight(
                speed,
                acceleration,
                KOVAAKS.movement_read.air_braking * number("AerialFriction"),
            )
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
    };
    let movement = Movement {
        speed,
        directions: directions(profile),
        crouch_speed: number("MaxCrouchSpeed"),
        acceleration,
        friction: number("Friction"),
        braking_friction: KOVAAKS.common_engine.braking,
        braking_deceleration: number("BrakingDeceleration"),
        air_control: if is_whole { 1.0 } else { number("AirControl") },
        air_friction: if is_whole {
            0.0
        } else {
            number("AerialFriction")
        },
        keeps_direction: false,
        gravity: number("Gravity") * pull(),
        jump_speed,
        air_jumps: Some(air_jumps).filter(|air| air.count > 0 && jump_speed.max > 0.0),
        keeps_jumping: profile.flag("CanPogoJump"),
        jump_key: Some(jump_key(profile)),
        fall_speed: None,
        drag: drag(profile),
        step_height: number("StepUpHeight"),
        steepest_slope: KOVAAKS.movement_slopes.steepest_slope,
        bounces: profile.flag("BounceOffWalls"),
        flight,
        jetpack: has_jetpack(profile).then(|| Jetpack {
            acceleration: number("JetpackThrust"),
            speed: number("JetpackMaxZVelocity"),
            air_control: number("JetpackAirControlWithThrust"),
            delay: jetpack_delay(profile),
            fuel: ground_fuel(profile),
        }),
    };
    rules::apply(profile, movement)
}

/// Reads the fuel of a jetpack that only comes back on the ground. What comes back in the air becomes a part of the chance of
/// the jump key instead (see [`crate::flight::fuel`]).
fn ground_fuel(profile: &Settings) -> Option<Fuel> {
    let refill = profile.number("JetpackFuelIncPerSec").unwrap_or_default();
    let comes_back = refill > 0.0 && profile.flag("JetpackFuelRegensInAir");
    let size = profile.number("JetpackFullFuelTime");
    size.filter(|_| !comes_back).map(|size| Fuel {
        size,
        refill,
        debt: -KOVAAKS.flight_fuel.dry,
        block: KOVAAKS.flight_fuel.block,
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
    let animation = profile.number("RespawnAnimationDuration");
    let animation = animation
        .unwrap_or_default()
        .max(numbers.shortest_animation);
    JumpKey {
        remembers: profile.flag("AllowBufferedJumps"),
        blocked: [appears, numbers.settling + animation + appears],
        counts: numbers.jump_counts,
    }
}

/// Returns the flight of a character with `FlightObeysPitch`, whose highest speed and acceleration count for all
/// directions together, and which slows down steadily without a key (docs/porting-followup.md, C-100).
fn whole_flight(speed: f64, acceleration: f64, braking: f64) -> Flight {
    let is_braked = braking > 0.0 && speed > 0.0;
    Flight {
        up_speed: speed,
        down_speed: speed,
        up_acceleration: acceleration,
        down_acceleration: acceleration,
        stopping: Some(if is_braked {
            Flight::friction_like(braking, speed)
        } else {
            0.0
        }),
        level_braking: braking,
        ..Flight::default()
    }
}

/// Divides the speed and the acceleration of a character with `FlightObeysPitch` among the directions that a pattern
/// uses at once: ahead, sideways and up (docs/porting-followup.md, C-100). Returns what is only approximated by that.
pub(crate) fn share(
    profile: &Settings,
    movement: &mut Movement,
    patterns: &[Sourced<Pattern>],
) -> Option<&'static str> {
    let used = |pattern: &Pattern| {
        let swings = [pattern.sideways, pattern.forward, pattern.upward];
        swings.iter().flatten().count()
    };
    let most = patterns
        .iter()
        .map(|it| used(&it.value))
        .max()
        .unwrap_or_default();
    let is_shared =
        profile.flag("FlightObeysPitch") && patterns.iter().any(|it| it.value.upward.is_some());
    let flight = movement.flight.as_mut().filter(|_| is_shared && most > 1)?;
    let share = 1.0 / (most as f64).sqrt();
    let parts = [
        &mut movement.speed,
        &mut movement.acceleration,
        &mut flight.up_speed,
        &mut flight.down_speed,
        &mut flight.up_acceleration,
        &mut flight.down_acceleration,
    ];
    for part in parts {
        *part *= share;
    }
    Some(SHARED)
}

/// Returns the flight of another character, which has its own speeds up and down. Gravity always pulls it. Without
/// `UseAerialVerticalFriction`, each way up or down starts from rest and gravity does nothing on it, and only a character
/// without gravity stops when it lets its keys go (docs/porting-followup.md, C-100).
fn own_flight(profile: &Settings) -> Flight {
    let number = |key| profile.number(key).unwrap_or_default();
    let has_friction = profile.flag("UseAerialVerticalFriction");
    let gravity = number("Gravity") * pull();
    let pull = if has_friction { gravity } else { 0.0 };
    Flight {
        up_speed: number("FlightVelocityUp"),
        down_speed: number("FlightVelocityDown"),
        up_acceleration: number("FlightAccelUp") - pull,
        down_acceleration: number("FlightAccelDown") + pull,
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
        level_braking: 0.0,
        lands: true,
        pull: gravity,
        restarts: !has_friction,
        is_cut: true,
    }
}

/// Tells whether a character has a jetpack that can lift it. One whose fuel does not even last for a frame, and
/// does not come back in the air, does nothing (docs/porting-followup.md, C-097).
fn has_jetpack(profile: &Settings) -> bool {
    let fuel = profile.number("JetpackFullFuelTime");
    let has_fuel = fuel.is_none_or(|time| time > KOVAAKS.movement_read.frame)
        || profile.flag("JetpackFuelRegensInAir");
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
    let stays_off = jetpack_delay(body).is_infinite();
    let starts_late = number("JetpackActivationDelay") > KOVAAKS.movement_read.frame;
    let ends = number("JetpackFullFuelTime") < KOVAAKS.movement_read.endless;
    [
        (stays_off, "its jetpack still works after its first jump"),
        (starts_late, "its jetpack starts without a delay"),
        (ends, "the fuel of its jetpack never ends"),
    ]
    .into_iter()
    .filter(move |(is_lost, _)| is_used && *is_lost)
    .map(|(_, caveat)| caveat)
}
