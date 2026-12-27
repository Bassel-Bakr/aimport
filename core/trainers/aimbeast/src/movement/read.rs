//! Reads the times and the directions of a movement profile, and how a bot changes between several.

use crate::common::profiles::{PAUSES, PROFILES, avoids_repeating};
use crate::file::files::{Losses, Profile};
use crate::file::format::Value;
use crate::movement::draws::{self, ENDS, SIDES, similar};
use crate::movement::recordings::RECORDED;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Crouching, First, Half, Pattern, Range, Start, Swing};

/// Share of all weights from which on that of a direction makes it the first one.
const SURE: f64 = 0.99;

/// Records of a movement profile that the neutral scenario has no place for.
const PATTERN_LOSSES: Losses = &[("the bot does not stop by chance yet", &["CanIdle?"])];

/// Version of the game from which bots have their own factor for the way back.
const TWO_FACTORS: f64 = 1.6;

/// Reason for a bot that always turns around when its movement profile changes.
pub(crate) const TURNS: &str = "it always turns around when its movement profile changes in Aimbeast, but here \
                     it takes a random direction";

/// Reason for a bot that does not stop at each change of its direction.
const SOME_PAUSES: &str = "it only stops at some changes of its direction in Aimbeast, but here it always does for less time";

/// Reason for directions that are chosen at random.
const RANDOM_DIRECTION: &str = "Aimbeast chooses the next direction at random, but here the directions alternate, for as long on average as all in a row";

/// Reason for a bot with a movement profile that has no weight.
const KEEPS_PROFILE: &str = "it keeps its movement profile more often in Aimbeast, where the random choice ends at \
                             the first one with the weight 0";

/// Returns how many movement profiles a bot can change to at random, and what differs. The choice ends at
/// the first one with the weight 0, and then the bot keeps its profile.
pub(crate) fn reachable(bot: &Profile, count: usize) -> (usize, Option<&'static str>) {
    let mut slots = PROFILES.iter().take(count);
    let end = slots.position(|[_, weight, ..]| bot.number(weight) <= 0.0);
    (end.unwrap_or(count).max(1), end.map(|_| KEEPS_PROFILE))
}

/// Tells whether a bot always turns around when it changes to a movement profile. One that takes
/// any direction by a chance does it in both games.
pub(crate) fn turns_around(pattern: &Sourced<Pattern>) -> bool {
    let mut caveats = pattern.caveats.iter();
    let is_random = caveats.any(|it| [RANDOM_DIRECTION, RECORDED].contains(it));
    pattern.value.has_direction() && pattern.value.recording.is_none() && !is_random
}

/// Returns the reason for a bot that changes its movement profile, but starts with another one
/// than its order says.
pub(crate) fn first_profile_caveat(bot: &Profile, in_order: bool) -> Option<&'static str> {
    match (in_order, bot.flag("RandomizeProfileOnSpawn?")) {
        (true, true) => Some("it starts with its first movement profile, not with a random one"),
        (false, false) => {
            Some("it starts with a random movement profile, not always with the first one")
        }
        _ => None,
    }
}

/// Tells whether a bot first finishes its way in one direction before it changes
/// its movement profile. Old files do not say it, and then it does not.
pub(crate) fn finishes(bot: &Profile) -> bool {
    matches!(bot.value("FinishDodgeBeforeSwap?"), Some(Value::Bool(true)))
}

/// Raises the own times of movement profiles if a bot first finishes its way in one direction,
/// and returns the time for all others.
pub(crate) fn finish(time: Range, patterns: &mut [Sourced<Pattern>]) -> Range {
    for pattern in patterns.iter_mut() {
        let way = Vec::from_iter(longer_way(&pattern.value));
        pattern.value.time = pattern.value.time.map(|time| at_least(time, &way));
    }
    let others = patterns.iter().filter(|it| it.value.time.is_none());
    let ways: Vec<_> = others.filter_map(|it| longer_way(&it.value)).collect();
    at_least(time, &ways)
}

/// Returns how long a bot goes in the direction for which it takes longer, with a movement
/// profile that moves it.
fn longer_way(pattern: &Pattern) -> Option<Range> {
    let swing = pattern.sideways.or(pattern.forward)?;
    let is_back = swing.back.mean() > swing.there.mean();
    Some(if is_back { swing.back } else { swing.there })
}

/// Returns a time that is raised to the mean of some others.
fn at_least(time: Range, ways: &[Range]) -> Range {
    let count = ways.len().max(1) as f64;
    let mean = |end: fn(&Range) -> f64| ways.iter().map(end).sum::<f64>() / count;
    Range::new(
        time.min.max(mean(|way| way.min)),
        time.max.max(mean(|way| way.max)),
    )
}

/// Returns how far a bot moves ahead and back for each part of its way if it
/// moves sideways at the same time. Old bots have one number for both.
pub(crate) fn factors(bot: &Profile) -> [f64; 2] {
    let ahead = bot.number("ForwardAngleMultiplier");
    if bot.number("GameVersion") < TWO_FACTORS {
        [ahead; 2]
    } else {
        [ahead, bot.number("BackAngleMultiplier")]
    }
}

