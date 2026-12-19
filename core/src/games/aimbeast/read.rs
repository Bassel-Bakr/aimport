//! Reads an Aimbeast scenario and the files that it names into the shared model,
//! and reports every record that the model has no place for.
//!
//! Score rules and end conditions follow docs/aimbeast-decompiled-gaps.md,
//! section 4. A record counts as a default if it has the value that a new
//! scenario gets or that does nothing.

use super::bots::read::{Entry, ReadBots, Rules, read_all};
use super::files::Files;
use super::format::{self, Tag, TagValue, Value};
use super::map::MARKER;
use super::{HOUR, NO_DEBT, NO_HOURS, WHOLE_POINTS, WHOLE_SECONDS, characters, map};
use crate::games::FindFile;
use crate::model::profiles::{Player, Range};
use crate::model::{Bots, Losses, Multipliers, Order, Points, Scenario, Sourced};
use crate::report::Report;
use crate::settings::{Group, MissingKey, NOT_YET, Settings, parse_number};

/// Records that must be numbers, with the lowest usable value of each.
const NUMBERS: [(&str, f64); 10] = [
    ("TimeLimit", 1.0),
    ("TimeScale", 0.0001),
    ("KillLimit", 0.0),
    ("EndGameOnMissCount", 0.0),
    ("ScorePerKill", 0.0),
    ("ScorePerBodyHit", 0.0),
    ("ScorePerHeadshot", 0.0),
    ("BotNumber", 1.0),
    ("HFOVRangeMin", 0.0),
    ("HFOVRangeMax", 0.0),
];

/// Records that decide when a bot appears if there is a delay.
const DELAY: [&str; 3] = [
    "CustomSpawnDelay",
    "CustomSpawnDelayMax",
    "SkipFirstSpawnDelay?",
];

/// Records that change how the player moves.
const PLAYER_MOVEMENT: [&str; 2] = ["GravityMultiplier", "DisablePlayerMovement?"];

/// Most entries in the list of bots that are read. The longest known one has
/// 188.
const MOST_BOTS: usize = 1000;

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
        ("BotsGroups", "1"),
        ("SpawnInOrderBots?", "false"),
        ("SpawningSystem", "NORMAL"),
        ("CustomSpawnDelay?", "false"),
        ("GravityMultiplier", "1"),
        ("DisablePlayerMovement?", "false"),
        ("RandomizeInitialPlayerSpawnPoint", "false"),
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
    Group::in_model(&[
        ("CustomSpawnDelay", "0.25"),
        ("CustomSpawnDelayMax", "0.25"),
        ("SkipFirstSpawnDelay?", "false"),
    ])
    .switched_by(
        &["CustomSpawnDelay?"],
        "it has no effect without CustomSpawnDelay?",
    ),
    Group::in_model(&[
        (BLOCKING[0], "false"),
        (BLOCKING[1], "TIME"),
        (BLOCKING[2], "1"),
        (BLOCKING[3], "0"),
        (BLOCKING[4], "0"),
        (BLOCKING[5], "0"),
        (BLOCKING[6], "false"),
    ]),
    Group::left_out(
        "no other known game waits with new bots until only a few are left",
        &[
            ("Enable Spawn Bots Threshold?", "false"),
            ("Spawn Bots Threshold", "0"),
        ],
    )
    .switched_by(
        &["Enable Spawn Bots Threshold?"],
        "it has no effect without Enable Spawn Bots Threshold?",
    ),
    Group::left_out(
        "no other known game uses the spawn points in their order",
        &[("SpawnInOrderID?", "false")],
    ),
    Group::left_out(
        "no other known game has a rule for bots that would appear inside something",
        &[("SpawnCollisionHandling", "ALWAYS SPAWN, IGNORE COLLISIONS")],
    ),
    Group::in_model(&[
        ("FixedHFOVRange?", "false"),
        ("HFOVRangeMin", "90"),
        ("HFOVRangeMax", "120"),
    ])
    .switched_by(
        &["FixedHFOVRange?"],
        "it has no effect without FixedHFOVRange?",
    ),
    Group::left_out(NOT_YET, &[("EnableTimeCap?", "false"), ("TimeCap", "60")]).switched_by(
        &["EnableTimeCap?"],
        "it has no effect without EnableTimeCap?",
    ),
    Group::left_out(NOT_YET, &[("DisableThirdPerson?", "true")]),
    Group::left_out("it has no effect in the game", &[("MapScale", "1")]),
    Group::left_out(
        "it only describes the scenario",
        &[
            ("ScenarioType", ""),
            ("Difficulty", ""),
            ("GameVersion", ""),
        ],
    ),
];

