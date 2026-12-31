//! Puts mistakes that the converter once made back into small conversions. Each has to be noticed.

use std::collections::BTreeSet;

use super::flights::Climber;
use super::habits::{Habit, Stage};
use super::known::{Known, Limits};
use super::shapes::block;
use super::space::{Body, Turn, Vector, add};
use super::world::{Person, Place, Solid, World};
use super::{Outcome, rules, shapes};
use crate::common;
use aimbeast::file::format::{Container, Record, SaveObject, TagValue, Value};
use aimbeast::file::schema::{BOT, Class, MAP, MOVEMENT, SCENARIO, WEAPON};
use contracts::trainer::find_nothing;
use contracts::{NewScenario, Part};
use convert::find;

/// Height in centimetres by which the player once started too high.
const TOO_HIGH: f32 = 170.0;

/// Distance in centimetres by which the small scenario is higher in Aimbeast, where nothing may be
/// below 0. Its floor is this thick.
const LIFT: f64 = 50.0;

/// Returns an object of a map.
fn object(kind: &str, name: &str, [place, scale]: [&str; 2], more: &str) -> String {
    format!(
        r#"{{"type":"{kind}","name":"{name}","location":"{place}","rotation":"0.0, 0.0, 0.0",
        "scale":"{scale}",{more}}}"#
    )
}

/// Returns a small scenario. The player stands on a floor in front of a wall, and shoots at two
/// bots without gravity. A kill fills the magazine.
fn scenario() -> String {
    let cube = r#""mesh":"Cube""#;
    let team = |team| format!(r#""properties":[{{"name":"TeamMask","value":{team}}}]"#);
    let objects = [
        object(
            "brush",
            "Default",
            ["-1000.0, -1000.0, -50.0", "20.0, 20.0, 0.5"],
            cube,
        ),
        object(
            "brush",
            "Default",
            ["1000.0, -1000.0, 0.0", "0.5, 20.0, 6.0"],
            cube,
        ),
        object(
            "gameObject",
            "SpawnPoint",
            ["0.0, 0.0, 0.0", "1.0, 1.0, 1.0"],
            &team(1),
        ),
        object(
            "gameObject",
            "SpawnPoint",
            ["800.0, 100.0, 50.0", "1.0, 1.0, 1.0"],
            &team(2),
        ),
    ];
    format!(
        "Name=Small\nPlayerProfile=Me\nAddedBots=One.bot;Two.bot\nPlayerTeam=1\nBotTeams=2;2\n\
         MapName=Small.map\nScorePerKill=10\n\
         [Character Profile]\nName=Me\nWeaponProfileNames=Gun\nMainBBHeight=170\nMainBBRadius=30\n\
         MainBBHasHead=false\nCameraOffset=X=0.0 Y=0.0 Z=75.0\nGravity=1\nMaxSpeed=0\n\
         [Weapon Profile]\nName=Gun\nMagazineMax=6\nAmmoPerShot=1\nAmmoReloadedOnKill=6\n\
         DamagePerShot=100\n\
         [Bot Profile]\nName=One\nCharacterProfile=Body\n\
         [Bot Profile]\nName=Two\nCharacterProfile=Body\n\
         [Character Profile]\nName=Body\nMaxHealth=100\nMainBBHeight=100\nMainBBRadius=20\n\
         MainBBHasHead=false\nGravity=0\nMaxSpeed=0\n\
         [Map Data]\n{{\"version\":\"1.0.0\",\"objects\":[{}]}}",
        objects.join(",")
    )
}

/// Converts a scenario from the game with one extension to the other game.
#[track_caller]
fn convert(from: &str, source: &NewScenario, to: &str) -> NewScenario {
    let [from, to] = [from, to].map(|extension| find(extension).expect("the game is known"));
    let files = common::find_in(source);
    let converted = common::check_conversion(from, to, &source.content, &files);
    converted.expect("the scenario is valid").0
}

/// Returns the small scenario and its conversion to Aimbeast.
#[track_caller]
fn to_aimbeast() -> [NewScenario; 2] {
    with_conversion(&scenario())
}

/// Returns the small scenario for a player who walks, and its conversion. So no bot is tied to its place, and the list of the bots does not depend on the map.
#[track_caller]
fn without_ties() -> [NewScenario; 2] {
    let still = "Gravity=1\nMaxSpeed=0\n";
    with_conversion(&scenario().replacen(still, "Gravity=1\nMaxSpeed=500\n", 1))
}

/// Returns a scenario and its conversion to Aimbeast.
#[track_caller]
fn with_conversion(text: &str) -> [NewScenario; 2] {
    let source = NewScenario {
        content: text.as_bytes().to_vec(),
        parts: Vec::new(),
    };
    let new = convert("sce", &source, "scen");
    [source, new]
}

/// Returns the small scenario with a wall across the player's way that is this far ahead. Its name
/// is one of those of brushes.
fn with_wall(name: &str, ahead: f64) -> String {
    let place = format!("{ahead:.1}, -400.0, 0.0");
    let cube = r#""mesh":"Cube""#;
    let wall = object("brush", name, [&place, "0.1, 8.0, 6.0"], cube);
    scenario().replacen("\"objects\":[", &format!("\"objects\":[{wall},"), 1)
}

/// Changes the records of an Aimbeast file.
fn edit(file: &mut Vec<u8>, class: &Class, change: impl Fn(&mut Record)) {
    let container = Container::read(file).expect("the file is valid");
    let mut object = SaveObject::decode(&container.payload, class).expect("the file is valid");
    object.records.iter_mut().for_each(change);
    let payload = object.encode().expect("the file is valid");
    *file = Container::from(payload)
        .write()
        .expect("a buffer takes everything");
}

/// Returns the only file of a kind.
#[track_caller]
fn part<'a>(scenario: &'a mut NewScenario, class: &Class) -> &'a mut Vec<u8> {
    let mut parts = scenario.parts.iter_mut();
    let found: Option<&mut Part> = parts.find(|part| part.extension == class.extension);
    &mut found.expect("the file is there").content
}

