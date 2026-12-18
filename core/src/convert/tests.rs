//! Tests for the conversion, one rule at a time.

use super::*;
use crate::formats::aimbeast::{Scenario, TagValue, Value};

/// Settings that a scenario needs, all others missing.
const NAMES: &str = "PlayerProfile=Me\nAddedBots=A.bot\nMapName=Box.map\n";

/// Profiles of a player with one weapon that always does 4 damage.
const PLAYER: &str = "[Character Profile]\nName=Me\nWeaponProfileNames=Gun;;\n\
     AbilityProfileNames=;;\n[Weapon Profile]\nName=Gun\nDamagePerShot=4.0\n\
     DamageAtMaxRange=4.0\nHeadshotCapable=true\nHeadshotMultiplier=2.0\n";

/// Parses a scenario from its settings and sections.
fn document(settings: &str, sections: &str) -> Document {
    let text = format!("{settings}{sections}[Map Data]\nreflex map version 8");
    Document::parse(&text).expect("the scenario is valid")
}

/// Converts settings together with the needed names.
fn convert(settings: &str) -> (Scenario, Report) {
    convert_with(settings, "")
}

/// Converts settings and sections together with the needed names.
fn convert_with(settings: &str, sections: &str) -> (Scenario, Report) {
    let document = document(&format!("{NAMES}{settings}"), sections);
    kovaaks_to_aimbeast(&document).expect("the names are there")
}

/// Returns the value of a record.
fn value<'a>(scenario: &'a Scenario, name: &str) -> &'a Value {
    let mut records = scenario.records.iter();
    let record = records.find(|record| record.name.to_string() == name);
    &record.expect("the record exists").value
}

/// Returns the value of a number record.
fn float(scenario: &Scenario, name: &str) -> f32 {
    match value(scenario, name) {
        Value::Float(number) => *number,
        other => panic!("{name} is {other:?}"),
    }
}

/// Returns the points for a kill, a body hit and a headshot.
fn points(scenario: &Scenario) -> [f32; 3] {
    ["ScorePerKill", "ScorePerBodyHit", "ScorePerHeadshot"].map(|name| float(scenario, name))
}

/// Returns both score multipliers.
fn multipliers(scenario: &Scenario) -> [Value; 2] {
    ["PrimaryScoreMultiplier", "SecondaryScoreMultiplier"].map(|name| value(scenario, name).clone())
}

/// Returns the trigger and the penalty of the first event, if events are on.
fn first_event(scenario: &Scenario) -> Option<(String, i32)> {
    let (Value::Bool(true), Value::Structs(events)) =
        (value(scenario, "Enable Events?"), value(scenario, "Events"))
    else {
        return None;
    };
    let event = events.elements.first()?;
    let (TagValue::Str(trigger), TagValue::Structs(effects)) =
        (&event.first()?.value, &event.last()?.value)
    else {
        return None;
    };
    match effects.elements.first()?.last()?.value {
        TagValue::Int(penalty) => Some((trigger.to_string(), penalty)),
        _ => None,
    }
}

/// Returns the entries that have a source with this text, as outcome and
/// reasons.
fn entries(report: &Report, source: &str) -> Vec<(Outcome, String)> {
    let found = report
        .entries
        .iter()
        .filter(|entry| entry.sources.iter().any(|found| found == source));
    found
        .map(|entry| (entry.outcome(), entry.reasons.join("; ")))
        .collect()
}

/// Asserts that a source has one entry with this outcome, whose reasons
/// contain a text.
#[track_caller]
fn assert_entry(report: &Report, source: &str, outcome: Outcome, reason: &str) {
    let found = entries(report, source);
    assert_eq!(found.len(), 1, "{source} in {report}");
    assert_eq!(found[0].0, outcome, "{source} in {report}");
    assert!(found[0].1.contains(reason), "{source} in {report}");
}

