//! Reads the distance that a bot keeps from the player, and how it moves through it.

use crate::common::profiles::{PAUSES, avoids_repeating};
use crate::file::files::Profile;
use contracts::scenario::profiles::{Passage, Pattern, Range, Swing};

/// Returns the distance that a bot keeps, which it only looks at together with
/// the walls around it.
pub(crate) fn distance(bot: &Profile) -> Option<Range> {
    let keeps = bot.flag("KeepDistanceFromPlayer?") && !bot.flag("DisableWallDetection?");
    keeps.then(|| bot.range("DistanceFromPlayerMin", "DistanceFromPlayerMax"))
}

/// Returns how a bot moves from one end of its distance to the other with a movement profile.
pub(crate) fn passage(profile: &Profile) -> Passage {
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
    }
}

/// Returns how a bot moves that repeats a recording. It makes no pauses at the ends of its distance.
pub(crate) fn recorded_passage(pattern: &Pattern) -> Passage {
    Passage {
        own: pattern.forward.unwrap_or_default(),
        chance: 0.0,
        pause: Range::default(),
    }
}

/// Tells whether a bot that comes back to its distance stops there. It then
/// chooses to go nowhere, which never ends because it takes no time.
pub(crate) fn stops_in_its_distance(profile: &Profile) -> bool {
    let takes_time = |key| profile.number(key) > 0.0;
    avoids_repeating(profile)
        && !profile.flag("ForcedFB?")
        && !["ForwardMaxTime", "BackMaxTime"]
            .into_iter()
            .any(takes_time)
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
    factor.map_or(speed, |factor| speed * factor / factor.hypot(1.0))
}
