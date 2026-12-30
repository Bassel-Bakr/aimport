//! Reads how a bot flies up and down by its own times, for a scenario that is played (docs/app.md).

use crate::AIMBEAST;
use crate::common::events::acts::only_turns;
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
    /// The size of the part, of which the look of an old bot is a multiple.
    size: f64,
}

/// Tells whether a bot does not look for walls, a floor and a ceiling, which one without its own movement never does (`CheckWallDistance`, 76240 in
/// `AB_M_BOT`).
pub(crate) fn is_blind(bot: &Profile) -> bool {
    bot.flag("DisableWallDetection?") || !bot.flag("EnableBotMovement?")
}

/// Returns the wings of a bot.
pub(crate) fn wings(bot: &Profile, hitbox: &Hitbox) -> Wings {
    let is = |value: bool| f64::from(u8::from(value));
    let flag = |key: &str| is(bot.flag(key));
    let only_turns = only_turns(bot);
    let normalizes = bot.flag("FlyNormalizeMovementSpeed") && !only_turns;
    let mut settings = vec![
        ("is_blind", is(is_blind(bot))),
        ("only_turns", is(only_turns)),
        ("ignores_surfaces", flag("FlyIgnoreWallDetection")),
        ("alternates", flag("FlyAvoidRepeatingDodgeDirections")),
        ("is_forced", flag("FlyForcedUD?")),
        ("is_scaled", flag("FlySpeedScaledAccelerationDeceleration")),
        ("normalizes", is(normalizes)),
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
    named.extend(cooldown(bot));
    settings.extend(named.iter().map(|(name, value)| (name.as_str(), *value)));
    FLIGHT.wings(&settings)
}

/// Returns by which time a new direction delays the others, each part with its name in the rules (`Add Movement Dodge Cooldowns` in
/// `AB_M_BOT`).
pub(crate) fn cooldown(bot: &Profile) -> [(String, f64); 4] {
    let flag = |key: &str| f64::from(u8::from(bot.flag(key)));
    [
        ("cools".into(), flag("EnableMovement/FlyDodgeCooldown")),
        (
            "cooldown.min".into(),
            bot.number("Movement/FlyDodgeCooldownMin"),
        ),
        (
            "cooldown.max".into(),
            bot.number("Movement/FlyDodgeCooldownMax"),
        ),
        ("joins".into(), flag("EnableJoinDirectionsBelowCooldown")),
    ]
}

/// Returns how far an old bot looks around, as a multiple of the size of the part of its body from which it does. Newer ones look as far as their ranges say
/// (`Get Wall Detection Vectors New` 8514 to 8582 in `AB_M_BOT`).
pub(crate) fn share(bot: &Profile) -> Option<f64> {
    let is_exact = bot.number("GameVersion") + AIMBEAST.common_lifts.rounding
        >= AIMBEAST.flight_floors.exact_looks;
    let kind = bot.text("BotType");
    let is_other = ["SPHERE", "BOX"]
        .iter()
        .any(|other| kind.eq_ignore_ascii_case(other));
    let sights = &AIMBEAST.flight_wings;
    (!is_exact).then_some(if is_other {
        sights.other
    } else {
        sights.capsule
    })
}

/// Returns from where and how far a bot looks for a floor and a ceiling, each with its name in the rules.
pub(crate) fn looks(bot: &Profile, hitbox: &Hitbox) -> Vec<(String, f64)> {
    let mut named = Vec::new();
    let share = share(bot);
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
            share.map_or(range, |share| share * part.size),
        ));
        named.push((format!("{surface}.share"), share.unwrap_or(0.0)));
        named.push((format!("{name}.mark"), part.mark));
    }
    named
}

/// Reads one direction of a flight. Its speed only varies with a new direction or with the timer if its setting has exactly that text
/// (`Update Current Fly Up / Down Speed` 7688 in `AB_M_BOT`).
fn way(bot: &Profile, direction: &str) -> [(&'static str, f64); 10] {
    let number = |end: &str| bot.number(&format!("Fly{direction}{end}"));
    let varies = bot.flag(&format!("Fly{direction}SpeedRandomize?"));
    let behaviour = bot.text(&format!("Fly{direction}SpeedRandomizeBehaviour"));
    let by_timer = varies && behaviour == "ON TIMER";
    let by_turn = by_timer || varies && behaviour == "ON SWAP";
    [
        ("weight", number("Weight")),
        ("time.min", number("MinTime")),
        ("time.max", number("MaxTime")),
        ("speed.min", number("Speed")),
        ("speed.max", number("MaxSpeed")),
        ("speed.varies", f64::from(u8::from(varies))),
        ("speed.by_turn", f64::from(u8::from(by_turn))),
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
    Part { mark: half, size }
}

/// Returns the highest part of a body, which is its head if that is shown.
fn top(bot: &Profile, hitbox: &Hitbox) -> Part {
    let part = bottom(hitbox);
    let head = hitbox.head.filter(|_| !bot.flag("CapsuleHideHead?"));
    head.map_or(part, |head| {
        let size = 2.0 * head.radius;
        Part {
            mark: part.mark + head.offset + head.radius,
            size,
        }
    })
}

#[cfg(test)]
mod tests;