/// The time settings are copied. The challenge mode is not in the file.
#[test]
fn session_settings_are_copied() {
    let (scenario, report) = convert("IsChallenge=true\nTimelimit=45.0\nTimescale=1.0\n");
    assert_eq!(float(&scenario, "TimeLimit"), 45.0);
    assert_eq!(float(&scenario, "TimeScale"), 1.0);
    assert_eq!(value(&scenario, "InfiniteTime?"), &Value::Bool(false));
    assert_entry(&report, "Timelimit=45.0", Outcome::Converted, "");
    let reason = "chooses challenge mode";
    assert_entry(&report, "IsChallenge=true", Outcome::NotConverted, reason);
}

/// Missing session settings get the defaults of KovaaKs.
#[test]
fn missing_settings_use_defaults() {
    let (scenario, report) = convert("");
    assert_eq!(float(&scenario, "TimeLimit"), 60.0);
    assert_eq!(float(&scenario, "TimeScale"), 1.0);
    assert_eq!(value(&scenario, "KillLimit?"), &Value::Bool(false));
    assert_eq!(report.defaults, 0);
}

/// Another time scale keeps the time limit, with a warning.
#[test]
fn time_scale_makes_the_time_limit_uncertain() {
    let (scenario, report) = convert("Timelimit=30\nTimescale=0.5\n");
    assert_eq!(float(&scenario, "TimeLimit"), 30.0);
    assert_eq!(float(&scenario, "TimeScale"), 0.5);
    let reason = "scaled seconds";
    assert_entry(&report, "Timelimit=30", Outcome::Approximated, reason);
}

/// A huge time limit means that there is none, and a fraction is cut off.
#[test]
fn unusual_time_limits_are_reported() {
    let (scenario, report) = convert("Timelimit=100000.0\n");
    assert_eq!(value(&scenario, "InfiniteTime?"), &Value::Bool(true));
    assert_entry(&report, "Timelimit=100000.0", Outcome::Converted, "");
    let (scenario, report) = convert("Timelimit=99999.5\n");
    assert_eq!(value(&scenario, "InfiniteTime?"), &Value::Bool(false));
    let reason = "whole seconds";
    assert_entry(&report, "Timelimit=99999.5", Outcome::Approximated, reason);
}

/// Points for kills and hits are copied. Headshots score like other hits.
#[test]
fn kill_and_hit_points_are_copied() {
    let (scenario, report) = convert("ScorePerKill=10\nScorePerHit=3\n");
    assert_eq!(points(&scenario), [10.0, 3.0, 3.0]);
    let flag = value(&scenario, "DivideByLifetime(ScorePerKill)");
    assert_eq!(flag, &Value::Bool(false));
    assert_entry(&report, "ScorePerKill=10", Outcome::Converted, "");
    let converted = (Outcome::Converted, String::new());
    let expected = [converted.clone(), converted];
    assert_eq!(entries(&report, "ScorePerHit=3"), expected);
}

/// Points for damage become points for hits with the weapon's damage.
#[test]
fn damage_points_use_the_weapon() {
    let settings = "ScorePerHit=1\nScorePerDamage=0.5\n";
    let (scenario, report) = convert_with(settings, PLAYER);
    assert_eq!(points(&scenario), [0.0, 3.0, 5.0]);
    let converted = (Outcome::Converted, String::new());
    let expected = [converted.clone(), converted];
    assert_eq!(entries(&report, "ScorePerDamage=0.5"), expected);
    let body_only = PLAYER.replace("HeadshotCapable=true", "HeadshotCapable=false");
    let (scenario, _) = convert_with(settings, &body_only);
    assert_eq!(points(&scenario), [0.0, 3.0, 3.0]);
}

/// Profile names may differ in case, but an exact match wins.
#[test]
fn profiles_are_found_like_in_kovaaks() {
    let decoy = "[Weapon Profile]\nName=GUN\nDamagePerShot=9\n";
    let (scenario, _) = convert_with("ScorePerDamage=1\n", &format!("{decoy}{PLAYER}"));
    assert_eq!(points(&scenario), [0.0, 4.0, 8.0]);
    let renamed = PLAYER
        .replace("Name=Gun", "Name=gun")
        .replace("Name=Me", "Name=ME");
    let (scenario, _) = convert_with("ScorePerDamage=1\n", &renamed);
    assert_eq!(points(&scenario), [0.0, 4.0, 8.0]);
}

