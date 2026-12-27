//! Writes the neutral scenario as an Aimbeast scenario, and reports what each value
//! became.
//!
//! The records are those of the newest known files, in their order
//! (docs/aimbeast-scen-format.md, section 7). Records that no rule sets have a
//! value that real files use or that turns the feature off.

pub(crate) mod bots;
pub(crate) mod map;
pub(crate) mod movement;
pub(crate) mod player;

use std::error::Error;

use crate::file::format::{FString, Value};
use crate::file::parts::{NamedValue, Parts, encode};
use crate::file::schema::SCENARIO;
use crate::movement::{limits, renewals};
use crate::path::{hops, write as tracks};
use crate::score::write::Score;
use crate::session::write::{end_records, ends_by_kills, player_records};
use crate::write::bots::NewBots;
use crate::{session, spawn};
use contracts::report::Report;
use contracts::scenario::Scenario;
use contracts::{Effort, NewScenario};

/// Writes a scenario with the files that it needs, and reports what each value
/// became.
pub(crate) fn write(
    scenario: &Scenario,
    effort: Effort,
    report: &mut Report,
) -> Result<NewScenario, Box<dyn Error>> {
    let limited = limits::settle(scenario);
    let scenario = limited.as_ref().unwrap_or(scenario);
    let settled = renewals::settle(scenario);
    let scenario = settled.as_ref().unwrap_or(scenario);
    let (tracked, gates) = tracks::lay(scenario, report).unzip();
    let hopped = tracked
        .is_none()
        .then(|| hops::hop(scenario, report))
        .flatten();
    let scenario = tracked.as_ref().or(hopped.as_ref()).unwrap_or(scenario);
    let gates = gates.unwrap_or_default();
    let mut parts = Parts::new(&scenario.name.value);
    let score = Score::new(scenario, ends_by_kills(scenario), report);
    let character = convert_character(scenario, &mut parts, report)?;
    let bots = bots::write(scenario, effort, &mut parts, report)?;
    let map = map::write(scenario, &bots, &gates, &mut parts, report)?;
    let records = [
        session::write::records(scenario, &character, bots.only_headshots, &map.name, report),
        bot_records(&bots),
        spawn::write::records(bots.delay, [bots.together, bots.in_turn], &map.blocked),
        score.records(scenario),
        score.system.movement_records(score.factor),
        player_records(scenario, report),
        end_records(
            scenario,
            &map.groups,
            score.system.distance_limit(scenario),
            report,
        ),
        score.event_records(),
    ];
    let mut records = records.concat();
    if hopped.is_some() {
        replace(&mut records, hops::records());
    }
    Ok(NewScenario {
        content: encode(&SCENARIO, records)?,
        parts: parts.into_files(),
    })
}

/// Replaces the values of some records.
fn replace(records: &mut [NamedValue], changes: Vec<NamedValue>) {
    for (name, value) in changes {
        if let Some(record) = records.iter_mut().find(|(found, _)| *found == name) {
            record.1 = value;
        }
    }
}

/// Writes the player, if there is more than a name, and returns the name of the
/// character.
fn convert_character(
    scenario: &Scenario,
    parts: &mut Parts,
    report: &mut Report,
) -> Result<String, Box<dyn Error>> {
    let (name, reasons) = match &scenario.player {
        Some(player) => (
            player::write(scenario, player, parts, report)?,
            [].as_slice(),
        ),
        None => (
            scenario.character.value.clone(),
            ["characters are not converted yet, so Aimbeast needs one with this name"].as_slice(),
        ),
    };
    let target = format!("CharacterProfile = {name}");
    report.add_value(&scenario.character, Some(target), reasons);
    Ok(name)
}

/// Builds the records that name the bots.
fn bot_records(bots: &NewBots) -> Vec<NamedValue> {
    let names = bots.names.iter().map(|name| FString::new(name));
    vec![
        ("Bots", Value::Strs(names.collect())),
        ("BotsWeight", Value::Floats(bots.weights.clone())),
        ("BotNumber", Value::Int(bots.count)),
    ]
}
