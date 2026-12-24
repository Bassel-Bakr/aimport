//! Reads the distance that a bot keeps from the player, and how it moves through it.

use crate::common::profiles::PAUSES;
use crate::common::profiles::avoids_repeating;
use crate::file::files::Files;
use crate::file::files::Profile;
use crate::file::presets::MOVEMENT_RECORDS;
use crate::file::schema::MOVEMENT;
use contracts::model::Sourced;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Range;
use contracts::model::profiles::Swing;
use physics::distances::crossing::Sweep;

/// Reason for bots that cross the distance that they keep.
const CROSSING: &str = "it turns around by the time of the way between the ends of its distance, not at these ends, and even before it has left its distance once";

/// Returns the distance that a bot keeps, which it only looks at together with
/// the walls around it.
pub(crate) fn distance(bot: &Profile) -> Option<Range> {
    let keeps = bot.flag("KeepDistanceFromPlayer?") && !bot.flag("DisableWallDetection?");
    keeps.then(|| bot.range("DistanceFromPlayerMin", "DistanceFromPlayerMax"))
}

/// Returns how a bot moves through its distance with one of its movement profiles, and its own times ahead and
/// back, if it does that.
pub(crate) fn sweep(bot: &Profile, name: &str, files: &mut Files) -> Option<(Sweep, Swing)> {
    let is_recorded = bot.text("MovementProfilesType").eq_ignore_ascii_case("TDS");
    let ends = distance(bot).filter(|_| !is_recorded)?;
    let profile = files.load(&MOVEMENT, &MOVEMENT_RECORDS, name);
    let time = |direction: &str| {
        let [min, max] = ["Min", "Max"].map(|end| format!("{direction}{end}Time"));
        profile.range(&min, &max)
    };
    let swing = Swing {
        there: time("Forward"),
        back: time("Back"),
        pause: Range::default(),
    };
    let [chance, min, max] = PAUSES[1];
    let sweep = Sweep {
        ends,
        chance: profile.number(chance),
        pause: profile.range(min, max),
    };
    (!stops_in_its_distance(&profile)).then_some((sweep, swing))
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
    mut found: Sourced<Pattern>,
    distance: Range,
    speed: f64,
    factors: Option<[f64; 2]>,
) -> Sourced<Pattern> {
    let way = distance.max - distance.min;
    if way == 0.0 || speed == 0.0 {
        return found;
    }
    let [there, back] = [0, 1].map(|end| {
        let speed = speed_ahead(speed, factors.map(|factors| factors[end]));
        let time = if speed > 0.0 { way / speed } else { 0.0 };
        Range::new(time, time)
    });
    found.value.forward = Some(Swing {
        there,
        back,
        pause: Range::default(),
    });
    found.caveat(CROSSING)
}

/// Returns how fast a bot moves ahead or back. If it moves sideways at the same
/// time, the factor is how far it moves ahead for each part of that.
pub(crate) fn speed_ahead(speed: f64, factor: Option<f64>) -> f64 {
    factor.map_or(speed, |factor| speed * factor / factor.hypot(1.0))
}
