//! Writes the shared model as an Aimbeast scenario, and reports what each value
//! became.
//!
//! The records are those of the newest known files, in their order
//! (docs/aimbeast-scen-format.md, section 7). Records that no rule sets have a
//! value that real files use or that turns the feature off.

pub(crate) mod bots;
pub(crate) mod movement;
pub(crate) mod player;

use crate::file::format::FString;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::Parts;
use crate::file::parts::encode;
use crate::file::parts::number;
use crate::file::parts::text;
use crate::file::schema::SCENARIO;
use crate::map::write as map;
use crate::map::write::Blocked;
use crate::path::hops;
use crate::path::write as tracks;
use crate::score::write::Score;
use crate::session;
use crate::session::write::end_records;
use crate::session::write::ends_by_kills;
use crate::session::write::player_records;
use crate::spawn::waves;
use crate::spawn::write::MARKER;
use crate::write::bots::NewBots;
use contracts::Effort;
use contracts::NewScenario;
use contracts::model::Scenario as Model;
use contracts::model::profiles::Range;
use contracts::report::Report;
use std::error::Error;

/// Writes a scenario with the files that it needs, and reports what each value
/// became.
pub(crate) fn write(
    model: &Model,
    effort: Effort,
    report: &mut Report,
) -> Result<NewScenario, Box<dyn Error>> {
    let (tracked, gates) = tracks::lay(model, report).unzip();
    let hopped = tracked
        .is_none()
        .then(|| hops::hop(model, report))
        .flatten();
    let model = tracked.as_ref().or(hopped.as_ref()).unwrap_or(model);
    let gates = gates.unwrap_or_default();
    let mut parts = Parts::new(&model.name.value);
    let score = Score::new(model, ends_by_kills(model), report);
    let character = convert_character(model, &mut parts, report)?;
    let bots = bots::write(model, effort, &mut parts, report)?;
    let map = map::write(model, &bots, &gates, &mut parts, report)?;
    let records = [
        session::write::records(model, &character, bots.only_headshots, &map.name, report),
        bot_records(&bots),
        spawn_records(bots.delay, [bots.together, bots.in_turn], &map.blocked),
        score.records(model),
        score.system.movement_records(score.factor),
        player_records(model, report),
        end_records(
            model,
            &map.groups,
            score.system.distance_limit(model),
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
    model: &Model,
    parts: &mut Parts,
    report: &mut Report,
) -> Result<String, Box<dyn Error>> {
    let (name, reasons) = match &model.player {
        Some(player) => (player::write(model, player, parts, report)?, [].as_slice()),
        None => (
            model.character.value.clone(),
            ["characters are not converted yet, so Aimbeast needs one with this name"].as_slice(),
        ),
    };
    let target = format!("CharacterProfile = {name}");
    report.add_value(&model.character, Some(target), reasons);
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

/// Time in seconds for which spawn points near a bot are blocked. The game looks
/// for a free one every 0.02 seconds, and 0 would block a point for ever.
const BLOCKED: f64 = 0.02;

/// Time in seconds in which the game notices that a bot died and looks for a free point, with some
/// to spare.
const NOTICES: f64 = 0.1;

/// Builds the records about spawning. The delay does not count for the first
/// bot. Spawn points near the bots are blocked each time that a bot appears. All bots may appear
/// together, or in their order.
fn spawn_records(
    delay: Option<Range>,
    [together, in_turn]: [bool; 2],
    points: &Blocked,
) -> Vec<NamedValue> {
    let is_delayed = Value::Bool(delay.is_some());
    let own = delay.unwrap_or(Range::new(0.25, 0.25));
    let radius = (points.radius.unwrap_or_default() - MARKER).max(0.0);
    let blocked = if points.outlasts {
        delay.map_or(0.0, |delay| delay.max) + NOTICES
    } else {
        BLOCKED
    };
    let [system, waits] = waves::records(together);
    vec![
        system,
        ("CustomSpawnDelay?", is_delayed.clone()),
        ("CustomSpawnDelay", number(own.min)),
        ("CustomSpawnDelayMax", number(own.max)),
        ("SkipFirstSpawnDelay?", is_delayed),
        waits,
        ("Spawn Bots Threshold", Value::Float(0.0)),
        ("SpawnInOrderID?", Value::Bool(false)),
        ("SpawnInOrderBots?", Value::Bool(in_turn)),
        ("CycleBotProfiles?", Value::Bool(false)),
        ("OnBotCycleFinished", text("RESET CYCLE")),
        ("DisableSpawnOverlapProtection?", Value::Bool(false)),
        ("SpawnOverlapProtectionDurationType", text("TIME")),
        ("SpawnOverlapProtectionTime", number(blocked)),
        ("SpawnOverlapProtectionShape", Value::Int(0)),
        ("SpawnOverlapProtectionRadius", number(radius)),
        ("SpawnOverlapProtectionBoxScale", Value::Vector([0.0; 3])),
        (
            "SpawnOverlapProtectionRefreshBeforeSpawning?",
            Value::Bool(points.radius.is_some()),
        ),
        (
            "SpawnCollisionHandling",
            text("ALWAYS SPAWN, IGNORE COLLISIONS"),
        ),
    ]
}
