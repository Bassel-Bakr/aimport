//! Writes what gives points and what multiplies the score.

use crate::common::weapons::first_weapon;
use crate::common::weapons::merged_bullets;
use crate::file::format::StructArray;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::text;
use crate::score::events;
use crate::score::events::EVENT_COUNT;
use crate::score::events::EVENT_GUID;
use crate::score::systems::System;
use contracts::model::Multipliers;
use contracts::model::Points;
use contracts::model::Scenario as Model;
use contracts::model::Sourced;
use contracts::model::profiles::Bot;
use contracts::report::NO_POINTS;
use contracts::report::Report;

/// Reason for points that a miss takes away.
pub(crate) const NO_DEBT: &str = "Aimbeast never lets the score fall below zero";

/// Reason for points with a fraction.
pub(crate) const WHOLE_POINTS: &str =
    "Aimbeast rounds the points for each hit, kill and miss to whole numbers";

/// Factors that can make points whole, smallest first.
const FACTORS: [f64; 4] = [1.0, 10.0, 100.0, 1000.0];

/// Factor that is used if none of those makes all points whole.
const MOST: f64 = 1000.0;

/// Number of the kinds of events that give points.
const GAINS: usize = 3;

/// Reason for points that nothing takes away.
const NO_LOSS: &str = "an Aimbeast scenario cannot take points away for this";