/// Tells whether a bot takes two directions in turns with a movement profile. Then their weights only
/// count for the first one.
fn takes_turns(profile: &Profile, bot: &Profile, directions: [&str; 2], axis: &str) -> bool {
    let times =
        directions.map(|name| profile.range(&format!("{name}MinTime"), &format!("{name}MaxTime")));
    profile.flag(&format!("Forced{axis}?"))
        && (avoids_repeating(profile) || turns_at_swaps(bot, axis, times))
}

/// Tells whether a bot takes the opposite direction after each time because its movement profile changes
/// at least once in it, and that asks for the opposite direction (docs/porting-followup.md, C-077).
fn turns_at_swaps(bot: &Profile, axis: &str, times: [Range; 2]) -> bool {
    let is_opposite = bot.flag(&format!("ChooseOppositeDirectionOnSwap{axis}?"));
    let used = times.iter().filter(|time| time.max > 0.0);
    let shortest = used.map(|time| time.min).fold(f64::INFINITY, f64::min);
    is_opposite && finishes(bot) && longest_swap(bot).is_some_and(|time| time <= shortest)
}

/// Returns the longest time after which a bot changes its movement profile, if it does.
fn longest_swap(bot: &Profile) -> Option<f64> {
    let count = bot.number("MovementProfilesCount").round() as usize;
    let swaps = count > 1 && bot.flag("SwapMovementProfiles?");
    let shared = bot.range("SwapProfileTimeMin", "SwapProfileTimeMax").max;
    let slots = PROFILES.iter().take(count);
    let times = slots.map(|&[_, _, has_time, min, max]| {
        if bot.flag(has_time) {
            bot.range(min, max).max
        } else {
            shared
        }
    });
    times.reduce(f64::max).filter(|_| swaps)
}

/// Reads a movement profile with which a bot chooses its directions. Directions without any time move
/// the bot nowhere. How it crouches with the profile comes with what is different about that.
pub(crate) fn chosen(
    profile: &Profile,
    bot: &Profile,
    (crouching, crouching_caveat): (Option<Crouching>, Option<&'static str>),
) -> Sourced<Pattern> {
    let mut caveats = profile.losses(PATTERN_LOSSES);
    let has_weight = |direction: &str| profile.number(&format!("{direction}Weight")) > 0.0;
    let sure_sides = takes_turns(profile, bot, ["Left", "Right"], "LR");
    let sure_ends = takes_turns(profile, bot, ["Forward", "Back"], "FB");
    let mut swing = |there: &str, back: &str, is_sure: bool, pause: [&str; 3]| {
        let takes_both = is_sure && (has_weight(there) || has_weight(back));
        let time = |direction: &str| {
            let [min, max] = ["Min", "Max"].map(|end| format!("{direction}{end}Time"));
            let time = profile.range(&min, &max);
            let is_used = takes_both || has_weight(direction);
            if is_used {
                draws::lasting(time)
            } else {
                Range::default()
            }
        };
        let times = [time(there), time(back)];
        if times.iter().all(|time| time.max > 0.0) && !is_sure {
            caveats.push(RANDOM_DIRECTION);
        }
        if times.iter().all(|time| time.max == 0.0) {
            return None;
        }
        let [chance, min, max] = pause;
        let chance = profile.number(chance).min(1.0);
        let pause = profile.range(min, max).times(chance);
        if chance < 1.0 && pause.max > 0.0 {
            caveats.push(SOME_PAUSES);
        }
        Some(Swing {
            there: times[0],
            back: times[1],
            pause,
            ..Swing::default()
        })
    };
    let mut sideways = swing("Left", "Right", sure_sides, PAUSES[0]);
    let mut forward = swing("Forward", "Back", sure_ends, PAUSES[1]);
    let draw = |swing: &mut Option<Swing>, is_sure: bool, way: draws::Way| {
        let own = swing.filter(|it| !is_sure && it.there.max > 0.0 && it.back.max > 0.0)?;
        let draws = way.draws(profile);
        *swing = Some(similar(&draws, own.pause));
        Some(draws)
    };
    let draws = [
        draw(&mut sideways, sure_sides, SIDES),
        draw(&mut forward, sure_ends, ENDS),
    ];
    caveats.extend(crouching_caveat);
    let weights = |directions: [&str; 2]| {
        directions.map(|direction| profile.number(&format!("{direction}Weight")).max(0.0))
    };
    let [sides, ends] = [["Left", "Right"], ["Forward", "Back"]].map(weights);
    let start = |[there, back]: [f64; 2], others: f64, is_sure: bool| {
        let all = there + back + others;
        let is_first = |weight: f64| weight > SURE * all;
        let half = match [there, back].map(is_first) {
            [true, _] => Half::There,
            [_, true] => Half::Back,
            _ => return None,
        };
        let returns = true;
        is_sure.then_some(Start { half, returns })
    };
    let first = First {
        sideways: start(sides, 0.0, sure_sides),
        forward: start(ends, sides[0] + sides[1], sure_ends),
        upward: None,
    };
    let pattern = Pattern {
        sideways,
        forward,
        draws,
        first,
        crouching,
        ..Pattern::default()
    };
    profile.sourced(pattern, caveats)
}
