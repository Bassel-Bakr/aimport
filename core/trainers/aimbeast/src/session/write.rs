//! Writes what limits and ends a run, and what the player sees and may do in it.

use crate::AIMBEAST;
use crate::common::bodies::is_fixed;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, scenario_text, text};
use contracts::report::Report;
use contracts::scenario::profiles::Range;
use contracts::scenario::{Scenario, Sourced};

/// Seconds in an hour, which Aimbeast does not count in a time limit.
pub(crate) const HOUR: f64 = 3600.0;

/// Reason for a time limit with a fraction.
pub(crate) const WHOLE_SECONDS: &str = "Aimbeast only counts whole seconds";

/// Reason for a time limit of an hour or more.
pub(crate) const NO_HOURS: &str =
    "Aimbeast leaves whole hours out of a time limit, so its runs end too early";

/// Reason for a kill limit that stands for the lives of the bots.
const BOT_LIVES: &str = "each kill takes one of the bots' lives, so this many kills end a run, but \
                         in Aimbeast all bots come back until then";

/// Reason for such a limit if nobody comes back.
const ALL_DEAD: &str = "Aimbeast does not count the lives of the bots, so as many kills as there are lives end the run";

/// Returns the time limit. One that is nearly whole becomes whole, because the
/// game cuts off the fraction.
fn time_limit(scenario: &Scenario) -> f32 {
    let limit = scenario.time_limit.value.min(f64::from(f32::MAX));
    let whole = limit.round();
    let is_whole = (limit - whole).abs() < AIMBEAST.session_write.rounding_error;
    (if is_whole { whole } else { limit }) as f32
}

/// Returns the number of kills that ends a run, also if that is because no bot
/// has a life left then.
fn kill_limit(scenario: &Scenario) -> Sourced<Option<f64>> {
    let mut limit = scenario.kill_limit.clone();
    if let Some(lives) = scenario.total_bot_lives() {
        let kills = limit.value.map_or(lives, |kills| kills.min(lives));
        limit.value = Some(kills);
        limit = limit.with(&scenario.bot_lives);
    }
    limit
}

/// Tells whether a number of kills ends a run.
pub(crate) fn ends_by_kills(scenario: &Scenario) -> bool {
    kill_limit(scenario).value.is_some()
}

/// Builds the records about the session, the character and the map. Hits on the body do nothing if the
/// scenario or all bots say so. Something else may keep bots without lives from coming back, which the report says.
pub(crate) fn records(
    scenario: &Scenario,
    (character, map): (&str, &str),
    only_heads: bool,
    stays_away: Option<String>,
    report: &mut Report,
) -> Vec<NamedValue> {
    let time_limit = time_limit(scenario);
    let time_scale = scenario.time_scale.value as f32;
    report_time_limit(scenario, time_limit, report);
    let target = format!("TimeScale = {time_scale}");
    report.add_value(&scenario.time_scale, Some(target), &[]);
    let kill_limit = report_kill_limit(scenario, stays_away, report);
    let headshots = &scenario.points.only_headshots;
    let only_headshots = headshots.value || only_heads;
    let target = format!("OnlyHeadshot? = {only_headshots}");
    report.add_value(headshots, Some(target), &[]);
    let reason = "Aimbeast names a scenario after its file";
    report.add_value(&scenario.name, None, &[reason]);
    vec![
        ("ScenarioType", text("CLICKING")),
        ("Difficulty", text("MEDIUM")),
        ("CharacterProfile", scenario_text(character)),
        ("TimeScale", Value::Float(time_scale)),
        ("GravityMultiplier", Value::Float(1.0)),
        ("OnlyHeadshot?", Value::Bool(only_headshots)),
        ("InfiniteTime?", Value::Bool(scenario.infinite_time.value)),
        ("TimeLimit", Value::Float(time_limit)),
        ("KillLimit?", Value::Bool(kill_limit.is_some())),
        ("KillLimit", Value::Float(kill_limit.unwrap_or(50.0))),
        ("Map", scenario_text(map)),
        ("MapScale", Value::Float(1.0)),
    ]
}

/// Reports the time limit that is written, or that there is none.
fn report_time_limit(scenario: &Scenario, limit: f32, report: &mut Report) {
    if scenario.infinite_time.value {
        let target = "InfiniteTime? = true".to_owned();
        report.add_value(&scenario.infinite_time, Some(target), &[]);
    } else {
        let mut reasons = Vec::new();
        if limit.fract() != 0.0 {
            reasons.push(WHOLE_SECONDS);
        }
        if f64::from(limit) >= HOUR {
            reasons.push(NO_HOURS);
        }
        let target = format!("TimeLimit = {limit}");
        report.add_value(&scenario.time_limit, Some(target), &reasons);
    }
}

