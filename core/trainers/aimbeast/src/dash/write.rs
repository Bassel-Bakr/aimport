//! Writes the dash of a bot as a blink.

use crate::AIMBEAST;
use crate::common::ways::{Ways, way_records};
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, text};
use contracts::scenario::profiles::{Bot, Dash, Heading, Pattern};

/// Reason for a bot that can dash as soon as it appears.
const LATE: &str = "its first dash comes after a whole pause, not at once";

/// Reason for a bot that dashes along its movement and sometimes stands still.
const NOT_STILL: &str = "it does not dash while it makes a pause";

/// Reason for a bot that is faster than by itself when a dash ends.
const FASTER: &str = "the speed that is left after a dash is lost";

/// Reason for a bot that is slower than by itself when a dash ends.
const SLOWER: &str = "it is as fast as before right after a dash, and does not speed up again";

/// Reason for a dash that also leads up or down.
const LEVEL: &str = "its dashes stay level";

/// Reason for a bot that goes on falling while it dashes.
const FLOATS: &str = "it does not fall during a dash";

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
    let way = number(dash.way + AIMBEAST.dash_write.gap);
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
        ("BlinkDurationMax", number(dash.time)),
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
    let own = if bot.moves_level() {
        bot.character.movement.speed.round()
    } else {
        0.0
    };
    let kept = dash.kept.map(|part| (part * dash.way / dash.time).round());
    let falls = bot.character.movement.gravity > 0.0 && bot.moves_up();
    let reasons = [
        (is_late, LATE),
        (skips, NOT_STILL),
        (kept.is_some_and(|speed| speed > own), FASTER),
        (kept.is_some_and(|speed| speed < own), SLOWER),
        (dash.up.is_some_and(|speed| speed != 0.0), LEVEL),
        (dash.up.is_none() && falls, FLOATS),
    ];
    let reasons = reasons.into_iter().filter(|(is_lost, _)| *is_lost);
    reasons.map(|(_, reason)| reason)
}
