//! Writes and reads how hits turn a bot around.
//!
//! In the model, a bot reacts by a chance to a hit with enough damage. It turns around after a
//! delay, unless it does so by itself or reacts again before that, and ignores other hits for a
//! while. In the game, each hit that does not kill it turns it around at once by a chance. This
//! one makes it turn around about as often (docs/porting-followup.md, C-014):
//!
//! `chance of a reaction * part that still happens * time between shots / time between reactions`

use crate::common::events::read::Event;
use crate::common::events::read::take;
use crate::common::events::write::NewEvent;
use crate::reaction::hits::Shots;
use contracts::model::Sourced;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Change;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Range;
use contracts::model::profiles::Reaction;
use contracts::model::profiles::Swing;
use contracts::model::profiles::weighted_mean;

/// Name of what starts an event at each hit.
const ON_HIT: &str = "ON HIT";

/// Names of the events that turn a bot around. The game only knows them in capital letters.
const TURNS: [(Change, &str); 2] = [
    (Change::Sideways, "SWITCH DIRECTION (L/R)"),
    (Change::Forward, "SWITCH DIRECTION (F/B)"),
];

/// Number of delays that stand for all between the lowest and the highest one.
const DELAYS: u32 = 20;

/// Part of a quotient that only comes from rounded numbers.
const ROUNDING: f64 = 1e-9;

/// Reason for a bot whose reactions are not those of the source.
const RANDOM: &str = "it changes direction at random hits, without a delay";

/// Reason for a bot that does not react equally often with all its movement profiles.
const EQUAL: &str = "hits change its direction equally often with each movement profile";

/// Reason for a movement profile that a hit ends.
const NO_CHANGE: &str = "hits do not make it take another movement profile";

/// Reason for a movement profile with which each reaction stops the one before, so that only the
/// last one turns a bot around.
const LAST_HIT: &str = "it does not change direction shortly after the last of several hits";

/// Returns the events of a bot that some of these movement profiles let turn around when it is
/// hit. Every event counts for all of them, so it has the mean chance of those that move the bot
/// in its directions.
pub(crate) fn events(
    patterns: &[&Sourced<Pattern>],
    bot: &Bot,
    shots: Option<Shots>,
    reasons: &mut Vec<&'static str>,
) -> Vec<NewEvent> {
    let Some(shots) = shots else {
        return Vec::new();
    };
    let mut events = Vec::new();
    for (change, effect) in TURNS {
        let chances = patterns.iter().filter_map(|pattern| {
            let chance = turn_chance(&pattern.value, change, shots)?;
            Some((chance, bot.share(&pattern.value)))
        });
        let chances: Vec<_> = chances.collect();
        let mean = weighted_mean(&chances).filter(|mean| *mean > 0.0);
        if let Some(chance) = mean {
            let differs = chances.iter().any(|(other, _)| *other != chances[0].0);
            reasons.extend(differs.then_some(EQUAL));
            events.push(NewEvent {
                names: [ON_HIT, effect],
                chance,
                power: None,
                interval: None,
            });
        }
    }
    let mut turns = patterns.iter().filter_map(|pattern| turn(&pattern.value));
    let is_random = !events.is_empty() && turns.any(|(it, _)| !is_same(it, shots));
    reasons.extend(is_random.then_some(RANDOM));
    events
}

/// Returns the reason for a movement profile with which hits make a bot do what no event can, if
/// that ever happens.
pub(crate) fn loss(pattern: &Pattern, shots: Option<Shots>) -> Option<&'static str> {
    let reaction = pattern.reaction?;
    let shots = shots?;
    time_between(reaction, shots)?;
    match reaction.change {
        Change::Sideways | Change::Forward => {
            let (_, swing) = turn(pattern)?;
            let is_last = hit_chance(reaction, swing, shots) == 0.0
                && part_that_happens(reaction, swing, f64::INFINITY) > 0.0;
            is_last.then_some(LAST_HIT)
        }
        Change::Pattern | Change::Unfollow => Some(NO_CHANGE),
    }
}

