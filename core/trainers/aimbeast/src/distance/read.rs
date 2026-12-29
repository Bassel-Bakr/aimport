//! Reads the distance that a bot keeps from the player, and how it moves through it.

use crate::AIMBEAST;
use crate::common::profiles::{PAUSES, avoids_repeating};
use crate::file::files::Profile;
use contracts::scenario::profiles::{Passage, Pattern, Range, Rests, Swing};
use geometry::maths::Maths;

/// Returns the distance that a bot keeps, which it only looks at together with
/// the walls around it.
pub(crate) fn distance(bot: &Profile) -> Option<Range> {
    let keeps = bot.flag("KeepDistanceFromPlayer?") && !bot.flag("DisableWallDetection?");
    keeps.then(|| bot.range("DistanceFromPlayerMin", "DistanceFromPlayerMax"))
}

/// Returns how a bot moves from one end of its distance to the other with a movement profile. These are its chances to go
/// ahead and back after a rest, and the seconds until it turns around at an end.
pub(crate) fn passage(profile: &Profile, goes: [f64; 2], delay: f64) -> Passage {
    let time = |direction: &str| {
        let [min, max] = ["Min", "Max"].map(|end| format!("{direction}{end}Time"));
        profile.range(&min, &max)
    };
    let [chance, min, max] = PAUSES[1];
    Passage {
        own: Swing {
            there: time("Forward"),
            back: time("Back"),
            ..Swing::default()
        },
        chance: profile.number(chance),
        pause: profile.range(min, max),
        rests: may_rest(profile).then(|| rests(profile, goes)),
        delay,
    }
}

/// Returns how a bot moves that repeats a recording. It makes no pauses at the ends of its distance.
pub(crate) fn recorded_passage(pattern: &Pattern) -> Passage {
    Passage {
        own: pattern.forward.unwrap_or_default(),
        chance: 0.0,
        pause: Range::default(),
        rests: None,
        delay: 0.0,
    }
}

/// Tells whether a bot that comes back to its distance chooses to go nowhere for some time, because nothing forces it to
/// take the other direction (docs/porting-followup.md, C-038).
fn may_rest(profile: &Profile) -> bool {
    avoids_repeating(profile) && !profile.flag("ForcedFB?")
}

/// Returns how a bot rests in its distance. Without a weight for ahead and back, it goes away from the end where it was last
/// after each rest, but only turns around after one.
fn rests(profile: &Profile, goes: [f64; 2]) -> Rests {
    let turns = has_any(profile, ["ForwardWeight", "BackWeight"]);
    Rests {
        again: goes.map(|chance| if turns { 1.0 - chance } else { 0.0 }),
        turns,
    }
}

/// Tells whether one of two numbers of a movement profile is above 0.
fn has_any(profile: &Profile, keys: [&str; 2]) -> bool {
    keys.into_iter().any(|key| profile.number(key) > 0.0)
}

/// Tells whether a bot that comes back to its distance stops there. It then
/// chooses to go nowhere, which never ends if it takes no time. Without a weight for ahead and back, it rests as long as one of
/// both ways takes, so it soon stops too if one of them takes none and the other one hardly any.
pub(crate) fn stops_in_its_distance(profile: &Profile) -> bool {
    let times = ["ForwardMaxTime", "BackMaxTime"].map(|key| profile.number(key));
    let [short, long] = [times[0].min(times[1]), times[0].max(times[1])];
    let turns = has_any(profile, ["ForwardWeight", "BackWeight"]);
    let is_short = !turns && long <= AIMBEAST.distance_write.notice;
    may_rest(profile) && short <= 0.0 && (long <= 0.0 || is_short)
}

/// Lets a bot move from one end of its distance to the other and back, which it
/// does as soon as it left its distance once
/// (docs/porting-open-questions.md, question 6).
pub(crate) fn cross(
    found: &mut Pattern,
    passage: Passage,
    distance: Range,
    speed: f64,
    factors: Option<[f64; 2]>,
) {
    found.draws[1] = None;
    found.crossing = Some(passage);
    let way = distance.max - distance.min;
    if way == 0.0 || speed == 0.0 {
        return;
    }
    let [there, back] = [0, 1].map(|end| {
        let speed = speed_ahead(speed, factors.map(|factors| factors[end]));
        let time = if speed > 0.0 { way / speed } else { 0.0 };
        Range::new(time, time)
    });
    found.forward = Some(Swing {
        there,
        back,
        ..Swing::default()
    });
}

/// Returns how fast a bot moves ahead or back. If it moves sideways at the same
/// time, the factor is how far it moves ahead for each part of that.
pub(crate) fn speed_ahead(speed: f64, factor: Option<f64>) -> f64 {
    factor.map_or(speed, |factor| speed * factor / factor.hypotenuse(1.0))
}
