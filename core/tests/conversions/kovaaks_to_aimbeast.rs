//! Tests for the conversion from KovaaKs to Aimbeast, one rule at a time.

use super::*;
use aimbeast::Aimbeast;
use aimbeast::file::format::{Container, SaveObject, TagValue, Value};
use aimbeast::file::schema::SCENARIO;
use contracts::Effort;
use contracts::trainer::find_nothing;
use kovaaks::Kovaaks;

/// Settings that a scenario needs, all others missing.
const NAMES: &str = "PlayerProfile=Me\nAddedBots=A.bot\nMapName=Box.map\n";

/// Profiles of a player with one weapon that always does 4 damage.
const PLAYER: &str = "[Character Profile]\nName=Me\nWeaponProfileNames=Gun;;\n\
     AbilityProfileNames=;;\n[Weapon Profile]\nName=Gun\nDamagePerShot=4.0\n\
     DamageAtMaxRange=4.0\nHeadshotCapable=true\nHeadshotMultiplier=2.0\n";

/// Converts settings and sections, or returns the error as text.
fn try_convert(settings: &str, sections: &str) -> Result<(SaveObject, Report), String> {
    let text = format!("{settings}{sections}[Map Data]\nreflex map version 8");
    let result = convert::convert(
        &Kovaaks,
        &Aimbeast,
        text.as_bytes(),
        "File",
        "File",
        &find_nothing,
        Effort::Quick,
    );
    let (new, report) = result.map_err(|error| error.to_string())?;
    let container = Container::read(&new.content).expect("the new file is valid");
    let scenario =
        SaveObject::decode(&container.payload, &SCENARIO).expect("the new file is valid");
    Ok((scenario, report))
}

/// Converts settings together with the needed names.
fn convert(settings: &str) -> (SaveObject, Report) {
    convert_with(settings, "")
}

/// Converts settings and sections together with the needed names.
fn convert_with(settings: &str, sections: &str) -> (SaveObject, Report) {
    try_convert(&format!("{NAMES}{settings}"), sections).expect("the names are there")
}

/// Returns the value of a record.
fn value<'a>(scenario: &'a SaveObject, name: &str) -> &'a Value {
    let mut records = scenario.records.iter();
    let record = records.find(|record| record.name.to_string() == name);
    &record.expect("the record exists").value
}

/// Returns the value of a number record.
fn float(scenario: &SaveObject, name: &str) -> f32 {
    match value(scenario, name) {
        Value::Float(number) => *number,
        other => panic!("{name} is {other:?}"),
    }
}

/// Returns the points for a kill, a body hit and a headshot.
fn points(scenario: &SaveObject) -> [f32; 3] {
    ["ScorePerKill", "ScorePerBodyHit", "ScorePerHeadshot"].map(|name| float(scenario, name))
}

/// Returns the points that a reload takes away, if the scenario has the record for it.
fn reload_penalty(scenario: &SaveObject) -> Option<f32> {
    let mut records = scenario.records.iter();
    let name = "ScorePenaltyPerWeaponReload";
    let is_there = records.any(|record| record.name.to_string() == name);
    is_there.then(|| float(scenario, name))
}

/// Returns both score multipliers.
fn multipliers(scenario: &SaveObject) -> [Value; 2] {
    ["PrimaryScoreMultiplier", "SecondaryScoreMultiplier"].map(|name| value(scenario, name).clone())
}

