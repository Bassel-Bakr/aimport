//! Reads and writes the dash of a bot as a blink.
//!
//! A blink moves the bot evenly to a place, and walls stop it. The bot does not walk meanwhile. A
//! timer starts when the bot appears, and each time that it ends, the bot blinks and the timer starts
//! again. If the bot does not move at that moment, a blink along its movement is left out. A bot that
//! blinks when it is hit has no timer, and blinks at once after each hit that leaves it alive, unless it
//! still blinks (docs/porting-followup.md, C-046).

use crate::common::ways::Ways;
use crate::common::ways::way_records;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use crate::file::parts::text;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Dash;
use contracts::model::profiles::Heading;
use contracts::model::profiles::Pattern;

/// Distance in centimetres before the end of its way at which the game stops a blink.
pub(crate) const GAP: f64 = 2.0;

/// Reason for a bot that can dash as soon as it appears.
const LATE: &str = "its first dash comes after a whole pause, not at once";

/// Reason for a bot that dashes along its movement and sometimes stands still.
const NOT_STILL: &str = "it does not dash while it makes a pause";

/// Records for where a bot blinks.
pub(crate) const WAYS: Ways = Ways {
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

/// Returns the records of a bot for its dash.
pub(crate) fn records(dash: &Dash) -> Vec<NamedValue> {
    let way = number(dash.way + GAP);
    let mut records = vec![
        ("EnableBlink?", Value::Bool(true)),
        ("BlinkOnHit?", Value::Bool(dash.hits.is_some())),
        ("BlinkChance", number(dash.hits.unwrap_or(1.0))),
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
pub(crate) fn losses(dash: &Dash, bot: &Bot) -> impl Iterator<Item = &'static str> + use<> {
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let skips = dash.heading == Heading::Moving && patterns.any(Pattern::stands_still);
    let is_late = !dash.waits && dash.hits.is_none();
    let reasons = [(is_late, LATE), (skips, NOT_STILL)];
    let reasons = reasons.into_iter().filter(|(is_lost, _)| *is_lost);
    reasons.map(|(_, reason)| reason)
}
