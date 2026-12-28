//! Writes the rules of the score.

#[cfg(test)]
mod tests;

use crate::file::header::Header;
use crate::file::text::format_number;
use crate::score::headshots::Split;
use contracts::report::{NO_POINTS, SCORE};
use contracts::scenario::profiles::Character;
use contracts::scenario::{Losses, Multipliers, Points, Scenario, Sourced};

/// Reason for points for headshots that do not fit their damage.
const SAME_POINTS: &str = "KovaaKs only gives headshots other points together with other damage, which does not fit \
                           here, so headshots count as body hits";

/// Reason for points that hits on the player in the air take away.
const OWN_HITS: &str = "KovaaKs only takes such points away for hits by the player";

/// Writes what gives points, takes them away and multiplies them, for some bots and what tells headshots
/// from other hits on them.
pub(crate) fn write(
    header: &mut Header,
    scenario: &Scenario,
    bots: &[Character],
    split: Option<Split>,
) {
    let points = &scenario.points;
    let [hit, per_damage] = hits(header, points, bots, split);
    let over_damage = !points.capped_damage.value;
    let text = over_damage.to_string();
    header.convert(&points.capped_damage, "EnableOverDamage", text, &[]);
    header.convert_number(&points.per_midair_direct, "ScorePerMidairDirect");
    header.convert_number(&points.per_any_direct, "ScorePerAnyDirect");
    distance(header, points);
    strafes(header, points);
    losses(header, &scenario.losses);
    multipliers(header, &scenario.multipliers);
    let others = [
        hit,
        per_damage,
        points.per_midair_direct.value,
        points.per_any_direct.value,
        points.per_second_left.value,
        points.per_distance.value,
    ];
    let only_kills = others.iter().all(|points| *points == 0.0) && points.strafes.is_none();
    if only_kills
        && !points.others
        && points.per_kill.value > 0.0
        && !points.by_lifetime.value
        && scenario.kill_limit.value.is_some()
        && scenario.multipliers.time_left.value > 0.0
    {
        race(header, scenario);
    } else {
        kills(header, scenario);
    }
    if only_kills && points.per_kill.value == 0.0 {
        header.report.add(&[SCORE.to_owned()], None, &[NO_POINTS]);
    }
}

/// Writes the points for hits and for their damage, and returns them. KovaaKs gives the same
/// points for a hit wherever it lands, but the damage can differ.
fn hits(
    header: &mut Header,
    points: &Points,
    bots: &[Character],
    split: Option<Split>,
) -> [f64; 2] {
    let mut heads = bots.iter().map(|bot| bot.hitbox.head.is_some());
    let (body, head) = (&points.per_body_hit, &points.per_headshot);
    let both = body.clone().with(head).with(&points.only_headshots);
    let (hit, reasons): (_, &[_]) = if points.only_headshots.value {
        if heads.all(|has_head| has_head) {
            (head.value, &[])
        } else {
            let reason = "only headshots count, but some bots have no head, so all hits on \
                          them count";
            (head.value, &[reason])
        }
    } else if let Some(split) = split {
        (split.per_hit, &[])
    } else if body.value != head.value && heads.any(|has_head| has_head) {
        (body.value, &[SAME_POINTS])
    } else {
        (body.value, &[])
    };
    header.convert(&both, "ScorePerHit", format_number(hit), reasons);
    let Some(split) = split else {
        header.convert_number(&points.per_damage, "ScorePerDamage");
        return [hit, points.per_damage.value];
    };
    let text = format_number(split.per_damage);
    header.convert(&both, "ScorePerDamage", text, &[]);
    [hit, split.per_damage]
}

/// Writes the points for the distance and their limit.
fn distance(header: &mut Header, points: &Points) {
    header.convert_number(&points.per_distance, "ScorePerDistance");
    header.convert_limit(&points.most_for_distance, "MaxDistanceTraveledScore");
}

