//! Writes how bots and the player crouch (docs/porting-followup.md, C-022).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::file::sections::Pair;
use crate::file::text::format_number;
use contracts::scenario::profiles::{
    Bot, CrouchKey, Crouching, Held, Pattern, Shape, weighted_mean,
};

/// Reason for a bot that does not crouch here.
const LOST: &str =
    "it does not crouch like this in KovaaKs, so it always has the mean of its speeds";

/// Reason for a bot that crouches in another way with each of its movement profiles.
const ALIKE: &str = "it is equally fast and low with all its movement profiles while it crouches";

/// Reason for a player of whom nobody says how low the body gets.
const USUAL: &str = "the body of the player gets half as high while crouching, as usual in KovaaKs, because the source does not say how low it gets";

/// Takes the crouching from a bot that cannot do it here as it should. It always has the mean of
/// its speeds instead.
pub(crate) fn fit(bot: &mut Bot, reasons: &mut Vec<&'static str>) {
    if used(bot).next().is_none() || is_possible(bot) {
        return;
    }
    reasons.push(LOST);
    let patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let speeds = patterns.map(|pattern| (pattern.mean_speed(), bot.share(pattern)));
    let part = weighted_mean(&speeds.collect::<Vec<_>>()).unwrap_or(1.0);
    bot.character.movement.speed *= part;
    for pattern in &mut bot.patterns {
        pattern.value.crouching = None;
    }
}

/// Returns how a bot crouches with each movement profile with which it does, and how much of its
/// time it crouches with that.
fn used(bot: &Bot) -> impl Iterator<Item = (Crouching, f64)> {
    let patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    patterns.filter_map(|pattern| {
        let crouching = pattern.crouching?;
        Some((crouching, bot.share(pattern) * crouching.share()))
    })
}

/// Tells whether a bot can crouch here. A ball never does, the key for it moves a flying bot down,
/// and a bot whose keys take turns does not also crouch by chance.
fn is_possible(bot: &Bot) -> bool {
    let character = &bot.character;
    let in_turns = |held| matches!(held, Held::InTurns { .. });
    let fits = |pattern: &Pattern| {
        let crouches = pattern.crouching.map(|it| in_turns(it.held));
        let jumps = pattern.jumps.map(|it| in_turns(it.held));
        crouches.is_none() || jumps.is_none() || crouches == jumps
    };
    character.hitbox.shape != Shape::Sphere
        && character.movement.flight.is_none()
        && bot.patterns.iter().all(|pattern| fits(&pattern.value))
}

/// Returns the settings of a character for how it crouches, if it does. It has one speed and one
/// height for that, which are the means for all its movement profiles.
pub(crate) fn character(bot: &Bot, reasons: &mut Vec<&'static str>) -> Vec<Pair> {
    let found: Vec<_> = used(bot).collect();
    let Some((first, _)) = found.first() else {
        return Vec::new();
    };
    let differs = |it: &Crouching| it.speed != first.speed || it.height != first.height;
    if found.iter().any(|(crouching, _)| differs(crouching)) {
        reasons.push(ALIKE);
    }
    let mean = |part: fn(&Crouching) -> f64| {
        let parts = found.iter().map(|(it, share)| (part(it), *share));
        weighted_mean(&parts.collect::<Vec<_>>()).unwrap_or(1.0)
    };
    let speed = bot.character.movement.speed * mean(|it| it.speed);
    let switches = ["CanCrouch", "CanCrouchInAir", "CanJumpFromCrouch"];
    let mut pairs = switches.map(|key| (key, true.to_string())).to_vec();
    pairs.extend([
        ("MaxCrouchSpeed", format_number(speed)),
        ("CrouchHeightModifier", format_number(mean(|it| it.height))),
        (
            "CrouchAnimationSpeed",
            format_number(rate(mean(|it| it.lowering.time))),
        ),
    ]);
    pairs
}

/// Returns the settings of a character for what the crouch key of the player does. The game has values of its own for those that a file does not have
/// (0x140d08460).
pub(crate) fn player(key: &CrouchKey, reasons: &mut Vec<&'static str>) -> Vec<Pair> {
    let mut pairs = vec![
        ("CanCrouchInAir", (!key.only_on_ground).to_string()),
        ("CanJumpFromCrouch", (!key.stops_jumps).to_string()),
        ("IsFlyUpOnJumpAndCrouch", key.both_lead_up.to_string()),
    ];
    match key.low {
        Some(low) => pairs.extend([
            ("CrouchHeightModifier", format_number(low.height)),
            (
                "CrouchAnimationSpeed",
                format_number(rate(low.lowering.time)),
            ),
        ]),
        None => reasons.push(USUAL),
    }
    pairs
}

/// Returns the rate at which the curve of the game takes a bot down in a time.
fn rate(time: f64) -> f64 {
    if time > 0.0 {
        KOVAAKS.crouch_read.time / time
    } else {
        KOVAAKS.crouch_write.at_once
    }
}