/// Compares a scenario of KovaaKs with one of Aimbeast, or the other way round.
#[track_caller]
fn compare(from: &str, [before, after]: [&NewScenario; 2]) -> Outcome {
    let files = common::find_in(if from == "sce" { after } else { before });
    let outcome = if from == "sce" {
        super::compare(
            ("sce", &before.content, &find_nothing),
            ("scen", &after.content, &files),
            LIFT,
        )
    } else {
        super::compare(
            ("scen", &before.content, &files),
            ("sce", &after.content, &find_nothing),
            0.0,
        )
    };
    outcome.expect("both scenarios are valid")
}

/// Asserts that a comparison found these mistakes and no others.
#[track_caller]
fn assert_mistakes(outcome: &Outcome, expected: &[&str]) {
    let mistakes = outcome.findings.iter().filter(|it| it.reason.is_none());
    let names: Vec<_> = mistakes.map(|it| it.name).collect();
    assert_eq!(names, expected, "{:?}", outcome.findings);
    assert!(outcome.unchecked.is_empty(), "{:?}", outcome.unchecked);
}

/// Replaces a text that must be there.
#[track_caller]
fn replace(scenario: &NewScenario, from: &str, to: &str) -> NewScenario {
    let text = String::from_utf8(scenario.content.clone()).expect("the file is text");
    assert!(text.contains(from), "{from} is not in {text}");
    NewScenario {
        content: text.replacen(from, to, 1).into_bytes(),
        parts: Vec::new(),
    }
}

/// Nothing is wrong with the small scenario in either direction.
#[test]
fn right_conversions_pass() {
    let [source, new] = to_aimbeast();
    assert_mistakes(&compare("sce", [&source, &new]), &[]);
    let back = convert("scen", &new, "sce");
    assert_mistakes(&compare("scen", [&new, &back]), &[]);
}

/// A player who starts too high falls at the start in both games.
#[test]
fn high_starts_are_noticed() {
    let [source, mut new] = without_ties();
    let back = convert("scen", &new, "sce");
    let offset = "SpawnOffsetMin=X=0.000 Y=0.000 Z=-170.000";
    let high = replace(&back, offset, "SpawnOffsetMin=X=0.000 Y=0.000 Z=170.000");
    assert_mistakes(&compare("scen", [&new, &high]), &[rules::FALLS]);
    edit(part(&mut new, &MAP), &MAP, |record| {
        let Value::Structs(array) = &mut record.value else {
            return;
        };
        if record.name.to_string() != "PSpawnPointsTransform" {
            return;
        }
        for tag in array.elements.iter_mut().flatten() {
            if let (TagValue::Vector([_, _, up]), "Translation") =
                (&mut tag.value, tag.name.to_string().as_str())
            {
                *up += TOO_HIGH;
            }
        }
    });
    assert_mistakes(&compare("sce", [&source, &new]), &[rules::FALLS]);
}

/// Removes the first thing of each list whose name starts with a text.
fn remove_first(record: &mut Record, start: &str) {
    if !record.name.to_string().starts_with(start) {
        return;
    }
    match &mut record.value {
        Value::Strs(list) => drop(list.remove(0)),
        Value::Ints(list) => drop(list.remove(0)),
        Value::Floats(list) => drop(list.remove(0)),
        Value::Structs(list) => drop(list.elements.remove(0)),
        _ => {}
    }
}

/// A player without a floor falls for ever and sees that it is gone.
#[test]
fn missing_floors_are_noticed() {
    let [source, mut new] = to_aimbeast();
    edit(part(&mut new, &MAP), &MAP, |record| {
        remove_first(record, "Objects")
    });
    let expected = [rules::FALLS, rules::VIEW];
    assert_mistakes(&compare("sce", [&source, &new]), &expected);
}

/// A bot of the source that nobody can shoot at is missing.
#[test]
fn missing_targets_are_noticed() {
    let [source, mut new] = without_ties();
    edit(&mut new.content, &SCENARIO, |record| {
        remove_first(record, "Bots")
    });
    assert_mistakes(&compare("sce", [&source, &new]), &[rules::TARGETS]);
}

/// A hit that fills the magazine must have something that does the same in KovaaKs.
#[test]
fn missing_bullets_are_noticed() {
    let [_, mut new] = to_aimbeast();
    edit(part(&mut new, &WEAPON), &WEAPON, |record| {
        match record.name.to_string().as_str() {
            "RefillAmmoOnHit?" => record.value = Value::Bool(true),
            "RefillAmmoOnKill?" => record.value = Value::Bool(false),
            _ => {}
        }
    });
    let back = convert("scen", &new, "sce");
    assert_mistakes(&compare("scen", [&new, &back]), &[]);
    let empty = replace(&back, "AmmoReloadedOnKill=6", "AmmoReloadedOnKill=0");
    assert_mistakes(&compare("scen", [&new, &empty]), &[rules::BULLETS]);
}

/// Aimbeast only puts back whole bullets, so part of a shot may be rounded, but nothing else may
/// differ.
#[test]
fn parts_of_bullets_are_rounded() {
    let text = scenario().replace("AmmoPerShot=1\n", "AmmoPerShot=2\n");
    let text = text.replace("AmmoReloadedOnKill=6", "AmmoReloadedOnKill=3");
    let [source, mut new] = with_conversion(&text);
    for (amount, mistakes) in [(2, &[][..]), (1, &[rules::BULLETS]), (3, &[rules::MORE])] {
        edit(part(&mut new, &WEAPON), &WEAPON, |record| {
            match record.name.to_string().as_str() {
                "RefillAmmoOnKill?" => record.value = Value::Bool(false),
                "RefillAmmoOnKillAmount" => record.value = Value::Int(amount),
                _ => {}
            }
        });
        assert_mistakes(&compare("sce", [&source, &new]), mistakes);
    }
}

/// Sets a record of the weapon.
fn set_weapon(scenario: &mut NewScenario, name: &str, value: &Value) {
    edit(part(scenario, &WEAPON), &WEAPON, |record| {
        if record.name.to_string() == name {
            record.value = value.clone();
        }
    });
}

