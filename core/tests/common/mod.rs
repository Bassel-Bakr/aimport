//! Checks that work for every two games.

mod controls;

use std::collections::BTreeSet;

use contracts::report::{Outcome, Report, UNHANDLED};
use contracts::scenario::map::Effect;
use contracts::scenario::{Scenario, Sourced};
use contracts::trainer::{FileName, FindFile, Trainer};
use contracts::{Effort, NewScenario};
use convert::convert;

/// Largest difference of two numbers that mean the same, compared to the
/// larger one. The games store numbers with at least six digits.
const PRECISION: f64 = 1e-5;

/// Text in a report before the distance by which a whole map was lifted.
const LIFTED: &str = ", lifted by ";

/// Start of the reason for a player whose lives limit the misses.
const MORTAL: &str = "the run now ends when the player has no life left";

/// Part of the reason for a bot that a touch takes away.
const TOUCHED: &str = "gone as soon as it touches anything";

/// A value of the neutral scenario that a game can keep or lose.
struct Field {
    /// Name of the value.
    name: &'static str,
    /// The value as a number.
    number: f64,
    /// Whether a common factor may change the value.
    is_points: bool,
    /// Settings that decided the value.
    sources: Vec<String>,
}

/// Builds a field.
fn field<T>(name: &'static str, value: &Sourced<T>, number: f64, is_points: bool) -> Field {
    Field {
        name,
        number,
        is_points,
        sources: value.sources.clone(),
    }
}

/// Tells whether any bot has a head.
fn have_heads(scenario: &Scenario) -> bool {
    let kinds = scenario.bots.value.kinds.iter();
    let mut profiles = kinds.filter_map(|kind| kind.profile.as_ref());
    profiles.any(|bot| bot.value.character.hitbox.head.is_some())
}

/// Tells whether the first weapon of the player does damage to heads, but none to bodies.
pub fn hurts_only_heads(scenario: &Scenario) -> bool {
    let player = scenario.player.as_ref();
    let weapon = player.and_then(|player| player.value.weapons.first());
    let damage = weapon.map(|weapon| weapon.value.damage);
    damage.is_some_and(|damage| damage.body == 0.0 && damage.head > 0.0)
}

/// Lists all values of a scenario, except for names. Points for damage count as
/// points for hits, all hits share their settings because a game may have one value
/// for them, body hits have no points if only headshots count, headshots have those of body hits if no
/// bot has a head, a time limit only counts if it ends runs, and the lives of all bots also limit the
/// kills.
fn fields(scenario: &Scenario) -> Vec<Field> {
    let points = &scenario.points;
    let losses = &scenario.losses;
    let multipliers = &scenario.multipliers;
    let damage = points
        .hit_damage
        .map_or([1.0; 2], |hit| [hit.body, hit.head]);
    let mut hits = points.per_body_hit.clone().with(&points.per_headshot);
    hits = hits.with(&points.only_headshots);
    if points.per_damage.value > 0.0 {
        hits = hits.with(&points.per_damage).with(&points.capped_damage);
    }
    let hit_points = |hit: &Sourced<f64>, damage: f64| hit.value + points.per_damage.value * damage;
    let body = if points.only_headshots.value {
        0.0
    } else {
        hit_points(&points.per_body_hit, damage[0])
    };
    let head = if points.only_headshots.value || have_heads(scenario) {
        hit_points(&points.per_headshot, damage[1])
    } else {
        body
    };
    let limit = |limit: &Sourced<Option<f64>>| limit.value.unwrap_or_default().ceil();
    let time_limit = if scenario.infinite_time.value {
        0.0
    } else {
        scenario.time_limit.value
    };
    let mut kill_limit = scenario.kill_limit.clone();
    if scenario.total_bot_lives().is_some() {
        kill_limit = kill_limit.with(&scenario.bot_lives);
    }
    let mut fields = vec![
        field("time limit", &scenario.time_limit, time_limit, false),
        field("body hit", &hits, body, true),
        field("headshot", &hits, head, true),
    ];
    for (name, value, is_on) in [
        (
            "infinite time",
            &scenario.infinite_time,
            scenario.infinite_time.value,
        ),
        ("by lifetime", &points.by_lifetime, points.by_lifetime.value),
        (
            "only headshots",
            &points.only_headshots,
            points.only_headshots.value || hurts_only_heads(scenario),
        ),
    ] {
        fields.push(field(name, value, f64::from(is_on), false));
    }
    for (name, value) in [
        ("kill limit", &kill_limit),
        ("damage limit", &scenario.damage_limit),
        ("miss limit", &scenario.miss_limit),
        ("player lives", &scenario.player_lives),
    ] {
        fields.push(field(name, value, limit(value), false));
    }
    let view = &scenario.field_of_view;
    let ends = view.value.unwrap_or_default();
    fields.push(field("least field of view", view, ends.min, false));
    fields.push(field("most field of view", view, ends.max, false));
    for (name, value) in [
        ("time for a kill", &scenario.time_per_kill),
        ("time scale", &scenario.time_scale),
        ("accuracy", &multipliers.accuracy),
        ("damage efficiency", &multipliers.damage_efficiency),
        ("kill efficiency", &multipliers.kill_efficiency),
        ("critical rate", &multipliers.critical_rate),
        ("damage done", &multipliers.damage_done),
        ("kills for a death", &multipliers.kills_per_death),
        ("time left", &multipliers.time_left),
    ] {
        fields.push(field(name, value, value.value, false));
    }
    for (name, value) in [
        ("kill", &points.per_kill),
        ("midair direct hit", &points.per_midair_direct),
        ("direct hit", &points.per_any_direct),
        ("second left", &points.per_second_left),
        ("miss", &losses.per_miss),
        ("damage taken", &losses.per_damage_taken),
        ("death", &losses.per_death),
        ("direct hit taken", &losses.per_any_direct_taken),
        ("reload", &losses.per_reload),
    ] {
        fields.push(field(name, value, value.value, true));
    }
    fields
}