/// What takes points away when a bot hurts the player by its own death.
const BLAST: &str = "POINTS PENALTY event of each bot that dies by itself and hurts the player";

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
    pub(crate) fn new(model: &Model, ends_by_kills: bool, report: &mut Report) -> Self {
        let is_race = is_race(model, ends_by_kills);
        let multipliers = convert_multipliers(&model.multipliers, is_race, report);
        report_missing_rules(model, is_race, report);
        if is_race {
            Self::for_time_left(model, multipliers, report)
        } else {
            Self::for_events(model, multipliers, report)
        }
    }

    /// Scores the time left. As each finished run has the same kills, one point
    /// for a kill makes the time left decide.
    fn for_time_left(model: &Model, multipliers: [&'static str; 2], report: &mut Report) -> Self {
        let is_whole = multipliers == [TIME_LEFT; 2];
        let factor = if is_whole { "" } else { "the root of " };
        let target = format!("ScorePerKill = 1, multiplied by {factor}{TIME_LEFT}");
        let reasons = [
            "this ranks finished runs by the whole seconds left",
            "the score is the root of that in the source, which ranks runs in the same order",
        ];
        let reasons = &reasons[..2 - usize::from(is_whole)];
        report.add_value(&model.points.per_second_left, Some(target), reasons);
        let reason = "Aimbeast cannot take points for misses from the time left";
        report.add_value(&model.losses.per_miss, None, &[reason]);
        Self {
            per_kill: 1.0,
            per_body_hit: 0.0,
            per_headshot: 0.0,
            lost_per_miss: 0.0,
            multipliers,
            system: System::Normal,
            factor: 1.0,
        }
    }

    /// Scores kills, hits and misses.
    fn for_events(model: &Model, multipliers: [&'static str; 2], report: &mut Report) -> Self {
        let points = &model.points;
        let reason = if gives_other_points(points) {
            "Aimbeast cannot add points for the time left to other points"
        } else {
            "Aimbeast can only rank runs by time if they end at a number of kills"
        };
        report.add_value(&points.per_second_left, None, &[reason]);
        let events = event_points(model);
        let system = System::new(model);
        let factor = convert_factor(&events, system, report);
        system.report(model, factor, report);
        let [per_kill, per_body_hit, per_headshot, per_miss, ..] = &events[..] else {
            unreachable!("each scenario has these four")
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
            multipliers,
            system,
            factor,
        }
    }

    /// Builds the score records.
    pub(crate) fn records(&self, model: &Model) -> Vec<NamedValue> {
        let [primary, secondary] = self.multipliers;
        let by_lifetime = model.points.by_lifetime.value;
        vec![
            ("ScoringSystem", text(self.system.name())),
            ("ScorePerKill", Value::Float(self.per_kill as f32)),
            ("DivideByLifetime(ScorePerKill)", Value::Bool(by_lifetime)),
            ("ScorePerBodyHit", Value::Float(self.per_body_hit as f32)),
            ("ScorePerHeadshot", Value::Float(self.per_headshot as f32)),
            ("PrimaryScoreMultiplier", text(primary)),
            ("SecondaryScoreMultiplier", text(secondary)),
        ]
    }

    /// Builds the event records and the version that ends a file. Only a miss
    /// penalty needs an event; the other entries do nothing.
    pub(crate) fn event_records(&self) -> Vec<NamedValue> {
        let penalty = self.lost_per_miss.round() as i32;
        let mut events = vec![events::event("SESSION TIME", 0); EVENT_COUNT];
        events[0] = events::event("ON MISS", penalty);
        let events = StructArray {
            name: "Events".into(),
            array_index: 0,
            struct_name: "Scenario_Event_Entry_Struct".into(),
            guid: EVENT_GUID,
            elements: events,
        };
        vec![
            ("Enable Events?", Value::Bool(penalty > 0)),
            ("Events Amount", Value::Int(1)),
            ("Events", Value::Structs(events)),
            ("Cycle Bot Profiles Only with Events?", Value::Bool(false)),
            ("GameVersion", Value::Float(2.1)),
        ]
    }
}

/// Tells whether only the time left after all kills gives points, if a number of kills ends a run.
fn is_race(model: &Model, ends_by_kills: bool) -> bool {
    let points = &model.points;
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

/// Returns the points for hits on the body and the head, which include the
/// points for the damage of such a hit. If that varies, the new weapon decides.
fn hit_points(model: &Model) -> [Sourced<f64>; 2] {
    let points = &model.points;
    let weapon = first_weapon(model);
    let bullets = weapon.map_or(1.0, merged_bullets);
    let damage = points.hit_damage.or(weapon.map(|weapon| weapon.damage));
    let damage = damage.map_or([1.0; 2], |hit| [hit.body, hit.head]);
    let [body, head] = damage.map(|damage| damage * bullets);
    let caveat = match (points.hit_damage, weapon) {
        (Some(_), _) if bullets == 1.0 => None,
        (Some(_), _) => Some("a hit scores for all bullets of a shot, which are one here"),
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
        if per_damage.value == 0.0 {
            return hit.clone();
        }
        let mut hit = hit.clone().with(per_damage);
        hit.value += per_damage.value * amount;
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
fn report_missing_rules(model: &Model, is_race: bool, report: &mut Report) {
    let points = &model.points;
    for direct in [&points.per_midair_direct, &points.per_any_direct] {
        let reason = "Aimbeast has no extra points for direct hits";
        report.add_value(direct, None, &[reason]);
    }
    let losses = &model.losses;
    let has_blasts = !is_race && blasts(model).next().is_some();
    let target = has_blasts.then(|| BLAST.to_owned());
    let reason = if has_blasts { NO_DEBT } else { NO_LOSS };
    report.add_value(&losses.per_damage_taken, target, &[reason]);
    for loss in [
        &losses.per_death,
        &losses.per_midair_direct_taken,
        &losses.per_any_direct_taken,
        &losses.per_reload,
    ] {
        report.add_value(loss, None, &[NO_LOSS]);
    }
    let multipliers = &model.multipliers;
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

/// Returns the factor of all points for this scoring system, and whether it makes all points whole.
/// A system for the distance decides the factor. Otherwise it is the smallest one that makes the
/// points of events and of each check of the system whole.
fn chosen_factor(all: &[Sourced<f64>], system: System) -> (f64, bool) {
    let mut values = Vec::from_iter(all.iter().map(|points| points.value));
    if let Some(factor) = system.factor() {
        let is_whole = values.iter().all(|value| is_whole(value * factor));
        return (factor, is_whole);
    }
    values.extend(system.checks());
    match whole_factor(&values) {
        Some(factor) => (factor, true),
        None => (MOST, false),
    }
}

/// Chooses the factor of all points for a scoring system and reports it. Without anything that gives
/// points, it reports that instead.
fn convert_factor(all: &[Sourced<f64>], system: System, report: &mut Report) -> f64 {
    let no_events = all[..GAINS].iter().all(|points| points.value == 0.0);
    if no_events && !system.gives_points() {
        report.add(&[], None, &[NO_POINTS]);
    }
    let (factor, exact) = chosen_factor(all, system);
    if factor != 1.0 {
        let sources: Vec<_> = all
            .iter()
            .flat_map(|points| points.sources.clone())
            .collect();
        let target = format!(
            "all points multiplied by {} to make them whole",
            factor as f32
        );
        let reasons: &[_] = if exact { &[] } else { &[WHOLE_POINTS] };
        report.add(&sources, Some(target), reasons);
    }
    factor
}

/// Finds the smallest factor that makes all values whole.
fn whole_factor(values: &[f64]) -> Option<f64> {
    let mut factors = FACTORS.into_iter();
    factors.find(|factor| values.iter().all(|value| is_whole(value * factor)))
}

/// Tells whether a number of points is whole as the file stores it.
fn is_whole(value: f64) -> bool {
    (value as f32).fract() == 0.0
}

/// Returns the points that each kind of event gives or takes away: a kill, a hit on the body, one on
/// the head, a miss, and then for each bot that it dies by itself.
fn event_points(model: &Model) -> Vec<Sourced<f64>> {
    let points = &model.points;
    let per_kill = points.per_kill.clone().with(&points.by_lifetime);
    let [per_body_hit, per_headshot] = hit_points(model);
    let mut all = vec![
        per_kill,
        per_body_hit,
        per_headshot,
        model.losses.per_miss.clone(),
    ];
    all.extend(blasts(model));
    all
}

/// Returns the points that the player loses for each bot that hurts it when it dies by itself.
fn blasts(model: &Model) -> impl Iterator<Item = Sourced<f64>> {
    let kinds = model.bots.value.kinds.iter();
    let bots = kinds.filter_map(|kind| kind.profile.as_ref());
    let blasts = bots.map(|bot| blast(model, &bot.value));
    let lost = &model.losses.per_damage_taken;
    let blasts = blasts.filter(|points| *points > 0.0);
    blasts.map(|points| lost.clone().map(|_| points))
}

/// Returns the points that the player loses when a bot dies by itself. They are lost even if nothing
/// can kill the player.
fn blast(model: &Model, bot: &Bot) -> f64 {
    if bot.is_helper {
        0.0
    } else {
        model.losses.per_damage_taken.value * bot.blast
    }
}

/// Returns the points that a new bot takes away when it dies by itself. Nothing does in a race, which a
/// number of kills ends.
pub(crate) fn penalty(model: &Model, ends_by_kills: bool, bot: &Bot) -> f64 {
    let events = event_points(model);
    let factor = chosen_factor(&events, System::new(model)).0;
    if is_race(model, ends_by_kills) {
        0.0
    } else {
        (blast(model, bot) * factor).round()
    }
}
