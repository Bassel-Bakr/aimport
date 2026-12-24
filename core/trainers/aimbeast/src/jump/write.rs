//! Writes and reads how a bot jumps.
//!
//! A bot in the model holds its jump key for whole intervals of the mean length m. In the game,
//! it tries to jump after each time by a chance. These lead to as many jumps:
//!
//! | The key is held | Time | Chance |
//! |---|---|---|
//! | by a chance p, and must be released before the next jump | 3m | 3p(1 - p) |
//! | by a chance p, and the bot jumps at each landing meanwhile | m(1 - p) | p |
//! | in turns with another key | 2m, with two pauses | 1 |
//!
//! That is for a bot that keeps its movement profile. If it changes it, the model decides about the
//! key at once, or after the running interval if the profiles come in order. In the game, the bot
//! first waits for the whole time after a change, and never jumps if the next one comes before. So
//! [`tries_in`] fits the time into that of the profile, and [`keys_in`] does the opposite.
//!
//! If the jumps also stand for pushes up, [`boosts`] says when they come.

use crate::common::events::write::NewEvent;
use crate::common::lifts::Way;
use crate::common::steering::Steering;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use crate::jump::air::flight_time;
use crate::jump::boosts;
use crate::jump::jetpack::jetpack_records;
use crate::jump::jetpack::key_records;
use crate::jump::tries::tries;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Held;
use contracts::model::profiles::Jumps;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Pattern;

/// Names of an event that gives a jump off the ground another speed.
pub(crate) const ON_JUMP: [&str; 2] = ["ON JUMP", "JUMP"];

/// Reason for a bot that still holds its jump key when it lands after a jump in the air.
const LANDING: &str = "it does not jump at once when it lands with its jump key held";

/// Reason for a bot whose jetpack has to make its jumps in the air.
const NO_JETPACK: &str =
    "it loses its jetpack, because Aimbeast needs one for this many jumps in the air";

/// Reason for a bot whose key is never up, so that only one that stands on the ground at once can
/// jump.
const NEVER: &str = "it never jumps, not even once if it stands on the ground where it appears";

/// Reason for a bot whose jetpack has to make its jumps in the air, also while it falls for the first
/// time.
const BEFORE_LANDING: &str = "it can already jump in the air before it has landed once";

/// Reason for a bot whose jetpack makes all its jumps equally fast.
const ONE_JUMP: &str = "its jumps off the ground are as fast as those in the air";

/// Reason for a bot that keeps its jetpack and loses its jumps in the air.
const NO_AIR_JUMPS: &str =
    "it does not jump in the air, because an Aimbeast bot either jumps in the air or has a jetpack";

/// Reason for a bot whose jetpack is on and off in turns, and on first.
const LATE: &str = "it waits before it uses its jetpack for the first time";

/// Reason for a bot that only jumps with the help of its jetpack.
const NO_JUMP: &str = "it does not jump off the ground before its jetpack starts";

/// Reason for a bot that has to wait after its landing, but jumps again soon in the model.
const RARER: &str = "it jumps less often, because it only tries again some time after it lands";

/// Part of the time between two tries from which on a landing comes long before the next one.
const LONG_BEFORE: f64 = 1.0 / 3.0;

/// Times between two tries from which on a flight is so long that the wait after it hardly matters.
const LONG_FLIGHT: f64 = 3.0;

/// Returns the records of a bot that jumps with any of its movement profiles, and adds the events
/// that it needs for that. The jumps are those of its most common one, if that has some. Its control in
/// the air is stronger by a factor.
pub(crate) fn bot_records(
    jumps: Option<Jumps>,
    bot: &Bot,
    strength: f64,
    events: &mut Vec<NewEvent>,
    reasons: &mut Vec<&'static str>,
) -> Vec<NamedValue> {
    let movement = &bot.character.movement;
    let way = Way::new(movement);
    let air_control = Steering::of_bot(bot, strength).air_control;
    let records = match (way, jumps) {
        (Way::Tries, _) => try_records(bot, events),
        (Way::Key(speed), Some(jumps)) => key_records(speed, jumps, air_control),
        (Way::Jetpack(it), Some(jumps)) => jetpack_records(it, jumps, air_control),
        (_, None) => return Vec::new(),
    };
    reasons.extend(losses(way, jumps, movement));
    records
}

