//! The settings of a scenario before its sections (docs/kovaaks-sce-format.md, section 2).

use crate::file::format::Document;
use crate::file::kinds::pairs;
use contracts::model::Sourced;
use support::settings::{Group, Numbers, Settings};
use support::tables;
use support::tables::Table;

/// Lowest value of settings that must be more than 0.
const POSITIVE: f64 = f32::MIN_POSITIVE as f64;

/// Settings that must be numbers, with the lowest usable value of each.
const NUMBERS: [(&str, f64); 30] = [
    ("Timelimit", POSITIVE),
    ("Timescale", POSITIVE),
    ("TimeRefilledByKill", 0.0),
    ("ScorePerKill", 0.0),
    ("ScorePerHit", 0.0),
    ("ScorePerDamage", 0.0),
    ("ScorePerMidairDirect", 0.0),
    ("ScorePerAnyDirect", 0.0),
    ("ScorePerTime", 0.0),
    ("ScorePerDistance", 0.0),
    ("MaxDistanceTraveledScore", 0.0),
    ("MBSTime1", 0.0),
    ("MBSTime2", 0.0),
    ("MBSTime3", 0.0),
    ("MBSTime1Mult", 0.0),
    ("MBSTime2Mult", 0.0),
    ("MBSTime3Mult", 0.0),
    ("MaxMBSScore", 0.0),
    ("ScoreLossPerMiss", 0.0),
    ("ScoreLossPerDamageTaken", 0.0),
    ("ScoreLossPerDeath", 0.0),
    ("ScoreLossPerMidairDirected", 0.0),
    ("ScoreLossPerAnyDirected", 0.0),
    ("ScoreLossPerReload", 0.0),
    ("EndChallengeAfterKills", 0.0),
    ("EndChallengeAfterDamage", 0.0),
    ("PlayerMaxLives", 0.0),
    ("MapScale", POSITIVE),
    ("LockedFOVMin", 0.0),
    ("LockedFOVMax", 0.0),
];

/// Every known top-level setting.
static GROUPS: Table<Vec<Group>> =
    Table::new(|| tables::read(include_str!("settings/scenario.json")));

/// Reads the settings of a file.
pub(crate) fn read<'a>(document: &'a Document) -> Settings<'a> {
    Settings::new(
        pairs(&document.top).collect(),
        &GROUPS,
        &Numbers::new(NUMBERS),
    )
}

/// Reads a number that limits something, where 0 means no limit.
pub(crate) fn limit(top: &Settings, key: &str) -> Sourced<Option<f64>> {
    let limit = Some(top.number(key).unwrap_or_default()).filter(|limit| *limit > 0.0);
    top.sourced(limit, &[key])
}
