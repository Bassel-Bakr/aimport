//! Tests for the conversion from Aimbeast to KovaaKs, one rule at a time.

use super::*;
use aimbeast::Aimbeast;
use aimbeast::file::format::{
    Container, FString, Record, SaveHeader, SaveObject, StructArray, Tag, TagValue, Value,
};
use aimbeast::file::schema::{Class, SCENARIO};
use contracts::trainer::{FindFile, find_nothing};
use contracts::{Effort, Options};
use kovaaks::Kovaaks;
use kovaaks::file::format::{Document, Line};

/// A record's name and value.
pub(super) type Named = (&'static str, Value);

/// Builds a text value.
pub(super) fn text(text: &'static str) -> Value {
    Value::Str(text.into())
}

/// Returns the records that a scenario needs, all others missing.
pub(super) fn needed() -> Vec<Named> {
    vec![
        ("CharacterProfile", text("Me")),
        ("TimeScale", Value::Float(1.0)),
        ("TimeLimit", Value::Float(60.0)),
        ("Map", text("Box")),
        ("Bots", Value::Strs(vec!["A".into()])),
        ("BotNumber", Value::Int(1)),
    ]
}

/// Writes records as a file of a class.
pub(super) fn encode(class: &Class, records: Vec<Named>) -> Vec<u8> {
    let records = records.into_iter().map(|(name, value)| Record {
        name: name.into(),
        value,
    });
    let object = SaveObject {
        header: SaveHeader {
            class_path: class.path.into(),
            ..SaveHeader::default()
        },
        records: records.collect(),
    };
    let payload = object.encode().expect("the file is small");
    let file = Container::from(payload).write();
    file.expect("memory does not fail")
}

/// Parses a new file, whose text stays in memory until the end of the tests.
fn parse(content: Vec<u8>) -> Document<'static> {
    let text = String::from_utf8(content).expect("the new file is UTF-8");
    Document::parse(text.leak()).expect("the new file is valid")
}

/// Converts records with other files and options, or returns the error as text.
fn try_convert(
    records: Vec<Named>,
    find_file: FindFile,
    options: Options,
) -> Result<(Document<'static>, Report), String> {
    let file = encode(&SCENARIO, records);
    let result = convert::convert(
        &Aimbeast, &Kovaaks, &file, "File", "File", find_file, options,
    );
    let (new, report) = result.map_err(|error| error.to_string())?;
    Ok((parse(new.content), report))
}

/// Converts records together with the needed ones, which they replace.
fn convert(changes: &[Named]) -> (Document<'static>, Report) {
    convert_with(changes, &find_nothing)
}

/// Converts records with other files, together with the needed ones, which they
/// replace.
pub(super) fn convert_with(changes: &[Named], find_file: FindFile) -> (Document<'static>, Report) {
    convert_by(changes, find_file, Effort::Quick.into())
}

/// Does the same with options.
pub(super) fn convert_by(
    changes: &[Named],
    find_file: FindFile,
    options: Options,
) -> (Document<'static>, Report) {
    let mut records = needed();
    records.retain(|(name, _)| !changes.iter().any(|(changed, _)| changed == name));
    records.extend_from_slice(changes);
    try_convert(records, find_file, options).expect("the needed records are there")
}

/// Returns the value of a setting.
pub(super) fn value<'a>(document: &'a Document, name: &str) -> &'a str {
    let mut settings = document.top.iter();
    let found = settings.find_map(|line| match line {
        Line::Pair { key, value } if key == name => Some(value.as_ref()),
        _ => None,
    });
    found.expect("the setting exists")
}

/// Builds an event with two effects, of which only the first one is active.
fn event(trigger: &'static str, chance: f32, effect: &'static str, amount: i32) -> Vec<Tag> {
    let tag = |name: &str, value| Tag {
        name: FString::new(&format!("{name}_1_ABC")),
        array_index: 0,
        value,
    };
    let effect = vec![
        tag("EventTriggered", TagValue::Str(effect.into())),
        tag("PointsBonusAmount", TagValue::Int(amount)),
        tag("PointsPenaltyAmount", TagValue::Int(amount)),
    ];
    let effects = structs(vec![effect.clone(), effect]);
    vec![
        tag("EventTrigger", TagValue::Str(trigger.into())),
        tag("EventChance", TagValue::Float(chance)),
        tag("EventTriggeredAmount", TagValue::Int(1)),
        tag("EventsTriggered", TagValue::Structs(effects)),
    ]
}

