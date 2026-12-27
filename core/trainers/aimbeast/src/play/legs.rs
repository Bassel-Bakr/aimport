//! Reads how a bot walks to the sides, ahead and back, for a scenario that is played (docs/app.md).

use crate::AIMBEAST;
use crate::common::profiles::{PAUSES, avoids_repeating};
use crate::file::files::Profile;
use crate::movement::read::finishes;
use crate::wall::looking::{ENDS, SHARE, SIDES};
use constants::Numbers;
use contracts::scenario::profiles::{Hitbox, Shape};
use simulation::zones::legs::{Legs, Walking};

/// The rules by which bots walk (docs/logic.md).
static WALK: Numbers<Walking> = Numbers::new("aimbeast/walk");

/// Reads the rules.
pub(crate) fn load() {
    WALK.load();
}

/// Returns the chances that a bot goes ahead and back after a rest within the distance that it keeps.
pub(crate) fn goes_on() -> [f64; 2] {
    ["safe.goes_ahead", "safe.goes_back"].map(|name| WALK.value(name))
}

/// The directions, with their names in the rules, in a movement profile and for the ranges in which a wall is close.
const DIRECTIONS: [(&str, &str, &str); 4] = [
    ("left", "Left", SIDES[0]),
    ("right", "Right", SIDES[1]),
    ("ahead", "Forward", ENDS[0]),
    ("back", "Back", ENDS[1]),
];

/// The two pairs of directions, with their names in the rules and in the files.
const PAIRS: [(&str, &str); 2] = [("sides", "LR"), ("ends", "FB")];

/// Returns how a bot walks with a movement profile, if it moves by itself.
pub(crate) fn legs(profile: &Profile, bot: &Profile, hitbox: &Hitbox) -> Option<Legs> {
    if !bot.flag("EnableBotMovement?") {
        return None;
    }
    let is = |value: bool| f64::from(u8::from(value));
    let get = |key: &str, usual: f64| bot.value(key).map_or(usual, |_| bot.number(key));
    let version = bot.number("GameVersion") + AIMBEAST.common_lifts.rounding;
    let settings = [
        ("mark", hitbox.radius),
        ("is_blind", is(bot.flag("DisableWallDetection?"))),
        ("threshold", get(SHARE, AIMBEAST.wall_read.usual_share)),
        ("keeps_distance", is(bot.flag("KeepDistanceFromPlayer?"))),
        ("distance.min", bot.number("DistanceFromPlayerMin")),
        ("distance.max", bot.number("DistanceFromPlayerMax")),
        ("alternates", is(avoids_repeating(profile))),
        ("finishes", is(finishes(bot))),
        (
            "draws_from_rest",
            is(version >= AIMBEAST.play_legs.draws_from_rest),
        ),
    ];
    let mut named: Vec<(String, f64)> = settings
        .iter()
        .map(|(name, value)| ((*name).into(), *value))
        .collect();
    let is_exact = version >= AIMBEAST.flight_floors.exact_looks;
    let sight = if hitbox.shape == Shape::Cylinder {
        AIMBEAST.flight_wings.capsule
    } else {
        AIMBEAST.flight_wings.other
    };
    for (name, key, range) in DIRECTIONS {
        let number = |end: &str| profile.number(&format!("{key}{end}"));
        let range = get(range, AIMBEAST.wall_read.usual_range);
        let far = if is_exact {
            range
        } else {
            sight * hitbox.radius
        };
        let own = [
            ("range", range),
            ("sight", far),
            ("weight", number("Weight")),
            ("time.min", number("MinTime")),
            ("time.max", number("MaxTime")),
        ];
        named.extend(own.map(|(part, value)| (format!("{name}.{part}"), value)));
    }
    for ((name, key), pause) in PAIRS.into_iter().zip(PAUSES) {
        let changes = format!("ChooseOppositeDirectionOnSwap{key}?");
        let [chance, min, max] = pause.map(|key| profile.number(key));
        let own = [
            ("is_forced", is(profile.flag(&format!("Forced{key}?")))),
            ("changes", is(bot.flag(&changes))),
            ("pause.chance", chance),
            ("pause.min", min),
            ("pause.max", max),
        ];
        named.extend(own.map(|(part, value)| (format!("{name}.{part}"), value)));
    }
    let settings = named.iter().map(|(name, value)| (name.as_str(), *value));
    Some(WALK.legs(&settings.collect::<Vec<_>>()))
}

#[cfg(test)]
mod tests;