/// Tells whether no entry says that one of the sources was lost or changed.
fn is_converted(report: &Report, sources: &[String]) -> bool {
    let entries = report.entries.iter();
    let mut lossy = entries.filter(|entry| entry.outcome() != Outcome::Converted);
    !lossy.any(|entry| entry.sources.iter().any(|source| sources.contains(source)))
}

/// Tells whether a value is the lives of the player, and a report says that the run now ends when none
/// is left because of a limit for the misses.
fn is_limited_by_misses(report: &Report, name: &str) -> bool {
    let mut reasons = report.entries.iter().flat_map(|entry| &entry.reasons);
    name == "player lives" && reasons.any(|reason| reason.contains(MORTAL))
}

/// Tells whether a value is the points of a kill, and a report says that a touch takes bots away. In a race, each touch gives a point then, because the time that is left would not count without any (C-121).
fn is_point_of_a_touch(report: &Report, name: &str) -> bool {
    let mut reasons = report.entries.iter().flat_map(|entry| &entry.reasons);
    name == "kill" && reasons.any(|reason| reason.contains(TOUCHED))
}

/// Returns the factor that a report says all points were multiplied by, which its text only shows rounded.
fn factor(report: &Report) -> f64 {
    report.factor.unwrap_or(1.0)
}

/// Returns how many centimetres a report says the whole map was lifted.
pub fn lift(report: &Report) -> f64 {
    let entries = report.entries.iter();
    let mut targets = entries.filter_map(|entry| entry.target.as_ref());
    let lift = targets.find_map(|target| target.split_once(LIFTED)?.1.split(' ').next());
    lift.map_or(0.0, |lift| lift.parse().expect("the lift is a number"))
}

/// Moves everything in the map of a scenario down by a distance.
fn lower(scenario: &mut Scenario, distance: f64) {
    let Some(map) = scenario.geometry.as_mut().map(|map| &mut map.value) else {
        return;
    };
    let solids = map.solids.iter_mut().map(|solid| &mut solid.position);
    let spawns = map.player_spawns.iter_mut();
    let spawns = spawns.map(|spawn| &mut spawn.position);
    let areas = map.spawn_groups.iter_mut().flat_map(|it| &mut it.areas);
    let areas = areas.map(|area| &mut area.position);
    let zones = map.zones.iter_mut();
    let zones = zones.flat_map(|zone| {
        let goal = match &mut zone.effect {
            Effect::Throw(peak) => Some(peak),
            Effect::Move(passage) => Some(&mut passage.place),
            Effect::Hurt(_) | Effect::Launch(_) | Effect::Pad(_) | Effect::Gate(_) => None,
        };
        [Some(&mut zone.position), goal].into_iter().flatten()
    });
    for position in solids.chain(spawns).chain(areas).chain(zones) {
        position.z -= distance;
    }
}