/// Builds a list of structs.
fn structs(elements: Vec<Vec<Tag>>) -> StructArray {
    StructArray {
        name: "Events".into(),
        array_index: 0,
        struct_name: "Entry".into(),
        guid: [0; 16],
        elements,
    }
}

/// Builds the records of some events, of which the first ones are active.
fn events(active: i32, events: Vec<Vec<Tag>>) -> Vec<Named> {
    vec![
        ("Enable Events?", Value::Bool(true)),
        ("Events Amount", Value::Int(active)),
        ("Events", Value::Structs(structs(events))),
    ]
}

/// The new scenario gets the name that is given, also with spaces at the end,
/// and the report says so only if the name differs.
#[test]
fn the_name_is_the_one_given() {
    let file = encode(&SCENARIO, needed());
    let run = |new_name| {
        let result = convert::convert(
            &Aimbeast,
            &Kovaaks,
            &file,
            "File",
            new_name,
            &find_nothing,
            Effort::Quick,
        );
        let (new, report) = result.expect("the needed records are there");
        (parse(new.content), report)
    };
    let (document, report) = run("GRIDSHOT 3X3 ");
    assert_eq!(value(&document, "Name"), "GRIDSHOT 3X3 ");
    let renamed = "the scenario is named after the new file";
    let entry = report
        .entries
        .iter()
        .find(|entry| entry.reasons.contains(&renamed));
    let entry = entry.expect("the report says the name changed");
    assert_eq!(entry.sources, ["file name File"]);
    assert_eq!(entry.target.as_deref(), Some("Name = GRIDSHOT 3X3 "));
    let (document, report) = run("File");
    assert_eq!(value(&document, "Name"), "File");
    let says = |entry: &contracts::report::Entry| entry.reasons.contains(&renamed);
    assert!(!report.entries.iter().any(says));
}

/// The time settings are copied, and the scenario is a challenge.
#[test]
fn session_settings_are_copied() {
    let (document, report) = convert(&[("TimeLimit", Value::Float(45.0))]);
    assert_eq!(value(&document, "Name"), "File");
    assert_eq!(value(&document, "Timelimit"), "45.0");
    assert_eq!(value(&document, "Timescale"), "1.0");
    assert_eq!(value(&document, "IsChallenge"), "true");
    assert_eq!(value(&document, "ScoreToWin"), "0.0");
    assert_entry(&report, "TimeLimit=45", Outcome::Converted, "");
    assert_general(&report, "as a challenge");
}

/// The time limit is in game seconds, also if it is the usual one.
#[test]
fn time_limit_is_multiplied_by_the_time_scale() {
    for (scale, limit, expected) in [
        (1.25, 60.0, "75.0"),
        (0.85, 60.0, "51.0"),
        (0.7, 47.0, "32.9"),
    ] {
        let (document, report) = convert(&[
            ("TimeScale", Value::Float(scale)),
            ("TimeLimit", Value::Float(limit)),
        ]);
        assert_eq!(value(&document, "Timelimit"), expected);
        assert_eq!(value(&document, "Timescale"), scale.to_string());
        let found = entries(&report, &format!("TimeScale={scale}"));
        let converted = (Outcome::Converted, String::new());
        assert_eq!(found, [converted.clone(), converted]);
    }
}

/// A run that ends at the player's death means one life.
#[test]
fn a_death_that_ends_the_run_is_one_life() {
    for (action, expected) in [("END SESSION", "1"), ("end session", "1"), ("RESPAWN", "0")] {
        let (document, report) = convert(&[("OnPlayerDeath", text(action))]);
        assert_eq!(value(&document, "PlayerMaxLives"), expected);
        if expected == "1" {
            let source = format!("OnPlayerDeath={action}");
            assert_entry(&report, &source, Outcome::Converted, "");
        }
    }
}