/// Returns what a bot loses of its jumps or of its jetpack.
fn losses(
    way: Way,
    jumps: Option<Jumps>,
    movement: &Movement,
) -> impl Iterator<Item = &'static str> + use<> {
    let is_key = matches!(way, Way::Key(_));
    let is_jetpack = matches!(way, Way::Jetpack(_));
    let has_air_jumps = movement.air_jumps.is_some();
    let in_turns = jumps.is_some_and(|jumps| matches!(jumps.held, Held::InTurns { .. }));
    let never_up = jumps.is_some_and(|jumps| jumps.held == Held::ByChance(1.0));
    let falls = !movement.floats();
    let found = [
        (is_key && movement.jetpack.is_some(), NO_JETPACK),
        (is_key && way != Way::Key(movement.jump_speed), ONE_JUMP),
        (is_key && falls, BEFORE_LANDING),
        (
            way == Way::Tries && never_up && falls && !movement.keeps_jumping,
            NEVER,
        ),
        (
            !is_jetpack && (has_air_jumps || in_turns) && movement.keeps_jumping,
            LANDING,
        ),
        (is_jetpack && in_turns, LATE),
        (is_jetpack && has_air_jumps, NO_AIR_JUMPS),
        (is_jetpack && movement.jump_speed > 0.0, NO_JUMP),
    ];
    let found = found.into_iter();
    found.filter_map(|(is_lost, reason)| is_lost.then_some(reason))
}

/// Returns the records of a bot that jumps with its movement profile. That one first waits,
/// and only knows jumps of a single speed, so an event gives those off the ground another one. If they
/// stand for pushes up, the faster of both decides.
fn try_records(bot: &Bot, events: &mut Vec<NewEvent>) -> Vec<NamedValue> {
    let movement = &bot.character.movement;
    let boost = boosts::jumped(bot).map_or(0.0, |boost| boost.speed);
    let start = movement.jump_speed.max(boost);
    let air = movement.air_jumps;
    let speed = air.map_or(movement.jump_speed, |air| air.speed);
    if speed != start {
        events.push(jump(ON_JUMP, 1.0, start));
    }
    vec![("JumpVelocity", number(speed))]
}

/// Builds an event that makes a bot jump by this chance and with this speed.
fn jump(names: [&'static str; 2], chance: f64, speed: f64) -> NewEvent {
    NewEvent {
        names,
        chance,
        power: Some(speed),
        interval: None,
    }
}

/// Returns the records of a movement profile of a bot for its jumps.
pub(crate) fn pattern_records(pattern: &Pattern, bot: &Bot) -> Vec<NamedValue> {
    let movement = &bot.character.movement;
    let tries = tries(pattern, bot).filter(|_| Way::new(movement) == Way::Tries);
    let Some([timer, chance]) = tries else {
        return Vec::new();
    };
    let count = movement.air_jumps.map_or(0, |air| air.count);
    let timers = boosts::jumped(bot).map_or_else(
        || vec![("JumpTimer", number(timer))],
        |boost| boosts::timers(boost, timer, chance),
    );
    let mut records = vec![
        ("CanJump?", Value::Bool(true)),
        ("JumpChance", number(chance)),
        ("JumpMaxCount", Value::Int(count as i32 + 1)),
    ];
    records.extend(timers);
    records
}

/// Says whether a bot jumps less often with a movement profile than in the model, because it lands long
/// before its next try. If it already lands before the first one, the time between them is right.
pub(crate) fn loss(pattern: &Pattern, bot: &Bot) -> Option<&'static str> {
    let movement = &bot.character.movement;
    let [timer, _] = tries(pattern, bot).filter(|_| Way::new(movement) == Way::Tries)?;
    let flight = flight_time(movement) / timer;
    let is_long_before = flight.ceil() - flight > LONG_BEFORE;
    ((1.0..LONG_FLIGHT).contains(&flight) && is_long_before).then_some(RARER)
}
