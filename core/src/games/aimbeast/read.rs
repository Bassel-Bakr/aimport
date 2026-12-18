//! Reads an Aimbeast scenario into the shared model, and reports every record
//! that the model has no place for.
//!
//! Score rules and end conditions follow docs/aimbeast-decompiled-gaps.md,
//! section 4. A record counts as a default if it has the value that a new
//! scenario gets or that does nothing.

use super::format::{self, Tag, TagValue, Value};
use super::{HOUR, NO_DEBT, NO_HOURS, WHOLE_POINTS, WHOLE_SECONDS};
use crate::model::{Bots, Losses, Multipliers, Points, Scenario, Sourced};
use crate::report::Report;
use crate::settings::{Group, MissingKey, NOT_YET, Settings, parse_number};

/// Records that must be numbers, with the lowest usable value of each.
const NUMBERS: [(&str, f64); 8] = [
    ("TimeLimit", 1.0),
    ("TimeScale", 0.0001),
    ("KillLimit", 0.0),
    ("EndGameOnMissCount", 0.0),
    ("ScorePerKill", 0.0),
    ("ScorePerBodyHit", 0.0),
    ("ScorePerHeadshot", 0.0),
    ("BotNumber", 1.0),
];

/// Every known record.
static GROUPS: &[Group] = &[
    Group::in_model(&[
        ("CharacterProfile", ""),
        ("TimeScale", "1"),
        ("OnlyHeadshot?", "false"),
        ("InfiniteTime?", "false"),
        ("TimeLimit", "60"),
        ("KillLimit?", "false"),
        ("Map", ""),
        ("Bots", ""),
        ("BotsWeight", "1"),
        ("BotNumber", ""),
        ("ScorePerKill", "0"),
        ("ScorePerBodyHit", "0"),
        ("ScorePerHeadshot", "0"),
        ("PrimaryScoreMultiplier", "NONE"),
        ("SecondaryScoreMultiplier", "NONE"),
        ("EndGameOnMiss?", "false"),
        ("OnPlayerDeath", "RESPAWN"),
    ]),
    Group::in_model(&[("KillLimit", "50")])
        .switched_by(&["KillLimit?"], "it has no effect without KillLimit?"),
    Group::in_model(&[("EndGameOnMissCount", "1")]).switched_by(
        &["EndGameOnMiss?"],
        "it has no effect without EndGameOnMiss?",
    ),
    Group::in_model(&[("DivideByLifetime(ScorePerKill)", "false")])
        .switched_by(&["ScorePerKill"], "it has no effect without ScorePerKill"),
    Group::left_out(
        "the extra points of this scoring system are not converted yet",
        &[
            ("ScoringSystem", "NORMAL"),
            ("DistanceTraveledLimit", "0"),
            ("MB_TimeRange_1", "0.2"),
            ("MB_TimeRange_2", "0.4"),
            ("MB_TimeRange_3", "0.8"),
            ("MB_TimeRange_4", "1"),
            ("MB_RangeMultiplier_1", "2"),
            ("MB_RangeMultiplier_2", "2"),
            ("MB_RangeMultiplier_3", "0.5"),
            ("MB_RangeMultiplier_4", "0"),
            ("MB_MinValidTime", "0.1"),
            ("MB_ValidTimeLimit", "1"),
            ("MB_BonusPoints", "10"),
            ("MB_CheckInterval", "0.05"),
            ("CS_BotLeftMov", "RIGHT"),
            ("CS_BotRightMov", "LEFT"),
            ("CS_BotForwardMov", "ANY IS VALID"),
            ("CS_BotForwardLeftMov", "RIGHT"),
            ("CS_BotForwardRightMov", "LEFT"),
            ("CS_BotBackMov", "ANY IS VALID"),
            ("CS_BotBackLeftMov", "RIGHT"),
            ("CS_BotBackRightMov", "LEFT"),
            ("CS_BonusPoints", "10"),
            ("CS_CheckInterval", "0.05"),
        ],
    )
    .switched_by(
        &["ScoringSystem"],
        "it has no effect while ScoringSystem is NORMAL",
    ),
    Group::left_out(
        "only events that take points for every miss are converted so far",
        &[
            ("Enable Events?", "false"),
            ("Events Amount", "1"),
            ("Events", ""),
            ("Cycle Bot Profiles Only with Events?", "false"),
        ],
    )
    .switched_by(
        &["Enable Events?"],
        "it has no effect without Enable Events?",
    ),
    Group::left_out(
        "the order of the bots is not converted yet",
        &[
            ("CycleBotProfiles?", "false"),
            ("OnBotCycleFinished", "RESET CYCLE"),
        ],
    )
    .switched_by(
        &["CycleBotProfiles?"],
        "it has no effect without CycleBotProfiles?",
    ),
    Group::left_out(
        "spawn delays are not converted yet",
        &[
            ("CustomSpawnDelay?", "false"),
            ("CustomSpawnDelay", "0.25"),
            ("CustomSpawnDelayMax", "0.25"),
            ("SkipFirstSpawnDelay?", "false"),
        ],
    )
    .switched_by(
        &["CustomSpawnDelay?"],
        "it has no effect without CustomSpawnDelay?",
    ),
    Group::left_out(
        "how bots spawn is not converted yet",
        &[
            ("SpawningSystem", "NORMAL"),
            ("Enable Spawn Bots Threshold?", "false"),
            ("Spawn Bots Threshold", "0"),
            ("SpawnInOrderID?", "false"),
            ("SpawnInOrderBots?", "false"),
            ("DisableSpawnOverlapProtection?", "false"),
            ("SpawnOverlapProtectionDurationType", "TIME"),
            ("SpawnOverlapProtectionTime", "1"),
            ("SpawnOverlapProtectionShape", "0"),
            ("SpawnOverlapProtectionRadius", "0"),
            ("SpawnOverlapProtectionBoxScale", "0"),
            ("SpawnOverlapProtectionRefreshBeforeSpawning?", "false"),
            ("SpawnCollisionHandling", "ALWAYS SPAWN, IGNORE COLLISIONS"),
            ("BotsGroups", "1"),
        ],
    ),
    Group::left_out(
        "how the player moves and spawns is not converted yet",
        &[
            ("GravityMultiplier", "1"),
            ("DisablePlayerMovement?", "false"),
            ("RandomizeInitialPlayerSpawnPoint", "false"),
        ],
    ),
    Group::left_out(
        "the field of view is not converted yet",
        &[
            ("FixedHFOVRange?", "false"),
            ("HFOVRangeMin", "90"),
            ("HFOVRangeMax", "120"),
        ],
    )
    .switched_by(
        &["FixedHFOVRange?"],
        "it has no effect without FixedHFOVRange?",
    ),
    Group::left_out(NOT_YET, &[("EnableTimeCap?", "false"), ("TimeCap", "60")]).switched_by(
        &["EnableTimeCap?"],
        "it has no effect without EnableTimeCap?",
    ),
    Group::left_out(NOT_YET, &[("DisableThirdPerson?", "true")]),
    Group::left_out("maps are not converted yet", &[("MapScale", "1")]),
    Group::left_out(
        "it only describes the scenario",
        &[
            ("ScenarioType", ""),
            ("Difficulty", ""),
            ("GameVersion", ""),
        ],
    ),
];