/// Returns a function that finds a file among those that a new scenario needs.
pub fn find_in(new: &NewScenario) -> impl Fn(&FileName) -> Option<Vec<u8>> {
    move |name| {
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&name.to_string()));
        part.map(|part| part.content.clone())
    }
}

/// Converts a file. The new files must be valid and have no oddities, no two may
/// have the same name on Windows, the writer must have reported every value
/// of the neutral scenario, and the player must not need other keys.
pub fn check_conversion(
    source: &dyn Trainer,
    target: &dyn Trainer,
    file: &[u8],
    find_file: FindFile,
) -> Result<(NewScenario, Report), String> {
    let converted = convert(
        source,
        target,
        file,
        "File",
        "File",
        find_file,
        Effort::default(),
    );
    let (new, report) = converted.map_err(|e| e.to_string())?;
    let parts = new.parts.iter().map(|part| (&part.content, part.extension));
    for (content, extension) in parts.chain([(&new.content, target.extension())]) {
        let warnings = target.check(content, extension);
        let warnings = warnings.map_err(|e| e.to_string())?;
        if !warnings.is_empty() {
            return Err(format!("a .{extension} file has oddities: {warnings:?}"));
        }
    }
    let names = new.parts.iter().map(|part| part.file_name().to_lowercase());
    if names.collect::<BTreeSet<_>>().len() < new.parts.len() {
        return Err("two files have the same name".to_owned());
    }
    let mut reasons = report.entries.iter().flat_map(|entry| &entry.reasons);
    if reasons.any(|reason| *reason == UNHANDLED) {
        return Err(format!("the writer left out a value:\n{report}"));
    }
    let old = source.read(file, "File", find_file);
    let parts = find_in(&new);
    if let (Ok((old, _)), Ok((back, _))) = (old, target.read(&new.content, "File", &parts)) {
        controls::check(&old, &back, &report)?;
    }
    drop(parts);
    Ok((new, report))
}

/// Converts a file to another game and back. Every value whose settings were
/// reported as converted in both steps must be the same. Returns how many
/// settings of the file that covers, what each file says and both reports. Maps that were lifted
/// are down again, so that all heights can be compared.
pub fn check_round_trip(
    source: &dyn Trainer,
    other: &dyn Trainer,
    file: &[u8],
    find_file: FindFile,
) -> Result<(usize, [Scenario; 3], [Report; 2]), String> {
    let read = |game: &dyn Trainer, file: &[u8], find_file: FindFile| {
        let result = game.read(file, "File", find_file);
        let result = result.map_err(|error| error.to_string());
        result.map(|(scenario, _)| scenario)
    };
    let (there, report) = check_conversion(source, other, file, find_file)?;
    let (back, report_back) = check_conversion(other, source, &there.content, &find_in(&there))?;
    let mut scenarios = [
        read(source, file, find_file)?,
        read(other, &there.content, &find_in(&there))?,
        read(source, &back.content, &find_in(&back))?,
    ];
    lower(&mut scenarios[1], lift(&report));
    lower(&mut scenarios[2], lift(&report) + lift(&report_back));
    let [values, between, after] = scenarios.each_ref().map(|it| fields(it).into_iter());
    let scale = factor(&report) * factor(&report_back);
    let mut kept = 0;
    for ((before, between), after) in values.zip(between).zip(after) {
        if !is_converted(&report, &before.sources)
            || !is_converted(&report_back, &between.sources)
            || is_limited_by_misses(&report, before.name)
            || is_point_of_a_touch(&report, before.name)
        {
            continue;
        }
        let expected = before.number * if before.is_points { scale } else { 1.0 };
        let difference = (expected - after.number).abs();
        if difference > PRECISION * expected.abs().max(after.number.abs()) {
            return Err(format!(
                "{} was {expected} and is {}\n{report}\n{report_back}",
                before.name, after.number
            ));
        }
        kept += before.sources.len();
    }
    Ok((kept, scenarios, [report, report_back]))
}