/// Without one fixed damage, each hit counts as 1 damage.
#[test]
fn unclear_damage_counts_as_one() {
    let changes = [
        ("Name=Me", "Name=You"),
        ("Name=Gun", "Name=Bow"),
        ("=Gun;;", "=Gun;Bow;"),
        ("=Gun;;", "=;;"),
        ("AbilityProfileNames=;;", "AbilityProfileNames=Dash.abmov;"),
        ("DamagePerShot=4.0", "DamagePerShot=much"),
        ("DamageAtMaxRange=4.0", "DamageAtMaxRange=1.0"),
        (
            "DamageAtMaxRange=4.0",
            "DamageAtMaxRange=1.0\nDamageFalloffStartDistance=3000",
        ),
        ("HeadshotMultiplier=2.0", "HeadshotMultiplier=big"),
        ("Name=Gun", "Name=Gun\nExplosive=true"),
        ("Name=Gun", "Name=Gun\nCategory=Charge"),
        ("Name=Gun", "Name=Gun\nAlsoShoot=Bow"),
        ("Name=Gun", "Name=Gun\nADSShoot=Bow"),
    ];
    for (from, to) in changes {
        let (scenario, report) = convert_with("ScorePerDamage=2\n", &PLAYER.replace(from, to));
        assert_eq!(points(&scenario), [0.0, 2.0, 2.0], "{to}");
        let found = entries(&report, "ScorePerDamage=2");
        assert_eq!(found.len(), 2, "{to}");
        assert!(found[0].1.contains("counts as 1 damage"), "{to}");
    }
}

/// Damage that is only lost out of reach does not matter.
#[test]
fn distant_damage_loss_is_ignored() {
    let far = "DamageAtMaxRange=1.0\nDamageFalloffStartDistance=100000";
    let player = PLAYER.replace("DamageAtMaxRange=4.0", far);
    let (scenario, _) = convert_with("ScorePerDamage=1\n", &player);
    assert_eq!(points(&scenario), [0.0, 4.0, 8.0]);
}

/// A killing hit scores in full, which is only reported if it matters.
#[test]
fn over_damage_is_reported() {
    let (_, report) = convert_with("ScorePerDamage=1\nEnableOverDamage=false\n", PLAYER);
    let found = entries(&report, "EnableOverDamage=false");
    assert_eq!(found.len(), 2);
    assert!(found[0].1.contains("scores in full"));
    let (_, report) = convert("ScorePerKill=1\nEnableOverDamage=false\n");
    let source = "EnableOverDamage=false";
    let reason = "no effect without ScorePerDamage";
    assert_entry(&report, source, Outcome::NotConverted, reason);
}

/// All points grow by the smallest factor that makes them whole.
#[test]
fn fractional_points_are_scaled() {
    for (settings, expected, factor) in [
        (
            "ScorePerKill=10\nScorePerHit=0.2\n",
            [100.0, 2.0, 2.0],
            "by 10 to",
        ),
        (
            "ScorePerKill=2\nScorePerHit=0.25\n",
            [200.0, 25.0, 25.0],
            "by 100 to",
        ),
        ("ScorePerKill=0.125\n", [125.0, 0.0, 0.0], "by 1000 to"),
    ] {
        let (scenario, report) = convert(settings);
        assert_eq!(points(&scenario), expected);
        let text = report.to_string();
        assert!(text.contains(factor), "{report}");
        assert!(!text.contains("rounds the points"), "{report}");
    }
    let (_, report) = convert("ScorePerKill=10\n");
    assert!(!report.to_string().contains("multiplied by"), "{report}");
}

/// Points that no allowed factor makes whole are rounded, with a warning.
#[test]
fn unscalable_points_are_reported() {
    let (scenario, report) = convert("ScorePerKill=0.0625\n");
    assert_eq!(points(&scenario), [62.5, 0.0, 0.0]);
    let found = entries(&report, "ScorePerKill=0.0625");
    let rounded = |(outcome, reason): &(Outcome, String)| {
        *outcome == Outcome::Approximated && reason.contains("rounds the points")
    };
    assert!(found.iter().any(rounded), "{report}");
}

