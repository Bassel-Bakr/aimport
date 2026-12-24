//! Reads and writes the dash of a bot as a blink.
//!
//! A blink moves the bot evenly to a place, and walls stop it. The bot does not walk meanwhile. A
//! timer starts when the bot appears, and each time that it ends, the bot blinks and the timer starts
//! again. If the bot does not move at that moment, a blink along its movement is left out. A bot that
//! blinks when it is hit has no timer, and blinks at once after each hit that leaves it alive, unless it
//! still blinks (docs/porting-followup.md, C-046).

use crate::file::files::Losses;
use crate::file::files::Profile;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use crate::file::parts::text;
use contracts::model::Sourced;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Dash;
use contracts::model::profiles::Heading;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Range;

/// Distance in centimetres before the end of its way at which the game stops a blink.
const GAP: f64 = 2.0;

/// First version of a bot that draws the time of each blink.
const DRAWN_TIME: f64 = 2.0;

/// Records of a blink that the model has no place for.
const LOSSES: Losses = &[
    (
        "its dashes do not avoid walls",
        &["EnableBlinkWallDetection?"],
    ),
    ("its dashes stay level", &["BlinkAngleMin", "BlinkAngleMax"]),
];

/// Reason for dashes that are slower or faster at some part of their way.
const UNEVEN: &str = "its dashes are equally fast from their start to their end";

/// Reason for random ways or times of the dashes.
const VARIED: &str = "its dashes are all equally long and fast";

/// Reason for a bot that draws the direction of each dash.
const DRAWN: &str = "its dashes follow its movement, not a direction that is drawn";

/// Reason for a bot whose dashes change its movement.
const GOES_ON: &str = "in Aimbeast, it goes on in the direction of its dash";

/// Reason for a bot that stands still and draws the direction of each dash.
const NO_SIDES: &str = "it does not dash to the sides";

/// Reason for a bot that can dash as soon as it appears.
const LATE: &str = "its first dash comes after a whole pause, not at once";

/// Reason for a bot that dashes along its movement and sometimes stands still.
const NOT_STILL: &str = "it does not dash while it makes a pause";

/// Names of the records for where a bot blinks or leaps.
pub(crate) struct Ways {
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

/// Directions for the weights of a bot, as far as the model has them.
const SINGLE: [Option<Heading>; 8] = [
    Some(Heading::Ahead),
    Some(Heading::Back),
    Some(Heading::Left),
    Some(Heading::Right),
    None,
    None,
    None,
    None,
];

/// Reads the dash of a bot, whose own reasons are the caveats here.
pub(crate) fn read(
    profile: &Profile,
    bot: &Bot,
    caveats: &mut Vec<&'static str>,
) -> Option<Sourced<Dash>> {
    let chance = profile.number("BlinkChance");
    let ways = profile.range("BlinkDistanceMin", "BlinkDistanceMax");
    let way = ways.mean() - GAP;
    if !profile.flag("EnableBlink?") || chance == 0.0 || way <= 0.0 {
        return None;
    }
    let moves = bot.has_direction();
    let (heading, is_drawn) = heading(profile, moves)?;
    if is_drawn && !moves {
        caveats.push(NO_SIDES);
        return None;
    }
    let (time, is_random) = time(profile, way);
    let mut losses = profile.losses(LOSSES);
    losses.extend(is_drawn.then_some(DRAWN));
    let goes_on = moves && profile.flag("Override Movement Dir To Blink Dir?");
    losses.extend((goes_on && !profile.flag(WAYS.moving)).then_some(GOES_ON));
    losses.extend((is_random || ways.min < ways.max).then_some(VARIED));
    losses.extend((profile.text("BlinkInterpolationType").starts_with("EASE")).then_some(UNEVEN));
    let on_hit = profile.flag("BlinkOnHit?");
    let dash = Dash {
        heading,
        way,
        time,
        pause: if on_hit {
            Range::default()
        } else {
            pause(profile, chance)
        },
        waits: !on_hit,
        hits: on_hit.then_some(chance.min(1.0)),
    };
    Some(profile.sourced(dash, losses))
}

/// Reads the direction in which a bot blinks, if there is any, and whether that stands for one that it
/// draws each time. One along its movement needs some.
fn heading(profile: &Profile, moves: bool) -> Option<(Heading, bool)> {
    if profile.flag(WAYS.moving) {
        return moves.then_some((Heading::Moving, false));
    }
    let ways = WAYS.weights.into_iter().zip(SINGLE);
    let used = ways.filter(|(name, _)| profile.number(name) > 0.0);
    match used.map(|(_, heading)| heading).collect::<Vec<_>>()[..] {
        [] => None,
        [Some(heading)] => Some((heading, false)),
        _ => Some((Heading::Moving, true)),
    }
}

/// Reads how long a blink takes for its way on average, and whether that is random. Only newer bots
/// draw that, or have a speed instead.
fn time(profile: &Profile, way: f64) -> (f64, bool) {
    let has_speed = profile.text("BlinkDurationType") == "SPEED";
    let is_drawn = profile.number("GameVersion") >= DRAWN_TIME;
    let range = match (has_speed, is_drawn) {
        (true, _) => profile.range("BlinkSpeedMin", "BlinkSpeedMax"),
        (false, true) => profile.range("BlinkDuration", "BlinkDurationMax"),
        (false, false) => profile.range("BlinkDuration", "BlinkDuration"),
    };
    let mean = range.mean();
    let time = if has_speed && mean > 0.0 {
        way / mean
    } else {
        mean
    };
    (time, range.min < range.max)
}

/// Returns the mean time between two blinks of a bot, if it blinks by itself.
pub fn mean_pause(profile: &Profile) -> Option<f64> {
    let chance = profile.number("BlinkChance");
    let blinks = profile.flag("EnableBlink?") && !profile.flag("BlinkOnHit?") && chance > 0.0;
    let pause = blinks.then(|| pause(profile, chance).mean())?;
    (pause > 0.0).then_some(pause)
}

/// Reads the time between two blinks that come by a chance. The shortest and the mean time are right.
fn pause(profile: &Profile, chance: f64) -> Range {
    let switch = "BlinkRandomizeInterval";
    let interval = profile.switched_range(switch, "BlinkInterval", "BlinkIntervalMax");
    let mean = interval.mean() / chance.min(1.0);
    Range::new(interval.min, 2.0 * mean - interval.min)
}

/// Returns the records for where a bot blinks or leaps.
pub(crate) fn way_records(ways: &Ways, heading: Heading) -> Vec<NamedValue> {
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
