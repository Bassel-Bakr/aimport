//! Writes how a bot pushes itself up from the ground.
//!
//! An event with its own timer does that, so it does not matter how often the bot changes its
//! movement profile. If the bot always lands after its pause is over, the event comes again and again
//! at once, and only works on the ground.
//!
//! After an event, a bot of the game cannot jump in the air, because only its own jump counts as the
//! first one. So one with jumps in the air jumps itself right after each landing instead. From
//! [`TWO_TIMERS`] on, a movement profile has another time for that than for the jumps in the air.

use super::events::NewEvent;
use super::{GRAVITY, SHORTEST_JUMP};
use crate::games::aimbeast::parts::{NamedValue, number};
use crate::model::profiles::{Boost, Bot, Movement, Range};

/// Version of a movement profile from which on it has one time between two tries to jump on the
/// ground, which starts at each landing, and another one in the air.
pub(super) const TWO_TIMERS: f64 = 2.2;

/// Names of an event that makes a bot jump on the ground when its timer ends.
const TIMER: [&str; 2] = ["TIMER", "JUMP"];

/// Reason for a bot whose jetpack cuts its push off.
const SLOWED: &str = "its pushes up are not faster than its jetpack while that is on";

/// Reason for a bot that does not push itself up at once.
const LATE: &str = "it waits before it pushes itself up for the first time";

/// Reason for a bot with a jetpack that lands before its pause is over.
const EARLY: &str = "it also pushes itself up again if it lands before it could do so";

/// Reason for a bot that jumps and pushes itself up, with one speed for both.
const ONE_SPEED: &str =
    "its jumps off the ground are as fast as its pushes up, if those are faster";

/// Reason for a bot that cannot jump in the air after an event.
const NO_AIR_JUMPS: &str = "it does not jump in the air after it has pushed itself up";

/// Tells whether a push comes right after each landing, because the bot is in the air for longer
/// than its pause. One with a jetpack only comes down now and then.
fn is_ready_at_landing(boost: &Boost, movement: &Movement) -> bool {
    movement.jetpack.is_some() || flight(boost, movement) >= boost.pause.mean()
}

/// Returns how long a bot is in the air after a push if nothing else lifts it.
fn flight(boost: &Boost, movement: &Movement) -> f64 {
    2.0 * boost.speed / (movement.gravity * GRAVITY)
}

/// Returns the push of a bot whose own jumps stand for it, because it also jumps in the air.
pub(super) fn jumped(bot: &Bot) -> Option<&Boost> {
    let movement = &bot.character.movement;
    let has_air_jumps = movement.air_jumps.is_some_and(|air| air.count > 0);
    let always_jumps = bot.patterns.iter().all(|it| it.value.jumps.is_some());
    let boost = &bot.boost.as_ref()?.value;
    let stands = has_air_jumps && always_jumps && movement.jetpack.is_none();
    (stands && is_ready_at_landing(boost, movement)).then_some(boost)
}

/// Returns the event that pushes a bot up, if its own jumps do not stand for that.
pub(super) fn event(bot: &Bot) -> Option<NewEvent> {
    let boost = &bot.boost.as_ref()?.value;
    let interval = if is_ready_at_landing(boost, &bot.character.movement) {
        Range::new(boost.delay.max, boost.delay.max)
    } else {
        boost.pause
    };
    let [min, max] = [interval.min, interval.max].map(|time| time.max(SHORTEST_JUMP));
    jumped(bot).is_none().then(|| NewEvent {
        names: TIMER,
        chance: 1.0,
        power: Some(boost.speed),
        interval: Some(Range::new(min, max)),
    })
}

/// Returns the records of a movement profile whose jumps stand for the pushes of a bot: the time
/// between two tries on the ground and in the air. Each works by the same chance.
pub(super) fn timers(boost: &Boost, air_time: f64, chance: f64) -> Vec<NamedValue> {
    let ground_time = (boost.delay.mean() * chance).max(SHORTEST_JUMP);
    vec![
        ("GameVersion", number(TWO_TIMERS)),
        ("JumpTimer", number(ground_time)),
        ("JumpTimerMax", number(ground_time)),
        ("InAirJumpTimer", number(air_time)),
        ("InAirJumpTimerMax", number(air_time)),
    ]
}

/// Returns how much of its time a bot is in the air only because it pushes itself up.
pub(super) fn time_in_air(bot: &Bot) -> f64 {
    let movement = &bot.character.movement;
    let share = bot.boost.as_ref().map(|boost| {
        let boost = &boost.value;
        let time = flight(boost, movement);
        time / (time + boost.delay.mean()).max(boost.pause.mean())
    });
    share.unwrap_or_default()
}

/// Returns what a bot loses of its pushes up.
pub(in crate::games::aimbeast) fn losses(
    boost: &Boost,
    bot: &Bot,
) -> impl Iterator<Item = &'static str> + use<> {
    let movement = &bot.character.movement;
    let jumps = bot.patterns.iter().any(|it| it.value.jumps.is_some());
    let stands = jumped(bot).is_some();
    let has_air_jumps = movement.air_jumps.is_some() && jumps;
    let limit = movement.jetpack.filter(|_| jumps);
    let found = [
        (!boost.waits && !is_ready_at_landing(boost, movement), LATE),
        (stands && movement.jump_speed != boost.speed, ONE_SPEED),
        (
            movement.jetpack.is_some() && flight(boost, movement) < boost.pause.mean(),
            EARLY,
        ),
        (has_air_jumps && !stands, NO_AIR_JUMPS),
        (limit.is_some_and(|it| it.speed < boost.speed), SLOWED),
    ];
    let found = found.into_iter().filter(|(is_lost, _)| *is_lost);
    found.map(|(_, reason)| reason)
}
