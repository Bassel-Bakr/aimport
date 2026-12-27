//! Reads the timer after which a bot tries to jump with a movement profile, for a scenario that is played (docs/app.md).

use crate::AIMBEAST;
use crate::file::files::Profile;
use contracts::scenario::profiles::Range;
use simulation::zones::hops::Hops;

/// Returns how a bot tries to jump with a movement profile, if it does. The top of its body is this far above the place from
/// which the game measures the room that it needs.
pub(crate) fn hops(profile: &Profile, bot: &Profile, top: f64) -> Option<Hops> {
    let speed = bot.number("JumpVelocity");
    let version = profile.number("GameVersion") + AIMBEAST.common_lifts.rounding;
    let has_two = version >= AIMBEAST.jump_boosts.two_timers;
    let first = profile.number("JumpTimer");
    let pause = if version >= AIMBEAST.jump_boosts.drawn_timer {
        between(first, profile.number("JumpTimerMax"))
    } else {
        Range::new(first, first)
    };
    let air_pause = if has_two {
        between(
            profile.number("InAirJumpTimer"),
            profile.number("InAirJumpTimerMax"),
        )
    } else {
        pause
    };
    profile.flag("CanJump?").then(|| Hops {
        pause,
        air_pause,
        chance: profile.number("JumpChance"),
        speed,
        most: (profile.number("JumpMaxCount") as u32).max(1),
        room: room(bot, top),
        restarts: has_two,
    })
}

/// Returns all times between two ends in any order.
fn between(one: f64, other: f64) -> Range {
    Range::new(one.min(other), one.max(other))
}

/// Returns the room above its body that a bot needs for a jump.
fn room(bot: &Profile, top: f64) -> f64 {
    let room = bot.number("MinJumpCeilingClearance");
    if room == 0.0 {
        f64::NEG_INFINITY
    } else {
        room - top
    }
}

#[cfg(test)]
mod tests;