/// Joins the items of a list like a report shows them.
fn join<T: ToString>(items: &[T]) -> String {
    let items: Vec<_> = items.iter().map(T::to_string).collect();
    items.join(";")
}

/// Returns a value as text.
fn text_of(value: &Value) -> String {
    match value {
        Value::Bool(value) => value.to_string(),
        Value::Int(value) => value.to_string(),
        Value::Float(value) => value.to_string(),
        Value::Str(value) => value.to_string(),
        Value::Vector(axes) => join(axes),
        Value::Ints(values) => join(values),
        Value::Floats(values) => join(values),
        Value::Strs(values) => join(values),
        Value::Structs(array) => format!("{} entries", array.elements.len()),
        Value::Raw(bytes) => format!("{} unknown bytes", bytes.len()),
    }
}

/// Finds a struct field by its name without the generated suffix.
fn field<'a>(tags: &'a [Tag], name: &str) -> Option<&'a TagValue> {
    let mut tags = tags.iter();
    tags.find(|tag| tag.name.to_string().split('_').next() == Some(name))
        .map(|tag| &tag.value)
}

/// Returns a text field, which is empty if it is missing.
fn text_field(tags: &[Tag], name: &str) -> String {
    match field(tags, name) {
        Some(TagValue::Str(text)) => text.to_string(),
        _ => String::new(),
    }
}

