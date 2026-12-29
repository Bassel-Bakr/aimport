//! Writes what gives points and what multiplies the score.

use crate::common::weapons::{first_weapon, merged_bullets};
use crate::file::format::{StructArray, Tag, Value};
use crate::file::parts::{NamedValue, number, text};
use crate::score::events;
use crate::score::events::{EVENT_COUNT, EVENT_GUID};
use crate::score::factor::{convert_factor, event_points};
use crate::score::penalties::{BLAST, blasts};
use crate::score::systems::System;
use contracts::report::Report;
use contracts::scenario::{Multipliers, Points, Scenario, Sourced};

/// Reason for points that a miss takes away.
pub(crate) const NO_DEBT: &str = "Aimbeast never lets the score fall below zero";

/// Number of the kinds of events that give points.
pub(crate) const GAINS: usize = 3;

/// Reason for points that nothing takes away.
const NO_LOSS: &str = "an Aimbeast scenario cannot take points away for this";

/// Reason for the points of a hit that several bullets had.
const ALL_HIT: &str = "a hit scores for all bullets of a shot, which are one here";

/// Name of the record with the points that a reload takes away.
const RELOAD: &str = "ScorePenaltyPerWeaponReload";

/// Name of the multiplier for the seconds that are left.
const TIME_LEFT: &str = "TIME REMAINING";

/// Records with the factors of the points for a kill, a hit on the body and a hit
/// on the head.
pub(crate) const SCORE_MULTIPLIERS: [&str; 3] = [
    "KillScoreMultiplier",
    "BodyHitScoreMultiplier",
    "HeadshotScoreMultiplier",
];

/// Points and multipliers as Aimbeast stores them.
pub(crate) struct Score {
    /// Points for a kill.
    per_kill: f64,
    /// Points for a hit on the body.
    per_body_hit: f64,
    /// Points for a hit on the head.
    per_headshot: f64,
    /// Points that a miss takes away.
    lost_per_miss: f64,
    /// Points that a reload takes away.
    lost_per_reload: f64,
    /// Primary and secondary multiplier.
    multipliers: [&'static str; 2],
    /// The scoring system.
    pub(crate) system: System,
    /// Factor of all points of the source.
    pub(crate) factor: f64,
}

impl Score {
    /// Converts the score rules of a scenario that a number of kills may end. The time left can only be
    /// scored by itself.
    pub(crate) fn new(scenario: &Scenario, ends_by_kills: bool, report: &mut Report) -> Self {
        let is_race = is_race(scenario, ends_by_kills);
        let multipliers = convert_multipliers(&scenario.multipliers, is_race, report);
        report_missing_rules(scenario, is_race, report);
        if is_race {
            Self::for_time_left(scenario, multipliers, report)
        } else {
            Self::for_events(scenario, multipliers, report)
        }
    }

