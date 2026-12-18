//! Writes the shared model as an Aimbeast scenario, and reports what each value
//! became.
//!
//! The records are those of the newest known files, in their order
//! (docs/aimbeast-scen-format.md, section 7). Records that no rule sets have a
//! value that real files use or that turns the feature off.

use super::Report;
use crate::formats::aimbeast::{
    FString, Record, SaveHeader, Scenario, StructArray, Tag, TagValue, Value,
};
use crate::model::{Accuracy, BotSlots, Points, Scenario as Model, Sourced};

/// Factors that can make points whole, smallest first.
const FACTORS: [f64; 4] = [1.0, 10.0, 100.0, 1000.0];

/// Number of event entries in every known file.
const EVENT_COUNT: usize = 10;

/// Number of effects of each event in every known file.
const EFFECT_COUNT: usize = 4;

/// Identifier of the event struct.
const EVENT_GUID: [u8; 16] = 0xb049_fbc3_65b9_9c49_9a85_d08f_e83e_1915_u128.to_be_bytes();

/// Identifier of the effect struct.
const EFFECT_GUID: [u8; 16] = 0x0afd_4a4e_913b_0c4a_a494_5a3b_d8a4_3a8b_u128.to_be_bytes();

/// Writes a scenario and reports what each value became.
pub(super) fn write(model: &Model, report: &mut Report) -> Scenario {
    let score = Score::new(model, report);
    let records = [
        session_records(model, report),
        bot_records(model, report),
        spawn_records(),
        score.records(),
        movement_score_records(),
        player_records(),
        end_records(model.bots.value.len()),
        score.event_records(),
    ];
    Scenario {
        header: SaveHeader::default(),
        records: records
            .into_iter()
            .flatten()
            .map(|(name, value)| Record {
                name: name.into(),
                value,
            })
            .collect(),
    }
}