/// Records about the spawn points that are blocked.
const BLOCKING: [&str; 7] = [
    "DisableSpawnOverlapProtection?",
    "SpawnOverlapProtectionDurationType",
    "SpawnOverlapProtectionTime",
    "SpawnOverlapProtectionShape",
    "SpawnOverlapProtectionRadius",
    "SpawnOverlapProtectionBoxScale",
    "SpawnOverlapProtectionRefreshBeforeSpawning?",
];

/// Time in seconds that nobody notices. A spawn point that is blocked for no
/// longer is always free.
const FRAME: f64 = 0.02;

/// How an Aimbeast scenario blocks the spawn points near its bots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Blocking {
    /// Only a point with a bot on it is not used.
    Occupied,
    /// No point is blocked.
    Nothing,
    /// For a time after a bot appeared or died nearby.
    Timed,
    /// As long as the bot lives that appeared nearby.
    Lifetime,
    /// As long as a bot is near.
    Near,
}

/// Reason for a blocked area that is not round.
const NARROW: &str = "only the narrowest part of the blocked box around a bot is kept";

/// Reason for spawn points that stay blocked as long as a bot lives.
const LEFT: &str =
    "Aimbeast blocks the spawn points near the one of a bot, even if it has moved away";

/// Reason for spawn points that are blocked for a time.
const TIMED: &str = "Aimbeast blocks the spawn points where a bot appeared or died for a time, \
                     not those near a bot";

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

/// Reads a scenario and the files that it names into the model, and reports what
/// the model has no place for.
pub(super) fn read(
    scenario: &format::SaveObject,
    file_name: &str,
    find_file: FindFile,
) -> Result<(Scenario, Report), MissingKey> {
    let records = scenario.records.iter();
    let pairs = records.map(|record| (record.name.to_string(), text_of(&record.value)));
    let source = Source {
        scenario,
        settings: Settings::new(pairs.collect(), GROUPS, &NUMBERS),
    };
    let mut report = Report::default();
    source.settings.account_for_all(&mut report);
    Ok((source.read(file_name, find_file, &mut report)?, report))
}

/// An Aimbeast scenario that is being read.
struct Source<'a> {
    /// The whole scenario.
    scenario: &'a format::SaveObject,
    /// Every record as text.
    settings: Settings,
}