/// Returns the small scenario with a weapon whose projectiles explode, and the settings.
fn with_projectile(settings: &str) -> String {
    let projectile = "Type=Projectile\nMuzzleVelocityMin=X=5000.000 Y=0.000 Z=0.000\n\
                      MuzzleVelocityMax=X=5000.000 Y=0.000 Z=0.000\nGravityScale=1.0\n\
                      ProjectileEnemyHitRadius=2.0\nExplosive=true\nRadius=300\n\
                      ExplodesOnContactWithEnemy=true\nDamageAtCenter=100\nDamageAtEdge=100\n\
                      SelfDamageMultiplier=0\nDamagePerShot=100";
    let projectile = format!("{settings}\n{projectile}");
    let mut seen = BTreeSet::new();
    let lines = projectile.lines();
    let lines = lines.filter(|line| seen.insert(line.split('=').next()));
    let lines = lines.collect::<Vec<_>>().join("\n");
    scenario().replace("DamagePerShot=100", &lines)
}

/// Every mistake in the way a projectile flies or explodes is noticed, in both directions.
#[test]
fn other_projectiles_are_noticed() {
    let [source, new] = with_conversion(&with_projectile(""));
    assert_mistakes(&compare("sce", [&source, &new]), &[]);
    let back = convert("scen", &new, "sce");
    assert_mistakes(&compare("scen", [&new, &back]), &[]);
    for (name, value, mistake) in [
        ("WeaponType", Value::Str("HITSCAN".into()), rules::FLIGHT),
        (
            "ProjectileBulletRenderScale",
            Value::Float(1.0),
            rules::FLIGHT,
        ),
        ("ProjectileVelocity", Value::Float(2000.0), rules::FLIGHT),
        ("ProjectileGravityScale", Value::Float(0.0), rules::FLIGHT),
        ("ProjectileSplashRange", Value::Float(0.0), rules::BLAST),
    ] {
        let mut wrong = new.clone();
        set_weapon(&mut wrong, name, &value);
        assert_mistakes(&compare("sce", [&source, &wrong]), &[mistake]);
        assert_mistakes(&compare("scen", [&wrong, &back]), &[mistake]);
    }
}

/// A projectile that only explodes at walls must not hurt the bots around the one that it hits, and
/// one that explodes does the whole damage everywhere in Aimbeast.
#[test]
fn other_explosions_are_noticed() {
    for (settings, differences) in [
        ("ExplodesOnContactWithEnemy=false", 1),
        ("SelfDamageMultiplier=10", 1),
        ("DamageAtEdge=1", 1),
        (
            "ExplodesOnContactWithEnemy=false\nSelfDamageMultiplier=10\nDamageAtEdge=1",
            2,
        ),
    ] {
        let [source, mut new] = with_conversion(&with_projectile(settings));
        let outcome = compare("sce", [&source, &new]);
        assert_mistakes(&outcome, &[]);
        assert_eq!(outcome.findings.len(), differences, "{settings}");
        if settings.starts_with("Explodes") {
            set_weapon(&mut new, "ProjectileSplashRange", &Value::Float(300.0));
            assert_mistakes(&compare("sce", [&source, &new]), &[rules::BLAST]);
        }
    }
}

/// Checks that the conversion of a scenario pushes none of its two bots, and that there is a reason.
#[track_caller]
fn assert_no_pushes(text: &str) {
    let outcome = compare("sce", with_conversion(text).each_ref());
    assert_mistakes(&outcome, &[]);
    let pushes = outcome.findings.iter().filter(|it| it.name == rules::PUSH);
    assert_eq!(pushes.count(), 2, "{:?}", outcome.findings);
}

/// A push is noticed if it is gone or too strong. The bots here float, so they get all of it if they
/// move by themselves, and else none for a reason, also if they only move after a hit.
#[test]
fn other_pushes_are_noticed() {
    let text = with_projectile("KnockbackFactor=1\nKnockbackFactorAir=1\nDamagePerShot=10");
    let text = text.replace("MaxHealth=100", "MaxHealth=1000\nDamageKnockbackFactor=8");
    assert_no_pushes(&text);
    let dodge = "[Dodge Profile]\nName=Ways\nToggleLeftRight=true\n[Map Data]";
    let text = text.replace("[Map Data]", dodge);
    let text = text.replace("Gravity=0\nMaxSpeed=0", "Gravity=0\nMaxSpeed=500");
    let body = "CharacterProfile=Body";
    let text = text.replace(body, &format!("{body}\nDodgeProfileNames=Ways"));
    assert_no_pushes(&text.replace(body, &format!("{body}\nStandStillUntilHurt=true")));
    let [source, mut new] = with_conversion(&text);
    assert_mistakes(&compare("sce", [&source, &new]), &[]);
    for push in [0.0, 4.0] {
        for name in ["GroundKnockback", "AirKnockback"] {
            set_weapon(&mut new, name, &Value::Float(push));
        }
        let expected = [rules::PUSH; 2];
        assert_mistakes(&compare("sce", [&source, &new]), &expected);
    }
}

/// Returns the small scenario with bots that dash.
fn with_dash() -> String {
    let bot = "CharacterProfile=Body\nAbilityUseTimer=0.1\nUseAbilityFrequency=0.5\n\
               UseAbilityFreqMinTime=0.3\nUseAbilityFreqMaxTime=0.5\nDodgeProfileNames=Ways";
    let names = "Name=Body\nAbilityProfileNames=Dash.abilmov;Back.abilmov\n";
    let sections = "[Dodge Profile]\nName=Ways\nToggleLeftRight=true\nToggleForwardBack=false\n\
                    MinTargetDistance=0\nMaxTargetDistance=100000\n\
                    [Movement Ability Profile]\nName=Dash\nMainVelocity=6000\n\
                    AbilityDuration=0.1\nMainVelocitySetToMovementKeys=true\nMaxCharges=1\n\
                    ChargeTimer=2.95\nDelayAfterUse=0\nAIReuseTimer=0.01\nAIUseInCombat=true\n\
                    AIUseOnGround=true\nAIUseInAir=true\n[Map Data]";
    let text = scenario().replace("CharacterProfile=Body", bot);
    let text = text.replace("Name=Body\n", names);
    text.replace("[Map Data]", sections)
}

