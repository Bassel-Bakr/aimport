//! Writes the times and the directions of a movement profile.

use crate::common::profiles::{PAUSES, weights};
use crate::common::steering::back_factor;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number};
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Change, First, Half, Movement, Pattern, Range, Start, Swing};

/// Weight of left and right if the first direction ahead or back is known. The game divides the weights
/// of ahead and back by the sum of all four, and those of left and right only by their own.
const LIGHT: f64 = 1e-3;

/// Seconds that a run usually lasts.
const USUAL_RUN: f64 = 60.0;

/// Seconds after which a bot that rests chooses its next direction.
const REST: f64 = 0.05;

/// Reason for a bot that only starts its first life in the same direction each time.
const FIRST_LIFE: &str =
    "the direction in which its first life begins is random instead of always the same";

/// Reason for a bot whose first way ahead or back has a time of its own.
const FIRST_TIME: &str = "its first way ahead or back lasts as long as later ones in that direction, instead of for a time of its own";

/// What happens to a bot that turns around at its start.
const AT_ONCE: &str = "it begins in the direction that it took after a short way in the other one, where it \
                       turned around because it was still slow";

/// How long a bot lives.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Life {
    /// Its usual length in seconds.
    pub time: f64,
    /// Whether it can end within a run.
    pub can_end: bool,
}

/// Returns the times of the directions that a bot does not take with a movement profile, but with another one. The game
/// chooses the next direction when the time of the last one is over, and a time of 0 never ends. Then the bot would no longer
/// move with the other profiles either (docs/porting-followup.md, C-077).
pub(crate) fn rests(pattern: &Pattern, all: &[&Sourced<Pattern>]) -> Vec<NamedValue> {
    let rests = |swing: fn(&Pattern) -> Option<Swing>| {
        swing(pattern).is_none() && all.iter().any(|other| swing(&other.value).is_some())
    };
    let times = [
        (
            rests(|it| it.sideways),
            ["LeftMinTime", "LeftMaxTime", "RightMinTime", "RightMaxTime"],
        ),
        (
            rests(|it| it.forward),
            [
                "ForwardMinTime",
                "ForwardMaxTime",
                "BackMinTime",
                "BackMaxTime",
            ],
        ),
    ];
    let times = times.into_iter().filter(|(rests, _)| *rests);
    times
        .flat_map(|(_, keys)| keys.map(|key| (key, number(REST))))
        .collect()
}

/// Returns the speed in each direction that a bot takes with a movement profile, with how long
/// it does, if the profile has this share of its time.
pub(crate) fn speeds_in_use(
    pattern: &Pattern,
    pattern_share: f64,
    life: Life,
    movement: &Movement,
) -> impl Iterator<Item = (f64, f64)> + use<> {
    let is_diagonal = pattern.sideways.is_some();
    let first = start(pattern, life.can_end).forward;
    let [level, ahead, back] = first.map_or_else(
        || pattern.shares(),
        |first| pattern.shares_in_life(first.half, life.time),
    );
    let speed = movement.speed;
    [
        (
            speed * movement.directions.sideways,
            level.filter(|_| is_diagonal),
        ),
        (speed, ahead),
        (speed * back_factor(movement, is_diagonal), back),
    ]
    .into_iter()
    .filter_map(move |(speed, share)| Some((speed, pattern_share * share?)))
}

/// Tells whether a bot moves ahead and back without a pause when it left its
/// distance: by its own pattern, or because it never reaches a single distance.
fn is_forced(pattern: &Pattern) -> bool {
    let is_single = |distance: Range| distance.min == distance.max;
    pattern.forward.is_some() || pattern.distance.is_some_and(is_single)
}

