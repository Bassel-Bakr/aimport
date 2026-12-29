//! Reads the timer after which a bot tries to jump with a movement profile, and how it does so in a scenario that is played
//! (docs/app.md).

use crate::AIMBEAST;
use crate::file::files::Profile;
use contracts::scenario::profiles::Range;
use simulation::zones::hops::Hops;

/// Returns how a bot tries to jump with a movement profile, if it does.
pub(crate) fn hops(profile: &Profile, bot: &Profile) -> Option<Hops> {
    let [pause, air_pause] = pauses(profile);
    profile.flag("CanJump?").then(|| Hops {
        pause,
        air_pause,
        chance: profile.number("JumpChance"),
        speed: bot.number("JumpVelocity"),
        most: profile.number("JumpMaxCount") as u32,
        room: room(bot),
        restarts: restarts(profile),
    })
}

/// Returns the same for a recorded movement, which always has these times and one jump (`LoadMovementProfile` in `AB_M_BOT`).
pub(crate) fn recorded(profile: &Profile, bot: &Profile) -> Hops {
    let time = AIMBEAST.play_gaits.recorded_timer;
    let pause = Range::new(time, time);
    Hops {
        pause,
        air_pause: pause,
        chance: profile.number("JumpChance"),
        speed: bot.number("JumpVelocity"),
        most: 1,
        room: room(bot),
        restarts: restarts(profile),
    }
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

/// Returns the room above its body that a bot needs for a jump, whether its movement profile, one of its events or its
/// jetpack wants that. The game measures it from the top of the target.
pub(crate) fn room(bot: &Profile) -> f64 {
    let room = bot.number("MinJumpCeilingClearance");
    if room == 0.0 { f64::NEG_INFINITY } else { room }
}

#[cfg(test)]
mod tests;
