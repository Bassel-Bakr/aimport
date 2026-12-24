//! Reads the events that change the speed of a bot as its mean speed (docs/porting-followup.md, C-066
//! and C-067).

use crate::common::events::read::Event;
use crate::common::events::read::take;
use contracts::model::profiles::Movement;

/// What gives a bot another speed for good.
const SPEED: &str = "SPEED UP/DOWN";

/// What starts such events, each with the reason for a bot whose speed never changes.
const TRIGGERS: [(&str, &str); 2] = [
    (
        "TIMER",
        "it always has the mean of the speeds between which a timer changes it in Aimbeast",
    ),
    (
        "ON HIT",
        "it always has the mean of the speeds that hits give it in Aimbeast, also before the first hit",
    ),
];

/// Takes the only event that changes the speed of a bot out of a list, and gives the bot the mean speed.
/// Several such events stay, because each one ends the speed of the one before.
pub(crate) fn read(
    events: &mut Vec<Event>,
    movement: &mut Movement,
    caveats: &mut Vec<&'static str>,
) {
    if events.iter().filter(|event| event.does(SPEED)).count() > 1 {
        return;
    }
    let found = take(events, |event| {
        TRIGGERS.into_iter().find_map(|(trigger, reason)| {
            let (_, power) = event.timed([trigger, SPEED])?;
            (power.min >= 0.0).then_some((power.mean(), reason))
        })
    });
    if let Some((factor, reason)) = found {
        movement.speed *= factor;
        caveats.push(reason);
    }
}