/// The accuracy multiplies the score, also in place of its square root.
#[test]
fn accuracy_becomes_a_multiplier() {
    let kill = "ScorePerKill=1\n";
    let (scenario, report) = convert(&format!("{kill}ScoreMultAccuracy=true\n"));
    assert_eq!(
        multipliers(&scenario),
        [Value::Str("ACCURACY".into()), Value::Str("NONE".into())]
    );
    assert_entry(&report, "ScoreMultAccuracy=true", Outcome::Converted, "");
    let root = format!("{kill}ScoreMultAccuracy=true\nMultSqrtAcc=true\n");
    let (scenario, report) = convert(&root);
    assert_eq!(multipliers(&scenario)[0], Value::Str("ACCURACY".into()));
    let reason = "square root";
    assert_entry(&report, "MultSqrtAcc=true", Outcome::Approximated, reason);
    let (scenario, report) = convert(&format!("{kill}MultSqrtAcc=true\n"));
    assert_eq!(multipliers(&scenario)[0], Value::Str("NONE".into()));
    let reason = "no effect without ScoreMultAccuracy";
    assert_entry(&report, "MultSqrtAcc=true", Outcome::NotConverted, reason);
}

/// Only a positive number of kills ends a run, rounded up to a whole one.
#[test]
fn kill_limit_is_rounded_up() {
    let (scenario, report) = convert("EndChallengeAfterKills=29.5\n");
    assert_eq!(value(&scenario, "KillLimit?"), &Value::Bool(true));
    assert_eq!(float(&scenario, "KillLimit"), 30.0);
    let source = "EndChallengeAfterKills=29.5";
    assert_entry(&report, source, Outcome::Converted, "");
    let (scenario, report) = convert("EndChallengeAfterKills=0.0\n");
    assert_eq!(value(&scenario, "KillLimit?"), &Value::Bool(false));
    assert_eq!(report.defaults, 1);
}

/// Points for the time left become a multiplier if all runs end at the same
/// number of kills.
#[test]
fn time_points_need_a_kill_limit() {
    let race = "ScorePerTime=5\nEndChallengeAfterKills=20\n";
    let time_left = Value::Str("TIME REMAINING".into());
    let (scenario, report) = convert(race);
    assert_eq!(points(&scenario), [1.0, 0.0, 0.0]);
    assert_eq!(multipliers(&scenario)[0], time_left);
    let reason = "ranks finished runs";
    assert_entry(&report, "ScorePerTime=5", Outcome::Approximated, reason);
    let (scenario, report) = convert("ScorePerTime=5\n");
    assert_eq!(points(&scenario), [0.0; 3]);
    assert_eq!(multipliers(&scenario)[0], Value::Str("NONE".into()));
    let reason = "end at a number of kills";
    assert_entry(&report, "ScorePerTime=5", Outcome::NotConverted, reason);
    let (scenario, _) = convert(&format!("{race}ScoreMultAccuracy=true\n"));
    let expected = [Value::Str("ACCURACY".into()), time_left];
    assert_eq!(multipliers(&scenario), expected);
}

/// Points for the time left are dropped if anything else gives points.
#[test]
fn time_points_do_not_mix_with_others() {
    for other in [
        "ScorePerKill=1",
        "ScorePerHit=1",
        "ScorePerDamage=1",
        "ScorePerMidairDirect=1",
        "ScorePerAnyDirect=1",
        "ScorePerDistance=1",
        "MBSEnable=true",
    ] {
        let settings = format!("ScorePerTime=5\nEndChallengeAfterKills=20\n{other}\n");
        let (scenario, report) = convert(&settings);
        assert_eq!(multipliers(&scenario)[0], Value::Str("NONE".into()));
        let reason = "other points";
        assert_entry(&report, "ScorePerTime=5", Outcome::NotConverted, reason);
    }
}