/// Returns a number field, which is 0 if it is missing.
fn number_field(tags: &[Tag], name: &str) -> f64 {
    match field(tags, name) {
        Some(TagValue::Int(number)) => f64::from(*number),
        Some(TagValue::Float(number)) => f64::from(*number),
        _ => 0.0,
    }
}

/// Reads a scenario into the model, and reports the records that the model has
/// no place for.
pub(super) fn read(
    scenario: &format::SaveObject,
    file_name: &str,
) -> Result<(Scenario, Report), MissingKey> {
    let records = scenario.records.iter();
    let pairs = records.map(|record| (record.name.to_string(), text_of(&record.value)));
    let source = Source {
        scenario,
        settings: Settings::new(pairs.collect(), GROUPS, &NUMBERS),
    };
    let mut report = Report::default();
    source.settings.account_for_all(&mut report);
    Ok((source.read(file_name, &mut report)?, report))
}

/// An Aimbeast scenario that is being read.
struct Source<'a> {
    /// The whole scenario.
    scenario: &'a format::SaveObject,
    /// Every record as text.
    settings: Settings,
}

impl Source<'_> {
    /// Reads the records that the model has.
    fn read(&self, file_name: &str, report: &mut Report) -> Result<Scenario, MissingKey> {
        for key in ["TimeLimit", "TimeScale"] {
            self.value(key).ok_or(MissingKey(key))?;
        }
        let infinite = self.settings.flag("InfiniteTime?");
        let time_keys = ["InfiniteTime?", "TimeLimit"];
        let mut scenario = Scenario {
            name: Sourced::unsourced(file_name.to_owned()),
            time_limit: self.time_limit(),
            infinite_time: self
                .settings
                .sourced(infinite, &time_keys[..1 + usize::from(infinite)]),
            time_scale: self.settings.sourced_number("TimeScale"),
            kill_limit: self.kill_limit(),
            miss_limit: self.miss_limit(),
            player_lives: self.player_lives(),
            points: self.points(report),
            multipliers: self.multipliers(report),
            character: self.name("CharacterProfile")?,
            map: self.name("Map")?,
            bots: self.bots()?,
            ..Scenario::default()
        };
        self.read_events(&mut scenario.points, &mut scenario.losses, report);
        Ok(scenario)
    }

    /// Returns the value of a record. The last one of repeated records counts.
    fn value(&self, name: &str) -> Option<&Value> {
        let mut records = self.scenario.records.iter().rev();
        records
            .find(|record| record.name.to_string().eq_ignore_ascii_case(name))
            .map(|record| &record.value)
    }

    /// Reads the time limit, of which only whole minutes and seconds count.
    fn time_limit(&self) -> Sourced<f64> {
        let mut limit = self.settings.sourced_number("TimeLimit");
        if limit.value.fract() != 0.0 {
            limit.value = limit.value.floor();
            limit = limit.caveat(WHOLE_SECONDS);
        }
        if limit.value >= HOUR {
            limit = limit.caveat(NO_HOURS);
        }
        limit
    }

    /// Reads the kill limit, which only works if it is a whole number.
    fn kill_limit(&self) -> Sourced<Option<f64>> {
        if !self.settings.flag("KillLimit?") {
            return Sourced::default();
        }
        let kills = self.settings.get("KillLimit").and_then(parse_number);
        let kills = kills.unwrap_or_default();
        let works = kills > 0.0 && kills.fract() == 0.0;
        let keys = ["KillLimit?", "KillLimit"];
        let limit = self.settings.sourced(works.then_some(kills), &keys);
        if works {
            limit
        } else {
            limit.caveat("Aimbeast only ends a run at exactly this number, which no run reaches")
        }
    }

    /// Reads the number of misses that ends a run, which is cut to a whole
    /// number. The first miss always counts.
    fn miss_limit(&self) -> Sourced<Option<f64>> {
        if !self.settings.flag("EndGameOnMiss?") {
            return Sourced::default();
        }
        let count = self.settings.number("EndGameOnMissCount");
        let count = count.unwrap_or_default().trunc().max(1.0);
        let keys = ["EndGameOnMiss?", "EndGameOnMissCount"];
        self.settings.sourced(Some(count), &keys)
    }

    /// Reads whether the player has only one life.
    fn player_lives(&self) -> Sourced<Option<f64>> {
        let key = "OnPlayerDeath";
        let ends = self.settings.text(key).eq_ignore_ascii_case("END SESSION");
        self.settings.sourced(ends.then_some(1.0), &[key])
    }

    /// Reads what gives points, except for events. Aimbeast multiplies these
    /// points by numbers of each bot.
    fn points(&self, report: &mut Report) -> Points {
        let per_kill = self.settings.sourced_number("ScorePerKill");
        let key = "DivideByLifetime(ScorePerKill)";
        let by_lifetime = per_kill.value > 0.0 && self.settings.flag(key);
        let points = Points {
            per_kill: if by_lifetime {
                per_kill
            } else {
                self.whole_points("ScorePerKill")
            },
            by_lifetime: self
                .settings
                .sourced(by_lifetime, &[key][..usize::from(by_lifetime)]),
            per_body_hit: self.whole_points("ScorePerBodyHit"),
            per_headshot: self.whole_points("ScorePerHeadshot"),
            only_headshots: self
                .settings
                .sourced(self.settings.flag("OnlyHeadshot?"), &["OnlyHeadshot?"]),
            others: !self.settings.is_default("ScoringSystem"),
            ..Points::default()
        };
        let all = [&points.per_kill, &points.per_body_hit, &points.per_headshot];
        if all.iter().any(|points| !points.sources.is_empty()) {
            let reason = "Aimbeast multiplies the points by numbers in each bot's own file, which \
                          are not applied yet";
            report.add(&[], None, &[reason]);
        }
        points
    }

    /// Reads points, which Aimbeast rounds each time that it adds them.
    fn whole_points(&self, key: &str) -> Sourced<f64> {
        let mut points = self.settings.sourced_number(key);
        if points.value.fract() != 0.0 {
            points.value = points.value.round();
            points = points.caveat(WHOLE_POINTS);
        }
        points
    }

    /// Reads both multipliers, which may be the same.
    fn multipliers(&self, report: &mut Report) -> Multipliers {
        let mut multipliers = Multipliers::default();
        for key in ["PrimaryScoreMultiplier", "SecondaryScoreMultiplier"] {
            let sources = self.settings.describe(&[key]);
            let multiplier = match self.settings.text(key).to_ascii_uppercase().as_str() {
                "ACCURACY" => &mut multipliers.accuracy,
                "CRITICAL RATE" => &mut multipliers.critical_rate,
                "DAMAGE DONE" => &mut multipliers.damage_done,
                "KILLS/DEATHS" => &mut multipliers.kills_per_death,
                "TIME REMAINING" => &mut multipliers.time_left,
                "NONE" => continue,
                _ => {
                    let reason = "Aimbeast does not know this multiplier, so it has no effect";
                    report.add(&sources, None, &[reason]);
                    continue;
                }
            };
            multiplier.value += 1.0;
            multiplier.sources.extend(sources);
        }
        multipliers
    }

    /// Reads the points that events take for each miss, and reports all other
    /// active events. The first entries are active.
    fn read_events(&self, points: &mut Points, losses: &mut Losses, report: &mut Report) {
        let events = match self.value("Events") {
            Some(Value::Structs(events)) if self.settings.flag("Enable Events?") => events,
            _ => return,
        };
        let active = self.settings.number("Events Amount").unwrap_or_default() as usize;
        for (number, event) in (1..).zip(&events.elements).take(active) {
            let trigger = text_field(event, "EventTrigger");
            let always = trigger == "ON MISS" && number_field(event, "EventChance") >= 1.0;
            let effects = match field(event, "EventsTriggered") {
                Some(TagValue::Structs(effects)) => effects.elements.as_slice(),
                _ => &[],
            };
            let count = number_field(event, "EventTriggeredAmount") as usize;
            for effect in effects.iter().take(count) {
                let label = text_field(effect, "EventTriggered").to_ascii_uppercase();
                let (amount, is_penalty) = match label.as_str() {
                    "POINTS PENALTY" => (number_field(effect, "PointsPenaltyAmount"), true),
                    "POINTS BONUS" => (number_field(effect, "PointsBonusAmount"), false),
                    _ => (0.0, false),
                };
                let source = format!("event {number}: {trigger}, {label} {amount}");
                if always && is_penalty && amount > 0.0 {
                    losses.per_miss.value += amount;
                    losses.per_miss.sources.push(source);
                } else {
                    points.others |= label == "POINTS BONUS";
                    report.add(&[source], None, &["this event is not converted yet"]);
                }
            }
        }
        if losses.per_miss.value > 0.0 {
            losses.per_miss.caveats.push(NO_DEBT);
        }
    }

    /// Reads a name, which must not be empty.
    fn name(&self, key: &'static str) -> Result<Sourced<String>, MissingKey> {
        match self.settings.text(key) {
            "" => Err(MissingKey(key)),
            name => Ok(self.settings.sourced(name.to_owned(), &[key])),
        }
    }

    /// Reads the bots. Aimbeast chooses one for every spawn: by weight, or each
    /// in turn. Without usable weights it is always the first one.
    fn bots(&self) -> Result<Sourced<Bots>, MissingKey> {
        let names = match self.value("Bots") {
            Some(Value::Strs(names)) => names.iter().map(format::FString::to_string).collect(),
            _ => Vec::new(),
        };
        let first = names.iter().find(|name| !name.is_empty());
        let first = first.ok_or(MissingKey("Bots"))?;
        let count = self.settings.number("BotNumber");
        let count = count.ok_or(MissingKey("BotNumber"))?;
        let weights: &[f32] = match self.value("BotsWeight") {
            Some(Value::Floats(weights)) if weights.len() > 1 => weights,
            _ => &[],
        };
        let in_turn = self.settings.flag("SpawnInOrderBots?");
        let mut bots = Bots {
            count: count as i32,
            kinds: Vec::new(),
        };
        for (index, name) in names.iter().enumerate() {
            let weight = weights.get(index).copied().unwrap_or_default();
            let weight = if in_turn { 1.0 } else { weight };
            if weight > 0.0 && weight.is_finite() && !name.is_empty() {
                bots.add(name, f64::from(weight));
            }
        }
        if bots.kinds.is_empty() {
            bots.add(first, 1.0);
        }
        let several = bots.kinds.len() > 1;
        let bots = self
            .settings
            .sourced(bots, &["Bots", "BotsWeight", "BotNumber"]);
        Ok(if several {
            bots.caveat("Aimbeast chooses a bot for every spawn, so the number of each bot varies")
        } else {
            bots
        })
    }
}
