//! Writes the dash of a bot as a blink.
//!
//! A blink moves the bot evenly to a place, and walls stop it. The bot does not walk meanwhile. A
//! timer starts when the bot appears, and each time that it ends, the bot blinks and the timer starts
//! again. If the bot does not move at that moment, a blink along its movement is left out.

use crate::games::aimbeast::format::Value;
use crate::games::aimbeast::parts::{NamedValue, number, text};
use crate::model::profiles::{Bot, Dash, Heading, Pattern, Swing};

/// Distance in centimetres before the end of its way at which the game stops a blink.
const GAP: f64 = 2.0;

/// Reason for a bot that can dash as soon as it appears.
const LATE: &str = "its first dash comes after a whole pause, not at once";

/// Reason for a bot that dashes along its movement and sometimes stands still.
const NOT_STILL: &str = "it does not dash while it makes a pause";

/// Records for how often a bot blinks in each direction: ahead, back, and all others.
const WEIGHTS: [&str; 8] = [
    "BlinkForwardWeight",
    "BlinkBackWeight",
    "BlinkLeftWeight",
    "BlinkLeftForwardWeight",
    "BlinkLeftBackWeight",
    "BlinkRightWeight",
    "BlinkRightForwardWeight",
    "BlinkRightBackWeight",
];

/// Returns the records of a bot for its dash.
pub(super) fn records(dash: &Dash) -> Vec<NamedValue> {
    let way = number(dash.way + GAP);
    let mut records = vec![
        ("EnableBlink?", Value::Bool(true)),
        ("BlinkChance", number(1.0)),
        ("BlinkInterval", number(dash.pause.min)),
        ("BlinkIntervalMax", number(dash.pause.max)),
        (
            "BlinkRandomizeInterval",
            Value::Bool(dash.pause.min < dash.pause.max),
        ),
        ("BlinkDistanceMin", way.clone()),
        ("BlinkDistanceMax", way),
        ("BlinkDuration", number(dash.time)),
        ("BlinkInterpolationType", text("LINEAR")),
    ];
    let only = match dash.heading {
        Heading::Moving => {
            records.push(("BlinkTowardsMovDir?", Value::Bool(true)));
            return records;
        }
        Heading::Ahead => WEIGHTS[0],
        Heading::Back => WEIGHTS[1],
    };
    let weights = WEIGHTS.map(|name| (name, number(f64::from(name == only))));
    records.extend(weights);
    records
}

/// Says what a blink cannot do like the dash of a bot.
pub(super) fn losses(dash: &Dash, bot: &Bot) -> impl Iterator<Item = &'static str> + use<> {
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let skips = dash.heading == Heading::Moving && patterns.any(stands_still);
    let reasons = [(!dash.waits, LATE), (skips, NOT_STILL)];
    let reasons = reasons.into_iter().filter(|(is_lost, _)| *is_lost);
    reasons.map(|(_, reason)| reason)
}

/// Tells whether a movement profile sometimes moves the bot in no direction.
fn stands_still(pattern: &Pattern) -> bool {
    let mut swings = [pattern.sideways, pattern.forward].into_iter().flatten();
    !swings.any(|swing: Swing| swing.pause.max == 0.0)
}