/// Every mistake in the way, the time, the direction or the number of the dashes is noticed.
#[test]
fn other_dashes_are_noticed() {
    let [source, new] = with_conversion(&with_dash());
    let outcome = compare("sce", [&source, &new]);
    assert!(outcome.findings.is_empty(), "{:?}", outcome.findings);
    for (name, value) in [
        ("EnableBlink?", Value::Bool(false)),
        ("BlinkOnHit?", Value::Bool(true)),
        ("BlinkTowardsMovDir?", Value::Bool(false)),
        ("EnableBotMovement?", Value::Bool(false)),
        ("BlinkDistanceMin", Value::Float(500.0)),
        ("BlinkDuration", Value::Float(0.05)),
        ("BlinkChance", Value::Float(0.5)),
        ("BlinkInterval", Value::Float(1.0)),
        ("BlinkRandomizeInterval", Value::Bool(false)),
    ] {
        let mut wrong = new.clone();
        let parts = wrong.parts.iter_mut();
        for bot in parts.filter(|part| part.extension == BOT.extension) {
            edit(&mut bot.content, &BOT, |record| {
                if record.name.to_string() == name {
                    record.value = value.clone();
                }
            });
        }
        let outcome = compare("sce", [&source, &wrong]);
        assert_mistakes(&outcome, &[rules::DASH; 2]);
    }
}

/// A bot without a dash must not get one. Only the fastest of several is right, and none is if the
/// distance decides between them.
#[test]
fn only_one_dash_is_right() {
    let [first, rest] = ["[Movement Ability Profile]", "[Map Data]"];
    let text = with_dash();
    let start = text.find(first).expect("the dash is there");
    let end = text.find(rest).expect("the map is there");
    let second = text[start..end].replace("Name=Dash\nMainVelocity=", "Name=Back\nMainVelocity=-9");
    let second = second.replace("MovementKeys=true", "MovementKeys=false");
    let text = format!("{}{second}{}", &text[..end], &text[end..]);
    let ahead = text.replace("MovementKeys=true", "MovementKeys=false");
    let still = text.replace("ToggleLeftRight=true", "ToggleLeftRight=false");
    for text in [text, ahead, still] {
        let outcome = compare("sce", with_conversion(&text).each_ref());
        assert_mistakes(&outcome, &[]);
        assert_eq!(outcome.findings.len(), 2, "{:?}", outcome.findings);
    }
    let [source, new] = with_conversion(&with_dash());
    let unused = replace(&source, "AIUseInCombat=true", "AIUseInCombat=false");
    assert_mistakes(&compare("sce", [&unused, &new]), &[rules::DASH; 2]);
}

/// Returns a scenario with a bot that flies at the player and dies there. After each second, it keeps this part of its speed.
fn flight(rest: &str) -> String {
    let bot = "CharacterProfile=Body\nAbilityUseTimer=0.01\nUseAbilityFrequency=1\nUseWeapons=true";
    let body =
        "Name=Body\nAerialFriction=0\nAbilityProfileNames=Go.abilmov\nWeaponProfileNames=Touch\n";
    let sections = "[Movement Ability Profile]\nName=Go\nMainVelocity=400\nAbilityDuration=1\n\
                    MainVelocityCanGoVertical=true\nMainVelocitySetToMovementKeys=false\n\
                    EndVelocityFactor=REST\nMaxCharges=1\nChargeTimer=60\nDelayAfterUse=0\n\
                    AIReuseTimer=0.01\nAIMinTargDist=0\nAIMaxTargDist=100000\nAIUseInCombat=true\n\
                    AIUseOnGround=true\nAIUseInAir=true\n\
                    [Weapon Profile]\nName=Touch\nType=Projectile\nExplosive=true\nRadius=25\n\
                    ExplodesOnContactWithEnemy=true\nDamageAtCenter=100\nDamageAtEdge=100\n\
                    SelfDamageMultiplier=10\n[Map Data]";
    let text = scenario().replace("CharacterProfile=Body", bot);
    text.replace("Name=Body\n", body)
        .replace("[Map Data]", sections)
        .replace("REST", rest)
}

/// A change of a record in the files of a class.
type Change<'a> = (&'a Class, &'a str, &'a dyn Fn(&mut Value));

/// A bot that flies straight at the player and dies there does so from launch pads. Every mistake in these and in when it dies is noticed.
#[test]
fn other_flights_are_noticed() {
    let [source, new] = with_conversion(&flight("1"));
    let outcome = compare("sce", [&source, &new]);
    assert_mistakes(&outcome, &[]);
    assert_eq!(outcome.findings.len(), 0, "{:?}", outcome.findings);
    let empty = |value: &mut Value| {
        if let Value::Structs(pads) = value {
            pads.elements.clear();
        }
    };
    let changes: [Change; 4] = [
        (&MAP, "JumpPads", &empty),
        (&BOT, "GravityScale", &|value| *value = Value::Float(1.0)),
        (&BOT, "LifeTime?", &|value| *value = Value::Bool(false)),
        (&BOT, "LifeTime", &|value| *value = Value::Float(1.5)),
    ];
    for (class, name, change) in changes {
        let mut wrong = new.clone();
        let parts = wrong.parts.iter_mut();
        for part in parts.filter(|part| part.extension == class.extension) {
            edit(&mut part.content, class, |record| {
                if record.name.to_string() == name {
                    change(&mut record.value);
                }
            });
        }
        let outcome = compare("sce", [&source, &wrong]);
        let mistakes = outcome.findings.iter().filter(|it| it.reason.is_none());
        let dashes = mistakes.filter(|it| it.name == rules::DASH).count();
        assert_eq!(dashes, 2, "{name}: {:?}", outcome.findings);
    }
}