/// Reports what a limit of the kills or of the bots' lives became, and returns
/// the number of kills that is written. Something may keep bots without lives from coming back.
fn report_kill_limit(
    scenario: &Scenario,
    stays_away: Option<String>,
    report: &mut Report,
) -> Option<f32> {
    let limit = kill_limit(scenario);
    let kills = limit.value.map(|kills| kills.ceil() as f32);
    let target = kills.map(|kills| format!("KillLimit = {kills}"));
    let is_total = scenario.total_bot_lives().is_some();
    let reason = if stays_away.is_some() {
        ALL_DEAD
    } else {
        BOT_LIVES
    };
    report.add_value(&limit, target, is_total.then_some(reason).as_slice());
    if !is_total {
        let reason = "Aimbeast cannot limit the lives of bots";
        let lost = stays_away.is_none().then_some(reason);
        report.add_value(&scenario.bot_lives, stays_away, lost.as_slice());
    }
    kills
}

/// Builds the records about the player, who may be unable to move, and about the
/// limits of the horizontal field of view.
pub(crate) fn player_records(scenario: &Scenario, report: &mut Report) -> Vec<NamedValue> {
    let player = scenario.player.as_ref();
    let limits = &scenario.field_of_view;
    let Range { min, max } = limits.value.unwrap_or(Range::new(90.0, 120.0));
    let target = format!("FixedHFOVRange? = true, HFOVRangeMin = {min}, HFOVRangeMax = {max}");
    report.add_value(limits, limits.value.map(|_| target), &[]);
    let is_stopped = player.is_some_and(|player| is_fixed(&player.value));
    vec![
        ("DisablePlayerMovement?", Value::Bool(is_stopped)),
        ("DisableThirdPerson?", Value::Bool(true)),
        ("RandomizeInitialPlayerSpawnPoint", Value::Bool(false)),
        ("FixedHFOVRange?", Value::Bool(limits.value.is_some())),
        ("HFOVRangeMin", number(min)),
        ("HFOVRangeMax", number(max)),
    ]
}

/// Builds the records that can end a run, except for the limits of the time and
/// kills, the spawn group of each bot, and the limit of the points for the distance. A block of the map may end it.
pub(crate) fn end_records(
    scenario: &Scenario,
    (groups, ends): (&[i32], bool),
    distance_limit: f64,
    report: &mut Report,
) -> Vec<NamedValue> {
    let misses = &scenario.miss_limit;
    let target = misses
        .value
        .map(|count| format!("EndGameOnMissCount = {count}"));
    report.add_value(misses, target, &[]);
    let target = ends.then(|| "a block of the map ends the run".to_owned());
    let reason = if ends {
        "only what takes away so much at once ends the run, not many smaller hits"
    } else {
        "Aimbeast cannot end a run after an amount of damage"
    };
    report.add_value(&scenario.damage_limit, target, &[reason]);
    let reason = "an Aimbeast scenario cannot add time for a kill";
    report.add_value(&scenario.time_per_kill, None, &[reason]);
    let on_death = convert_player_lives(&scenario.player_lives, report);
    let miss_count = misses.value.unwrap_or(1.0).ceil() as f32;
    vec![
        ("EnableTimeCap?", Value::Bool(false)),
        ("TimeCap", Value::Float(60.0)),
        ("EndGameOnMiss?", Value::Bool(misses.value.is_some())),
        ("EndGameOnMissCount", Value::Float(miss_count)),
        ("BotsGroups", Value::Ints(groups.to_vec())),
        ("OnPlayerDeath", text(on_death)),
        ("DistanceTraveledLimit", number(distance_limit)),
    ]
}

/// Returns what the player's death does, which can only end the run if it is
/// the first one.
fn convert_player_lives(lives: &Sourced<Option<f64>>, report: &mut Report) -> &'static str {
    if lives.value == Some(1.0) {
        let action = "END SESSION";
        report.add_value(lives, Some(format!("OnPlayerDeath = {action}")), &[]);
        action
    } else {
        let reason = "Aimbeast can only end a run at the first death of the player";
        report.add_value(lives, None, &[reason]);
        "RESPAWN"
    }
}