/// Returns the reaction with which a hit turns a bot around, and how the bot moves in these
/// directions.
fn turn(pattern: &Pattern) -> Option<(Reaction, Swing)> {
    let reaction = pattern.reaction?;
    Some((reaction, pattern.turned_swing(reaction.change)?))
}

/// Returns the chance that a hit turns a bot around in this way with a movement profile. There
/// is none if the bot does not move in these directions.
fn turn_chance(pattern: &Pattern, change: Change, shots: Shots) -> Option<f64> {
    let swing = pattern.turned_swing(change)?;
    let turns = |it: &Reaction| {
        it.change == change || change == Change::Sideways && it.change == Change::Unfollow
    };
    let reaction = pattern.reaction.filter(turns);
    Some(reaction.map_or(0.0, |reaction| hit_chance(reaction, swing, shots)))
}

/// Returns the chance that a hit turns a bot around with which it does that as often as it
/// reacts.
fn hit_chance(reaction: Reaction, swing: Swing, shots: Shots) -> f64 {
    let Some(time) = time_between(reaction, shots) else {
        return 0.0;
    };
    let happens = part_that_happens(reaction, swing, time);
    let shot = reaction.chance * happens * shots.interval / time;
    1.0 - (1.0 - shot).powf(shots.hits.recip())
}

/// Returns the part of the reactions of a bot that still happen after their delay, if this is
/// the time between two. The bot does not turn around by itself or react again before.
fn part_that_happens(reaction: Reaction, swing: Swing, time: f64) -> f64 {
    let usual = f64::midpoint(swing.there.mean(), swing.back.mean()) + swing.pause.mean();
    let Range { min, max } = reaction.delay;
    let parts = (0..DELAYS).map(|step| {
        let delay = min + (max - min) * (f64::from(step) + 0.5) / f64::from(DELAYS);
        let others = (delay / time + ROUNDING).floor();
        (1.0 - delay / usual).max(0.0) * (1.0 - reaction.chance).powf(others)
    });
    parts.sum::<f64>() / f64::from(DELAYS)
}

/// Returns the time from one hit to which a bot may react to the next one while all shots hit
/// it. There is none if they never do enough damage.
fn time_between(reaction: Reaction, shots: Shots) -> Option<f64> {
    let count = |shots: f64| (shots - ROUNDING).ceil().max(1.0);
    let needed = count(reaction.damage / shots.damage);
    let ignored = count(reaction.cooldown / shots.interval);
    let is_enough = needed == 1.0 || (needed.is_finite() && reaction.memory > shots.interval);
    is_enough.then_some(shots.interval * (ignored + needed - 1.0))
}

/// Tells whether the event of a reaction is the same as the reaction itself.
fn is_same(reaction: Reaction, shots: Shots) -> bool {
    reaction.delay.max == 0.0 && time_between(reaction, shots) == Some(shots.interval)
}

/// Takes the first event with which hits turn a bot around out of a list, and adds it to every
/// movement profile that moves the bot in these directions.
pub(crate) fn read(events: &mut Vec<Event>, patterns: &mut [Sourced<Pattern>]) {
    let moves = |pattern: &Pattern, it: Reaction| pattern.turned_swing(it.change).is_some();
    let found = take(events, |event| {
        let is_used = |it: &Reaction| patterns.iter().any(|pattern| moves(&pattern.value, *it));
        reaction(event).filter(is_used)
    });
    for pattern in patterns {
        let pattern = &mut pattern.value;
        pattern.reaction = found.filter(|it| moves(pattern, *it));
    }
}

/// Returns the reaction to hits that an event is, if it ever turns the bot around.
fn reaction(event: &Event) -> Option<Reaction> {
    let mut turns = TURNS.into_iter();
    let (change, _) = turns.find(|(_, effect)| event.is([ON_HIT, effect]))?;
    (event.chance > 0.0).then(|| Reaction {
        change,
        chance: event.chance,
        delay: Range::default(),
        cooldown: 0.0,
        damage: 0.0,
        memory: 0.0,
    })
}