/// A run without an end gets a very long limit, and parts of a limit that do
/// not count are reported.
#[test]
fn unusual_time_limits_are_reported() {
    let (document, report) = convert(&[
        ("TimeLimit", Value::Float(30.0)),
        ("InfiniteTime?", Value::Bool(true)),
    ]);
    assert_eq!(value(&document, "Timelimit"), "100000.0");
    assert_entry(&report, "TimeLimit=30", Outcome::Converted, "");
    for (limit, expected, reason) in [
        (30.5, "30.0", "whole seconds"),
        (3700.0, "3700.0", "whole hours"),
    ] {
        let (document, report) = convert(&[("TimeLimit", Value::Float(limit))]);
        assert_eq!(value(&document, "Timelimit"), expected);
        let source = format!("TimeLimit={limit}");
        assert_entry(&report, &source, Outcome::Approximated, reason);
    }
}

/// Points for kills are copied, unless the lifetime divides them.
#[test]
fn kill_points_are_copied() {
    let kill = ("ScorePerKill", Value::Float(722.0));
    let (document, report) = convert(std::slice::from_ref(&kill));
    assert_eq!(value(&document, "ScorePerKill"), "722.0");
    assert_entry(&report, "ScorePerKill=722", Outcome::Converted, "");
    let key = "DivideByLifetime(ScorePerKill)";
    let source = format!("{key}=true");
    let (document, report) = convert(&[kill, (key, Value::Bool(true))]);
    assert_eq!(value(&document, "ScorePerKill"), "722.0");
    let reason = "lifetime of the bot";
    assert_entry(&report, &source, Outcome::Approximated, reason);
    let (_, report) = convert(&[(key, Value::Bool(true))]);
    let reason = "no effect without ScorePerKill";
    assert_entry(&report, &source, Outcome::NotConverted, reason);
}

/// Equal points for all hits are copied. Otherwise the points for the body
/// count for bots without a head, or the ones for the head if nothing else does.
#[test]
fn hit_points_need_one_value() {
    let hits = |body, head| {
        vec![
            ("ScorePerBodyHit", Value::Float(body)),
            ("ScorePerHeadshot", Value::Float(head)),
        ]
    };
    let (document, report) = convert(&hits(5.0, 5.0));
    assert_eq!(value(&document, "ScorePerHit"), "5.0");
    assert_entry(&report, "ScorePerBodyHit=5", Outcome::Converted, "");
    assert_entry(&report, "ScorePerHeadshot=5", Outcome::Converted, "");
    let (document, report) = convert(&hits(4.0, 8.0));
    assert_eq!(value(&document, "ScorePerHit"), "4.0");
    assert_entry(&report, "ScorePerHeadshot=8", Outcome::Converted, "");
    let only = ("OnlyHeadshot?", Value::Bool(true));
    let (document, report) = convert(&[hits(4.0, 8.0), vec![only.clone()]].concat());
    assert_eq!(value(&document, "ScorePerHit"), "8.0");
    let reason = "some bots have no head";
    assert_entry(&report, "OnlyHeadshot?=true", Outcome::Approximated, reason);
    let (document, report) = convert(&[only]);
    assert_eq!(value(&document, "ScorePerHit"), "0.0");
    assert_entry(&report, "OnlyHeadshot?=true", Outcome::Approximated, reason);
}

/// Points with a fraction are rounded like in Aimbeast, even to nothing.
#[test]
fn fractional_points_are_rounded() {
    for (points, expected) in [(2.5, "3.0"), (1.25, "1.0"), (0.25, "0.0")] {
        let (document, report) = convert(&[("ScorePerKill", Value::Float(points))]);
        assert_eq!(value(&document, "ScorePerKill"), expected);
        let source = format!("ScorePerKill={points}");
        assert_entry(&report, &source, Outcome::Approximated, "whole numbers");
    }
}