/// Writes the points for strafes.
fn strafes(header: &mut Header, points: &Points) {
    let Some(strafes) = &points.strafes else {
        return;
    };
    let value = &strafes.value;
    let mut pairs = vec![
        ("MBSEnable".to_owned(), true.to_string()),
        ("MBSFBInstead".to_owned(), value.ahead.to_string()),
        (
            "MBSRequireEnemyAlive".to_owned(),
            value.needs_bot.to_string(),
        ),
        (
            "MaxMBSScore".to_owned(),
            format_number(value.most.unwrap_or_default()),
        ),
    ];
    for (number, tier) in (1..).zip(value.tiers) {
        pairs.push((format!("MBSTime{number}"), format_number(tier.end)));
        pairs.push((format!("MBSTime{number}Mult"), format_number(tier.factor)));
    }
    let shown = Vec::from_iter(pairs.iter().map(|(key, text)| format!("{key} = {text}")));
    header
        .report
        .add_value(strafes, Some(shown.join(", ")), &[]);
    for (key, text) in pairs {
        header.set(&key, text);
    }
}

/// Writes the score of a run that is multiplied by the time left. As each
/// finished run has the same kills, points for the time left rank them in
/// the same order.
fn race(header: &mut Header, scenario: &Scenario) {
    let time = &scenario.multipliers.time_left;
    let score = time.clone().with(&scenario.points.per_kill);
    let reason = "KovaaKs cannot multiply by the time left, but points for it rank finished runs \
                  in the same order";
    header.convert(&score, "ScorePerTime", format_number(1.0), &[reason]);
    let reason = "KovaaKs cannot weigh misses against the time left like this, so they cost \
                  nothing";
    header.leave_out(&scenario.losses.per_miss, &[reason]);
}

/// Writes the points for kills, for the time left and for misses.
fn kills(header: &mut Header, scenario: &Scenario) {
    let points = &scenario.points;
    let kill = points.per_kill.clone().with(&points.by_lifetime);
    let text = format_number(kill.value);
    let reasons: &[_] = if points.by_lifetime.value {
        &["KovaaKs cannot divide the points for a kill by the lifetime of the bot"]
    } else {
        &[]
    };
    header.convert(&kill, "ScorePerKill", text, reasons);
    let per_game_second = points.per_second_left.value / scenario.time_scale.value;
    let text = format_number(per_game_second);
    header.convert(&points.per_second_left, "ScorePerTime", text, &[]);
    header.convert_number(&scenario.losses.per_miss, "ScoreLossPerMiss");
    let reason = "KovaaKs can add points for the time left, but not multiply by it";
    header.leave_out(&scenario.multipliers.time_left, &[reason]);
}

/// Writes what takes points away, except for misses.
fn losses(header: &mut Header, losses: &Losses) {
    header.convert_number(&losses.per_damage_taken, "ScoreLossPerDamageTaken");
    header.convert_number(&losses.per_death, "ScoreLossPerDeath");
    header.leave_out(&losses.per_midair_direct_taken, &[OWN_HITS]);
    header.convert_number(&losses.per_any_direct_taken, "ScoreLossPerAnyDirected");
    header.convert_number(&losses.per_reload, "ScoreLossPerReload");
}

/// Writes what the score is multiplied by, except for the time left.
fn multipliers(header: &mut Header, multipliers: &Multipliers) {
    let root = Some("MultSqrtAcc");
    multiplier(header, &multipliers.accuracy, "ScoreMultAccuracy", root);
    let root = Some("MultSqrtDamageEff");
    let damage = &multipliers.damage_efficiency;
    multiplier(header, damage, "ScoreMultDamageEfficiency", root);
    let kills = &multipliers.kill_efficiency;
    multiplier(header, kills, "ScoreMultKillEfficiency", None);
    for missing in [
        &multipliers.critical_rate,
        &multipliers.damage_done,
        &multipliers.kills_per_death,
    ] {
        header.leave_out(missing, &["KovaaKs has no such score multiplier"]);
    }
}

/// Writes a multiplier as its switch and the setting that takes its square
/// root, if there is one.
fn multiplier(header: &mut Header, power: &Sourced<f64>, switch: &str, root: Option<&str>) {
    let is_root = power.value < 1.0;
    let reasons: &[_] = if power.value > 1.0 {
        &["KovaaKs multiplies by this once, and the source does it twice"]
    } else {
        &[]
    };
    let text = (power.value > 0.0).to_string();
    match root.filter(|_| is_root && power.value > 0.0) {
        Some(root) => {
            let target = format!("{switch} = {text}, {root} = true");
            header.report.add_value(power, Some(target), reasons);
            header.set(switch, text);
            header.set(root, true.to_string());
        }
        None => header.convert(power, switch, text, reasons),
    }
}
