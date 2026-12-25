//! Reads the rules of the score (docs/kovaaks-decompiled.md, section 8). KovaaKs counts the time left
//! in game seconds, of which `Timescale` pass in a real second.

use crate::file::header::limit;
use contracts::scenario::{HitDamage, Losses, Multipliers, Points, Sourced, Strafes, Tier};
use support::settings::Settings;

/// Settings of the points for strafes.
const STRAFES: [&str; 10] = [
    "MBSEnable",
    "MBSTime1",
    "MBSTime2",
    "MBSTime3",
    "MBSTime1Mult",
    "MBSTime2Mult",
    "MBSTime3Mult",
    "MBSFBInstead",
    "MBSRequireEnemyAlive",
    "MaxMBSScore",
];

/// Reads what gives points, where the player's hits do this damage if it is always the same.
pub(crate) fn points(top: &Settings, hit_damage: Option<HitDamage>) -> Points {
    let per_hit = top.sourced_number("ScorePerHit");
    let capped = !top.flag("EnableOverDamage");
    Points {
        per_kill: top.sourced_number("ScorePerKill"),
        per_body_hit: per_hit.clone(),
        per_headshot: per_hit,
        per_damage: top.sourced_number("ScorePerDamage"),
        capped_damage: top.sourced(capped, &["EnableOverDamage"]),
        hit_damage,
        per_midair_direct: top.sourced_number("ScorePerMidairDirect"),
        per_any_direct: top.sourced_number("ScorePerAnyDirect"),
        per_second_left: per_second_left(top),
        per_distance: top.sourced_number("ScorePerDistance"),
        most_for_distance: most_for_distance(top),
        strafes: strafes(top),
        ..Points::default()
    }
}

/// Reads the points for the time left.
fn per_second_left(top: &Settings) -> Sourced<f64> {
    let mut points = top.sourced_number("ScorePerTime");
    points.value *= top.number("Timescale").unwrap_or_default();
    points
}

/// Reads the limit of the points for the distance, which only counts if the distance gives
/// points.
fn most_for_distance(top: &Settings) -> Sourced<Option<f64>> {
    if top.number("ScorePerDistance").unwrap_or_default() > 0.0 {
        limit(top, "MaxDistanceTraveledScore")
    } else {
        Sourced::default()
    }
}

/// Reads the points for strafes, if they are on. A limit of 0 means none.
fn strafes(top: &Settings) -> Option<Sourced<Strafes>> {
    let number = |key: &str| top.number(key).unwrap_or_default();
    if !top.flag("MBSEnable") {
        return None;
    }
    let tier = |index: usize| Tier {
        end: number(&format!("MBSTime{index}")),
        factor: number(&format!("MBSTime{index}Mult")),
    };
    let strafes = Strafes {
        tiers: [1, 2, 3].map(tier),
        ahead: top.flag("MBSFBInstead"),
        needs_bot: top.flag("MBSRequireEnemyAlive"),
        most: Some(number("MaxMBSScore")).filter(|most| *most > 0.0),
    };
    Some(top.sourced(strafes, &STRAFES))
}

/// Reads what takes points away.
pub(crate) fn losses(top: &Settings) -> Losses {
    Losses {
        per_miss: top.sourced_number("ScoreLossPerMiss"),
        per_damage_taken: top.sourced_number("ScoreLossPerDamageTaken"),
        per_death: top.sourced_number("ScoreLossPerDeath"),
        per_midair_direct_taken: top.sourced_number("ScoreLossPerMidairDirected"),
        per_any_direct_taken: top.sourced_number("ScoreLossPerAnyDirected"),
        per_reload: top.sourced_number("ScoreLossPerReload"),
        stops_at_zero: false,
    }
}

/// Reads what the score is multiplied by.
pub(crate) fn multipliers(top: &Settings) -> Multipliers {
    let kills = "ScoreMultKillEfficiency";
    Multipliers {
        accuracy: multiplier(top, "ScoreMultAccuracy", "MultSqrtAcc"),
        damage_efficiency: multiplier(top, "ScoreMultDamageEfficiency", "MultSqrtDamageEff"),
        kill_efficiency: top.sourced(f64::from(top.flag(kills)), &[kills]),
        ..Multipliers::default()
    }
}

/// Reads the power of a multiplier from its switch and from the setting
/// that takes its square root, which only matters while it is on.
fn multiplier(top: &Settings, switch: &str, root: &str) -> Sourced<f64> {
    match [switch, root].map(|key| top.flag(key)) {
        [false, _] => top.sourced(0.0, &[switch]),
        [true, false] => top.sourced(1.0, &[switch]),
        [true, true] => top.sourced(0.5, &[switch, root]),
    }
}