impl Source<'_> {
    /// Reads the records that the model has, and the files that they name.
    fn read(
        &self,
        file_name: &str,
        find_file: FindFile,
        report: &mut Report,
    ) -> Result<Scenario, MissingKey> {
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
            points: self.points(),
            multipliers: self.multipliers(report),
            character: self.name("CharacterProfile")?,
            field_of_view: self.field_of_view(),
            map: self.name("Map")?,
            bots: self.bots()?,
            ..Scenario::default()
        };
        self.read_events(&mut scenario.points, &mut scenario.losses, report);
        self.read_files(&mut scenario, &mut Files::new(find_file, report));
        Ok(scenario)
    }

    /// Reads the files of the player, the bots and the map.
    fn read_files(&self, scenario: &mut Scenario, files: &mut Files) {
        let mut player = characters::read(&scenario.character.value, self.stances(), files);
        let gravity = self.settings.signed("GravityMultiplier");
        let knockback = characters::split_knockback(&mut player.value);
        let mut weapons = player.value.weapons.iter();
        let slows = weapons.any(|weapon| weapon.value.slowdown.is_some());
        let rules = Rules {
            player: player.value.character.movement.clone(),
            gravity,
            only_headshots: scenario.points.only_headshots.value,
            delay: self.spawn_delay(),
            free_radius: self.free_radius(),
            knockback,
            slows,
        };
        self.change_player(&mut player.value, gravity);
        scenario.player = Some(player.with(&self.settings.sourced((), &PLAYER_MOVEMENT)));
        let ReadBots {
            kinds,
            needs,
            factors,
        } = read_all(&self.entries(), &rules, files);
        let mut bots = kinds.iter().filter_map(|kind| kind.profile.as_ref());
        let moves = bots.any(|bot| !bot.value.patterns.is_empty());
        scenario.bots.caveats.extend(self.block_caveats(moves));
        scenario.bots.value.kinds = kinds;
        multiply(&mut scenario.points, &factors);
        let key = "RandomizeInitialPlayerSpawnPoint";
        let map = map::read::read(&scenario.map.value, files);
        let map = map.convert(&needs, self.settings.flag(key));
        scenario.geometry = Some(map.with(&self.settings.sourced((), &[key])));
    }

    /// Returns what the player can do. Nobody can aim down sights with a fixed
    /// field of view, or crouch without being able to move.
    fn stances(&self) -> characters::Stances {
        characters::Stances {
            aims: !self.settings.flag("FixedHFOVRange?"),
            crouches: !self.settings.flag("DisablePlayerMovement?"),
        }
    }

    /// Applies the rules of the scenario to the player's movement.
    fn change_player(&self, player: &mut Player, gravity: f64) {
        let movement = &mut player.character.movement;
        movement.gravity *= gravity;
        if self.settings.flag("DisablePlayerMovement?") {
            movement.speed = 0.0;
            movement.crouch_speed = 0.0;
            movement.jump_speed = 0.0;
        }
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

    /// Reads the limits of the horizontal field of view.
    fn field_of_view(&self) -> Sourced<Option<Range>> {
        let [switch, min, max] = ["FixedHFOVRange?", "HFOVRangeMin", "HFOVRangeMax"];
        if !self.settings.flag(switch) {
            return Sourced::default();
        }
        let limits = Some(self.settings.range(min, max));
        self.settings.sourced(limits, &[switch, min, max])
    }

    /// Reads whether the player has only one life.
    fn player_lives(&self) -> Sourced<Option<f64>> {
        let key = "OnPlayerDeath";
        let ends = self.settings.text(key).eq_ignore_ascii_case("END SESSION");
        self.settings.sourced(ends.then_some(1.0), &[key])
    }

    /// Reads what gives points, except for events.
    fn points(&self) -> Points {
        let per_kill = self.settings.sourced_number("ScorePerKill");
        let key = "DivideByLifetime(ScorePerKill)";
        let by_lifetime = per_kill.value > 0.0 && self.settings.flag(key);
        Points {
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
        }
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

    /// Reads both multipliers, which may be the same. The score has the square root of each
    /// (docs/porting-followup.md, C-028).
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
            multiplier.value += 0.5;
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

    /// Returns the names in the list of bots.
    fn bot_names(&self) -> Vec<String> {
        match self.value("Bots") {
            Some(Value::Strs(names)) => names.iter().map(format::FString::to_string).collect(),
            _ => Vec::new(),
        }
    }

    /// Returns how the scenario blocks spawn points.
    fn blocking(&self) -> Blocking {
        let kind = self.settings.text("SpawnOverlapProtectionDurationType");
        let time = self.settings.number("SpawnOverlapProtectionTime");
        if self.settings.flag("DisableSpawnOverlapProtection?") {
            Blocking::Occupied
        } else if kind.eq_ignore_ascii_case("BOT LIFETIME") {
            Blocking::Lifetime
        } else if self.settings.flag(BLOCKING[6]) {
            Blocking::Near
        } else if time.is_some_and(|time| time > FRAME) {
            Blocking::Timed
        } else {
            Blocking::Nothing
        }
    }

    /// Returns how far a spawn point must be from every bot to be used.
    fn free_radius(&self) -> f64 {
        let radius = self.settings.number("SpawnOverlapProtectionRadius");
        match self.blocking() {
            Blocking::Nothing => 0.0,
            Blocking::Occupied => MARKER,
            _ if self.blocks_a_box() => self.narrowest_side() + MARKER,
            _ => radius.unwrap_or_default() + MARKER,
        }
    }

    /// Tells whether the blocked area around a bot is a box.
    fn blocks_a_box(&self) -> bool {
        self.settings.number("SpawnOverlapProtectionShape") == Some(1.0)
    }

    /// Returns the distance from the middle of the blocked box to its nearest side.
    fn narrowest_side(&self) -> f64 {
        let Some(Value::Vector(sides)) = self.value("SpawnOverlapProtectionBoxScale") else {
            return 0.0;
        };
        let sides = sides.iter().map(|side| f64::from(*side));
        let usable = sides.map(|side| if side.is_finite() { side.abs() } else { 0.0 });
        usable.reduce(f64::min).unwrap_or_default()
    }

    /// Says how the blocked spawn points differ from those that are near a bot at
    /// the moment. The bots may move.
    fn block_caveats(&self, moves: bool) -> Vec<&'static str> {
        let blocking = self.blocking();
        let has_area = !matches!(blocking, Blocking::Occupied | Blocking::Nothing);
        let mut reasons = Vec::new();
        if has_area && self.blocks_a_box() {
            reasons.push(NARROW);
        }
        match blocking {
            Blocking::Timed => reasons.push(TIMED),
            Blocking::Lifetime if moves => reasons.push(LEFT),
            _ => {}
        }
        reasons
    }

    /// Tells whether the bots appear in their order.
    fn in_turn(&self) -> bool {
        self.settings.flag("SpawnInOrderBots?")
    }

    /// Reads what the scenario says about the bots, without the bots themselves.
    /// Aimbeast chooses one for every spawn.
    fn bots(&self) -> Result<Sourced<Bots>, MissingKey> {
        let names = self.bot_names();
        if names.iter().all(String::is_empty) {
            return Err(MissingKey("Bots"));
        }
        let count = self.settings.number("BotNumber");
        let count = count.ok_or(MissingKey("BotNumber"))?;
        let order = if self.in_turn() {
            Order::InTurn
        } else {
            Order::Random
        };
        let bots = Bots {
            count: count as i32,
            kinds: Vec::new(),
            order,
        };
        let is_delayed = self.settings.flag("CustomSpawnDelay?");
        let mut keys = vec![
            "Bots",
            "BotsWeight",
            "BotNumber",
            "BotsGroups",
            "SpawnInOrderBots?",
            "SpawningSystem",
            "CustomSpawnDelay?",
        ];
        keys.extend(BLOCKING);
        if is_delayed {
            keys.extend(DELAY);
        }
        let mut bots = self.settings.sourced(bots, &keys);
        if names.len() > MOST_BOTS {
            bots = bots.caveat("aimport reads at most 1000 bots");
        }
        if is_delayed && self.spawns_at_once() {
            bots = bots.caveat("Aimbeast ignores the spawn delay if bots spawn instantly");
        } else if is_delayed {
            if !self.settings.flag("SkipFirstSpawnDelay?") {
                bots = bots.caveat("bots also wait at the start of a run in Aimbeast");
            }
            if count > 1.0 {
                let caveat = "Aimbeast waits for the delay before every spawn, one bot after the \
                              other";
                bots = bots.caveat(caveat);
            }
        }
        Ok(bots)
    }

    /// Returns the bots in the list that appear, with their weights and the
    /// numbers of their spawn points. Without usable weights it is always the
    /// first one.
    fn entries(&self) -> Vec<Entry> {
        let in_turn = self.in_turn();
        let weights: &[f32] = match self.value("BotsWeight") {
            Some(Value::Floats(weights)) if weights.len() > 1 => weights,
            _ => &[],
        };
        let groups = match self.value("BotsGroups") {
            Some(Value::Ints(groups)) => groups.as_slice(),
            _ => &[],
        };
        let names = self.bot_names().into_iter().take(MOST_BOTS).enumerate();
        let entries = names.map(|(index, name)| Entry {
            name,
            weight: if in_turn {
                1.0
            } else {
                f64::from(weights.get(index).copied().unwrap_or_default())
            },
            group: groups.get(index).copied().unwrap_or(1),
        });
        let mut entries: Vec<_> = entries.filter(|entry| !entry.name.is_empty()).collect();
        let is_usable = |entry: &Entry| entry.weight > 0.0 && entry.weight.is_finite();
        if entries.iter().any(is_usable) {
            entries.retain(is_usable);
        } else {
            entries.truncate(1);
            entries.iter_mut().for_each(|entry| entry.weight = 1.0);
        }
        if in_turn {
            entries
        } else {
            without_repeats(entries)
        }
    }

    /// Tells whether bots appear without any delay.
    fn spawns_at_once(&self) -> bool {
        let system = self.settings.text("SpawningSystem");
        system.eq_ignore_ascii_case("INSTANT")
    }

    /// Reads the time before each spawn.
    fn spawn_delay(&self) -> Range {
        if !self.settings.flag("CustomSpawnDelay?") || self.spawns_at_once() {
            return Range::default();
        }
        self.settings
            .range("CustomSpawnDelay", "CustomSpawnDelayMax")
    }
}