/// A bot that gets slower on its way to the player and dies there must look like that. Every mistake in how it grows and
/// when it dies is noticed.
#[test]
fn other_growths_are_noticed() {
    let text = flight("0.99");
    let [source, new] = with_conversion(&text);
    let outcome = compare("sce", [&source, &new]);
    assert_mistakes(&outcome, &[]);
    assert_eq!(outcome.findings.len(), 2, "{:?}", outcome.findings);
    for (name, value) in [
        ("EnableSizeShifting?", Value::Bool(false)),
        ("InitialSizeMultiplier", Value::Float(1.5)),
        ("MidSizeMultiplier", Value::Float(1.2)),
        ("EndSizeMultiplier", Value::Float(3.0)),
        ("InitialSizeDuration", Value::Float(0.5)),
        ("MidSizeDuration", Value::Float(2.0)),
        ("LifeTime?", Value::Bool(false)),
        ("LifeTime", Value::Float(1.5)),
    ] {
        let mut wrong = new.clone();
        let parts = wrong.parts.iter_mut();
        for bot in parts.filter(|part| part.extension == BOT.extension) {
            edit(&mut bot.content, &BOT, |record| {
                if record.name.to_string() == name {
                    record.value = value.clone();
                }
            });
        }
        let outcome = compare("sce", [&source, &wrong]);
        assert_mistakes(&outcome, &[rules::DASH; 2]);
    }
}

/// Every mistake in the dash of one bot that came from Aimbeast is noticed. One with a drawn
/// direction may only follow the movement, and that is named for both bots.
#[test]
fn other_dashes_from_aimbeast_are_noticed() {
    let [_, mut source] = with_conversion(&with_dash());
    for named in [0, 2] {
        let back = convert("scen", &source, "sce");
        let outcome = compare("scen", [&source, &back]);
        assert_mistakes(&outcome, &[]);
        assert_eq!(outcome.findings.len(), named, "{:?}", outcome.findings);
        for (from, to) in [
            (".abilmov", ".abilsprint"),
            ("SetToMovementKeys=true", "SetToMovementKeys=false"),
            ("AbilityDuration=0.1", "AbilityDuration=0.2"),
            ("ChargeTimer=", "ChargeTimer=1"),
            ("UseAbilityFrequency=0.", "UseAbilityFrequency=0.0"),
            ("MainVelocity=", "MainVelocity=-"),
        ] {
            let outcome = compare("scen", [&source, &replace(&back, from, to)]);
            assert_mistakes(&outcome, &[rules::DASH]);
        }
        let bots = source.parts.iter_mut();
        for bot in bots.filter(|part| part.extension == BOT.extension) {
            edit(&mut bot.content, &BOT, |record| {
                if record.name.to_string() == "BlinkTowardsMovDir?" {
                    record.value = Value::Bool(false);
                }
            });
        }
    }
}

/// Returns the small scenario with bots that push themselves up from the ground. They have this
/// gravity and more settings for their bodies, and can jump with a key.
fn with_boost(gravity: f64, body: &str) -> String {
    let bot = "CharacterProfile=Body\nAbilityUseTimer=0.1\nUseAbilityFrequency=1\n\
               UseAbilityFreqMinTime=0.3\nUseAbilityFreqMaxTime=0.5\nDodgeProfileNames=Ways";
    let names = format!("Name=Body\nAbilityProfileNames=Up.abilmov\n{body}\n");
    let sections = "[Dodge Profile]\nName=Ways\nMinTargetDistance=0\nMaxTargetDistance=100000\n\
                    ToggleForwardBack=false\nJumpFrequency=0.5\nMinJumpTime=0.2\nMaxJumpTime=0.4\n\
                    [Movement Ability Profile]\nName=Up\nMainVelocity=0\nUpVelocity=900\n\
                    AbilityDuration=0\nMaxCharges=1\nChargeTimer=3\nDelayAfterUse=0\n\
                    AIReuseTimer=0.01\nAIUseInCombat=true\nAIUseOnGround=true\n\
                    AIUseInAir=false\n[Map Data]";
    let text = scenario().replace("CharacterProfile=Body", bot);
    let text = text.replace("Name=Body\n", &names);
    let falls = format!("HasHead=false\nGravity={gravity}");
    let text = text.replace("HasHead=false\nGravity=0", &falls);
    text.replace("[Map Data]", sections)
}

/// Asserts that a comparison notices each wrong value in the files of a kind.
#[track_caller]
fn assert_noticed(text: &str, class: &Class, wrong: &[(&str, Value)]) {
    let [source, new] = with_conversion(text);
    assert_mistakes(&compare("sce", [&source, &new]), &[]);
    for (name, value) in wrong {
        let mut other = new.clone();
        let parts = other.parts.iter_mut();
        for part in parts.filter(|part| part.extension == class.extension) {
            edit(&mut part.content, class, |record| {
                if record.name.to_string() == *name {
                    record.value = value.clone();
                }
            });
        }
        let found = compare("sce", [&source, &other]).findings;
        let mistakes = found.iter().filter(|it| it.reason.is_none());
        let names: Vec<_> = mistakes.map(|it| it.name).collect();
        assert_eq!(names, [rules::CLIMB; 2], "{name}: {found:?}");
    }
}

/// Every mistake in the speed, the time or the number of the pushes up is noticed, whether events or
/// the jumps of a bot stand for them.
#[test]
fn other_pushes_up_are_noticed() {
    assert_noticed(
        &with_boost(1.225, "JumpVelocity=0"),
        &BOT,
        &[
            ("EnableEvents?", Value::Bool(false)),
            ("EventTrigger_1", Value::Str("ON SPAWN".into())),
            ("EventChance_1", Value::Float(0.3)),
            ("EventPowerMin_1", Value::Float(600.0)),
            ("EventInterval_1", Value::Float(1.0)),
        ],
    );
    assert_noticed(
        &with_boost(
            0.245,
            "JumpVelocity=900\nAirJumpVelocity=900\nAirJumpCount=1",
        ),
        &MOVEMENT,
        &[
            ("CanJump?", Value::Bool(false)),
            ("GameVersion", Value::Float(2.0)),
            ("JumpTimerMax", Value::Float(30.0)),
            ("JumpChance", Value::Float(0.01)),
        ],
    );
}

/// A jetpack that stands for a jump key moves its bot up and down like that key.
#[test]
fn jetpacks_jump_like_keys() {
    let body = "JumpVelocity=900\nAirJumpVelocity=900\nAirJumpCount=1000";
    let text = with_boost(0.6125, body).replace("AbilityProfileNames=Up.abilmov\n", "");
    let stage = Stage {
        room: 4000.0,
        start: 0.0,
        reach: [0.0; 2],
        strength: [0.0; 2],
    };
    let habits = climbers(&text).map(|climber| Habit::new(&climber, &stage));
    let gap = habits[0].gap(&habits[1]);
    assert!(gap < 5.0, "{gap:.1}: {} and {}", habits[0], habits[1]);
}