/// A record's name and value.
type NamedValue = (&'static str, Value);

/// Builds a text value.
fn text(text: &str) -> Value {
    Value::Str(text.into())
}

/// Adds what a value became to the report, with the value's own caveats and
/// the ones that only apply to Aimbeast.
fn report_value<T>(
    report: &mut Report,
    value: &Sourced<T>,
    target: String,
    reasons: &[&'static str],
) {
    let reasons = [value.caveats.as_slice(), reasons].concat();
    report.add(&value.keys, Some(target), &reasons);
}

/// Builds the records about the session, the character and the map.
fn session_records(model: &Model, report: &mut Report) -> Vec<NamedValue> {
    let time_limit = model.time_limit.value as f32;
    let time_scale = model.time_scale.value as f32;
    let kill_limit = model.kill_limit.value.map(|kills| kills.ceil() as f32);
    report_time_limit(model, report);
    let target = format!("TimeScale = {time_scale}");
    report_value(report, &model.time_scale, target, &[]);
    if let Some(kills) = kill_limit {
        let target = format!("KillLimit = {kills}");
        report_value(report, &model.kill_limit, target, &[]);
    }
    let target = format!("CharacterProfile = {}", model.character.value);
    let reason = "characters are not converted yet, so Aimbeast needs one with this name";
    report_value(report, &model.character, target, &[reason]);
    let target = format!("Map = {}", model.map.value);
    let reason = "maps are not converted yet, so Aimbeast needs one with this name";
    report_value(report, &model.map, target, &[reason]);
    vec![
        ("ScenarioType", text("CLICKING")),
        ("Difficulty", text("MEDIUM")),
        ("CharacterProfile", text(&model.character.value)),
        ("TimeScale", Value::Float(time_scale)),
        ("GravityMultiplier", Value::Float(1.0)),
        ("OnlyHeadshot?", Value::Bool(false)),
        ("InfiniteTime?", Value::Bool(model.infinite_time.value)),
        ("TimeLimit", Value::Float(time_limit)),
        ("KillLimit?", Value::Bool(kill_limit.is_some())),
        ("KillLimit", Value::Float(kill_limit.unwrap_or(50.0))),
        ("Map", text(&model.map.value)),
        ("MapScale", Value::Float(1.0)),
    ]
}

/// Reports the time limit, or that there is none.
fn report_time_limit(model: &Model, report: &mut Report) {
    let limit = &model.time_limit;
    if model.infinite_time.value {
        let target = "InfiniteTime? = true".to_owned();
        report_value(report, &model.infinite_time, target, &[]);
    } else {
        let cut: &[_] = if limit.value.fract() == 0.0 {
            &[]
        } else {
            &["Aimbeast only counts whole seconds"]
        };
        report_value(report, limit, format!("TimeLimit = {}", limit.value), cut);
    }
}

/// Builds the records that name the bots.
fn bot_records(model: &Model, report: &mut Report) -> Vec<NamedValue> {
    let bots = &model.bots.value;
    let names: Vec<_> = bots.iter().map(|bot| bot.name.as_str()).collect();
    let count = bots.iter().map(|bot| bot.slots).sum();
    let target = format!("BotNumber = {count}, Bots = {}", names.join(", "));
    let reason = "bots are not converted yet, so Aimbeast needs ones with these names";
    report_value(report, &model.bots, target, &[reason]);
    let weight = |bot: &BotSlots| bot.slots as f32;
    vec![
        (
            "Bots",
            Value::Strs(names.into_iter().map(FString::from).collect()),
        ),
        (
            "BotsWeight",
            Value::Floats(bots.iter().map(weight).collect()),
        ),
        ("BotNumber", Value::Int(count)),
    ]
}

/// Builds the records about spawning: at once, and without a special order.
fn spawn_records() -> Vec<NamedValue> {
    vec![
        ("SpawningSystem", text("NORMAL")),
        ("CustomSpawnDelay?", Value::Bool(false)),
        ("CustomSpawnDelay", Value::Float(0.25)),
        ("CustomSpawnDelayMax", Value::Float(0.25)),
        ("SkipFirstSpawnDelay?", Value::Bool(false)),
        ("Enable Spawn Bots Threshold?", Value::Bool(false)),
        ("Spawn Bots Threshold", Value::Float(0.0)),
        ("SpawnInOrderID?", Value::Bool(false)),
        ("SpawnInOrderBots?", Value::Bool(false)),
        ("CycleBotProfiles?", Value::Bool(false)),
        ("OnBotCycleFinished", text("RESET CYCLE")),
        ("DisableSpawnOverlapProtection?", Value::Bool(false)),
        ("SpawnOverlapProtectionDurationType", text("TIME")),
        ("SpawnOverlapProtectionTime", Value::Float(1.0)),
        ("SpawnOverlapProtectionShape", Value::Int(0)),
        ("SpawnOverlapProtectionRadius", Value::Float(0.0)),
        ("SpawnOverlapProtectionBoxScale", Value::Vector([0.0; 3])),
        (
            "SpawnOverlapProtectionRefreshBeforeSpawning?",
            Value::Bool(false),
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
    /// Whether the accuracy multiplies the score.
    by_accuracy: bool,
    /// Whether the time left multiplies the score.
    by_time_left: bool,
}

impl Score {
    /// Converts the score rules.
    fn new(model: &Model, report: &mut Report) -> Self {
        let by_accuracy = convert_accuracy(&model.accuracy, report);
        let has_kill_limit = model.kill_limit.value.is_some();
        if has_kill_limit && model.points.per_second_left.value > 0.0 {
            Self::for_time_left(&model.points, by_accuracy, report)
        } else {
            Self::for_events(&model.points, by_accuracy, report)
        }
    }

    /// Scores the time left. As each finished run has the same kills, one point
    /// for a kill makes the time left decide.
    fn for_time_left(points: &Points, by_accuracy: bool, report: &mut Report) -> Self {
        let target = "ScorePerKill = 1, multiplied by TIME REMAINING".to_owned();
        let reason = "this ranks finished runs by the whole seconds left";
        report_value(report, &points.per_second_left, target, &[reason]);
        if points.lost_per_miss.value > 0.0 {
            let reason = "Aimbeast cannot take points for misses from the time left";
            report.add(&points.lost_per_miss.keys, None, &[reason]);
        }
        Self {
            per_kill: 1.0,
            per_body_hit: 0.0,
            per_headshot: 0.0,
            lost_per_miss: 0.0,
            by_accuracy,
            by_time_left: true,
        }
    }

    /// Scores kills, hits and misses.
    fn for_events(points: &Points, by_accuracy: bool, report: &mut Report) -> Self {
        if points.per_second_left.value > 0.0 {
            let reason = "Aimbeast can only rank runs by time if they end at a number of kills";
            report.add(&points.per_second_left.keys, None, &[reason]);
        }
        let factor = convert_factor(points, report);
        let mut scale = |name: &str, points: &Sourced<f64>, reasons: &[&'static str]| {
            let scaled = points.value * factor;
            if scaled > 0.0 {
                let target = format!("{name} = {}", scaled as f32);
                report_value(report, points, target, reasons);
            }
            scaled
        };
        Self {
            per_kill: scale("ScorePerKill", &points.per_kill, &[]),
            per_body_hit: scale("ScorePerBodyHit", &points.per_body_hit, &[]),
            per_headshot: scale("ScorePerHeadshot", &points.per_headshot, &[]),
            lost_per_miss: scale(
                "POINTS PENALTY event for each miss",
                &points.lost_per_miss,
                &["Aimbeast never lets the score fall below zero"],
            ),
            by_accuracy,
            by_time_left: false,
        }
    }

    /// Builds the score records.
    fn records(&self) -> Vec<NamedValue> {
        let [primary, secondary] = match (self.by_accuracy, self.by_time_left) {
            (false, false) => ["NONE", "NONE"],
            (true, false) => ["ACCURACY", "NONE"],
            (false, true) => ["TIME REMAINING", "NONE"],
            (true, true) => ["ACCURACY", "TIME REMAINING"],
        };
        vec![
            ("ScoringSystem", text("NORMAL")),
            ("ScorePerKill", Value::Float(self.per_kill as f32)),
            ("DivideByLifetime(ScorePerKill)", Value::Bool(false)),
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

/// Reports the accuracy multiplier and tells whether there is one.
fn convert_accuracy(accuracy: &Sourced<Accuracy>, report: &mut Report) -> bool {
    let reasons: &[_] = match accuracy.value {
        Accuracy::Ignored => return false,
        Accuracy::Multiplies => &[],
        Accuracy::MultipliesByRoot => {
            &["Aimbeast multiplies by the accuracy itself, not by its square root"]
        }
    };
    let target = "PrimaryScoreMultiplier = ACCURACY".to_owned();
    report_value(report, accuracy, target, reasons);
    true
}

/// Chooses the factor that makes all points whole and reports it. Without
/// anything that gives points, it reports that instead.
fn convert_factor(points: &Points, report: &mut Report) -> f64 {
    let gains = [&points.per_kill, &points.per_body_hit, &points.per_headshot];
    if gains.iter().all(|points| points.value == 0.0) {
        let reason = "nothing that gives points was converted, so every run scores 0";
        report.add(&[], None, &[reason]);
    }
    let all = [gains.as_slice(), &[&points.lost_per_miss]].concat();
    let values: Vec<_> = all.iter().map(|points| points.value).collect();
    let exact = whole_factor(&values);
    let factor = exact.unwrap_or(1000.0);
    if factor != 1.0 {
        let keys: Vec<_> = all.iter().flat_map(|points| points.keys.clone()).collect();
        let target = format!("all points multiplied by {factor} to make them whole");
        let reasons: &[_] = match exact {
            Some(_) => &[],
            None => &["Aimbeast rounds the points for each hit, kill and miss to whole numbers"],
        };
        report.add(&keys, Some(target), reasons);
    }
    factor
}

/// Finds the smallest factor that makes all values whole.
fn whole_factor(values: &[f64]) -> Option<f64> {
    FACTORS.into_iter().find(|factor| {
        values
            .iter()
            .all(|value| ((value * factor) as f32).fract() == 0.0)
    })
}

/// Builds the records of the movement-based scoring systems, which are off. The
/// values are the same in every known file.
fn movement_score_records() -> Vec<NamedValue> {
    vec![
        ("MB_TimeRange_1", Value::Float(0.2)),
        ("MB_TimeRange_2", Value::Float(0.4)),
        ("MB_TimeRange_3", Value::Float(0.8)),
        ("MB_TimeRange_4", Value::Float(1.0)),
        ("MB_RangeMultiplier_1", Value::Float(2.0)),
        ("MB_RangeMultiplier_2", Value::Float(2.0)),
        ("MB_RangeMultiplier_3", Value::Float(0.5)),
        ("MB_RangeMultiplier_4", Value::Float(0.0)),
        ("MB_MinValidTime", Value::Float(0.1)),
        ("MB_ValidTimeLimit", Value::Float(1.0)),
        ("MB_BonusPoints", Value::Float(10.0)),
        ("MB_CheckInterval", Value::Float(0.05)),
        ("CS_BotLeftMov", text("RIGHT")),
        ("CS_BotRightMov", text("LEFT")),
        ("CS_BotForwardMov", text("ANY IS VALID")),
        ("CS_BotForwardLeftMov", text("RIGHT")),
        ("CS_BotForwardRightMov", text("LEFT")),
        ("CS_BotBackMov", text("ANY IS VALID")),
        ("CS_BotBackLeftMov", text("RIGHT")),
        ("CS_BotBackRightMov", text("LEFT")),
        ("CS_BonusPoints", Value::Float(10.0)),
        ("CS_CheckInterval", Value::Float(0.05)),
    ]
}

/// Builds the records about the player. They leave movement to the character
/// and do not limit the field of view.
fn player_records() -> Vec<NamedValue> {
    vec![
        ("DisablePlayerMovement?", Value::Bool(false)),
        ("DisableThirdPerson?", Value::Bool(true)),
        ("RandomizeInitialPlayerSpawnPoint", Value::Bool(false)),
        ("FixedHFOVRange?", Value::Bool(false)),
        ("HFOVRangeMin", Value::Float(90.0)),
        ("HFOVRangeMax", Value::Float(120.0)),
    ]
}

/// Builds the records that can end a run, all off, and the spawn group of each
/// bot.
fn end_records(bots: usize) -> Vec<NamedValue> {
    vec![
        ("EnableTimeCap?", Value::Bool(false)),
        ("TimeCap", Value::Float(60.0)),
        ("EndGameOnMiss?", Value::Bool(false)),
        ("EndGameOnMissCount", Value::Float(1.0)),
        ("BotsGroups", Value::Ints(vec![1; bots])),
        ("OnPlayerDeath", text("RESPAWN")),
        ("DistanceTraveledLimit", Value::Float(0.0)),
    ]
}

/// Builds a struct field.
fn tag(name: &str, value: TagValue) -> Tag {
    Tag {
        name: name.into(),
        array_index: 0,
        value,
    }
}

/// Builds an event that takes points away when it is triggered.
fn event(trigger: &str, penalty: i32) -> Vec<Tag> {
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
