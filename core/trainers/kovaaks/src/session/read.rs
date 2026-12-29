//! Reads how a run goes and what ends it. KovaaKs counts the time limit in game seconds, of which
//! `Timescale` pass in a real second (docs/kovaaks-decompiled.md, section 9).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::file::header::limit;

use contracts::scenario::profiles::Range;
use contracts::scenario::{Scenario, Sourced};
use support::settings::{Settings, parse_number};

/// Reason for a run without any time.
const OVER: &str = "its time is over at once, so there is no real run";

/// Reads what a scenario says about the run. Everything else of it is empty.
pub(crate) fn read(top: &Settings) -> Scenario {
    let infinite = top.number("Timelimit").unwrap_or_default() >= KOVAAKS.session.infinite_time;
    Scenario {
        time_limit: time_limit(top),
        infinite_time: top.sourced(infinite, &["Timelimit"]),
        time_per_kill: top.sourced_number("TimeRefilledByKill"),
        time_scale: time_scale(top),
        kill_limit: limit(top, "EndChallengeAfterKills"),
        damage_limit: limit(top, "EndChallengeAfterDamage"),
        player_lives: limit(top, "PlayerMaxLives"),
        bot_lives: bot_lives(top),
        field_of_view: field_of_view(top),
        ..Scenario::default()
    }
}

/// Reads whether nothing takes health away from somebody with these settings, which a switch of the
/// scenario or the same one of the character says.
pub(crate) fn invincible(top: &Settings, body: &Settings, switch: &str) -> Sourced<bool> {
    top.sourced(top.flag(switch) || body.flag(switch), &[switch])
}

/// Reads the time limit. The game does not divide it by a time scale of 0, and a run without any time ends in its first frame (0x1411e9170).
fn time_limit(top: &Settings) -> Sourced<f64> {
    let [limit, scale] = ["Timelimit", "Timescale"].map(|key| top.signed(key));
    let limit = if scale == 0.0 { limit } else { limit / scale };
    let sourced = top.sourced(limit.max(0.0), &["Timelimit", "Timescale"]);
    if limit > 0.0 {
        sourced
    } else {
        sourced.caveat(OVER)
    }
}

/// Reads how fast the time goes, which the engine limits (0x1430d6520).
fn time_scale(top: &Settings) -> Sourced<f64> {
    let mut scale = top.sourced_number("Timescale");
    scale.value = scale.value.max(KOVAAKS.session.slowest);
    scale
}

/// Reads the limits of the horizontal field of view.
fn field_of_view(top: &Settings) -> Sourced<Option<Range>> {
    let [switch, min, max] = ["LockFOVRange", "LockedFOVMin", "LockedFOVMax"];
    if !top.flag(switch) {
        return Sourced::default();
    }
    let limits = Some(top.range(min, max));
    top.sourced(limits, &[switch, min, max])
}

/// Reads the lives of the bot in each slot. Invincible bots have no limit,
/// as they never lose one.
fn bot_lives(top: &Settings) -> Sourced<Vec<f64>> {
    let key = "BotMaxLives";
    if top.flag("InvincibleBots") {
        let lives = top.sourced(Vec::new(), &[key]);
        return lives.caveat("the bots are invincible, so they never lose a life");
    }
    let lives = top.text(key).split(';');
    let lives = lives.map(|lives| parse_number(lives).unwrap_or_default());
    top.sourced(lives.collect(), &[key])
}