/// Returns how the bot of a scenario that falls moves up and down, there and in the conversion.
fn climbers(text: &str) -> [Climber; 2] {
    let [source, new] = with_conversion(text);
    let files = common::find_in(&new);
    let worlds = [
        super::read("sce", &source.content, &find_nothing),
        super::read("scen", &new.content, &files),
    ];
    worlds.map(|world| {
        let world = world.expect("the scenario can be read");
        let climber = world.targets.into_iter().find_map(|it| it.climber);
        climber.expect("the bot falls")
    })
}

/// A bot whose jetpack does nothing, or would hold it down in Aimbeast, still leaves the floor as fast as in
/// KovaaKs, and not less often.
#[test]
fn bots_with_weak_jetpacks_still_jump() {
    for fuel in ["0", "1000"] {
        let body = format!(
            "HasJetpack=true\nJetpackThrust=400\nJetpackMaxZVelocity=600\nJetpackFullFuelTime={fuel}\n\
             JetpackActivationDelay=0.8\nGravity=0.85\nJumpVelocity=1100\nCanPogoJump=true"
        );
        let text = with_boost(1.0, &body).replace("AbilityProfileNames=Up.abilmov\n", "");
        let text = text.replace("JumpFrequency=0.5", "JumpFrequency=1");
        let [old, new] = climbers(&text).map(|climber| climber.play(4000.0));
        let is_as_fast = (old.speed / new.speed - 1.0).abs() < 0.02;
        assert!(old.starts > 0.0 && is_as_fast, "{fuel}: {old} and {new}");
        assert!(new.starts > 0.9 * old.starts, "{fuel}: {old} and {new}");
    }
}

/// Returns the small scenario with bots that push themselves up and along their keys, also in the
/// air. The push has more settings, and the bots keep each side for this time.
fn with_leap(push: &str, time: f64) -> String {
    let along = format!(
        "MainVelocity=400\nMainVelocitySetToMovementKeys=true\nNegateGravityForDuration=true\n{push}"
    );
    let sides =
        format!("Name=Ways\nToggleLeftRight=true\nMinLRTimeChange={time}\nMaxLRTimeChange={time}");
    let text = with_boost(1.225, "JumpVelocity=0").replace("MainVelocity=0", &along);
    let text = text.replace("AIUseInAir=false", "AIUseInAir=true");
    text.replace(
        "[Dodge Profile]\nName=Ways",
        &format!("[Dodge Profile]\n{sides}"),
    )
}

/// Every mistake in the time, the speed and the direction of the leaps is noticed, and so is a wrong
/// end of a life that they end.
#[test]
fn other_leaps_are_noticed() {
    assert_noticed(
        &with_leap("ChargesOnSpawn=0", 0.5),
        &BOT,
        &[
            ("EnableLeap?", Value::Bool(false)),
            ("LeapOnHit?", Value::Bool(true)),
            ("LeapChance", Value::Float(0.3)),
            ("LeapInterval", Value::Float(1.0)),
            ("Leap Z Boost Min", Value::Float(300.0)),
            ("LeapDistanceMin", Value::Float(100.0)),
            ("LeapTowardsMovDir?", Value::Bool(false)),
        ],
    );
    assert_noticed(
        &with_leap("ChargesOnSpawn=1\nHealthRestore=-60", 100.0),
        &BOT,
        &[
            ("LeapInterval", Value::Float(1.0)),
            ("LeapLeftWeight", Value::Float(1.0)),
            ("LifeTime?", Value::Bool(false)),
            ("LifeTime", Value::Float(1.0)),
            ("EventPowerMin_1", Value::Float(-200.0)),
            ("EventTriggered_1", Value::Str("DESTROY".into())),
        ],
    );
}

/// A jetpack of KovaaKs runs out of fuel, so a bot with one leaves the floor in another way. That is
/// only fine as long as nothing else differs.
#[test]
fn fuel_explains_other_pushes_up() {
    let text = with_boost(
        1.225,
        "HasJetpack=true\nJetpackThrust=3000\nJetpackMaxZVelocity=300\nJetpackFullFuelTime=1\n\
         JetpackFuelIncPerSec=0.2\nJetpackFuelRegensInAir=true\nJumpVelocity=400",
    );
    let [source, mut new] = with_conversion(&text);
    let outcome = compare("sce", [&source, &new]);
    assert_mistakes(&outcome, &[]);
    assert_eq!(outcome.findings.len(), 2, "{:?}", outcome.findings);
    for bot in new
        .parts
        .iter_mut()
        .filter(|it| it.extension == BOT.extension)
    {
        edit(&mut bot.content, &BOT, |record| {
            if record.name.to_string() == "EventsCount" {
                record.value = Value::Int(0);
            }
        });
    }
    assert_mistakes(&compare("sce", [&source, &new]), &[rules::CLIMB; 2]);
}

/// A wall that stops nothing is kept, unless it would stop shots. Anything else is noticed.
#[test]
fn walls_that_stop_nothing_are_noticed() {
    let name = "DefaultNoCollision";
    for ahead in [-900.0, 900.0] {
        let [source, new] = with_conversion(&with_wall(name, ahead));
        let outcome = compare("sce", [&source, &new]);
        assert!(outcome.findings.is_empty(), "{:?}", outcome.findings);
        let [_, without] = to_aimbeast();
        assert_mistakes(&compare("sce", [&source, &without]), &[rules::VIEW]);
    }
    let [source, new] = with_conversion(&with_wall(name, 400.0));
    let outcome = compare("sce", [&source, &new]);
    assert_mistakes(&outcome, &[]);
    assert_eq!(outcome.findings.len(), 1, "{:?}", outcome.findings);
    let [_, solid] = with_conversion(&with_wall("Default", 400.0));
    assert_mistakes(&compare("sce", [&source, &solid]), &[rules::LINES]);
}

