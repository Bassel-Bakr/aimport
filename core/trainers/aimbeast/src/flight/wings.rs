//! Reads how a bot flies up and down by its own times, for a scenario that is played (docs/app.md).

use crate::AIMBEAST;
use crate::common::looks::HEIGHTS;
use crate::file::files::Profile;
use constants::Numbers;
use contracts::scenario::profiles::{Hitbox, Shape};
use simulation::zones::wings::{Flying, Wings};

/// The rules by which bots fly by their own times (docs/logic.md).
static FLIGHT: Numbers<Flying> = Numbers::new("aimbeast/flight");

/// Reads the rules.
pub(crate) fn load() {
    FLIGHT.load();
}

/// The two directions of a flight, with their names in the rules and in the files.
const DIRECTIONS: [(&str, &str); 2] = [("up", "Up"), ("down", "Down")];

/// A part of a body from which the game looks for a floor or a ceiling.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Part {
    /// How far the place where its look begins is from the middle of the body.
    mark: f64,
    /// How long the look of an old bot is.
    sight: f64,
}

/// Returns the wings of a bot.
pub(crate) fn wings(bot: &Profile, hitbox: &Hitbox) -> Wings {
    let flag = |key: &str| f64::from(u8::from(bot.flag(key)));
    let mut settings = vec![
        ("is_blind", flag("DisableWallDetection?")),
        ("ignores_surfaces", flag("FlyIgnoreWallDetection")),
        ("alternates", flag("FlyAvoidRepeatingDodgeDirections")),
        ("is_forced", flag("FlyForcedUD?")),
        ("is_scaled", flag("FlySpeedScaledAccelerationDeceleration")),
        ("normalizes", flag("FlyNormalizeMovementSpeed")),
        ("flies_fully", flag("ForceFullMovement?")),
        ("shortest", bot.number("MinimumDistanceThreshold")),
        ("pauses", flag("FlyPauseSwap")),
        ("pause.min", bot.number("FlyPauseTimeMin")),
        ("pause.max", bot.number("FlyPauseTimeMax")),
    ];
    let mut named: Vec<(String, f64)> = Vec::new();
    for (name, direction) in DIRECTIONS {
        let own = way(bot, direction);
        named.extend(own.map(|(part, value)| (format!("{name}.{part}"), value)));
    }
    named.extend(looks(bot, hitbox));
    settings.extend(named.iter().map(|(name, value)| (name.as_str(), *value)));
    FLIGHT.wings(&settings)
}

/// Returns from where and how far a bot looks for a floor and a ceiling, each with its name in the rules.
pub(crate) fn looks(bot: &Profile, hitbox: &Hitbox) -> Vec<(String, f64)> {
    let mut named = Vec::new();
    let is_exact = bot.number("GameVersion") + AIMBEAST.common_lifts.rounding
        >= AIMBEAST.flight_floors.exact_looks;
    let parts = [
        ("ceiling", "up", top(bot, hitbox)),
        ("floor", "down", bottom(hitbox)),
    ];
    for ((surface, name, part), key) in parts.into_iter().zip(HEIGHTS) {
        let range = match bot.value(key) {
            Some(_) => bot.number(key),
            None => AIMBEAST.play.usual_height,
        };
        named.push((format!("{surface}.range"), range));
        named.push((
            format!("{surface}.sight"),
            if is_exact { range } else { part.sight },
        ));
        named.push((format!("{name}.mark"), part.mark));
    }
    named
}

/// Reads one direction of a flight.
fn way(bot: &Profile, direction: &str) -> [(&'static str, f64); 9] {
    let number = |end: &str| bot.number(&format!("Fly{direction}{end}"));
    let varies = bot.flag(&format!("Fly{direction}SpeedRandomize?"));
    let behaviour = bot.text(&format!("Fly{direction}SpeedRandomizeBehaviour"));
    let by_timer = varies && behaviour.eq_ignore_ascii_case("ON TIMER");
    [
        ("weight", number("Weight")),
        ("time.min", number("MinTime")),
        ("time.max", number("MaxTime")),
        ("speed.min", number("Speed")),
        ("speed.max", number("MaxSpeed")),
        ("speed.varies", f64::from(u8::from(varies))),
        ("speed.by_timer", f64::from(u8::from(by_timer))),
        ("acceleration", number("Acceleration")),
        ("deceleration", number("Deceleration")),
    ]
}

/// Returns the lowest part of a body.
fn bottom(hitbox: &Hitbox) -> Part {
    let half = hitbox.height / 2.0;
    let is_capsule = hitbox.shape == Shape::Cylinder;
    let size = if is_capsule { hitbox.radius } else { half };
    let sights = &AIMBEAST.flight_wings;
    let sight = if is_capsule {
        sights.capsule
    } else {
        sights.other
    };
    Part {
        mark: half,
        sight: sight * size,
    }
}

/// Returns the highest part of a body, which is its head if that is shown.
fn top(bot: &Profile, hitbox: &Hitbox) -> Part {
    let part = bottom(hitbox);
    let head = hitbox.head.filter(|_| !bot.flag("CapsuleHideHead?"));
    head.map_or(part, |head| {
        let size = 2.0 * head.radius;
        Part {
            mark: part.mark + head.offset + head.radius,
            sight: AIMBEAST.flight_wings.capsule * size,
        }
    })
}

#[cfg(test)]
mod tests;