/// Returns the trigger and the penalty of the first event, if events are on.
fn first_event(scenario: &SaveObject) -> Option<(String, i32)> {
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

/// The time settings are copied. The challenge mode is not in the file.
#[test]
fn session_settings_are_copied() {
    let (scenario, report) = convert("IsChallenge=true\nTimelimit=45.0\nTimescale=1.0\n");
    assert_eq!(float(&scenario, "TimeLimit"), 45.0);
    assert_eq!(float(&scenario, "TimeScale"), 1.0);
    assert_eq!(value(&scenario, "InfiniteTime?"), &Value::Bool(false));
    assert_entry(&report, "Timelimit=45.0", Outcome::Converted, "");
    let reason = "as a challenge";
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

/// The time limit becomes real seconds, without warning about the error of the
/// division. A time scale of 0 does not change it.
#[test]
fn time_limit_is_divided_by_the_time_scale() {
    for (limit, scale, expected) in [
        ("30", "0.5", 60.0),
        ("51", "0.85", 60.0),
        ("62.999996", "1.05", 60.0),
        ("75", "1.25", 60.0),
    ] {
        let (scenario, report) = convert(&format!("Timelimit={limit}\nTimescale={scale}\n"));
        assert_eq!(float(&scenario, "TimeLimit"), expected);
        assert_eq!(float(&scenario, "TimeScale").to_string(), scale);
        let source = format!("Timelimit={limit}");
        assert_entry(&report, &source, Outcome::Converted, "");
    }
    let (scenario, report) = convert("Timescale=0.8\n");
    assert_eq!(float(&scenario, "TimeLimit"), 75.0);
    let converted = (Outcome::Converted, String::new());
    let expected = [converted.clone(), converted];
    assert_eq!(entries(&report, "Timescale=0.8"), expected);
    let (scenario, report) = convert("Timelimit=33\nTimescale=1.2\n");
    assert_eq!(float(&scenario, "TimeLimit"), 27.5);
    let reason = "whole seconds";
    assert_entry(&report, "Timelimit=33", Outcome::Approximated, reason);
    let (scenario, _) = convert("Timelimit=30\nTimescale=0\n");
    assert_eq!(float(&scenario, "TimeLimit"), 30.0);
}

/// A time limit that is divided by a tiny time scale still fits in the file.
#[test]
fn huge_time_limits_are_cut() {
    let (scenario, _) = convert("Timelimit=1e38\nTimescale=0.0001\n");
    assert_eq!(float(&scenario, "TimeLimit"), f32::MAX);
}

/// A huge time limit means that there is none, and a fraction is cut off.
#[test]
fn unusual_time_limits_are_reported() {
    let (scenario, report) = convert("Timelimit=100000.0\n");
    assert_eq!(value(&scenario, "InfiniteTime?"), &Value::Bool(true));
    assert_entry(&report, "Timelimit=100000.0", Outcome::Converted, "");
    let (scenario, report) = convert("Timelimit=99999.5\n");
    assert_eq!(value(&scenario, "InfiniteTime?"), &Value::Bool(false));
    let reason = "whole seconds; Aimbeast leaves whole hours out";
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

/// Without one fixed damage, the first weapon decides, or each hit counts as 1
/// damage if there is none.
#[test]
fn unclear_damage_depends_on_the_weapon() {
    let changes = [
        ("Name=Me", "Name=You", [2.0, 2.0]),
        ("Name=Gun", "Name=Bow", [40.0, 80.0]),
        ("=Gun;;", "=Gun;Bow;", [8.0, 16.0]),
        ("=Gun;;", "=;;", [2.0, 2.0]),
        (
            "AbilityProfileNames=;;",
            "AbilityProfileNames=Dash.abmov;",
            [8.0, 16.0],
        ),
        ("DamagePerShot=4.0", "DamagePerShot=much", [40.0, 80.0]),
        ("DamageAtMaxRange=4.0", "DamageAtMaxRange=1.0", [8.0, 16.0]),
        (
            "DamageAtMaxRange=4.0",
            "DamageAtMaxRange=1.0\nDamageFalloffStartDistance=3000",
            [8.0, 16.0],
        ),
        (
            "HeadshotMultiplier=2.0",
            "HeadshotMultiplier=big",
            [8.0, 16.0],
        ),
        ("Name=Gun", "Name=Gun\nExplosive=true", [8.0, 16.0]),
        ("Name=Gun", "Name=Gun\nCategory=Charge", [8.0, 16.0]),
        ("Name=Gun", "Name=Gun\nAlsoShoot=Bow", [8.0, 16.0]),
        ("Name=Gun", "Name=Gun\nADSShoot=Bow", [8.0, 16.0]),
    ];
    for (from, to, [body, head]) in changes {
        let (scenario, report) = convert_with("ScorePerDamage=2\n", &PLAYER.replace(from, to));
        assert_eq!(points(&scenario), [0.0, body, head], "{to}");
        let found = entries(&report, "ScorePerDamage=2");
        assert_eq!(found.len(), 2, "{to}");
        assert!(
            found[0].1.contains("do not all do one known damage"),
            "{to}"
        );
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

/// All points get the factor closest to 1 that makes them whole, or a power of ten if the score is multiplied at the end.
#[test]
fn fractional_points_are_scaled() {
    for (settings, expected, factor, known) in [
        (
            "ScorePerKill=10\nScorePerHit=0.2\n",
            [50.0, 1.0, 1.0],
            "by 5 to",
            "a kill gives 10, a hit on the body gives 0.2,",
        ),
        (
            "ScorePerKill=2\nScorePerHit=0.25\n",
            [8.0, 1.0, 1.0],
            "by 4 to",
            "a hit on the body gives 0 instead of 0.25",
        ),
        (
            "ScorePerKill=0.125\n",
            [1.0, 0.0, 0.0],
            "by 8 to",
            "Divide a score by 8 ",
        ),
        (
            "ScorePerHit=0.77\n",
            [0.0, 1.0, 1.0],
            "by 1.299 to",
            "Divide a score by 1.299 ",
        ),
        (
            "ScorePerKill=25.4\n",
            [25.0, 0.0, 0.0],
            "by 0.984 to",
            "a kill gives 25 instead of 25.4",
        ),
        (
            "ScorePerHit=0.77\nScoreMultAccuracy=true\n",
            [0.0, 77.0, 77.0],
            "by 100 to",
            "Divide a score by 100 ",
        ),
    ] {
        let (scenario, report) = convert(settings);
        assert_eq!(points(&scenario), expected);
        let text = report.to_string();
        assert!(text.contains(factor), "{report}");
        assert!(!text.contains("rounds the points for"), "{report}");
        let note = note(&report, "whole-points")
            .expect("the points are others")
            .to_string();
        assert!(note.contains(known) && note.contains(factor), "{note}");
        assert!(
            report.factor.is_some_and(
                |times| factor == format!("by {} to", (times * 1000.0).round() / 1000.0)
            ),
            "{factor}"
        );
    }
    let (_, report) = convert("ScorePerKill=10\n");
    assert!(!report.to_string().contains("multiplied by"), "{report}");
    assert_eq!((report.factor, note(&report, "whole-points")), (None, None));
}

/// Points that no allowed factor makes whole are rounded, with a warning.
#[test]
fn unscalable_points_are_reported() {
    let (scenario, report) = convert("ScorePerKill=1\nScorePerHit=0.0003\n");
    assert_eq!(points(&scenario), [1000.0, 0.3, 0.3]);
    let found = entries(&report, "ScorePerHit=0.0003");
    let rounded = |(outcome, reason): &(Outcome, String)| {
        *outcome == Outcome::Approximated && reason.contains("rounds the points")
    };
    assert!(found.iter().any(rounded), "{report}");
    let note = note(&report, "whole-points")
        .expect("the points are others")
        .to_string();
    assert!(note.contains("Some points are not whole even so"), "{note}");
}

/// The accuracy needs both multipliers, and its square root needs one.
#[test]
fn accuracy_becomes_a_multiplier() {
    let kill = "ScorePerKill=1\n";
    let (scenario, report) = convert(&format!("{kill}ScoreMultAccuracy=true\n"));
    assert_eq!(
        multipliers(&scenario),
        [Value::Str("ACCURACY".into()), Value::Str("ACCURACY".into())]
    );
    assert_entry(&report, "ScoreMultAccuracy=true", Outcome::Converted, "");
    let root = format!("{kill}ScoreMultAccuracy=true\nMultSqrtAcc=true\n");
    let (scenario, report) = convert(&root);
    assert_eq!(
        multipliers(&scenario),
        [Value::Str("ACCURACY".into()), Value::Str("NONE".into())]
    );
    assert_entry(&report, "MultSqrtAcc=true", Outcome::Converted, "");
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
    assert_eq!(
        multipliers(&scenario),
        [time_left.clone(), time_left.clone()]
    );
    let reason = "ranks finished runs";
    assert_entry(&report, "ScorePerTime=5", Outcome::Approximated, reason);
    let (scenario, report) = convert("ScorePerTime=5\n");
    assert_eq!(points(&scenario), [0.0; 3]);
    assert_eq!(multipliers(&scenario)[0], Value::Str("NONE".into()));
    let reason = "end at a number of kills";
    assert_entry(&report, "ScorePerTime=5", Outcome::NotConverted, reason);
    let (scenario, report) = convert(&format!("{race}ScoreMultAccuracy=true\n"));
    let expected = [time_left, Value::Str("ACCURACY".into())];
    assert_eq!(multipliers(&scenario), expected);
    let reason = "the score is the root";
    assert_entry(&report, "ScorePerTime=5", Outcome::Approximated, reason);
}

/// A run ends at as many kills as the bots have lives, if all are limited and
/// no lower kill limit ends it first.
#[test]
fn bot_lives_become_a_kill_limit() {
    let convert = |settings: &str| convert(&format!("AddedBots=A.bot;B.bot\n{settings}\n"));
    let limit = |scenario: &SaveObject| {
        let is_on = value(scenario, "KillLimit?") == &Value::Bool(true);
        is_on.then(|| float(scenario, "KillLimit"))
    };
    let reason = "takes one of the bots' lives";
    for (kills, lives, expected) in [
        ("0", "2;3", 5.0),
        ("9", "2;3", 5.0),
        ("4", "2;3", 4.0),
        ("3.5", "2;3", 4.0),
    ] {
        let settings = format!("EndChallengeAfterKills={kills}\nBotMaxLives={lives}");
        let (scenario, report) = convert(&settings);
        assert_eq!(limit(&scenario), Some(expected), "{settings}");
        let source = format!("BotMaxLives={lives}");
        assert_entry(&report, &source, Outcome::Approximated, reason);
        if kills != "0" {
            let source = format!("EndChallengeAfterKills={kills}");
            assert_entry(&report, &source, Outcome::Approximated, reason);
        }
    }
    for lives in ["0;3", "5", "2;x"] {
        let (scenario, report) = convert(&format!("BotMaxLives={lives}"));
        assert_eq!(limit(&scenario), None, "{lives}");
        let source = format!("BotMaxLives={lives}");
        let reason = "cannot limit the lives of bots";
        assert_entry(&report, &source, Outcome::NotConverted, reason);
    }
    let (scenario, report) = convert("BotMaxLives=2;3\nInvincibleBots=true");
    assert_eq!(limit(&scenario), None);
    let reason = "never lose a life";
    assert_entry(&report, "BotMaxLives=2;3", Outcome::NotConverted, reason);
    let (scenario, report) = convert("ScorePerTime=1\nBotMaxLives=2;3");
    assert_eq!(points(&scenario), [1.0, 0.0, 0.0]);
    assert_eq!(
        multipliers(&scenario)[0],
        Value::Str("TIME REMAINING".into())
    );
    assert!(!report.to_string().contains("scores 0"), "{report}");
}

/// The run ends at the player's death if there is only one life. Other numbers
/// of lives have no equivalent.
#[test]
fn one_player_life_ends_the_run() {
    let (scenario, report) = convert("PlayerMaxLives=1\n");
    let record = "OnPlayerDeath";
    assert_eq!(value(&scenario, record), &Value::Str("END SESSION".into()));
    assert_entry(&report, "PlayerMaxLives=1", Outcome::Converted, "");
    let (scenario, report) = convert("PlayerMaxLives=3\n");
    assert_eq!(value(&scenario, record), &Value::Str("RESPAWN".into()));
    let reason = "only end a run at the first death of the player";
    assert_entry(&report, "PlayerMaxLives=3", Outcome::NotConverted, reason);
    let (scenario, _) = convert("PlayerMaxLives=0\n");
    assert_eq!(value(&scenario, record), &Value::Str("RESPAWN".into()));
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
    assert_eq!(points(&scenario), [0.0, 2.0, 2.0]);
    assert_eq!(first_event(&scenario), Some(("ON MISS".to_owned(), 1)));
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

/// Points for reloads are copied and scaled like the other points, and a race cannot take them.
#[test]
fn reloads_take_points() {
    let (scenario, _) = convert("ScorePerHit=1\nScoreLossPerReload=0.5\n");
    assert_eq!(points(&scenario), [0.0, 2.0, 2.0]);
    assert_eq!(reload_penalty(&scenario), Some(1.0));
    let (scenario, report) = convert("ScorePerHit=1\nScoreLossPerReload=25\n");
    assert_eq!(reload_penalty(&scenario), Some(25.0));
    let source = "ScoreLossPerReload=25";
    let reason = "never lets the score fall below zero";
    assert_entry(&report, source, Outcome::Approximated, reason);
    let (scenario, _) = convert("ScorePerHit=1\n");
    assert_eq!(reload_penalty(&scenario), None);
    let race = "ScorePerTime=5\nEndChallengeAfterKills=20\nScoreLossPerReload=1\n";
    let (scenario, report) = convert(race);
    assert_eq!(reload_penalty(&scenario), None);
    let reason = "from the time left";
    assert_entry(
        &report,
        "ScoreLossPerReload=1",
        Outcome::NotConverted,
        reason,
    );
}

/// Settings without an equivalent are reported, and change nothing.
#[test]
fn settings_without_equivalent_are_reported() {
    let (plain, _) = convert("ScorePerKill=1\n");
    for (setting, reason) in [
        ("ScoreToWin=1.0", "does not end runs"),
        ("ScoreMultDamageEfficiency=true", "multiplier"),
        ("ScoreMultKillEfficiency=true", "multiplier"),
        ("EndChallengeAfterDamage=100", "amount of damage"),
        ("ScoreLossPerDamageTaken=1", "take points away"),
        ("ScoreLossPerDeath=1", "take points away"),
        ("ScoreLossPerMidairDirected=1", "direct hits"),
        ("ScoreLossPerAnyDirected=1", "take points away"),
        (
            "OvershotProtectionTimer=0",
            "no effect if misses do not change the score",
        ),
        ("TimeRefilledByKill=1", "add time"),
        ("ScorePerMidairDirect=1", "direct hits"),
        ("ScorePerAnyDirect=1", "direct hits"),
        (
            "DistanceScoreCondition=LooseMirror",
            "only the distance that a condition accepts",
        ),
        ("LockedFOVMax=103.0", "no effect without LockFOVRange"),
        ("IsTimeDilationActive=true", "adaptive difficulty"),
        ("Mystery=1", "not known"),
    ] {
        let (scenario, report) = convert(&format!("ScorePerKill=1\n{setting}\n"));
        assert_eq!(scenario, plain, "{setting}");
        assert_entry(&report, setting, Outcome::NotConverted, reason);
    }
}

/// Both games limit the same horizontal angle, so it is copied. No other way to
/// measure it is known.
#[test]
fn field_of_view_is_copied() {
    let limit = |scenario: &SaveObject| {
        let is_on = value(scenario, "FixedHFOVRange?") == &Value::Bool(true);
        let ends = ["HFOVRangeMin", "HFOVRangeMax"].map(|name| float(scenario, name));
        (is_on, ends)
    };
    let settings = "LockFOVRange=true\nLockedFOVMin=103.0\nLockedFOVMax=179.899994\n";
    let known = "LockedFOVScale=Clamped Horizontal\n";
    let (scenario, report) = convert(&format!("{settings}{known}"));
    assert_eq!(limit(&scenario), (true, [103.0, 179.9]));
    for source in settings.lines() {
        assert_entry(&report, source, Outcome::Converted, "");
    }
    let (scenario, report) = convert("LockFOVRange=true\nLockedFOVScale=Vertical\n");
    assert_eq!(limit(&scenario), (true, [60.0, 120.0]));
    let reason = "counts as a horizontal angle";
    let source = "LockedFOVScale=Vertical";
    assert_entry(&report, source, Outcome::NotConverted, reason);
    let (scenario, _) = convert("LockedFOVMin=103.0\n");
    assert_eq!(limit(&scenario), (false, [90.0, 120.0]));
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

/// Texts that are no numbers are replaced by defaults.
#[test]
fn bad_numbers_are_replaced() {
    let (good, _) = convert("");
    for setting in [
        "Timelimit=soon",
        "Timelimit=",
        "Timescale=inf",
        "ScorePerKill=NaN",
        "ScorePerKill=1e300",
        "LockedFOVMin=wide",
    ] {
        let (scenario, report) = convert(&format!("{setting}\n"));
        assert_eq!(scenario, good, "{setting}");
        let reason = "not a usable number";
        assert_entry(&report, setting, Outcome::NotConverted, reason);
    }
}

/// Numbers of 0 or less count as they are written (0x1411a03e0). A run without time is over at once (0x1411e9170), a time scale of 0 does not divide
/// its time (0x1411f6ba0), and a limit of 0 or less is none (0x1411f2030).
#[test]
fn numbers_below_zero_count() {
    for setting in ["Timelimit=0", "Timelimit=-5"] {
        let (scenario, report) = convert(&format!("{setting}\n"));
        let limits = scenario
            .records
            .iter()
            .filter(|record| record.name.to_string() == "TimeLimit");
        assert_eq!(
            limits.map(|record| &record.value).collect::<Vec<_>>(),
            [&Value::Float(0.0)],
            "{setting}"
        );
        assert_entry(
            &report,
            setting,
            Outcome::Approximated,
            "its time is over at once",
        );
    }
    let (scenario, _) = convert("ScorePerHit=-1\n");
    assert_eq!(points(&scenario), [0.0, -1.0, -1.0]);
    let (scenario, _) = convert("EndChallengeAfterKills=-3\n");
    assert_eq!(scenario, convert("").0);
}

/// The last one of repeated keys counts, whatever their case.
#[test]
fn last_repeated_key_counts() {
    let (scenario, report) = convert("ScorePerKill=1\nscoreperkill=7\n");
    assert_eq!(points(&scenario), [7.0, 0.0, 0.0]);
    assert_entry(&report, "ScorePerKill=7", Outcome::Converted, "");
}

/// The names of the character, map and bots lose their extensions, and all but
/// the map get the name of the scenario.
#[test]
fn names_are_copied() {
    let bots = "AddedBots=X.bot;y.rot;x.BOT;";
    let names = format!("PlayerProfile=V1.5\nMapName=A.b.JSON\n{bots}\n");
    let (scenario, report) = try_convert(&names, "").expect("the names are there");
    for (record, expected) in [
        ("CharacterProfile", Value::Str("File - V1.5".into())),
        ("Map", Value::Str("File - A.b".into())),
        (
            "Bots",
            Value::Strs(vec!["File - X".into(), "File - y".into()]),
        ),
        ("BotsWeight", Value::Floats(vec![2.0, 1.0])),
        ("BotsGroups", Value::Ints(vec![1, 1])),
        ("BotNumber", Value::Int(3)),
    ] {
        assert_eq!(value(&scenario, record), &expected, "{record}");
    }
    assert_entry(&report, "MapName=A.b.JSON", Outcome::Converted, "");
    let (scenario, report) = convert("Name=Mine\n");
    let expected = Value::Str("File - Me".into());
    assert_eq!(value(&scenario, "CharacterProfile"), &expected);
    let reason = "after its file";
    assert_entry(&report, "Name=Mine", Outcome::NotConverted, reason);
    assert_entry(&report, "Name=Mine", Outcome::NotConverted, "the new file");
}

/// A scenario without a player, map or bots cannot be converted.
#[test]
fn missing_names_are_errors() {
    for key in ["PlayerProfile", "AddedBots", "MapName"] {
        let others = NAMES.lines().filter(|line| !line.starts_with(key));
        let missing: String = others.map(|line| format!("{line}\n")).collect();
        let empty = format!("{missing}{key}=\n");
        for settings in [missing, empty] {
            let error = try_convert(&settings, "").expect_err("a name is missing");
            assert_eq!(error, format!("the scenario has no {key}"));
        }
    }
}

/// A scenario whose runs all score 0 is reported.
#[test]
fn missing_points_are_reported() {
    let reason = "every run scores 0";
    let (_, report) = convert("ScoreLossPerMiss=1\n");
    assert!(report.to_string().contains(reason), "{report}");
    for gains in [
        "ScorePerKill=1\n",
        "ScorePerDistance=1\n",
        "MBSEnable=true\n",
    ] {
        let (_, report) = convert_with(gains, PLAYER);
        assert!(!report.to_string().contains(reason), "{gains}: {report}");
    }
}

/// A report has a block for each outcome, and shortens long values.
#[test]
fn report_is_readable() {
    let description = "x".repeat(70);
    let settings = format!("ScorePerKill=5\nTimescale=1\nDescription={description}\n");
    let (_, report) = convert(&settings);
    let expected = format!(
        "Converted:\n  ScorePerKill=5 -> ScorePerKill = 5\n  PlayerProfile=Me -> \
         CharacterProfile = File - Me\n  AddedBots=A.bot -> BotNumber = 1, Bots = File - A, \
         CustomSpawnDelay = 1.51\n  MapName=Box.map -> Map = File - Box\n\
         Approximated:\n  PlayerProfile=Me -> File - Me.char\n      \
         the file has no profile with this name, so a plain one is used\n      every Aimbeast \
         player has the same size and eye height\n      Aimbeast needs a weapon, so the player \
         gets one that does no damage\n  AddedBots=A.bot -> File - A.bot\n      the file has no \
         profile with this name, so a plain one is used\n      a cylinder gets round ends\n  \
         [Map Data] -> File - Box.map with 1 blocks, 0 invisible ones, 1 spawn points for bots, \
         lifted by 100 cm\n\
         \u{20}     there is nothing solid in the map, so it gets a plain floor\n      the map has \
         no spawn point for the player, so it gets one\n      the map has no spawn point for bots, \
         so they appear in front of the player\n\
         Not converted:\n  Description={}...\n      it only describes the scenario\n\
         1 settings are at their defaults.\n",
        &description[..60]
    );
    assert_eq!(report.to_string(), expected);
}

/// Points for distance become those of the distance scoring system, which gives 20 points for each
/// second at full speed. All other points get the factor that keeps their share: a player of
/// 1000 cm/s gets 10 points in a second here.
#[test]
fn distance_points_become_distance_traveled() {
    let settings = "ScorePerHit=1\nScorePerDistance=0.01\nMaxDistanceTraveledScore=100\n";
    let (scenario, report) = convert_with(settings, PLAYER);
    assert_eq!(
        value(&scenario, "ScoringSystem"),
        &Value::Str("DISTANCE TRAVELED".into())
    );
    assert_eq!(points(&scenario), [0.0, 2.0, 2.0]);
    assert_eq!(float(&scenario, "DistanceTraveledLimit"), 200.0);
    let note = note(&report, "whole-points")
        .expect("the points are others")
        .to_string();
    assert!(
        note.contains("`DISTANCE TRAVELED` always gives 20 points for each second"),
        "{note}"
    );
    let reason = "Aimbeast only counts the time in which the player moves at full speed";
    assert_entry(
        &report,
        "ScorePerDistance=0.01",
        Outcome::Approximated,
        reason,
    );
}

/// Points for strafes become those of the movement scoring system, which pays a strafe while it
/// lasts. Its points grow in each range of times so that they are right at its end, and they stop at
/// the last end. They are whole for each check, like all other points.
#[test]
fn strafe_points_become_movement_based() {
    for (fb, system) in [
        ("false", "MOVEMENT BASED (L/R)"),
        ("true", "MOVEMENT BASED (F/B)"),
    ] {
        let settings = format!("ScorePerHit=1\nMBSEnable=true\nMBSFBInstead={fb}\n");
        let (scenario, report) = convert_with(&settings, PLAYER);
        assert_eq!(
            value(&scenario, "ScoringSystem"),
            &Value::Str(system.into())
        );
        assert_eq!(points(&scenario), [0.0, 20.0, 20.0]);
        for (name, expected) in [
            ("MB_TimeRange_1", 0.5),
            ("MB_TimeRange_2", 1.0),
            ("MB_TimeRange_3", 1.5),
            ("MB_RangeMultiplier_1", 1.0),
            ("MB_RangeMultiplier_2", 3.0),
            ("MB_RangeMultiplier_3", 5.0),
            ("MB_RangeMultiplier_4", 0.0),
            ("MB_MinValidTime", 0.0),
            ("MB_ValidTimeLimit", 1.5),
            ("MB_BonusPoints", 1.0),
            ("MB_CheckInterval", 0.05),
        ] {
            assert_eq!(float(&scenario, name), expected, "{name}");
        }
        let reason = "Aimbeast pays the points of a strafe while it lasts";
        assert_entry(&report, "MBSEnable=true", Outcome::Approximated, reason);
    }
}

/// Aimbeast has one scoring system, so points for distance win over those for strafes.
#[test]
fn distance_points_win_over_strafes() {
    let settings = "ScorePerHit=1\nScorePerDistance=0.01\nMBSEnable=true\n";
    let (scenario, report) = convert_with(settings, PLAYER);
    assert_eq!(
        value(&scenario, "ScoringSystem"),
        &Value::Str("DISTANCE TRAVELED".into())
    );
    let reason = "Aimbeast has only one scoring system";
    assert_entry(&report, "MBSEnable=true", Outcome::NotConverted, reason);
}

/// Points for distance and strafes stay the same between two files of the same game.
#[test]
fn distance_and_strafe_points_stay_the_same() {
    let settings = "ScorePerDistance=0.01\nMaxDistanceTraveledScore=100\nMBSEnable=true\n\
        MBSTime2Mult=4\nMBSFBInstead=true\nMaxMBSScore=50\n";
    let text = format!("{NAMES}{settings}{PLAYER}[Map Data]\nreflex map version 8");
    let result = convert::convert(
        &Kovaaks,
        &Kovaaks,
        text.as_bytes(),
        "File",
        "File",
        &find_nothing,
        Effort::Quick,
    );
    let (new, _) = result.expect("the names are there");
    let written = String::from_utf8(new.content).expect("the file is text");
    for line in [
        "ScorePerDistance=0.01",
        "MaxDistanceTraveledScore=100.0",
        "MBSEnable=true",
        "MBSTime2Mult=4.0",
        "MBSFBInstead=true",
        "MaxMBSScore=50.0",
    ] {
        assert!(written.lines().any(|found| found == line), "{line}");
    }
}

/// A limit of the points for distance does nothing without such points.
#[test]
fn distance_limits_need_distance_points() {
    let (_, report) = convert_with("ScorePerHit=1\nMaxDistanceTraveledScore=5\n", PLAYER);
    let reason = "no effect without ScorePerDistance";
    assert_entry(
        &report,
        "MaxDistanceTraveledScore=5",
        Outcome::NotConverted,
        reason,
    );
}