/// The score has the square root of the accuracy, whichever slot it is in, and the accuracy itself
/// if it is in both.
#[test]
fn accuracy_becomes_a_multiplier() {
    let slots = ["PrimaryScoreMultiplier", "SecondaryScoreMultiplier"];
    for key in slots {
        let (document, report) = convert(&[(key, text("accuracy"))]);
        assert_eq!(value(&document, "ScoreMultAccuracy"), "true");
        assert_eq!(value(&document, "MultSqrtAcc"), "true");
        let source = format!("{key}=accuracy");
        assert_entry(&report, &source, Outcome::Converted, "");
    }
    let (document, report) = convert(&slots.map(|key| (key, text("ACCURACY"))));
    assert_eq!(value(&document, "ScoreMultAccuracy"), "true");
    assert_eq!(value(&document, "MultSqrtAcc"), "false");
    for key in slots {
        let source = format!("{key}=ACCURACY");
        assert_entry(&report, &source, Outcome::Converted, "");
    }
}

/// Multipliers that KovaaKs does not have are reported, and change nothing.
#[test]
fn other_multipliers_are_reported() {
    let (plain, _) = convert(&[]);
    for (name, reason) in [
        ("CRITICAL RATE", "no such score multiplier"),
        ("DAMAGE DONE", "no such score multiplier"),
        ("KILLS/DEATHS", "no such score multiplier"),
        ("TIME REMAINING", "not multiply by it"),
        ("LUCK", "does not know this multiplier"),
    ] {
        let (document, report) = convert(&[("PrimaryScoreMultiplier", text(name))]);
        assert_eq!(document, plain, "{name}");
        let source = format!("PrimaryScoreMultiplier={name}");
        assert_entry(&report, &source, Outcome::NotConverted, reason);
    }
}

/// The time left becomes points if only kills score and a number of them ends
/// the run.
#[test]
fn time_left_needs_a_race() {
    let race = vec![
        ("ScorePerKill", Value::Float(10.0)),
        ("PrimaryScoreMultiplier", text("TIME REMAINING")),
        ("KillLimit?", Value::Bool(true)),
        ("KillLimit", Value::Float(20.0)),
    ];
    let (document, report) = convert(&race);
    assert_eq!(value(&document, "ScorePerTime"), "1.0");
    assert_eq!(value(&document, "ScorePerKill"), "0.0");
    let source = "PrimaryScoreMultiplier=TIME REMAINING";
    assert_entry(&report, source, Outcome::Approximated, "same order");
    let bonus = event("ON KILL", 1.0, "POINTS BONUS", 5);
    for other in [
        vec![("ScorePerBodyHit", Value::Float(1.0))],
        vec![("ScoringSystem", text("DISTANCE TRAVELED"))],
        vec![("DivideByLifetime(ScorePerKill)", Value::Bool(true))],
        events(1, vec![bonus]),
    ] {
        let (document, report) = convert(&[race.clone(), other].concat());
        assert_eq!(value(&document, "ScorePerTime"), "0.0");
        assert_eq!(value(&document, "ScorePerKill"), "10.0");
        let reason = "not multiply by it";
        assert_entry(&report, source, Outcome::NotConverted, reason);
    }
}

/// A whole number of kills ends a run. Aimbeast never reaches any other limit.
#[test]
fn kill_limit_must_be_whole() {
    let limit = |on, kills| {
        convert(&[
            ("KillLimit?", Value::Bool(on)),
            ("KillLimit", Value::Float(kills)),
        ])
    };
    let key = "EndChallengeAfterKills";
    let (document, report) = limit(true, 5.0);
    assert_eq!(value(&document, key), "5.0");
    assert_entry(&report, "KillLimit=5", Outcome::Converted, "");
    for kills in [0.0, 2.5] {
        let (document, report) = limit(true, kills);
        assert_eq!(value(&document, key), "0.0");
        let reason = "no run reaches";
        assert_entry(&report, "KillLimit?=true", Outcome::NotConverted, reason);
    }
    let (document, report) = limit(false, 5.0);
    assert_eq!(value(&document, key), "0.0");
    let reason = "no effect without KillLimit?";
    assert_entry(&report, "KillLimit=5", Outcome::NotConverted, reason);
}