/// Returns the small scenario with a floating player and two places, each with a list of its own. The larger balls of the first list appear beside the others.
fn with_lists() -> String {
    let ball = |(name, radius): (&str, u32)| {
        format!(
            "[Bot Profile]\nName={name}\nCharacterProfile={name}\n[Character Profile]\nName={name}\nMaxHealth=100\n\
             MainBBType=Spheroid\nMainBBHeight={}\nMainBBRadius={radius}\nMainBBHasHead=false\nGravity=0\nMaxSpeed=0\n\
             MinRespawnDelay=0.25\nMaxRespawnDelay=0.25\n",
            2 * radius
        )
    };
    let place = |(name, side): (&str, i32)| {
        let place = format!("800.0, {side}.0, 200.0");
        let more = format!(
            r#""properties":[{{"name":"TeamMask","value":2}},{{"name":"PermittedCharacterProfiles","value":"{name}"}}]"#
        );
        object("gameObject", "SpawnPoint", [&place, "1.0, 1.0, 1.0"], &more) + ","
    };
    let balls = [("A", 20), ("B", 40), ("C", 20), ("D", 20)]
        .map(ball)
        .concat();
    let places = [("A", -300), ("B", -600), ("C", 300), ("D", 600)]
        .map(place)
        .concat();
    let lists = "[Bot Rotation Profile]\nName=Left\nProfileNames=A;B;A\nRandomized=false\n\
                 [Bot Rotation Profile]\nName=Right\nProfileNames=C;D;C;D;C\nRandomized=false\n";
    scenario()
        .replacen("Gravity=1", "Gravity=0", 1)
        .replacen(r#""value":2}]"#, r#""value":4}]"#, 1)
        .replacen(
            "AddedBots=One.bot;Two.bot",
            "AddedBots=Left.rot;Right.rot",
            1,
        )
        .replacen("[Map Data]", &format!("{balls}{lists}[Map Data]"), 1)
        .replacen("\"objects\":[", &format!("\"objects\":[{places}"), 1)
}

/// Moves the first teleporter of a map to the side, which is a way out.
fn move_way_out(record: &mut Record) {
    /// How far it moves.
    const ASIDE: f32 = 100.0;
    let Value::Structs(portals) = &mut record.value else {
        return;
    };
    if record.name.to_string() != "Teleporters" {
        return;
    }
    let tags = portals.elements.first_mut().expect("there are some");
    let place = tags.iter_mut().find_map(|tag| match &mut tag.value {
        TagValue::Transform(place) => Some(place),
        _ => None,
    });
    for tag in place.expect("it has a place") {
        if let (TagValue::Vector([_, side, _]), true) = (
            &mut tag.value,
            tag.name.to_string().starts_with("Translation"),
        ) {
            *side += ASIDE;
        }
    }
}

/// Bots that appear in teleporters are where these lead, and larger ones may be closer instead. A wrong way out is noticed.
#[test]
fn teleporters_lead_bots_to_their_places() {
    let [source, mut new] = with_conversion(&with_lists());
    assert_mistakes(&compare("sce", [&source, &new]), &[]);
    edit(part(&mut new, &MAP), &MAP, move_way_out);
    let outcome = compare("sce", [&source, &new]);
    assert_mistakes(&outcome, &[rules::TARGETS, rules::PLACES]);
}

/// A spawn point of an old map without a place is lower in files of version 2.4 and before.
#[test]
fn old_spawn_points_without_a_place_are_lower() {
    let map = "\nreflex map version 8\nglobal\n\tentity\n\t\ttype PlayerSpawn\n";
    let text = scenario();
    let (settings, _) = text.split_once("[Map Data]").expect("it has a map");
    for (version, height) in [
        ("2.0.5.3", -3340.0),
        ("2.4.1", -3340.0),
        ("v2.8.2", -3340.0),
        ("3.7.7", 0.0),
        ("2.4", 0.0),
    ] {
        let text = format!("GameVersion={version}\nMapScale=2\n{settings}[Map Data]{map}");
        let world = super::kovaaks::read(text.as_bytes()).expect("it is valid");
        let [_, _, found] = world.starts[0].middle;
        assert!((found - height - 170.0).abs() < 1e-6, "{version}: {found}");
    }
}

/// Nobody falls between two blocks that touch each other.
#[test]
fn seams_carry_a_body() {
    let solid = |side: f64| Solid {
        body: Body::around(&[
            [-50.0, side, 0.0],
            [50.0, side, 0.0],
            [-50.0, 50.0 * side.signum(), 0.0],
            [50.0, 50.0 * side.signum(), 0.0],
            [0.0, 25.0 * side.signum(), -10.0],
        ])
        .expect("it is not flat"),
        block: 0,
        name: String::new(),
        is_seen: true,
        stops_bodies: true,
        stops_shots: true,
    };
    let world = World {
        solids: vec![solid(-1e-6), solid(1e-6)],
        ..World::default()
    };
    let ground = world.ground([0.0, 0.0, 100.0]).expect("there is one");
    assert!(ground.abs() < 1e-6, "{ground}");
    assert_eq!(world.ground([0.0, 60.0, 100.0]), None);
}

/// A bot of KovaaKs that moves gets out of the wall in which it begins. One of Aimbeast that only flies up and down does not, so it has to begin there, and one that never moves stays.
#[test]
fn bots_get_out_of_walls() {
    let wall = with_wall("Default", 785.0);
    let begins = |text: &str| {
        let world = super::kovaaks::read(text.as_bytes()).expect("it is valid");
        let one = world.targets.into_iter().find(|it| it.name == "One");
        let one = one.expect("it is there");
        [&one.places, &one.freed].map(|places| places[0].middle[0])
    };
    let body = "MainBBHasHead=false\nGravity=0\nMaxSpeed=0";
    let flies = wall.replacen(body, &format!("{body}\nIsFlyer=true"), 1);
    assert_eq!(begins(&wall), [800.0; 2]);
    let [at, freed] = begins(&flies);
    assert!(at == 800.0 && (freed - 815.0).abs() < 1e-6, "{at} {freed}");
}

/// A dome is hollow and closed at the top, half a ball is full, and a quarter of it is only on one side.
#[test]
fn domes_and_half_balls_are_round() {
    let way = |name: &str, from: Vector, direction: Vector| {
        let bodies = shapes::mesh(name).expect("it is known").iter();
        let ways = bodies.filter_map(|body| body.enter(from, direction));
        ways.min_by(f64::total_cmp)
    };
    let down = [0.0, 0.0, -1.0];
    for (name, from, direction, expected) in [
        ("Dome", [0.1, 0.05, 2.0], down, Some(1.0)),
        ("Dome", [0.1, 0.05, 0.0], [0.0, 0.0, 1.0], Some(0.9)),
        ("Dome", [0.5, 0.1, 2.0], down, Some(1.14)),
        ("Hemisphere", [-0.5, -0.1, 2.0], down, Some(1.14)),
        ("QuarterHemisphere", [0.5, 0.1, 2.0], down, Some(1.14)),
        ("QuarterHemisphere", [-0.5, 0.1, 2.0], down, None),
        ("Hemisphere", [0.5, 0.1, -1.0], [0.0, 0.0, 1.0], Some(1.0)),
    ] {
        let found = way(name, from, direction);
        let is_right = match (found, expected) {
            (Some(found), Some(expected)) => (found - expected).abs() < 0.02,
            (found, expected) => found == expected,
        };
        assert!(is_right, "{name} from {from:?}: {found:?}");
    }
}

/// A turned line and a level square allow every sum of their steps, and nothing else.
#[test]
fn places_are_sums_of_two_boxes() {
    let turn = Turn::rotator([0.0, 0.0, 30.0]);
    let place = Place {
        middle: [500.0, 0.0, 0.0],
        turn,
        half: [100.0, 0.0, 0.0],
        spread: [10.0, 10.0, 0.0],
    };
    for (along, aside, expected) in [
        ([100.0, 0.0, 0.0], [10.0, -10.0, 0.0], 0.0),
        ([100.0, 0.0, 0.0], [-10.0, 10.0, 0.0], 0.0),
        ([0.0, 30.0, 0.0], [-10.0, 10.0, 0.0], 30.0),
        ([0.0, 0.0, 0.0], [-40.0, 40.0, 0.0], 40.98),
    ] {
        let point = add(place.middle, add(turn.apply(along), aside));
        let gap = place.gap(point);
        assert!((gap - expected).abs() < 0.1, "{along:?} {aside:?}: {gap}");
    }
}

/// A list with one known mistake in one scenario.
static EXAMPLE: Limits = Limits {
    known: &[Known {
        cause: "an example",
        findings: &[rules::TARGETS],
        scenarios: &["Example"],
    }],
    unchecked: &[],
};

/// A new mistake fails the check of all scenarios, and so does a known one that is gone.
#[test]
fn known_mistakes_have_to_stay_true() {
    let [source, mut new] = without_ties();
    let fixed = ("Example".to_owned(), compare("sce", [&source, &new]));
    let failures = EXAMPLE.judge(&[fixed]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    edit(&mut new.content, &SCENARIO, |record| {
        remove_first(record, "Bots")
    });
    let broken = || compare("sce", [&source, &new]);
    let failures = EXAMPLE.judge(&[("Example".to_owned(), broken())]);
    assert!(failures.is_empty(), "{failures:?}");
    let all = ["Example", "Small"].map(|name| (name.to_owned(), broken()));
    let failures = EXAMPLE.judge(&all);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].starts_with("Small"), "{failures:?}");
}

