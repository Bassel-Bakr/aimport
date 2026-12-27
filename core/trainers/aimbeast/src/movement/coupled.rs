//! Reads how changes to the sides also turn a bot ahead or back, as turns of their own
//! (docs/porting-followup.md, C-068).

use crate::common::events::read::{Event, take};
use crate::file::files::Profile;
use crate::movement::stops::ON_SIDE;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Pattern, Range, Swing};

/// Names of the event that turns a bot ahead or back when it changes its side.
const TURN: [&str; 2] = [ON_SIDE, "SWITCH DIRECTION (F/B)"];

/// Reason for a bot that turns ahead and back by itself.
const OTHER_TIMES: &str = "it changes between ahead and back as often as in Aimbeast, but not when it changes \
                           between left and right";

/// Lets a movement profile without own times ahead and back turn there, if one of these events does that
/// at some of its changes to the sides.
pub(crate) fn turn(
    mut found: Sourced<Pattern>,
    profile: &Profile,
    events: &[Event],
) -> Sourced<Pattern> {
    let starts = ["ForwardWeight", "BackWeight"].map(|key| profile.number(key) > 0.0);
    let mut turns = events.iter().filter(|it| it.is(TURN) && it.chance > 0.0);
    let (Some(event), Some(sideways)) = (turns.next(), found.value.sideways) else {
        return found;
    };
    let has_times = ["ForwardMaxTime", "BackMaxTime"].map(|key| profile.number(key) > 0.0);
    if has_times.contains(&true) || !starts.contains(&true) {
        return found;
    }
    let shortest = sideways.there.min.min(sideways.back.min);
    let run = f64::midpoint(sideways.there.mean(), sideways.back.mean()) + sideways.pause.mean();
    let time = Range::new(shortest, 2.0 * run / event.chance - shortest);
    found.value.draws[1] = None;
    found.value.forward = Some(Swing {
        there: time,
        back: time,
        ..Swing::default()
    });
    found.caveat(OTHER_TIMES)
}

/// Takes the event out of a list if a movement profile turns ahead and back because of it.
pub(crate) fn remove(events: &mut Vec<Event>, patterns: &[Sourced<Pattern>]) {
    let mut patterns = patterns.iter();
    if patterns.any(|pattern| pattern.caveats.contains(&OTHER_TIMES)) {
        take(events, |event| event.is(TURN).then_some(()));
    }
}