/// Returns the first directions that a bot gets. It takes them in each life, so one that can die only
/// gets those that it does so in the source, and those in which it stays.
pub(crate) fn start(pattern: &Pattern, can_die: bool) -> First {
    let is_kept = |start: &Start| start.returns || !can_die;
    let turns_by_hits = |other: Change| {
        let change = pattern.reaction.map(|reaction| reaction.change);
        change.is_some_and(|change| change != other)
    };
    let stays_ahead = !pattern.turns && !turns_by_hits(Change::Sideways);
    let stays_aside = !pattern.turns && !turns_by_hits(Change::Forward) && pattern.walls.is_none();
    First {
        sideways: pattern
            .first
            .sideways
            .filter(|start| is_kept(start) || stays_aside && lasts(pattern.sideways, start.half)),
        forward: pattern
            .first
            .forward
            .filter(|start| is_kept(start) || stays_ahead && lasts(pattern.forward, start.half)),
        upward: pattern.first.upward.filter(is_kept),
    }
}

/// Tells whether a bot does not end one of the directions of a movement by its own times in a usual run.
fn lasts(swing: Option<Swing>, half: Half) -> bool {
    let time = swing.map(|swing| match half {
        Half::There => swing.there.min,
        Half::Back => swing.back.min,
    });
    time.is_some_and(|time| time >= USUAL_RUN)
}

/// Tells whether the first way ahead or back can last for another time than later ones in the same direction.
fn begins_otherwise(pattern: &Pattern) -> bool {
    let Some(swing) = pattern.forward else {
        return false;
    };
    let half = pattern.first.forward.map(|start| start.half);
    let ways = [(Half::There, swing.there), (Half::Back, swing.back)];
    let mut ways = ways
        .iter()
        .filter(|(way, _)| half.is_none_or(|half| half == *way));
    ways.any(|(_, time)| swing.first.is_some_and(|first| first != *time))
}

/// Returns what is different about the first directions of a bot. It may leave out a short way to the other side.
pub(crate) fn start_losses(pattern: &Pattern, first: First, is_late: bool) -> Vec<&'static str> {
    let old = pattern.first;
    let is_lost = [
        (old.sideways, first.sideways),
        (old.forward, first.forward),
        (old.upward, first.upward),
    ]
    .iter()
    .any(|(old, new)| old.is_some() && new.is_none());
    let found = [
        (is_lost, FIRST_LIFE),
        (is_late, AT_ONCE),
        (begins_otherwise(pattern), FIRST_TIME),
    ];
    let found = found.into_iter();
    found
        .filter_map(|(is_so, reason)| is_so.then_some(reason))
        .collect()
}

/// Returns the records of a movement profile for its directions, with some times to the sides.
pub(crate) fn records(pattern: &Pattern, sideways: Option<Swing>, first: First) -> Vec<NamedValue> {
    let [left, right] = weights(pattern.sideways, first.sideways);
    let [ahead, back] = weights(pattern.forward, first.forward);
    let scale = if first.forward.is_some() { LIGHT } else { 1.0 };
    let sideways = sideways.unwrap_or_default();
    let forward = pattern.forward.unwrap_or_default();
    let mut records = vec![
        ("LeftWeight", number(scale * left)),
        ("RightWeight", number(scale * right)),
        ("ForwardWeight", number(ahead)),
        ("BackWeight", number(back)),
        ("LeftMinTime", number(sideways.there.min)),
        ("LeftMaxTime", number(sideways.there.max)),
        ("RightMinTime", number(sideways.back.min)),
        ("RightMaxTime", number(sideways.back.max)),
        ("ForwardMinTime", number(forward.there.min)),
        ("ForwardMaxTime", number(forward.there.max)),
        ("BackMinTime", number(forward.back.min)),
        ("BackMaxTime", number(forward.back.max)),
        ("ForcedLR?", Value::Bool(pattern.sideways.is_some())),
        ("ForcedFB?", Value::Bool(is_forced(pattern))),
    ];
    for (swing, [chance, min, max]) in [sideways, forward].into_iter().zip(PAUSES) {
        if swing.pause.max > 0.0 {
            records.extend([
                (chance, number(1.0)),
                (min, number(swing.pause.min)),
                (max, number(swing.pause.max)),
            ]);
        }
    }
    records
}
