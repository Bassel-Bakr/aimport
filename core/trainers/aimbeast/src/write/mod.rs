//! Writes the shared model as an Aimbeast scenario, and reports what each value
//! became.
//!
//! The records are those of the newest known files, in their order
//! (docs/aimbeast-scen-format.md, section 7). Records that no rule sets have a
//! value that real files use or that turns the feature off.

pub(crate) mod bots;
pub(crate) mod movement;
pub(crate) mod player;

use crate::common::bodies::is_still;
use crate::common::weapons::first_weapon;
use crate::common::weapons::merged_bullets;
use crate::file::format::FString;
use crate::file::format::StructArray;
use crate::file::format::Tag;
use crate::file::format::TagValue;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::Parts;
use crate::file::parts::encode;
use crate::file::parts::number;
use crate::file::parts::scenario_text;
use crate::file::parts::text;
use crate::file::schema::SCENARIO;
use crate::map::write as map;
use crate::map::write::Blocked;
use crate::map::write::MARKER;
use crate::path::hops;
use crate::path::write as tracks;
use crate::score::systems::System;
use crate::spawn::waves;
use crate::write::bots::NewBots;
use contracts::Effort;
use contracts::NewScenario;
use contracts::model::Multipliers;
use contracts::model::Points;
use contracts::model::Scenario as Model;
use contracts::model::Sourced;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Range;
use contracts::report::NO_POINTS;
use contracts::report::Report;
use std::error::Error;

/// Seconds in an hour, which Aimbeast does not count in a time limit.
pub(crate) const HOUR: f64 = 3600.0;

/// Reason for a time limit with a fraction.
pub(crate) const WHOLE_SECONDS: &str = "Aimbeast only counts whole seconds";

/// Reason for a time limit of an hour or more.
pub(crate) const NO_HOURS: &str =
    "Aimbeast leaves whole hours out of a time limit, so its runs end too early";

/// Reason for points with a fraction.
pub(crate) const WHOLE_POINTS: &str =
    "Aimbeast rounds the points for each hit, kill and miss to whole numbers";

/// Reason for points that a miss takes away.
pub(crate) const NO_DEBT: &str = "Aimbeast never lets the score fall below zero";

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

/// Distance from a whole second up to which a time limit only has a fraction
/// because numbers are rounded. The game keeps about six digits.
const ROUNDING_ERROR: f64 = 0.001;

/// Reason for a kill limit that stands for the lives of the bots.
const BOT_LIVES: &str = "each kill takes one of the bots' lives, so this many kills end a run, but \
                         in Aimbeast all bots come back until then";

/// Number of event entries in every known file.
const EVENT_COUNT: usize = 10;

/// Name of the multiplier for the seconds that are left.
const TIME_LEFT: &str = "TIME REMAINING";

/// Number of effects of each event in every known file.
const EFFECT_COUNT: usize = 4;

/// Identifier of the event struct.
const EVENT_GUID: [u8; 16] = 0xb049_fbc3_65b9_9c49_9a85_d08f_e83e_1915_u128.to_be_bytes();

/// Identifier of the effect struct.
const EFFECT_GUID: [u8; 16] = 0x0afd_4a4e_913b_0c4a_a494_5a3b_d8a4_3a8b_u128.to_be_bytes();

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
        session_records(model, &character, bots.only_headshots, &map.name, report),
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
    report_value(report, &model.character, target, reasons);
    Ok(name)
}

