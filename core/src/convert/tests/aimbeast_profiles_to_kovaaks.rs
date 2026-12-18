//! Tests for the conversion of the player, the weapon, the bots and the map from
//! the files of an Aimbeast scenario to KovaaKs, one rule at a time.

use std::cell::RefCell;

use super::aimbeast_to_kovaaks::{Named, convert_with, encode, text, value};
use super::*;
use crate::games::FileName;
use crate::games::aimbeast::format::{StructArray, Tag, TagValue, Value};
use crate::games::aimbeast::schema::CLASSES;
use crate::games::kovaaks::format::{Document, Line, Map};

/// A file that a scenario needs: its name with the extension, and its records.
type File<'a> = (&'a str, Vec<Named>);

/// A converted scenario.
struct New {
    /// The new file.
    document: Document,
    /// What became of every record.
    report: Report,
}

/// Returns the value of the first setting with a key.
fn find<'a>(lines: &'a [Line], wanted: &str) -> Option<&'a str> {
    lines.iter().find_map(|line| match line {
        Line::Pair { key, value } if key == wanted => Some(value.as_str()),
        _ => None,
    })
}

impl New {
    /// Returns a setting of a profile.
    #[track_caller]
    fn get(&self, kind: &str, name: &str, key: &str) -> &str {
        let kind = format!("{kind} Profile");
        let mut sections = self.document.sections.iter();
        let section = sections
            .find(|section| section.name == kind && find(&section.lines, "Name") == Some(name));
        let section = section.expect("the profile exists");
        find(&section.lines, key).expect("the setting exists")
    }

    /// Asserts some settings of a profile.
    #[track_caller]
    fn assert_profile(&self, kind: &str, name: &str, expected: &[(&str, &str)]) {
        for (key, expected) in expected {
            assert_eq!(self.get(kind, name, key), *expected, "{key} in {name}");
        }
    }

    /// Asserts a setting of the scenario.
    #[track_caller]
    fn assert_top(&self, key: &str, expected: &str) {
        assert_eq!(value(&self.document, key), expected, "{key}");
    }

    /// Asserts that a source was reported once, with this outcome and a reason.
    #[track_caller]
    fn assert_source(&self, source: &str, outcome: Outcome, reason: &str) {
        assert_entry(&self.report, source, outcome, reason);
    }

    /// Returns the objects of the map with a name.
    fn objects(&self, name: &str) -> Vec<serde_json::Value> {
        let Map::Json(map) = &self.document.map else {
            panic!("the map is no JSON");
        };
        let map: serde_json::Value = serde_json::from_str(map).expect("the map is valid");
        let objects = map["objects"].as_array().expect("there are objects");
        let objects = objects.iter().filter(|object| object["name"] == name);
        objects.cloned().collect()
    }

    /// Returns where the spawn points of a team are, with their characters.
    fn places(&self, team: u64) -> Vec<[String; 2]> {
        let points = self.objects("SpawnPoint").into_iter();
        let points = points.filter(|point| point["properties"][1]["value"] == team);
        let places = points.map(|point| {
            let characters = &point["properties"][4]["value"];
            [&point["location"], characters].map(|text| text.as_str().unwrap_or_default().into())
        });
        places.collect()
    }
}

/// Converts a scenario with some changed records and some files.
fn convert(changes: &[Named], files: &[File]) -> New {
    let find_file = |name: &FileName| {
        let name = name.to_string();
        let (_, records) = files.iter().find(|(file, _)| *file == name)?;
        let mut classes = CLASSES.iter();
        let class = classes.find(|class| name.ends_with(&format!(".{}", class.extension)))?;
        Some(encode(class, records.clone()))
    };
    let (document, report) = convert_with(changes, &find_file);
    New { document, report }
}

/// Converts a scenario with one bot.
fn convert_bot(records: Vec<Named>) -> New {
    convert(&[], &[("A.bot", records)])
}

/// Builds a true or false value.
fn flag(flag: bool) -> Value {
    Value::Bool(flag)
}

/// Builds a number value.
fn number(number: f32) -> Value {
    Value::Float(number)
}

/// Replaces some records.
fn change(mut records: Vec<Named>, changes: &[Named]) -> Vec<Named> {
    records.retain(|(name, _)| !changes.iter().any(|(changed, _)| changed == name));
    records.extend_from_slice(changes);
    records
}

