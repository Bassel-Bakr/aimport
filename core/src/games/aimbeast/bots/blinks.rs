//! Writes the dash of a bot as a blink.
//!
//! A blink moves the bot evenly to a place, and walls stop it. The bot does not walk meanwhile. A
//! timer starts when the bot appears, and each time that it ends, the bot blinks and the timer starts
//! again. If the bot does not move at that moment, a blink along its movement is left out.

use crate::games::aimbeast::format::Value;
use crate::games::aimbeast::parts::{NamedValue, number, text};
use crate::model::profiles::{Bot, Dash, Heading, Pattern};

/// Distance in centimetres before the end of its way at which the game stops a blink.
const GAP: f64 = 2.0;

/// Reason for a bot that can dash as soon as it appears.
const LATE: &str = "its first dash comes after a whole pause, not at once";

/// Reason for a bot that dashes along its movement and sometimes stands still.
const NOT_STILL: &str = "it does not dash while it makes a pause";

/// Names of the records for where a bot blinks or leaps.
pub(super) struct Ways {
    /// Whether it takes the direction in which the bot moves.
    pub moving: &'static str,
    /// How often it takes each other one: ahead, back, left, right, and all others.
    pub weights: [&'static str; 8],
}

/// Records for where a bot blinks.
const WAYS: Ways = Ways {
    moving: "BlinkTowardsMovDir?",
    weights: [
        "BlinkForwardWeight",
        "BlinkBackWeight",
        "BlinkLeftWeight",
        "BlinkRightWeight",
        "BlinkLeftForwardWeight",
        "BlinkLeftBackWeight",
        "BlinkRightForwardWeight",
        "BlinkRightBackWeight",
    ],
};

/// Returns the records for where a bot blinks or leaps.
pub(super) fn way_records(ways: &Ways, heading: Heading) -> Vec<NamedValue> {
    let only = match heading {
        Heading::Moving => return vec![(ways.moving, Value::Bool(true))],
        Heading::Ahead => ways.weights[0],
        Heading::Back => ways.weights[1],
        Heading::Left => ways.weights[2],
        Heading::Right => ways.weights[3],
    };
    let weights = ways.weights.iter();
    let weights = weights.map(|name| (*name, number(f64::from(*name == only))));
    weights.collect()
}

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
    records.extend(way_records(&WAYS, dash.heading));
    records
}

/// Says what a blink cannot do like the dash of a bot.
pub(super) fn losses(dash: &Dash, bot: &Bot) -> impl Iterator<Item = &'static str> + use<> {
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let skips = dash.heading == Heading::Moving && patterns.any(Pattern::stands_still);
    let reasons = [(!dash.waits, LATE), (skips, NOT_STILL)];
    let reasons = reasons.into_iter().filter(|(is_lost, _)| *is_lost);
    reasons.map(|(_, reason)| reason)
}