/// A run that ends after some misses has a weapon that kills the player at each of them, and as many
/// lives, unless a death ends the run anyway.
#[test]
fn misses_cost_lives() {
    let source = "EndGameOnMiss?=true";
    for (count, ends, lives, reason) in [
        (1.0, "RESPAWN", "1", "a shot that misses explodes"),
        (3.7, "RESPAWN", "3", "puts the player back"),
        (3.0, "END SESSION", "1", "puts the player back"),
    ] {
        let (document, report) = convert(&[
            ("EndGameOnMiss?", Value::Bool(true)),
            ("EndGameOnMissCount", Value::Float(count)),
            ("OnPlayerDeath", text(ends)),
        ]);
        assert_eq!(value(&document, "PlayerMaxLives"), lives);
        assert_entry(&report, source, Outcome::Approximated, reason);
        let settings = document.sections.iter().flat_map(|section| &section.lines);
        let settings = Vec::from_iter(settings.filter_map(|line| match line {
            Line::Pair { key, value } => Some((&**key, &**value)),
            _ => None,
        }));
        for expected in [
            ("Type", "Projectile"),
            ("Explosive", "true"),
            ("ExplodesOnContactWithEnemy", "false"),
            ("SelfDamageMultiplier", "10.0"),
        ] {
            assert!(settings.contains(&expected), "{expected:?}");
        }
        assert!(!settings.contains(&("InvinciblePlayer", "true")));
        let is_named = report.to_string().contains("whatever takes the last one");
        assert_eq!(is_named, ends == "RESPAWN");
    }
}

/// Points for reloads are copied as the game rounds them, and one below 0 takes nothing.
#[test]
fn reloads_take_points() {
    let key = "ScorePenaltyPerWeaponReload";
    for (points, expected) in [(25.0, "25.0"), (2.6, "3.0"), (-4.0, "0.0")] {
        let (document, report) = convert(&[(key, Value::Float(points))]);
        assert_eq!(value(&document, "ScoreLossPerReload"), expected);
        let text = report.to_string();
        assert_eq!(text.contains("below zero"), points > 0.0, "{text}");
    }
}

/// Each changed setting of the penalty for strafes is in the report, and the usual ones are not.
#[test]
fn strafe_penalties_are_reported() {
    let reason = "scoring system are not converted yet";
    let system = ("ScoringSystem", text("MOVEMENT PENALTY (L/R)"));
    let usual = ("StrafeMovementSpeedThreshold", Value::Float(0.9999));
    let penalty = ("MP_PointsPenalty", Value::Float(9.0));
    let (_, report) = convert(&[system, usual, penalty]);
    let source = "ScoringSystem=MOVEMENT PENALTY (L/R)";
    assert_entry(&report, source, Outcome::NotConverted, reason);
    assert_entry(&report, "MP_PointsPenalty=9", Outcome::NotConverted, reason);
    let text = report.to_string();
    assert!(!text.contains("StrafeMovementSpeedThreshold"), "{text}");
}

/// Events that always take points for a miss add up.
#[test]
fn miss_events_take_points() {
    let all = vec![
        event("ON MISS", 1.0, "POINTS PENALTY", 5),
        event("ON MISS", 1.0, "points penalty", 2),
        event("ON MISS", 1.0, "POINTS PENALTY", 100),
    ];
    let (document, report) = convert(&events(2, all.clone()));
    assert_eq!(value(&document, "ScoreLossPerMiss"), "7.0");
    let source = "event 1: ON MISS, POINTS PENALTY 5";
    assert_entry(&report, source, Outcome::Approximated, "below zero");
    assert!(!report.to_string().contains("event 3"), "{report}");
    let mut off = events(2, all);
    off[0].1 = Value::Bool(false);
    let (document, report) = convert(&off);
    assert_eq!(value(&document, "ScoreLossPerMiss"), "0.0");
    let reason = "no effect without Enable Events?";
    assert_entry(&report, "Events=3 entries", Outcome::NotConverted, reason);
}

