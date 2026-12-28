//! Reads the timer after which a bot tries to jump with a movement profile, and how it does so in a scenario that is played
//! (docs/app.md).

use crate::AIMBEAST;
use crate::file::files::Profile;
use contracts::scenario::profiles::Range;
use simulation::zones::hops::Hops;

/// Returns how a bot tries to jump with a movement profile, if it does. The top of its body is this far above the place from
/// which the game measures the room that it needs.
pub(crate) fn hops(profile: &Profile, bot: &Profile, top: f64) -> Option<Hops> {
    let [pause, air_pause] = pauses(profile);
    profile.flag("CanJump?").then(|| Hops {
        pause,
        air_pause,
        chance: profile.number("JumpChance"),
        speed: bot.number("JumpVelocity"),
        most: (profile.number("JumpMaxCount") as u32).max(1),
        room: room(bot, top),
        restarts: restarts(profile),
    })
}

/// Returns the times between two tries to jump from the ground and in the air. A time of 0 never ends.
pub(crate) fn pauses(profile: &Profile) -> [Range; 2] {
    let first = profile.number("JumpTimer");
    let pause = if is_from(profile, AIMBEAST.jump_boosts.drawn_timer) {
        between(first, profile.number("JumpTimerMax"))
    } else {
        Range::new(first, first)
    };
    let air_pause = if is_from(profile, AIMBEAST.jump_boosts.two_timers) {
        between(
            profile.number("InAirJumpTimer"),
            profile.number("InAirJumpTimerMax"),
        )
    } else {
        pause
    };
    [pause, air_pause]
}

/// Tells whether each landing starts the timer of a movement profile anew.
pub(crate) fn restarts(profile: &Profile) -> bool {
    is_from(profile, AIMBEAST.jump_boosts.two_timers)
}

/// Tells whether a movement profile has some version of the game or a later one.
fn is_from(profile: &Profile, version: f64) -> bool {
    profile.number("GameVersion") + AIMBEAST.common_lifts.rounding >= version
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
