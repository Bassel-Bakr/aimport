//! Reads the rules of the score (docs/kovaaks-decompiled.md, section 8). KovaaKs counts the time left
//! in game seconds, of which `Timescale` pass in a real second.

use crate::file::header::limit;
use contracts::scenario::{HitDamage, Losses, Multipliers, Points, Sourced, Strafes, Tier};
use support::settings::Settings;

/// Setting for the time after a kill in which misses do not count.
const FORGIVEN: &str = "OvershotProtectionTimer";

/// Reason for the misses that KovaaKs does not count.
const ALL_COUNT: &str = "KovaaKs does not count the misses of an automatic weapon right after a kill, and here they count";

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
        per_midair_direct: per_midair_direct(top),
        per_any_direct: top.sourced_number("ScorePerAnyDirect"),
        per_second_left: per_second_left(top),
        per_distance: top.sourced_number("ScorePerDistance"),
        most_for_distance: most_for_distance(top),
        strafes: strafes(top),
        ..Points::default()
    }
}

/// Reads the points for a direct hit in the air. The game takes the loss away for the same hits
/// (docs/kovaaks-decompiled.md, section 8).
fn per_midair_direct(top: &Settings) -> Sourced<f64> {
    let loss = top.sourced_number("ScoreLossPerMidairDirected");
    let mut points = top.sourced_number("ScorePerMidairDirect").with(&loss);
    points.value -= loss.value;
    points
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

/// Adds that the game may forgive misses to what depends on them, if they change the score.
fn missed(top: &Settings, value: Sourced<f64>, forgives: bool) -> Sourced<f64> {
    if value.value == 0.0 {
        return value;
    }
    let value = value.with(&top.sourced((), &[FORGIVEN]));
    if forgives {
        value.caveat(ALL_COUNT)
    } else {
        value
    }
}

/// Reads what takes points away. The game may forgive misses right after a kill.
pub(crate) fn losses(top: &Settings, forgives: bool) -> Losses {
    Losses {
        per_miss: missed(top, top.sourced_number("ScoreLossPerMiss"), forgives),
        per_damage_taken: top.sourced_number("ScoreLossPerDamageTaken"),
        per_death: top.sourced_number("ScoreLossPerDeath"),
        per_midair_direct_taken: Sourced::default(),
        per_any_direct_taken: top.sourced_number("ScoreLossPerAnyDirected"),
        per_reload: top.sourced_number("ScoreLossPerReload"),
        stops_at_zero: false,
    }
}

/// Reads what the score is multiplied by. The game may forgive misses right after a kill.
pub(crate) fn multipliers(top: &Settings, forgives: bool) -> Multipliers {
    let kills = "ScoreMultKillEfficiency";
    let accuracy = multiplier(top, "ScoreMultAccuracy", "MultSqrtAcc");
    Multipliers {
        accuracy: missed(top, accuracy, forgives),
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