/// Other events are reported, and change nothing.
#[test]
fn other_events_are_reported() {
    let (plain, _) = convert(&[]);
    for (trigger, chance, effect, amount) in [
        ("on miss", 1.0, "POINTS PENALTY", 5),
        ("ON MISS", 0.5, "POINTS PENALTY", 5),
        ("ON KILL", 1.0, "POINTS PENALTY", 5),
        ("ON MISS", 1.0, "POINTS BONUS", 5),
        ("ON MISS", 1.0, "POINTS PENALTY", -5),
        ("TIMER", 1.0, "CYCLE BOTS", 0),
    ] {
        let event = event(trigger, chance, effect, amount);
        let (document, report) = convert(&events(1, vec![event]));
        assert_eq!(document, plain, "{trigger} {effect}");
        let source = format!("event 1: {trigger}, {effect} {amount}");
        let reason = "not converted yet";
        assert_entry(&report, &source, Outcome::NotConverted, reason);
    }
}

/// Records without an equivalent are reported, and change nothing.
#[test]
fn records_without_equivalent_are_reported() {
    let (plain, _) = convert(&[]);
    for (name, value, shown, reason) in [
        ("ScoringSystem", text("X"), "X", "extra points"),
        (
            "MapScale",
            Value::Float(0.5),
            "0.5",
            "no effect in the game",
        ),
        (
            "CustomSpawnDelay",
            Value::Float(2.0),
            "2",
            "no effect without",
        ),
        ("HFOVRangeMin", Value::Float(98.0), "98", "no effect"),
        (
            "StrafeMovementSpeedThreshold",
            Value::Float(0.5),
            "0.5",
            "no effect while ScoringSystem is NORMAL",
        ),
        ("Difficulty", text("HARD"), "HARD", "only describes"),
        (
            "Mystery",
            Value::Raw(vec![1, 2]),
            "2 unknown bytes",
            "not known",
        ),
    ] {
        let (document, report) = convert(&[(name, value)]);
        assert_eq!(document, plain, "{name}");
        let source = format!("{name}={shown}");
        assert_entry(&report, &source, Outcome::NotConverted, reason);
    }
}

/// Both games limit the same horizontal angle, so it is copied. Without the
/// switch it has no effect. A limit that the file lacks is 0 (`AB_C_Trainer` 1538).
#[test]
fn field_of_view_is_copied() {
    let keys = ["LockFOVRange", "LockedFOVMin", "LockedFOVMax"];
    let (document, report) = convert(&[
        ("FixedHFOVRange?", Value::Bool(true)),
        ("HFOVRangeMin", Value::Float(98.0)),
        ("HFOVRangeMax", Value::Float(103.5)),
    ]);
    let found = keys.map(|key| value(&document, key));
    assert_eq!(found, ["true", "98.0", "103.5"]);
    assert_eq!(value(&document, "LockedFOVScale"), "Clamped Horizontal");
    assert_entry(&report, "FixedHFOVRange?=true", Outcome::Converted, "");
    assert_entry(&report, "HFOVRangeMin=98", Outcome::Converted, "");
    let (document, _) = convert(&[("FixedHFOVRange?", Value::Bool(true))]);
    let found = keys.map(|key| value(&document, key));
    assert_eq!(found, ["true", "0.0", "0.0"]);
}

/// Defaults are counted, in both spellings of a record.
#[test]
fn defaults_are_counted() {
    let (_, report) = convert(&[
        ("KillLimit", Value::Float(50.0)),
        ("OnPlayerDeath", text("Respawn")),
        ("SpawnOverlapProtectionBoxScale", Value::Vector([0.0; 3])),
        ("Cycle Bot Profiles Only With Events?", Value::Bool(false)),
    ]);
    assert_eq!(report.defaults, 6, "{report}");
}

