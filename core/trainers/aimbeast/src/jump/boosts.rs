//! Writes how a bot pushes itself up.
//!
//! An event with its own timer does that, so it does not matter how often the bot changes its
//! movement profile. If the bot always lands after its pause is over, the event comes again and again
//! at once, and only works on the ground. A push that also leads along is a leap instead (see
//! [`leaps`](super::leaps)), and only needs an event if it changes the health of the bot.
//!
//! After an event, a bot of the game cannot jump in the air, because only its own jump counts as the
//! first one. So one with jumps in the air jumps itself right after each landing instead. From
//! [`TWO_TIMERS`] on, a movement profile has another time for that than for the jumps in the air.

use crate::common::events::read::{Event, take};
use crate::common::events::write::NewEvent;
use crate::common::lifts::SHORTEST_JUMP;
use crate::file::files::Profile;
use crate::file::parts::{NamedValue, number};
use contracts::SCENARIO;
use contracts::scenario::Sourced;

use contracts::scenario::profiles::{Boost, Bot, Movement, Range};

/// Version of a movement profile from which on it has one time between two tries to jump on the
/// ground, which starts at each landing, and another one in the air.
pub(crate) const TWO_TIMERS: f64 = 2.2;

/// Names of an event that makes a bot jump on the ground when its timer ends.
const TIMER: [&str; 2] = ["TIMER", "JUMP"];

/// Names of an event that makes a bot jump when its timer ends, even in the air.
const AIR_TIMER: [&str; 2] = ["TIMER", "JUMP (IN AIR)"];

/// Names of an event that changes the health of a bot when it leaps.
const LEAP: [&str; 2] = ["ON LEAP", "UPDATE HEALTH"];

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

/// Reason for a bot that keeps its speed up or down when it pushes itself up.
pub(crate) const REPLACES: &str = "a push in the air does not add to the speed up that it has";

/// Reason for a bot that gets or loses health with each push straight up.
const NO_HEALTH: &str = "its pushes up do not change its health";

/// Names of an event that pushes a bot up when its timer ends, even in the air.
const AIR_JUMP: [&str; 2] = ["TIMER", "JUMP (IN AIR)"];

/// Names of an event that pushes a bot up when its timer ends, if it is on the ground.
const JUMP: [&str; 2] = ["TIMER", "JUMP"];

/// Tells whether a push comes right after each landing, because the bot is in the air for longer
/// than its pause. One with a jetpack only comes down now and then.
fn is_ready_at_landing(boost: &Boost, movement: &Movement) -> bool {
    let stays_up = movement.jetpack.is_some() || flight(boost, movement) >= boost.pause.mean();
    stays_up && !boost.in_air
}

/// Returns how long a bot is in the air after a push if nothing else lifts it.
fn flight(boost: &Boost, movement: &Movement) -> f64 {
    2.0 * boost.speed / (movement.gravity * SCENARIO.map.gravity)
}

/// Returns the push of a bot whose own jumps stand for it, because it also jumps in the air.
pub(crate) fn jumped(bot: &Bot) -> Option<&Boost> {
    let movement = &bot.character.movement;
    let has_air_jumps = movement.air_jumps.is_some_and(|air| air.count > 0);
    let always_jumps = bot.patterns.iter().all(|it| it.value.jumps.is_some());
    let boost = &bot.boost.as_ref()?.value;
    let stands = has_air_jumps && always_jumps && movement.jetpack.is_none();
    (stands && is_ready_at_landing(boost, movement)).then_some(boost)
}

/// Returns the event that pushes a bot up, if its own jumps do not stand for that, or the one that
/// changes its health when it leaps.
pub(crate) fn event(bot: &Bot) -> Option<NewEvent> {
    let boost = &bot.boost.as_ref()?.value;
    if boost.along.is_some() {
        return (boost.health != 0.0).then_some(NewEvent {
            names: LEAP,
            chance: 1.0,
            power: Some(Range::new(boost.health, boost.health)),
            interval: None,
        });
    }
    let interval = if is_ready_at_landing(boost, &bot.character.movement) {
        Range::new(boost.delay.max, boost.delay.max)
    } else {
        boost.pause
    };
    let [min, max] = [interval.min, interval.max].map(|time| time.max(SHORTEST_JUMP));
    jumped(bot).is_none().then(|| NewEvent {
        names: if boost.in_air { AIR_TIMER } else { TIMER },
        chance: 1.0,
        power: Some(Range::new(boost.speed, boost.speed)),
        interval: Some(Range::new(min, max)),
    })
}

/// Returns the records of a movement profile whose jumps stand for the pushes of a bot: the time
/// between two tries on the ground and in the air. Each works by the same chance.
pub(crate) fn timers(boost: &Boost, air_time: f64, chance: f64) -> Vec<NamedValue> {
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
pub(crate) fn time_in_air(bot: &Bot) -> f64 {
    let movement = &bot.character.movement;
    let share = bot.boost.as_ref().map(|boost| {
        let boost = &boost.value;
        let time = flight(boost, movement);
        time / (time + boost.delay.mean()).max(boost.pause.mean())
    });
    share.unwrap_or_default()
}

/// Returns what a bot loses of its pushes straight up.
pub(crate) fn losses(boost: &Boost, bot: &Bot) -> impl Iterator<Item = &'static str> + use<> {
    let movement = &bot.character.movement;
    let jumps = bot.patterns.iter().any(|it| it.value.jumps.is_some());
    let stands = jumped(bot).is_some();
    let has_air_jumps = movement.air_jumps.is_some() && jumps;
    let limit = movement.jetpack.filter(|_| jumps);
    let found = [
        (!boost.waits && !is_ready_at_landing(boost, movement), LATE),
        (
            stands && movement.jump_speed != Range::new(boost.speed, boost.speed),
            ONE_SPEED,
        ),
        (
            is_ready_at_landing(boost, movement) && flight(boost, movement) < boost.pause.mean(),
            EARLY,
        ),
        (boost.health != 0.0, NO_HEALTH),
        (boost.adds, REPLACES),
        (has_air_jumps && !stands, NO_AIR_JUMPS),
        (limit.is_some_and(|it| it.speed < boost.speed), SLOWED),
    ];
    let found = found.into_iter().filter(|(is_lost, _)| *is_lost);
    found.map(|(_, reason)| reason)
}

/// Takes the first event out of a list by which a timer pushes a bot that falls up, always as fast,
/// and returns that push.
pub(crate) fn read(
    events: &mut Vec<Event>,
    bot: &Profile,
    movement: &Movement,
) -> Option<Sourced<Boost>> {
    if movement.gravity == 0.0 {
        return None;
    }
    take(events, |event| {
        let kinds = [(AIR_JUMP, true), (JUMP, false)];
        let (speed, names, in_air) = kinds.into_iter().find_map(|(names, in_air)| {
            event.power_of(names).map(|speed| (speed, names, in_air))
        })?;
        let (pause, _) = event.timed(names)?;
        let boost = Boost {
            speed,
            adds: false,
            along: None,
            in_air,
            health: 0.0,
            pause,
            delay: if in_air {
                Range::default()
            } else {
                Range::new(0.0, pause.max)
            },
            waits: true,
        };
        Some(event.sourced(bot, boost))
    })
}