    /// Scores the time left. As each finished run has the same kills, one point
    /// for a kill makes the time left decide.
    fn for_time_left(
        scenario: &Scenario,
        multipliers: [&'static str; 2],
        report: &mut Report,
    ) -> Self {
        let is_whole = multipliers == [TIME_LEFT; 2];
        let factor = if is_whole { "" } else { "the root of " };
        let target = format!("ScorePerKill = 1, multiplied by {factor}{TIME_LEFT}");
        let reasons = [
            "this ranks finished runs by the whole seconds left",
            "the score is the root of that in the source, which ranks runs in the same order",
        ];
        let reasons = &reasons[..2 - usize::from(is_whole)];
        report.add_value(&scenario.points.per_second_left, Some(target), reasons);
        let losses = &scenario.losses;
        for (loss, reason) in [
            (
                &losses.per_miss,
                "Aimbeast cannot take points for misses from the time left",
            ),
            (
                &losses.per_reload,
                "Aimbeast cannot take points for reloads from the time left",
            ),
        ] {
            report.add_value(loss, None, &[reason]);
        }
        Self {
            per_kill: 1.0,
            per_body_hit: 0.0,
            per_headshot: 0.0,
            lost_per_miss: 0.0,
            lost_per_reload: 0.0,
            multipliers,
            system: System::Normal,
            factor: 1.0,
        }
    }

    /// Scores kills, hits and misses.
    fn for_events(
        scenario: &Scenario,
        multipliers: [&'static str; 2],
        report: &mut Report,
    ) -> Self {
        let points = &scenario.points;
        let reason = if gives_other_points(points) {
            "Aimbeast cannot add points for the time left to other points"
        } else {
            "Aimbeast can only rank runs by time if they end at a number of kills"
        };
        report.add_value(&points.per_second_left, None, &[reason]);
        let events = event_points(scenario);
        let system = System::new(scenario);
        let factor = convert_factor(&events, system, &scenario.multipliers, report);
        system.report(scenario, factor, report);
        let [
            per_kill,
            per_body_hit,
            per_headshot,
            per_miss,
            per_reload,
            ..,
        ] = &events[..]
        else {
            unreachable!("each scenario has these five")
        };
        let mut scale = |name: &str, points: &Sourced<f64>, reasons: &[&'static str]| {
            let scaled = points.value * factor;
            let target = format!("{name} = {}", scaled as f32);
            report.add_value(points, Some(target), reasons);
            scaled
        };
        Self {
            per_kill: scale("ScorePerKill", per_kill, &[]),
            per_body_hit: scale("ScorePerBodyHit", per_body_hit, &[]),
            per_headshot: scale("ScorePerHeadshot", per_headshot, &[]),
            lost_per_miss: scale("POINTS PENALTY event for each miss", per_miss, &[NO_DEBT]),
            lost_per_reload: scale(RELOAD, per_reload, &[NO_DEBT]),
            multipliers,
            system,
            factor,
        }
    }

    /// Builds the score records. Only a scenario that takes points for reloads has the record for it,
    /// which older versions of the game do not know.
    pub(crate) fn records(&self, scenario: &Scenario) -> Vec<NamedValue> {
        let [primary, secondary] = self.multipliers;
        let by_lifetime = scenario.points.by_lifetime.value;
        let mut records = vec![
            ("ScoringSystem", text(self.system.name())),
            ("ScorePerKill", Value::Float(self.per_kill as f32)),
            ("DivideByLifetime(ScorePerKill)", Value::Bool(by_lifetime)),
            ("ScorePerBodyHit", Value::Float(self.per_body_hit as f32)),
            ("ScorePerHeadshot", Value::Float(self.per_headshot as f32)),
            ("PrimaryScoreMultiplier", text(primary)),
            ("SecondaryScoreMultiplier", text(secondary)),
        ];
        let penalty = self.lost_per_reload.round();
        records.extend((penalty > 0.0).then(|| (RELOAD, number(penalty))));
        records
    }

    /// Builds the event records and the version that ends a file. Only a miss
    /// penalty needs an event. More of them can come after that; the other entries do nothing.
    pub(crate) fn event_records(&self, more: Vec<Vec<Tag>>) -> Vec<NamedValue> {
        let penalty = self.lost_per_miss.round() as i32;
        let mut events = vec![events::event("SESSION TIME", 0); EVENT_COUNT];
        events[0] = events::event("ON MISS", penalty);
        let count = more.len() as i32;
        for (event, new) in events.iter_mut().skip(1).zip(more) {
            *event = new;
        }
        let events = StructArray {
            name: "Events".into(),
            array_index: 0,
            struct_name: "Scenario_Event_Entry_Struct".into(),
            guid: EVENT_GUID,
            elements: events,
        };
        vec![
            ("Enable Events?", Value::Bool(penalty > 0 || count > 0)),
            ("Events Amount", Value::Int(1 + count)),
            ("Events", Value::Structs(events)),
            ("Cycle Bot Profiles Only with Events?", Value::Bool(false)),
            ("GameVersion", Value::Float(2.1)),
        ]
    }
}

/// Tells whether only the time left after all kills gives points, if a number of kills ends a run.
pub(crate) fn is_race(scenario: &Scenario, ends_by_kills: bool) -> bool {
    let points = &scenario.points;
    points.per_second_left.value > 0.0 && ends_by_kills && !gives_other_points(points)
}

/// Tells whether anything but the time left gives points.
fn gives_other_points(points: &Points) -> bool {
    let others = [
        &points.per_kill,
        &points.per_body_hit,
        &points.per_headshot,
        &points.per_damage,
        &points.per_midair_direct,
        &points.per_any_direct,
    ];
    let extra = points.per_distance.value > 0.0 || points.strafes.is_some();
    points.others || extra || others.iter().any(|points| points.value > 0.0)
}

/// Returns the points that a shot gives or takes if each of its bullets did that before, and says so.
pub(crate) fn for_all_bullets(
    points: &Sourced<f64>,
    bullets: f64,
    caveat: &'static str,
) -> Sourced<f64> {
    let mut points = points.clone();
    if points.value == 0.0 || bullets == 1.0 {
        return points;
    }
    points.value *= bullets;
    points.caveat(caveat)
}

/// Returns the points for hits on the body and the head, which include the
/// points for the damage of such a hit. If that varies, the new weapon decides.
pub(crate) fn hit_points(scenario: &Scenario) -> [Sourced<f64>; 2] {
    let points = &scenario.points;
    let weapon = first_weapon(scenario);
    let bullets = weapon.map_or(1.0, merged_bullets);
    let damage = points.hit_damage.or(weapon.map(|weapon| weapon.damage));
    let damage = damage.map_or([1.0; 2], |hit| [hit.body, hit.head]);
    let [body, head] = damage.map(|damage| damage * bullets);
    let caveat = match (points.hit_damage, weapon) {
        (Some(_), _) if bullets == 1.0 => None,
        (Some(_), _) => Some(ALL_HIT),
        (None, Some(_)) => Some(
            "the player's hits do not all do one known damage, so each scores like a close one of \
             the first weapon",
        ),
        (None, None) => {
            Some("the player's hits do not all do one known damage, so each hit counts as 1 damage")
        }
    };
    let add_damage = |hit: &Sourced<f64>, amount: f64| {
        let per_damage = &points.per_damage;
        let hit = for_all_bullets(hit, bullets, ALL_HIT);
        if per_damage.value == 0.0 {
            return hit;
        }
        let mut hit = hit.with(per_damage);
        hit.value += per_damage.value * amount;
        let caveat = caveat.filter(|caveat| !hit.caveats.contains(caveat));
        hit = caveat.into_iter().fold(hit, Sourced::caveat);
        if points.capped_damage.value {
            let caveat = "the hit that kills scores in full, not only for the health that was left";
            hit = hit.with(&points.capped_damage).caveat(caveat);
        }
        hit
    };
    [
        add_damage(&points.per_body_hit, body),
        add_damage(&points.per_headshot, head),
    ]
}

/// Reports score rules that Aimbeast has nothing for, for a scenario that may only score the time left.
fn report_missing_rules(scenario: &Scenario, is_race: bool, report: &mut Report) {
    let points = &scenario.points;
    for direct in [&points.per_midair_direct, &points.per_any_direct] {
        let reason = "Aimbeast has no extra points for direct hits";
        report.add_value(direct, None, &[reason]);
    }
    let losses = &scenario.losses;
    let has_blasts = !is_race && blasts(scenario).next().is_some();
    let target = has_blasts.then(|| BLAST.to_owned());
    let reason = if has_blasts { NO_DEBT } else { NO_LOSS };
    report.add_value(&losses.per_damage_taken, target, &[reason]);
    for loss in [&losses.per_death, &losses.per_any_direct_taken] {
        report.add_value(loss, None, &[NO_LOSS]);
    }
    let multipliers = &scenario.multipliers;
    for missing in [&multipliers.damage_efficiency, &multipliers.kill_efficiency] {
        report.add_value(missing, None, &["Aimbeast has no such score multiplier"]);
    }
}

/// Fills the two multiplier slots. The score only has the square root of each, so a whole power
/// needs both (docs/porting-followup.md, C-028). In a race, each finished run has the same kills,
/// so the root of everything ranks them in the same order, and one slot for the time left is
/// enough. It also gets the other one if nothing else needs that.
fn convert_multipliers(
    multipliers: &Multipliers,
    is_race: bool,
    report: &mut Report,
) -> [&'static str; 2] {
    let (mut names, per_power, rest) = if is_race {
        (vec![TIME_LEFT], 1.0, TIME_LEFT)
    } else {
        (Vec::new(), 2.0, "NONE")
    };
    for (multiplier, name) in [
        (&multipliers.accuracy, "ACCURACY"),
        (&multipliers.critical_rate, "CRITICAL RATE"),
        (&multipliers.damage_done, "DAMAGE DONE"),
        (&multipliers.kills_per_death, "KILLS/DEATHS"),
        (&multipliers.time_left, TIME_LEFT),
    ] {
        let needed = per_power * multiplier.value;
        let slots = (needed.ceil() as usize).min(2 - names.len());
        let target = match slots {
            0 => None,
            1 => Some(format!("score multiplied by the root of {name}")),
            _ => Some(format!("score multiplied by {name}")),
        };
        let reasons: &[_] = if needed > slots as f64 {
            &["Aimbeast only has two multipliers, and each multiplies by a square root"]
        } else if needed < slots as f64 {
            &["it counts more against the time left than in the source"]
        } else {
            &[]
        };
        names.extend(vec![name; slots]);
        report.add_value(multiplier, target, reasons);
    }
    names.resize(2, rest);
    [names[0], names[1]]
}