/// Numbers that the games cannot use are replaced by defaults.
#[test]
fn bad_numbers_are_replaced() {
    let (good, _) = convert(&[]);
    for (name, number, shown) in [
        ("TimeLimit", 0.0, "0"),
        ("TimeLimit", f32::NAN, "NaN"),
        ("TimeScale", 0.0, "0"),
        ("TimeScale", f32::INFINITY, "inf"),
        ("ScorePerKill", -1.0, "-1"),
    ] {
        let (document, report) = convert(&[(name, Value::Float(number))]);
        assert_eq!(document, good, "{name}");
        let source = format!("{name}={shown}");
        let reason = "not a usable number";
        assert_entry(&report, &source, Outcome::NotConverted, reason);
    }
}

/// The names of the character, map and bots are copied. Plain ones stand for the
/// files that are missing.
#[test]
fn names_are_copied() {
    let bots = ["X;1", "y", "x;1"].map(|name| name.into());
    let (document, report) = convert(&[
        ("CharacterProfile", text("V1.5")),
        ("Map", text("A.b\r\nc")),
        ("Bots", Value::Strs(bots.to_vec())),
        ("BotsWeight", Value::Floats(vec![1.0, 1.0, 2.0])),
        ("BotNumber", Value::Int(4)),
        ("SpawnOverlapProtectionTime", Value::Float(1.0)),
    ]);
    for (key, expected) in [
        ("PlayerCharacters", "V1.5"),
        ("PlayerProfile", "V1.5"),
        ("MapName", "A.b__c.json"),
        ("AddedBots", "Bots.rot;Bots.rot;Bots.rot;Bots.rot"),
        ("BotCharacters", "X_1.bot;y.bot;Bots.rot"),
        ("BotMaxLives", "0;0;0;0"),
        ("BotTeams", "2;2;2;2"),
    ] {
        assert_eq!(value(&document, key), expected, "{key}");
    }
    for (source, reason) in [
        ("V1.5.char", "not found"),
        ("A.bc.map", "no file can have this name"),
        ("X;1.bot", "not found"),
        ("y.bot", "not found"),
    ] {
        assert_entry(&report, source, Outcome::Approximated, reason);
    }
    for source in ["CharacterProfile=V1.5", "Map=A.bc"] {
        assert_entry(&report, source, Outcome::Converted, "");
    }
    let reason = "blocks the spawn points";
    assert_entry(&report, "Bots=X;1;y;x;1", Outcome::Approximated, reason);
}

/// Bots appear at random by their weight, or in their order. Unusable weights
/// mean that the first bot is the only one.
#[test]
fn bots_share_the_slots() {
    let share = |count, weights: &[f32], in_turn| {
        let bots = ["A", "B", "A"].map(|name| name.into());
        let (document, _) = convert(&[
            ("Bots", Value::Strs(bots.to_vec())),
            ("BotsWeight", Value::Floats(weights.to_vec())),
            ("BotNumber", Value::Int(count)),
            ("SpawnInOrderBots?", Value::Bool(in_turn)),
        ]);
        let mut sections = document.sections.iter();
        let rotation = sections.find(|section| section.name == "Bot Rotation Profile");
        let lines = rotation.map_or(&[][..], |rotation| &rotation.lines);
        let lines = lines.iter().map(ToString::to_string).collect::<Vec<_>>();
        (value(&document, "AddedBots").to_owned(), lines.join(" "))
    };
    let (slots, rotation) = share(2, &[1.0, 2.0, 2.5], false);
    assert_eq!(slots, "Bots.rot;Bots.rot");
    let expected = "ProfileNames=A;B ProfileWeights=3.5;2.0 Randomized=true";
    assert!(rotation.contains(expected), "{rotation}");
    let (slots, rotation) = share(1, &[], true);
    assert_eq!(slots, "Bots.rot");
    let expected = "ProfileNames=A;B;A ProfileWeights=1.0;1.0;1.0 Randomized=false";
    assert!(rotation.contains(expected), "{rotation}");
    for weights in [&[][..], &[3.0], &[0.0; 3], &[f32::NAN; 3], &[-1.0; 3]] {
        let expected = ("A.bot;A.bot".to_owned(), String::new());
        assert_eq!(share(2, weights, false), expected);
    }
}