/// A miss penalty becomes an event and is scaled like the other points.
#[test]
fn miss_penalty_becomes_an_event() {
    let (scenario, report) = convert("ScorePerHit=1\nScoreLossPerMiss=0.5\n");
    assert_eq!(points(&scenario), [0.0, 10.0, 10.0]);
    assert_eq!(first_event(&scenario), Some(("ON MISS".to_owned(), 5)));
    let reason = "never lets the score fall below zero";
    assert!(report.to_string().contains(reason), "{report}");
    let (scenario, _) = convert("ScorePerHit=1\n");
    assert_eq!(first_event(&scenario), None);
    let race = "ScorePerTime=5\nEndChallengeAfterKills=20\nScoreLossPerMiss=1\n";
    let (scenario, report) = convert(race);
    assert_eq!(first_event(&scenario), None);
    let reason = "from the time left";
    assert_entry(&report, "ScoreLossPerMiss=1", Outcome::NotConverted, reason);
}

/// Settings without an equivalent are reported, and change nothing.
#[test]
fn settings_without_equivalent_are_reported() {
    let (plain, _) = convert("ScorePerKill=1\n");
    for (setting, reason) in [
        ("ScoreToWin=1.0", "ignored"),
        ("ScoreMultDamageEfficiency=true", "multiplier"),
        ("ScoreMultKillEfficiency=true", "multiplier"),
        ("EndChallengeAfterDamage=100", "amount of damage"),
        ("ScoreLossPerDamageTaken=1", "take points away"),
        ("ScoreLossPerDeath=1", "take points away"),
        ("ScoreLossPerMidairDirected=1", "take points away"),
        ("ScoreLossPerAnyDirected=1", "take points away"),
        ("ScoreLossPerReload=1", "take points away"),
        ("OvershotProtectionTimer=0", "overshooting"),
        ("TimeRefilledByKill=1", "add time"),
        ("PlayerMaxLives=1", "lives"),
        ("BotMaxLives=0;3", "lives"),
        ("ScorePerMidairDirect=1", "direct hits"),
        ("ScorePerAnyDirect=1", "direct hits"),
        ("ScorePerDistance=1", "not converted yet"),
        ("MBSEnable=true", "not converted yet"),
        ("LockFOVRange=true", "not converted yet"),
        ("IsTimeDilationActive=true", "adaptive difficulty"),
        ("Mystery=1", "not known"),
    ] {
        let (scenario, report) = convert(&format!("ScorePerKill=1\n{setting}\n"));
        assert_eq!(scenario, plain, "{setting}");
        assert_entry(&report, setting, Outcome::NotConverted, reason);
    }
}

/// Defaults are counted, however they are written.
#[test]
fn defaults_are_counted() {
    let defaults = "Timescale=1\nScoreToWin=0.0\nMBSEnable=False\nBlockCheats=1\n\
                    BotMaxLives=0;0\nDistanceScoreCondition=none\n";
    let (_, report) = convert(defaults);
    assert_eq!(report.defaults, 6, "{report}");
    assert!(!report.to_string().contains("Timescale"), "{report}");
}

/// Numbers that the games cannot use are replaced by defaults.
#[test]
fn bad_numbers_are_replaced() {
    let (good, _) = convert("");
    for setting in [
        "Timelimit=soon",
        "Timelimit=0",
        "Timelimit=-5",
        "Timelimit=",
        "Timescale=0",
        "Timescale=inf",
        "ScorePerKill=NaN",
        "ScorePerKill=1e300",
        "ScorePerHit=-1",
        "EndChallengeAfterKills=-3",
    ] {
        let (scenario, report) = convert(&format!("{setting}\n"));
        assert_eq!(scenario, good, "{setting}");
        let reason = "not a usable number";
        assert_entry(&report, setting, Outcome::NotConverted, reason);
    }
}

/// The last one of repeated keys counts, whatever their case.
#[test]
fn last_repeated_key_counts() {
    let (scenario, report) = convert("ScorePerKill=1\nscoreperkill=7\n");
    assert_eq!(points(&scenario), [7.0, 0.0, 0.0]);
    assert_entry(&report, "ScorePerKill=7", Outcome::Converted, "");
}