/// Returns the records of a bot that uses some movement profiles in turn.
fn moving(profiles: &[&'static str]) -> Vec<Named> {
    let keys = [
        "MovementProfile01",
        "MovementProfile02",
        "MovementProfile03",
    ];
    let mut records = vec![
        ("EnableBotMovement?", flag(true)),
        ("MovementSpeed", number(500.0)),
        ("MovementProfilesCount", number(profiles.len() as f32)),
        ("SwapMovementProfiles?", flag(true)),
        ("CycleMovementProfiles?", flag(true)),
        ("DisableWallDetection?", flag(true)),
    ];
    records.extend(keys.into_iter().zip(profiles.iter().map(|name| text(name))));
    records
}

/// Returns the records of a movement profile with these times to the left and to
/// the right.
fn strafes(left: [f32; 2], right: [f32; 2]) -> Vec<Named> {
    vec![
        ("LeftMinTime", number(left[0])),
        ("LeftMaxTime", number(left[1])),
        ("RightMinTime", number(right[0])),
        ("RightMaxTime", number(right[1])),
    ]
}

/// Files are only looked for by names that cannot lead to another folder.
#[test]
fn files_stay_in_their_folder() {
    let names = RefCell::new(Vec::new());
    let find_file = |name: &FileName| {
        names.borrow_mut().push(name.to_string());
        (name.to_string() == "A.bot").then(|| b"damaged".to_vec())
    };
    let changes = [
        ("CharacterProfile", text("..\\Me")),
        ("Map", text("C:Box")),
        ("Bots", Value::Strs(vec!["A".into(), "a/b".into()])),
        ("BotsWeight", Value::Floats(vec![1.0; 2])),
    ];
    let (document, report) = convert_with(&changes, &find_file);
    for (source, reason) in [
        ("..\\Me.char", "no file can have this name"),
        ("C:Box.map", "no file can have this name"),
        ("a/b.bot", "no file can have this name"),
        ("A.bot", "this file is damaged"),
        ("LG.weap", "this file was not found"),
    ] {
        assert_entry(&report, source, Outcome::Approximated, reason);
    }
    assert_eq!(*names.borrow(), ["LG.weap", "A.bot"]);
    assert_eq!(value(&document, "BotCharacters"), "A.bot;a/b.bot;Bots.rot");
}

/// The player is as high as in Aimbeast, and the scenario may stop the legs but
/// not the fall.
#[test]
fn player_is_converted() {
    let character = vec![
        ("Weapon", text("Gun")),
        ("Health", number(150.0)),
        ("Invincible?", flag(false)),
        ("MovSpeed", number(700.0)),
        ("ADSMovSpeed", number(700.0)),
        ("CrouchMovSpeed", number(300.0)),
        ("ADSCrouchMovSpeed", number(300.0)),
        ("JumpVelocity", number(900.0)),
        ("GravityScale", number(2.0)),
    ];
    let files = [("Me.char", character)];
    let free = convert(&[("GravityMultiplier", number(0.5))], &files);
    free.assert_source("Me.char", Outcome::Converted, "");
    let expected = [
        ("MaxHealth", "150.0"),
        ("WeaponProfileNames", "Gun;;;;;;;"),
        ("CameraOffset", "X=0.000 Y=0.000 Z=75.000"),
        ("MainBBType", "Cylindrical"),
        ("MainBBHeight", "170.0"),
        ("MaxSpeed", "700.0"),
        ("MaxCrouchSpeed", "300.0"),
        ("CanCrouch", "true"),
        ("JumpVelocityMax", "900.0"),
        ("Gravity", "1.0"),
        ("InvinciblePlayer", "false"),
    ];
    free.assert_profile("Character", "Me", &expected);
    let still = convert(&[("DisablePlayerMovement?", flag(true))], &files);
    let expected = [
        ("MaxSpeed", "0.0"),
        ("CanCrouch", "false"),
        ("JumpVelocityMax", "0.0"),
        ("Gravity", "2.0"),
    ];
    still.assert_profile("Character", "Me", &expected);
}

/// Weapons keep their damage, their rate and their magazine.
#[test]
fn weapons_are_converted() {
    let convert_weapon = |changes: &[Named]| {
        let records = vec![
            ("WeaponCategory", text("FULL AUTO")),
            ("FireRate", number(1200.0)),
            ("BodyDamage", number(8.0)),
            ("HeadDamage", number(20.0)),
            ("InfiniteAmmo?", flag(true)),
        ];
        convert(&[], &[("LG.weap", change(records, changes))])
    };
    let beam = convert_weapon(&[]);
    beam.assert_source("LG.weap", Outcome::Converted, "");
    let expected = [
        ("Type", "Hitscan"),
        ("Category", "FullyAuto"),
        ("TimeBetweenShots", "0.05"),
        ("DamagePerShot", "8.0"),
        ("HeadshotCapable", "true"),
        ("HeadshotMultiplier", "2.5"),
        ("DamageAtMaxRange", "8.0"),
        ("MagazineMax", "0"),
        ("SpreadSSA", "1.0,1.0,-1.0,0.0"),
    ];
    beam.assert_profile("Weapon", "LG", &expected);
    let launcher = convert_weapon(&[
        ("WeaponCategory", text("SEMI AUTO")),
        ("WeaponType", text("PROJECTILE")),
        ("ProjectileVelocity", number(3000.0)),
        ("InfiniteAmmo?", flag(false)),
        ("AmmoCount", number(6.0)),
        ("ReloadTime", number(1.5)),
        ("Spread", number(10.0)),
        ("SpreadMoving", number(0.0)),
    ]);
    launcher.assert_source("LG.weap", Outcome::Approximated, "size of its projectiles");
    let expected = [
        ("Type", "Projectile"),
        ("Category", "SemiAuto"),
        ("MuzzleVelocityMax", "X=3000.000 Y=0.000 Z=0.000"),
        ("MagazineMax", "6"),
        ("ReloadTimeFromEmpty", "1.5"),
        ("SpreadSSA", "1.0,1.0,0.5,0.5"),
        ("SpreadMSA", "1.0,1.0,-1.0,0.0"),
    ];
    launcher.assert_profile("Weapon", "LG", &expected);
    let only_head = convert_weapon(&[("BodyDamage", number(0.0))]);
    let expected = [("DamagePerShot", "20.0"), ("HeadshotMultiplier", "1.0")];
    only_head.assert_profile("Weapon", "LG", &expected);
}

/// Each kind of body has the size that it has in Aimbeast.
#[test]
fn bodies_have_their_size() {
    let sphere = convert_bot(vec![("SphereRadiusMin", number(2.0))]);
    sphere.assert_source("A.bot", Outcome::Converted, "");
    let expected = [
        ("MainBBType", "Spheroid"),
        ("MainBBRadius", "50.0"),
        ("MainBBHeight", "100.0"),
        ("ProjBBRadius", "50.0"),
        ("MainBBHasHead", "false"),
    ];
    sphere.assert_profile("Character", "A", &expected);
    let capsule = convert_bot(vec![
        ("BotType", text("CAPSULE")),
        ("CapsuleHeightMin", number(0.5)),
        ("CapsuleHideHead?", flag(false)),
        ("CapsuleHeadRadiusMin", number(2.0)),
        ("CapsuleHeadVerticalOffset", number(10.0)),
    ]);
    capsule.assert_source("A.bot", Outcome::Approximated, "round ends");
    let expected = [
        ("MainBBType", "Cylindrical"),
        ("MainBBRadius", "35.0"),
        ("MainBBHeight", "120.0"),
        ("MainBBHasHead", "true"),
        ("MainBBHeadRadius", "35.0"),
        ("MainBBHeadOffset", "38.5"),
    ];
    capsule.assert_profile("Character", "A", &expected);
    let cube = convert_bot(vec![
        ("BotType", text("BOX")),
        ("BoxRandomDimensions?", flag(true)),
        ("BoxWidthMin", number(1.0)),
        ("BoxWidthMax", number(3.0)),
        ("BoxLengthMin", number(2.0)),
        ("BoxLengthMax", number(2.0)),
        ("BoxHeightMin", number(1.0)),
        ("BoxHeightMax", number(1.0)),
    ]);
    cube.assert_source("A.bot", Outcome::Approximated, "mean of the random ones");
    let expected = [
        ("MainBBType", "Cuboid"),
        ("MainBBRadius", "50.0"),
        ("MainBBHeight", "50.0"),
    ];
    cube.assert_profile("Character", "A", &expected);
}

/// Bots that only live for a while lose their health until then.
#[test]
fn life_time_takes_the_health() {
    let mut records = vec![
        ("Health", number(50.0)),
        ("LifeTime", number(2.0)),
        ("Invincible?", flag(true)),
    ];
    let bot = convert_bot(records.clone());
    bot.assert_top("InvincibleBots", "true");
    let expected = [("MaxHealth", "50.0"), ("HealthRegenPerSec", "0.0")];
    bot.assert_profile("Character", "A", &expected);
    records.push(("LifeTime?", flag(true)));
    let bot = convert_bot(records);
    bot.assert_profile("Character", "A", &[("HealthRegenPerSec", "-25.0")]);
}

/// If only headshots count, the bots only take those, unless they have no head.
#[test]
fn only_headshots_need_a_head() {
    let rules = [
        ("OnlyHeadshot?", flag(true)),
        ("ScorePerHeadshot", number(3.0)),
    ];
    let body = vec![
        ("BotType", text("CAPSULE")),
        ("CapsuleHideHead?", flag(false)),
    ];
    let bot = convert(&rules, &[("A.bot", body)]);
    bot.assert_profile("Character", "A", &[("HeadshotOnly", "true")]);
    bot.assert_profile("Weapon", "LG", &[("HeadshotCapable", "true")]);
    bot.assert_top("ScorePerHit", "3.0");
    bot.assert_source("OnlyHeadshot?=true", Outcome::Converted, "");
    let ball = convert(&rules, &[("A.bot", Vec::new())]);
    ball.assert_profile("Character", "A", &[("HeadshotOnly", "false")]);
    ball.assert_source("A.bot", Outcome::Approximated, "this bot has none");
}

/// Movement profiles keep their times. A bot that finishes its way has the next
/// one later.
#[test]
fn movement_profiles_are_converted() {
    let fast = change(
        strafes([0.2, 0.4], [0.2, 0.4]),
        &[
            ("ForwardMaxTime", number(0.5)),
            ("BackMaxTime", number(0.5)),
            ("ForcedLR?", flag(false)),
        ],
    );
    let bot = |finishes: bool| {
        let changes = [
            ("SwapProfileTimeMin", number(0.1)),
            ("SwapProfileTimeMax", number(2.0)),
            ("FinishDodgeBeforeSwap?", flag(finishes)),
            ("KeepDistanceFromPlayer?", flag(true)),
            ("DistanceFromPlayerMin", number(300.0)),
        ];
        change(moving(&["Slow", "Fast"]), &changes)
    };
    let convert_swaps = |finishes: bool| {
        let files = [
            ("Slow.lmp", strafes([0.4, 1.2], [0.1, 0.3])),
            ("Fast.lmp", fast.clone()),
            ("A.bot", bot(finishes)),
        ];
        convert(&[], &files)
    };
    let new = convert_swaps(false);
    let expected = [
        ("CharacterProfile", "A"),
        ("DodgeProfileNames", "Slow;Fast"),
        ("DodgeProfileWeights", "1.0;1.0"),
        ("RandomizeDodgeProfiles", "false"),
        ("DodgeProfileMinChangeTime", "0.1"),
        ("DodgeProfileMaxChangeTime", "2.0"),
        ("NoDodging", "false"),
    ];
    new.assert_profile("Bot", "A", &expected);
    let expected = [
        ("ToggleLeftRight", "true"),
        ("ToggleForwardBack", "false"),
        ("MinLRTimeChange", "0.4"),
        ("MaxLRTimeChange", "1.2"),
        ("LeftStrafeTimeMult", "1.0"),
        ("RightStrafeTimeMult", "0.25"),
        ("MinTargetDistance", "300.0"),
        ("MaxTargetDistance", "600.0"),
    ];
    new.assert_profile("Dodge", "Slow", &expected);
    new.assert_source("Slow.lmp", Outcome::Converted, "");
    let expected = [("ToggleForwardBack", "true"), ("MaxFBTimeChange", "0.5")];
    new.assert_profile("Dodge", "Fast", &expected);
    new.assert_source("Fast.lmp", Outcome::Approximated, "directions alternate");
    let expected = [
        ("DodgeProfileMinChangeTime", "0.3"),
        ("DodgeProfileMaxChangeTime", "2.0"),
    ];
    convert_swaps(true).assert_profile("Bot", "A", &expected);
}

/// A bot that does not swap its movement profile always has the first one, and one
/// without movement stands still.
#[test]
fn unused_movement_is_left_out() {
    let convert = |changes: &[Named]| convert_bot(change(moving(&["Slow", "Fast"]), changes));
    let one = convert(&[("SwapMovementProfiles?", flag(false))]);
    one.assert_profile("Bot", "A", &[("DodgeProfileNames", "Slow")]);
    one.assert_source("Slow.lmp", Outcome::Approximated, "not found");
    let still = convert(&[("EnableBotMovement?", flag(false))]);
    let expected = [("DodgeProfileNames", ""), ("NoDodging", "true")];
    still.assert_profile("Bot", "A", &expected);
    let random = convert(&[
        ("CycleMovementProfiles?", flag(false)),
        ("MovementProfileWeight01", number(3.0)),
    ]);
    let expected = [
        ("DodgeProfileWeights", "3.0;1.0"),
        ("RandomizeDodgeProfiles", "true"),
    ];
    random.assert_profile("Bot", "A", &expected);
}

/// A recorded movement gets the times between its changes, of which one that never
/// ends does not count.
#[test]
fn recorded_movement_becomes_random() {
    let actions = ["Left", "Left", "Idle", "Right", "Left", "Right", "End"];
    let actions = actions.map(|action| action.into()).to_vec();
    let bot = change(moving(&["Tape"]), &[("MovementProfilesType", text("TDS"))]);
    let starts = vec![0.0, 0.5, 1.0, 1.5, 2.0, 3.0, 3.5, f32::INFINITY];
    let tape = vec![
        ("A_Idle_Actions", Value::Strs(actions)),
        ("A_Idle_Times", Value::Floats(starts)),
    ];
    let new = convert(&[], &[("A.bot", bot), ("Tape.tds", tape)]);
    let expected = [
        ("MinLRTimeChange", "1.0"),
        ("MaxLRTimeChange", "1.0"),
        ("LeftStrafeTimeMult", "1.0"),
        ("RightStrafeTimeMult", "0.5"),
        ("StrafeSwapMaxPause", "0.25"),
    ];
    new.assert_profile("Dodge", "Tape", &expected);
    new.assert_source("Tape.tds", Outcome::Approximated, "similar times");
}

/// Bots fly by their own times, with a jetpack, or because an event moves them.
#[test]
fn flight_is_converted() {
    let convert = |changes: &[Named]| {
        let records = change(moving(&["Slow"]), &[("GravityScale", number(1.0))]);
        convert_bot(change(records, changes))
    };
    let own = convert(&[
        ("Fly System", text("V2 (LMP)")),
        ("FlyUpMinTime", number(0.5)),
        ("FlyDownMinTime", number(0.5)),
        ("FlyUpSpeed", number(300.0)),
    ]);
    let expected = [
        ("IsFlyer", "true"),
        ("Gravity", "0.0"),
        ("FlightVelocityUp", "300.0"),
        ("FlightVelocityDown", "500.0"),
        ("FlightAccelUp", "4096.0"),
    ];
    own.assert_profile("Character", "A", &expected);
    let expected = [
        ("AlterateJumpCrouchInput", "true"),
        ("ToggleUpDownMinTime", "0.5"),
        ("ToggleUpDownMaxTime", "1.0"),
    ];
    own.assert_profile("Dodge", "Slow", &expected);
    let jets = convert(&[("Fly System", text("JETPACK"))]);
    let expected = [
        ("HasJetpack", "true"),
        ("JetpackThrust", "4000.0"),
        ("JetpackMaxZVelocity", "500.0"),
        ("Gravity", "1.0"),
    ];
    jets.assert_profile("Character", "A", &expected);
    let event = convert(&[
        ("EnableEvents?", flag(true)),
        ("EventsCount", number(2.0)),
        ("EventChance_1", number(1.0)),
        ("EventPowerMin_1", number(-200.0)),
        ("EventPowerMax_1", number(200.0)),
        ("FlyMovementSpeed", number(400.0)),
        ("MinimumDistanceThreshold", number(200.0)),
    ]);
    event.assert_profile("Character", "A", &[("FlightVelocityUp", "400.0")]);
    let expected = [
        ("ToggleUpDownMinTime", "0.5"),
        ("UpDownSwapPauseMaxTime", "2.0"),
    ];
    event.assert_profile("Dodge", "Slow", &expected);
    event.assert_source("A.bot", Outcome::Approximated, "up and down is an estimate");
    let second = "A.bot: TIMER, FLY UP/DOWN";
    event.assert_source(second, Outcome::NotConverted, "not converted yet");
}

/// The delay of the scenario is the one of every bot, but not if they spawn at
/// once.
#[test]
fn spawn_delay_is_the_bots_own() {
    let delay = |system: &str| {
        let rules = [
            ("SpawningSystem", text(system)),
            ("CustomSpawnDelay?", flag(true)),
            ("CustomSpawnDelay", number(0.5)),
            ("CustomSpawnDelayMax", number(0.75)),
        ];
        let new = convert(&rules, &[("A.bot", Vec::new())]);
        ["MinRespawnDelay", "MaxRespawnDelay"].map(|key| new.get("Character", "A", key).to_owned())
    };
    assert_eq!(delay("NORMAL"), ["0.5", "0.75"]);
    assert_eq!(delay("INSTANT"), ["0.001", "0.001"]);
}

/// Points include the factor that all bots have, and have a reason if the bots
/// differ.
#[test]
fn factors_of_the_bots_are_included() {
    let rules = [
        ("ScorePerKill", number(10.0)),
        ("Bots", Value::Strs(vec!["A".into(), "B".into()])),
        ("BotsWeight", Value::Floats(vec![1.0; 2])),
    ];
    let bot = |factor| vec![("KillScoreMultiplier", number(factor))];
    let same = convert(&rules, &[("A.bot", bot(2.5)), ("B.bot", bot(2.5))]);
    same.assert_top("ScorePerKill", "25.0");
    same.assert_source("ScorePerKill=10", Outcome::Approximated, "own factor");
    let other = convert(&rules, &[("A.bot", bot(2.5)), ("B.bot", bot(1.0))]);
    other.assert_top("ScorePerKill", "10.0");
    let reason = "different factors";
    other.assert_source("ScorePerKill=10", Outcome::Approximated, reason);
}

/// A block of a map: its kind, its place, its turn and its scale.
type Block = (&'static str, [f32; 3], [f32; 4], [f32; 3]);

/// No turn.
const STRAIGHT: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// A quarter turn, after which ahead is to the right.
const QUARTER: [f32; 4] = [0.0, 0.0, 0.707_106_77, 0.707_106_77];

/// Builds both records for some blocks.
fn blocks([kinds, places]: [&'static str; 2], blocks: &[Block]) -> Vec<Named> {
    let classes = blocks.iter().map(|(kind, ..)| {
        let path = format!("/Game/Aimbeast/Editor/Blocks/{kind}.{kind}_C");
        path.as_str().into()
    });
    let tag = |name: &str, value| Tag {
        name: name.into(),
        array_index: 0,
        value,
    };
    let transforms = blocks.iter().map(|(_, position, rotation, scale)| {
        vec![
            tag("Rotation", TagValue::Quat(*rotation)),
            tag("Translation", TagValue::Vector(*position)),
            tag("Scale3D", TagValue::Vector(*scale)),
        ]
    });
    let transforms = StructArray {
        name: places.into(),
        array_index: 0,
        struct_name: "Transform".into(),
        guid: [0; 16],
        elements: transforms.collect(),
    };
    vec![
        (kinds, Value::Strs(classes.collect())),
        (places, Value::Structs(transforms)),
    ]
}

/// Builds a map with a floor, of which the top is at 100, some other blocks, a
/// place for the player 50 cm above the floor, and places for the bots with their
/// numbers.
fn map(others: &[Block], bots: &[(i32, [f32; 3])]) -> Vec<Named> {
    let corner = [-1000.0, 1000.0, 0.0];
    let floor = ("SM_Cube_1x1", corner, STRAIGHT, [20.0, 20.0, 1.0]);
    let solids = [&[floor], others].concat();
    let mut records = blocks(["Objects", "ObjectsTransform"], &solids);
    let player = ("P_Spawn", [-500.0, 20.0, 150.0], QUARTER, [0.2; 3]);
    records.extend(blocks(["PSpawnPoints", "PSpawnPointsTransform"], &[player]));
    let places = bots.iter();
    let places: Vec<_> = places
        .map(|(_, place)| ("AI_Spawn", *place, STRAIGHT, [0.2; 3]))
        .collect();
    records.extend(blocks(["AISpawnPoints", "AISpawnPointsTransform"], &places));
    let groups = bots.iter().map(|(group, _)| *group).collect();
    records.push(("AISpawnPointsGroups", Value::Ints(groups)));
    records
}

/// Blocks become brushes in the same place, although the origin of a block is at
/// its left side and the one of a brush at its right side.
#[test]
fn blocks_become_brushes() {
    let position = [100.0, 200.0, 300.0];
    let cube = ("SM_Cube_1x1", position, QUARTER, [2.0, 3.0, 4.0]);
    let mut records = map(&[cube], &[(1, [500.0, 0.0, 400.0])]);
    let position = [0.0, 0.0, 100.0];
    let wall = ("Invisible_Block", position, STRAIGHT, [1.0, 2.0, 5.0]);
    let walls = ["InvisibleWalls", "InvisibleWallsTransform"];
    records.extend(blocks(walls, &[wall]));
    let new = convert(&[], &[("Box.map", records)]);
    new.assert_top("MapScale", "1.0");
    let cubes = new.objects("Default");
    assert_eq!(cubes.len(), 2);
    assert_eq!(cubes[1]["mesh"], "Cube");
    assert_eq!(cubes[1]["scale"], "2.000000, 3.000000, 4.000000");
    let numbers = |key: &str| -> Vec<f64> {
        let text = cubes[1][key].as_str().expect("there are numbers");
        let numbers = text.split(", ").map(str::parse);
        numbers.map(|it| it.expect("it is a number")).collect()
    };
    let expected = [[400.0, 200.0, 300.0], [0.0, 0.0, 90.0]];
    for (key, expected) in ["location", "rotation"].into_iter().zip(expected) {
        let found = numbers(key);
        let steps = found.iter().zip(expected).map(|(a, b)| (a - b).abs());
        assert!(steps.fold(0.0, f64::max) < 0.01, "{key}: {found:?}");
    }
    let walls = new.objects("Clip");
    assert_eq!(walls.len(), 1);
    assert_eq!(walls[0]["location"], "0.000000, -200.000000, 100.000000");
}

/// The player stands on the ground, and bots are either there or where their
/// spawn points are.
#[test]
fn spawn_points_are_converted() {
    let bots = ["A", "B", "A"].map(|name| name.into()).to_vec();
    let rules = [
        ("Bots", Value::Strs(bots)),
        ("BotsWeight", Value::Floats(vec![1.0; 3])),
        ("BotsGroups", Value::Ints(vec![1, 1, 2])),
    ];
    let points = [(1, [500.0, 10.0, 400.0]), (2, [600.0, 20.0, 400.0])];
    let files = [
        ("Box.map", map(&[], &points)),
        ("A.bot", Vec::new()),
        ("B.bot", vec![("SpawnInAir?", flag(false))]),
    ];
    let new = convert(&rules, &files);
    assert_eq!(new.places(1), [["-500.000000, 20.000000, 187.000000", ""]]);
    let expected = [
        ["500.000000, 10.000000, 400.000000", "A (group 1)"],
        ["500.000000, 10.000000, 125.000000", "B"],
        ["600.000000, 20.000000, 400.000000", "A (group 2)"],
    ];
    assert_eq!(new.places(2), expected);
    new.assert_source("Box.map", Outcome::Approximated, "on top of the ground");
}

/// What a map has no place for is added, and unknown things are reported.
#[test]
fn odd_maps_are_completed() {
    let nan = [f32::NAN; 3];
    let odd = [
        ("SM_Cube_1x1", [0.0; 3], STRAIGHT, [-1.0, 1.0, 1.0]),
        ("Kill_Block", [0.0; 3], STRAIGHT, [1.0; 3]),
        ("SM_Cube_1x1", nan, [0.0; 4], [f32::INFINITY; 3]),
    ];
    let new = convert(&[], &[("Box.map", map(&odd, &[]))]);
    let reason = "no spawn point for the bots";
    new.assert_source("Box.map", Outcome::Approximated, reason);
    for (source, reason) in [
        ("Box.map: 1 x SM_Cube_1x1", "mirrored"),
        ("Box.map: 1 x Kill_Block", "does not know"),
    ] {
        new.assert_source(source, Outcome::NotConverted, reason);
    }
    assert_eq!(new.objects("Default").len(), 2);
    assert_eq!(new.places(2).len(), 1);
    let empty = convert(&[], &[("Box.map", Vec::new())]);
    empty.assert_source("Box.map", Outcome::Approximated, "plain floor");
    assert_eq!(empty.objects("Default").len(), 1);
    assert_eq!([1, 2].map(|team| empty.places(team).len()), [1, 1]);
}
