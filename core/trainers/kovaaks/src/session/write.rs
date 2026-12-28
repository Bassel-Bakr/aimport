//! Writes how a run goes and what ends it.

use crate::KOVAAKS;
use crate::file::header::Header;
use crate::file::text::format_number;
use crate::session::misses;
use contracts::scenario::profiles::Range;
use contracts::scenario::{Scenario, Sourced};

/// Reason for the challenge mode, which KovaaKs stores and other games may not.
const CHALLENGE: &str = "AimPort treats every scenario as a challenge with a time limit";

/// Writes the settings about the session and the end of a run.
pub(crate) fn write(header: &mut Header, scenario: &Scenario) {
    let target = Some("IsChallenge = true".to_owned());
    header.report.add(&[], target, &[CHALLENGE]);
    let forgiven = format_number(KOVAAKS.session.forgiven_time);
    header.set("OvershotProtectionTimer", forgiven);
    time_limit(header, scenario);
    header.convert_number(&scenario.time_scale, "Timescale");
    header.convert_number(&scenario.time_per_kill, "TimeRefilledByKill");
    header.convert_limit(&scenario.kill_limit, "EndChallengeAfterKills");
    header.convert_limit(&scenario.damage_limit, "EndChallengeAfterDamage");
    field_of_view(header, &scenario.field_of_view);
    let lives = misses::lives(scenario).to_string();
    let reasons = misses::reasons(scenario);
    let key = "PlayerMaxLives";
    header.convert(&scenario.miss_limit, key, lives.clone(), &reasons);
    header.convert(&scenario.player_lives, key, lives, &[]);
}

/// Writes the limits of the horizontal field of view.
fn field_of_view(header: &mut Header, limits: &Sourced<Option<Range>>) {
    let Some(Range { min, max }) = limits.value else {
        return header.leave_out(limits, &[]);
    };
    let [min, max] = [min, max].map(format_number);
    let target = format!("LockFOVRange = true, LockedFOVMin = {min}, LockedFOVMax = {max}");
    header.report.add_value(limits, Some(target), &[]);
    header.set("LockFOVRange", true.to_string());
    header.set("LockedFOVMin", min);
    header.set("LockedFOVMax", max);
}

/// Writes the time limit in game seconds, which is very long if a run has
/// no end.
fn time_limit(header: &mut Header, scenario: &Scenario) {
    let key = "Timelimit";
    let limit = scenario.time_limit.value * scenario.time_scale.value;
    if scenario.infinite_time.value {
        let text = format_number(limit.max(KOVAAKS.session.infinite_time));
        header.convert(&scenario.infinite_time, key, text, &[]);
    } else {
        let sources = scenario.time_limit.clone().with(&scenario.time_scale);
        header.convert(&sources, key, format_number(limit), &[]);
    }
}

/// Writes how often the bot in each slot comes back. No limit is 0.
pub(crate) fn bot_lives(header: &mut Header, lives: &Sourced<Vec<f64>>, count: usize) {
    let first = lives.value.first().copied().unwrap_or_default();
    let is_even = lives.value.iter().all(|lives| *lives == first);
    let (lives_of_all, reasons): (_, &[_]) = if is_even {
        (first, &[])
    } else {
        let reason = "the bots have different numbers of lives, so they come back without end";
        (0.0, &[reason])
    };
    let text = vec![format!("{lives_of_all:.0}"); count].join(";");
    header.convert(lives, "BotMaxLives", text, reasons);
}