/// Returns a world with some boxes from their lowest to their highest corner.
fn boxes(bounds: &[[Vector; 2]]) -> World {
    let cube = &block("SM_Cube_1x1").expect("the block is known")[0];
    let solids = bounds.iter().enumerate().map(|(index, [low, high])| {
        let scale = [0, 1, 2].map(|axis| (high[axis] - low[axis]) / 100.0);
        let place = [low[0], high[1], low[2]];
        Solid {
            body: cube.placed(scale, &Turn::NONE, place),
            block: index,
            name: "box".to_owned(),
            is_seen: true,
            stops_bodies: true,
            stops_shots: true,
        }
    });
    World {
        solids: solids.collect(),
        ..World::default()
    }
}

/// A body that begins in the ground is moved up, and one that also begins in a wall up and aside.
#[test]
fn bodies_are_moved_out_of_blocks() {
    let floor = [[-500.0, -500.0, -50.0], [400.0, 500.0, 0.0]];
    let wall = [[400.0, -500.0, -50.0], [450.0, 500.0, 500.0]];
    let world = boxes(&[floor, wall]);
    let size = [35.0, 85.0];
    for (from, to) in [
        ([0.0, 0.0, 1.0], [0.0, 0.0, 85.0]),
        ([380.0, 0.0, 1.0], [365.0, 0.0, 85.0]),
        ([380.0, 0.0, 200.0], [365.0, 0.0, 200.0]),
        ([300.0, 0.0, 200.0], [300.0, 0.0, 200.0]),
    ] {
        let found = world.beside_blocks(from, size);
        let gaps = [0, 1, 2].map(|axis| (found[axis] - to[axis]).abs());
        assert!(
            gaps.iter().all(|gap| *gap < 0.01),
            "{found:?} from {from:?}"
        );
    }
}

/// Nobody falls between two blocks that nearly touch each other.
#[test]
fn seams_are_no_holes() {
    let one = [[-500.0, -500.0, -50.0], [-0.1, 500.0, 0.0]];
    let other = [[0.1, -500.0, -50.0], [500.0, 500.0, 0.0]];
    let person = Person {
        middle: [0.0, 0.0, 85.0],
        yaw: 0.0,
        half: 85.0,
        eyes: 75.0,
        floats: false,
        moves: false,
    };
    assert!(boxes(&[one, other]).rest(&person).fall.abs() < 0.01);
}

/// The names of the largest corner pieces are the other way round, so only `R_In` is one body there.
#[test]
fn largest_corner_pieces_have_the_other_names() {
    let count = |name: &str| block(name).expect("the block is known").len();
    let sizes = [("2x2", "R_Out"), ("4x4", "R_Out"), ("8x8", "R_In")];
    for (size, full) in sizes {
        for end in ["R_Out", "R_In"] {
            let is_one = count(&format!("SM_Platform_{size}_{end}")) == 1;
            assert_eq!(is_one, end == full, "{size} {end}");
        }
    }
}
