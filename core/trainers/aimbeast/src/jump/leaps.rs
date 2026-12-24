//! Writes the pushes of a bot that lead up and along as leaps.
//!
//! A timer starts when the bot appears, and each time that it ends, the bot leaps and the timer starts
//! again. A leap is a normal jump at first. [`DELAY`] later, it sets the whole speed of the bot. With
//! an interval of 0, the bot only leaps once, right after it appears.

use crate::common::engine::GRAVITY;
use crate::common::ways::Ways;
use crate::common::ways::way_records;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use contracts::model::profiles::Along;
use contracts::model::profiles::Boost;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Character;
use contracts::model::profiles::Heading;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Range;

/// Time in seconds from the jump at the start of a leap until it sets the speed.
const DELAY: f64 = 0.2;

/// Reason for a bot that can push itself as soon as it appears.
const LATE: &str = "its first push comes after a whole pause, not at once";

/// Reason for a bot whose jump shows before each leap.
const JUMPS: &str = "it jumps shortly before each of its pushes";

/// Reason for a bot that moves in two directions at once.
const DIAGONAL: &str =
    "its pushes are faster along while it moves ahead or back and to a side at once";

/// Reason for a bot that pushes itself along its movement and sometimes stands still.
const NOT_STILL: &str = "it does not push itself while it makes a pause";

/// Records for where a bot leaps.
const WAYS: Ways = Ways {
    moving: "LeapTowardsMovDir?",
    weights: [
        "LeapForwardWeight",
        "LeapBackWeight",
        "LeapLeftWeight",
        "LeapRightWeight",
        "LeapLeftForwardWeight",
        "LeapLeftBackWeight",
        "LeapRightForwardWeight",
        "LeapRightBackWeight",
    ],
};

/// Returns the records of a bot for a push that also leads along.
pub(crate) fn records(boost: &Boost, along: Along, character: &Character) -> Vec<NamedValue> {
    let is_once = leaps_once(boost, character);
    let interval = if is_once {
        Range::default()
    } else {
        boost.pause
    };
    let movement = &character.movement;
    let level = number(along.speed + own_speed(along.heading, movement));
    let up = number(speed_up(boost, movement));
    let mut records = vec![
        ("EnableLeap?", Value::Bool(true)),
        ("LeapChance", number(1.0)),
        ("LeapInterval", number(interval.min)),
        ("LeapIntervalMax", number(interval.max)),
        (
            "LeapRandomizeInterval",
            Value::Bool(interval.min < interval.max),
        ),
        ("LeapDistanceMin", level.clone()),
        ("LeapDistanceMax", level),
        ("Leap Z Boost Min", up.clone()),
        ("Leap Z Boost Max", up),
    ];
    if is_once {
        records.extend([
            ("LifeTime?", Value::Bool(true)),
            ("LifeTime", number(boost.pause.mean())),
        ]);
    }
    records.extend(way_records(&WAYS, along.heading));
    records
}

/// Tells whether a bot only pushes itself once in its life: as soon as it appears, because the next
/// push kills it.
fn leaps_once(boost: &Boost, character: &Character) -> bool {
    let is_stable = character.regeneration == 0.0;
    !boost.waits && is_stable && character.health + 2.0 * boost.health <= 0.0
}

/// Returns the own speed of a bot where its push leads. That replaces it, so it needs it, too.
fn own_speed(heading: Heading, movement: &Movement) -> f64 {
    match heading {
        Heading::Moving | Heading::Left | Heading::Right => movement.speed,
        Heading::Ahead | Heading::Back => 0.0,
    }
}

/// Returns the speed up of a leap that gets a bot as high as its push. The jump at the start has
/// already done a part of that.
fn speed_up(boost: &Boost, movement: &Movement) -> f64 {
    let gravity = movement.gravity * GRAVITY;
    let height = movement.jump_speed * DELAY - gravity * DELAY * DELAY / 2.0;
    let rest = boost.speed * boost.speed - 2.0 * gravity * height.max(0.0);
    rest.max(0.0).sqrt()
}

/// Says what a leap cannot do like the push of a bot.
pub(crate) fn losses(
    boost: &Boost,
    along: Along,
    bot: &Bot,
) -> impl Iterator<Item = &'static str> + use<> {
    let character = &bot.character;
    let is_moving = along.heading == Heading::Moving;
    let has = |is_one: fn(&Pattern) -> bool| {
        is_moving && bot.patterns.iter().any(|pattern| is_one(&pattern.value))
    };
    let reasons = [
        (!boost.waits && !leaps_once(boost, character), LATE),
        (character.movement.jump_speed > 0.0, JUMPS),
        (has(is_diagonal), DIAGONAL),
        (has(Pattern::stands_still), NOT_STILL),
    ];
    let reasons = reasons.into_iter().filter(|(is_lost, _)| *is_lost);
    reasons.map(|(_, reason)| reason)
}

/// Tells whether a movement profile moves the bot ahead or back and to a side at once.
fn is_diagonal(pattern: &Pattern) -> bool {
    pattern.sideways.is_some() && (pattern.forward.is_some() || pattern.distance.is_some())
}
