//! Writes and reads how a bot crouches (docs/porting-followup.md, C-022).
//!
//! In the game, a bot tries to crouch each time that a timer T ends, by a chance c. A success
//! makes it crouch for a time d, or starts that time anew. With P as the chance that no try
//! within d succeeds, and r as the rest of d after the last of these tries, it crouches for
//! T(1/P - 1)/c + r at once on average, and stands for T/c - r.
//!
//! A bot in the model crouches in intervals of the mean length a by a chance p each, so it crouches
//! for a/(1 - p) at once and stands for a/p. The timer starts anew with each movement profile, and
//! some bots change that quickly. So the new one is as short as it can be.

use crate::common::bodies::is_capsule;
use crate::common::events::write::NewEvent;
use crate::common::events::write::must_wait;
use crate::crouch::tries::Tries;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Crouching;
use contracts::model::profiles::Held;
use contracts::model::profiles::Hitbox;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Range;

/// Reason for a bot whose single times of crouching and standing differ.
pub(crate) const TIMES: &str =
    "it crouches as often and as long on average, but the single times are different";

/// Reason for a bot that crouches in the air.
const FEET: &str = "it also pulls up its feet when it crouches in the air";

/// Reason for a bot that does not crouch in the game.
const LOST: &str =
    "it does not crouch like this in Aimbeast, so it always has the mean of its speeds";

/// Reason for a bot whose own speed comes back a little later in each round.
const LATER: &str = "it changes back to its own speed 0.05 s later each time";

/// Names of the event by which a timer changes the speed of a bot.
pub(crate) const CHANGE: [&str; 2] = ["TIMER", "SPEED UP/DOWN"];

/// Seconds by which the event that brings the own speed back comes later than the one before it, which its
/// timer may delay by a frame twice as often.
pub(crate) const DELAY: f64 = 0.05;

/// Shortest time for which a bot can keep each of two speeds by events.
const SHORTEST_TURN: f64 = 1.0;

/// Returns how a bot crouches with a movement profile, if it does that in the game. Crouching
/// changes the speed, so it would start a bot that waits for a hit.
fn possible(pattern: &Pattern, bot: &Bot) -> Option<(Crouching, f64)> {
    let crouching = pattern.crouching?;
    let Held::ByChance(chance) = crouching.held else {
        return None;
    };
    let can_crouch = is_capsule(&bot.character.hitbox) && !must_wait(bot);
    can_crouch.then_some((crouching, chance))
}

/// Returns how long a bot has each of two speeds, and the second one as a part of its own, if events can
/// change between them (docs/porting-followup.md, C-081).
fn turns(pattern: &Pattern, bot: &Bot) -> Option<(f64, f64)> {
    let Crouching {
        interval,
        held,
        speed,
        height,
    } = pattern.crouching?;
    let is_even = interval.min == interval.max && interval.min >= SHORTEST_TURN;
    let is_in_turns = matches!(held, Held::InTurns { pause } if pause.max == 0.0);
    let is_free = bot.patterns.len() == 1
        && bot.freeze.is_none()
        && bot.character.movement.flight.is_none()
        && !must_wait(bot);
    (is_even && is_in_turns && is_free && height == 1.0).then_some((interval.min, speed))
}

/// Returns the events that change a bot between two speeds, if it needs some.
pub(crate) fn events(bot: &Bot) -> Vec<NewEvent> {
    let mut patterns = bot.patterns.iter();
    let Some((time, speed)) = patterns.find_map(|pattern| turns(&pattern.value, bot)) else {
        return Vec::new();
    };
    let event = |(speed, time)| NewEvent {
        names: CHANGE,
        chance: 1.0,
        power: Some(speed),
        interval: Some(Range::new(time, time)),
    };
    [(speed, time), (1.0, 2.0 * time + DELAY)].map(event).into()
}

/// Returns the part of its speed that a bot always has with a movement profile, because it does
/// not crouch in the game as it should.
pub(crate) fn lasting_speed(pattern: &Pattern, bot: &Bot) -> f64 {
    let is_right = possible(pattern, bot).is_some() || turns(pattern, bot).is_some();
    if is_right { 1.0 } else { pattern.mean_speed() }
}

/// Returns the reason for a bot that does not crouch in the game with one of its patterns, or not quite as
/// it should.
pub(crate) fn loss(bot: &Bot) -> Option<&'static str> {
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let is_late = patterns.clone().any(|it| turns(it, bot).is_some());
    let is_lost = |it: &Pattern| it.crouching.is_some() && possible(it, bot).is_none();
    let is_lost = patterns.any(is_lost);
    is_lost.then_some(if is_late { LATER } else { LOST })
}

/// Returns the records of a movement profile for crouching, and adds what is lost. A bot goes on
/// trying to crouch with a profile that does not allow it, so that one gets no chance if another
/// one has some.
pub(crate) fn records(
    pattern: &Pattern,
    bot: &Bot,
    reasons: &mut Vec<&'static str>,
) -> Vec<NamedValue> {
    let Some((crouching, chance)) = possible(pattern, bot) else {
        let mut others = bot.patterns.iter();
        let crouches = others.any(|other| possible(&other.value, bot).is_some());
        let nothing = [
            ("CrouchChance", number(0.0)),
            ("CrouchHeightMultiplier", number(1.0)),
        ];
        return nothing.into_iter().filter(|_| crouches).collect();
    };
    let hitbox = &bot.character.hitbox;
    let tries = Tries::new(crouching.interval.mean(), chance);
    let is_in_air = pattern.jumps.is_some() || bot.character.movement.floats();
    reasons.extend((chance < 1.0).then_some(TIMES));
    reasons.extend((is_in_air && crouching.height != 1.0).then_some(FEET));
    vec![
        ("CanCrouch?", Value::Bool(true)),
        ("CrouchTimer", number(tries.timer)),
        ("CrouchChance", number(tries.chance)),
        ("CrouchTimeMin", number(tries.time.min)),
        ("CrouchTimeMax", number(tries.time.max)),
        ("CrouchSpeedMultiplier", number(crouching.speed)),
        (
            "CrouchHeightMultiplier",
            number(straight_part(hitbox, crouching.height)),
        ),
    ]
}

/// Returns the height of a capsule without its round ends.
pub(crate) fn straight(hitbox: &Hitbox) -> f64 {
    (hitbox.height - 2.0 * hitbox.radius).max(0.0)
}

/// Returns how much of the part of a capsule between its round ends is left if this part of its
/// whole height is. The ends keep their size.
fn straight_part(hitbox: &Hitbox, height: f64) -> f64 {
    let straight = straight(hitbox);
    if straight > 0.0 {
        (1.0 - hitbox.height * (1.0 - height) / straight).max(0.0)
    } else {
        1.0
    }
}