/// Reports a value that became something in Aimbeast.
fn report_value<T>(
    report: &mut Report,
    value: &Sourced<T>,
    target: String,
    reasons: &[&'static str],
) {
    report.add_value(value, Some(target), reasons);
}

/// Returns the time limit. One that is nearly whole becomes whole, because the
/// game cuts off the fraction.
fn time_limit(model: &Model) -> f32 {
    let limit = model.time_limit.value.min(f64::from(f32::MAX));
    let whole = limit.round();
    let is_whole = (limit - whole).abs() < ROUNDING_ERROR;
    (if is_whole { whole } else { limit }) as f32
}

/// Returns the number of kills that ends a run, also if that is because no bot
/// has a life left then.
fn kill_limit(model: &Model) -> Sourced<Option<f64>> {
    let mut limit = model.kill_limit.clone();
    if let Some(lives) = model.total_bot_lives() {
        let kills = limit.value.map_or(lives, |kills| kills.min(lives));
        limit.value = Some(kills);
        limit = limit.with(&model.bot_lives).caveat(BOT_LIVES);
    }
    limit
}

/// Tells whether a number of kills ends a run.
pub(crate) fn ends_by_kills(model: &Model) -> bool {
    kill_limit(model).value.is_some()
}

/// Builds the records about the session, the character and the map. Hits on the body do nothing if the
/// scenario or all bots say so.
fn session_records(
    model: &Model,
    character: &str,
    only_heads: bool,
    map: &str,
    report: &mut Report,
) -> Vec<NamedValue> {
    let time_limit = time_limit(model);
    let time_scale = model.time_scale.value as f32;
    report_time_limit(model, time_limit, report);
    let target = format!("TimeScale = {time_scale}");
    report_value(report, &model.time_scale, target, &[]);
    let kill_limit = report_kill_limit(model, report);
    let headshots = &model.points.only_headshots;
    let only_headshots = headshots.value || only_heads;
    let target = format!("OnlyHeadshot? = {only_headshots}");
    report.add_value(headshots, Some(target), &[]);
    let reason = "Aimbeast names a scenario after its file";
    report.add_value(&model.name, None, &[reason]);
    vec![
        ("ScenarioType", text("CLICKING")),
        ("Difficulty", text("MEDIUM")),
        ("CharacterProfile", scenario_text(character)),
        ("TimeScale", Value::Float(time_scale)),
        ("GravityMultiplier", Value::Float(1.0)),
        ("OnlyHeadshot?", Value::Bool(only_headshots)),
        ("InfiniteTime?", Value::Bool(model.infinite_time.value)),
        ("TimeLimit", Value::Float(time_limit)),
        ("KillLimit?", Value::Bool(kill_limit.is_some())),
        ("KillLimit", Value::Float(kill_limit.unwrap_or(50.0))),
        ("Map", scenario_text(map)),
        ("MapScale", Value::Float(1.0)),
    ]
}

/// Reports the time limit that is written, or that there is none.
fn report_time_limit(model: &Model, limit: f32, report: &mut Report) {
    if model.infinite_time.value {
        let target = "InfiniteTime? = true".to_owned();
        report_value(report, &model.infinite_time, target, &[]);
    } else {
        let mut reasons = Vec::new();
        if limit.fract() != 0.0 {
            reasons.push(WHOLE_SECONDS);
        }
        if f64::from(limit) >= HOUR {
            reasons.push(NO_HOURS);
        }
        let target = format!("TimeLimit = {limit}");
        report_value(report, &model.time_limit, target, &reasons);
    }
}

/// Reports what a limit of the kills or of the bots' lives became, and returns
/// the number of kills that is written.
fn report_kill_limit(model: &Model, report: &mut Report) -> Option<f32> {
    let limit = kill_limit(model);
    let kills = limit.value.map(|kills| kills.ceil() as f32);
    let target = kills.map(|kills| format!("KillLimit = {kills}"));
    report.add_value(&limit, target, &[]);
    if model.total_bot_lives().is_none() {
        let reason = "Aimbeast cannot limit the lives of bots";
        report.add_value(&model.bot_lives, None, &[reason]);
    }
    kills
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

/// Points and multipliers as Aimbeast stores them.
struct Score {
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
    system: System,
    /// Factor of all points of the source.
    factor: f64,
}

impl Score {
    /// Converts the score rules of a scenario that a number of kills may end. The time left can only be
    /// scored by itself.
    fn new(model: &Model, ends_by_kills: bool, report: &mut Report) -> Self {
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
        report_value(report, &model.points.per_second_left, target, reasons);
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
            report_value(report, points, target, reasons);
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
    fn records(&self, model: &Model) -> Vec<NamedValue> {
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
    fn event_records(&self) -> Vec<NamedValue> {
        let penalty = self.lost_per_miss.round() as i32;
        let mut events = vec![event("SESSION TIME", 0); EVENT_COUNT];
        events[0] = event("ON MISS", penalty);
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

/// Builds the records about the player, who may be unable to move, and about the
/// limits of the horizontal field of view.
fn player_records(model: &Model, report: &mut Report) -> Vec<NamedValue> {
    let player = model.player.as_ref();
    let limits = &model.field_of_view;
    let Range { min, max } = limits.value.unwrap_or(Range::new(90.0, 120.0));
    let target = format!("FixedHFOVRange? = true, HFOVRangeMin = {min}, HFOVRangeMax = {max}");
    report.add_value(limits, limits.value.map(|_| target), &[]);
    let is_still = player.is_some_and(|player| is_still(&player.value));
    vec![
        ("DisablePlayerMovement?", Value::Bool(is_still)),
        ("DisableThirdPerson?", Value::Bool(true)),
        ("RandomizeInitialPlayerSpawnPoint", Value::Bool(false)),
        ("FixedHFOVRange?", Value::Bool(limits.value.is_some())),
        ("HFOVRangeMin", number(min)),
        ("HFOVRangeMax", number(max)),
    ]
}

/// Builds the records that can end a run, except for the limits of the time and
/// kills, the spawn group of each bot, and the limit of the points for the distance.
fn end_records(
    model: &Model,
    groups: &[i32],
    distance_limit: f64,
    report: &mut Report,
) -> Vec<NamedValue> {
    let misses = &model.miss_limit;
    let target = misses
        .value
        .map(|count| format!("EndGameOnMissCount = {count}"));
    report.add_value(misses, target, &[]);
    let reason = "Aimbeast cannot end a run after an amount of damage";
    report.add_value(&model.damage_limit, None, &[reason]);
    let reason = "an Aimbeast scenario cannot add time for a kill";
    report.add_value(&model.time_per_kill, None, &[reason]);
    let on_death = convert_player_lives(&model.player_lives, report);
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
        report_value(report, lives, format!("OnPlayerDeath = {action}"), &[]);
        action
    } else {
        let reason = "Aimbeast can only end a run at the first death of the player";
        report.add_value(lives, None, &[reason]);
        "RESPAWN"
    }
}

/// Builds a struct field.
fn tag(name: &'static str, value: TagValue) -> Tag {
    Tag {
        name: name.into(),
        array_index: 0,
        value,
    }
}

/// Builds an event that takes points away when it is triggered.
fn event(trigger: &'static str, penalty: i32) -> Vec<Tag> {
    let name = "EventsTriggered_28_DCCD4E0D455ADCBC8C04BCB937CC5FB6";
    let effects = StructArray {
        name: name.into(),
        array_index: 0,
        struct_name: "Scenario_Event_Triggered_Entry_Struct".into(),
        guid: EFFECT_GUID,
        elements: vec![effect(penalty); EFFECT_COUNT],
    };
    vec![
        tag(
            "EventTrigger_2_CFB4E83F4238F45D2B3489900F11D83E",
            TagValue::Str(trigger.into()),
        ),
        tag(
            "EventChance_6_D5413F814418C6A2B8E5C0A933B5D905",
            TagValue::Float(1.0),
        ),
        tag(
            "SessionTime_9_63650F44471A9910457DBEB2F0C6E9EC",
            TagValue::Int(45),
        ),
        tag(
            "BotsCount_13_C4C93FB74F86B199C312DC97927D3D92",
            TagValue::Int(4),
        ),
        tag(
            "KillsRequired_11_8929689E40AAF4B1A41FD1A6E1C4A308",
            TagValue::Int(10),
        ),
        tag(
            "IntervalMin_16_F9D52CB244F7CD412848D48E8DB3ED2B",
            TagValue::Float(1.0),
        ),
        tag(
            "IntervalMax_20_D112CD894975136046733BA0F4B10351",
            TagValue::Float(2.0),
        ),
        tag(
            "EventTriggeredAmount_24_AD6DB7C3443A13C437D025A18C3F1CC6",
            TagValue::Int(1),
        ),
        tag(name, TagValue::Structs(effects)),
    ]
}

/// Builds an effect that takes points away. Its other fields are for other
/// kinds of effects.
fn effect(penalty: i32) -> Vec<Tag> {
    vec![
        tag(
            "EventTriggered_2_E158608142160A940C2324BFE2D873DA",
            TagValue::Str("POINTS PENALTY".into()),
        ),
        tag(
            "Weapon_15_C84D1CBA485836E376547FAA9E178A33",
            TagValue::Str("".into()),
        ),
        tag(
            "WhitelistedBots_6_0D4FA528419ED4436308E5B259A2B8AA",
            TagValue::Str("".into()),
        ),
        tag(
            "BotsCycleBehaviour_8_A494D1D94662C684544425BF0E5AE12C",
            TagValue::Str("FORWARD".into()),
        ),
        tag(
            "BotsCycleIndex_11_E762AF9C486139A40FBD46AA39B6EC30",
            TagValue::Int(1),
        ),
        tag(
            "NewBotAmount_14_1E5E277848AB8BEE31BA8B8DA65BD415",
            TagValue::Int(5),
        ),
        tag(
            "PointsBonusAmount_18_9719C81E489B64447E27C7BA9DB759DC",
            TagValue::Int(0),
        ),
        tag(
            "PointsPenaltyAmount_20_78E8E19C4BDEA86C6E7EA48D5F63C8F3",
            TagValue::Int(penalty),
        ),
    ]
}