/// Bots that each appear once in a round become a rotation without repeats, whatever their weights and their
/// order say (`AI_Spawner_Manager`, offsets 1510 to 2740).
#[test]
fn rounds_become_a_rotation() {
    let bots = ["A", "B", "A"].map(|name| name.into());
    let (document, report) = convert(&[
        ("Bots", Value::Strs(bots.to_vec())),
        ("BotsWeight", Value::Floats(vec![1.0, 0.0, 2.0])),
        ("BotNumber", Value::Int(2)),
        ("SpawnInOrderBots?", Value::Bool(true)),
        ("CycleBotProfiles?", Value::Bool(true)),
        ("OnBotCycleFinished", text("RESET CYCLE")),
    ]);
    assert_eq!(value(&document, "AddedBots"), "Bots.rot;Bots.rot");
    let mut sections = document.sections.iter();
    let rotation = sections.find(|section| section.name == "Bot Rotation Profile");
    let lines = rotation.expect("there is a rotation").lines.iter();
    let lines = lines.map(ToString::to_string).collect::<Vec<_>>().join(" ");
    let expected =
        "ProfileNames=A;B;A ProfileWeights=1.0;1.0;1.0 Randomized=true AllowRepeatEntries=false";
    assert!(lines.contains(expected), "{lines}");
    let report = report.to_string();
    assert!(
        report.contains("goes through all bots by itself"),
        "{report}"
    );
}

/// An absurd number of bots does not make an absurd file.
#[test]
fn the_number_of_bots_is_limited() {
    let (document, report) = convert(&[("BotNumber", Value::Int(i32::MAX))]);
    assert_eq!(value(&document, "AddedBots").split(';').count(), 1000);
    let source = format!("BotNumber={}", i32::MAX);
    assert_entry(&report, &source, Outcome::Approximated, "at most 1000");
}

/// A scenario without a time limit, time scale, player, map or bots cannot be
/// converted.
#[test]
fn missing_records_are_errors() {
    let without = |key| {
        let records = needed().into_iter();
        records.filter(move |(name, _)| *name != key)
    };
    for (key, _) in needed() {
        let error = try_convert(without(key).collect(), &find_nothing, Options::default())
            .expect_err("a record is missing");
        assert_eq!(error, format!("the scenario has no {key}"));
    }
    for (key, value) in [
        ("Map", text("")),
        ("CharacterProfile", text("")),
        ("Bots", Value::Strs(vec!["".into()])),
        ("BotNumber", Value::Int(0)),
    ] {
        let records = without(key).chain([(key, value)]).collect();
        let error =
            try_convert(records, &find_nothing, Options::default()).expect_err("a record is empty");
        assert_eq!(error, format!("the scenario has no {key}"));
    }
}

/// A scenario whose runs all score 0 is reported.
#[test]
fn missing_points_are_reported() {
    let reason = "every run scores 0";
    let (_, report) = convert(&[("ScoringSystem", text("DISTANCE TRAVELED"))]);
    assert_entry(&report, "the score", Outcome::NotConverted, reason);
    let (_, report) = convert(&[("ScorePerKill", Value::Float(1.0))]);
    assert!(!report.to_string().contains(reason), "{report}");
}

/// The written text ends its lines and formats its numbers like the game.
#[test]
fn output_looks_like_the_game() {
    let (document, _) = convert(&[
        ("TimeScale", Value::Float(0.1)),
        ("ScorePerKill", Value::Float(1_000_000.0)),
    ]);
    let text = document.to_string();
    for part in [
        "Name=File\r\nPlayerCharacters=Me\r\n",
        "\r\nTimescale=0.1\r\n",
        "\r\nScorePerKill=1000000.0\r\n",
        "\r\nScenarioVersion=Initial\r\n\r\n[Aim Profile]\r\nName=Default\r\n",
        "\r\n\r\n[Map Data]\r\n{\r\n    \"materialSets\": [\r\n        {\r\n",
    ] {
        assert!(text.contains(part), "{text}");
    }
}
