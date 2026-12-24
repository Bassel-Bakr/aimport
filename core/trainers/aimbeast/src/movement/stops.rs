//! Reads how blinks and changes of direction stop a bot, as stops that come as often by themselves
//! (docs/porting-followup.md, C-065).

use crate::common::events::read::Event;
use crate::common::events::read::ON_BLINK;
use crate::file::files::Profile;
use contracts::model::Sourced;
use contracts::model::profiles::Freeze;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Range;
use contracts::model::profiles::Swing;
use contracts::model::profiles::weighted_mean;

/// What starts an event at each change between left and right.
pub(crate) const ON_SIDE: &str = "ON DIRECTION CHANGED (L/R)";

/// What starts an event at each change between ahead and back.
const ON_AHEAD: &str = "ON DIRECTION CHANGED (F/B)";

/// What stops a bot for a time.
const FREEZE: &str = "FREEZE";

/// Reason for stops that do not come when a bot has blinked or turned.
const OTHER_TIMES: &str = "it stops as often as after its blinks and changes of direction in Aimbeast, but at \
                           other moments";

/// The movement profiles of a bot, with the time for which it has one without its own time.
pub(crate) type Moves<'a> = (&'a [Sourced<Pattern>], Range);

/// Takes all events by which blinks or changes of direction stop a bot out of a list, and returns one
/// stop that comes as often as all of them. Events without a known rate stay in the list. The mean time
/// between two blinks is only there if the bot blinks by itself.
pub(crate) fn read(
    events: &mut Vec<Event>,
    bot: &Profile,
    moves: Moves,
    blinks: Option<f64>,
) -> Option<Sourced<Freeze>> {
    let mut found: Vec<(f64, Range)> = Vec::new();
    let mut sources = Vec::new();
    events.retain(|event| {
        let stop = stop(event, moves, blinks);
        sources.extend(stop.iter().flat_map(|_| event.sourced(bot, ()).sources));
        found.extend(stop);
        stop.is_none()
    });
    let mean = |end: fn(&Range) -> f64| {
        let ends = found.iter().map(|(rate, time)| (end(time), *rate));
        weighted_mean(&Vec::from_iter(ends))
    };
    let time = Range::new(mean(|time| time.min)?, mean(|time| time.max)?);
    let rate: f64 = found.iter().map(|(rate, _)| rate).sum();
    let pause = rate.recip().max(time.max);
    Some(Sourced {
        value: Freeze {
            time,
            pause: Range::new(time.max, 2.0 * pause - time.max),
            waits: true,
        },
        sources,
        caveats: vec![OTHER_TIMES],
    })
}

/// Returns how often an event stops a bot in each second, and for how long, if a blink or a change of
/// direction starts it. The bot blinks after this mean time, if it does.
fn stop(event: &Event, moves: Moves, blinks: Option<f64>) -> Option<(f64, Range)> {
    let triggers: [(&str, f64); 3] = [
        (ON_BLINK, blinks.map_or(0.0, f64::recip)),
        (ON_SIDE, changes(moves, |pattern| pattern.sideways)),
        (ON_AHEAD, changes(moves, |pattern| pattern.forward)),
    ];
    let mut triggers = triggers.into_iter();
    let (name, rate) = triggers.find(|(name, _)| event.is([name, FREEZE]))?;
    let (_, time) = event.timed([name, FREEZE])?;
    let time = Range::new(time.min.max(0.0), time.max.max(0.0));
    let rate = event.chance * rate;
    (rate > 0.0 && time.max > 0.0).then_some((rate, time))
}

/// Returns how often a bot changes between two directions in each second, over all its movement
/// profiles.
fn changes((patterns, time): Moves, swing: fn(&Pattern) -> Option<Swing>) -> f64 {
    let rates = patterns.iter().map(|pattern| {
        let pattern = &pattern.value;
        let round = swing(pattern).map_or(f64::INFINITY, |swing| {
            swing.there.mean() + swing.back.mean() + 2.0 * swing.pause.mean()
        });
        let rate = if round > 0.0 { 2.0 / round } else { 0.0 };
        let share = pattern.weight * pattern.time.unwrap_or(time).mean().max(f64::MIN_POSITIVE);
        (rate, share)
    });
    weighted_mean(&Vec::from_iter(rates)).unwrap_or_default()
}
