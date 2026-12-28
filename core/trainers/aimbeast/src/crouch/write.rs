//! Writes how a bot crouches, also as a change between two speeds.

use crate::AIMBEAST;
use crate::common::bodies::is_capsule;
use crate::common::events::write::{NewEvent, must_wait};
use crate::crouch::tries::Tries;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number};
use contracts::scenario::profiles::{Bot, Crouching, Held, Hitbox, Pattern, Range};

/// Reason for a bot whose single times of crouching and standing differ.
pub(crate) const TIMES: &str =
    "it crouches as often and as long on average, but the single times are different";

/// Reason for a bot that crouches in the air.
const FEET: &str = "it also pulls up its feet when it crouches in the air";

/// Reason for a bot that takes longer to crouch than those of the game.
const FASTER: &str = "it goes down and up faster when it crouches";

/// Reason for a bot that does not crouch in the game.
const LOST: &str =
    "it does not crouch like this in Aimbeast, so it always has the mean of its speeds";

/// Reason for a bot whose own speed comes back a little later in each round.
const LATER: &str = "it changes back to its own speed 0.05 s later each time";

/// Names of the event by which a timer changes the speed of a bot.
pub(crate) const CHANGE: [&str; 2] = ["TIMER", "SPEED UP/DOWN"];

/// Returns how a bot crouches with a movement profile, if that changes more than its acceleration, which is always the
/// same in Aimbeast.
fn shown(pattern: &Pattern) -> Option<Crouching> {
    let crouching = pattern.crouching?;
    (crouching.speed != 1.0 || crouching.height != 1.0).then_some(crouching)
}

/// Returns how a bot crouches with a movement profile, if it does that in the game. Crouching
/// changes the speed, so it would start a bot that waits for a hit.
fn possible(pattern: &Pattern, bot: &Bot) -> Option<(Crouching, f64)> {
    let crouching = shown(pattern)?;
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
        ..
    } = pattern.crouching?;
    let is_even =
        interval.min == interval.max && interval.min >= AIMBEAST.crouch_write.shortest_turn;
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
        power: Some(Range::new(speed, speed)),
        interval: Some(Range::new(time, time)),
    };
    [
        (speed, time),
        (1.0, 2.0 * time + AIMBEAST.crouch_write.delay),
    ]
    .map(event)
    .into()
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
    let is_lost = |it: &Pattern| shown(it).is_some() && possible(it, bot).is_none();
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
    let is_slower = crouching.lowering.time > AIMBEAST.crouch_read.time;
    reasons.extend((chance < 1.0).then_some(TIMES));
    reasons.extend(is_slower.then_some(FASTER));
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