/// The names of the character, map and bots are copied without extensions.
#[test]
fn names_are_copied() {
    let bots = "AddedBots=X.bot;y.rot;x.BOT;";
    let names = format!("PlayerProfile=V1.5\nMapName=A.b.JSON\n{bots}\n");
    let result = kovaaks_to_aimbeast(&document(&names, ""));
    let (scenario, report) = result.expect("the names are there");
    for (record, expected) in [
        ("CharacterProfile", Value::Str("V1.5".into())),
        ("Map", Value::Str("A.b".into())),
        ("Bots", Value::Strs(vec!["X".into(), "y".into()])),
        ("BotsWeight", Value::Floats(vec![2.0, 1.0])),
        ("BotsGroups", Value::Ints(vec![1, 1])),
        ("BotNumber", Value::Int(3)),
    ] {
        assert_eq!(value(&scenario, record), &expected, "{record}");
    }
    let reason = "Aimbeast needs one with this name";
    assert_entry(&report, "PlayerProfile=V1.5", Outcome::Approximated, reason);
    assert_entry(&report, "MapName=A.b.JSON", Outcome::Approximated, reason);
    assert_entry(&report, bots, Outcome::Approximated, "rotation");
}

/// A scenario without a player, map or bots cannot be converted.
#[test]
fn missing_names_are_errors() {
    for key in ["PlayerProfile", "AddedBots", "MapName"] {
        let others = NAMES.lines().filter(|line| !line.starts_with(key));
        let missing: String = others.map(|line| format!("{line}\n")).collect();
        let empty = format!("{missing}{key}=\n");
        for settings in [missing, empty] {
            let result = kovaaks_to_aimbeast(&document(&settings, ""));
            assert_eq!(result, Err(MissingKey(key)));
        }
    }
    let message = MissingKey("MapName").to_string();
    assert_eq!(message, "the scenario has no MapName");
}

/// Every section is reported with the names of its profiles.
#[test]
fn sections_are_reported() {
    let sections = format!("{PLAYER}[Bot Profile]\nName=A\n[Mystery]\n[Bot Profile]\nName=B\n");
    let (_, report) = convert_with("", &sections);
    for (section, reason) in [
        ("[Character Profile] Me", "characters are not converted"),
        ("[Weapon Profile] Gun", "weapons are not converted"),
        ("[Bot Profile] A, B", "bots are not converted"),
        ("[Mystery] (no name)", "not known"),
        ("[Map Data]", "maps are not converted"),
    ] {
        assert_entry(&report, section, Outcome::NotConverted, reason);
    }
}

/// A scenario whose runs all score 0 is reported.
#[test]
fn missing_points_are_reported() {
    let reason = "every run scores 0";
    let (_, report) = convert("ScorePerDistance=1\n");
    assert!(report.to_string().contains(reason), "{report}");
    let (_, report) = convert("ScorePerKill=1\n");
    assert!(!report.to_string().contains(reason), "{report}");
}

/// A report has a block for each outcome, and shortens long values.
#[test]
fn report_is_readable() {
    let description = "x".repeat(70);
    let settings = format!("ScorePerKill=5\nTimescale=1\nDescription={description}\n");
    let (_, report) = convert(&settings);
    let expected = format!(
        "Converted:\n  ScorePerKill=5 -> ScorePerKill = 5\n\
         Approximated:\n  PlayerProfile=Me -> CharacterProfile = Me\n      characters are not \
         converted yet, so Aimbeast needs one with this name\n  MapName=Box.map -> Map = Box\n      \
         maps are not converted yet, so Aimbeast needs one with this name\n  AddedBots=A.bot -> \
         BotNumber = 1, Bots = A\n      bots are not converted yet, so Aimbeast needs ones with \
         these names\n\
         Not converted:\n  Description={}...\n      it only describes the scenario; Aimbeast names \
         a scenario after its file\n  [Map Data]\n      maps are not converted yet\n\
         1 settings are at their defaults.\n",
        &description[..60]
    );
    assert_eq!(report.to_string(), expected);
}

/// The scenario can be written and read again.
#[test]
fn output_round_trips() {
    let (scenario, _) = convert("ScorePerHit=1\nScoreLossPerMiss=1\n");
    let payload = scenario.encode().expect("the scenario is small");
    assert_eq!(Scenario::decode(&payload), Ok(scenario));
}
