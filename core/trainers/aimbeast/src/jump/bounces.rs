//! Reads bots that an event throws up from the ground, at each landing or by a timer (docs/porting-followup.md, C-099).

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::events::read::{Event, take};
use crate::jump::counts::{Stays, fit};
use crate::jump::tries::Tries;
use contracts::scenario::profiles::{Boost, Held, Jumps, Movement, Range};

/// What starts an event at a landing.
const LANDED: &str = "ON LANDED";

/// Names of the event that throws a bot up from the ground when its timer ends.
const TIMER: [&str; 2] = ["TIMER", "JUMP"];

/// Names of the events that throw a bot up from the ground.
const THROWS: [[&str; 2]; 3] = [[LANDED, "JUMP"], [LANDED, "JUMP (IN AIR)"], TIMER];

/// How an event throws a bot up from the ground.
struct Throw {
    /// Speeds up that it draws from.
    powers: Range,
    /// When it comes, if that is not at each landing.
    tries: Option<Tries>,
}

/// Returns how an event throws a bot up, if the jumps of a bot can stand for that. If a timer always throws it up as fast,
/// that is a push instead (see [`boosts`](super::boosts)), unless the bot already has one.
fn thrown(event: &Event, has_push: bool) -> Option<Throw> {
    let powers = THROWS
        .into_iter()
        .find_map(|names| event.powers_of(names))?;
    if event.trigger == LANDED && event.chance == 1.0 {
        let tries = None;
        return Some(Throw { powers, tries });
    }
    let is_jump = has_push || powers.min != powers.max;
    let comes = event.is(TIMER) && is_jump && event.chance > 0.0;
    comes.then(|| Throw {
        powers,
        tries: Some(Tries {
            timer: event.interval.mean(),
            chance: event.chance,
            air_jumps: 0,
            swap_time: None,
            pauses: [event.interval; 2],
            restarts: false,
        }),
    })
}

/// Takes the event out of a list that throws a bot up from the ground, and adds its powers to the movement. Returns when
/// the bot holds its jump key for the same, which is always if the event comes at each landing. For a bot that also jumps by
/// itself, only an event that comes with each landing counts, because its own jumps never come after that. Another timer may
/// also push it up.
pub(crate) fn read(
    events: &mut Vec<Event>,
    movement: &mut Movement,
    push: Option<&Boost>,
    jumps_itself: bool,
) -> Option<Jumps> {
    if movement.gravity <= 0.0 || movement.jetpack.is_some() {
        return None;
    }
    let at_landing = take(events, |event| {
        thrown(event, false).filter(|_| event.trigger == LANDED)
    });
    let by_timer = |event: &Event| thrown(event, push.is_some()).filter(|_| !jumps_itself);
    let Throw { powers, tries } = at_landing.or_else(|| take(events, by_timer))?;
    movement.jump_speed = powers;
    movement.air_jumps = None;
    movement.keeps_jumping = tries.is_none_or(Tries::keeps_jumping);
    Some(tries.map_or_else(always, |tries| timed(tries, movement, push)))
}

/// Returns the jumps of a bot that a timer throws up, and maybe another one.
fn timed(tries: Tries, movement: &Movement, push: Option<&Boost>) -> Jumps {
    let mut keys = [Some(tries.jumps(movement.keeps_jumping, None))];
    fit(
        &[Some(tries)],
        [&Stays::endless(); 2],
        (movement, push),
        &mut keys,
    );
    keys[0].unwrap_or_else(always)
}

/// Returns the jumps of a bot that never lets go of its key.
fn always() -> Jumps {
    let time = AIMBEAST.jump_bounces.held;
    Jumps {
        interval: Range::new(time, time),
        held: Held::ByChance(1.0),
    }
}
