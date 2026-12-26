//! Writes how a bot jumps.

use crate::common::events::write::NewEvent;
use crate::common::lifts::Way;
use crate::common::steering::Steering;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number};
use crate::jump::air::flight_time;
use crate::jump::boosts;
use crate::jump::jetpack::{jetpack_records, key_records};
use crate::jump::tries::tries;
use contracts::scenario::profiles::{Bot, Held, Jumps, Pattern, Range};

/// Names of an event that gives a jump off the ground another speed, or a random one.
pub(crate) const ON_JUMP: [&str; 2] = ["ON JUMP", "JUMP"];

/// Reason for a bot that still holds its jump key when it lands after a jump in the air.
const LANDING: &str = "it does not jump at once when it lands with its jump key held";

/// Reason for a bot whose jetpack has to make its jumps in the air.
const NO_JETPACK: &str =
    "it loses its jetpack, because Aimbeast needs one for this many jumps in the air";

/// Reason for a bot that would never jump with its jetpack.
const HELD_DOWN: &str =
    "it loses its jetpack, which is too weak to lift it and would keep it from jumping in Aimbeast";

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

/// Reason for a bot that jumps off the ground and has a jetpack.
const APART: &str = "its jumps off the ground and the starts of its jetpack come at different times, and its jetpack \
     slows down a faster jump";

/// Reason for a bot that has to wait after its landing, but jumps again soon in the neutral scenario.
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
    let way = Way::new(bot);
    let air_control = Steering::of_bot(bot, strength).air_control;
    let records = match (way, jumps) {
        (Way::Tries, _) => try_records(bot, events),
        (Way::Key(speed), Some(jumps)) => key_records(speed, jumps, air_control),
        (Way::Jetpack(it), Some(jumps)) => jetpack_records(it, jumps, air_control),
        (_, None) => return Vec::new(),
    };
    reasons.extend(losses(way, jumps, bot));
    records
}

/// Returns what a bot loses of its jumps or of its jetpack.
fn losses(way: Way, jumps: Option<Jumps>, bot: &Bot) -> impl Iterator<Item = &'static str> + use<> {
    let movement = &bot.character.movement;
    let is_key = matches!(way, Way::Key(_));
    let is_jetpack = matches!(way, Way::Jetpack(_));
    let has_air_jumps = movement.air_jumps.is_some();
    let in_turns = jumps.is_some_and(|jumps| matches!(jumps.held, Held::InTurns { .. }));
    let never_up = jumps.is_some_and(|jumps| jumps.held == Held::ByChance(1.0));
    let falls = !movement.floats();
    let found = [
        (is_key && movement.jetpack.is_some(), NO_JETPACK),
        (way == Way::Tries && movement.jetpack.is_some(), HELD_DOWN),
        (is_key && !is_as_fast(way, movement.jump_speed), ONE_JUMP),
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
        (is_jetpack && movement.jump_speed.max > 0.0, APART),
    ];
    let found = found.into_iter();
    found.filter_map(|(is_lost, reason)| is_lost.then_some(reason))
}

/// Tells whether a jetpack for the jump key makes all jumps as fast as those off the ground.
fn is_as_fast(way: Way, Range { min, max }: Range) -> bool {
    [min, max].iter().all(|speed| way == Way::Key(*speed))
}

/// Returns the records of a bot that jumps with its movement profile. That one first waits,
/// and only knows jumps of a single speed, so an event gives those off the ground another one or draws
/// one for each (docs/porting-followup.md, C-096). If they stand for pushes up, the faster of both decides.
fn try_records(bot: &Bot, events: &mut Vec<NewEvent>) -> Vec<NamedValue> {
    let movement = &bot.character.movement;
    let boost = boosts::jumped(bot).map_or(0.0, |boost| boost.speed);
    let Range { min, max } = movement.jump_speed;
    let start = Range::new(min.max(boost), max.max(boost));
    let speed = movement.air_jumps.map_or(max, |air| air.speed);
    if start != Range::new(speed, speed) {
        events.push(jump(ON_JUMP, 1.0, start));
    }
    vec![("JumpVelocity", number(speed))]
}

/// Builds an event that makes a bot jump by this chance and with one of these speeds.
fn jump(names: [&'static str; 2], chance: f64, speeds: Range) -> NewEvent {
    NewEvent {
        names,
        chance,
        power: Some(speeds),
        interval: None,
    }
}

/// Returns the records of a movement profile of a bot for its jumps. One with a jetpack only jumps off the ground, and
/// while its jetpack is off (docs/porting-followup.md, C-097).
pub(crate) fn pattern_records(pattern: &Pattern, bot: &Bot) -> Vec<NamedValue> {
    let movement = &bot.character.movement;
    let way = Way::new(bot);
    let jumps =
        way == Way::Tries || matches!(way, Way::Jetpack(_)) && movement.jump_speed.max > 0.0;
    let Some([timer, chance]) = tries(pattern, bot).filter(|_| jumps) else {
        return Vec::new();
    };
    let air_jumps = movement.air_jumps.filter(|_| way == Way::Tries);
    let count = air_jumps.map_or(0, |air| air.count);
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

/// Says whether a bot jumps less often with a movement profile than in the neutral scenario, because it lands long
/// before its next try. If it already lands before the first one, the time between them is right.
pub(crate) fn loss(pattern: &Pattern, bot: &Bot) -> Option<&'static str> {
    let movement = &bot.character.movement;
    let [timer, _] = tries(pattern, bot).filter(|_| Way::new(bot) == Way::Tries)?;
    let flight = flight_time(movement) / timer;
    let is_long_before = flight.ceil() - flight > LONG_BEFORE;
    ((1.0..LONG_FLIGHT).contains(&flight) && is_long_before).then_some(RARER)
}