/// Adds up the weights of entries for the same bot and spawn points.
fn without_repeats(entries: Vec<Entry>) -> Vec<Entry> {
    let mut merged: Vec<Entry> = Vec::new();
    for entry in entries {
        let is_same = |other: &&mut Entry| {
            other.group == entry.group && other.name.eq_ignore_ascii_case(&entry.name)
        };
        match merged.iter_mut().find(is_same) {
            Some(other) => other.weight += entry.weight,
            None => merged.push(entry),
        }
    }
    merged
}

/// Multiplies the points by the factors of the bots for a kill, a hit on the body
/// and one on the head, if all bots have the same ones.
fn multiply(points: &mut Points, factors: &[[f64; 3]]) {
    let Some(first) = factors.first() else {
        return;
    };
    let is_even = factors.iter().all(|factors| factors == first);
    let all = [
        &mut points.per_kill,
        &mut points.per_body_hit,
        &mut points.per_headshot,
    ];
    for (index, points) in all.into_iter().enumerate() {
        if !is_even {
            let caveat = "the bots have different factors for points, which are not converted yet";
            points.caveats.push(caveat);
        } else if first[index] != 1.0 {
            points.value = (points.value * first[index]).round();
            points
                .caveats
                .push("the bots' own factor for these points is included");
        }
    }
}
