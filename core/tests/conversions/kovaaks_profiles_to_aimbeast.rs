//! Tests for the conversion of the player, the weapons and the bots from KovaaKs
//! to Aimbeast, one rule at a time.

use super::*;
use aimbeast::Aimbeast;
use aimbeast::file::format::{Container, SaveObject, Tag, TagValue, Value};
use aimbeast::file::schema::CLASSES;
use contracts::Effort;
use contracts::scenario::profiles::{Change, Half, Held, Range};
use contracts::scenario::{BotKind, Scenario};
use contracts::trainer::{FileName, FindFile, Trainer, find_nothing};
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};
use kovaaks::Kovaaks;
use physics::obstacles::Obstacles;

mod below_zero;
mod weapon_details;

/// Returns the gravity in Aimbeast that is as strong as one in KovaaKs. Their worlds pull with 1350 and 800 cm/s².
fn pull(gravity: f64) -> Value {
    float((gravity * 800.0 / 1350.0) as f32)
}

/// Settings of every scenario here.
const TOP: &str = "Name=Box\nPlayerProfile=Me\nAddedBots=A.bot\nMapName=Box.map\n";

/// A player with a weapon, and a bot that moves to both sides.
const PROFILES: &str = "\
    [Character Profile]\nName=Me\nWeaponProfileNames=Gun;;\n\
    [Weapon Profile]\nName=Gun\n\
    [Bot Profile]\nName=A\nCharacterProfile=Body\nDodgeProfileNames=Dodge\n\
    [Character Profile]\nName=Body\nMaxSpeed=500\n\
    [Dodge Profile]\nName=Dodge\n";

/// What most tests expect of each kind of section: something simple that does nothing by itself. It
/// comes first in each section, so that a setting of the test replaces it.
const PLAIN: [(&str, &str); 6] = [
    (
        "[Character Profile]\n",
        "MainBBRadius=55\nMainBBHasHead=false\nMaxHealth=100\nDamageKnockbackFactor=0\n\
         MaxRespawnDelay=1\nMaxSpeed=0\nAcceleration=9000\nCanCrouch=false\n\
         CanCrouchInAir=false\nCrouchHeightModifier=1\nJetpackThrust=6000\n",
    ),
    (
        "[Weapon Profile]\n",
        "DamagePerShot=1\nHeadshotCapable=false\nTimeBetweenShots=0.05\nMagazineMax=0\n\
         ReloadTimeFromEmpty=0.5\nRadius=0\nCircularSpread=true\nKnockbackFactor=0\n\
         KnockbackFactorAir=0\nSpreadSSA=0,0,0,0\nSpreadSCA=0,0,0,0\nSpreadMSA=0,0,0,0\n\
         SpreadMCA=0,0,0,0\nSpreadSSH=0,0,0,0\nSpreadSCH=0,0,0,0\nSpreadMSH=0,0,0,0\n\
         SpreadMCH=0,0,0,0\n",
    ),
    (
        "[Bot Profile]\n",
        "DodgeProfileMinChangeTime=10000\nDodgeProfileMaxChangeTime=10000\n",
    ),
    ("[Bot Rotation Profile]\n", "Randomized=false\n"),
    (
        "[Dodge Profile]\n",
        "JumpFrequency=0\nMinTargetDistance=0\nMaxTargetDistance=100000\n\
         ToggleForwardBack=false\nDamageReactionChangesDirection=false\n\
         DamageReactionResetTimer=0.1\n",
    ),
    (
        "[Movement Ability Profile]\n",
        "AbilityDuration=0.1\nMainVelocity=6000\nMainVelocitySetToMovementKeys=true\n\
         LockDirectionForDuration=true\nMainVelocityCanGoVertical=false\nUpVelocity=0\n\
         EndVelocityFactor=0\nMaxCharges=1\nChargesOnSpawn=0\nChargeTimer=2.95\n\
         DelayAfterUse=0\nAIReuseTimer=0.1\nAIUseInCombat=true\nAIUseOutOfCombat=false\n\
         AIUseOnGround=true\nAIUseInAir=true\nAIMinSelfHealth=0\nAIMaxSelfHealth=100\n\
         AIMinTargHealth=0\nAIMaxTargHealth=100\nAIMinTargDist=0\nAIMaxTargDist=1000000\n\
         AIMaxTargFOV=360\nAIDamageReaction=false\n",
    ),
];

/// Height of a body without a setting for it. Its middle is as far above its spawn point.
const BODY_HEIGHT: i32 = 230;

/// The files of a converted scenario.
struct Files {
    /// The scenario.
    scenario: SaveObject,
    /// The other files with their names.
    parts: Vec<(String, SaveObject)>,
    /// What became of every setting.
    report: Report,
}

impl Files {
    /// Returns a file by its name.
    #[track_caller]
    fn part(&self, name: &str) -> &SaveObject {
        let mut parts = self.parts.iter();
        let part = parts.find(|(found, _)| found == name);
        &part.expect("the file is there").1
    }

    /// Returns the names of all files.
    fn names(&self) -> Vec<&str> {
        self.parts.iter().map(|(name, _)| name.as_str()).collect()
    }

    /// Asserts the values of some records of a file. An empty name stands for
    /// the scenario.
    #[track_caller]
    fn assert_records(&self, name: &str, expected: &[(&str, Value)]) {
        let file = match name {
            "" => &self.scenario,
            name => self.part(name),
        };
        for (key, expected) in expected {
            let mut records = file.records.iter();
            let record = records.find(|record| record.name.to_string() == *key);
            let found = &record.expect("the record is there").value;
            assert_eq!(found, expected, "{key} in {}", self.report);
        }
    }

    /// Returns where the spawn points of the bots in a map are.
    #[track_caller]
    fn bot_places(&self, name: &str) -> Vec<[f32; 3]> {
        let mut records = self.part(name).records.iter();
        let record = records.find(|record| record.name.to_string() == "AISpawnPointsTransform");
        let Value::Structs(places) = &record.expect("the record is there").value else {
            panic!("the places are no structs");
        };
        let place = |tags: &Vec<Tag>| {
            let mut tags = tags.iter();
            let found = tags.find(|tag| tag.name.to_string().starts_with("Translation"));
            match found.map(|tag| &tag.value) {
                Some(TagValue::Vector(place)) => *place,
                other => panic!("{other:?} is no place"),
            }
        };
        places.elements.iter().map(place).collect()
    }

    /// Returns the middle between two numbers of a file.
    #[track_caller]
    fn mean(&self, name: &str, keys: [&str; 2]) -> f32 {
        let numbers = keys.map(|key| {
            let mut records = self.part(name).records.iter();
            let record = records.find(|record| record.name.to_string() == key);
            match &record.expect("the record is there").value {
                Value::Float(number) => *number,
                other => panic!("{key} is {other:?}"),
            }
        });
        f32::midpoint(numbers[0], numbers[1])
    }

    /// Asserts that a record of a file is close to a number.
    #[track_caller]
    fn assert_near(&self, name: &str, key: &str, expected: f32, limit: f32) {
        let mut records = self.part(name).records.iter();
        let record = records.find(|record| record.name.to_string() == key);
        let found = &record.expect("the record is there").value;
        let is_near = matches!(found, Value::Float(found) if (found - expected).abs() <= limit);
        assert!(is_near, "{key} is {found:?}, not {expected}");
    }

    /// Asserts that a section has one entry, with this outcome and a reason with
    /// a text.
    #[track_caller]
    fn assert_section(&self, section: &str, outcome: Outcome, reason: &str) {
        assert_entry(&self.report, section, outcome, reason);
    }
}

/// Decodes an Aimbeast file.
fn decode(extension: &str, content: &[u8]) -> SaveObject {
    let mut classes = CLASSES.iter();
    let class = classes.find(|class| class.extension == extension);
    let class = class.expect("the kind of file is known");
    let container = Container::read(content).expect("the new file is valid");
    SaveObject::decode(&container.payload, class).expect("the new file is valid")
}

/// Converts settings and sections.
fn convert(settings: &str, sections: &str) -> Files {
    let map = "[Map Data]\nreflex map version 8";
    convert_text(&format!("{TOP}{settings}\n{sections}{map}"))
}

/// Adds the plain settings to each section of a scenario.
fn with_plain(text: &str) -> String {
    let settings = PLAIN.iter();
    settings.fold(text.to_owned(), |text, (name, settings)| {
        text.replace(name, &format!("{name}{settings}"))
    })
}

/// Converts the text of a scenario without any search, with the plain settings in each section.
fn convert_text(text: &str) -> Files {
    convert_text_with(text, Effort::Quick)
}

/// Does the same with an effort.
fn convert_text_with(text: &str, effort: Effort) -> Files {
    convert_next_to(text, &find_nothing, effort)
}

/// Does the same with other files next to the scenario.
fn convert_next_to(text: &str, find_file: FindFile, effort: Effort) -> Files {
    let text = with_plain(text);
    let result = convert::convert(
        &Kovaaks,
        &Aimbeast,
        text.as_bytes(),
        "File",
        "Box",
        find_file,
        effort,
    );
    let (new, report) = result.expect("the needed names are there");
    let parts = new.parts.iter();
    Files {
        scenario: decode("scen", &new.content),
        parts: parts
            .map(|part| (part.file_name(), decode(part.extension, &part.content)))
            .collect(),
        report,
    }
}

/// Converts the common profiles, after adding settings to the one with a name.
fn convert_with(name: &str, settings: &str) -> Files {
    convert("", &with(PROFILES, name, settings))
}

/// Returns a file of KovaaKs with one recording, which presses left or right from each of some times on.
fn recorded(name: &str, steps: &[(f32, f32)]) -> Vec<u8> {
    let text = [
        &(name.len() as i32 + 1).to_le_bytes(),
        name.as_bytes(),
        &[0],
    ]
    .concat();
    let count = (steps.len() as i32).to_le_bytes();
    let step = |(time, right): &(f32, f32)| {
        let numbers = [*time, 0.0, 0.0, 0.0, *right].map(f32::to_le_bytes);
        [numbers.as_flattened(), &[0; 32 + 4 + 4 + 32 + 36 + 1]].concat()
    };
    let steps: Vec<_> = steps.iter().flat_map(step).collect();
    let one = 1_i32.to_le_bytes();
    let recording = [
        &0x54be_a945_u32.to_le_bytes(),
        &one,
        &text[..],
        &count,
        &steps,
    ]
    .concat();
    let start = 0x4eee_fa5e_u32.to_le_bytes();
    let end = 0x2bc7_3598_u32.to_le_bytes();
    [&start, &one, &text[..], &recording, &[0; 8], &end].concat()
}

/// Lets the player walk, so that no kind of bots is tied to its places.
fn walking(sections: &str) -> String {
    with(sections, "Me", "MaxSpeed=500")
}

/// Adds settings to the section with a name.
#[track_caller]
fn with(sections: &str, name: &str, settings: &str) -> String {
    let line = format!("\nName={name}\n");
    assert!(sections.contains(&line), "{name}");
    sections.replace(&line, &format!("{line}{settings}\n"))
}

/// Builds a number value.
fn float(number: f32) -> Value {
    Value::Float(number)
}

/// Builds a text value.
fn text(text: &'static str) -> Value {
    Value::Str(text.into())
}

/// Builds a value with several texts.
fn texts(texts: &[&'static str]) -> Value {
    Value::Strs(texts.iter().map(|text| (*text).into()).collect())
}

/// Builds a true or false value.
const fn flag(flag: bool) -> Value {
    Value::Bool(flag)
}

/// Every file has the scenario's name, and the others refer to it by that.
#[test]
fn files_refer_to_each_other() {
    let files = convert("", PROFILES);
    let names = [
        "Box - Gun.weap",
        "Box - Me.char",
        "Box - Dodge.lmp",
        "Box - A.bot",
        "Box - Box.map",
    ];
    assert_eq!(files.names(), names);
    for name in names {
        let version = if name.ends_with(".char") { 1.9 } else { 1.8 };
        files.assert_records(name, &[("GameVersion", float(version))]);
    }
    let expected = [
        ("CharacterProfile", text("Box - Me")),
        ("Bots", texts(&["Box - A"])),
        ("Map", text("Box - Box")),
    ];
    files.assert_records("", &expected);
    files.assert_records("Box - Me.char", &[("Weapon", text("Box - Gun"))]);
    let expected = [
        ("MovementProfile01", text("Box - Dodge")),
        ("MovementProfile02", text("FAST STRAFES 01")),
        ("MovementProfilesCount", float(1.0)),
        ("SwapMovementProfiles?", flag(false)),
        ("CanShoot?", flag(false)),
        ("Weapon", text("PISTOL")),
    ];
    files.assert_records("Box - A.bot", &expected);
}

/// A recording that starts when a bot appears is all that moves it, even if it does not dodge.
#[test]
fn recordings_of_bots_are_converted() {
    let sections = with(PROFILES, "A", "NoDodging=true");
    let more = "PlaybackOnSpawn=Tape\nPlaybackOptions.PlaybackMode=Input\nPlaybackOptions.OverrideMovement=true\n\
                PlaybackOptions.LoopUponCompletion=true";
    let sections = with(&sections, "Body", more);
    let plain = format!("{TOP}\n{sections}[Map Data]\nreflex map version 8");
    let steps = [
        (0.0, 1.0),
        (0.5, -1.0),
        (1.5, 0.0),
        (1.75, 1.0),
        (2.0, -1.0),
        (2.5, 1.0),
        (3.0, -1.0),
        (3.5, 0.0),
    ];
    let file = recorded("Tape", &steps);
    let find_file = |name: &FileName| (name.to_string() == "File.bin").then(|| file.clone());
    let files = convert_next_to(&plain, &find_file, Effort::Quick);
    let expected = [
        ("MovementProfilesType", text("TDS")),
        ("MovementProfile01", text("Box - Tape")),
        ("MovementProfilesCount", float(1.0)),
        ("EnableBotMovement?", flag(true)),
        ("MovementSpeed", float(500.0)),
    ];
    files.assert_records("Box - A.bot", &expected);
    let actions = [
        "Right", "Left", "Idle", "Right", "Left", "Right", "Left", "Idle",
    ];
    files.assert_records("Box - Tape.tds", &[("A_Idle_Actions", texts(&actions))]);
    files.assert_section("File.bin", Outcome::Approximated, "random place");
    let lost = convert_text(&plain);
    lost.assert_records("Box - A.bot", &[("EnableBotMovement?", flag(false))]);
    lost.assert_section("File.bin", Outcome::NotConverted, "is missing");
}

/// A ball with the radius 25 has the size 1, a box is twice that long, and other
/// shapes become capsules. So does everything with a head, whose offset is from
/// the top of the body to the bottom of the head.
#[test]
fn bodies_are_converted() {
    let head = "MainBBHasHead=true\nMainBBHeadRadius=35\nMainBBHeadOffset=-7";
    for (body, result, expected) in [
        (
            "MainBBType=Spheroid\nMainBBRadius=50\nMainBBHeight=500\nGravity=0".to_owned(),
            Ok(()),
            vec![
                ("BotType", text("SPHERE")),
                ("SphereRadiusMin", float(2.0)),
                ("SphereRadiusMax", float(2.0)),
            ],
        ),
        (
            "MainBBType=Cylindrical\nMainBBRadius=35\nMainBBHeight=220".to_owned(),
            Err("a cylinder gets round ends"),
            vec![
                ("BotType", text("CAPSULE")),
                ("CapsuleRadiusMin", float(1.0)),
                ("CapsuleHeightMax", float(1.5)),
                ("CapsuleHideHead?", flag(true)),
            ],
        ),
        (
            "MainBBType=Cuboid\nMainBBRadius=50\nMainBBHeight=25".to_owned(),
            Ok(()),
            vec![
                ("BotType", text("BOX")),
                ("BoxWidthMin", float(2.0)),
                ("BoxLengthMax", float(2.0)),
                ("BoxHeightMin", float(0.5)),
                ("BoxHeightMax", float(0.5)),
            ],
        ),
        (
            format!("MainBBType=Spheroid\nMainBBRadius=70\nMainBBHeight=140\n{head}"),
            Ok(()),
            vec![
                ("BotType", text("CAPSULE")),
                ("CapsuleHeightMin", float(0.02)),
                ("CapsuleHideHead?", flag(false)),
                ("CapsuleRadiusMax", float(2.0)),
                ("CapsuleHeadRadiusMin", float(2.0)),
                ("CapsuleHeadRadiusMax", float(2.0)),
                ("CapsuleHeadVerticalOffset", float(-8.0 / 0.7)),
            ],
        ),
    ] {
        let files = convert_with("Body", &body);
        files.assert_records("Box - A.bot", &expected);
        let (outcome, reason) = match result {
            Ok(()) => (Outcome::Converted, ""),
            Err(reason) => (Outcome::Approximated, reason),
        };
        files.assert_section("[Character Profile] Body", outcome, reason);
    }
}

/// A bot that loses health has a life time, and one can be invincible by itself
/// or like all others.
#[test]
fn health_is_converted() {
    let files = convert_with("Body", "MaxHealth=300\nHealthRegenPerSec=-60");
    let expected = [
        ("Health", float(300.0)),
        ("LifeTime?", flag(true)),
        ("LifeTime", float(5.0)),
        ("EnableHealthRegen?", flag(false)),
        ("Invincible?", flag(false)),
    ];
    files.assert_records("Box - A.bot", &expected);
    let files = convert_with(
        "Body",
        "MaxHealth=300\nHealthRegenPerSec=-60\nInvincibleBots=true",
    );
    files.assert_records("Box - A.bot", &[("LifeTime?", flag(false))]);
    let files = convert_with("Body", "HealthRegenPerSec=10\nInvincibleBots=true");
    let expected = [
        ("LifeTime?", flag(false)),
        ("EnableHealthRegen?", flag(true)),
        ("HealthRegenAmount", float(1.0)),
        ("HealthRegenInterval", float(0.1)),
        ("Invincible?", flag(true)),
    ];
    files.assert_records("Box - A.bot", &expected);
    let files = convert("InvincibleBots=true\nInvinciblePlayer=true", PROFILES);
    files.assert_records("Box - A.bot", &[("Invincible?", flag(true))]);
    files.assert_records("Box - Me.char", &[("Invincible?", flag(true))]);
}

/// Nobody gets health back for a hit or a kill. The report only says so if a character can lose some
/// and, for a bot, if it hits anybody.
#[test]
fn health_for_hits_and_kills_is_reported() {
    let reason = "give it no health back";
    let aim = "[Aim Profile]\nName=Aim\n";
    let armed = "MaxSpeed=500\nWeaponProfileNames=Gun\nLifeStealPercent=50";
    let armed = PROFILES.replace("MaxSpeed=500", armed);
    let melee = "MaxSpeed=500\nAbilityProfileNames=Fist.abilmelee";
    let melee = PROFILES.replace("MaxSpeed=500", melee);
    for (settings, sections, bot, player) in [
        ("", with(&armed, "A", "UseWeapons=true"), true, true),
        (
            "InvinciblePlayer=true",
            with(&armed, "A", "UseWeapons=true"),
            true,
            false,
        ),
        ("", armed, false, false),
        ("", melee, false, true),
        (
            "",
            with(PROFILES, "Me", "HealthRegenPerSec=-1"),
            false,
            true,
        ),
        ("", PROFILES.to_owned(), false, false),
    ] {
        let sections = with(&sections, "Me", "HealthRegainedonkill=100");
        let files = convert(settings, &format!("{sections}{aim}"));
        for (section, expected) in [("[Bot Profile] A", bot), ("[Character Profile] Me", player)] {
            let found = reasons(&files, section).contains(reason);
            assert_eq!(found, expected, "{section}: {}", files.report);
        }
    }
}

/// Each hit stops the health gain of an Aimbeast bot for a time. The report only says so if a bot
/// survives a hit and loses another part of its gain in KovaaKs.
#[test]
fn hits_stop_the_gain_of_health() {
    let stops = "each hit stops its gain of health for 0.25 s instead of not at all";
    let differs = "each hit stops its gain of health for 0.25 s instead of the time in its profile";
    for (settings, expected) in [
        ("HealthRegenPerSec=10", Some(stops)),
        ("HealthRegenPerSec=10\nHealthRegenDelay=0.05", Some(differs)),
        ("HealthRegenPerSec=10\nHealthRegenDelay=0.2", None),
        ("HealthRegenPerSec=10\nMaxHealth=1", None),
        ("HealthRegenPerSec=10\nInvincibleBots=true", None),
        ("HealthRegenPerSec=-10", None),
        ("HealthRegenDelay=0.05", None),
    ] {
        let files = convert("", &PROFILES.replace("MaxSpeed=500", settings));
        let reasons = reasons(&files, "[Bot Profile] A");
        let found = reasons.split("; ").find(|it| it.contains("gain of health"));
        assert_eq!(found, expected, "{settings}: {reasons}");
    }
}

/// A bot that a wall only stops does not look for walls. If it keeps its distance, it has to, but finds
/// none. Any other bot turns around while a wall is close to its sides.
#[test]
fn turns_at_walls_are_converted() {
    let blind = "BlockedMovementPercent=0";
    let keeps = format!("{blind}\nMaxTargetDistance=700");
    for (settings, looks) in [
        (String::new(), true),
        (blind.to_owned(), false),
        (format!("{blind}\nCounterStrafeOnCollision=true"), true),
        (keeps.clone(), true),
    ] {
        let files = convert_with("Dodge", &settings);
        files.assert_records("Box - A.bot", &[("DisableWallDetection?", flag(!looks))]);
    }
    let files = convert("", PROFILES);
    let records = [
        ("Left Wall Detection Range", float(27.5)),
        ("Right Wall Detection Range", float(27.5)),
        ("Forward Wall Detection Range", float(0.0)),
        ("Back Wall Detection Range", float(0.0)),
        ("Wall Detection Horizontal Force Swap Threshold", float(1.0)),
    ];
    files.assert_records("Box - A.bot", &records);
    let reason = "close to its side";
    files.assert_section("[Dodge Profile] Dodge", Outcome::Approximated, reason);
    let files = convert_with("Dodge", &keeps);
    let ranges = ["Left", "Right", "Forward", "Back"];
    for name in ranges.map(|side| format!("{side} Wall Detection Range")) {
        files.assert_records("Box - A.bot", &[(&name, float(0.0))]);
    }
}

/// All movement profiles of a bot look for walls like the one that it uses most.
#[test]
fn walls_concern_all_movement_profiles() {
    let names = "DodgeProfileNames=Dodge;Other;\nDodgeProfileWeights=0.7;0.3;";
    let both = PROFILES.replace("DodgeProfileNames=Dodge", names);
    let blind = "BlockedMovementPercent=0";
    for (first, second, range, reasons) in [
        (
            "",
            blind,
            27.5,
            ["close to its side", "also turns around when"],
        ),
        (
            blind,
            "",
            0.0,
            ["always the same", "walls do not turn it around"],
        ),
    ] {
        let sections = format!(
            "{}[Dodge Profile]\nName=Other\n{second}\n",
            with(&both, "Dodge", first)
        );
        let files = convert("", &sections);
        if range > 0.0 {
            let range = ("Left Wall Detection Range", float(range));
            files.assert_records("Box - A.bot", &[range]);
        } else {
            files.assert_records("Box - A.bot", &[("DisableWallDetection?", flag(true))]);
        }
        for (name, reason) in ["Dodge", "Other"].into_iter().zip(reasons) {
            let section = format!("[Dodge Profile] {name}");
            files.assert_section(&section, Outcome::Approximated, reason);
        }
    }
}

/// Walls in Aimbeast only stop a bot that they throw back in the source. The report says so if the bot is
/// in the air, where that happens, but not if it walks.
#[test]
fn bots_that_bounce_are_reported() {
    let reason = "walls only stop it in the air, where they throw it back in the source";
    for (gravity, is_lost) in [(0, true), (1, false)] {
        let body = format!("Gravity={gravity}\nAirControl=1\nBounceOffWalls=true");
        let files = convert_start(&with(PROFILES, "Body", &body), 1500);
        let reasons = reasons(&files, "[Bot Profile] A");
        assert_eq!(reasons.contains(reason), is_lost, "{gravity}: {reasons}");
    }
}

/// Returns a block with a middle and a size in cm that leans by an angle around the x axis.
fn leaning_block(middle: [f64; 3], size: [f64; 3], angle: f64) -> String {
    let turn = Rotation::from_degrees(angle, 0.0, 0.0);
    let corner = Point::from(middle) - turn.apply(Point::from(size) * 0.5);
    let [length, width, height] = size.map(|side| side / 100.0);
    format!(
        r#"{{"type":"brush","name":"Default","mesh":"Cube","location":"{:.3}, {:.3}, {:.3}","rotation":"{angle:.1}, 0.0, 0.0",
        "scale":"{length:.3}, {width:.3}, {height:.3}"}}"#,
        corner.x, corner.y, corner.z
    )
}

/// Returns the records for what a bot does at walls: the trigger and the effect of its first event, if it has any.
fn first_event(files: &Files) -> Option<[String; 2]> {
    let records = &files.part("Box - A.bot").records;
    let text = |key: &str| {
        let record = records
            .iter()
            .find(|record| record.name.to_string() == key)?;
        if let Value::Str(text) = &record.value {
            Some(text.to_string())
        } else {
            None
        }
    };
    let is_on = records
        .iter()
        .any(|record| record.name.to_string() == "EnableEvents?" && record.value == flag(true));
    is_on
        .then(|| Some([text("EventTrigger_1")?, text("EventTriggered_1")?]))
        .flatten()
}

/// Returns a wall at one side of a room, which begins at a height and goes up or down from there while it leans to the middle by an angle.
fn side_wall_from(side: f64, way: f64, angle: f64) -> String {
    let (sine, cosine) = angle.to_radians().sine_cosine();
    let aside = 1000.0 - 1500.0 * sine + 50.0 * cosine;
    let height = 900.0 + way * (1500.0 * cosine + 50.0 * sine);
    leaning_block(
        [2000.0, side * aside, height],
        [2000.0, 100.0, 3000.0],
        -way * side * angle,
    )
}

/// Returns a scenario with a closed room. The lower and the upper half of its walls to the left and right lean by two angles, so that it is widest in between. A bot jumps from
/// one side to the other and back.
fn bounce_text([low, high]: [f64; 2]) -> String {
    let body = "MainBBType=Spheroid\nMainBBRadius=20\nMainBBHeight=40\nMaxSpeed=500\nAcceleration=48000\nGravity=0.2\nAirControl=1\n\
                JumpVelocityMin=490\nJumpVelocityMax=490\nCanPogoJump=true\nAllowBufferedJumps=true\nBounceOffWalls=true\nFriction=0\n\
                BrakingFrictionFactor=0";
    let moves = "ToggleLeftRight=true\nMinLRTimeChange=60\nMaxLRTimeChange=60\nBlockedMovementPercent=0.5\nBlockedMovementReactionMin=0\n\
                 BlockedMovementReactionMax=0\nJumpFrequency=1\nMinJumpTime=0.01\nMaxJumpTime=0.01\nCounterStrafeOnCollision=true";
    let still = with(PROFILES, "Me", "MaxSpeed=0\nGravity=0");
    let bot = with(&still, "A", "NoAiming=true\nDodgeProfileWeights=1.0");
    let sections = with(&with(&bot, "Body", body), "Dodge", moves);
    let ends = [1000.0, 3000.0]
        .map(|ahead| leaning_block([ahead, 0.0, 1000.0], [100.0, 6000.0, 4000.0], 0.0));
    let ground = leaning_block([2000.0, 0.0, -50.0], [2000.0, 4000.0, 100.0], 0.0);
    let sides = [-1.0, 1.0].map(|side| {
        [
            side_wall_from(side, -1.0, low),
            side_wall_from(side, 1.0, high),
        ]
    });
    let points = [spawn_point(1, 0, 300), spawn_point(2, 2000, 300)];
    let objects = [ends.to_vec(), vec![ground], sides.concat(), points.to_vec()]
        .concat()
        .join(",");
    place_text(&sections, &objects).replace(
        "PlayerTeam=1\n",
        "PlayerTeam=1\nBotMaxLives=0\nMapScale=1\n",
    )
}

/// Slanted walls of the source throw a bot up each time that it comes to them, so it gets higher than by its jumps. The new one turns around as soon as it touches a wall, and
/// jumps stronger. Upright walls never throw a bot up, so it looks for walls as usual, and a quick conversion never tries anything else.
#[test]
fn bots_get_as_high_between_slanted_walls() {
    let event = ["ON COLLISION", "SWITCH DIRECTION (L/R)"].map(str::to_owned);
    let leaning = [18.0, 54.0];
    for (angles, effort, touches) in [
        (leaning, Effort::Usual, true),
        ([0.0; 2], Effort::Usual, false),
        (leaning, Effort::Quick, false),
    ] {
        let files = convert_text_with(&bounce_text(angles), effort);
        let found = first_event(&files);
        assert_eq!(
            found.as_ref() == Some(&event),
            touches,
            "{angles:?} {effort:?}: {found:?}"
        );
        let reasons = reasons(&files, "[Bot Profile] A");
        let is_told = reasons.contains("it turns around as soon as it touches one");
        assert_eq!(is_told, touches, "{angles:?} {effort:?}: {reasons}");
        let note = note(&files.report, "wall-pushes").map(ToString::to_string);
        assert_eq!(note.is_some(), touches, "{angles:?} {effort:?}: {note:?}");
        note.into_iter()
            .for_each(|note| assert_names_values(&files, &note));
    }
}

/// Asserts that a note about walls has the name of the bot, the values of its records, and how close it is.
#[track_caller]
fn assert_names_values(files: &Files, note: &str) {
    let records = &files.part("Box - A.bot").records;
    let number = |key: &str| {
        let record = records.iter().find(|record| record.name.to_string() == key);
        let Some(Value::Float(number)) = record.map(|record| &record.value) else {
            panic!("{key} is a number")
        };
        number
    };
    let jump = format!("{} cm/s (`JumpVelocity`)", number("JumpVelocity").round());
    let fall = format!("{:.3} (`GravityScale`)", number("GravityScale"));
    for part in [
        "\"A\" turns around",
        "`EventTrigger_1` is `ON COLLISION`",
        &jump,
        &fall,
        "from 8 runs of 20 s",
        "without all this it would be",
    ] {
        assert!(note.contains(part), "{part} in {note}");
    }
}

/// A bot at its whole speed that counts as slow below that turns around about twice a second, whatever
/// its own times are. A search finds that.
#[test]
fn real_times_are_converted() {
    let slow = "BlockedMovementPercent=1\nBlockedMovementReactionMin=0\n\
                BlockedMovementReactionMax=0\nMinLRTimeChange=9\nMaxLRTimeChange=9";
    let ball = with(
        PROFILES,
        "Body",
        "MainBBType=Spheroid\nGravity=0\nAirControl=1",
    );
    let points = [spawn_point(1, 0, 100), spawn_point(2, 1500, 100)];
    let text = place_text(&with(&ball, "Dodge", slow), &points.join(","));
    let reason = "turns around by itself while it is slow";
    for (effort, times, has_reason) in [
        (Effort::Quick, [8.9, 9.1], false),
        (Effort::Usual, [0.3, 0.8], true),
        (Effort::Thorough, [0.3, 0.8], true),
    ] {
        let files = convert_text_with(&text, effort);
        let time = |key: &str| {
            let records = &files.part("Box - Dodge.lmp").records;
            let record = records.iter().find(|record| record.name.to_string() == key);
            match record.expect("the record is there").value {
                Value::Float(time) => time,
                _ => f32::NAN,
            }
        };
        for [least, most] in [
            ["LeftMinTime", "LeftMaxTime"],
            ["RightMinTime", "RightMaxTime"],
        ] {
            let mean = time(least).midpoint(time(most));
            assert!((times[0]..times[1]).contains(&mean), "{effort:?}: {mean}");
        }
        let reasons = reasons(&files, "[Dodge Profile] Dodge");
        assert_eq!(
            reasons.contains(reason),
            has_reason,
            "{effort:?}: {reasons}"
        );
    }
}

/// Speeds and other movement numbers stay the same.
#[test]
fn movement_numbers_are_kept() {
    let numbers = "MaxSpeed=700\nAcceleration=5000\nFriction=4\nBrakingFrictionFactor=1\n\
                   BrakingDeceleration=100\nAirControl=0.5\nGravity=2\nStepUpHeight=30\n";
    let jump = "JumpVelocityMin=900\nJumpVelocityMax=900";
    let body = PROFILES.replace("MaxSpeed=500", &format!("{numbers}{jump}"));
    let files = convert("", &body);
    let expected = [
        ("MovementSpeed", float(700.0)),
        ("MovementAcceleration", float(5000.0)),
        ("GroundFriction", float(4.0)),
        ("BrakingFriction", float(1.0)),
        ("BrakingDeceleration", float(100.0)),
        ("AirControl", float(0.5)),
        ("GravityScale", pull(2.0)),
        ("MaxStepHeight", float(30.0)),
        ("MaxWalkableFloorAngle", float(44.765)),
        ("JumpVelocity", float(900.0)),
        ("SpawnInAir?", flag(true)),
    ];
    files.assert_records("Box - A.bot", &expected);
    let files = convert_with("Body", "JumpVelocity=500");
    files.assert_records("Box - A.bot", &[("JumpVelocity", float(500.0))]);
}

/// A character of KovaaKs stops with its whole friction, whatever its profile says about that.
#[test]
fn the_factor_for_stops_is_ignored() {
    for factor in ["0", "1", "2"] {
        let body = format!("MaxSpeed=500\nFriction=4\nBrakingFrictionFactor={factor}");
        let files = convert("", &PROFILES.replace("MaxSpeed=500", &body));
        let expected = [
            ("GroundFriction", float(4.0)),
            ("BrakingFriction", float(1.0)),
        ];
        files.assert_records("Box - A.bot", &expected);
    }
}

/// A body gets as high and falls as fast as before, although the worlds of both games pull differently: a jump
/// with the speed v gets v² / (2 g) high, and g is 800 cm/s² times the gravity in KovaaKs, and 1350 in Aimbeast.
#[test]
fn jumps_get_as_high() {
    for (gravity, speed, height) in [(3.0, 800.0, 133.333_f64), (0.1, 1100.0, 7562.5)] {
        let scale = gravity * 800.0 / 1350.0;
        for pull in [800.0 * gravity, 1350.0 * scale] {
            let found = speed * speed / (2.0 * pull);
            assert!(
                (found - height).abs() < 0.001,
                "{found} instead of {height}"
            );
        }
        let files = convert_with("Body", &format!("Gravity={gravity}\nJumpVelocity={speed}"));
        let expected = [
            ("GravityScale", float(scale as f32)),
            ("JumpVelocity", float(speed as f32)),
        ];
        files.assert_records("Box - A.bot", &expected);
    }
}

/// Each jump off the ground of a bot has a random speed, with an event that draws it. That does nothing in the air,
/// where all jumps are equally fast. A bot that never jumps needs none.
#[test]
fn random_jumps_stay_random() {
    let body = "MainBBType=Cuboid\nJumpVelocityMin=600\nJumpVelocityMax=900";
    let in_air = format!("{body}\nAirJumpCount=3\nAirJumpVelocity=230");
    for (body, speed) in [(body, 900.0), (&in_air, 230.0)] {
        let files = convert_jumps(body, 0.2, [0.1, 0.1]);
        let expected = [
            ("JumpVelocity", float(speed)),
            ("EventsCount", float(1.0)),
            ("EventTrigger_1", text("ON JUMP")),
            ("EventTriggered_1", text("JUMP")),
            ("EventChance_1", float(1.0)),
            ("EventIsRandomized_1?", flag(true)),
            ("EventPowerMin_1", float(600.0)),
            ("EventPowerMax_1", float(900.0)),
        ];
        files.assert_records("Box - A.bot", &expected);
        files.assert_section("[Character Profile] Body", Outcome::Converted, "");
    }
    let files = convert_jumps(body, 0.0, [0.1, 0.1]);
    files.assert_records("Box - A.bot", &[("EnableEvents?", flag(false))]);
}

/// Reading the event gives both ends of the speed again.
#[test]
fn random_jumps_come_back() {
    let jumps = "JumpFrequency=0.2\nMinJumpTime=0.1\nMaxJumpTime=0.1";
    let body = "JumpVelocityMin=600\nJumpVelocityMax=900\nAirJumpCount=3\nAirJumpVelocity=230";
    let sections = with(&with(PROFILES, "Body", body), "Dodge", jumps);
    let text = format!("{TOP}{sections}[Map Data]\nreflex map version 8");
    let bot = read_back(&text).bots.value.kinds.remove(0).profile;
    let movement = bot.expect("the bot is there").value.character.movement;
    assert_eq!(movement.jump_speed, Range::new(600.0, 900.0));
    assert_eq!(movement.air_jumps.map(|air| air.speed), Some(230.0));
}

/// Returns the reasons in the only entry of a section.
#[track_caller]
fn reasons(files: &Files, section: &str) -> String {
    let mut found = entries(&files.report, section);
    assert_eq!(found.len(), 1, "{section} in {}", files.report);
    found.remove(0).1
}

/// Reads the files of a converted scenario.
fn read_back(text: &str) -> Scenario {
    read_back_with(text, Effort::Quick)
}

/// Does the same with an effort.
fn read_back_with(text: &str, effort: Effort) -> Scenario {
    let text = with_plain(text);
    let result = convert::convert(
        &Kovaaks,
        &Aimbeast,
        text.as_bytes(),
        "File",
        "Box",
        &find_nothing,
        effort,
    );
    let (new, _) = result.expect("the needed names are there");
    let find_file = |name: &FileName| {
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.file_name() == name.to_string())?;
        Some(part.content.clone())
    };
    let found = Aimbeast.read(&new.content, "File", &find_file);
    found.expect("the new files are valid").0
}

/// The body of a ball is as large as its target, so one that falls rests where it
/// does in the source. It also starts there, which is above the spawn point by its
/// height, unless it would be in the ground, of which the top is at 100 here. Reading
/// the new files gives the same ball.
#[test]
fn falling_balls_keep_their_height() {
    let ball = "MainBBType=Spheroid\nMainBBRadius=50\nMainBBHeight=100";
    let ball = with(PROFILES, "Body", ball);
    let floor = r#"{"type":"brush","name":"Default","mesh":"Cube","rotation":"0.0, 0.0, 0.0",
        "location":"-1000.0, -1000.0, 0.0","scale":"20.0, 20.0, 1.0"}"#;
    for (height, expected) in [(400, 500.0), (60, 160.0), (10, 152.0)] {
        let points = [spawn_point(1, 0, 300), spawn_point(2, 500, height)];
        let text = place_text(&ball, &format!("{floor},{}", points.join(",")));
        let files = convert_text(&text);
        files.assert_section("[Character Profile] Body", Outcome::Converted, "");
        files.assert_records("Box - A.bot", &[("HeightFromGroundMin", float(0.0))]);
        let found = read_back(&text);
        let map = found.geometry.expect("the map is there").value;
        let place = map.spawn_groups[0].areas[0].position;
        assert_eq!([place.x, place.z], [500.0, expected], "{height}");
        let bot = found.bots.value.kinds[0].profile.as_ref();
        let bot = bot.expect("the bot is there");
        assert_eq!(bot.value.character.hitbox.height, 100.0);
        assert!(!bot.value.character.movement.floats());
        let mut caveats = bot.caveats.iter();
        assert!(caveats.all(|it| !it.contains("ground")), "{height}");
    }
}

/// The report mentions visible blocks that stop nothing if they are gone or if somebody can get to
/// them. The first one here is between the player and the bot, and the other one is beside them.
#[test]
fn visible_blocks_that_stop_nothing_are_reported() {
    let still = with(PROFILES, "Me", "MaxSpeed=0");
    let points = [spawn_point(1, 0, 100), spawn_point(2, 1000, 100)].join(",");
    for (right, reason) in [
        (-50, "stop shots at the bots"),
        (500, "somebody can get to"),
    ] {
        let block = format!(
            r#"{{"type":"brush","name":"DefaultNoCollision","mesh":"Cube",
            "rotation":"0.0, 0.0, 0.0","location":"500.0, {right}.0, 0.0","scale":"1.0, 1.0, 5.0"}}"#
        );
        let files = convert_text(&place_text(&still, &format!("{block},{points}")));
        let found = entries(&files.report, "[Map Data]");
        let mentions = found.iter().filter(|(_, reasons)| reasons.contains(reason));
        assert_eq!(mentions.count(), 1, "{right} in {}", files.report);
    }
}

/// A bot never falls faster than in the source. A player does, which only matters
/// for one that can walk off something and fall.
#[test]
fn falling_speeds_are_converted() {
    let limit = "TerminalVelocity=750\nDragCoefficient=10";
    let files = convert_with("Body", &format!("{limit}\nMainBBType=Cuboid"));
    let expected = [
        ("LimitTerminalVelocity?", flag(true)),
        ("TerminalVelocity", float(750.0)),
        ("TerminalVelocityDrag", float(0.0)),
    ];
    files.assert_records("Box - A.bot", &expected);
    files.assert_section("[Character Profile] Body", Outcome::Converted, "");
    let files = convert_with("Body", "TerminalVelocity=0");
    files.assert_records("Box - A.bot", &[("LimitTerminalVelocity?", flag(false))]);
    for (player, is_lost) in [
        (format!("{limit}\nMaxSpeed=600"), true),
        (format!("{limit}\nMaxSpeed=600\nGravity=0"), false),
        (format!("{limit}\nMaxSpeed=600\nIsFlyer=true"), false),
        (limit.to_owned(), false),
        ("MaxSpeed=600".to_owned(), false),
    ] {
        let files = convert_with("Me", &player);
        let reasons = reasons(&files, "[Character Profile] Me");
        let found = reasons.contains("has no highest speed of falling");
        assert_eq!(found, is_lost, "{player}: {reasons}");
    }
}

/// A bot that cannot move needs no movement profile.
#[test]
fn static_bots_have_no_movement_profile() {
    let still = PROFILES.replace("MaxSpeed=500", "MaxSpeed=0");
    let told = with(PROFILES, "A", "NoDodging=true");
    for sections in [still, told] {
        let files = convert("", &sections);
        assert_eq!(files.parts.len(), 4);
        let expected = [
            ("EnableBotMovement?", flag(false)),
            ("MovementProfile01", text("FAST STRAFES 01")),
        ];
        files.assert_records("Box - A.bot", &expected);
        let reason = "nothing in the new scenario needs them";
        files.assert_section("[Dodge Profile] 1 not used", Outcome::NotConverted, reason);
    }
}

/// The times for each direction are converted with their factors.
#[test]
fn directions_are_converted() {
    let sideways = "MinLRTimeChange=0.5\nMaxLRTimeChange=1\nRightStrafeTimeMult=2\n\
                    StrafeSwapMinPause=0.1\nStrafeSwapMaxPause=0.2";
    let files = convert_with("Dodge", sideways);
    let expected = [
        ("LeftMinTime", float(0.5)),
        ("LeftMaxTime", float(1.0)),
        ("RightMinTime", float(1.0)),
        ("RightMaxTime", float(2.0)),
        ("LeftWeight", float(1.0)),
        ("ForwardWeight", float(0.0)),
        ("ForcedLR?", flag(true)),
        ("ForcedFB?", flag(false)),
        ("CanJump?", flag(false)),
        ("LR Swap Pause Chance", float(1.0)),
        ("LR Swap Pause Time", float(0.1)),
        ("LR Swap Pause Time Max", float(0.2)),
    ];
    files.assert_records("Box - Dodge.lmp", &expected);
    let expected = [
        ("EnableBotMovement?", flag(true)),
        ("EnableMovement/FlyDodgeCooldown", flag(false)),
        ("KeepDistanceFromPlayer?", flag(false)),
    ];
    files.assert_records("Box - A.bot", &expected);
    let forward = "ToggleLeftRight=false\nToggleForwardBack=true\nMinFBTimeChange=2\n\
                   MaxFBTimeChange=1\nBackTimeMult=0.5\nMinTargetDistance=300\n\
                   MaxTargetDistance=800";
    let files = convert_with("Dodge", forward);
    let expected = [
        ("ForwardMinTime", float(1.0)),
        ("ForwardMaxTime", float(2.0)),
        ("BackMinTime", float(0.5)),
        ("BackMaxTime", float(1.0)),
        ("LeftWeight", float(0.0)),
        ("ForcedLR?", flag(false)),
        ("ForcedFB?", flag(true)),
    ];
    files.assert_records("Box - Dodge.lmp", &expected);
    let expected = [
        ("EnableMovement/FlyDodgeCooldown", flag(false)),
        ("KeepDistanceFromPlayer?", flag(true)),
        ("DistanceFromPlayerMin", float(300.0)),
        ("DistanceFromPlayerMax", float(800.0)),
    ];
    files.assert_records("Box - A.bot", &expected);
}

/// Returns a spawn point of a team, so many centimetres ahead and above 0.
fn spawn_point(team: u32, ahead: u32, height: i32) -> String {
    format!(
        r#"{{"type":"gameObject","name":"SpawnPoint","location":"{ahead}.0, 0.0, {height}.0",
        "rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0",
        "properties":[{{"name":"TeamMask","value":{team}}}]}}"#
    )
}

/// Returns an object of a map with a property, at a place and with a size in metres.
fn zone(
    name: &str,
    [x, y, z]: [i32; 3],
    [length, width, height]: [u32; 3],
    property: &str,
) -> String {
    format!(
        r#"{{"type":"gameObject","name":"{name}","location":"{x}.0, {y}.0, {z}.0",
        "rotation":"0.0, 0.0, 0.0","scale":"{length}.0, {width}.0, {height}.0",
        "properties":[{property}]}}"#
    )
}

/// Returns a scenario with these sections and objects in its map. The player is in
/// team 1, and the bots are in team 2.
fn place_text(sections: &str, objects: &str) -> String {
    format!(
        "{TOP}PlayerTeam=1\nBotTeams=2\n{sections}[Map Data]\n{{\"version\":\"1.0.0\",\"objects\":[{objects}]}}"
    )
}

/// Converts the common profiles in a map with a place for the player, and one for
/// the bot so many centimetres ahead. A bot without lives in the file does not come in a run.
fn convert_start(sections: &str, distance: u32) -> Files {
    let points = [spawn_point(1, 0, 100), spawn_point(2, distance, 100)];
    let sections = format!("BotMaxLives=0\n{sections}");
    convert_text(&place_text(&sections, &points.join(",")))
}

/// A bot that left its distance crosses all of it in Aimbeast, so it only gets
/// the part that it reaches from the end where it starts: as far as it moves in
/// one direction, or in 0.1 s. While it also moves sideways, it is slower by the
/// square root of 2. A single distance gets a room as wide as the bot gets ahead with two keys in 0.05 s.
#[test]
fn distances_are_converted() {
    let times = "ToggleForwardBack=true\nMinFBTimeChange=0.5\nMaxFBTimeChange=1.5\n\
                 BackTimeMult=0.5";
    let ahead = format!("{times}\nToggleLeftRight=false");
    let pushes = Err("in short pushes, which takes longer");
    let crosses = Err("from one end of its distance to the other");
    let single = Err("ahead or back all the time to keep a single distance");
    let room = 500.0 / 2.0 * 0.05 / 2.0;
    let diagonal = 500.0 / 2.0_f64.sqrt();
    let ball = with(PROFILES, "Body", "MainBBType=Spheroid\nGravity=0");
    for (start, pattern, [min, max], [least, most], forced, result) in [
        (
            3000,
            ahead.as_str(),
            [1000, 2000],
            [1500.0, 2000.0],
            true,
            crosses,
        ),
        (500, &ahead, [1000, 2000], [1000.0, 1250.0], true, crosses),
        (1500, &ahead, [1000, 2000], [1000.0, 2000.0], true, crosses),
        (
            3000,
            times,
            [1000, 2000],
            [2000.0 - diagonal, 2000.0],
            true,
            crosses,
        ),
        (3000, times, [1900, 2000], [1900.0, 2000.0], true, crosses),
        (3000, "", [1000, 2000], [1000.0, 2000.0], false, pushes),
        (1500, "", [1000, 2000], [1000.0, 2000.0], false, pushes),
        (
            1500,
            "",
            [2000, 2000],
            [2000.0 - room, 2000.0 + room],
            false,
            single,
        ),
        (
            1500,
            "",
            [1000, 900],
            [1000.0 - room, 1000.0 + room],
            false,
            single,
        ),
    ] {
        let band = format!("MinTargetDistance={min}\nMaxTargetDistance={max}\n{pattern}");
        let files = convert_start(&with(&ball, "Dodge", &band), start);
        let expected = [
            ("KeepDistanceFromPlayer?", flag(true)),
            ("DistanceFromPlayerMin", float(least as f32)),
            ("DistanceFromPlayerMax", float(most as f32)),
        ];
        files.assert_records("Box - A.bot", &expected);
        files.assert_records("Box - Dodge.lmp", &[("ForcedFB?", flag(forced))]);
        let (outcome, reason) = match result {
            Ok(()) => (Outcome::Converted, ""),
            Err(reason) => (Outcome::Approximated, reason),
        };
        files.assert_section("[Bot Profile] A", outcome, reason);
    }
}

/// A bot without a movement of its own ahead and back gets a very short way back to its distance. Without a time for it, Aimbeast
/// only lets it stop there by chance, and else it walks on, up to the player.
#[test]
fn bots_stop_in_their_distance() {
    let own = "ToggleForwardBack=true\nMinFBTimeChange=1\nMaxFBTimeChange=1";
    for (start, pattern, [min, max], ahead, back) in [
        (3000, "", [0, 2000], 0.05, 0.0),
        (1500, "", [0, 2000], 0.05, 0.0),
        (500, "", [1000, 2000], 0.0, 0.05),
        (3000, "", [2000, 2000], 0.0, 0.0),
        (3000, own, [0, 2000], 1.0, 1.0),
    ] {
        let band = format!("MinTargetDistance={min}\nMaxTargetDistance={max}\n{pattern}");
        let grip = with(PROFILES, "Body", "Friction=8");
        let files = convert_start(&with(&grip, "Dodge", &band), start);
        let expected = [
            ("ForwardMinTime", float(ahead)),
            ("ForwardMaxTime", float(ahead)),
            ("BackMinTime", float(back)),
            ("BackMaxTime", float(back)),
        ];
        files.assert_records("Box - Dodge.lmp", &expected);
    }
}

/// A bot without friction gets the same short way back to its distance as any other. Without it, nothing holds the bot when it is too far away, until one long push sends it past its distance.
#[test]
fn bots_without_friction_get_a_short_way_back() {
    let ice = with(PROFILES, "Body", "Friction=0");
    let band = "MinTargetDistance=0\nMaxTargetDistance=2000";
    let files = convert_start(&with(&ice, "Dodge", band), 3000);
    let expected = [
        ("ForwardMinTime", float(0.05)),
        ("ForwardMaxTime", float(0.05)),
    ];
    files.assert_records("Box - Dodge.lmp", &expected);
}

/// A bot that does not aim only finds the player once a hit hurts it. If that hit kills it, it never keeps a distance.
/// Otherwise it does, and the report says that it begins with that at once.
#[test]
fn bots_without_aim_find_the_player_late() {
    let band = "ToggleForwardBack=true\nMinTargetDistance=300\nMaxTargetDistance=800";
    let early = "from the start, and not only once a hit has hurt it";
    for (aim, damage, keeps, is_early) in [
        ("NoAiming=true", 1, true, true),
        ("NoAiming=true", 100, false, false),
        ("NoAiming=false", 100, true, false),
    ] {
        let sections = with(&with(PROFILES, "Dodge", band), "A", aim);
        let gun = format!("DamagePerShot={damage}\nDamageAtMaxRange={damage}");
        let files = convert("", &with(&sections, "Gun", &gun));
        files.assert_records("Box - A.bot", &[("KeepDistanceFromPlayer?", flag(keeps))]);
        let found = reasons(&files, "[Bot Profile] A");
        assert_eq!(found.contains(early), is_early, "{aim}, {damage}: {found}");
    }
}

/// A bot with two profiles gets the mean of their distances by how often it uses them, if these overlap.
/// Otherwise, it keeps that of the profile in use most.
#[test]
fn overlapping_distances_are_joined() {
    let settings = "DodgeProfileNames=Dodge;Other\nDodgeProfileWeights=3;1";
    let bot = PROFILES.replace("DodgeProfileNames=Dodge", settings);
    for (most, other, [min, max]) in [
        ([1000, 2000], [1400, 2200], [1100.0, 2050.0]),
        ([1000, 2000], [2000, 2400], [1250.0, 2100.0]),
        ([1500, 1500], [1100, 1900], [1400.0, 1600.0]),
        ([1000, 2000], [3000, 4000], [1000.0, 2000.0]),
    ] {
        let band =
            |[min, max]: [u32; 2]| format!("MinTargetDistance={min}\nMaxTargetDistance={max}");
        let sections = with(&bot, "Dodge", &band(most));
        let other = format!("[Dodge Profile]\nName=Other\n{}\n", band(other));
        let files = convert_start(&format!("{sections}{other}"), 1500);
        let expected = [
            ("DistanceFromPlayerMin", float(min)),
            ("DistanceFromPlayerMax", float(max)),
        ];
        files.assert_records("Box - A.bot", &expected);
        let reason = "distance and turns at walls are the same for all";
        files.assert_section("[Bot Profile] A", Outcome::Approximated, reason);
    }
}

/// A bot that rests at the ends of its distance gets other ends and pauses before it turns around, if a
/// search is allowed. One with a single distance needs neither, because it turns around at once on both sides of it.
#[test]
fn searched_distances_have_pauses() {
    let times = "ToggleForwardBack=true\nMinFBTimeChange=3\nMaxFBTimeChange=5";
    let convert = |[min, max]: [u32; 2], effort| {
        let band = format!("MinTargetDistance={min}\nMaxTargetDistance={max}\n{times}");
        let points = [spawn_point(1, 0, 100), spawn_point(2, 1500, 100)].join(",");
        let text = place_text(&with(PROFILES, "Dodge", &band), &points);
        let files = convert_text_with(&text, effort);
        let pauses = files.part("Box - Dodge.lmp").records.iter();
        let mut pauses = pauses.filter(|it| it.name.to_string() == "FB Swap Pause Chance");
        let is_paused = pauses.any(|pause| pause.value != float(0.0));
        (is_paused, reasons(&files, "[Bot Profile] A"))
    };
    let (is_paused, found) = convert([1200, 1800], Effort::Usual);
    assert!(
        is_paused && found.contains("other ends and pauses"),
        "{found}"
    );
    let (is_paused, found) = convert([1200, 1800], Effort::Quick);
    assert!(
        !is_paused && found.contains("whatever its times are"),
        "{found}"
    );
    let (is_paused, found) = convert([1200, 1200], Effort::Usual);
    assert!(!is_paused && !found.contains("other ends"), "{found}");
}

/// A bot that a wall keeps from the far end of its distance rests there, like at an end. In Aimbeast, it only
/// turns around by itself behind an end, so it gets one before the wall.
#[test]
fn searched_distances_end_before_walls() {
    let band = "MinTargetDistance=1000\nToggleLeftRight=false\nToggleForwardBack=true\nMinFBTimeChange=2\nMaxFBTimeChange=4";
    let block = |place: &str, size: &str| {
        format!(
            r#"{{"type":"brush","name":"Clip","mesh":"Cube","rotation":"0.0, 0.0, 0.0",
            "location":"{place}","scale":"{size}"}}"#
        )
    };
    let floor = block("-5000.0, -5000.0, -100.0", "100.0, 100.0, 1.0");
    let wall = block("2000.0, -5000.0, -1000.0", "1.0, 100.0, 20.0");
    let farthest = |objects: &[String]| {
        let points = [spawn_point(1, 0, 100), spawn_point(2, 1500, 100)];
        let objects = [&points, objects].concat().join(",");
        let text = place_text(&with(PROFILES, "Dodge", band), &objects);
        let files = convert_text_with(&text, Effort::Usual);
        let bot = files.part("Box - A.bot");
        let mut records = bot.records.iter();
        let end = records.find(|it| it.name.to_string() == "DistanceFromPlayerMax");
        match end.map(|end| &end.value) {
            Some(Value::Float(end)) => *end,
            other => panic!("{other:?}"),
        }
    };
    let [free, stopped] = [&[floor.clone()][..], &[floor, wall]].map(farthest);
    assert!(free > 2000.0 && stopped < 2000.0, "{free} {stopped}");
}

/// What a bot reaches from the end of its distance where it starts depends on how fast
/// it is in that direction, and on how much of its way that is.
#[test]
fn distances_depend_on_the_direction() {
    let band = "MinTargetDistance=1000\nMaxTargetDistance=2000\nToggleForwardBack=true\n\
                MinFBTimeChange=0.5\nMaxFBTimeChange=1.5\nBackTimeMult=0.5";
    let sections = with(PROFILES, "Dodge", band);
    let sections = with(
        &sections,
        "Body",
        "BackSpeedMult=0.7\nForwardSpeedBias=0.75",
    );
    for (start, [least, most]) in [(3000, [1700.0, 2000.0]), (500, [1000.0, 1120.0])] {
        let expected = [
            ("DistanceFromPlayerMin", float(least)),
            ("DistanceFromPlayerMax", float(most)),
        ];
        convert_start(&sections, start).assert_records("Box - A.bot", &expected);
    }
}

/// Part of the reason for a bot whose speed depends on the direction.
const ONE_SPEED: &str = "equally fast in every direction";

/// A bot has one speed for all directions: the mean of those in which it moves by
/// itself. The reason is there exactly if any direction that it takes has another one.
#[test]
fn speeds_by_direction_are_converted() {
    let [strafe, back] = ["StrafeSpeedMult=1.2", "BackSpeedMult=0.7"];
    let both = "ToggleForwardBack=true";
    let ahead = "ToggleForwardBack=true\nToggleLeftRight=false";
    let far = "MaxTargetDistance=700";
    let near = "MinTargetDistance=300";
    let single = "MinTargetDistance=700\nMaxTargetDistance=700";
    for (body, pattern, speed, is_lost) in [
        (strafe, String::new(), 600.0, false),
        (strafe, both.to_owned(), 500.0, false),
        (strafe, ahead.to_owned(), 500.0, false),
        (strafe, far.to_owned(), 600.0, true),
        (strafe, near.to_owned(), 600.0, true),
        (strafe, single.to_owned(), 500.0, false),
        (strafe, "NoDodging=true".to_owned(), 500.0, false),
        (back, String::new(), 500.0, false),
        (back, both.to_owned(), 450.0, true),
        (back, ahead.to_owned(), 425.0, true),
        (back, format!("{both}\nBackTimeMult=0.25"), 480.0, true),
        (back, format!("{both}\nForwardTimeMult=0"), 400.0, false),
        (back, format!("{ahead}\nBackTimeMult=0"), 500.0, false),
        (
            back,
            format!("{ahead}\nBackTimeMult=0\n{near}"),
            500.0,
            true,
        ),
        (back, far.to_owned(), 500.0, false),
        (back, near.to_owned(), 500.0, true),
        (back, single.to_owned(), 450.0, true),
        (back, format!("ToggleLeftRight=false\n{near}"), 350.0, false),
    ] {
        let profile = if pattern.starts_with("NoDodging") {
            "A"
        } else {
            "Dodge"
        };
        let files = convert("", &with(&with(PROFILES, "Body", body), profile, &pattern));
        files.assert_records("Box - A.bot", &[("MovementSpeed", float(speed))]);
        let reasons = reasons(&files, "[Character Profile] Body");
        let found = reasons.contains(ONE_SPEED);
        assert_eq!(found, is_lost, "{body}, {pattern}: {reasons}");
    }
}

/// A bot that always begins ahead has the mean of its speeds during its life: only that ahead if it dies soon or never
/// turns around, and some of that back if it lives longer. It may die by itself, and aiming at it takes longer in a
/// faster game.
#[test]
fn speeds_depend_on_the_life() {
    let each_life = "InitialForwardBackStrafeResetBehavior=EverySpawn";
    let times = |time: u32| format!("MinFBTimeChange={time}\nMaxFBTimeChange={time}");
    let each = |time: f64| format!("MinFBTimeChange={time}\nMaxFBTimeChange={time}\n{each_life}");
    let immortal = "InvincibleBots=true";
    let [fast, slow] = ["Timescale=2", ""];
    let [stays, dies] = ["", "HealthRegenPerSec=-50\nHealthRegenDelay=0"];
    for (top, body, dodge, speed) in [
        (slow, stays, each(20.0), 500.0),
        (slow, stays, each(4.76), 470.0),
        (fast, stays, each(5.56), 470.0),
        (slow, dies, each(1.6), 470.0),
        (slow, stays, times(20), 425.0),
        (slow, stays, times(100), 500.0),
        (immortal, stays, times(100), 500.0),
        (immortal, stays, times(20), 450.0),
        (immortal, stays, times(30), 425.0),
    ] {
        let dodge = format!("ToggleForwardBack=true\nToggleLeftRight=false\n{dodge}");
        let body = format!("BackSpeedMult=0.7\n{body}");
        let files = convert(top, &with(&with_body(&body), "Dodge", &dodge));
        files.assert_records("Box - A.bot", &[("MovementSpeed", float(speed))]);
        files.assert_section("[Character Profile] Body", Outcome::Approximated, ONE_SPEED);
    }
}

/// The speed of a bot with several movement profiles is the mean by their weights.
#[test]
fn speeds_of_several_profiles_are_mixed() {
    let settings = "DodgeProfileNames=Dodge;Other\nDodgeProfileWeights=1;3";
    let bot = PROFILES.replace("DodgeProfileNames=Dodge", settings);
    let other = "[Dodge Profile]\nName=Other\nToggleForwardBack=true\n";
    let bot = with(&bot, "Body", "StrafeSpeedMult=2");
    let files = convert("", &format!("{bot}{other}"));
    files.assert_records("Box - A.bot", &[("MovementSpeed", float(625.0))]);
    let body = "[Character Profile] Body";
    files.assert_section(body, Outcome::Approximated, ONE_SPEED);
}

/// How much a bot moves ahead and back for each part sideways stays the same, where 0
/// means 1.
#[test]
fn diagonals_are_kept() {
    for (bias, expected) in [("0.7", 0.7), ("1.5", 1.5), ("0", 1.0)] {
        let body = format!("ForwardSpeedBias={bias}\nMainBBType=Spheroid");
        let sections = with(PROFILES, "Dodge", "ToggleForwardBack=true");
        let files = convert("", &with(&sections, "Body", &body));
        let expected = [
            ("MovementSpeed", float(500.0)),
            ("ForwardAngleMultiplier", float(expected)),
            ("BackAngleMultiplier", float(expected)),
            ("GameVersion", float(1.8)),
        ];
        files.assert_records("Box - A.bot", &expected);
        files.assert_section("[Character Profile] Body", Outcome::Converted, "");
    }
}

/// The player may come closer if it can move, so the bot keeps its whole
/// distance then.
#[test]
fn distances_from_a_moving_player_are_kept() {
    let band = with(
        PROFILES,
        "Dodge",
        "MinTargetDistance=1000\nMaxTargetDistance=2000",
    );
    let files = convert_start(&with(&band, "Me", "MaxSpeed=600"), 3000);
    files.assert_records("Box - A.bot", &[("DistanceFromPlayerMin", float(1000.0))]);
}

/// Jumps belong to the movement profile, and need some strength. A bot that has to let go
/// of its jump key before it jumps again gets three times the interval and the chance for
/// that.
#[test]
fn jumps_are_converted() {
    let jumps = "JumpFrequency=0.7\nMinJumpTime=0.5\nMaxJumpTime=1.5";
    let files = convert_with("Dodge", jumps);
    let expected = [
        ("CanJump?", flag(true)),
        ("JumpTimer", float(3.0)),
        ("JumpChance", float(0.63)),
        ("JumpMaxCount", Value::Int(1)),
    ];
    files.assert_records("Box - Dodge.lmp", &expected);
    files.assert_records("Box - A.bot", &[("EnableEvents?", flag(false))]);
    let weak = with(PROFILES, "Dodge", jumps);
    let weak = with(&weak, "Body", "JumpVelocityMin=0\nJumpVelocityMax=0");
    let files = convert("", &weak);
    files.assert_records("Box - Dodge.lmp", &[("CanJump?", flag(false))]);
}

/// A dodge profile with which a bot crouches for about a third of its time.
const CROUCHES: &str = "CrouchOnGroundFrequency=0.35\nCrouchInAirFrequency=0.35\n\
                        MinCrouchTime=0.3\nMaxCrouchTime=0.6";

/// A body that has two fifths of its speed and is lower while it crouches.
const LOW: &str = "CanCrouch=true\nCanCrouchInAir=true\nCanJumpFromCrouch=true\n\
                   MaxCrouchSpeed=200\nCrouchHeightModifier=0.8\nCrouchAnimationSpeed=100";

/// Part of the reason for a bot whose single times of crouching differ.
const TIMES: &str = "as often and as long on average";

/// Part of the reason for a bot that does not crouch in the new scenario.
const MEAN_SPEED: &str = "so it always has the mean of its speeds";

/// Converts a bot with these settings of its body and of its dodge profile.
fn convert_croucher(body: &str, dodge: &str) -> Files {
    convert("", &with(&with(PROFILES, "Dodge", dodge), "Body", body))
}

/// A bot that decides again after each interval whether it crouches gets the timer, the chance and
/// the time that lead to the same mean times. Its round ends stay, so the part between them loses
/// all of the height.
#[test]
fn crouching_is_converted() {
    let often = "CrouchOnGroundFrequency=0.5\nMinCrouchTime=0.25\nMaxCrouchTime=0.25";
    let short = "CrouchOnGroundFrequency=0.5\nMinCrouchTime=0.01\nMaxCrouchTime=0.01";
    for (dodge, timer, chance, time) in [
        (CROUCHES, 0.053_121_633, 0.040_683_964, 0.551_216_3),
        (often, 0.053_694_468, 0.103_258_593, 0.342_166_8),
        (short, 0.048, 0.4, 0.068),
    ] {
        let files = convert_croucher(LOW, dodge);
        let expected = [
            ("CanCrouch?", flag(true)),
            ("CrouchTimer", float(timer)),
            ("CrouchChance", float(chance)),
            ("CrouchTimeMin", float(time)),
            ("CrouchTimeMax", float(time)),
            ("CrouchSpeedMultiplier", float(0.4)),
            ("CrouchHeightMultiplier", float(74.0 / 120.0)),
        ];
        files.assert_records("Box - Dodge.lmp", &expected);
        files.assert_records("Box - A.bot", &[("MovementSpeed", float(500.0))]);
        files.assert_section("[Dodge Profile] Dodge", Outcome::Approximated, TIMES);
        let body = reasons(&files, "[Character Profile] Body");
        assert!(!body.contains("crouch"), "{body}");
    }
    for (lowest, part) in [("0", 0.0), ("1", 1.0)] {
        let body = LOW.replace("=0.8", &format!("={lowest}"));
        let files = convert_croucher(&body, CROUCHES);
        files.assert_records(
            "Box - Dodge.lmp",
            &[("CrouchHeightMultiplier", float(part))],
        );
    }
}

/// A bot that always crouches gets the speed and the acceleration that it has then. It only
/// crouches in the game if that makes it lower.
#[test]
fn constant_crouching_is_converted() {
    let always = "CrouchOnGroundFrequency=1\nMinCrouchTime=0.5\nMaxCrouchTime=2";
    let body = format!("{LOW}\nCrouchingAcceleration=1234");
    for (body, is_lower) in [(body.clone(), true), (body.replace("=0.8", "=1"), false)] {
        let files = convert_croucher(&body, always);
        let expected = [
            ("MovementSpeed", float(200.0)),
            ("MovementAcceleration", float(1234.0)),
        ];
        files.assert_records("Box - A.bot", &expected);
        files.assert_records("Box - Dodge.lmp", &[("CanCrouch?", flag(is_lower))]);
        if is_lower {
            let expected = [
                ("CrouchTimer", float(0.05)),
                ("CrouchChance", float(1.0)),
                ("CrouchTimeMin", float(0.07)),
                ("CrouchSpeedMultiplier", float(1.0)),
            ];
            files.assert_records("Box - Dodge.lmp", &expected);
        }
        let found = reasons(&files, "[Dodge Profile] Dodge");
        assert!(!found.contains("crouch"), "{found}");
    }
}

/// Some bodies never crouch, and others do not change when they do. They keep their speed.
#[test]
fn useless_crouching_changes_nothing() {
    let flies = LOW.replace("CanCrouchInAir=true\n", "") + "\nIsFlyer=true";
    for body in [
        LOW.replace("CanCrouch=true", "CanCrouch=false"),
        format!("{LOW}\nMainBBType=Spheroid"),
        flies.clone(),
        flies.replace("IsFlyer=true", "Gravity=0"),
        LOW.replace("=200", "=500").replace("=0.8", "=1"),
        LOW.replace("=200", "=500") + "\nMainBBRadius=115",
    ] {
        let files = convert_croucher(&body, CROUCHES);
        files.assert_records("Box - A.bot", &[("MovementSpeed", float(500.0))]);
        files.assert_records("Box - Dodge.lmp", &[("CanCrouch?", flag(false))]);
        let found = reasons(&files, "[Dodge Profile] Dodge");
        assert!(!found.contains("crouch"), "{body}: {found}");
    }
}

/// The key that leads a flying bot down does not make it crouch if it cannot do that in the air, so it keeps its speed and its height.
#[test]
fn keys_of_flights_do_not_crouch() {
    let flies = LOW.replace("CanCrouchInAir=true\n", "") + "\nIsFlyer=true";
    let turns = "AlterateJumpCrouchInput=true\nToggleUpDownMinTime=0.5\nToggleUpDownMaxTime=0.5";
    let files = convert_croucher(&flies, turns);
    files.assert_records("Box - A.bot", &[("MovementSpeed", float(500.0))]);
    files.assert_records("Box - Dodge.lmp", &[("CanCrouch?", flag(false))]);
    let found = files.report.to_string();
    assert!(!found.contains("crouch"), "{found}");
}

/// A bot that has two speeds in turns changes them by events, if its times are long and always the same.
#[test]
fn speeds_in_turns_become_events() {
    let body = LOW.replace("=0.8", "=1") + "\nJumpVelocity=0";
    let times = |least: f64, most: f64| {
        format!(
            "AlterateJumpCrouchInput=true\nToggleUpDownMinTime={least}\nToggleUpDownMaxTime={most}"
        )
    };
    let files = convert_croucher(&body, &times(10.0, 10.0));
    let expected = [
        ("MovementSpeed", float(500.0)),
        ("EventsCount", float(2.0)),
        ("EventTrigger_1", text("TIMER")),
        ("EventTriggered_1", text("SPEED UP/DOWN")),
        ("EventPowerMin_1", float(0.4)),
        ("EventInterval_1", float(10.0)),
        ("EventTriggered_2", text("SPEED UP/DOWN")),
        ("EventPowerMin_2", float(1.0)),
        ("EventInterval_2", float(20.05)),
    ];
    files.assert_records("Box - A.bot", &expected);
    let found = files.report.to_string();
    assert!(found.contains("0.05 s later each time"), "{found}");
    for (least, most) in [(0.5, 0.5), (9.0, 11.0)] {
        let files = convert_croucher(&body, &times(least, most));
        files.assert_records("Box - A.bot", &[("MovementSpeed", float(350.0))]);
        let found = files.report.to_string();
        assert!(found.contains(MEAN_SPEED), "{found}");
    }
}

/// A bot that does not aim always looks the way of its spawn point.
#[test]
fn bots_without_aim_keep_their_view() {
    for (key, is_kept) in [("NoAiming=true", true), ("NoAiming=false", false)] {
        let files = convert("", &with(PROFILES, "A", key));
        files.assert_records("Box - A.bot", &[("LockRotationOnSpawn?", flag(is_kept))]);
    }
}

/// A bot that cannot crouch as it should always has the mean of its speeds. Crouching would start
/// one that waits, only capsules do it, and none does it in turns with jumping.
#[test]
fn lost_crouching_changes_the_speed() {
    let turns = "AlterateJumpCrouchInput=true\nToggleUpDownMinTime=0.5\n\
                 ToggleUpDownMaxTime=0.5\nUpDownSwapPauseMinTime=0.25\n\
                 UpDownSwapPauseMaxTime=0.25";
    let waits = with(PROFILES, "A", "StandStillUntilHurt=true");
    let heavy = "JumpVelocity=0";
    for (sections, body, dodge, speed) in [
        (PROFILES, "MainBBType=Cuboid", CROUCHES, 395.0),
        (&waits, "", CROUCHES, 395.0),
        (PROFILES, heavy, turns, 400.0),
    ] {
        let body = format!("{LOW}\n{body}");
        let files = convert("", &with(&with(sections, "Dodge", dodge), "Body", &body));
        files.assert_records("Box - A.bot", &[("MovementSpeed", float(speed))]);
        files.assert_records("Box - Dodge.lmp", &[("CanCrouch?", flag(false))]);
        let body = "[Character Profile] Body";
        files.assert_section(body, Outcome::Approximated, MEAN_SPEED);
        let found = reasons(&files, "[Dodge Profile] Dodge");
        assert!(!found.contains(TIMES), "{found}");
    }
}

/// The game goes on trying to crouch with a new movement profile even if that one does not
/// allow it, so its chance is 0. No other bot needs that.
#[test]
fn crouching_ends_with_its_profile() {
    let bot = PROFILES.replace(
        "DodgeProfileNames=Dodge",
        "DodgeProfileNames=Dodge;Other\nDodgeProfileWeights=1;1",
    );
    let bot = format!("{bot}[Dodge Profile]\nName=Other\n");
    for (dodge, chance, height) in [(CROUCHES, 0.0, 1.0), ("", 0.2, 0.6)] {
        let files = convert("", &with(&with(&bot, "Dodge", dodge), "Body", LOW));
        let expected = [
            ("CanCrouch?", flag(false)),
            ("CrouchChance", float(chance)),
            ("CrouchHeightMultiplier", float(height)),
        ];
        files.assert_records("Box - Other.lmp", &expected);
    }
}

/// Everything that is only about the same while a bot crouches has a reason, and nothing else.
#[test]
fn losses_of_crouching_are_reported() {
    let jumps = format!("{CROUCHES}\nJumpFrequency=0.5");
    let in_air = "jumps and being in the air do not change when it crouches";
    let faster = "it accelerates as well while it crouches as when it stands";
    let feet = "it also pulls up its feet when it crouches in the air";
    for (body, dodge, reason, is_lost) in [
        (LOW.to_owned(), &*jumps, in_air, false),
        (
            LOW.replace("CanJumpFromCrouch=true", ""),
            &jumps,
            in_air,
            true,
        ),
        (LOW.replace("CanCrouchInAir=true", ""), &jumps, in_air, true),
        (
            LOW.replace("CanCrouchInAir=true", ""),
            CROUCHES,
            in_air,
            false,
        ),
        (
            format!("{LOW}\nCrouchingAcceleration=9000"),
            CROUCHES,
            faster,
            false,
        ),
        (
            format!("{LOW}\nCrouchingAcceleration=8000"),
            CROUCHES,
            faster,
            true,
        ),
        (LOW.to_owned(), CROUCHES, feet, false),
        (LOW.to_owned(), &jumps, feet, true),
        (
            LOW.replace("=100", "=6"),
            CROUCHES,
            "goes down and up faster",
            false,
        ),
        (
            LOW.replace("=100", "=1"),
            CROUCHES,
            "goes down and up faster",
            true,
        ),
    ] {
        let files = convert_croucher(&body, dodge);
        let found = ["[Dodge Profile] Dodge", "[Bot Profile] A"]
            .map(|name| reasons(&files, name))
            .join("; ");
        assert_eq!(found.contains(reason), is_lost, "{body}, {dodge}: {found}");
    }
}

/// A bot that only moves while it crouches stays where it is, but still crouches.
#[test]
fn bots_without_speed_crouch() {
    let stopped = PROFILES.replace("MaxSpeed=500", "MaxSpeed=0");
    let files = convert("", &with(&with(&stopped, "Dodge", CROUCHES), "Body", LOW));
    files.assert_records("Box - A.bot", &[("MovementSpeed", float(0.0))]);
    files.assert_records("Box - Dodge.lmp", &[("CanCrouch?", flag(true))]);
    let reason = "it does not move while it crouches";
    files.assert_section("[Bot Profile] A", Outcome::Approximated, reason);
}

/// Reading the new files gives a bot that crouches as often, as long, as fast and as low.
#[test]
fn crouching_comes_back() {
    let always = CROUCHES.replace("=0.35", "=1");
    for (dodge, chance) in [(CROUCHES, 0.35), (&always, 1.0)] {
        let sections = with(&with(PROFILES, "Dodge", dodge), "Body", LOW);
        let sections = sections.replace("Names=Dodge", "Names=Dodge;Other");
        let sections = format!("{sections}[Dodge Profile]\nName=Other\n");
        let text = format!("{TOP}\n{sections}[Map Data]\nreflex map version 8");
        let bot = read_back(&text).bots.value.kinds[0].profile.clone();
        let patterns = bot.expect("the bot is there").value.patterns;
        let found = patterns[0].value.crouching.expect("the bot crouches");
        let Held::ByChance(found_chance) = found.held else {
            panic!("the bot crouches by chance");
        };
        let mut numbers = vec![
            (found_chance, chance),
            (found.speed, 0.4),
            (found.height, 0.8),
        ];
        if chance < 1.0 {
            numbers.push((found.interval.mean(), 0.45));
        }
        for (found, expected) in numbers {
            assert!((found - expected).abs() < 1e-3, "{found}, not {expected}");
        }
        assert_eq!(patterns[1].value.crouching, None);
    }
}

/// Converts a bot with these settings of its body, its chance to hold the jump key, and the
/// interval after which it decides that.
fn convert_jumps(body: &str, chance: f64, [least, most]: [f64; 2]) -> Files {
    let jumps = format!("JumpFrequency={chance}\nMinJumpTime={least}\nMaxJumpTime={most}");
    convert("", &with(&with(PROFILES, "Dodge", &jumps), "Body", body))
}

/// A bot that jumps by a key tries to jump by a timer, and needs no event for that. How often it does is checked with the timers of both games
/// (`feel/jumps.rs`).
#[test]
fn tries_to_jump_are_converted() {
    let keeps = "CanPogoJump=true\nMainBBType=Cuboid";
    for (body, chance, interval) in [
        (keeps, 0.7, [0.5, 1.5]),
        (keeps, 1.0, [0.0, 0.0]),
        ("MainBBType=Cuboid", 0.5, [0.01, 0.04]),
        ("MainBBType=Cuboid", 0.5, [0.0001, 0.0001]),
    ] {
        let files = convert_jumps(body, chance, interval);
        files.assert_records("Box - Dodge.lmp", &[("CanJump?", flag(true))]);
        files.assert_records("Box - A.bot", &[("EnableEvents?", flag(false))]);
        files.assert_section("[Character Profile] Body", Outcome::Converted, "");
    }
}

/// A bot that never lets go of its jump key never jumps. Only one that stands on the ground where it
/// appears would do so once, so one without weight loses nothing.
#[test]
fn held_keys_never_jump() {
    for (body, is_lost) in [("JumpVelocity=500", true), ("Gravity=0", false)] {
        let files = convert_jumps(body, 1.0, [0.1, 0.1]);
        files.assert_records("Box - Dodge.lmp", &[("JumpChance", float(0.0))]);
        files.assert_records("Box - A.bot", &[("EnableEvents?", flag(false))]);
        let found = reasons(&files, "[Character Profile] Body");
        assert_eq!(found.contains("not even once"), is_lost, "{body}: {found}");
    }
}

/// A bot that presses its jump key and its crouch key in turns does so whatever its chance to
/// jump is. It tries to jump as often as it presses the key.
#[test]
fn keys_in_turns_are_converted() {
    let turns = "AlterateJumpCrouchInput=true\nToggleUpDownMinTime=0.1\nToggleUpDownMaxTime=0.3\n\
                 MinJumpTime=5\nMaxJumpTime=9";
    let never = format!("{turns}\nJumpFrequency=0");
    let pause = "JumpFrequency=1\nUpDownSwapPauseMinTime=0.05\nUpDownSwapPauseMaxTime=0.15";
    let pause = format!("{turns}\n{pause}");
    let air = "AirJumpCount=3\nAirJumpVelocity=500";
    let landing = "does not jump at once when it lands";
    for (pattern, body, timer, count, result) in [
        (&never, "", 0.4, 1, Ok(())),
        (&pause, "", 0.6, 1, Ok(())),
        (&never, air, 0.4, 4, Ok(())),
        (&never, "CanPogoJump=true", 0.4, 1, Err(landing)),
    ] {
        let body = format!("MainBBType=Cuboid\nJumpVelocity=500\n{body}");
        let sections = with(&with(PROFILES, "Dodge", pattern), "Body", &body);
        let files = convert("", &sections);
        let expected = [
            ("CanJump?", flag(true)),
            ("JumpTimer", float(timer)),
            ("JumpChance", float(1.0)),
            ("JumpMaxCount", Value::Int(count)),
        ];
        files.assert_records("Box - Dodge.lmp", &expected);
        files.assert_records("Box - A.bot", &[("EnableEvents?", flag(false))]);
        let (outcome, reason) = match result {
            Ok(()) => (Outcome::Converted, ""),
            Err(reason) => (Outcome::Approximated, reason),
        };
        files.assert_section("[Character Profile] Body", outcome, reason);
    }
}

/// Part of the reason for a bot whose jetpack stands for its jump key.
const BEFORE_LANDING: &str = "before it has landed once";

/// A jetpack whose key takes turns with another one is always on for one time and off for the
/// next, to which the pauses before and after the other key belong. That one starts with the
/// time in which it is off. A jetpack that stands for the jump key does the same.
#[test]
fn jetpacks_in_turns_are_converted() {
    let turns = "AlterateJumpCrouchInput=true\nToggleUpDownMinTime=0.5\nToggleUpDownMaxTime=1\n\
                 UpDownSwapPauseMinTime=0.125\nUpDownSwapPauseMaxTime=0.25";
    let own = "HasJetpack=true\nJetpackActivationDelay=0.01\nJetpackFullFuelTime=999\n\
               JumpVelocity=0";
    let key = "AirJumpCount=1000\nAirJumpVelocity=800\nJumpVelocity=800";
    let late = "waits before it uses its jetpack for the first time";
    for (body, is_key) in [(own, false), (key, true)] {
        let body = format!("MainBBType=Cuboid\n{body}");
        let files = convert("", &with(&with(PROFILES, "Dodge", turns), "Body", &body));
        let expected = [
            ("Fly System", text("JETPACK")),
            ("JetpackActivationIntervalMin", float(0.75)),
            ("JetpackActivationIntervalMax", float(1.5)),
            ("JetpackActivationChance", float(1.0)),
            ("JetpackForceDurationMin", float(0.5)),
            ("JetpackForceDurationMax", float(1.0)),
            ("JetpackDeactivationChance", float(1.0)),
            ("EnableEvents?", flag(false)),
        ];
        files.assert_records("Box - A.bot", &expected);
        let reason = if is_key { BEFORE_LANDING } else { late };
        files.assert_section("[Character Profile] Body", Outcome::Approximated, reason);
    }
}

/// Reading the new files gives the same turns with the same pauses, except for those of a bot
/// that jumps by itself, which become a part of its times.
#[test]
fn keys_in_turns_come_back() {
    let few = "JumpVelocity=300\nAirJumpCount=3\nAirJumpVelocity=230";
    let endless = "JumpVelocity=900\nAirJumpCount=1000\nAirJumpVelocity=900";
    let own = "JumpVelocity=0\nHasJetpack=true\nJetpackThrust=500";
    for (body, pause) in [
        ("JumpVelocity=800", 0.0),
        (few, 0.0),
        (endless, 0.125),
        (own, 0.125),
    ] {
        let turns = format!(
            "AlterateJumpCrouchInput=true\nToggleUpDownMinTime=0.5\nToggleUpDownMaxTime=0.5\n\
             UpDownSwapPauseMinTime={pause}\nUpDownSwapPauseMaxTime={pause}"
        );
        let sections = with(&with(PROFILES, "Dodge", &turns), "Body", body);
        let text = format!("{TOP}\n{sections}[Map Data]\nreflex map version 8");
        let first = Kovaaks.read(text.as_bytes(), "File", &find_nothing);
        let first = first.expect("the scenario is valid").0;
        let [before, after] = [first, read_back(&text)].map(|scenario| {
            let bot = scenario.bots.value.kinds[0].profile.clone();
            let bot = bot.expect("the bot is there").value;
            let movement = bot.character.movement;
            let jumps = bot.patterns[0].value.jumps.expect("the bot jumps");
            (
                jumps,
                movement.jump_speed,
                movement.air_jumps,
                movement.keeps_jumping,
                movement.jetpack.map(|jetpack| jetpack.acceleration),
            )
        });
        assert_eq!(before, after, "{body}");
    }
}

/// A bot with a few jumps in the air has one more until it lands. It does not jump when it appears,
/// because it has none in the air before it has landed once. All jumps are equally fast, so an event
/// changes those off the ground if needed.
#[test]
fn jumps_in_the_air_are_converted() {
    let body = "MainBBType=Cuboid\nAirJumpCount=3\nAirJumpVelocity=230";
    for ground in [300.0, 230.0] {
        let jump = format!("{body}\nJumpVelocity={ground}");
        let files = convert_jumps(&jump, 0.2, [0.1, 0.1]);
        let expected = [
            ("CanJump?", flag(true)),
            ("JumpTimer", float(0.3)),
            ("JumpChance", float(0.48)),
            ("JumpMaxCount", Value::Int(4)),
        ];
        files.assert_records("Box - Dodge.lmp", &expected);
        let differs = ground != 230.0;
        let expected = [
            ("JumpVelocity", float(230.0)),
            ("EnableEvents?", flag(differs)),
            ("Fly System", text("DISABLED")),
        ];
        files.assert_records("Box - A.bot", &expected);
        files.assert_section("[Character Profile] Body", Outcome::Converted, "");
        if differs {
            let expected = [
                ("EventsCount", float(1.0)),
                ("EventTrigger_1", text("ON JUMP")),
                ("EventTriggered_1", text("JUMP")),
                ("EventChance_1", float(1.0)),
                ("EventPowerMin_1", float(300.0)),
                ("EventPowerMax_1", float(300.0)),
                ("EventIsRandomized_1?", flag(false)),
            ];
            files.assert_records("Box - A.bot", &expected);
        }
    }
    let files = convert_jumps(&format!("{body}\nJumpVelocity=0"), 0.2, [0.1, 0.1]);
    files.assert_records("Box - Dodge.lmp", &[("CanJump?", flag(false))]);
    files.assert_records("Box - A.bot", &[("EnableEvents?", flag(false))]);
}

/// A bot that hardly ever runs out of jumps in the air presses its key with a jetpack that
/// has no force. No time of it may be shorter than 0.05 s.
#[test]
fn endless_jumps_are_converted() {
    let body = "MainBBType=Cuboid\nAirJumpCount=1000\nAirJumpVelocity=1250\nJumpVelocity=1250";
    let files = convert_jumps(body, 0.4, [0.02, 1.0]);
    let expected = [
        ("Fly System", text("JETPACK")),
        ("JumpVelocity", float(1250.0)),
        ("JetpackJumpBeforeActivation", flag(true)),
        ("JetpackAllowJumpInAir", flag(true)),
        ("JetpackActivationDelayAfterJumpMin", float(0.0)),
        ("JetpackActivationDelayAfterJumpMax", float(0.0)),
        ("JetpackRandomizeActivationInterval", flag(true)),
        ("JetpackActivationIntervalMin", float(0.05)),
        ("JetpackActivationIntervalMax", float(1.0)),
        ("JetpackActivationChance", float(0.4)),
        ("JetpackForceDurationMin", float(0.05)),
        ("JetpackForceDurationMax", float(1.0)),
        ("JetpackDeactivationChance", float(0.6)),
        ("JetpackForceMin", float(0.0)),
        ("JetpackForceMax", float(0.0)),
        ("JetpackTimeToFullForce", float(0.0)),
        ("JetpackMaxSpeed", float(1_000_000.0)),
        ("EnableEvents?", flag(false)),
    ];
    files.assert_records("Box - A.bot", &expected);
    files.assert_records("Box - Dodge.lmp", &[("CanJump?", flag(false))]);
    let approximated = Outcome::Approximated;
    files.assert_section("[Character Profile] Body", approximated, BEFORE_LANDING);
}

/// Reading the new files gives the same speeds and jumps in the air, and a key that is held by a chance.
#[test]
fn jumps_come_back() {
    let few = "JumpVelocity=300\nAirJumpCount=3\nAirJumpVelocity=230";
    let endless = "JumpVelocity=900\nAirJumpCount=1000\nAirJumpVelocity=900";
    for (body, chance, interval) in [
        ("JumpVelocity=800", 0.2, 0.3),
        ("JumpVelocity=800", 0.5, 0.3),
        ("JumpVelocity=800", 0.5, 0.01),
        ("JumpVelocity=800\nCanPogoJump=true", 0.8, 0.3),
        ("JumpVelocity=800\nCanPogoJump=true", 1.0, 0.05),
        (few, 0.2, 0.3),
        (few, 0.65, 0.3),
        (endless, 0.44, 0.75),
        (endless, 1.0, 0.75),
    ] {
        let jumps =
            format!("JumpFrequency={chance}\nMinJumpTime={interval}\nMaxJumpTime={interval}");
        let sections = with(&with(PROFILES, "Dodge", &jumps), "Body", body);
        let text = format!("{TOP}\n{sections}[Map Data]\nreflex map version 8");
        let first = Kovaaks.read(text.as_bytes(), "File", &find_nothing);
        let first = first.expect("the scenario is valid").0;
        let [before, after] = [first, read_back(&text)].map(|scenario| {
            let bot = scenario.bots.value.kinds[0].profile.clone();
            let bot = bot.expect("the bot is there").value;
            let movement = bot.character.movement;
            let jumps = bot.patterns[0].value.jumps.expect("the bot jumps");
            assert!(matches!(jumps.held, Held::ByChance(_)), "{body}: {jumps:?}");
            (
                movement.jump_speed,
                movement.air_jumps,
                movement.keeps_jumping,
                movement.jetpack,
            )
        });
        assert_eq!(before, after, "{body}, {chance}");
    }
}

/// The speed of the jumps in the air does not depend on the most common movement profile,
/// even if a bot does not jump with that. It does not jump when it appears then.
#[test]
fn rare_jumps_in_the_air_are_converted() {
    let settings = "DodgeProfileNames=Dodge;Other\nDodgeProfileWeights=3;1";
    let bot = PROFILES.replace("DodgeProfileNames=Dodge", settings);
    let body = "JumpVelocity=300\nAirJumpCount=3\nAirJumpVelocity=230";
    let other = "[Dodge Profile]\nName=Other\nJumpFrequency=0.5\n";
    let files = convert("", &format!("{}{other}", with(&bot, "Body", body)));
    files.assert_records("Box - Other.lmp", &[("JumpMaxCount", Value::Int(4))]);
    let expected = [
        ("JumpVelocity", float(230.0)),
        ("EventsCount", float(1.0)),
        ("EventTrigger_1", text("ON JUMP")),
        ("EventPowerMin_1", float(300.0)),
    ];
    files.assert_records("Box - A.bot", &expected);
}

/// What a bot loses of its jumps is reported, but only if it jumps.
#[test]
fn lost_jumps_are_reported() {
    let few = "AirJumpCount=2\nAirJumpVelocity=800";
    let endless = "AirJumpCount=1000\nAirJumpVelocity=800";
    let jetpack = "HasJetpack=true\nJetpackActivationDelay=0.01\nJetpackFullFuelTime=999";
    for (body, reason) in [
        (
            format!("{few}\n{jetpack}"),
            "either jumps in the air or has a jetpack",
        ),
        (format!("{endless}\n{jetpack}"), "it loses its jetpack"),
        (
            format!("{endless}\nJumpVelocity=900"),
            "off the ground are as fast as",
        ),
        (
            format!("{few}\nCanPogoJump=true"),
            "does not jump at once when it lands",
        ),
        (
            format!("{endless}\nCanPogoJump=true"),
            "does not jump at once when it lands",
        ),
    ] {
        let files = convert_jumps(&body, 0.4, [0.5, 1.0]);
        files.assert_section("[Character Profile] Body", Outcome::Approximated, reason);
        let files = convert_jumps(&format!("{body}\nMainBBType=Cuboid"), 0.0, [0.5, 1.0]);
        files.assert_section("[Character Profile] Body", Outcome::Converted, "");
    }
}

/// A bot of a file without the settings for its acceleration up and down has those of the game.
#[test]
fn flight_has_the_acceleration_of_the_game() {
    let swing = "AlterateJumpCrouchInput=true";
    let sections = with(&with(PROFILES, "Dodge", swing), "Body", "IsFlyer=true");
    let expected = [
        ("Fly System", text("V2 (LMP)")),
        ("FlyUpAcceleration", float(800.0)),
        ("FlyDownAcceleration", float(800.0)),
    ];
    convert("", &sections).assert_records("Box - A.bot", &expected);
}

/// A flying bot has no weight, and swings up and down in turns if it does both. It stops at once like in KovaaKs, in a
/// short pause if it has no other one. With a key for each way that is held half of the time, it holds neither or both for half of the time too, and rests then.
#[test]
fn flight_is_converted() {
    let body = "IsFlyer=true\nFlightVelocityUp=300\nFlightVelocityDown=400\n\
                FlightAccelUp=1000\nFlightAccelDown=2000\nBrakingDeceleration=3000\n\
                AerialFriction=1\nGravity=0";
    let flyer = with(PROFILES, "Body", body);
    let files = convert("", &flyer);
    let level = [
        ("GravityScale", float(0.0)),
        ("SpawnInAir?", flag(true)),
        ("ForceMaxAirAcceleration?", flag(true)),
        ("Fly System", text("DISABLED")),
    ];
    files.assert_records("Box - A.bot", &level);
    let swing = "AlterateJumpCrouchInput=true\nToggleUpDownMinTime=1\nToggleUpDownMaxTime=2\n\
                 UpDownSwapPauseMinTime=0.5\nUpDownSwapPauseMaxTime=0.6";
    let files = convert("", &with(&flyer, "Dodge", swing));
    let expected = [
        ("GravityScale", float(0.0)),
        ("Fly System", text("V2 (LMP)")),
        ("FlyAvoidRepeatingDodgeDirections", flag(true)),
        ("FlyUpMinTime", float(1.0)),
        ("FlyUpMaxTime", float(2.0)),
        ("FlyDownMinTime", float(1.0)),
        ("FlyUpSpeed", float(300.0)),
        ("FlyDownSpeed", float(400.0)),
        ("FlyUpAcceleration", float(1000.0)),
        ("FlyDownAcceleration", float(2000.0)),
        ("FlySpeedScaledAccelerationDeceleration", flag(true)),
        ("FlyUpDeceleration", float(300_000.0)),
        ("FlyDownDeceleration", float(400_000.0)),
        ("FlyPauseSwap", flag(true)),
        ("FlyPauseTimeMin", float(0.5)),
        ("FlyPauseTimeMax", float(0.6)),
        ("EnableMovement/FlyDodgeCooldown", flag(false)),
    ];
    files.assert_records("Box - A.bot", &expected);
    let both = "JumpFrequency=0.5\nCrouchInAirFrequency=0.5\nMinJumpTime=1\nMaxJumpTime=2\n\
                MinCrouchTime=3\nMaxCrouchTime=4";
    let files = convert("", &with(&flyer, "Dodge", both));
    let expected = [
        ("Fly System", text("V2 (LMP)")),
        ("FlyUpDeceleration", float(300_000.0)),
        ("FlyDownDeceleration", float(400_000.0)),
        ("FlyPauseSwap", flag(true)),
    ];
    files.assert_records("Box - A.bot", &expected);
    let [up, down, rest] = [
        ["FlyUpMinTime", "FlyUpMaxTime"],
        ["FlyDownMinTime", "FlyDownMaxTime"],
        ["FlyPauseTimeMin", "FlyPauseTimeMax"],
    ]
    .map(|keys| files.mean("Box - A.bot", keys));
    assert!(
        (2.0 * rest / (up + down) - 1.0).abs() < 0.05,
        "{up} {down} {rest}"
    );
    let reason = "in turn instead of by chance";
    files.assert_section("[Dodge Profile] Dodge", Outcome::Approximated, reason);
    let blind = with(
        &flyer,
        "Dodge",
        &format!("{swing}\nBlockedMovementPercent=0"),
    );
    let files = convert("", &blind);
    let looks = [
        ("DisableWallDetection?", flag(false)),
        ("Left Wall Detection Range", float(0.0)),
        ("Forward Wall Detection Range", float(0.0)),
    ];
    files.assert_records("Box - A.bot", &looks);
    let reason = "before a floor or a ceiling";
    files.assert_section("[Character Profile] Body", Outcome::Approximated, reason);
    let files = convert("", &with(&flyer, "Dodge", "JumpFrequency=0.5"));
    let climbs = [
        ("Fly System", text("V2 (LMP)")),
        ("FlyUpSpeed", float(300.0)),
        ("FlyDownSpeed", float(0.0)),
    ];
    files.assert_records("Box - A.bot", &climbs);
    files.assert_records("Box - Dodge.lmp", &[("CanJump?", flag(false))]);
    let reason = "it flies up and rests in turn instead of by chance";
    files.assert_section("[Dodge Profile] Dodge", Outcome::Approximated, reason);
}

/// With little friction up and down, a flying bot goes on with most of its speed in its pause. So that is a part of the time
/// before it, and the bot turns around with the acceleration of its next direction.
#[test]
fn pauses_of_flights_with_little_friction_are_joined() {
    let swing = "AlterateJumpCrouchInput=true\nToggleUpDownMinTime=1\nToggleUpDownMaxTime=2\n\
                 UpDownSwapPauseMinTime=0.5\nUpDownSwapPauseMaxTime=0.6";
    for (braking, friction) in [(0, 0.0), (3000, 0.0), (0, 1.0)] {
        let body = format!(
            "IsFlyer=true\nFlightVelocityUp=300\nFlightVelocityDown=400\nFlightAccelUp=1000\n\
             FlightAccelDown=2000\nGravity=0\nUseAerialVerticalFriction=true\n\
             AerialVerticalTurningFriction=0\nAerialVerticalBreakingFriction={friction}\n\
             BrakingDeceleration={braking}"
        );
        let files = convert("", &with(&with(PROFILES, "Body", &body), "Dodge", swing));
        let expected = [
            ("FlyUpMinTime", float(1.5)),
            ("FlyUpMaxTime", float(2.6)),
            ("FlyDownMinTime", float(1.5)),
            ("FlyDownMaxTime", float(2.6)),
            ("FlyUpDeceleration", float(2000.0)),
            ("FlyDownDeceleration", float(1000.0)),
            ("FlyPauseSwap", flag(false)),
        ];
        files.assert_records("Box - A.bot", &expected);
        let reason = "goes on with its speed in its pauses";
        files.assert_section("[Character Profile] Body", Outcome::Approximated, reason);
    }
}

/// A bot that flies along its view brakes by its friction in the air while it presses no key, at 1,000 cm/s² for each part.
#[test]
fn flights_along_the_view_brake_by_their_friction() {
    let body = "IsFlyer=true\nFlightObeysPitch=true\nMaxSpeed=400\nAerialFriction=2";
    let swing = "ToggleLeftRight=false\nAlterateJumpCrouchInput=true\nToggleUpDownMinTime=1\nToggleUpDownMaxTime=2\n\
                 UpDownSwapPauseMinTime=0.5\nUpDownSwapPauseMaxTime=0.5";
    let files = convert("", &with(&with(PROFILES, "Body", body), "Dodge", swing));
    let expected = [
        ("FlyUpDeceleration", float(2000.0)),
        ("FlyDownDeceleration", float(2000.0)),
        ("FlyPauseSwap", flag(true)),
    ];
    files.assert_records("Box - A.bot", &expected);
}

/// Returns a level brush of a map whose middle is so many centimetres above 0.
fn plate(height: i32) -> String {
    format!(
        r#"{{"type":"brush","name":"Default","mesh":"Cube","location":"1000.0, 0.0, {height}.0",
        "rotation":"0.0, 0.0, 0.0","scale":"30.0, 30.0, 1.0"}}"#
    )
}

/// A flying bot turns around where it can still slow down before a floor or a ceiling. If its full speed
/// does not fit between them, it is slower, also if walls at its sides do not turn it around.
#[test]
fn flights_turn_around_in_time() {
    let body = "MainBBType=Spheroid\nMainBBHeight=110\nIsFlyer=true\nFlightVelocityUp=400\nFlightVelocityDown=400\n\
                FlightAccelUp=800\nFlightAccelDown=800\nGravity=0\nUseAerialVerticalFriction=true\n\
                AerialVerticalTurningFriction=0\nAerialVerticalBreakingFriction=0";
    let sections = with(PROFILES, "Body", body);
    let points = [spawn_point(1, 0, 0), spawn_point(2, 1000, 0)];
    let full = (400.0, 100.0 + 40.0, false);
    let slower = (187.246, 21.913 + 18.725, true);
    for (plates, turns, (speed, range, is_slower)) in [
        (vec![], "", full),
        (vec![-50], "", full),
        (vec![-50, 1160], "", full),
        (vec![-50, 260], "", slower),
        (vec![-50, 260], "\nBlockedMovementPercent=0", slower),
    ] {
        let dodge = format!("AlterateJumpCrouchInput=true{turns}");
        let sections = with(&sections, "Dodge", &dodge);
        let objects = points
            .iter()
            .cloned()
            .chain(plates.iter().map(|it| plate(*it)));
        let objects = objects.collect::<Vec<_>>().join(",");
        let files = convert_text(&place_text(&sections, &objects));
        let records = &files.part("Box - A.bot").records;
        let found = |name: &str| {
            let record = records.iter().find(|it| it.name.to_string() == name);
            match record.map(|record| &record.value) {
                Some(Value::Float(number)) => *number,
                other => panic!("{name} is {other:?}"),
            }
        };
        for (name, expected) in [
            ("FlyUpSpeed", speed),
            ("FlyDownSpeed", speed),
            ("Up Wall Detection Range", range),
            ("Down Wall Detection Range", range),
            ("GameVersion", 1.9),
        ] {
            let found = found(name);
            assert!(
                (found - expected).abs() < 0.01,
                "{plates:?} {name}: {found}"
            );
        }
        let report = files.report.to_string();
        assert_eq!(
            report.contains("up and down more slowly"),
            is_slower,
            "{plates:?}"
        );
    }
}

/// Every bot takes new directions in the air, and one that flies with `FlightObeysPitch` has all of its acceleration
/// there, and its highest speed on top of that in each second. Reading the new files gives bots that move the same way. One that floats with all of
/// its acceleration is the same as one that flies at one height.
#[test]
fn movement_in_the_air_is_converted() {
    for (body, dodge, control, flies) in [
        ("", "", 0.25, false),
        ("IsFlyer=true\nAirControl=0.5", "", 0.5, false),
        ("AirControl=0.5", "JumpFrequency=0.5", 0.5, false),
        ("HasJetpack=true", "JumpFrequency=0.5", 0.25, false),
        ("Gravity=0", "", 0.25, false),
        ("Gravity=0\nAirControl=1", "", 1.0, true),
        ("IsFlyer=true\nAirControl=1", "", 1.0, true),
        ("IsFlyer=true\nFlightObeysPitch=true", "", 1.0, true),
    ] {
        let own = if body.contains("Pitch") { 2500 } else { 3000 };
        let body = format!("Acceleration={own}\n{body}");
        let sections = with(&with(PROFILES, "Body", &body), "Dodge", dodge);
        let expected = [
            ("ForceMaxAirAcceleration?", flag(true)),
            ("AirControl", float(control)),
            ("MovementAcceleration", float(3000.0)),
        ];
        convert("", &sections).assert_records("Box - A.bot", &expected);
        let text = format!("{TOP}{sections}[Map Data]\nreflex map version 8");
        let found = read_back(&text).bots.value.kinds.remove(0).profile;
        let movement = found.expect("the bot is there").value.character.movement;
        let numbers = [movement.air_control, movement.acceleration];
        assert_eq!(numbers, [f64::from(control), 3000.0], "{body}");
        assert_eq!(movement.flight.is_some(), flies, "{body}");
        assert!(!movement.keeps_direction, "{body}");
    }
}

/// A bot decides after each interval whether its jetpack is on, so it starts by
/// this chance, and stops by the opposite one. Its fuel and its delay are lost. Its jumps off the ground
/// are tries of their own, as without a jetpack: one stands for 3 decisions, and works if the key was up
/// before.
#[test]
fn jetpacks_are_converted() {
    let body = "HasJetpack=true\nJetpackThrust=5000\nJetpackMaxZVelocity=350\nGravity=2\n\
                JetpackActivationDelay=0.2\nJetpackFullFuelTime=5\nAirControl=0.25\n\
                JetpackAirControlWithThrust=1\nJumpVelocityMin=800\nJumpVelocityMax=800";
    let jetpack = with(PROFILES, "Body", body);
    let files = convert("", &with(&jetpack, "Dodge", "JumpFrequency=0.8"));
    let expected = [
        ("Fly System", text("JETPACK")),
        ("GravityScale", pull(2.0)),
        ("JetpackActivationIntervalMin", float(0.3)),
        ("JetpackForceDurationMax", float(0.6)),
        ("JetpackActivationChance", float(0.8)),
        ("JetpackDeactivationChance", float(0.2)),
        ("JetpackTimeToFullForce", float(0.0)),
        ("JetpackOverrideAirControl", flag(true)),
        ("JetpackAirControl", float(1.0)),
        ("JetpackForceMin", float(5000.0)),
        ("JetpackForceMax", float(5000.0)),
        ("JetpackMaxSpeed", float(350.0)),
        ("JumpVelocity", float(800.0)),
    ];
    files.assert_records("Box - A.bot", &expected);
    let expected = [
        ("CanJump?", flag(true)),
        ("JumpTimer", float(1.35)),
        ("JumpChance", float(0.48)),
        ("JumpMaxCount", Value::Int(1)),
    ];
    files.assert_records("Box - Dodge.lmp", &expected);
    for reason in ["without a delay", "never ends", "come at different times"] {
        files.assert_section("[Character Profile] Body", Outcome::Approximated, reason);
    }
    let exact = "JetpackActivationDelay=0.01\nJetpackFullFuelTime=999\n\
                 JumpVelocityMin=0\nJumpVelocityMax=0\nMainBBType=Cuboid";
    let exact = with(PROFILES, "Body", &format!("HasJetpack=true\n{exact}"));
    let files = convert("", &with(&exact, "Dodge", "JumpFrequency=0.8"));
    files.assert_section("[Character Profile] Body", Outcome::Converted, "");
    let files = convert("", &jetpack);
    files.assert_records("Box - A.bot", &[("Fly System", text("DISABLED"))]);
}

/// A bot only gets a jetpack that can lift it. One without fuel does nothing in KovaaKs, unless some
/// comes back in the air. One that is never off would keep the bot from jumping in Aimbeast, so it has to be stronger
/// than gravity, which is 600 here. In both cases the bot still jumps.
#[test]
fn useless_jetpacks_are_left_out() {
    for (jetpack, is_kept, is_reported) in [
        ("JetpackThrust=400\nJetpackFullFuelTime=0", false, false),
        ("JetpackThrust=400\nJetpackFullFuelTime=0.02", false, false),
        ("JetpackThrust=400\nJetpackFullFuelTime=99", false, true),
        ("JetpackThrust=599\nJetpackFullFuelTime=99", false, true),
        ("JetpackThrust=601\nJetpackFullFuelTime=99", true, false),
        ("JetpackThrust=601", true, false),
        (
            "JetpackThrust=601\nJetpackFullFuelTime=0\nJetpackFuelRegensInAir=true",
            true,
            false,
        ),
    ] {
        let body = format!(
            "HasJetpack=true\nGravity=0.75\nJumpVelocity=1100\nCanPogoJump=true\n{jetpack}"
        );
        let sections = with(PROFILES, "Dodge", "JumpFrequency=1");
        let files = convert("", &with(&sections, "Body", &body));
        let system = if is_kept { "JETPACK" } else { "DISABLED" };
        files.assert_records("Box - A.bot", &[("Fly System", text(system))]);
        let expected = [("CanJump?", flag(true)), ("JumpChance", float(1.0))];
        files.assert_records("Box - Dodge.lmp", &expected);
        let found = reasons(&files, "[Character Profile] Body");
        assert_eq!(
            found.contains("too weak"),
            is_reported,
            "{jetpack}: {found}"
        );
    }
}

/// The jetpack of a bot that nothing kills is on for as long as its fuel lasts in the game, which 150 runs of 0x14106c440 (3.9.16) with 480
/// frames per second give. Other bots die before that matters.
#[test]
fn fuel_limits_jetpacks() {
    let body = "HasJetpack=true\nJetpackFuelIncPerSec=1";
    let in_air = "JetpackFuelRegensInAir=true\nJetpackFullFuelTime=5";
    let much = "JetpackFuelRegensInAir=true\nJetpackFullFuelTime=10";
    let on_ground = "JetpackFuelRegensInAir=false\nJetpackFullFuelTime=5";
    for (lives, fuel, chance) in [
        (true, in_air, 0.387),
        (false, in_air, 0.65),
        (true, much, 0.48),
        (true, on_ground, 0.65),
    ] {
        let top = format!("InvincibleBots={lives}\nTimelimit=60");
        let body = with(PROFILES, "Body", &format!("{body}\n{fuel}"));
        let files = convert(&top, &with(&body, "Dodge", "JumpFrequency=0.65"));
        files.assert_near("Box - A.bot", "JetpackActivationChance", chance, 0.01);
        let reasons = reasons(&files, "[Character Profile] Body");
        assert_eq!(
            reasons.contains("on less often"),
            chance < 0.65,
            "{reasons}"
        );
    }
}

/// Several movement profiles keep their weights and their order.
#[test]
fn movement_profiles_are_swapped() {
    let settings = "DodgeProfileNames=Dodge;Other;Never\nDodgeProfileWeights=1;3;0\n\
                    DodgeProfileMinChangeTime=2\nDodgeProfileMaxChangeTime=4";
    let bot = PROFILES.replace("DodgeProfileNames=Dodge", settings);
    let other = "[Dodge Profile]\nName=Other\nMinTargetDistance=100\n";
    let files = convert("", &format!("{bot}{other}"));
    let expected = [
        ("MovementProfilesCount", float(2.0)),
        ("MovementProfile01", text("Box - Dodge")),
        ("MovementProfile02", text("Box - Other")),
        ("MovementProfileWeight01", float(1.0)),
        ("MovementProfileWeight02", float(3.0)),
        ("SwapMovementProfiles?", flag(true)),
        ("CycleMovementProfiles?", flag(false)),
        ("RandomizeProfileOnSpawn?", flag(true)),
        ("SwapProfileTimeMin", float(2.0)),
        ("SwapProfileTimeMax", float(4.0)),
        ("DistanceFromPlayerMin", float(100.0)),
        ("FinishDodgeBeforeSwap?", flag(true)),
    ];
    files.assert_records("Box - A.bot", &expected);
    let reason = "are the same for all its movement profiles";
    files.assert_section("[Bot Profile] A", Outcome::Approximated, reason);
    let turning = format!("{other}InitialLeftRightStrafeResetBehavior=EverySpawn\n");
    let files = convert("", &format!("{bot}{turning}"));
    files.assert_records("Box - A.bot", &[("FinishDodgeBeforeSwap?", flag(true))]);
    let other_reset = turning.replace("EverySpawn", "SwapDodgeProfile");
    let files = convert("", &format!("{bot}{other_reset}"));
    files.assert_records("Box - A.bot", &[("FinishDodgeBeforeSwap?", flag(true))]);
    assert!(
        !files.report.to_string().contains("not known"),
        "{}",
        files.report
    );
    let in_order = with(&bot, "A", "RandomizeDodgeProfiles=false");
    let files = convert("", &format!("{in_order}{other}"));
    let expected = [
        ("CycleMovementProfiles?", flag(true)),
        ("RandomizeProfileOnSpawn?", flag(false)),
    ];
    files.assert_records("Box - A.bot", &expected);
}

/// Builds the profiles of a bot that takes two movement profiles by the weights 1 and 3, for 1 to
/// 3 seconds each, after adding settings to both. The second one keeps a distance.
fn two_movement_profiles([first, second]: [&str; 2]) -> String {
    let settings = "DodgeProfileNames=Dodge;Other\nDodgeProfileWeights=1;3\n\
                    DodgeProfileMinChangeTime=1\nDodgeProfileMaxChangeTime=3";
    let bot = PROFILES.replace("DodgeProfileNames=Dodge", settings);
    let bot = with(&bot, "Dodge", first);
    format!("{bot}[Dodge Profile]\nName=Other\nMinTargetDistance=100\n{second}\n")
}

/// A movement profile that has its own longest time lasts as long as it says, and any other one
/// as long as the bot says. Reading the new files gives the same times.
#[test]
fn movement_profiles_keep_their_own_times() {
    let own = "MinProfileChangeTime=5\nMaxProfileChangeTime=4";
    let sections = two_movement_profiles([own, "MinProfileChangeTime=7"]);
    let files = convert("", &sections);
    let expected = [
        ("MovementProfile01OverrideSwapTime", flag(true)),
        ("MovementProfile01SwapTimeMin", float(4.0)),
        ("MovementProfile01SwapTimeMax", float(5.0)),
        ("SwapProfileTimeMin", float(1.0)),
        ("SwapProfileTimeMax", float(3.0)),
    ];
    files.assert_records("Box - A.bot", &expected);
    let text = format!("{TOP}{sections}[Map Data]\nreflex map version 8");
    let found = read_back(&text).bots.value.kinds.remove(0).profile;
    let bot = found.expect("the bot is there").value;
    let times: Vec<_> = bot.patterns.iter().map(|it| it.value.time).collect();
    assert_eq!(times, [Some(Range::new(4.0, 5.0)), None]);
    assert_eq!(bot.pattern_time, Range::new(1.0, 3.0));
}

/// Movement profiles that each come once before any comes again come equally often, except for one without a weight.
#[test]
fn profiles_without_repeats_come_equally_often() {
    let sections = with(
        &two_movement_profiles(["", ""]),
        "A",
        "RepeatDodgeProfileEntries=false",
    );
    let files = convert("", &sections);
    let equal = [
        ("CycleMovementProfiles?", flag(false)),
        ("MovementProfileWeight01", float(1.0)),
        ("MovementProfileWeight02", float(1.0)),
    ];
    files.assert_records("Box - A.bot", &equal);
    let found = reasons(&files, "[Dodge Profile] Other");
    assert!(
        found.contains("may come again before all others came"),
        "{found}"
    );
    let files = convert("", &sections.replace("Weights=1;3", "Weights=1;0"));
    files.assert_records("Box - A.bot", &[("MovementProfilesCount", float(1.0))]);
}

/// The own time of a movement profile is no loss, whether it is the only one or not. The cooldown of
/// the only one is none either.
#[test]
fn own_times_are_not_lost() {
    let section = "[Dodge Profile] Dodge";
    let own = "MinProfileChangeTime=4\nMaxProfileChangeTime=5";
    let usual = reasons(&convert("", PROFILES), section);
    assert_eq!(reasons(&convert_with("Dodge", own), section), usual);
    let several = convert("", &two_movement_profiles([own, ""]));
    assert_eq!(reasons(&several, section), usual);
    assert_eq!(
        reasons(&convert_with("Dodge", "CooldownTime=10"), section),
        usual
    );
}

/// A movement profile with a cooldown comes less often if the bot draws it again and again. If both of two have one, the first
/// comes again and again, as in KovaaKs. A file that does not say whether movements repeat lets them.
#[test]
fn cooldowns_decide_how_often_profiles_come() {
    let repeats = "RepeatDodgeProfileEntries=true";
    let several =
        |cooldowns: [&str; 2], bot| convert("", &with(&two_movement_profiles(cooldowns), "A", bot));
    let both = ["CooldownTime=4", "CooldownTime=4"];
    let first = [("CycleMovementProfiles?", flag(false))];
    several(both, "NoDodging=false").assert_records("Box - A.bot", &first);
    several(both, repeats).assert_records("Box - A.bot", &first);
    let ordered = several(both, "RandomizeDodgeProfiles=false");
    ordered.assert_records("Box - A.bot", &[("CycleMovementProfiles?", flag(true))]);
    let rare = several(["", "CooldownTime=2"], repeats);
    rare.assert_records("Box - A.bot", &[("CycleMovementProfiles?", flag(false))]);
    let once = several(["", "CooldownTime=2"], "RepeatDodgeProfileEntries=false");
    let usual = ("MovementProfileWeight02", float(1.0));
    once.assert_records("Box - A.bot", &[usual]);
    for (files, has_reason) in [(&ordered, false), (&rare, true), (&once, false)] {
        let found = reasons(files, "[Dodge Profile] Other");
        assert_eq!(found.contains("cooldown"), has_reason, "{found}");
    }
}

/// A movement profile counts by the time that a bot spends with it: by its weight, and by how
/// long it lasts. So the rarer one decides what both share if it lasts long enough.
#[test]
fn movement_profiles_count_by_their_time() {
    for (time, speed, keeps_distance) in
        [(2.0, 625.0, true), (4.0, 700.0, true), (18.0, 875.0, false)]
    {
        let own = format!("MinProfileChangeTime={time}\nMaxProfileChangeTime={time}");
        let sections = two_movement_profiles([&own, "ToggleForwardBack=true"]);
        let files = convert("", &with(&sections, "Body", "StrafeSpeedMult=2"));
        let bot = files.part("Box - A.bot");
        let is_kept = |key: &str| key == "KeepDistanceFromPlayer?";
        let mut records = bot.records.iter();
        let found = records.any(|it| is_kept(&it.name.to_string()) && it.value == flag(true));
        assert_eq!(found, keeps_distance, "{time}");
        files.assert_records("Box - A.bot", &[("MovementSpeed", float(speed))]);
    }
}

/// Only the ten most common movement profiles have a place.
#[test]
fn rare_movement_profiles_are_left_out() {
    let names: Vec<_> = (1..=11).map(|it| format!("D{it}")).collect();
    let names = names.join(";");
    let settings = format!("DodgeProfileNames={names}\nDodgeProfileWeights=2;1;2");
    let mut sections = PROFILES.replace("DodgeProfileNames=Dodge", &settings);
    for number in 1..=11 {
        sections += &format!("[Dodge Profile]\nName=D{number}\nMinLRTimeChange=0.{number}\n");
    }
    let files = convert("", &sections);
    let expected = [
        ("MovementProfilesCount", float(10.0)),
        ("MovementProfile01", text("Box - D1")),
        ("MovementProfile10", text("Box - D10")),
    ];
    files.assert_records("Box - A.bot", &expected);
    let reason = "at most 10 movement profiles";
    files.assert_section("[Dodge Profile] D11", Outcome::NotConverted, reason);
}

/// The lists of several slots become one order if none has any chance. One that ends before the others begins anew (0x14102ad60). The game draws a bot by chance unless
/// its file says otherwise (`Randomized`).
#[test]
fn rotations_of_several_slots_are_converted() {
    let rotation = |name: &str, bots: &str, more: &str| {
        format!("[Bot Rotation Profile]\nName={name}\nProfileNames={bots}\n{more}\n")
    };
    let other = "[Bot Profile]\nName=B\nCharacterProfile=Body\n";
    for (second, more, order) in [
        (
            "B;A",
            "",
            Some(vec!["Box - A", "Box - B", "Box - A", "Box - A"]),
        ),
        (
            "B;A;A",
            "",
            Some(
                [["Box - A", "Box - B"], ["Box - A"; 2], ["Box - A"; 2]]
                    .concat()
                    .repeat(2),
            ),
        ),
        ("B;A", "Randomized=true", None),
    ] {
        let lists = rotation("One", "A;A", "") + &rotation("Two", second, more);
        let files = convert(
            "AddedBots=One.rot;Two.rot",
            &format!("{PROFILES}{other}{lists}"),
        );
        let in_turn = ("SpawnInOrderBots?", flag(order.is_some()));
        files.assert_records("", &[in_turn, ("BotNumber", Value::Int(2))]);
        if let Some(order) = order {
            files.assert_records("", &[("Bots", texts(&order))]);
            let report = files.report.to_string();
            assert!(
                report.contains("follow each other in one order"),
                "{report}"
            );
        }
    }
}

/// Returns to which numbers each teleporter of a map leads, for those with several ways out.
#[track_caller]
fn ways_out(map: &SaveObject) -> Vec<Vec<i32>> {
    let mut records = map.records.iter();
    let record = records.find(|record| record.name.to_string() == "Teleporters");
    let Value::Structs(portals) = &record.expect("the map has teleporters").value else {
        panic!("the teleporters are no structs");
    };
    let ways = |tags: &Vec<Tag>| {
        let mut tags = tags.iter();
        let found = tags.find(|tag| tag.name.to_string().starts_with("OutIDs"));
        match found.map(|tag| &tag.value) {
            Some(TagValue::Opaque { body, .. }) => {
                let (numbers, _) = body[4..].as_chunks::<4>();
                numbers
                    .iter()
                    .map(|number| i32::from_le_bytes(*number))
                    .collect()
            }
            other => panic!("{other:?} is no list"),
        }
    };
    let all = portals.elements.iter().map(ways);
    all.filter(|ways: &Vec<i32>| ways.len() > 1).collect()
}

/// Two places with still balls each go through their own list, which is as long as in the source, also if it repeats a part of itself or if the lists end at different times
/// (0x14102ad60).
#[test]
fn places_keep_their_own_lists() {
    let ball = |name: &str| {
        format!(
            "[Bot Profile]\nName={name}\nCharacterProfile={name}\n[Character Profile]\nName={name}\nMaxSpeed=0\nGravity=0\n\
             MainBBType=Spheroid\nMinRespawnDelay=0.25\nMaxRespawnDelay=0.25\n"
        )
    };
    let place = |(name, side): (&str, i32)| {
        format!(
            r#"{{"type":"gameObject","name":"SpawnPoint","location":"3000.0, {side}.0, 400.0",
            "rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0",
            "properties":[{{"name":"TeamMask","value":2}},{{"name":"PermittedCharacterProfiles","value":"{name}"}}]}}"#
        )
    };
    let lists = [
        ["One", "Two", "One", "Two", "One"].as_slice(),
        ["Three", "Four", "Three"].as_slice(),
    ];
    let rotation = |(name, bots): (&str, &[&str])| {
        format!(
            "[Bot Rotation Profile]\nName={name}\nProfileNames={}\n",
            bots.join(";")
        )
    };
    let rotations: String = ["Left", "Right"]
        .into_iter()
        .zip(lists)
        .map(rotation)
        .collect();
    let sides = [
        ("One", -500),
        ("Two", -1500),
        ("Three", 500),
        ("Four", 1500),
    ];
    let sections = with(PROFILES, "Me", "MaxSpeed=0")
        + &sides.map(|(name, _)| ball(name)).concat()
        + &rotations;
    let points: Vec<_> = [spawn_point(1, 0, 100)]
        .into_iter()
        .chain(sides.map(place))
        .collect();
    let text = place_text(&sections, &points.join(","))
        .replace("AddedBots=A.bot", "AddedBots=Left.rot;Right.rot");
    let files = convert_text(&text.replace("BotTeams=2", "BotTeams=2;2"));
    files.assert_records(
        "",
        &[
            ("BotNumber", Value::Int(2)),
            ("SpawnOverlapProtectionTime", float(0.25)),
        ],
    );
    let ways = ways_out(files.part("Box - Box.map"));
    assert_eq!(ways.len(), lists.len(), "{ways:?}");
    for (found, list) in ways.iter().zip(lists) {
        let is_same =
            |one: usize, other: usize| (found[one] == found[other]) == (list[one] == list[other]);
        assert_eq!(found.len(), list.len(), "{}", files.report);
        assert!(
            (0..list.len()).all(|one| (0..list.len()).all(|other| is_same(one, other))),
            "{found:?}"
        );
    }
    assert!(
        files
            .report
            .to_string()
            .contains("Each place has its own list of targets")
    );
}

/// Bots that take turns stay in order if the weights do not matter.
#[test]
fn rotations_are_converted() {
    let rotation = "[Bot Rotation Profile]\nName=Turns\nProfileNames=A;B;A\n";
    let sections = format!("{PROFILES}[Bot Profile]\nName=B\nCharacterProfile=Body\n{rotation}");
    let files = convert("AddedBots=Turns.rot", &sections);
    let expected = [
        ("Bots", texts(&["Box - A", "Box - B", "Box - A"])),
        ("SpawnInOrderBots?", flag(true)),
        ("BotNumber", Value::Int(1)),
        ("BotsGroups", Value::Ints(vec![1; 3])),
    ];
    files.assert_records("", &expected);
    assert_eq!(files.names().len(), 6);
    let random = with(&sections, "Turns", "Randomized=true\nProfileWeights=1;3;0");
    let files = convert("AddedBots=Turns.rot;A.bot", &random);
    let expected = [
        ("Bots", texts(&["Box - A", "Box - B"])),
        ("BotsWeight", Value::Floats(vec![1.25, 0.75])),
        ("SpawnInOrderBots?", flag(false)),
        ("BotNumber", Value::Int(2)),
    ];
    files.assert_records("", &expected);
    let reason = "the number of each bot varies";
    files.assert_section(
        "[Bot Rotation Profile] Turns",
        Outcome::Approximated,
        reason,
    );
    let same = convert("AddedBots=Turns.rot;Turns.rot", &random);
    assert!(!same.report.to_string().contains(reason));
    for (change, in_turn, in_rounds) in [
        ("Randomized=true\nAllowRepeatEntries=false", false, true),
        ("Randomized=true\nAllowRepeatEntries=true", false, false),
        ("AllowRepeatEntries=false", true, false),
        ("ProfileWeights=1;3;1", true, false),
        ("ProfileWeights=1;0;1", true, false),
        (
            "Randomized=true\nAllowRepeatEntries=false\nProfileWeights=1;0;1",
            false,
            false,
        ),
    ] {
        let files = convert("AddedBots=Turns.rot", &with(&sections, "Turns", change));
        let expected = [
            ("SpawnInOrderBots?", flag(in_turn)),
            ("CycleBotProfiles?", flag(in_rounds)),
        ];
        files.assert_records("", &expected);
        let is_whole = in_turn || in_rounds;
        let names: &[&str] = &["Box - A", "Box - B", "Box - A"];
        let names = if is_whole { names } else { &names[..1] };
        if is_whole || change.contains("1;0;1") {
            files.assert_records("", &[("Bots", texts(names))]);
        }
    }
    let files = convert("AddedBots=Turns.rot;A.bot", &sections);
    files.assert_records("", &[("SpawnInOrderBots?", flag(false))]);
    files.assert_section(
        "[Bot Rotation Profile] Turns",
        Outcome::Approximated,
        "not in turn",
    );
}

/// A rotation at random without repeats brings each entry once before any of them comes back, whatever its
/// weight is (`FUN_14102ad60` of KovaaKs 3.9.16). Aimbeast has one such round for all places.
#[test]
fn rounds_of_a_rotation() {
    let change = "Randomized=true\nAllowRepeatEntries=false\nProfileWeights=0.3;1;1";
    let rotation = "[Bot Rotation Profile]\nName=Turns\nProfileNames=A;B;A\n";
    let sections =
        PROFILES.to_owned() + "[Bot Profile]\nName=B\nCharacterProfile=Body\n" + rotation;
    let sections = with(&sections, "Turns", change);
    for (slots, is_shared) in [
        ("AddedBots=Turns.rot", false),
        ("AddedBots=Turns.rot;turns.rot", true),
    ] {
        let files = convert(slots, &sections);
        let expected = [
            ("CycleBotProfiles?", flag(true)),
            ("OnBotCycleFinished", Value::Str("RESET CYCLE".into())),
        ];
        files.assert_records("", &expected);
        let report = files.report.to_string();
        assert!(report.contains("ignores the weights"), "{report}");
        assert_eq!(
            report.contains("for all places together"),
            is_shared,
            "{report}"
        );
    }
    let mixed = convert("AddedBots=Turns.rot;B.bot", &sections);
    mixed.assert_records("", &[("CycleBotProfiles?", flag(false))]);
    let reasons = reasons(&mixed, "[Bot Rotation Profile] Turns");
    assert!(reasons.contains("twice in a row here"), "{reasons}");
}

/// Bots of one spawn group come back together once all of them are dead, which only works for all
/// bots of a scenario. A spawn group whose bots are never there at the same time does nothing.
#[test]
fn spawn_groups_come_back_together() {
    let both = "AddedBots=A.bot;B.bot";
    let turns = "AddedBots=Turns.rot";
    let rotation = "[Bot Rotation Profile]\nName=Turns\nProfileNames=A;B\nRandomized=false\n";
    for (slots, groups, together, waits) in [
        (both, [1, 1], true, false),
        ("AddedBots=A.bot;A.bot;B.bot", [1, 2], false, true),
        ("AddedBots=Turns.rot;Turns.rot", [1, 1], true, false),
        (both, [1, 2], false, false),
        (both, [0, 0], false, false),
        (both, [0, 1], false, false),
        (turns, [1, 1], false, false),
    ] {
        let [first, second] = groups.map(|group| format!("SpawnGroup={group}"));
        let bot = format!("[Bot Profile]\nName=B\n{second}\nCharacterProfile=Body\n{rotation}");
        let sections = with(PROFILES, "A", &first) + &bot;
        let files = convert(slots, &sections);
        let system = if together { "INSTANT" } else { "NORMAL" };
        files.assert_records(
            "",
            &[
                ("SpawningSystem", text(system)),
                ("Enable Spawn Bots Threshold?", Value::Bool(together)),
                ("Spawn Bots Threshold", float(0.0)),
            ],
        );
        let is_lost = reasons(&files, "[Bot Profile] A").contains("spawn group");
        assert_eq!(is_lost, waits, "{slots} {groups:?}");
    }
}

/// Bots that are no targets are left out with their slots, unless there are no others. These are
/// in the player's team in all of their slots, or they give no points and cannot be hurt. It does
/// not matter whether other bots choose them as their target. If nobody can die, the list has an entry for each slot
/// (docs/porting-followup.md, C-115).
#[test]
fn helpers_are_left_out() {
    let mates = "PlayerTeam=1\nBotTeams=2;1;1;2";
    let slots = "AddedBots=A.bot;B.bot;B.bot;A.bot";
    for (settings, profile, scores, is_helper) in [
        ("", "", true, false),
        ("", "Untargetable=true", true, false),
        ("InvincibleBots=true", "Untargetable=true", true, false),
        ("", "DisableScoring=true", false, false),
        ("InvincibleBots=true", "DisableScoring=true", false, true),
        (mates, "", false, true),
        ("PlayerTeam=1\nBotTeams=2;1;3;2", "", true, false),
        ("PlayerTeam=1\nBotTeams=2;1", "", true, false),
        ("PlayerTeam=0\nBotTeams=2;0;0;2", "", true, false),
    ] {
        let bot = format!("[Bot Profile]\nName=B\n{profile}\nCharacterProfile=Body\n");
        let sections = walking(&format!("{PROFILES}{bot}"));
        let files = convert(&format!("{settings}\n{slots}"), &sections);
        let found = reasons(&files, "[Bot Profile] B").contains("this helper is left out");
        assert_eq!(found, is_helper, "{settings} {profile}");
        let is_final = settings == "InvincibleBots=true";
        let mut names = if is_final {
            vec!["Box - A", "Box - B", "Box - B", "Box - A"]
        } else {
            vec!["Box - A", "Box - B"]
        };
        names.retain(|name| !is_helper || *name == "Box - A");
        let count = if is_helper { 2 } else { 4 };
        files.assert_records(
            "",
            &[("Bots", texts(&names)), ("BotNumber", Value::Int(count))],
        );
        let only = settings.replace("2;1;1;2", "1");
        let files = convert(&format!("{only}\nAddedBots=B.bot"), &sections);
        files.assert_records("", &[("Bots", texts(&["Box - B"]))]);
        let factor = [("KillScoreMultiplier", float(f32::from(scores)))];
        files.assert_records("Box - B.bot", &factor);
    }
}

/// Builds a bot that is a helper or a target, and that pushes others with a melee ability, which does no damage by itself. Its
/// body has a radius of 10 cm.
fn pusher(name: &str, is_helper: bool, ability: &str) -> String {
    format!(
        "[Bot Profile]\nName={name}\nDisableScoring={is_helper}\nAbilityUseTimer=0.01\n\
         CharacterProfile={name} Body\n\
         [Character Profile]\nName={name} Body\nMainBBRadius=10\nInvincibleBots={is_helper}\n\
         AbilityProfileNames=;{name} Knock.abilmelee;;\n\
         [Melee Ability Profile]\nName={name} Knock\nHurtboxRadius=100\nHurtboxDamage=0\n{ability}\n"
    )
}

/// No bot pushes the others anymore, whether it is a helper that is left out or a
/// bot that is kept. So the others fall if gravity pulls them down and nothing else
/// than a push up or down keeps them in the air. Those that fly are at other heights, and a push to the side is
/// lost for all that move.
#[test]
fn lost_pushes_are_reported() {
    let [down, aside] = ["FlatKnockbackVertical=-40", "FlatKnockbackHorizontal=760"];
    let random = "FlatKnockbackHorizontalMin=-50\nFlatKnockbackHorizontal=50";
    let both = format!("{down}\n{aside}");
    let knock = "B Knock.abilmelee";
    let cases = [
        (knock, down, "", [true, false, false]),
        (knock, aside, "", [false, false, true]),
        (knock, random, "", [false, false, true]),
        (knock, &both, "", [true, false, true]),
        (knock, "FlatKnockbackVertical=0", "", [false; 3]),
        ("B Knock.abilmov", &both, "", [false; 3]),
        ("Other.abilmelee", &both, "", [false; 3]),
        (knock, &both, "Gravity=0", [false, false, true]),
        (knock, &both, "IsFlyer=true", [false, true, true]),
        (knock, aside, "IsFlyer=true", [false, false, true]),
        (knock, &both, "MaxSpeed=0", [true, false, false]),
    ];
    for (is_helper, (file, push, body, is_lost)) in [true, false]
        .into_iter()
        .flat_map(|is_helper| cases.map(|case| (is_helper, case)))
    {
        let target = PROFILES.replace("MaxSpeed=500", &format!("MaxSpeed=500\n{body}"));
        let pusher = pusher("B", is_helper, push).replace(knock, file);
        let files = convert("AddedBots=A.bot;B.bot", &format!("{target}{pusher}"));
        let reasons = reasons(&files, "[Bot Profile] B");
        let found = [
            "some of them do not stay at their height",
            "they are at other heights",
            "to the side",
        ];
        let found = found.map(|reason| reasons.contains(reason));
        let case = format!("{is_helper}, {file}, {push}, {body}: {reasons}");
        assert_eq!(found, is_lost, "{case}");
    }
}

/// Timers of an ability that can be used again at every second try.
const TIMERS: &str =
    "AIReuseTimer=0.01\nDelayAfterUse=0.01\nAbilityDuration=0.01\nChargeTimer=0.01";

/// A bot with a jetpack that gives it 500 cm/s more in a second.
fn jetpack_target() -> String {
    let body = "HasJetpack=true\nJetpackThrust=500\nGravity=0.3675";
    with(&with(PROFILES, "Body", body), "Dodge", "JumpFrequency=0.3")
}

/// Builds an ability whose pushes upwards are all the same.
fn lift(speed: f64) -> String {
    format!("{TIMERS}\nFlatKnockbackVerticalMin={speed}\nFlatKnockbackVertical={speed}")
}

/// Returns a block that is 20 m long and wide and 1 m high, with its lowest side at this
/// height.
fn slab(height: i32) -> String {
    format!(
        r#"{{"type":"brush","name":"Clip","mesh":"Cube","rotation":"0.0, 0.0, 0.0",
        "location":"-1000.0, -1000.0, {height}.0","scale":"20.0, 20.0, 1.0"}}"#
    )
}

/// Returns a scenario with a target that appears 500 cm above 0, and with bots that push
/// it from these heights, in a map with blocks at some other heights. The number of each team is a power
/// of 2, because KovaaKs takes it as the mask of its spawn points (docs C-082).
fn pushed_text(target: &str, pushers: &[(i32, String)], slabs: &[i32]) -> String {
    let point = |team, height| spawn_point(team, 500, height - BODY_HEIGHT);
    let mut objects: Vec<_> = slabs.iter().copied().map(slab).collect();
    objects.extend([point(1, 100), point(2, 500)]);
    let mut sections = target.to_owned();
    let [mut bots, mut teams] = ["AddedBots=A.bot", "BotTeams=2"].map(str::to_owned);
    for (number, (height, ability)) in (3..).zip(pushers) {
        let team = 1 << (number - 1);
        bots += &format!(";P{number}.bot");
        teams += &format!(";{team}");
        objects.push(point(team, *height));
        sections += &pusher(&format!("P{number}"), true, ability);
    }
    let text = place_text(&sections, &objects.join(","));
    let text = text.replace("AddedBots=A.bot", &bots);
    text.replace("BotTeams=2", &teams)
}

/// Asserts how close to the floor the jetpack of the target starts by itself, and how
/// close to the ceiling it stops.
#[track_caller]
fn assert_clearances(files: &Files, expected: [f64; 2], case: &str) {
    let bot = files.part("Box - A.bot");
    let names = ["JetpackMinFloorClearance", "JetpackMinCeilingClearance"];
    let found = names.map(|name| {
        let mut records = bot.records.iter();
        let record = records.find(|record| record.name.to_string() == name);
        match record.expect("the record is there").value {
            Value::Float(number) => f64::from(number),
            _ => panic!("{name} is no number"),
        }
    });
    assert!(
        found.iter().all(|number| number.is_sign_positive()),
        "{case}: {found:?}"
    );
    let is_near = found
        .iter()
        .zip(expected)
        .all(|(a, b)| (a - b).abs() < 0.01);
    assert!(is_near, "{case}: {found:?} instead of {expected:?}");
}

/// Converts a target that others push away from the floor at 0 and the ceiling at 1000, with and
/// without a search, and returns the names of the records that differ.
fn tuned_names(target: &str, pushers: &[(i32, String)], effort: Effort) -> Vec<String> {
    let text = pushed_text(target, pushers, &[-100, 1000]);
    let [plain, tuned] = [Effort::Quick, effort].map(|effort| {
        let files = convert_text_with(&text, effort);
        let records = files.part("Box - A.bot").records.iter();
        let records = records.map(|it| (it.name.to_string(), format!("{:?}", it.value)));
        records.collect::<Vec<_>>()
    });
    let names = tuned.into_iter().filter(|record| !plain.contains(record));
    names.map(|(name, _)| name).collect()
}

/// Tells whether a record decides how a bot falls.
fn is_fall(name: &str) -> bool {
    name == "GravityScale" || name.contains("TerminalVelocity")
}

/// A search changes the jetpack of a pushed target and its fall, and nothing else. Without pushes,
/// there is no search.
#[test]
fn searches_tune_pushed_targets() {
    let pushers = [(-50, lift(20.0)), (1040, lift(-5.0))];
    let still = "JumpVelocityMin=0\nJumpVelocityMax=0";
    let target = with(&jetpack_target(), "Body", still);
    let names = tuned_names(&target, &pushers, Effort::Usual);
    for name in [
        "JetpackMinFloorClearance",
        "JetpackForceMax",
        "GravityScale",
    ] {
        assert!(names.iter().any(|it| it == name), "{name}: {names:?}");
    }
    let is_known = |name: &String| name.starts_with("Jetpack") || is_fall(name);
    assert!(names.iter().all(is_known), "{names:?}");
    let alone = tuned_names(&target, &[], Effort::Usual);
    assert!(alone.is_empty(), "{alone:?}");
}

/// The report says that a search changed the fall of a target, but only if it did.
#[test]
fn other_falls_are_reported() {
    let pushers = [(-50, lift(20.0)), (1040, lift(-5.0))];
    let still = "JumpVelocityMin=0\nJumpVelocityMax=0";
    let jumps = "JumpVelocityMin=300\nJumpVelocityMax=300";
    let reason = "its gravity and the highest speed of its fall are chosen";
    for (body, effort, is_there) in [
        (still, Effort::Usual, true),
        (still, Effort::Quick, false),
        (jumps, Effort::Usual, false),
    ] {
        let target = with(&jetpack_target(), "Body", body);
        let text = pushed_text(&target, &pushers, &[-100, 1000]);
        let found = reasons(&convert_text_with(&text, effort), "[Bot Profile] A");
        assert!(found.contains("instead of the pushes"), "{found}");
        assert_eq!(found.contains(reason), is_there, "{found}");
    }
}

/// The fall of a target stays as it is if it also jumps.
#[test]
fn searches_keep_the_fall_of_jumping_targets() {
    let pushers = [(-50, lift(20.0)), (1040, lift(-5.0))];
    let jumps = "JumpVelocityMin=300\nJumpVelocityMax=300";
    let jumper = with(&jetpack_target(), "Body", jumps);
    let names = tuned_names(&jumper, &pushers, Effort::Usual);
    assert!(
        names.iter().any(|it| it.starts_with("Jetpack")),
        "{names:?}"
    );
    assert!(!names.iter().any(|it| is_fall(it)), "{names:?}");
}

/// Near the floor and the ceiling, a jetpack does what the pushes do. The floor is at 0
/// and the ceiling at 1000 here, and a push reaches 210 cm from where the other bot
/// appears. If one of both is missing, its zone becomes smaller by the root of its strength
/// for each part of the jetpack's, but a stronger one does not make it larger. Several pushes
/// add up.
#[test]
fn jetpacks_replace_pushes() {
    let room = [-100, 1000];
    for (pushers, slabs, expected) in [
        (vec![(-50, lift(10.0))], &room[..], [247.378, 0.0]),
        (vec![(-50, lift(20.0))], &room, [501.375, 0.0]),
        (vec![(-50, lift(2.5))], &room, [80.0, 0.0]),
        (vec![(1040, lift(-10.0))], &room, [0.0, 170.0]),
        (
            vec![(-50, lift(20.0)), (1040, lift(-5.0))],
            &room,
            [432.286, 170.0],
        ),
        (
            vec![(-50, lift(2.5)), (-150, lift(5.0))],
            &room,
            [(160.0_f64 * 70.0).sqrt(), 0.0],
        ),
        (
            vec![(-50, lift(10.0)), (-150, lift(10.0))],
            &room,
            [356.602, 0.0],
        ),
        (vec![(-300, lift(10.0))], &room, [0.0, 0.0]),
        (
            vec![(-50, lift(10.0)), (1040, lift(-10.0))],
            &room[1..],
            [0.0, 170.0],
        ),
        (
            vec![(-50, lift(10.0)), (1040, lift(-10.0))],
            &room[..1],
            [160.0, 0.0],
        ),
        (
            vec![(-50, format!("{TIMERS}\nFlatKnockbackVertical=5"))],
            &room,
            [80.0, 0.0],
        ),
        (
            vec![(-50, format!("{TIMERS}\nFlatKnockbackHorizontal=5"))],
            &room,
            [0.0, 0.0],
        ),
    ] {
        let files = convert_text(&pushed_text(&jetpack_target(), &pushers, slabs));
        let case = format!("{pushers:?} {slabs:?}");
        assert_clearances(&files, expected, &case);
        let reasons = reasons(&files, "[Character Profile] Body");
        let found = reasons.contains("instead of the pushes of other bots");
        assert_eq!(found, expected != [0.0; 2], "{case}: {reasons}");
    }
}

/// Between a floor at 0 and a ceiling, a jetpack starts three quarters of the way from where it does the
/// work of the pushes to where a falling target turns around at the same height as with them. That depends
/// on the force and the gravity, on how far and how fast the target falls, and on the share of time
/// in which it holds its jump key. The jetpack stops where gravity does as much as the pushes
/// from above, if those are stronger than the mean force of the jetpack.
#[test]
fn jetpacks_turn_falling_bots() {
    let body = "JetpackThrust=500\nGravity=0.3675";
    let slow = "JetpackThrust=500\nGravity=0.3675\nTerminalVelocity=300";
    let usual = "JetpackThrust=480\nGravity=0.3675\nTerminalVelocity=1350";
    let [rarely, often] = ["JumpFrequency=0.3", "JumpFrequency=0.9"];
    let turns = "AlterateJumpCrouchInput=true\nToggleUpDownMinTime=0.5\nToggleUpDownMaxTime=1.5\n\
                 UpDownSwapPauseMinTime=1\nUpDownSwapPauseMaxTime=1";
    let both = |speed: f64| vec![(-50, lift(speed)), (1040, lift(-speed))];
    let strong = || vec![(-50, lift(20.0)), (1040, lift(-2.5))];
    for (body, dodge, pushers, ceiling, expected) in [
        (
            usual,
            "JumpFrequency=0.5",
            vec![(276, lift(8.0)), (1900, lift(-8.0))],
            2176,
            [788.962, 486.0],
        ),
        (body, rarely, vec![(-50, lift(20.0))], 650, [359.134, 0.0]),
        (slow, rarely, vec![(-50, lift(10.0))], 1000, [229.031, 0.0]),
        (body, rarely, both(2.5), 1000, [80.0, 155.544]),
        (body, turns, strong(), 1000, [429.690, 170.0]),
        (body, often, vec![(1040, lift(-2.5))], 1000, [0.0, 0.0]),
        (
            "JetpackThrust=290\nGravity=0.3675",
            rarely,
            both(2.5),
            1000,
            [105.045, 111.610],
        ),
        (
            "JetpackThrust=500\nGravity=0",
            rarely,
            both(5.0),
            1000,
            [113.137, 120.208],
        ),
        (
            "JetpackThrust=300\nGravity=0.3675",
            rarely,
            vec![(400, lift(20.0))],
            650,
            [650.0, 0.0],
        ),
        (
            body,
            rarely,
            vec![(350, lift(10.0)), (650, lift(-10.0))],
            1000,
            [560.0, 560.0],
        ),
    ] {
        let target = with(PROFILES, "Body", &format!("HasJetpack=true\n{body}"));
        let target = with(&target, "Dodge", dodge);
        let files = convert_text(&pushed_text(&target, &pushers, &[-100, ceiling]));
        let case = format!("{body} {dodge} {pushers:?} {ceiling}");
        assert_clearances(&files, expected, &case);
        let reason = "instead of the pushes of other bots";
        files.assert_section("[Character Profile] Body", Outcome::Approximated, reason);
    }
}

/// The share of time with the jump key is that of the movement profile that the target has for
/// most of its time.
#[test]
fn the_most_common_profile_turns_falling_bots() {
    let settings = "DodgeProfileNames=Dodge;Other\nDodgeProfileWeights=1;3";
    let target = jetpack_target().replace("DodgeProfileNames=Dodge", settings);
    let target = format!("{target}[Dodge Profile]\nName=Other\nJumpFrequency=0.8\n");
    let pushers = [(-50, lift(20.0)), (1040, lift(-2.5))];
    let files = convert_text(&pushed_text(&target, &pushers, &[-100, 1000]));
    assert_clearances(&files, [451.792, 10.986], &target);
}

/// A push is only lost for a target with a jetpack if there is no floor or ceiling, or if
/// it ends before that. It is always lost for a target that does not use a jetpack.
#[test]
fn pushes_without_a_jetpack_are_lost() {
    let room = [-100, 1000];
    let idle = jetpack_target().replace("JumpFrequency=0.3", "JumpFrequency=0");
    let [near, far] = [[-50, 1040], [-300, 1300]];
    for (target, heights, slabs, expected, lost) in [
        (
            jetpack_target(),
            near,
            &room[..],
            [247.378, 170.0],
            [false; 2],
        ),
        (
            jetpack_target(),
            near,
            &room[1..],
            [0.0, 170.0],
            [true, false],
        ),
        (
            jetpack_target(),
            near,
            &room[..1],
            [160.0, 0.0],
            [false, true],
        ),
        (jetpack_target(), far, &room, [0.0, 0.0], [true, true]),
        (idle, near, &room, [0.0, 0.0], [true, true]),
        (PROFILES.to_owned(), near, &room, [0.0, 0.0], [true, true]),
    ] {
        let pushers = [(heights[0], lift(10.0)), (heights[1], lift(-10.0))];
        let files = convert_text(&pushed_text(&target, &pushers, slabs));
        assert_clearances(&files, expected, &target);
        let found = ["[Bot Profile] P3", "[Bot Profile] P4"].map(|name| {
            let reasons = reasons(&files, name);
            reasons.contains("some of them do not stay at their height")
        });
        assert_eq!(
            found, lost,
            "{target} {heights:?} {slabs:?}: {}",
            files.report
        );
    }
}

/// A jetpack without any force does no work, and neither do jumps in the air without speed.
#[test]
fn weak_jetpacks_do_not_replace_pushes() {
    let room = [-100, 1000];
    let pushers = [(-50, lift(10.0)), (1040, lift(-10.0))];
    let none = jetpack_target().replace("JetpackThrust=500", "JetpackThrust=0");
    let still = "AirJumpCount=1000\nAirJumpVelocity=0";
    let jumper = with(&jetpack_target(), "Body", still);
    for target in [none, jumper] {
        let files = convert_text(&pushed_text(&target, &pushers, &room));
        assert_clearances(&files, [0.0; 2], &target);
        for pusher in ["[Bot Profile] P3", "[Bot Profile] P4"] {
            let reasons = reasons(&files, pusher);
            let found = reasons.contains("some of them do not stay at their height");
            assert!(found, "{target}: {reasons}");
        }
    }
}

/// A bot that jumps in the air again and again replaces pushes with its jumps. It does not jump as close
/// to the ceiling as a jump goes higher without the pushes. Pushes that reach through the whole room
/// cancel each other. Without a ceiling or a floor, the pushes are lost.
#[test]
fn jumps_replace_pushes() {
    let room = [-100, 1000];
    let body = "AirJumpCount=1000\nAirJumpVelocity=400\nGravity=0.3675";
    let target = with(&with(PROFILES, "Body", body), "Dodge", "JumpFrequency=0.3");
    let gravity = 0.3675 * 800.0;
    let rise = |pushes: f64| 400.0 * 400.0 / (2.0 * (gravity + pushes));
    for (pushers, slabs, expected, is_lost) in [
        (
            vec![(1040, lift(-2.5))],
            &room[..],
            rise(0.0) - rise(125.0),
            false,
        ),
        (vec![(820, lift(5.0)), (820, lift(-5.0))], &room, 0.0, false),
        (vec![(1040, lift(-2.5))], &room[1..], 0.0, true),
    ] {
        let files = convert_text(&pushed_text(&target, &pushers, slabs));
        let case = format!("{pushers:?} {slabs:?}");
        let bot = files.part("Box - A.bot");
        let mut records = bot.records.iter();
        let found = records.find(|it| it.name.to_string() == "MinJumpCeilingClearance");
        let Value::Float(found) = found.expect("the record is there").value else {
            panic!("{case}: it is no number");
        };
        assert!(
            (f64::from(found) - expected).abs() < 0.01,
            "{case}: {found}"
        );
        assert_clearances(&files, [0.0; 2], &case);
        let replaced = reasons(&files, "[Character Profile] Body");
        assert_eq!(
            replaced.contains("its jumps keep it off"),
            !is_lost,
            "{case}"
        );
        let lost = reasons(&files, "[Bot Profile] P3");
        assert_eq!(
            lost.contains("do not stay at their height"),
            is_lost,
            "{case}"
        );
    }
}

/// The report says that a search changed the jumps of a target, but only if it did.
#[test]
fn other_jumps_are_reported() {
    let body = "AirJumpCount=1000\nAirJumpVelocity=400\nJumpVelocity=400\nGravity=0.3675";
    let target = with(&with(PROFILES, "Body", body), "Dodge", "JumpFrequency=0.3");
    let pushers = [(-50, lift(5.0)), (1040, lift(-5.0))];
    let text = pushed_text(&target, &pushers, &[-100, 1000]);
    for (effort, is_there) in [(Effort::Usual, true), (Effort::Quick, false)] {
        let found = reasons(&convert_text_with(&text, effort), "[Bot Profile] A");
        assert!(found.contains("its jumps keep it off"), "{found}");
        let reason = "the speed and the times of its jumps are chosen";
        assert_eq!(found.contains(reason), is_there, "{found}");
    }
}

/// A bot tries to use its ability again and again, at most once in a frame of 0.01 s.
/// The time between two pushes is that of the first try after all other timers have
/// ended.
#[test]
fn timers_decide_the_strength_of_pushes() {
    for (tries, [reuse, delay, duration, charge], expected) in [
        (0.01, [0.01, 0.01, 0.01, 0.01], 0.02),
        (0.01, [0.005, 0.0, 0.0, 0.0], 0.01),
        (0.0001, [0.001, 0.0, 0.001, 0.001], 0.01),
        (0.02, [0.05, 0.02, 0.02, 0.02], 0.06),
        (0.01, [0.05, 0.01, 0.01, 0.01], 0.06),
        (0.05, [0.25, 0.25, 0.25, 0.25], 0.3),
        (0.05, [0.01, 0.15, 0.01, 0.01], 0.2),
        (0.01, [0.01, 0.01, 0.025, 0.01], 0.03),
        (0.01, [0.01, 0.01, 0.01, 0.1], 0.1),
        (0.04, [0.01, 0.01, 0.01, 0.1], 0.12),
    ] {
        let ability = format!(
            "AIReuseTimer={reuse}\nDelayAfterUse={delay}\nAbilityDuration={duration}\n\
             ChargeTimer={charge}\nFlatKnockbackVerticalMin=4\nFlatKnockbackVertical=6"
        );
        let target = jetpack_target().replace("JetpackThrust=500", "JetpackThrust=5000");
        let text = pushed_text(&target, &[(-50, ability.clone())], &[-100]);
        let tries = format!("AbilityUseTimer={tries}");
        let files = convert_text(&text.replace("AbilityUseTimer=0.01", &tries));
        let clearance = 160.0 * (5.0_f64 / expected / 5000.0).sqrt();
        assert_clearances(&files, [clearance, 0.0], &format!("{tries} {ability}"));
    }
}

/// A bot that gives no points has multipliers of 0, and others have 1.
#[test]
fn bots_without_points_are_converted() {
    let multipliers = |number| {
        [
            ("KillScoreMultiplier", float(number)),
            ("BodyHitScoreMultiplier", float(number)),
            ("HeadshotScoreMultiplier", float(number)),
        ]
    };
    convert("", PROFILES).assert_records("Box - A.bot", &multipliers(1.0));
    let files = convert_with("A", "DisableScoring=true");
    files.assert_records("Box - A.bot", &multipliers(0.0));
}

/// Only the head counts if that is true for all bots.
#[test]
fn headshot_only_is_for_all_bots() {
    let head = with(PROFILES, "Body", "HeadshotOnly=true");
    let files = convert("", &head);
    files.assert_records("", &[("OnlyHeadshot?", flag(true))]);
    let files = convert("AddedBots=A.bot;B.bot", &head);
    files.assert_records("", &[("OnlyHeadshot?", flag(false))]);
    let reason = "hits on the body count too";
    files.assert_section("[Bot Profile] A", Outcome::Approximated, reason);
}

/// All bots share the spawn delay of the most common one. A bot that is alone also stays away for the time in which it is hidden after it: 0.01 s and
/// `RespawnAnimationDuration`, which is 0.5 s if the file does not name it (docs/porting-followup.md, C-102).
#[test]
fn respawn_delays_are_converted() {
    let delay = |min, max| format!("MinRespawnDelay={min}\nMaxRespawnDelay={max}");
    let other = format!(
        "[Bot Profile]\nName=B\nCharacterProfile=C\n[Character Profile]\nName=C\n{}\n",
        delay(3.0, 3.0)
    );
    let always_shortest = with(PROFILES, "Body", &delay(0.5, 2.0));
    let sections = with(&always_shortest, "A", "UseMinimumRespawnTime=false");
    let expected = |on, min, max| {
        [
            ("CustomSpawnDelay?", flag(on)),
            ("SkipFirstSpawnDelay?", flag(on)),
            ("CustomSpawnDelay", float(min)),
            ("CustomSpawnDelayMax", float(max)),
        ]
    };
    let files = convert("", &sections);
    files.assert_records("", &expected(true, 1.01, 2.51));
    convert("", &always_shortest).assert_records("", &expected(true, 1.01, 1.01));
    let quick = with(&always_shortest, "Body", "RespawnAnimationDuration=0");
    convert("", &quick).assert_records("", &expected(true, 0.511, 0.511));
    files.assert_section("[Bot Profile] A", Outcome::Approximated, "");
    let sections = walking(&format!("{sections}{other}"));
    let files = convert("AddedBots=A.bot;B.bot;B.bot", &sections);
    files.assert_records("", &expected(true, 3.0, 3.0));
    for reason in [
        "the most common one is used",
        "one bot after the other",
        "nobody sees or hits them for a moment",
    ] {
        let bots = "AddedBots=A.bot;B.bot;B.bot";
        files.assert_section(bots, Outcome::Approximated, reason);
    }
    convert_with("Body", &delay(0.0, 0.0)).assert_records("", &expected(true, 0.51, 0.51));
    convert_with("Body", &delay(9999.0, 9999.0)).assert_records("", &expected(false, 0.25, 0.25));
}

/// Converts some bots with this body for a number of spawn points that are 300 cm apart.
fn convert_points(points: i32, bots: &str, body: &str) -> Files {
    convert_places(points, bots, &with(PROFILES, "Body", body))
}

/// Converts some bots for a number of spawn points that are 300 cm apart, with the first one below
/// the player.
fn convert_places(points: i32, bots: &str, sections: &str) -> Files {
    let places: String = (0..points)
        .map(|place| {
            let position = place * 300;
            format!("\tentity\n\t\ttype PlayerSpawn\n\t\tVector3 position {position}.0 0.0 0.0\n")
        })
        .collect();
    let other = "[Bot Profile]\nName=B\nCharacterProfile=C\n[Character Profile]\nName=C\n";
    convert_text(&format!(
        "{TOP}AddedBots={bots}\n{sections}{other}[Map Data]\nreflex map version 8\nglobal\n{places}"
    ))
}

/// Returns the records for spawn points that are blocked within a radius for a time, if bots look
/// for free ones at all.
fn blocked_points(radius: f32, time: f32, looks: bool) -> [(&'static str, Value); 6] {
    [
        ("DisableSpawnOverlapProtection?", flag(false)),
        ("SpawnOverlapProtectionDurationType", text("TIME")),
        ("SpawnOverlapProtectionTime", float(time)),
        ("SpawnOverlapProtectionShape", Value::Int(0)),
        ("SpawnOverlapProtectionRadius", float(radius)),
        ("SpawnOverlapProtectionRefreshBeforeSpawning?", flag(looks)),
    ]
}

/// A bot never appears near another one, unless the points could run out: two
/// bots block up to three points each. The ball that marks a point has a radius
/// of 10 cm. A point that nobody stands on is free again at once. Bots that do not say more
/// keep 2.5 times their radius of 55 cm between their middles.
#[test]
fn spawn_points_near_bots_are_blocked() {
    let expected = |radius, looks| blocked_points(radius, 0.02, looks);
    let three = "A.bot;A.bot;A.bot";
    let body = "BlockedSpawnRadius=350\nVerticalSpawnOffset=-230";
    convert_points(7, three, body).assert_records("", &expected(340.0, true));
    let few = convert_points(6, three, body);
    few.assert_records("", &expected(0.0, true));
    few.assert_section("[Map Data]", Outcome::Approximated, "too few spawn points");
    convert_points(6, three, "").assert_records("", &expected(127.5, true));
    convert_points(2, three, "").assert_records("", &expected(0.0, false));
    let mixed = "A.bot;B.bot;B.bot";
    let sections = walking(&with(PROFILES, "Body", body));
    let files = convert_places(7, mixed, &sections);
    files.assert_records("", &expected(127.5, true));
    let reason = "share one blocked area";
    files.assert_section(&format!("AddedBots={mixed}"), Outcome::Approximated, reason);
    let files = convert_points(7, three, &format!("{body}\nInvertBlockedSpawn=true"));
    files.assert_records("", &expected(340.0, true));
    let files = convert_with("Me", "BlockedSpawnRadius=700");
    let reason = "where the player appears";
    files.assert_section("[Character Profile] Me", Outcome::Approximated, reason);
}

/// New bots keep away from what the player sees around the last one, but only with enough points,
/// and if the player still looks there. The eyes are 68 cm lower than most of these points, which
/// are 912 cm away on average.
#[test]
fn bots_do_not_appear_in_view() {
    let delay = |time: f64| format!("MinRespawnDelay={time}\nMaxRespawnDelay={time}");
    let far = "BlockedSpawnRadius=350\nVerticalSpawnOffset=-230";
    let (one, two) = ("A.bot", "A.bot;A.bot");
    let copied = "the last one died";
    let lost = "may appear where the player looks";
    for (bots, reach, angle, body, radius, time, reason) in [
        (two, 9999, 20, delay(0.0), 322.0847, 0.1, copied),
        (two, 9999, 20, delay(0.2), 322.0847, 0.3, copied),
        (two, 9999, 20, delay(0.5), 127.5, 0.02, lost),
        (one, 9999, 20, delay(0.5), 322.0847, 1.11, copied),
        (two, 9999, 60, delay(0.0), 127.5, 0.02, lost),
        (two, 60, 20, delay(0.0), 127.5, 0.02, ""),
        (
            two,
            9999,
            20,
            format!("{far}\n{}", delay(0.0)),
            340.0,
            0.1,
            copied,
        ),
    ] {
        let view = format!("BlockSpawnDistance={reach}\nBlockSpawnFOV={angle}");
        let sections = with(&with(PROFILES, "Me", &view), "Body", &body);
        let files = convert_places(7, bots, &sections);
        files.assert_records("", &blocked_points(radius, time, true));
        files.assert_section("[Map Data]", Outcome::Approximated, reason);
        let is_lost = files.report.to_string().contains(lost);
        assert_eq!(is_lost, reason == lost, "{reach} {angle} {body}");
    }
}

/// The movement of the player is kept, and nobody without speed walks. All keys are only off if they cannot jump either.
#[test]
fn players_are_converted() {
    let settings = "MaxSpeed=600\nMaxCrouchSpeed=250\nAcceleration=7000\nJumpVelocity=850\n\
                    Gravity=2.5\nMaxHealth=150\nHealthRegenPerSec=1\nIsFlyer=true";
    let files = convert_with("Me", settings);
    let expected = [
        ("Health", float(150.0)),
        ("MovSpeed", float(600.0)),
        ("ADSMovSpeed", float(600.0)),
        ("CrouchMovSpeed", float(250.0)),
        ("MovAcceleration", float(7000.0)),
        ("JumpVelocity", float(850.0)),
        ("GravityScale", pull(2.5)),
        ("Invincible?", flag(false)),
    ];
    files.assert_records("Box - Me.char", &expected);
    files.assert_records("", &[("DisablePlayerMovement?", flag(false))]);
    for reason in [
        "the same size and eye height",
        "does not change by itself",
        "cannot fly",
    ] {
        files.assert_section("[Character Profile] Me", Outcome::Approximated, reason);
    }
    for (jump, is_stopped) in [("0", true), ("800", false)] {
        let files = convert_with("Me", &format!("JumpVelocity={jump}"));
        let expected = [("DisablePlayerMovement?", flag(is_stopped))];
        files.assert_records("", &expected);
        files.assert_records("Box - Me.char", &[("MovSpeed", float(0.0))]);
    }
}

/// The size of the player only matters for one who walks, because the eyes of any other stay
/// where they are.
#[test]
fn size_of_the_player_matters_on_the_way() {
    let same = "MainBBHeight=170\nMainBBRadius=26\nCameraOffset=X=0.0 Y=0.0 Z=75.0";
    for (settings, is_lost) in [
        ("MaxSpeed=600".to_owned(), true),
        (format!("MaxSpeed=600\n{same}"), false),
        (format!("MaxSpeed=600\n{same}\nMainBBRadius=50"), true),
        ("MaxSpeed=0".to_owned(), false),
    ] {
        let reasons = reasons(&convert_with("Me", &settings), "[Character Profile] Me");
        let found = reasons.contains("the same size and eye height");
        assert_eq!(found, is_lost, "{settings}: {reasons}");
    }
}

/// A player whom nothing pulls down stays in the air without a block to stand on.
#[test]
fn only_falling_players_get_a_block() {
    let points = [spawn_point(1, 0, 500), spawn_point(2, 900, 500)];
    let objects = format!("{},{}", points.join(","), brush("Default", "Cube"));
    for (settings, blocks) in [("Gravity=3", 1), ("Gravity=0", 0)] {
        let sections = with(PROFILES, "Me", settings);
        let files = convert_text(&place_text(&sections, &objects));
        let found = block_count(&files, "InvisibleWalls", "Invisible_Block");
        assert_eq!(found, blocks, "{settings}: {}", files.report);
    }
}

/// The speed of a player who can move no longer depends on the direction.
#[test]
fn speeds_of_the_player_are_reported() {
    for (settings, is_lost) in [
        ("MaxSpeed=600\nStrafeSpeedMult=0.8", true),
        ("MaxSpeed=600\nBackSpeedMult=0.8", true),
        ("MaxSpeed=600\nForwardSpeedBias=0.8", true),
        ("MaxSpeed=600\nForwardSpeedBias=0", false),
        ("StrafeSpeedMult=0.8", false),
    ] {
        let files = convert_with("Me", settings);
        let reasons = reasons(&files, "[Character Profile] Me");
        let found = reasons.contains("equally fast ahead, back and to the sides");
        assert_eq!(found, is_lost, "{settings}: {reasons}");
    }
}

/// The player only loses the jumps in the air, those with a held key and the random heights, if there are any.
#[test]
fn jumps_of_the_player_are_reported() {
    let moves = "MaxSpeed=600\nJumpVelocity=800";
    for (settings, expected) in [
        (format!("{moves}\nAirJumpCount=1"), [true, false, false]),
        (format!("{moves}\nCanPogoJump=true"), [false, true, false]),
        (
            "MaxSpeed=600\nJumpVelocityMin=600\nJumpVelocityMax=900".to_owned(),
            [false, false, true],
        ),
        (moves.to_owned(), [false; 3]),
        (
            "JumpVelocity=800\nAirJumpCount=1\nCanPogoJump=true".to_owned(),
            [true, true, false],
        ),
        (
            "MaxSpeed=600\nJumpVelocity=0\nAirJumpCount=1\nCanPogoJump=true".to_owned(),
            [false; 3],
        ),
    ] {
        let files = convert_with("Me", &settings);
        let reasons = reasons(&files, "[Character Profile] Me");
        let found = [
            "cannot jump in the air",
            "press the key again for each jump",
            "are as high as the highest one",
        ];
        let found = found.map(|reason| reasons.contains(reason));
        assert_eq!(found, expected, "{settings}: {reasons}");
    }
}

/// The player only has the first weapon, or a harmless one if there is none.
#[test]
fn only_the_first_weapon_is_kept() {
    let second = "[Weapon Profile]\nName=Bow\n";
    let sections = PROFILES.replace("=Gun;;", "=Gun;Bow;Gun");
    let files = convert("", &format!("{sections}{second}"));
    files.assert_records("Box - Me.char", &[("Weapon", text("Box - Gun"))]);
    let reason = "only has one weapon";
    files.assert_section("[Weapon Profile] Bow", Outcome::NotConverted, reason);
    files.assert_section("[Weapon Profile] Gun", Outcome::Converted, "");
    let files = convert("", &PROFILES.replace("=Gun;;", "=;;"));
    files.assert_records("Box - Me.char", &[("Weapon", text("Box - no weapon"))]);
    files.assert_records("Box - no weapon.weap", &[("BodyDamage", float(0.0))]);
}

/// The kind, the rate and the damage of a weapon are converted.
#[test]
fn weapons_are_converted() {
    let plain = [
        ("WeaponType", text("HITSCAN")),
        ("WeaponCategory", text("FULL AUTO")),
        ("FireRate", float(1200.0)),
        ("BulletsPerShot", float(1.0)),
        ("BodyDamage", float(1.0)),
        ("HeadDamage", float(1.0)),
        ("InfiniteAmmo?", flag(true)),
        ("EnableRecoil?", flag(false)),
        ("Spread", float(0.0)),
    ];
    convert("", PROFILES).assert_records("Box - Gun.weap", &plain);
    let pellets = "ShotsPerClick=10\nDamagePerShot=3\nHeadshotCapable=true\nTimeBetweenShots=0.5\n\
                   DamageAtMaxRange=3";
    let files = convert_with("Gun", &format!("Category=SemiAuto\n{pellets}"));
    let expected = [
        ("WeaponCategory", text("SEMI AUTO")),
        ("FireRate", float(120.0)),
        ("BulletsPerShot", float(10.0)),
        ("BodyDamage", float(3.0)),
        ("HeadDamage", float(6.0)),
    ];
    files.assert_records("Box - Gun.weap", &expected);
    let files = convert("ScorePerDamage=1", &with(PROFILES, "Gun", pellets));
    let expected = [
        ("BulletsPerShot", float(1.0)),
        ("BodyDamage", float(30.0)),
        ("HeadDamage", float(60.0)),
    ];
    files.assert_records("Box - Gun.weap", &expected);
    files.assert_records("", &[("ScorePerBodyHit", float(30.0))]);
    let reason = "an automatic Aimbeast weapon shoots single bullets";
    files.assert_section("[Weapon Profile] Gun", Outcome::Approximated, reason);
}

/// A magazine counts shots, and a kill may put back some or all of them.
#[test]
fn magazines_are_converted() {
    let magazine = "MagazineMax=30\nAmmoPerShot=4\nReloadTimeFromEmpty=1.5";
    let files = convert_with("Gun", magazine);
    let expected = [
        ("InfiniteAmmo?", flag(false)),
        ("AmmoCount", float(7.0)),
        ("ReloadTime", float(1.5)),
        ("RefillAmmoOnKill?", flag(false)),
    ];
    files.assert_records("Box - Gun.weap", &expected);
    files.assert_section("[Weapon Profile] Gun", Outcome::Converted, "");
    let files = convert_with("Gun", &format!("{magazine}\nAmmoReloadedOnKill=8"));
    let expected = [
        ("RefillAmmoOnKill?", flag(false)),
        ("RefillAmmoOnKillAmount", Value::Int(2)),
    ];
    files.assert_records("Box - Gun.weap", &expected);
    files.assert_section("[Weapon Profile] Gun", Outcome::Converted, "");
    let files = convert_with("Gun", &format!("{magazine}\nAmmoReloadedOnKill=10"));
    files.assert_records(
        "Box - Gun.weap",
        &[("RefillAmmoOnKillAmount", Value::Int(3))],
    );
    let reason = "Aimbeast only puts back whole bullets";
    files.assert_section("[Weapon Profile] Gun", Outcome::Approximated, reason);
    let files = convert_with("Gun", &format!("{magazine}\nAmmoReloadedOnKill=30"));
    files.assert_records("Box - Gun.weap", &[("RefillAmmoOnKill?", flag(true))]);
    files.assert_section("[Weapon Profile] Gun", Outcome::Converted, "");
    let files = convert_with("Gun", "MagazineMax=30\nAmmoPerShot=0");
    files.assert_records("Box - Gun.weap", &[("InfiniteAmmo?", flag(true))]);
}

/// Every bullet of a shot takes one round, unless they become one bullet.
#[test]
fn magazines_have_a_round_for_each_bullet() {
    let magazine = "ShotsPerClick=10\nMagazineMax=6\nAmmoPerShot=2\nAmmoReloadedOnKill=2";
    for (category, rounds, back) in [("SemiAuto", 30.0, 10), ("FullyAuto", 3.0, 1)] {
        let files = convert_with("Gun", &format!("Category={category}\n{magazine}"));
        let expected = [
            ("AmmoCount", float(rounds)),
            ("RefillAmmoOnKill?", flag(false)),
            ("RefillAmmoOnKillAmount", Value::Int(back)),
        ];
        files.assert_records("Box - Gun.weap", &expected);
    }
}

/// Projectiles keep their size, speed, weight and explosion.
#[test]
fn projectiles_are_converted() {
    let projectile = "Type=Projectile\nMuzzleVelocityMin=X=3000.000 Y=0.000 Z=4000.000\n\
                      MuzzleVelocityMax=X=3000.000 Y=0.000 Z=4000.000\nGravityScale=0.5\n\
                      Explosive=true\nRadius=200\nDamageAtCenter=1\nDamageAtEdge=1\n\
                      SelfDamageMultiplier=0\nProjectileEnemyHitRadius=2";
    let files = convert_with("Gun", projectile);
    let expected = [
        ("WeaponType", text("PROJECTILE")),
        ("ProjectileVelocity", float(5000.0)),
        ("ProjectileGravityScale", pull(0.5)),
        ("ProjectileSplashRange", float(200.0)),
        ("ProjectileBulletRenderScale", float(0.04)),
    ];
    files.assert_records("Box - Gun.weap", &expected);
    files.assert_section("[Weapon Profile] Gun", Outcome::Converted, "");
}

/// Projectiles only leave a trail if they have one in newer or older files.
#[test]
fn trails_are_converted() {
    for (settings, has_trail) in [
        ("", false),
        ("ParticleProjectileTrail=None", false),
        ("ParticleProjectileTrail=\nProjectileTrail=None", false),
        ("ParticleProjectileTrail=Rocket", true),
        ("ProjectileTrail=Circles", true),
    ] {
        let files = convert_with("Gun", &format!("Type=Projectile\n{settings}"));
        let expected = [("ProjectileShowTrails?", flag(has_trail))];
        files.assert_records("Box - Gun.weap", &expected);
    }
}

/// A projectile only explodes when it hits a bot if its switch is on, but always at a wall. There,
/// nobody is hurt in Aimbeast. What else differs about explosions is reported, too.
#[test]
fn explosions_are_converted() {
    let wall = "does not explode at a wall";
    let player = "explosions do not hurt the player";
    let distance = "same damage at any distance";
    let invincible = "InvinciblePlayer=true\n";
    for (top, settings, radius, parts) in [
        ("", "DamageAtEdge=1", 200.0, &[][..]),
        ("", "DamageAtEdge=0.5", 200.0, &[distance]),
        ("", "DamageAtCenter=2\nDamageAtEdge=2", 200.0, &[distance]),
        ("", "Radius=0\nDamageAtEdge=0.5", 0.0, &[]),
        ("", "SelfDamageMultiplier=0.5", 200.0, &[player]),
        (invincible, "SelfDamageMultiplier=0.5", 200.0, &[]),
        ("", "ExplodesOnContactWithEnemy=false", 0.0, &[wall]),
        (
            "",
            "ExplodesOnContactWithEnemy=false\nExplodesOnContactWithWorld=false\n\
             SelfDamageMultiplier=10\nDamageAtEdge=0.5",
            0.0,
            &[wall, player],
        ),
        ("", "Explosive=false\nSelfDamageMultiplier=10", 0.0, &[]),
        (
            "",
            "Type=Hitscan\nSelfDamageMultiplier=10",
            0.0,
            &["its bullets do not explode"],
        ),
    ] {
        let explosive = "Type=Projectile\nExplosive=true\nRadius=200\nDamageAtCenter=1\n\
                         DamageAtEdge=1\nSelfDamageMultiplier=0";
        let gun = with(PROFILES, "Gun", &format!("{explosive}\n{settings}"));
        let files = convert(top, &gun);
        files.assert_records(
            "Box - Gun.weap",
            &[("ProjectileSplashRange", float(radius))],
        );
        let found = reasons(&files, "[Weapon Profile] Gun");
        let count = found.split("; ").filter(|it| !it.is_empty()).count();
        assert_eq!(count, parts.len(), "{settings}: {found}");
        let has_all = parts.iter().all(|part| found.contains(part));
        assert!(has_all, "{settings}: {found}");
    }
}

/// Converts a scenario in which misses explode at walls, with the bot at a distance from the player.
/// The other settings are for the scenario and the weapon.
fn convert_misses(distance: f64, top: &str, gun: &str) -> Files {
    let explosive = "Type=Projectile\nExplosive=true\nExplodesOnContactWithEnemy=false\nRadius=10000\n\
                     DamageAtCenter=50\nDamageAtEdge=50\nSelfDamageMultiplier=1";
    let sections = with(PROFILES, "Gun", &format!("{explosive}\n{gun}"));
    let place = |place, team| {
        format!(
            "\tentity\n\t\ttype PlayerSpawn\n\t\tVector3 position 0.0 0.0 {place:.1}\n\
             \t\tBool8 {team} 0\n"
        )
    };
    let places = [place(0.0, "teamB"), place(distance, "teamA")].concat();
    convert_text(&format!(
        "{TOP}PlayerTeam=1\nBotTeams=2\n{top}\n{sections}[Map Data]\n\
         reflex map version 8\nglobal\n{places}"
    ))
}

/// Misses end the run once their explosions at walls would have killed a player with one life. The
/// player of the test has 100 health.
#[test]
fn misses_that_explode_can_end_the_run() {
    let one_life = "PlayerMaxLives=1";
    let wall = "does not explode at a wall";
    let player = "explosions do not hurt the player";
    let every = "every miss counts";
    for (distance, top, gun, count, parts) in [
        (
            1000.0,
            one_life,
            "SelfDamageMultiplier=1",
            Some(2.0),
            &[wall][..],
        ),
        (1000.0, one_life, "SelfDamageMultiplier=10", Some(1.0), &[]),
        (1000.0, "", "", None, &[wall, player]),
        (1000.0, one_life, "DamageAtEdge=0", None, &[wall, player]),
        (1000.0, one_life, "SelfDamageMultiplier=0", None, &[wall]),
        (20_000.0, one_life, "", None, &[wall, player]),
    ] {
        let files = convert_misses(distance, top, gun);
        files.assert_records("", &[("EndGameOnMiss?", flag(count.is_some()))]);
        if let Some(count) = count {
            files.assert_records("", &[("EndGameOnMissCount", float(count))]);
        }
        let found = files.report.to_string();
        assert_eq!(found.contains(every), count.is_some(), "{gun}: {found}");
        for part in [wall, player] {
            assert_eq!(
                found.contains(part),
                parts.contains(&part),
                "{gun}: {found}"
            );
        }
    }
}

/// Each miss costs the points for the damage that its explosion at a wall does to the player, even if
/// nothing can kill the player.
#[test]
fn misses_that_explode_can_cost_points() {
    let top = "ScorePerKill=1000\nScoreLossPerDamageTaken=5\nInvinciblePlayer=true";
    let files = convert_misses(1000.0, top, "DamageAtCenter=2\nDamageAtEdge=2");
    files.assert_records("", &[("EndGameOnMiss?", flag(false))]);
    let found = files.report.to_string();
    assert!(found.contains("event for each miss"), "{found}");
    assert!(found.contains("every miss counts"), "{found}");
    assert!(!found.contains("cannot take points away"), "{found}");
}

/// A degree of spread is 20 in Aimbeast, and a degree of recoil is 1.
#[test]
fn spread_and_recoil_are_converted() {
    let aim = "SpreadSSH=1,1,0.5,0.5\nSpreadMSH=1,1,2,2\nMinRecoilUp=1\nMaxRecoilUp=2\n\
               MinRecoilHoriz=-0.5\nMaxRecoilHoriz=0.5\nRecoilAutoReset=true";
    let files = convert("", &with(&with(PROFILES, "Me", "MaxSpeed=500"), "Gun", aim));
    let expected = [
        ("Spread", float(10.0)),
        ("SpreadMoving", float(40.0)),
        ("SpreadCrouch", float(1.0)),
        ("EnableRecoil?", flag(true)),
        ("MinRecoilVerticalStrength", float(1.0)),
        ("MaxRecoilVerticalStrength", float(2.0)),
        ("MinRecoilHorizontalStrength", float(-0.5)),
        ("MaxRecoilHorizontalStrength", float(0.5)),
        ("ResetRecoil?", flag(true)),
    ];
    files.assert_records("Box - Gun.weap", &expected);
    files.assert_section("[Weapon Profile] Gun", Outcome::Converted, "");
}

/// A new shot drops what is left of the last kick, so a weapon with fast shots only gets a part of
/// each.
#[test]
fn fast_shots_cut_off_the_recoil() {
    let recoil = "MinRecoilUp=1\nMaxRecoilUp=1.6\nMinRecoilHoriz=-0.5\nMaxRecoilHoriz=0.8";
    for (pause, peak, share) in [(0.1, 0.4, 0.25), (0.4, 0.1, 1.0), (0.1, 0.0, 1.0)] {
        let time = format!("TimeBetweenShots={pause}\nTimeToRecoilPeak={peak}");
        let files = convert_with("Gun", &format!("{recoil}\n{time}"));
        let expected = [
            ("MinRecoilVerticalStrength", float(share)),
            ("MaxRecoilVerticalStrength", float(1.6 * share)),
            ("MinRecoilHorizontalStrength", float(-0.5 * share)),
            ("MaxRecoilHorizontalStrength", float(0.8 * share)),
        ];
        files.assert_records("Box - Gun.weap", &expected);
    }
}

/// A spread has the angle that is left after many shots without a break: each one adds the first
/// number, and each second takes the second one away, between the other two. At the largest angle,
/// nothing is taken away in the first 240th of a second after a shot. Numbers that are not usable
/// give none.
#[test]
fn growing_spread_is_converted() {
    let grows = "always as large as after many shots";
    for (spread, pause, angle, reason) in [
        ("1,1,-1,5", "1.0", 0.0, None),
        ("0,10,-1,1", "0.15", 0.0, None),
        ("3,27,-7,1.5", "0.15", 0.0, None),
        ("4,0.5,2,8", "0.12", 7.942_083_333, Some(grows)),
        ("2,5.5,0,3", "0.1", 2.472_916_667, Some(grows)),
        ("1,1,2,2", "0.1", 2.0, None),
        ("1.0,1.0,0.7,0.7", "0.1", 0.7, None),
        ("1.0,1.0,0.7,0.7", "3", 0.7, None),
        ("1,1,2,5", "1", 2.0, None),
        ("1,1,3,0", "0.1", 3.0, None),
        ("1,1,-5,-2", "0.1", 0.0, None),
        ("9,1,3,2", "0.1", 3.0, None),
        ("1,1,0", "0.1", 0.0, None),
        ("1,1,none,5", "0.1", 0.0, None),
        ("1,1,0,NaN", "0.1", 0.0, None),
        ("", "0.1", 0.0, None),
    ] {
        let outcome = reason.map_or(Outcome::Converted, |_| Outcome::Approximated);
        for (key, record) in [("SpreadSSH", "Spread"), ("SpreadMSH", "SpreadMoving")] {
            let gun = format!("TimeBetweenShots={pause}\n{key}={spread}");
            let files = convert(
                "",
                &with(&with(PROFILES, "Me", "MaxSpeed=500"), "Gun", &gun),
            );
            let expected = [(record, float((angle * 20.0) as f32))];
            files.assert_records("Box - Gun.weap", &expected);
            let reason = reason.unwrap_or_default();
            files.assert_section("[Weapon Profile] Gun", outcome, reason);
        }
    }
}

/// The spread while the player crouches only matters if it is another one and the player can crouch.
#[test]
fn spread_of_a_crouching_player_is_reported() {
    let grows = "1,1,-1,5";
    for (can_crouch, pause, standing, crouched, is_lost) in [
        (true, 0.1, "0,0.1,0,0", grows, true),
        (true, 0.1, grows, "0,0.1,0,0", true),
        (true, 0.1, grows, grows, false),
        (true, 1.0, "0,0.1,0,0", grows, false),
        (false, 0.1, "0,0.1,0,0", grows, false),
    ] {
        for [still, low] in [["SpreadSSH", "SpreadSCH"], ["SpreadMSH", "SpreadMCH"]] {
            let gun = format!("TimeBetweenShots={pause}\n{still}={standing}\n{low}={crouched}");
            let sections = with(PROFILES, "Me", &format!("CanCrouch={can_crouch}"));
            let report = convert("", &with(&sections, "Gun", &gun))
                .report
                .to_string();
            let found = report.contains("stays the same while the player crouches");
            assert_eq!(found, is_lost, "{can_crouch} {gun}");
        }
    }
}

/// A jump in the air that turns the movement is only lost by a bot that moves and has such jumps.
#[test]
fn turns_by_jumps_in_the_air_are_reported() {
    let jumps = "JumpFrequency=0.5\nMinJumpTime=0.2\nMaxJumpTime=0.2";
    for (pattern, count, control, speed, is_lost) in [
        (jumps, 3, 1.0, 500, true),
        (jumps, 3, 0.0, 500, false),
        (jumps, 0, 1.0, 500, false),
        (jumps, 3, 1.0, 0, false),
        ("JumpFrequency=0", 3, 1.0, 500, false),
    ] {
        let body = format!("AirJumpCount={count}\nAirJumpExtraControl={control}");
        let profiles = PROFILES.replace("MaxSpeed=500", &format!("MaxSpeed={speed}"));
        let sections = with(&with(&profiles, "Dodge", pattern), "Body", &body);
        let report = convert("", &sections).report.to_string();
        let found = report.contains("turn it to its new direction at once");
        assert_eq!(found, is_lost, "{pattern} {body} {speed}");
    }
}

/// Only a weapon with a spread loses the square that its shots fill.
#[test]
fn square_spread_is_reported() {
    let square = "CircularSpread=false";
    let files = convert_with("Gun", square);
    files.assert_section("[Weapon Profile] Gun", Outcome::Converted, "");
    let files = convert_with("Gun", &format!("{square}\nSpreadMSH=1,1,2,2"));
    let reason = "a circle instead of a square";
    files.assert_section("[Weapon Profile] Gun", Outcome::Approximated, reason);
}

/// Asserts how hard each hit pushes a bot, in both records of the weapon, and all reasons of
/// the weapon.
#[track_caller]
fn assert_knockback(files: &Files, expected: f32, parts: &[&str], case: &str) {
    let gun = files.part("Box - Gun.weap");
    for key in ["GroundKnockback", "AirKnockback"] {
        let mut records = gun.records.iter();
        let record = records.find(|record| record.name.to_string() == key);
        let found = &record.expect("the record is there").value;
        assert_eq!(
            *found,
            float(expected),
            "{key} of {case} in {}",
            files.report
        );
    }
    let found = reasons(files, "[Weapon Profile] Gun");
    let count = found
        .split("; ")
        .filter(|reason| !reason.is_empty())
        .count();
    assert_eq!(count, parts.len(), "{case}: {found}");
    assert!(
        parts.iter().all(|part| found.contains(part)),
        "{case}: {found}"
    );
}

/// A weapon whose hits push a bot twice as hard in the air.
const PUSHING: &str = "DamagePerShot=2\nKnockbackFactor=1\nKnockbackFactorAir=2";

/// Part of the reason for a push that is only half as hard.
const HALF: &str = "so it is only half as hard";

/// Part of the reason for a push that is left out because of how a bot moves.
const NO_PUSH: &str = "where it would slide away or could not jump, so these hits do not push any";

/// Part of the reason for a push that is left out because of a bot that floats and stands still.
const NEXT_BOT: &str =
    "a push would also move the next bot, and nothing stops one that floats and stands still";

/// A bot that jumps again as soon as it lands.
const ALWAYS_JUMPS: &str = "JumpFrequency=0.5\nMinJumpTime=0.00001\nMaxJumpTime=0.0001";

/// Converts a weapon, a body and a movement profile with these settings, which count more than
/// the common ones.
fn convert_knockback([gun, body, dodge]: [&str; 3]) -> Files {
    let speed = "MaxSpeed=500\n";
    let sections = with(PROFILES, "Gun", gun).replace(speed, &format!("{speed}{body}\n"));
    convert("", &with(&sections, "Dodge", dodge))
}

/// A hit pushes by its damage and the factors of the weapon and the bot. It also lifts a bot
/// off the ground, so one that only walks gets half of the push, one that is nearly always in
/// the air gets all of it, and one that stands still or jumps now and then gets none.
#[test]
fn knockback_is_converted() {
    let sometimes = "JumpFrequency=0.5\nMinJumpTime=0.1\nMaxJumpTime=0.1";
    let [whole, half, none]: [&[&str]; 3] = [&[], &[HALF], &[NO_PUSH]];
    let next: &[&str] = &[NEXT_BOT];
    for (body, dodge, expected, reasons) in [
        ("", "", 0.08, half),
        ("JumpVelocity=0", "JumpFrequency=0.5", 0.08, half),
        ("HasJetpack=true", "", 0.08, half),
        ("Gravity=0", "", 0.32, whole),
        ("IsFlyer=true", "", 0.32, whole),
        ("Gravity=4\nJumpVelocity=1750", ALWAYS_JUMPS, 0.32, whole),
        ("HasJetpack=true", "JumpFrequency=0.5", 0.32, whole),
        ("Gravity=4\nJumpVelocity=2000", sometimes, 0.0, none),
        ("", "JumpFrequency=0.1", 0.0, none),
        ("MaxSpeed=0", "", 0.0, none),
        ("MaxSpeed=0\nGravity=0", "", 0.0, next),
        ("MaxSpeed=0\nIsFlyer=true", "", 0.0, next),
        ("Gravity=0", "ToggleLeftRight=false", 0.0, next),
        ("Gravity=0\nAirControl=0", "", 0.32, whole),
        ("Gravity=0\nAcceleration=0", "", 0.0, next),
        ("IsFlyer=true\nAirControl=0", "", 0.0, next),
        (
            "IsFlyer=true\nFlightObeysPitch=true\nAirControl=0",
            "",
            0.32,
            whole,
        ),
    ] {
        let body = format!("DamageKnockbackFactor=8\n{body}");
        let files = convert_knockback([PUSHING, &body, dodge]);
        assert_knockback(&files, expected, reasons, &format!("{body} {dodge}"));
    }
    let only_air = PUSHING.replace("Factor=1", "Factor=0");
    for (body, dodge, reasons) in [
        ("", "JumpFrequency=0.1", none),
        ("", "", whole),
        ("MaxSpeed=0", "", whole),
    ] {
        let body = format!("DamageKnockbackFactor=8\n{body}");
        let files = convert_knockback([&only_air, &body, dodge]);
        assert_knockback(&files, 0.0, reasons, "a push in the air only");
    }
}

/// A jetpack that a bot uses with all its movement profiles counts as much as with one.
#[test]
fn knockback_with_several_jetpack_profiles_is_converted() {
    let names = "Dodge;Dodge2;Dodge3";
    let sections = PROFILES.replace(
        "DodgeProfileNames=Dodge",
        &format!("DodgeProfileNames={names}"),
    );
    let sections = with(&sections, "Gun", PUSHING);
    let sections = with(
        &sections,
        "Body",
        "DamageKnockbackFactor=8\nHasJetpack=true",
    );
    let jumps = "JumpFrequency=0.5";
    let sections = with(&sections, "Dodge", jumps);
    let others =
        ["Dodge2", "Dodge3"].map(|name| format!("[Dodge Profile]\nName={name}\n{jumps}\n"));
    let files = convert("", &format!("{sections}{}", others.concat()));
    assert_knockback(&files, 0.32, &[], names);
}

/// A bot that only walks and that hits lift off the ground can still turn around there. All
/// others keep how well they move in the air.
#[test]
fn pushed_bots_move_in_the_air() {
    let lifted = "pushes lift it off the ground";
    let pushed = "DamageKnockbackFactor=8";
    let projectile = format!("{PUSHING}\nType=Projectile");
    for (gun, body, dodge, expected) in [
        (PUSHING, pushed, "", 1.0),
        (PUSHING, "DamageKnockbackFactor=0", "", 0.25),
        (PUSHING, "DamageKnockbackFactor=8\nMaxHealth=2", "", 0.25),
        (PUSHING, "DamageKnockbackFactor=8\nGravity=0", "", 0.25),
        (PUSHING, pushed, "JumpFrequency=0.1", 0.25),
        (PUSHING, "DamageKnockbackFactor=8\nMaxSpeed=0", "", 0.25),
        ("FlatKnockbackVertical=40", pushed, "", 0.25),
        (&projectile, pushed, "", 1.0),
        ("", pushed, "", 0.25),
    ] {
        let files = convert_knockback([gun, body, dodge]);
        files.assert_records("Box - A.bot", &[("AirControl", float(expected))]);
        let found = reasons(&files, "[Bot Profile] A");
        let case = format!("{gun} {body} {dodge}: {found}");
        assert_eq!(found.contains(lifted), expected == 1.0, "{case}");
    }
}

/// The push of a bot that a hit kills at once does not matter, and neither does one that
/// does not move it.
#[test]
fn knockback_without_effect_is_left_out() {
    for (body, expected) in [
        ("DamageKnockbackFactor=8\nMaxHealth=2", 0.0),
        ("DamageKnockbackFactor=8\nMaxHealth=2.5", 0.08),
        (
            "DamageKnockbackFactor=8\nMaxHealth=2\nInvincibleBots=true",
            0.08,
        ),
        ("DamageKnockbackFactor=0", 0.0),
    ] {
        let projectile = format!("{PUSHING}\nType=Projectile");
        let explosive = format!(
            "{projectile}\nExplosive=true\nRadius=200\nDamageAtCenter=2\nDamageAtEdge=2\n\
             SelfDamageMultiplier=0"
        );
        for (gun, parts) in [
            (PUSHING, &[HALF][..]),
            (&projectile, &[HALF]),
            (
                &explosive,
                &[HALF, "along the shot and not away from the explosion"],
            ),
        ] {
            let files = convert_knockback([gun, body, ""]);
            let parts = if expected > 0.0 { parts } else { &[] };
            assert_knockback(&files, expected, parts, body);
        }
    }
}

/// A push that does not depend on the damage moves every bot. It is along the shot and not
/// level, and its part upwards is lost.
#[test]
fn level_knockback_is_converted() {
    let level = |min: f64, max: f64| {
        format!("FlatKnockbackHorizontalMin={min}\nFlatKnockbackHorizontal={max}")
    };
    let [along, varies, up] = [
        "along the shot and not level",
        "each hit pushes it equally hard",
        "does not push it up or down",
    ];
    for (gun, expected, reasons) in [
        (level(500.0, 500.0), 2.5, &[HALF, along][..]),
        (level(-5000.0, -5000.0), -25.0, &[HALF, along]),
        (level(100.0, 300.0), 1.0, &[HALF, along, varies]),
        ("FlatKnockbackVertical=40".to_owned(), 0.0, &[up]),
    ] {
        let files = convert_with("Gun", &gun);
        assert_knockback(&files, expected, reasons, &gun);
        let files = convert_knockback([&gun, "Gravity=0", ""]);
        let rest: Vec<_> = reasons.iter().copied().filter(|it| *it != HALF).collect();
        assert_knockback(&files, expected * 2.0, &rest, &gun);
        let files = convert_knockback([&gun, "", "JumpFrequency=0.1"]);
        let lost = if expected == 0.0 { up } else { NO_PUSH };
        assert_knockback(&files, 0.0, &[lost], &gun);
        let files = convert_knockback([&gun, "MaxHealth=1", ""]);
        assert_knockback(&files, 0.0, &[], &gun);
    }
}

/// A hit on the head pushes harder in the source, which is only kept if no other hit counts.
#[test]
fn knockback_of_headshots_is_converted() {
    let gun = format!("{PUSHING}\nHeadshotCapable=true\nHeadshotMultiplier=2.5");
    let lost = "a hit on the head pushes it only as hard as one on the body";
    for (body, expected, reasons) in [
        ("", 0.08, &[HALF][..]),
        ("MainBBHasHead=true", 0.08, &[HALF, lost]),
        ("MainBBHasHead=true\nMaxHealth=5", 0.08, &[HALF]),
        ("MainBBHasHead=true\nHeadshotOnly=true", 0.2, &[HALF]),
        (
            "MainBBHasHead=true\nHeadshotOnly=true\nMaxHealth=5",
            0.0,
            &[],
        ),
    ] {
        let files = convert_knockback([&gun, &format!("DamageKnockbackFactor=8\n{body}"), ""]);
        assert_knockback(&files, expected, reasons, body);
    }
}

/// Bullets that become one also push as hard as one.
#[test]
fn knockback_of_bullets_is_added_up() {
    for (category, expected) in [("FullyAuto", 0.8), ("SemiAuto", 0.08)] {
        let gun = format!("{PUSHING}\nShotsPerClick=10\nCategory={category}");
        let files = convert_knockback([&gun, "DamageKnockbackFactor=8", ""]);
        let expected = [("GroundKnockback", float(expected))];
        files.assert_records("Box - Gun.weap", &expected);
    }
}

/// The most common bot that survives a hit decides how hard all of them are pushed. Every bot
/// that only walks and is pushed can turn around in the air. If any bot floats and stands still,
/// no bot is pushed, whether hits push that one or kill it at once.
#[test]
fn knockback_is_shared() {
    let shared = "all bots are pushed equally hard";
    for (other, expected, reasons, controls) in [
        ("DamageKnockbackFactor=8", 0.08, &[HALF][..], [1.0, 1.0]),
        ("DamageKnockbackFactor=4", 0.04, &[HALF, shared], [1.0, 1.0]),
        ("DamageKnockbackFactor=0", 0.0, &[shared], [0.25, 0.25]),
        (
            "DamageKnockbackFactor=4\nMaxHealth=1",
            0.08,
            &[HALF],
            [1.0, 0.25],
        ),
        (
            "DamageKnockbackFactor=4\nGravity=0",
            0.16,
            &[shared],
            [1.0, 0.25],
        ),
        (
            "DamageKnockbackFactor=8\nMaxSpeed=0",
            0.0,
            &[shared, NO_PUSH],
            [0.25, 0.25],
        ),
        (
            "DamageKnockbackFactor=8\nMaxSpeed=0\nMaxHealth=1",
            0.08,
            &[HALF],
            [1.0, 0.25],
        ),
        (
            "MaxSpeed=0\nGravity=0\nMaxHealth=1",
            0.0,
            &[NEXT_BOT],
            [0.25, 0.25],
        ),
        (
            "DamageKnockbackFactor=4\nMaxSpeed=0\nGravity=0",
            0.0,
            &[NEXT_BOT],
            [0.25, 0.25],
        ),
        (
            "DamageKnockbackFactor=0\nMaxSpeed=0\nGravity=0",
            0.0,
            &[shared],
            [0.25, 0.25],
        ),
    ] {
        let second = "[Bot Profile]\nName=B\nCharacterProfile=Other\nDodgeProfileNames=Dodge\n";
        let second = format!("{second}[Character Profile]\nName=Other\nMaxSpeed=500\n{other}\n");
        let sections = with(PROFILES, "Body", "DamageKnockbackFactor=8");
        let sections = format!("{}{second}", with(&sections, "Gun", PUSHING));
        let files = convert("AddedBots=A.bot;B.bot;B.bot", &sections);
        assert_knockback(&files, expected, reasons, other);
        for (name, control) in ["A", "B"].into_iter().zip(controls) {
            let file = format!("Box - {name}.bot");
            files.assert_records(&file, &[("AirControl", float(control))]);
        }
    }
}

/// A bot that is left out because it is no target does not matter for pushes, even if it floats and
/// stands still.
#[test]
fn knockback_ignores_helpers() {
    let helper = "[Bot Profile]\nName=B\nCharacterProfile=Other\nDisableScoring=true\n\
                  [Character Profile]\nName=Other\nMaxSpeed=0\nGravity=0\n";
    let sections = with(PROFILES, "Body", "DamageKnockbackFactor=8");
    let sections = format!("{}{helper}", with(&sections, "Gun", PUSHING));
    let settings = "InvincibleBots=true\nAddedBots=A.bot;B.bot";
    let files = convert(settings, &sections);
    assert_knockback(&files, 0.08, &[HALF], "a target and a helper");
}

/// A bot that waits for a hit stands still until then, so a push would let it drift if it floats.
#[test]
fn knockback_ends_if_a_floating_bot_waits() {
    for (body, expected, reason) in [
        ("Gravity=0", 0.0, NEXT_BOT),
        ("IsFlyer=true", 0.0, NEXT_BOT),
        ("", 0.08, HALF),
    ] {
        let body = format!("DamageKnockbackFactor=8\n{body}");
        let sections = with(PROFILES, "Body", &body);
        let sections = with(&sections, "A", "StandStillUntilHurt=true");
        let sections = with(&sections, "Dodge", "ToggleLeftRight=true");
        let files = convert("", &with(&sections, "Gun", PUSHING));
        assert_knockback(&files, expected, &[reason], &body);
    }
}

/// Nothing changes how hard a hit pushes between two files of the same game.
#[test]
fn knockback_stays_the_same() {
    let gun = format!(
        "{PUSHING}\nFlatKnockbackHorizontalMin=-3\nFlatKnockbackHorizontal=4\n\
         FlatKnockbackVerticalMin=5\nFlatKnockbackVertical=6"
    );
    let sections = with(PROFILES, "Gun", &gun);
    let sections = with(&sections, "Body", "DamageKnockbackFactor=8\nMaxHealth=1");
    let text = with_plain(&format!(
        "{TOP}\n{sections}[Map Data]\nreflex map version 8"
    ));
    let result = convert::convert(
        &Kovaaks,
        &Kovaaks,
        text.as_bytes(),
        "File",
        "Box",
        &find_nothing,
        Effort::Quick,
    );
    let (new, report) = result.expect("the needed names are there");
    let content = String::from_utf8(new.content).expect("the new file is UTF-8");
    for setting in [
        "\nKnockbackFactor=1.0",
        "\nKnockbackFactorAir=2.0",
        "\nDamageKnockbackFactor=8.0",
        "\nFlatKnockbackHorizontalMin=-3.0",
        "\nFlatKnockbackHorizontal=4.0",
        "\nFlatKnockbackVerticalMin=5.0",
        "\nFlatKnockbackVertical=6.0",
    ] {
        assert!(content.contains(setting), "{setting} in {content}");
    }
    assert_entry(&report, "[Weapon Profile] Gun", Outcome::Converted, "");
}

/// A movement profile that turns a bot around at every hit by the chance 0.4.
const TURNS_AT_HITS: &str = "DamageReactionChangesDirection=true\n\
                             DamageReactionChanceToIgnore=0.6\nDamageReactionCooldown=0.01\n\
                             DamageReactionMinimumDelay=0\nDamageReactionMaximumDelay=0";

/// Part of the reason for a bot that does not react exactly like in the source.
const RANDOM_TURNS: &str = "it changes direction at random hits, without a delay";

/// Asserts the only event of the common bot: it turns around by this chance when it is hit. An
/// empty effect stands for a bot without events.
#[track_caller]
fn assert_turns(files: &Files, effect: &'static str, chance: f32, case: &str) {
    let has_event = !effect.is_empty();
    files.assert_records("Box - A.bot", &[("EnableEvents?", flag(has_event))]);
    if has_event {
        let expected = [
            ("EventsCount", float(1.0)),
            ("EventTrigger_1", text("ON HIT")),
            ("EventTriggered_1", text(effect)),
        ];
        files.assert_records("Box - A.bot", &expected);
        let found = bot_number(files, "EventChance_1");
        assert!((found - chance).abs() < 1e-6, "{found} for {case}");
    }
}

/// Returns a number in the records of the common bot.
#[track_caller]
fn bot_number(files: &Files, key: &str) -> f32 {
    let mut records = files.part("Box - A.bot").records.iter();
    let record = records.find(|record| record.name.to_string() == key);
    match record.expect("the record is there").value {
        Value::Float(chance) => chance,
        _ => panic!("{key} is no number"),
    }
}

/// A bot that reacts to a part of the hits turns around at any hit by a lower chance. That one
/// also counts the reactions that the bot does not finish, because it turns around by itself or
/// reacts again before.
#[test]
fn reactions_to_hits_are_converted() {
    let sideways = "SWITCH DIRECTION (L/R)";
    let forward = "SWITCH DIRECTION (F/B)";
    let slow = "DamageReactionThreshold=50\nDamageReactionResetTimer=0.5\n\
                MinLRTimeChange=1\nMaxLRTimeChange=2.5";
    let late = "MinLRTimeChange=0.4\nMaxLRTimeChange=0.4\nStrafeSwapMinPause=0.1\n\
                StrafeSwapMaxPause=0.1\nDamageReactionCooldown=0.05\n\
                DamageReactionMinimumDelay=0.1\nDamageReactionMaximumDelay=0.1";
    let ahead = "ToggleForwardBack=true\nMinFBTimeChange=1\nMaxFBTimeChange=1\n\
                 DamageReactionMinimumDelay=0.2\nDamageReactionMaximumDelay=0.2\n\
                 DamageReactionCooldown=0.15";
    let both = "DamageReactionChangesDirection=true\nDamageReactionChangesFB=true\n";
    for (gun, dodge, effect, chance) in [
        (
            "DamagePerShot=6\nTimeBetweenShots=0.046",
            format!("DamageReactionChangesDirection=true\n{slow}"),
            sideways,
            0.5 * (1.0 - 0.1875 / 1.75) / 30.0,
        ),
        (
            "",
            format!("DamageReactionChangesDirection=true\n{late}"),
            sideways,
            0.5 * 0.8 * 0.25,
        ),
        (
            "",
            format!("DamageReactionChangesFB=true\n{ahead}"),
            forward,
            0.5 * 0.8 * 0.5 / 3.0,
        ),
        ("", format!("{both}{ahead}\n{late}"), sideways, 0.1),
    ] {
        let sections = with(&with(PROFILES, "Gun", gun), "Dodge", &dodge);
        let files = convert("", &sections);
        assert_turns(&files, effect, chance, &dodge);
        files.assert_section("[Bot Profile] A", Outcome::Approximated, RANDOM_TURNS);
        let section = "[Dodge Profile] Dodge";
        assert_eq!(
            reasons(&files, section),
            reasons(&convert("", PROFILES), section)
        );
    }
}

/// A bot that may turn around at once at every hit does so here too. Each bullet of a shot that
/// does not become one has a part of the chance.
#[test]
fn reactions_to_every_hit_stay_the_same() {
    let effect = "SWITCH DIRECTION (L/R)";
    let both = "ShotsPerClick=2";
    let single = format!("{both}\nCategory=SemiAuto");
    for (gun, chance) in [("", 0.4), (both, 0.4), (&single, 1.0 - 0.6_f32.sqrt())] {
        let sections = with(&with(PROFILES, "Gun", gun), "Dodge", TURNS_AT_HITS);
        let files = convert("", &sections);
        assert_turns(&files, effect, chance, gun);
        let found = reasons(&files, "[Bot Profile] A");
        assert!(!found.contains(RANDOM_TURNS), "{gun}: {found}");
    }
}

/// A bot does not react if a hit kills it, if it does not move that way, if it ignores all hits,
/// if they never do enough damage, or if it always turns around by itself before. That is no
/// loss.
#[test]
fn reactions_without_effect_are_left_out() {
    let delay = "DamageReactionMinimumDelay=2\nDamageReactionMaximumDelay=2";
    let damage = "DamageReactionThreshold=2\nDamageReactionResetTimer=0.05";
    for (settings, body, dodge, is_used) in [
        ("", "", "", true),
        ("", "MaxHealth=1", "", false),
        ("InvincibleBots=true", "MaxHealth=1", "", true),
        ("", "MaxSpeed=0", "", false),
        ("", "", "ToggleLeftRight=false", false),
        ("", "", "DamageReactionChanceToIgnore=1", false),
        ("", "", "DamageReactionTriggersProfileChange=true", false),
        ("", "", damage, false),
        ("", "", "DamageReactionThreshold=1", true),
        ("", "", delay, false),
        ("", "", "DamageReactionChangesDirection=false", false),
    ] {
        let case = format!("{settings} {body} {dodge}");
        let convert = |reaction: &str| {
            let sections = with(PROFILES, "Dodge", &format!("{reaction}\n{dodge}"));
            let speed = "MaxSpeed=500\n";
            let body = sections.replace(speed, &format!("{speed}{body}\n"));
            convert(settings, &body)
        };
        let files = convert(TURNS_AT_HITS);
        files.assert_records("Box - A.bot", &[("EnableEvents?", flag(is_used))]);
        if !is_used {
            let without = convert("");
            for section in ["[Bot Profile] A", "[Dodge Profile] Dodge"] {
                let [found, expected] = [&files, &without].map(|it| entries(&it.report, section));
                assert_eq!(found, expected, "{case}");
            }
        }
    }
}

/// A timer of 0 never ends, so a bot only reacts to one hit in a whole run.
#[test]
fn reactions_only_once_are_reported() {
    let files = convert_with(
        "Dodge",
        &format!("{TURNS_AT_HITS}\nDamageReactionCooldown=0"),
    );
    let once = "it reacts to a hit only once in a whole run, which is left out";
    files.assert_section("[Dodge Profile] Dodge", Outcome::Approximated, once);
    files.assert_records("Box - A.bot", &[("EnableEvents?", flag(false))]);
}

/// A hit that makes a bot take another movement profile has a reason, but only if the bot survives it.
/// If that is because the bot follows the player, the hit also turns it around.
#[test]
fn lost_reactions_to_hits_are_reported() {
    let other = "hits do not make it take another movement profile";
    let change = "DamageReactionTriggersProfileChange=true";
    for (dodge, turns) in [
        (change.to_owned(), false),
        ("TargetStrafeOverride=Mimic".to_owned(), true),
        (format!("{change}\nTargetStrafeOverride=Oppose"), true),
    ] {
        let dodge = format!("{TURNS_AT_HITS}\n{dodge}");
        let sections = two_movement_profiles([&dodge, ""]);
        for (health, is_lost) in [(100, true), (1, false)] {
            let body = format!("MaxHealth={health}");
            let files = convert("", &with(&sections, "Body", &body));
            let has_event = turns && is_lost;
            files.assert_records("Box - A.bot", &[("EnableEvents?", flag(has_event))]);
            let found = reasons(&files, "[Dodge Profile] Dodge");
            assert_eq!(found.contains(other), is_lost, "{dodge}: {found}");
            let found = reasons(&files, "[Bot Profile] A");
            assert_eq!(found.contains("hits"), has_event, "{dodge}: {found}");
        }
    }
    let only_switch = "DamageReactionTriggersProfileChange=true";
    let files = convert("", &two_movement_profiles([only_switch, ""]));
    let found = reasons(&files, "[Dodge Profile] Dodge");
    assert!(!found.contains("hits"), "{found}");
}

/// If a bot always reacts again before it turns around, steady hits do not turn it. That it does
/// so after the last one is lost, unless the first one kills it.
#[test]
fn reactions_after_the_last_hit_are_reported() {
    let reason = "it does not change direction shortly after the last of several hits";
    let dodge = "DamageReactionChangesDirection=true\nDamageReactionChanceToIgnore=0\n\
                 DamageReactionCooldown=0.1";
    let sections = with(PROFILES, "Dodge", dodge);
    for (health, is_lost) in [(100, true), (1, false)] {
        let speed = "MaxSpeed=500\n";
        let body = sections.replace(speed, &format!("{speed}MaxHealth={health}\n"));
        let files = convert("", &body);
        files.assert_records("Box - A.bot", &[("EnableEvents?", flag(false))]);
        let found = reasons(&files, "[Dodge Profile] Dodge");
        assert_eq!(found.contains(reason), is_lost, "{found}");
    }
}

/// Events count for all movement profiles, so a bot turns around by the mean chance of those
/// that move it in these directions, by how long it uses them. Here, the second one is used for
/// three quarters of the time.
#[test]
fn reactions_of_several_profiles_are_mixed() {
    let effects = ["SWITCH DIRECTION (L/R)", "SWITCH DIRECTION (F/B)"];
    let equal = "hits change its direction equally often with each movement profile";
    let only_ahead = "ToggleLeftRight=false\nToggleForwardBack=true";
    let ahead = TURNS_AT_HITS.replace("ChangesDirection", "ChangesFB");
    let ahead = format!("{ahead}\n{only_ahead}");
    for (other, chances, differs) in [
        (TURNS_AT_HITS, &[0.4][..], false),
        ("", &[0.1], true),
        (only_ahead, &[0.4], false),
        (&ahead, &[0.4, 0.4], false),
    ] {
        let files = convert("", &two_movement_profiles([TURNS_AT_HITS, other]));
        files.assert_records(
            "Box - A.bot",
            &[("EventsCount", float(chances.len() as f32))],
        );
        let keys = ["EventTriggered_1", "EventTriggered_2"];
        let chance_keys = ["EventChance_1", "EventChance_2"];
        for (index, chance) in chances.iter().enumerate() {
            files.assert_records("Box - A.bot", &[(keys[index], text(effects[index]))]);
            let found = bot_number(&files, chance_keys[index]);
            assert!((found - chance).abs() < 1e-6, "{found} for {other}");
        }
        let found = reasons(&files, "[Bot Profile] A");
        assert_eq!(found.contains(equal), differs, "{other}: {found}");
    }
}

/// The events for hits come after those for jumps. Reading the new files gives the same jumps
/// and reactions.
#[test]
fn reactions_share_the_events_with_jumps() {
    let body = "JumpVelocity=300\nAirJumpCount=3\nAirJumpVelocity=230";
    let jumps = "JumpFrequency=0.2\nMinJumpTime=0.1\nMaxJumpTime=0.1";
    let dodge = format!("{TURNS_AT_HITS}\n{jumps}");
    let sections = with(&with(PROFILES, "Body", body), "Dodge", &dodge);
    let expected = [
        ("EventsCount", float(2.0)),
        ("EventTrigger_1", text("ON JUMP")),
        ("EventTrigger_2", text("ON HIT")),
        ("EventTriggered_2", text("SWITCH DIRECTION (L/R)")),
    ];
    convert("", &sections).assert_records("Box - A.bot", &expected);
    let text = format!("{TOP}{sections}[Map Data]\nreflex map version 8");
    let bot = read_back(&text).bots.value.kinds.remove(0).profile;
    let bot = bot.expect("the bot is there").value;
    assert_eq!(bot.character.movement.jump_speed, Range::new(300.0, 300.0));
    let pattern = &bot.patterns[0].value;
    assert!(pattern.jumps.is_some());
    let reaction = pattern.reaction.expect("the bot reacts");
    assert_eq!(reaction.change, Change::Sideways);
    assert!((reaction.chance - 0.4).abs() < 1e-6, "{reaction:?}");
}

/// Nothing changes how a bot reacts to hits between two files of the same game, but it no longer
/// follows the player.
#[test]
fn reactions_to_hits_stay_the_same() {
    let numbers = "DamageReactionChanceToIgnore=0.75\nDamageReactionMinimumDelay=0.1\n\
                   DamageReactionMaximumDelay=0.2\nDamageReactionCooldown=2\n\
                   DamageReactionThreshold=40\nDamageReactionResetTimer=0.3";
    let [direction, ahead, change] = ["ChangesDirection", "ChangesFB", "TriggersProfileChange"]
        .map(|end| format!("DamageReaction{end}=true"));
    let lost = "because it does not follow the player's movement";
    for (switches, is_kept) in [
        (direction.clone(), true),
        (format!("{ahead}\nToggleForwardBack=true"), true),
        (format!("{direction}\n{change}"), true),
        (format!("{direction}\nTargetStrafeOverride=Mimic"), false),
    ] {
        let dodge = format!("{switches}\n{numbers}");
        let sections = two_movement_profiles([&dodge, ""]);
        let text = format!("{TOP}{sections}[Map Data]\nreflex map version 8");
        let result = convert::convert(
            &Kovaaks,
            &Kovaaks,
            text.as_bytes(),
            "File",
            "Box",
            &find_nothing,
            Effort::Quick,
        );
        let (new, report) = result.expect("the needed names are there");
        let content = String::from_utf8(new.content).expect("the new file is UTF-8");
        let scenario = Kovaaks.read(content.as_bytes(), "File", &find_nothing);
        let [before, after] = [
            Kovaaks.read(text.as_bytes(), "File", &find_nothing),
            scenario,
        ]
        .map(|found| {
            let mut scenario = found.expect("the file is valid").0;
            let bot = scenario.bots.value.kinds.remove(0).profile;
            bot.expect("the bot is there").value.patterns[0]
                .value
                .reaction
        });
        assert!(before.is_some(), "{switches}");
        assert_eq!(after == before, is_kept, "{switches}: {after:?}");
        let found = entries(&report, "[Dodge Profile] Dodge");
        assert_eq!(found[0].1.contains(lost), !is_kept, "{report}");
    }
}

/// Names of the events that stop a bot when it appears, and that let it go at the first hit.
const WAITING: [[&str; 2]; 2] = [["ON SPAWN", "SPEED UP/DOWN"], ["ON HIT", "SPEED UP/DOWN"]];

/// Names of those that also do so for its flight up and down.
const WAITING_IN_FLIGHT: [[&str; 2]; 4] = [
    WAITING[0],
    WAITING[1],
    ["ON SPAWN", "SPEED UP/DOWN (FLY)"],
    ["ON HIT", "SPEED UP/DOWN (FLY)"],
];

/// Part of the reason for a bot that does not wait with everything.
const EARLY: &str = "it also jumps or flies up and down before the first hit";

/// Asserts the names of all events of the common bot in their order.
#[track_caller]
fn assert_events(files: &Files, expected: &[[&'static str; 2]]) {
    let has_events = [("EnableEvents?", flag(!expected.is_empty()))];
    files.assert_records("Box - A.bot", &has_events);
    for (number, [trigger, effect]) in (1..).zip(expected) {
        let [trigger_key, effect_key] =
            ["Trigger", "Triggered"].map(|end| format!("Event{end}_{number}"));
        let expected = [
            ("EventsCount", float(expected.len() as f32)),
            (trigger_key.as_str(), text(trigger)),
            (effect_key.as_str(), text(effect)),
        ];
        files.assert_records("Box - A.bot", &expected);
    }
}

/// A bot that waits until it is hurt is stopped when it appears, and gets its speed at each hit.
/// It only needs the first event if a hit always kills it, and none if it does not walk.
#[test]
fn waiting_bots_are_converted() {
    let files = convert_with("A", "StandStillUntilHurt=true");
    let expected = [
        ("EventChance_1", float(1.0)),
        ("EventIsRandomized_1?", flag(false)),
        ("EventPowerMin_1", float(0.0)),
        ("EventPowerMax_1", float(0.0)),
        ("EventChance_2", float(1.0)),
        ("EventIsRandomized_2?", flag(false)),
        ("EventPowerMin_2", float(1.0)),
        ("EventPowerMax_2", float(1.0)),
    ];
    files.assert_records("Box - A.bot", &expected);
    let flies = "JumpFrequency=0.5\nCrouchInAirFrequency=0.5";
    let sections = with(PROFILES, "A", "StandStillUntilHurt=true");
    for (body, dodge, events, is_early) in [
        ("", "", &WAITING[..], false),
        ("MaxHealth=1", "", &WAITING[..1], false),
        ("MaxSpeed=0", "", &[], false),
        ("", "ToggleLeftRight=false", &[], false),
        ("", "JumpFrequency=0.1", &WAITING, true),
        ("MaxSpeed=0", "JumpFrequency=0.1", &[], true),
        ("IsFlyer=true", flies, &WAITING_IN_FLIGHT, false),
    ] {
        let speed = "MaxSpeed=500\n";
        let sections = sections.replace(speed, &format!("{speed}{body}\n"));
        let files = convert("", &with(&sections, "Dodge", dodge));
        assert_events(&files, events);
        let found = reasons(&files, "[Bot Profile] A");
        assert_eq!(found.contains(EARLY), is_early, "{body} {dodge}: {found}");
    }
}

/// A bot that waits and always begins in the same direction first gets a short movement profile without one,
/// so that the end of its last life does not count (docs/porting-followup.md, C-078). One that does not wait
/// gets a line in the report instead, and one with a random direction needs neither.
#[test]
fn first_directions_survive_a_restart() {
    let waits = "StandStillUntilHurt=true";
    let same = "ToggleLeftRight=true\nInitialLeftRightStrafeResetBehavior=EverySpawn";
    let random = "ToggleLeftRight=true\nInitialRightMovementState=Random";
    let lost = "it may begin in the other direction after a life that ended close to a wall";
    for (body, dodge, is_fresh, is_lost) in [
        (waits, same, true, false),
        (waits, random, false, false),
        ("", same, false, true),
        ("", random, false, false),
    ] {
        let sections = with(PROFILES, "A", body);
        let files = convert("", &with(&sections, "Dodge", dodge));
        let count = if is_fresh { 2.0 } else { 1.0 };
        let expected = [
            ("MovementProfilesCount", float(count)),
            ("SwapMovementProfiles?", flag(is_fresh)),
            ("CycleMovementProfiles?", flag(is_fresh)),
            ("RandomizeProfileOnSpawn?", flag(false)),
        ];
        files.assert_records("Box - A.bot", &expected);
        let report = files.report.to_string();
        assert_eq!(report.contains(lost), is_lost, "{body} {dodge}: {report}");
    }
}

/// The files of a movement profile with a short one before it.
const DODGES: [&str; 2] = ["Box - Dodge.lmp", "Box - Dodge Start.lmp"];

/// The short movement profile before the first direction has no direction, the other one never ends, and
/// neither of this comes back as a movement profile of its own.
#[test]
fn short_first_profiles_do_not_come_back() {
    let dodge = "ToggleLeftRight=true\nInitialLeftRightStrafeResetBehavior=EverySpawn";
    let sections = with(PROFILES, "A", "StandStillUntilHurt=true");
    let sections = with(&sections, "Dodge", dodge);
    let files = convert("", &sections);
    let expected = [
        ("FinishDodgeBeforeSwap?", flag(false)),
        ("MovementProfile01", text("Box - Dodge Start")),
        ("MovementProfile01OverrideSwapTime", flag(true)),
        ("MovementProfile01SwapTimeMin", float(0.1)),
        ("MovementProfile01SwapTimeMax", float(0.1)),
        ("MovementProfile02", text("Box - Dodge")),
        ("MovementProfile02OverrideSwapTime", flag(true)),
        ("MovementProfile02SwapTimeMin", float(99_999.0)),
        ("MovementProfile02SwapTimeMax", float(99_999.0)),
    ];
    files.assert_records("Box - A.bot", &expected);
    let still = ["LeftWeight", "RightWeight", "ForwardWeight", "BackWeight"];
    files.assert_records("Box - Dodge Start.lmp", &still.map(|key| (key, float(0.0))));
    files.assert_records("Box - Dodge.lmp", &[("RightWeight", float(1.0))]);
    let scenario = read_back(&format!("{TOP}{sections}[Map Data]\nreflex map version 8"));
    let bot = scenario.bots.value.kinds[0].profile.clone();
    let bot = bot.expect("the bot is there").value;
    assert_eq!(bot.patterns.len(), 1);
    assert_eq!(bot.patterns[0].sources, DODGES);
    assert!(bot.waits && !bot.patterns_in_order);
    assert!(bot.patterns[0].value.first.sideways.is_some());
}

/// A bot has five events. If it needs six, hits only turn it around between left and right.
#[test]
fn waiting_counts_more_than_turning_around() {
    let body =
        "AbilityProfileNames=Dash.abilmov\nJumpVelocity=300\nAirJumpCount=3\nAirJumpVelocity=230";
    let push = format!("[Movement Ability Profile]\nName=Dash\n{BOOST}\nAIUseInAir=true\n");
    let ahead = TURNS_AT_HITS.replace("ChangesDirection", "ChangesFB");
    let ahead = format!("{ahead}\nToggleForwardBack=true");
    let [jumps, turns, turns_ahead] = [
        [["TIMER", "JUMP (IN AIR)"], ["ON JUMP", "JUMP"]],
        [["ON HIT", "SWITCH DIRECTION (L/R)"]; 2],
        [["ON HIT", "SWITCH DIRECTION (F/B)"]; 2],
    ];
    let needed = [&jumps[..], &WAITING, &turns[..1], &turns_ahead[..1]].concat();
    for (other, count) in [("", 5), (ahead.as_str(), 6)] {
        let other = format!("{other}\nJumpFrequency=0.2\nMinJumpTime=0.1\nMaxJumpTime=0.1");
        let sections = two_movement_profiles([TURNS_AT_HITS, &other]);
        let sections = with(&sections, "A", "StandStillUntilHurt=true");
        let sections = format!("{}{push}", with(&sections, "Body", body));
        let files = convert("", &sections);
        assert_events(&files, &needed[..5]);
        let found = reasons(&files, "[Bot Profile] A");
        let is_lost = found.contains("bot has at most 5 events");
        assert_eq!(is_lost, count > 5, "{other}: {found}");
    }
}

/// Part of the reason for a weapon whose targets do not get their speed back evenly.
const AT_ONCE: &str = "its whole speed comes back at once";

/// Each hit takes a part of the speed that is left, which then comes back evenly. The new weapon
/// has the speed that is left after many shots, for half of the time. One that stops a bot does
/// nothing else. If no bot can show it, nothing is written or said.
#[test]
fn slowing_hits_are_converted() {
    let slow = "TaggingDuration=1\nTaggingHitFactor=0.5\nTaggingMaxFactor=0.4";
    let steady = "TaggingDuration=2\nTaggingHitFactor=0.85\nTaggingMaxFactor=0.5";
    for (gun, body, expected, is_gradual) in [
        (
            &format!("{steady}\nTimeBetweenShots=0.0116"),
            "",
            Some([0.5, 1.0]),
            true,
        ),
        (
            &format!("{slow}\nTimeBetweenShots=1.2"),
            "",
            Some([0.5, 0.5]),
            true,
        ),
        (
            &format!("{steady}\nTaggingMaxFactor=0.1\nTimeBetweenShots=1"),
            "",
            Some([0.739_130_44, 1.0]),
            true,
        ),
        (
            &format!("{slow}\nStunDuration=0.3"),
            "",
            Some([0.0, 0.3]),
            true,
        ),
        (&"StunDuration=0.3".to_owned(), "", Some([0.0, 0.3]), false),
        (&format!("{slow}\nTaggingDuration=0"), "", None, false),
        (&format!("{slow}\nTaggingHitFactor=1"), "", None, false),
        (&format!("{slow}\nTaggingMaxFactor=1"), "", None, false),
        (&slow.to_owned(), "MaxHealth=1", None, false),
        (&slow.to_owned(), "MaxSpeed=0", None, false),
    ] {
        let files = convert_knockback([gun, body, ""]);
        let mut records = vec![("SlowEnemyOnHit?", flag(expected.is_some()))];
        if let Some([amount, time]) = expected {
            records.push(("SlowEnemyOnHitAmount", float(amount)));
            records.push(("SlowEnemyOnHitDuration", float(time)));
        }
        files.assert_records("Box - Gun.weap", &records);
        let found = reasons(&files, "[Weapon Profile] Gun");
        assert_eq!(found.contains(AT_ONCE), is_gradual, "{gun} {body}: {found}");
    }
}

/// Hits that slow down every bot.
const SLOWING: &str = "TaggingDuration=1\nTaggingHitFactor=0.5\nTaggingMaxFactor=0.4";

/// The event that gives a bot its whole speed when it appears.
const WHOLE_SPEED: [&str; 2] = ["ON SPAWN", "SPEED UP/DOWN"];

/// A bot that hits slow down gets its whole speed when it appears again. One that waits for a hit
/// stops then, and one that stays where it is has no speed.
#[test]
fn slowed_bots_appear_with_their_whole_speed() {
    let waits = "StandStillUntilHurt=true";
    for (gun, bot, body, events) in [
        (SLOWING, "", "", &[WHOLE_SPEED][..]),
        ("", "", "", &[]),
        (SLOWING, "", "MaxSpeed=0", &[]),
        (SLOWING, waits, "", &WAITING),
    ] {
        let speed = "MaxSpeed=500\n";
        let sections = PROFILES.replace(speed, &format!("{speed}{body}\n"));
        let files = convert("", &with(&with(&sections, "A", bot), "Gun", gun));
        assert_events(&files, events);
    }
    let files = convert_knockback([SLOWING, "", ""]);
    files.assert_records("Box - A.bot", &[("EventPowerMin_1", float(1.0))]);
}

/// The event for the whole speed has a place next to one for jumps off the ground and two for turns at
/// hits.
#[test]
fn whole_speed_fits_with_all_other_events() {
    let often = "JumpFrequency=0.2\nMinJumpTime=0.1\nMaxJumpTime=0.1";
    let ahead = TURNS_AT_HITS.replace("ChangesDirection", "ChangesFB");
    let ahead = format!("{ahead}\nToggleForwardBack=true\n{often}");
    let sections = two_movement_profiles([TURNS_AT_HITS, &ahead]);
    let body = "JumpVelocity=300\nAirJumpCount=3\nAirJumpVelocity=230";
    let files = convert("", &with(&with(&sections, "Body", body), "Gun", SLOWING));
    let expected = [
        ["ON JUMP", "JUMP"],
        WHOLE_SPEED,
        ["ON HIT", "SWITCH DIRECTION (L/R)"],
        ["ON HIT", "SWITCH DIRECTION (F/B)"],
    ];
    assert_events(&files, &expected);
    let found = reasons(&files, "[Bot Profile] A");
    assert!(!found.contains("bot has at most 5 events"), "{found}");
}

/// Hits do to a bot without any others what they do to a target, also if it gives no points and
/// cannot be hurt.
#[test]
fn bots_without_targets_are_no_helpers() {
    let gun = with(PROFILES, "Gun", "StunDuration=0.3");
    let helper = with(&gun, "A", "DisableScoring=true");
    let target = "[Bot Profile]\nName=B\nCharacterProfile=Still\n[Character Profile]\nName=Still\n";
    for (bots, is_slowed) in [("A.bot", true), ("A.bot;B.bot", false)] {
        let settings = format!("InvincibleBots=true\nAddedBots={bots}");
        let files = convert(&settings, &format!("{helper}{target}"));
        files.assert_records("Box - Gun.weap", &[("SlowEnemyOnHit?", flag(is_slowed))]);
    }
}

/// A hit that stops a bot does not keep it from jumping, which matters if it survives.
#[test]
fn stopped_bots_still_jump() {
    let reason = "a hit that stops a bot does not keep it from jumping";
    for (body, dodge, is_lost) in [
        ("", "", false),
        ("", "JumpFrequency=0.1", true),
        ("MaxSpeed=0", "JumpFrequency=0.1", true),
        ("MaxHealth=1", "JumpFrequency=0.1", false),
    ] {
        let files = convert_knockback(["StunDuration=0.3", body, dodge]);
        let found = reasons(&files, "[Weapon Profile] Gun");
        assert_eq!(found.contains(reason), is_lost, "{body} {dodge}: {found}");
    }
}

/// Each hit gives a bot that waited its whole speed, so no hit can slow it down.
#[test]
fn waiting_bots_are_not_slowed() {
    let reason = "hits do not slow it down";
    let slow = "TaggingDuration=1\nTaggingHitFactor=0.5\nTaggingMaxFactor=0.4";
    let waits = "StandStillUntilHurt=true";
    for (bot, gun, body, is_lost) in [
        (waits, slow, "", true),
        (waits, "StunDuration=1", "", true),
        (waits, slow, "MaxHealth=1", false),
        (waits, "", "", false),
        ("", slow, "", false),
    ] {
        let speed = "MaxSpeed=500\n";
        let sections = PROFILES.replace(speed, &format!("{speed}{body}\n"));
        let files = convert("", &with(&with(&sections, "A", bot), "Gun", gun));
        let found = reasons(&files, "[Bot Profile] A");
        assert_eq!(found.contains(reason), is_lost, "{bot} {gun}: {found}");
    }
}

/// Reading the new files gives a bot that waits, and a weapon whose hits leave the same speed.
/// Nothing changes between two files of the same game.
#[test]
fn waiting_and_slowing_come_back() {
    let gun = "TaggingDuration=2\nTaggingHitFactor=0.85\nTaggingMaxFactor=0.5\nStunDuration=0";
    let sections = with(PROFILES, "A", "StandStillUntilHurt=true");
    let sections = with(&sections, "Gun", gun);
    let text = format!("{TOP}{sections}[Map Data]\nreflex map version 8");
    let same = Kovaaks.read(text.as_bytes(), "File", &find_nothing);
    let same = same.expect("the file is valid").0;
    for (scenario, factor) in [(same, "0.85"), (read_back(&text), "0.5")] {
        let new = Kovaaks.write(&scenario, Effort::Quick.into(), &mut Report::default());
        let content = new.expect("the scenario can be written").content;
        let content = String::from_utf8(content).expect("the new file is UTF-8");
        for setting in [
            "StandStillUntilHurt=true",
            "StunDuration=0.0",
            "TaggingDuration=2.0",
            "TaggingMaxFactor=0.5",
            &format!("TaggingHitFactor={factor}"),
        ] {
            assert!(content.contains(&format!("\n{setting}")), "{setting}");
        }
    }
}

/// What a profile loses is in its entry.
#[test]
fn lost_settings_are_reported() {
    let distance = "bullets go on forever";
    for (name, setting, reason) in [
        ("Gun", "MaxHitscanRange=2000", distance),
        (
            "Gun",
            "DamageFalloffStartDistance=900\nDamageAtMaxRange=0.5",
            distance,
        ),
        ("Gun", "Category=Charge", "instead of charging"),
        ("Gun", "IsBurstWeapon=true", "burst fire"),
        ("Gun", "TimeBetweenShots=soon", "unusable number"),
        ("Gun", "Mystery=1", "a setting that is not known"),
    ] {
        let files = convert_with(name, setting);
        let kind = match name {
            "Gun" => "Weapon",
            "A" => "Bot",
            "Body" | "Me" => "Character",
            _ => "Dodge",
        };
        let section = format!("[{kind} Profile] {name}");
        files.assert_section(&section, Outcome::Approximated, reason);
    }
}

/// Bots that only appear where the player looks do so if none of them ever dies, and else the report says that they appear anywhere (0x14111a7a0 of
/// 3.9.16).
#[test]
fn bots_appear_where_the_player_looks() {
    let sections = with(
        PROFILES,
        "Me",
        "BlockSpawnDistance=9999\nBlockSpawnFOV=170\nInvertBlockedSpawn=true",
    );
    let reason = "not only where the player looks";
    convert("", &sections).assert_section("[Map Data]", Outcome::Approximated, reason);
    let files = convert("InvincibleBots=true", &sections);
    assert!(!reasons(&files, "[Map Data]").contains(reason));
}

/// A new map without the spawn points that the player does not see at the start has a note about that, which says how many are left. It has none if all are left, or if bots can die.
#[test]
fn spawn_points_in_the_view_have_a_note() {
    let sections = with(
        PROFILES,
        "Me",
        "BlockSpawnDistance=9999\nBlockSpawnFOV=20\nInvertBlockedSpawn=true",
    );
    let points =
        [(1, 2000), (2, 1000), (2, 3000)].map(|(team, ahead)| spawn_point(team, ahead, 100));
    let converted = |points: &[String], is_invincible: bool| {
        let text = place_text(&sections, &points.join(","));
        convert_text(&text.replace(
            "PlayerTeam=1\n",
            &format!("PlayerTeam=1\nInvincibleBots={is_invincible}\n"),
        ))
    };
    let files = converted(&points, true);
    let text = note(&files.report, "view-at-start")
        .expect("the map has fewer points")
        .to_string();
    for part in [
        "up to 20° to each side",
        "farther away than 9999 cm",
        "2 places",
        "1 of 2 spawn points",
    ] {
        assert!(text.contains(part), "{part} in {text}");
    }
    let ahead = [points[0].clone(), points[2].clone()];
    for files in [converted(&points, false), converted(&ahead, true)] {
        assert_eq!(note(&files.report, "view-at-start"), None);
    }
}

/// Bots only shoot if they aim, use weapons and have some, and if they may shoot at any angle with the
/// way to aim that belongs to the weapon. A bot that never shoots has no note about that.
#[test]
fn only_bots_with_weapons_shoot() {
    let aim = "[Aim Profile]\nName=Aim\n[Aim Profile]\nName=Never\nShootFOV=0\n";
    let armed = |guns| PROFILES.replace("MaxSpeed=500", &format!("WeaponProfileNames={guns}"));
    let never = "true\nAimingProfileNames=Never;Aim";
    for (sections, uses, shoots) in [
        (armed("Gun"), "true", true),
        (armed("Gun"), "true\nNoAiming=true", false),
        (armed("Gun"), "false", false),
        (armed("Gun"), never, false),
        (armed("Gun;Gun"), never, true),
        (PROFILES.to_owned(), "true", false),
    ] {
        let sections = with(&sections, "A", &format!("UseWeapons={uses}"));
        let files = convert("", &format!("{sections}{aim}"));
        files.assert_records("Box - A.bot", &[("CanShoot?", flag(shoots))]);
        assert!(!reasons(&files, "[Bot Profile] A").contains("shoot"));
    }
}

/// Converts a bot with a weapon and a way to aim. The other settings are for the scenario, the bot,
/// its weapon and its way to aim.
fn convert_armed([top, bot, weapon, aim]: [&str; 4]) -> Files {
    let sections = PROFILES.replace("MaxSpeed=500", "WeaponProfileNames=Shots");
    let bot = format!("UseWeapons=true\nAimingProfileNames=Aim\n{bot}");
    let sections = with(&sections, "A", &bot);
    let own = format!("[Weapon Profile]\nName=Shots\n{weapon}\n[Aim Profile]\nName=Aim\n{aim}\n");
    convert(top, &format!("{sections}{own}"))
}

/// A way to aim without any error.
const EXACT: &str = "TrackError=0\nFlickError=0\nMaxError=0";

/// A bot shoots its weapon at the player, with all bullets in one, and always hits if it aims without
/// an error. Nobody knows how often others hit.
#[test]
fn bots_shoot_at_the_player() {
    let weapon = "DamagePerShot=4\nShotsPerClick=3\nTimeBetweenShots=0.05\nCategory=SemiAuto";
    let shots = "[Weapon Profile] Shots";
    for (aim, accuracy, reason) in [
        (EXACT, 100.0, "each shot hits"),
        ("AimingStyle=Simple\nTrackError=3", 100.0, "each shot hits"),
        ("TrackError=3\nFlickError=0\nMaxError=0", 35.0, "a guess"),
        ("", 35.0, "a guess"),
    ] {
        let files = convert_armed(["", "", weapon, aim]);
        files.assert_records(
            "Box - Shots.weap",
            &[
                ("WeaponCategory", text("FULL AUTO")),
                ("FireRate", float(1200.0)),
                ("BulletsPerShot", float(1.0)),
                ("BodyDamage", float(12.0)),
                ("Spread", float(0.0)),
            ],
        );
        files.assert_records(
            "Box - A.bot",
            &[
                ("CanShoot?", flag(true)),
                ("Weapon", text("Box - Shots")),
                ("AverageAccuracy", float(accuracy)),
                ("AverageCritRate", float(0.0)),
            ],
        );
        files.assert_section(shots, Outcome::Approximated, reason);
    }
    let late = format!("{EXACT}\nMinReactionTime=0.1\nMaxReactionTime=0.2");
    let files = convert_armed(["", "", weapon, &late]);
    files.assert_section(shots, Outcome::Approximated, "without time to react");
}

/// The shots of a bot matter if they hurt the player, cost points or push a player who can walk.
/// Without any of that, the bot does not shoot.
#[test]
fn only_shots_that_matter_are_converted() {
    let invincible = "InvinciblePlayer=true";
    let costs = "InvinciblePlayer=true\nScoreLossPerDamageTaken=1";
    let push = "DamagePerShot=0\nFlatKnockbackHorizontalMin=300\nFlatKnockbackHorizontal=300";
    for (top, weapon, matters) in [
        ("", "DamagePerShot=5", true),
        ("", "DamagePerShot=0", false),
        (invincible, "DamagePerShot=5", false),
        (costs, "DamagePerShot=5", true),
        (invincible, push, false),
    ] {
        let files = convert_armed([top, "", weapon, EXACT]);
        files.assert_records("Box - A.bot", &[("CanShoot?", flag(matters))]);
    }
}

/// Shots that do not go at the body of the player are lost, and so are those that stay with the bot.
#[test]
fn shots_beside_the_player_are_reported() {
    let slow = "Type=Projectile\nDamagePerShot=5\nMuzzleVelocityMin=X=25 Y=0 Z=0\n\
                MuzzleVelocityMax=X=25 Y=0 Z=0";
    let above = format!("{EXACT}\nVerticalAimOffset=-1000");
    for (weapon, aim, reason) in [
        (
            "DamagePerShot=5",
            above.as_str(),
            "above or below the player",
        ),
        (slow, EXACT, "hardly leave it"),
    ] {
        let files = convert_armed(["", "", weapon, aim]);
        files.assert_records("Box - A.bot", &[("CanShoot?", flag(false))]);
        assert!(reasons(&files, "[Bot Profile] A").contains(reason));
        files.assert_section("[Aim Profile] Aim", Outcome::NotConverted, reason);
    }
}

/// Returns the common profiles with settings of the bot's body that count instead of others.
fn with_body(settings: &str) -> String {
    PROFILES.replace("MaxSpeed=500", &format!("MaxSpeed=500\n{settings}"))
}

/// Friction in the air only matters for characters that float or fly. A stronger acceleration turns bots
/// around instead. One that flies with `FlightObeysPitch` only slows down with it while it pauses.
#[test]
fn friction_in_the_air_matters_there() {
    let pauses = "ToggleLeftRight=true\nStrafeSwapMaxPause=1";
    let [none, turns, drifts, both] = [[false, false], [true, false], [false, true], [true, true]];
    for (name, body, dodge, expected) in [
        ("Body", "DamageKnockbackFactor=0", "", none),
        ("Body", "JumpVelocity=800", "JumpFrequency=1", none),
        ("Body", "Gravity=0", "", turns),
        ("Body", "Gravity=0", pauses, both),
        ("Body", "Gravity=0\nAirControl=0", "", drifts),
        ("Body", "Gravity=0\nMaxSpeed=0", "", none),
        ("Body", "DamageKnockbackFactor=1", "", none),
        ("Body", "IsFlyer=true", "ToggleLeftRight=true", turns),
        ("Body", "IsFlyer=true", pauses, both),
        (
            "Body",
            "IsFlyer=true\nFlightObeysPitch=true",
            "ToggleLeftRight=true",
            none,
        ),
        (
            "Body",
            "IsFlyer=true\nFlightObeysPitch=true",
            pauses,
            drifts,
        ),
        ("Me", "", "", none),
        ("Me", "MaxSpeed=600\nJumpVelocity=0", "", none),
        ("Me", "MaxSpeed=600\nJumpVelocity=800", "", none),
        ("Me", "MaxSpeed=600\nGravity=0", "", drifts),
    ] {
        let body = format!("AerialFriction=2\nUseAerialVerticalFriction=true\n{body}");
        let sections = match name {
            "Me" => with(PROFILES, name, &body),
            _ => with_body(&body),
        };
        let files = convert("", &with(&sections, "Dodge", dodge));
        let section = if name == "Me" { "Character" } else { "Bot" };
        let section = format!(
            "[{section} Profile] {}",
            if name == "Me" { "Me" } else { "A" }
        );
        let reasons = reasons(&files, &section);
        let found = ["instead of friction in the air", "does not slow it down"];
        let found = found.map(|reason| reasons.contains(reason));
        assert_eq!(found, expected, "{body} {dodge}: {reasons}");
    }
}

/// A bot with friction in the air first gets more control there. If that is already whole, its
/// acceleration grows, and it keeps its turns and its stops on the ground with less friction.
#[test]
fn acceleration_replaces_friction_in_the_air() {
    let body = "MaxSpeed=800\nAcceleration=4000\nFriction=4\nBrakingFrictionFactor=2\n\
                AerialFriction=1\nGravity=0";
    for (control, expected) in [
        ("0.5", [4000.0, 4.0, 1.0, 0.6067]),
        ("1", [4471.9, 2.3066, 4.0 / 2.3066, 1.0]),
    ] {
        let body = format!("{body}\nAirControl={control}");
        let files = convert("", &PROFILES.replace("MaxSpeed=500", &body));
        let bot = files.part("Box - A.bot");
        let names = [
            "MovementAcceleration",
            "GroundFriction",
            "BrakingFriction",
            "AirControl",
        ];
        let found = names.map(|name| {
            let record = bot.records.iter().find(|it| it.name.to_string() == name);
            match record.map(|it| &it.value) {
                Some(Value::Float(number)) => f64::from(*number),
                other => panic!("{name}: {other:?}"),
            }
        });
        let is_near = |(one, other): (&f64, &f64)| (one / other - 1.0).abs() < 1e-3;
        assert!(
            found.iter().zip(&expected).all(is_near),
            "{control}: {found:?}"
        );
    }
}

/// A weapon can only change the speed of a player who walks.
#[test]
fn weapons_slow_down_players_who_walk() {
    for (player, is_lost) in [("", false), ("MaxSpeed=600", true)] {
        let sections = with(PROFILES, "Gun", "MaxSpeedModifier=0.5");
        let files = convert("", &with(&sections, "Me", player));
        let reasons = reasons(&files, "[Weapon Profile] Gun");
        let found = reasons.contains("changes the player's speed");
        assert_eq!(found, is_lost, "{player}: {reasons}");
    }
}

/// The weights of a bot's directions give the first one, which it takes in each life. One that dies and
/// only starts its first life with it gets a random one, unless it never turns around.
#[test]
fn first_directions_are_converted() {
    let sideways = "ToggleLeftRight=true";
    let ahead = "ToggleLeftRight=false\nToggleForwardBack=true";
    let both = "ToggleLeftRight=true\nToggleForwardBack=true";
    let each_life = "InitialLeftRightStrafeResetBehavior=EverySpawn\n\
                     InitialForwardBackStrafeResetBehavior=EverySpawn";
    let left = "InitialRightMovementState=Left";
    let random = "InitialRightMovementState=Random";
    let immortal = "InvincibleBots=true";
    let long = "MinFBTimeChange=100\nMaxFBTimeChange=1000";
    let turned =
        "DamageReactionChangesFB=true\nDamageReactionChanceToIgnore=0\nDamageReactionCooldown=1";
    let equal = [1.0, 1.0, 0.0, 0.0];
    for (top, body, dodge, weights, is_lost) in [
        ("", "", sideways.to_owned(), equal, true),
        ("", "MaxSpeed=0", sideways.to_owned(), equal, false),
        ("", "", format!("{sideways}\n{random}"), equal, false),
        (
            "",
            "",
            format!("{sideways}\n{each_life}"),
            [0.0, 1.0, 0.0, 0.0],
            false,
        ),
        (
            "",
            "",
            format!("{sideways}\n{left}\n{each_life}"),
            [1.0, 0.0, 0.0, 0.0],
            false,
        ),
        (
            immortal,
            "",
            format!("{sideways}\n{left}"),
            [1.0, 0.0, 0.0, 0.0],
            false,
        ),
        (
            "",
            "",
            format!("{ahead}\n{each_life}"),
            [0.0, 0.0, 1.0, 0.0],
            false,
        ),
        (
            "",
            "",
            format!("{ahead}\nInitialForwardMovementState=Back\n{each_life}"),
            [0.0, 0.0, 0.0, 1.0],
            false,
        ),
        (
            "",
            "",
            format!("{both}\n{each_life}"),
            [0.0, 1e-3, 1.0, 0.0],
            false,
        ),
        (
            "",
            "",
            format!("{both}\n{random}\n{each_life}"),
            [1e-3, 1e-3, 1.0, 0.0],
            false,
        ),
        ("", "", "ToggleLeftRight=false".to_owned(), [0.0; 4], false),
        (
            "",
            "",
            format!("{ahead}\n{long}"),
            [0.0, 0.0, 1.0, 0.0],
            false,
        ),
        (
            "",
            "",
            format!("{both}\n{long}"),
            [1e-3, 1e-3, 1.0, 0.0],
            true,
        ),
        (
            "",
            "",
            format!("{ahead}\n{long}\n{turned}"),
            [0.0, 0.0, 1.0, 1.0],
            true,
        ),
        ("", "", ahead.to_owned(), [0.0, 0.0, 1.0, 1.0], true),
    ] {
        let dodge = format!("{dodge}\nBlockedMovementPercent=0");
        let files = convert(top, &with(&with_body(body), "Dodge", &dodge));
        let names = ["LeftWeight", "RightWeight", "ForwardWeight", "BackWeight"];
        let expected: Vec<_> = names.into_iter().zip(weights.map(float)).collect();
        let report = files.report.to_string();
        let found = report.contains("the direction in which its first life begins is random");
        assert_eq!(found, is_lost, "{body} {dodge}: {report}");
        if files.names().contains(&"Box - Dodge.lmp") {
            files.assert_records("Box - Dodge.lmp", &expected);
        }
    }
}

/// A bot that turns around soon after its start, because it is still slow there, does so with a short movement profile
/// before its own one. That is not so if its own time for one of both sides is over sooner. With a random first
/// direction, both choose any.
#[test]
fn early_turns_choose_the_first_direction() {
    let side = |time: f64| format!("MinLRTimeChange={time}\nMaxLRTimeChange={time}");
    let slow = "BlockedMovementPercent=0.5\nBlockedMovementReactionMin=0.125\nBlockedMovementReactionMax=0.2";
    let blind = "BlockedMovementPercent=0\nBlockedMovementReactionMin=0.125\nBlockedMovementReactionMax=0.2";
    let short_left = "LeftStrafeTimeMult=0.001";
    let short_right = "RightStrafeTimeMult=0.001";
    let [left, right, any] = [[1.0, 0.0], [0.0, 1.0], [1.0, 1.0]];
    for (time, walls, more, first, short, weights) in [
        (10.0, slow, "", "Right", Some(right), left),
        (10.0, slow, "", "Random", Some(any), any),
        (10.0, blind, "", "Right", None, right),
        (0.1, slow, "", "Right", None, right),
        (10.0, slow, short_left, "Right", None, right),
        (10.0, slow, short_right, "Right", None, right),
    ] {
        let dodge = format!(
            "ToggleLeftRight=true\nToggleForwardBack=false\nInitialRightMovementState={first}\n\
             InitialLeftRightStrafeResetBehavior=EverySpawn\n{}\n{walls}\n{more}",
            side(time)
        );
        let sections = with(&with_body(""), "Dodge", &dodge);
        let objects = [
            spawn_point(1, 0, 100),
            spawn_point(2, 1000, 100),
            plate(-50),
        ]
        .join(",");
        let files = convert_text_with(&place_text(&sections, &objects), Effort::Usual);
        let records =
            |[left, right]: [f32; 2]| [("LeftWeight", float(left)), ("RightWeight", float(right))];
        files.assert_records("Box - Dodge.lmp", &records(weights));
        let has_short = files.names().contains(&"Box - Dodge Start.lmp");
        assert_eq!(has_short, short.is_some(), "{dodge}");
        if let Some(short) = short {
            files.assert_records("Box - Dodge Start.lmp", &records(short));
            let expected = [
                ("MovementProfilesCount", float(2.0)),
                ("CycleMovementProfiles?", flag(true)),
                ("RandomizeProfileOnSpawn?", flag(false)),
                ("FinishDodgeBeforeSwap?", flag(false)),
                ("MovementProfile01SwapTimeMin", float(0.125)),
                ("MovementProfile01SwapTimeMax", float(0.2)),
                ("MovementProfile02SwapTimeMin", float(99_999.0)),
            ];
            files.assert_records("Box - A.bot", &expected);
        }
        let report = files.report.to_string();
        assert!(!report.contains("because it was still slow"), "{dodge}");
    }
}

/// A short way to the other side comes back as a part of the only movement profile. It does not count as one that has no
/// direction, however short it is, and KovaaKs gets a line in the report for it.
#[test]
fn short_ways_come_back() {
    for delay in ["0.125", "0.05"] {
        let dodge = format!(
            "ToggleLeftRight=true\nToggleForwardBack=false\nInitialRightMovementState=Right\n\
             InitialLeftRightStrafeResetBehavior=EverySpawn\nMinLRTimeChange=10\nMaxLRTimeChange=10\n\
             BlockedMovementPercent=0.5\nBlockedMovementReactionMin={delay}\nBlockedMovementReactionMax={delay}"
        );
        let sections = with(&with_body(""), "Dodge", &dodge);
        let objects = [
            spawn_point(1, 0, 100),
            spawn_point(2, 1000, 100),
            plate(-50),
        ]
        .join(",");
        let scenario = read_back_with(&place_text(&sections, &objects), Effort::Usual);
        let bot = scenario.bots.value.kinds[0].profile.clone();
        let bot = bot.expect("the bot is there").value;
        assert_eq!(bot.patterns.len(), 1, "{delay}");
        assert_eq!(bot.patterns[0].sources, DODGES);
        let pattern = &bot.patterns[0].value;
        let time = pattern.detour.expect("it goes to the other side first");
        assert_eq!((time.min as f32).to_string(), delay);
        assert_eq!(pattern.first.sideways.map(|it| it.half), Some(Half::There));
        assert_eq!(pattern.time, None);
    }
}

/// A bot that waits for a hit has no time for the short way, so the report says that it is missing.
#[test]
fn missing_short_ways_are_told() {
    let dodge = "ToggleLeftRight=true\nToggleForwardBack=false\nInitialRightMovementState=Right\n\
                 InitialLeftRightStrafeResetBehavior=EverySpawn\nMinLRTimeChange=10\nMaxLRTimeChange=10\n\
                 BlockedMovementPercent=0.5\nBlockedMovementReactionMin=0.125\nBlockedMovementReactionMax=0.2";
    let sections = with(
        &with(&with_body(""), "A", "StandStillUntilHurt=true"),
        "Dodge",
        dodge,
    );
    let objects = [
        spawn_point(1, 0, 100),
        spawn_point(2, 1000, 100),
        plate(-50),
    ]
    .join(",");
    let files = convert_text_with(&place_text(&sections, &objects), Effort::Usual);
    files.assert_records("Box - Dodge.lmp", &[("LeftWeight", float(1.0))]);
    let report = files.report.to_string();
    assert!(report.contains("because it was still slow"), "{report}");
}

/// Converts the common profiles in a map with some objects.
fn convert_map(objects: &str) -> Files {
    let json = format!("{{\"version\":\"1.0.0\",\"objects\":[{objects}]}}");
    convert_text(&format!("{TOP}{PROFILES}[Map Data]\n{json}"))
}

/// Returns a brush of a map.
fn brush(name: &str, mesh: &str) -> String {
    format!(
        r#"{{"type":"brush","name":"{name}","mesh":"{mesh}","location":"0.0, 900.0, 0.0",
        "rotation":"0.0, 0.0, 0.0","scale":"1.0, 2.0, 3.0"}}"#
    )
}

/// Two bots that die at the first hit, so they never know the player, want to be 1 km away from each other, so each always holds the key for back too. That key lets them go back in Aimbeast as well, and `StrafeSpeedMult` never counts with it. A bot alone has nobody to keep away from, so it only moves to the sides, as fast as that setting says. Until 2026-12-30, the bots of "eth Pasu Micro Medium" only moved to the sides, and ten times too fast.
#[test]
fn bots_that_keep_away_from_each_other_go_back() {
    let sections = with(PROFILES, "Body", "StrafeSpeedMult=10\nMaxHealth=1");
    let sections = with(&sections, "A", "NoAiming=true");
    let far = "ToggleLeftRight=true\nMinTargetDistance=100000\nMaxTargetDistance=100000";
    let sections = with(&sections, "Dodge", far);
    let sections = with(&sections, "Gun", "DamagePerShot=1\nDamageAtMaxRange=1");
    let json = format!(
        "{{\"version\":\"1.0.0\",\"objects\":[{}]}}",
        brush("Default", "Cube")
    );
    for (bots, teams, speed, goes_back) in [
        ("A.bot;A.bot", "2;2", 500.0, true),
        ("A.bot", "2", 5000.0, false),
    ] {
        let files = convert_text(&format!(
            "Name=Box\nPlayerProfile=Me\nAddedBots={bots}\nPlayerTeam=1\nBotTeams={teams}\nMapName=Box.map\n{sections}[Map Data]\n{json}"
        ));
        let expected = [
            ("MovementSpeed", float(speed)),
            ("KeepDistanceFromPlayer?", flag(goes_back)),
        ];
        files.assert_records("Box - A.bot", &expected);
    }
}

/// Counts the blocks of a kind in a list of the new map.
#[track_caller]
fn block_count(files: &Files, list: &str, kind: &str) -> usize {
    let mut records = files.part("Box - Box.map").records.iter();
    let record = records.find(|record| record.name.to_string() == list);
    let Value::Strs(blocks) = &record.expect("the record is there").value else {
        panic!("{list} has the wrong type");
    };
    let path = format!("/Game/Aimbeast/Editor/Blocks/{kind}.{kind}_C");
    let blocks = blocks.iter().map(ToString::to_string);
    blocks.filter(|block| *block == path).count()
}

/// Walls that Aimbeast does not have are in the report, and only boxes can be
/// invisible. A tube has 32 sides in the game's files. One more is below the player.
#[test]
fn invisible_walls_are_converted() {
    for (name, mesh, walls, invisible, target) in [
        ("Default", "Cube", 1, 1, "1 blocks"),
        ("Clip", "Cube", 0, 2, "2 invisible"),
        (
            "FullClip",
            "Cube",
            0,
            2,
            "1 invisible walls that shots pass",
        ),
        ("WeaponClip", "Cube", 0, 1, "1 walls that only stop shots"),
        (
            "Clip",
            "Tube",
            0,
            33,
            "1 invisible walls built from several",
        ),
    ] {
        let files = convert_map(&brush(name, mesh));
        let found = block_count(&files, "Objects", "SM_Cube_1x1");
        assert_eq!(found, walls, "{name} {mesh}");
        let found = block_count(&files, "InvisibleWalls", "Invisible_Block");
        assert_eq!(found, invisible, "{name} {mesh}");
        let entries = files.report.entries.iter();
        let mut targets = entries.filter_map(|entry| entry.target.as_ref());
        let is_there = targets.any(|found| found.contains(target));
        assert!(is_there, "{}", files.report);
    }
}

/// A map without anything usable still gives a file with a floor and with a place
/// for everyone.
#[test]
fn unusable_maps_are_replaced() {
    let nested = format!(
        "{{\"objects\":{}{}}}",
        "[".repeat(10_000),
        "]".repeat(10_000)
    );
    for map in ["{}", "{\"objects\":[{\"type\":7}]}", "reflex map", &nested] {
        let files = convert_text(&format!("{TOP}{PROFILES}[Map Data]\n{map}"));
        let blocks = texts(&["/Game/Aimbeast/Editor/Blocks/SM_Cube_1x1.SM_Cube_1x1_C"]);
        let bots = texts(&["/Game/Aimbeast/Editor/Blocks/AI_Spawn.AI_Spawn_C"]);
        let player = texts(&["/Game/Aimbeast/Editor/Blocks/P_Spawn.P_Spawn_C"]);
        let expected = [
            ("Objects", blocks),
            ("AISpawnPoints", bots),
            ("AISpawnPointsGroups", Value::Ints(vec![1])),
            ("PSpawnPoints", player),
        ];
        files.assert_records("Box - Box.map", &expected);
        let reason = "it gets a plain floor";
        files.assert_section("[Map Data]", Outcome::Approximated, reason);
    }
}

/// The random distance from a spawn point goes along the axes of the map. The spawn point only turns
/// the bot, also one that is tilted. This one only strafes, so its right side leads the same way as in the source, whose keys
/// lead along the axes of the tilted body (0x14106ce50 of KovaaKs 3.9.16).
#[test]
fn random_distances_are_not_turned() {
    let offsets =
        "Gravity=0\nSpawnOffsetMin=X=-200.0 Y=0.0 Z=0.0\nSpawnOffsetMax=X=200.0 Y=0.0 Z=0.0";
    let body = with(PROFILES, "Body", offsets);
    for (rotation, [roll, pitch, yaw]) in [
        ("0.0, 0.0, 45.0", [0.0, 0.0, 45.0]),
        ("20.0, 30.0, 45.0", [20.0, 30.0, 45.0]),
    ] {
        let point = spawn_point(2, 500, 100).replace("0.0, 0.0, 0.0", rotation);
        let points = [spawn_point(1, 0, 100), point].join(",");
        let found = read_back(&place_text(&body, &points));
        let map = found.geometry.expect("the map is there").value;
        let places = map.spawn_groups[0].areas.iter();
        let places: Vec<_> = places.map(|area| area.position).collect();
        assert_eq!(places.len(), 16, "{rotation}");
        for place in places {
            let is_near = place.y.abs() < 1e-3 && (place.x - 500.0).abs() < 200.0;
            assert!(is_near, "{rotation}: {place:?}");
        }
        let [_, right, _] = map.spawn_groups[0].areas[0].rotation.axes();
        let [_, source, _] = Rotation::from_degrees(roll, pitch, yaw).axes();
        let source = Point::new(source.x, source.y, 0.0).unit();
        assert!((right - source).length() < 1e-3, "{rotation}: {right:?}");
    }
}

/// The entry of the only dash of a bot in a report.
const DASH: &str = "[Movement Ability Profile] Dash";

/// What a report says about an ability that a bot with a target only uses while it has a free line to
/// it (docs C-031).
const FREE_LINE: &str = "it also uses its abilities while something hides the player from it";

/// Converts a bot with abilities, each with a name and its settings. The other settings are for the
/// bot, its character and its movement profile. The player clicks for each shot.
fn convert_dashes([bot, body, dodge]: [&str; 3], abilities: &[(&str, &str)]) -> Files {
    let names = abilities.iter().map(|(name, _)| format!("{name}.abilmov"));
    let names = names.collect::<Vec<_>>().join(";");
    let sections = with(&with(PROFILES, "Gun", "Category=SemiAuto"), "A", bot);
    let body = format!("AbilityProfileNames={names};;\n{body}");
    let mut sections = with(&with(&sections, "Body", &body), "Dodge", dodge);
    for (name, settings) in abilities {
        let section = format!("[Movement Ability Profile]\nName={name}\n{settings}\n");
        sections.push_str(&section);
    }
    convert("", &sections)
}

/// Converts a bot with a single dash.
fn convert_dash(settings: [&str; 3], ability: &str) -> Files {
    convert_dashes(settings, &[("Dash", ability)])
}

/// Tells whether the entry of the bot says that some of its abilities are lost.
#[track_caller]
fn loses_abilities(files: &Files) -> bool {
    reasons(files, "[Bot Profile] A").contains("abilities are not converted yet")
}

/// Asserts that a bot does not blink.
#[track_caller]
fn assert_no_blink(files: &Files) {
    files.assert_records("Box - A.bot", &[("EnableBlink?", Value::Bool(false))]);
}

/// A bot that dashes along its keys blinks the same way in the same time, with an even speed. The
/// game stops a blink 2 cm before its end.
#[test]
fn dashes_become_blinks() {
    let files = convert_dash(["NoAiming=true", "", ""], "EndVelocityFactor=0.083333");
    files.assert_records(
        "Box - A.bot",
        &[
            ("EnableBlink?", Value::Bool(true)),
            ("BlinkTowardsMovDir?", Value::Bool(true)),
            ("BlinkChance", float(1.0)),
            ("BlinkInterval", float(3.0)),
            ("BlinkIntervalMax", float(3.0)),
            ("BlinkRandomizeInterval", Value::Bool(false)),
            ("BlinkDistanceMin", float(602.0)),
            ("BlinkDistanceMax", float(602.0)),
            ("BlinkDuration", float(0.1)),
            ("BlinkDurationMax", float(0.1)),
            ("BlinkInterpolationType", text("LINEAR")),
            ("BlinkAngleMin", float(0.0)),
            ("BlinkAngleMax", float(0.0)),
            ("BlinkForwardAngleMultiplier", float(1.0)),
            ("BlinkBackAngleMultiplier", float(1.0)),
            ("EnableBlinkWallDetection?", Value::Bool(false)),
            ("OverrideActiveBlink?", Value::Bool(false)),
            ("Override Movement Dir To Blink Dir?", Value::Bool(false)),
            ("BlinkOnHit?", Value::Bool(false)),
        ],
    );
    files.assert_section(DASH, Outcome::Converted, "");
    assert_eq!(reasons(&files, DASH), "");
    assert!(!loses_abilities(&files), "{}", files.report);
}

/// A dash goes where the bot moves or looks. Without any key for a direction, it goes ahead. A bot
/// without a speed of its own still has keys.
#[test]
fn dashes_keep_their_direction() {
    let view = "MainVelocitySetToMovementKeys=false";
    let back = "MainVelocitySetToMovementKeys=false\nMainVelocity=-6000";
    let still = "ToggleLeftRight=false";
    for (bot, body, dodge, ability, weights) in [
        ("", "", "", "", None),
        ("", "MaxSpeed=0", "", "", None),
        (
            "",
            "",
            "ToggleLeftRight=false\nToggleForwardBack=true",
            "",
            None,
        ),
        (
            "",
            "",
            "ToggleLeftRight=false\nMinTargetDistance=500",
            "",
            None,
        ),
        ("", "", still, "", Some([1.0, 0.0])),
        ("NoDodging=true", "", "", "", Some([1.0, 0.0])),
        ("", "", "", view, Some([1.0, 0.0])),
        ("", "MaxSpeed=0", "", view, Some([1.0, 0.0])),
        ("", "", "", back, Some([0.0, 1.0])),
    ] {
        let files = convert_dash([bot, body, dodge], ability);
        let mut expected = vec![
            ("EnableBlink?", Value::Bool(true)),
            ("BlinkTowardsMovDir?", Value::Bool(weights.is_none())),
        ];
        if let Some([ahead, back]) = weights {
            let others = [
                "BlinkLeftWeight",
                "BlinkLeftForwardWeight",
                "BlinkLeftBackWeight",
                "BlinkRightWeight",
                "BlinkRightForwardWeight",
                "BlinkRightBackWeight",
            ];
            expected.extend(others.map(|key| (key, float(0.0))));
            expected.push(("BlinkForwardWeight", float(ahead)));
            expected.push(("BlinkBackWeight", float(back)));
        } else {
            expected.push(("EnableBotMovement?", Value::Bool(true)));
        }
        files.assert_records("Box - A.bot", &expected);
    }
}

/// A bot tries its ability again and again. Each try blocks it for a time, and one at the end of
/// that time comes too early. With one charge, the next dash comes with the first try after the new
/// charge. If that comes back exactly at a try, it may take one more try, which is half a block on average. With several, the charges decide
/// how many there are. If the bot only dashes by a chance, it waits longer at random.
#[test]
fn dashes_keep_their_times() {
    let chance = "UseAbilityFrequency=0.5\nUseAbilityFreqMinTime=0.3\nUseAbilityFreqMaxTime=0.5";
    let rare = "AbilityUseTimer=1\nUseAbilityFrequency=0.75\nUseAbilityFreqMinTime=0.1\n\
                UseAbilityFreqMaxTime=0.5";
    for (bot, ability, [min, max]) in [
        ("", "ChargeTimer=2.5\nAIReuseTimer=1", [3.3, 3.3]),
        ("", "ChargeTimer=0.5\nAIReuseTimer=1", [1.1, 1.1]),
        (
            "",
            "ChargeTimer=2.5\nAIReuseTimer=1\nMaxCharges=2",
            [2.5, 2.5],
        ),
        ("", "ChargeTimer=0.5\nDelayAfterUse=2", [2.2, 2.2]),
        ("", "ChargeTimer=0\nAIReuseTimer=0.01", [0.1, 0.1]),
        (
            "AbilityUseTimer=1",
            "ChargeTimer=3\nAIReuseTimer=0.01",
            [3.5, 3.5],
        ),
        (
            "AbilityUseTimer=0.0001",
            "ChargeTimer=0.5\nAIReuseTimer=0.1",
            [0.55, 0.55],
        ),
        (chance, "", [3.0, 3.65]),
        (rare, "ChargeTimer=1\nAIReuseTimer=0.01", [1.5, 13.0 / 6.0]),
    ] {
        let files = convert_dash([bot, "", ""], ability);
        files.assert_records(
            "Box - A.bot",
            &[
                ("BlinkInterval", float(min)),
                ("BlinkIntervalMax", float(max)),
                ("BlinkRandomizeInterval", Value::Bool(min < max)),
            ],
        );
    }
}

/// What a blink cannot do has a reason, but only if it applies to the bot. One that keeps a twelfth of the speed of its dash
/// is as fast as by itself then.
#[test]
fn lost_parts_of_dashes_are_reported() {
    let limits = "its limits for the distance, the angle and the health do not count";
    let jumps = "JumpFrequency=0.5\nMinJumpTime=0.1\nMaxJumpTime=0.1";
    let locked = "LockDirectionForDuration=false";
    for (body, dodge, ability, reason) in [
        (
            "",
            "",
            "ChargesOnSpawn=1",
            "its first dash comes after a whole pause",
        ),
        (
            "",
            "",
            "MaxCharges=3\nChargesOnSpawn=3",
            "no extra dashes at the start",
        ),
        ("", "", "AIMinTargDist=1500", limits),
        ("", "", "AIMaxTargDist=2000", limits),
        ("", "", "AIMaxTargFOV=15", limits),
        ("", "", "AIMaxSelfHealth=50", limits),
        ("", "", "AIMaxTargHealth=25", limits),
        ("", jumps, "AIUseInAir=false", "it also dashes in the air"),
        (
            "",
            jumps,
            "AIUseOnGround=false",
            "it also dashes on the ground",
        ),
        ("", "", "AIDamageReaction=true", "hits do not make it dash"),
        (
            "",
            "",
            "EndVelocityFactor=0.5",
            "the speed that is left after a dash is lost",
        ),
        (
            "",
            "",
            "EndVelocityFactor=0.05",
            "it is as fast as before right after a dash",
        ),
        ("", "", "UpVelocity=200", "its dashes stay level"),
        (
            "",
            "",
            "UpVelocity=200\nNegateGravityForDuration=true",
            "its dashes stay level",
        ),
        (
            "",
            jumps,
            "NegateGravityForDuration=false",
            "it does not fall during a dash",
        ),
        (
            "",
            "",
            "MainVelocityCanGoVertical=true",
            "its dashes stay level",
        ),
        ("", "", locked, "a new direction does not turn a dash"),
        (
            "",
            "StrafeSwapMaxPause=0.5",
            "",
            "it does not dash while it makes a pause",
        ),
    ] {
        let files = convert_dash(["", body, dodge], ability);
        files.assert_section(DASH, Outcome::Approximated, reason);
        files.assert_records("Box - A.bot", &[("EnableBlink?", Value::Bool(true))]);
    }
    for (body, dodge, ability) in [
        ("", "", "AIUseInAir=false"),
        ("Gravity=0", "", "AIUseOnGround=false"),
        ("", "", "AIMaxTargDist=10000\nAIMaxTargFOV=180"),
        ("", "", ""),
        ("", jumps, "NegateGravityForDuration=true"),
        (
            "",
            "",
            "AIDamageReaction=true\nAIDamageReactionIgnoreChance=1",
        ),
        (
            "",
            "ToggleLeftRight=false",
            "LockDirectionForDuration=false\nEndVelocityFactor=0",
        ),
        ("", "StrafeSwapMaxPause=0.5\nToggleForwardBack=true", ""),
    ] {
        let ability = format!("EndVelocityFactor=0.083333\n{ability}");
        let files = convert_dash(["", body, dodge], &ability);
        assert_eq!(reasons(&files, DASH), FREE_LINE, "{body} {dodge} {ability}");
    }
}

/// An ability that does not move a bot for some time along its keys or its view is not converted yet.
/// One that the bot never uses, or only where it never is, does nothing.
#[test]
fn other_abilities_are_no_dashes() {
    for (bot, ability, is_lost) in [
        ("", "AbilityDuration=0", true),
        ("", "MainVelocity=0\nUpVelocity=900", true),
        ("", "MainVelocity=-6000", true),
        ("", "AIUseOnGround=false\nAIUseInAir=false", false),
        ("", "AIUseOnGround=false", false),
        ("UseAbilityFrequency=0", "", false),
        ("", "AIUseInCombat=false", false),
    ] {
        let files = convert_dash([bot, "", ""], ability);
        assert_no_blink(&files);
        assert_eq!(
            loses_abilities(&files),
            is_lost,
            "{ability}: {}",
            files.report
        );
        if is_lost {
            let reason = "abilities are not converted yet";
            files.assert_section(DASH, Outcome::Approximated, reason);
        } else {
            assert_unused_ability(&files);
        }
    }
}

/// Asserts that the report says that nothing needs the only movement ability.
#[track_caller]
fn assert_unused_ability(files: &Files) {
    let count = "[Movement Ability Profile] 1 not used";
    let reason = "nothing in the new scenario needs them";
    files.assert_section(count, Outcome::NotConverted, reason);
}

/// Settings of a dash that only hits make, 0.01 s after them, and one in four of them does not. Without any delay, the timer of the game never ends (0x1430496d0).
const AT_HITS: &str = "AIUseInCombat=false\nAIUseOutOfCombat=false\nAIDamageReaction=true\n\
                       AIDamageReactionIgnoreChance=0.25\nAIDamageReactionMinDelay=0.01\nAIDamageReactionMaxDelay=0.01\n\
                       ChargeTimer=0.1\nEndVelocityFactor=0.083333";

/// A dash that only hits make becomes a blink at each hit that leaves the bot alive, by the same
/// chance. Hits make it whatever its limits are, also where it has no use on the ground or in the air,
/// and also if they do not hurt the bot.
#[test]
fn dashes_at_hits_become_blinks_at_hits() {
    let anywhere = "AIUseOnGround=false\nAIUseInAir=false\nAIMaxTargDist=10";
    for (body, more) in [("", ""), ("", anywhere), ("InvincibleBots=true", "")] {
        let files = convert_dash(["", body, ""], &format!("{AT_HITS}\n{more}"));
        files.assert_records(
            "Box - A.bot",
            &[
                ("EnableBlink?", Value::Bool(true)),
                ("BlinkOnHit?", Value::Bool(true)),
                ("BlinkTowardsMovDir?", Value::Bool(true)),
                ("BlinkChance", float(0.75)),
                ("BlinkDistanceMax", float(602.0)),
                ("BlinkDuration", float(0.1)),
                ("BlinkDurationMax", float(0.1)),
            ],
        );
        assert_eq!(reasons(&files, DASH), "", "{more}");
        assert!(!loses_abilities(&files), "{}", files.report);
    }
}

/// While the player holds the button, a delay after each hit makes a bot dash at far fewer of them than its chance says.
/// So it blinks by the share of the hits that lead to a dash in the game, and the report says that these are others.
#[test]
fn held_weapons_make_dashes_at_hits_rare() {
    let dash = format!("{AT_HITS}\nAIDamageReactionMinDelay=0.1\nAIDamageReactionMaxDelay=0.2");
    let ability = format!("[Movement Ability Profile]\nName=Dash\n{dash}\n");
    let sections = with(PROFILES, "Body", "AbilityProfileNames=Dash.abilmov") + &ability;
    let files = convert("", &with(&sections, "Gun", "TimeBetweenShots=0.01"));
    let chance = bot_number(&files, "BlinkChance");
    assert!((0.0..0.1).contains(&chance), "{chance}");
    let reason = "it dashes as often as before, but at random hits";
    files.assert_section(DASH, Outcome::Approximated, reason);
}

/// A push without a duration at a hit lets a floating bot drift until the next push kills it. It
/// becomes a blink at hits that is just as fast and long, and the health of the push is gone from the
/// start. Bots that fall, move by themselves or die at the first push do not get it.
#[test]
fn pushes_at_hits_become_blinks_at_hits() {
    let push = "AbilityDuration=0\nMainVelocity=200\nChargeTimer=0.5\nAIMaxSelfHealth=50\n\
                AIDamageReaction=true\nHealthRestore=";
    let still = "Gravity=0\nMaxSpeed=0\nMaxHealth=100";
    for (body, health, drifts) in [
        (still, "-20", true),
        ("Gravity=1\nMaxSpeed=0\nMaxHealth=100", "-20", false),
        ("Gravity=0\nMaxSpeed=300\nMaxHealth=100", "-20", false),
        (still, "-100", false),
        (still, "0", false),
    ] {
        let body = format!("AbilityProfileNames=Dash.abilmov;;;\n{body}");
        let sections = with(&PROFILES.replace("MaxSpeed=500\n", ""), "Body", &body);
        let ability = format!("[Movement Ability Profile]\nName=Dash\n{push}{health}\n");
        let files = convert("", &(sections + &ability));
        if !drifts {
            assert_no_blink(&files);
            assert!(loses_abilities(&files), "{body} {health}");
            continue;
        }
        files.assert_records(
            "Box - A.bot",
            &[
                ("EnableBlink?", Value::Bool(true)),
                ("BlinkOnHit?", Value::Bool(true)),
                ("BlinkChance", float(1.0)),
                ("BlinkDistanceMax", float(102.0)),
                ("BlinkDuration", float(0.5)),
                ("BlinkDurationMax", float(0.5)),
            ],
        );
        assert!(!loses_abilities(&files), "{}", files.report);
        let reason = "the health that its push takes is gone from the start";
        files.assert_section(DASH, Outcome::Approximated, reason);
    }
}

/// A dash at hits comes at once, can come again at the next hit, and does not need any damage in
/// Aimbeast. The report says so where that differs.
#[test]
fn lost_parts_of_dashes_at_hits_are_reported() {
    for (ability, reason) in [
        (
            "AIDamageReactionMaxDelay=0.25",
            "it dashes right at a hit, not after a short delay",
        ),
        (
            "ChargeTimer=3",
            "it can dash again at each hit, not only after a pause",
        ),
        (
            "DelayAfterUse=1",
            "it can dash again at each hit, not only after a pause",
        ),
        (
            "AIDamageReactionThreshold=10",
            "every hit makes it dash, whatever its damage",
        ),
    ] {
        let files = convert_dash(["", "", ""], &format!("{AT_HITS}\n{ability}"));
        files.assert_section(DASH, Outcome::Approximated, reason);
        files.assert_records("Box - A.bot", &[("BlinkOnHit?", Value::Bool(true))]);
    }
}

/// Of several dashes, a bot keeps the one that moves it the farthest over time. If some lead ahead
/// and others back, its distance to the player decides, so it keeps none.
#[test]
fn only_one_dash_is_kept() {
    let view = "MainVelocitySetToMovementKeys=false";
    let back = "MainVelocitySetToMovementKeys=false\nMainVelocity=-9000\nAIMaxTargDist=1000";
    let kept = "only this one of its dashes is converted";
    for (other, kept_name, way) in [
        ("MainVelocity=9000", "Other", 902.0),
        ("MainVelocity=9000\nChargeTimer=6", "Dash", 602.0),
        (back, "Other", 902.0),
        ("AbilityDuration=0", "Dash", 602.0),
    ] {
        let files = convert_dashes(["", "", ""], &[("Dash", ""), ("Other", other)]);
        files.assert_records("Box - A.bot", &[("BlinkDistanceMax", float(way))]);
        let kept = if other == "AbilityDuration=0" {
            ""
        } else {
            kept
        };
        let found = reasons(&files, &format!("[Movement Ability Profile] {kept_name}"));
        assert!(found.contains(kept), "{other}: {found}");
        let lost = if kept_name == "Dash" { "Other" } else { "Dash" };
        let lost = format!("[Movement Ability Profile] {lost}");
        let is_dash = other != "AbilityDuration=0";
        let reason = if is_dash {
            "another one of its dashes is converted instead"
        } else {
            "abilities are not converted yet"
        };
        files.assert_section(&lost, Outcome::Approximated, reason);
        assert_eq!(loses_abilities(&files), !is_dash, "{}", files.report);
    }
    let files = convert_dashes(["", "", ""], &[("Dash", view), ("Other", back)]);
    assert_no_blink(&files);
}

/// The dash of a bot that is left out is reported with it, and one between two files of the same
/// game stays.
#[test]
fn dashes_of_others_are_reported() {
    let helper = "[Bot Profile]\nName=B\nCharacterProfile=Other\nDisableScoring=true\nNoAiming=true\n\
                  [Character Profile]\nName=Other\nAbilityProfileNames=Dash.abilmov\n\
                  [Movement Ability Profile]\nName=Dash\n";
    let sections = format!("{PROFILES}{helper}");
    let files = convert("InvincibleBots=true\nAddedBots=A.bot;B.bot", &sections);
    files.assert_section(DASH, Outcome::NotConverted, "this helper is left out");
    let sections = sections.replace("DisableScoring=true", "DisableScoring=false");
    let text = format!("{TOP}AddedBots=B.bot\n{sections}[Map Data]\nreflex map version 8");
    let text = with_plain(&text);
    let result = convert::convert(
        &Kovaaks,
        &Kovaaks,
        text.as_bytes(),
        "File",
        "Box",
        &find_nothing,
        Effort::Quick,
    );
    let (_, report) = result.expect("the needed names are there");
    assert_entry(&report, DASH, Outcome::Converted, "");
}

/// Settings of an ability that pushes a bot up off the ground.
const BOOST: &str = "AbilityDuration=0\nMainVelocity=0\nUpVelocity=900\nAIUseInAir=false";

/// Converts a bot that pushes itself up, with more settings for it, its character, its movement
/// profile and its ability.
fn convert_boost(settings: [&str; 3], ability: &str) -> Files {
    convert_dash(settings, &format!("{BOOST}\n{ability}"))
}

/// Converts a bot that pushes itself up, but from sections of which some settings are others. It has
/// more settings for its character, its movement profile and its ability.
fn convert_other_boost(others: [&str; 2], [body, dodge, ability]: [&str; 3]) -> Files {
    let body = format!("AbilityProfileNames=Dash.abilmov\n{body}");
    let sections = with(&PROFILES.replace(others[0], others[1]), "Body", &body);
    let sections = with(&sections, "Dodge", dodge);
    let push = format!("[Movement Ability Profile]\nName=Dash\n{BOOST}\n{ability}\n");
    convert("", &format!("{sections}{push}"))
}

/// What a bot without a movement profile does not have.
const NO_DODGE: [&str; 2] = ["DodgeProfileNames=Dodge\n", ""];

/// Returns the first event of a bot that comes by its timer and makes it jump.
fn timed_jump(power: f32, [min, max]: [f32; 2]) -> [(&'static str, Value); 10] {
    [
        ("EnableEvents?", Value::Bool(true)),
        ("EventTrigger_1", text("TIMER")),
        ("EventTriggered_1", text("JUMP")),
        ("EventChance_1", float(1.0)),
        ("EventIsRandomized_1?", Value::Bool(false)),
        ("EventPowerMin_1", float(power)),
        ("EventPowerMax_1", float(power)),
        ("EventRandomizeInterval_1?", Value::Bool(min < max)),
        ("EventInterval_1", float(min)),
        ("EventIntervalMax_1", float(max)),
    ]
}

/// A push up is an event with its own timer, so it neither depends on the movement profiles nor
/// changes the jumps. The bot has it without a movement profile, too.
#[test]
fn pushes_up_become_events() {
    for dodge in ["", "JumpFrequency=0.5\nMinJumpTime=0.2\nMaxJumpTime=0.4"] {
        let files = convert_boost(["NoAiming=true", "JumpVelocity=700", dodge], "");
        files.assert_records("Box - A.bot", &timed_jump(900.0, [3.0, 3.0]));
        files.assert_section(DASH, Outcome::Converted, "");
        assert_eq!(reasons(&files, DASH), "", "{dodge}");
        assert!(!loses_abilities(&files), "{}", files.report);
    }
    let files = convert_other_boost(NO_DODGE, ["", "", ""]);
    files.assert_records("Box - A.bot", &timed_jump(900.0, [3.0, 3.0]));
    files.assert_records(
        "Box - A.bot",
        &[
            ("EventsCount", float(1.0)),
            ("EnableBotMovement?", Value::Bool(false)),
        ],
    );
}

/// The time between two pushes is that of a dash. A bot that is in the air for longer than that
/// pushes itself up as soon as it has landed and wants to. With a gravity of 80 cm/s², it flies for 22.5 s and then waits for 0.525 s on
/// average, and the 21st end of a timer of 1.0964 s comes just then.
#[test]
fn pushes_up_come_at_the_right_time() {
    let moody = "AbilityUseTimer=0.2\nUseAbilityFrequency=0.5\nUseAbilityFreqMinTime=0.4\n\
                 UseAbilityFreqMaxTime=0.6";
    for (bot, body, ability, interval) in [
        ("", "", "ChargeTimer=4.95", [5.0, 5.0]),
        ("", "", "ChargeTimer=0.1\nDelayAfterUse=4", [4.2, 4.2]),
        (moody, "", "", [3.0, 3.85]),
        ("", "Gravity=0.1", "", [0.1, 0.1]),
        (moody, "Gravity=0.1", "", [23.025 / 21.0, 23.025 / 21.0]),
        (moody, "HasJetpack=true", "", [1.05, 1.05]),
    ] {
        let files = convert_boost([bot, body, ""], ability);
        files.assert_records("Box - A.bot", &timed_jump(900.0, interval));
    }
}

/// Only its own jump lets a bot jump in the air, so its jumps stand for its pushes, too. They come
/// right after each landing, and those in the air as often as without a push. The faster one of both
/// decides the speed off the ground.
#[test]
fn jumps_stand_for_pushes_up() {
    let dodge = "JumpFrequency=0.5\nMinJumpTime=0.2\nMaxJumpTime=0.4";
    for (own, reason) in [(900.0, ""), (700.0, "as fast as its pushes up")] {
        let body = format!(
            "Gravity=0.3\nJumpVelocity={own}\nAirJumpVelocity=500\nAirJumpCount=2\n\
             MaxSpeed=500"
        );
        let before = convert_dash(["", &body, dodge], "MaxCharges=0");
        let files = convert_boost(["NoAiming=true", &body, dodge], "");
        let name = files
            .names()
            .into_iter()
            .find(|name| name.ends_with(".lmp"));
        let name = name.expect("the bot moves").to_owned();
        let old = before.part(&name).records.iter();
        let timer = old.clone().find(|it| it.name.to_string() == "JumpTimer");
        let timer = timer.expect("the bot jumps").value.clone();
        files.assert_records(
            &name,
            &[
                ("CanJump?", Value::Bool(true)),
                ("GameVersion", float(2.2)),
                ("JumpTimer", float(0.05)),
                ("JumpTimerMax", float(0.05)),
                ("InAirJumpTimer", timer.clone()),
                ("InAirJumpTimerMax", timer),
                ("JumpMaxCount", Value::Int(3)),
            ],
        );
        files.assert_records(
            "Box - A.bot",
            &[
                ("JumpVelocity", float(500.0)),
                ("EventsCount", float(1.0)),
                ("EventTrigger_1", text("ON JUMP")),
                ("EventTriggered_1", text("JUMP")),
                ("EventPowerMin_1", float(900.0)),
            ],
        );
        assert!(reasons(&files, DASH).contains(reason), "{}", files.report);
        assert_eq!(reasons(&files, DASH).is_empty(), reason.is_empty());
    }
}

/// The report says what a bot loses of its pushes up.
#[test]
fn lost_parts_of_pushes_up_are_reported() {
    let dodge = "JumpFrequency=0.5\nMinJumpTime=0.2\nMaxJumpTime=0.4";
    let jetpack = "HasJetpack=true\nJetpackThrust=4000\nJetpackMaxZVelocity=300";
    for (body, dodge, ability, reason) in [
        (
            "",
            "",
            "ChargesOnSpawn=1",
            "before it pushes itself up for the first time",
        ),
        ("", "", "AIMaxSelfHealth=99", "its limits for the distance"),
        ("", "", "AIDamageReaction=true", "hits do not push it up"),
        (
            "",
            "",
            "MaxCharges=2\nChargesOnSpawn=2",
            "no extra pushes up at the start",
        ),
        (
            "AirJumpCount=1\nJumpVelocity=500",
            dodge,
            "",
            "not jump in the air after it has",
        ),
        (jetpack, dodge, "", "not faster than its jetpack"),
    ] {
        let files = convert_boost(["", body, dodge], ability);
        files.assert_records("Box - A.bot", &timed_jump(900.0, [3.0, 3.0])[..4]);
        let found = reasons(&files, DASH);
        assert!(found.contains(reason), "{reason}: {}", files.report);
    }
}

/// Settings of a push that also leads along the keys of a bot and works in the air.
const LEAP: &str = "MainVelocity=400\nAIUseInAir=true\nNegateGravityForDuration=true";

/// Settings of a bot that flies to its right twice, and then is dead.
const SKEET: &str = "MaxHealth=80";

/// Settings of a push that takes half of the health of such a bot.
const SKEET_PUSH: &str = "MainVelocity=480\nUpVelocity=640\nAIUseInAir=true\nChargeTimer=1.95\n\
                          NegateGravityForDuration=true\nHealthRestore=-40\nChargesOnSpawn=1";

/// Returns the records for how often a bot leaps to each side, if it only leaps to one.
fn leaps_to(only: &str) -> [(String, Value); 8] {
    let ways = [
        "Forward",
        "Back",
        "Left",
        "Right",
        "LeftForward",
        "LeftBack",
        "RightForward",
        "RightBack",
    ];
    ways.map(|way| {
        let share = if way == only { 1.0 } else { 0.0 };
        (format!("Leap{way}Weight"), float(share))
    })
}

/// A push up and along is a leap with its own timer. It sets the whole speed, so it needs the own
/// speed of the bot, too.
#[test]
fn pushes_along_become_leaps() {
    let fast = ["MaxSpeed=500", "MaxSpeed=1300"];
    let files = convert_other_boost(fast, ["JumpVelocity=0", "", LEAP]);
    files.assert_records(
        "Box - A.bot",
        &[
            ("EnableLeap?", Value::Bool(true)),
            ("LeapChance", float(1.0)),
            ("LeapInterval", float(3.0)),
            ("LeapRandomizeInterval", Value::Bool(false)),
            ("LeapTowardsMovDir?", Value::Bool(true)),
            ("LeapDistanceMin", float(1700.0)),
            ("LeapDistanceMax", float(1700.0)),
            ("Leap Z Boost Min", float(900.0)),
            ("Leap Z Boost Max", float(900.0)),
            ("EnableEvents?", Value::Bool(false)),
            ("LifeTime?", Value::Bool(false)),
        ],
    );
    files.assert_section(DASH, Outcome::Approximated, "");
    assert_eq!(reasons(&files, DASH), FREE_LINE);
    assert!(!loses_abilities(&files), "{}", files.report);
}

/// Without a key for a direction, a push leads to where the bot looks, and its own speed does not
/// count.
#[test]
fn pushes_along_lead_ahead_without_keys() {
    let files = convert_other_boost(NO_DODGE, ["", "", LEAP]);
    files.assert_records("Box - A.bot", &[("LeapDistanceMax", float(400.0))]);
    let ways = leaps_to("Forward");
    let ways: Vec<_> = ways.iter().map(|it| (&*it.0, it.1.clone())).collect();
    files.assert_records("Box - A.bot", &ways);
}

/// A leap starts with a normal jump 0.2 s before. Its speed up is lower by what that already did, so
/// the bot gets as high as with its push. The last one is still in the air at its next push, where it does not jump.
#[test]
fn leaps_get_as_high_as_pushes() {
    for (body, speed) in [
        ("Gravity=3.675\nJumpVelocity=0", 2500.0),
        ("Gravity=3.675\nJumpVelocity=100", 2500.0),
        ("Gravity=3.675\nJumpVelocity=800", 2378.0127),
        ("Gravity=1.225\nJumpVelocity=800", 2500.0),
    ] {
        let files = convert_boost(["", body, ""], &format!("{LEAP}\nUpVelocity=2500"));
        let speed = float(speed);
        let records = ["Leap Z Boost Min", "Leap Z Boost Max"].map(|name| (name, speed.clone()));
        files.assert_records("Box - A.bot", &records);
    }
}

/// A bot that pushes itself at once and dies of its second push leaps once in each life. Otherwise,
/// the leaps come after each pause, and each takes as much of its health as the push.
#[test]
fn pushes_that_hurt_end_a_life() {
    let hurts = [
        ("EventTrigger_1", text("ON LEAP")),
        ("EventTriggered_1", text("UPDATE HEALTH")),
        ("EventChance_1", float(1.0)),
        ("EventPowerMin_1", float(-40.0)),
        ("EventPowerMax_1", float(-40.0)),
        ("EventsCount", float(1.0)),
    ];
    for (body, ability, interval, lifetime) in [
        ("", "", 0.0, Some(2.0)),
        ("", "ChargesOnSpawn=0", 2.0, None),
        ("MaxHealth=81", "", 2.0, None),
        ("HealthRegenPerSec=1", "", 2.0, None),
    ] {
        let body = format!("{SKEET}\n{body}");
        let files = convert_boost(["", &body, ""], &format!("{SKEET_PUSH}\n{ability}"));
        files.assert_records("Box - A.bot", &hurts);
        files.assert_records(
            "Box - A.bot",
            &[
                ("LeapInterval", float(interval)),
                ("LifeTime?", Value::Bool(lifetime.is_some())),
                ("LifeTime", float(lifetime.unwrap_or(1.0))),
            ],
        );
        let is_late = interval > 0.0 && ability.is_empty();
        let late = reasons(&files, DASH).contains("comes after a whole pause");
        assert_eq!(late, is_late, "{}", files.report);
    }
    let files = convert_boost(["", "InvincibleBots=true", ""], SKEET_PUSH);
    files.assert_records("Box - A.bot", &[("EnableEvents?", Value::Bool(false))]);
}

/// A bot that keeps the same side for a whole run always leaps to it, even without a speed of its
/// own. Otherwise, the side is the one that it has.
#[test]
fn leaps_keep_the_only_side() {
    let keeps = "MinLRTimeChange=0.01\nMaxLRTimeChange=0.01\nLeftStrafeTimeMult=10000\n\
                 RightStrafeTimeMult=10000";
    let turns = "RightStrafeTimeMult=100";
    for (dodge, side) in [
        ("", Some("Right")),
        ("InitialRightMovementState=Right", Some("Right")),
        ("InitialRightMovementState=Left", Some("Left")),
        ("InitialRightMovementState=Random", None),
        ("ToggleForwardBack=true", None),
        (turns, None),
    ] {
        let dodge = format!("{keeps}\n{dodge}");
        let still = ["MaxSpeed=500", "MaxSpeed=0"];
        let files = convert_other_boost(still, [SKEET, &dodge, SKEET_PUSH]);
        files.assert_records(
            "Box - A.bot",
            &[
                ("LeapDistanceMax", float(480.0)),
                ("LeapTowardsMovDir?", Value::Bool(side.is_none())),
                ("EnableBotMovement?", Value::Bool(true)),
            ],
        );
        if let Some(side) = side {
            let ways = leaps_to(side);
            let ways: Vec<_> = ways.iter().map(|it| (&*it.0, it.1.clone())).collect();
            files.assert_records("Box - A.bot", &ways);
        }
    }
}

/// A push straight up that also works in the air is an event that does, too.
#[test]
fn pushes_up_in_the_air_become_events() {
    let ability = "AIUseInAir=true\nNegateGravityForDuration=true\nChargeTimer=0.95";
    let files = convert_boost(["NoAiming=true", "Gravity=0.1", ""], ability);
    let mut expected = timed_jump(900.0, [1.0, 1.0]);
    expected[2].1 = text("JUMP (IN AIR)");
    files.assert_records("Box - A.bot", &expected);
    files.assert_records("Box - A.bot", &[("EnableLeap?", Value::Bool(false))]);
    files.assert_section(DASH, Outcome::Converted, "");
}

/// The report says what a bot loses of its leaps.
#[test]
fn lost_parts_of_leaps_are_reported() {
    let both = "ToggleForwardBack=true";
    let jumps = "JumpVelocity=800";
    for (body, dodge, ability, reason) in [
        ("", "", "ChargesOnSpawn=1", "comes after a whole pause"),
        ("", "", "AIMaxSelfHealth=99", "its limits for the distance"),
        ("", both, "", "ahead or back and to a side"),
        (jumps, "", "", "jumps shortly before"),
        ("", "StrafeSwapMaxPause=0.5", "", "while it makes a pause"),
        (
            "",
            "",
            "NegateGravityForDuration=false",
            "does not add to the speed up that it has",
        ),
    ] {
        let body = format!("JumpVelocity=0\n{body}");
        let files = convert_boost(
            ["NoAiming=true", &body, dodge],
            &format!("{LEAP}\n{ability}"),
        );
        files.assert_records("Box - A.bot", &[("EnableLeap?", Value::Bool(true))]);
        files.assert_section(DASH, Outcome::Approximated, reason);
        assert_eq!(
            reasons(&files, DASH).matches("; ").count(),
            0,
            "{}",
            files.report
        );
    }
    let files = convert_boost(["", "", ""], "HealthRestore=-40");
    files.assert_section(DASH, Outcome::Approximated, "do not change its health");
}

/// An ability that only works in the air, that leads along but not in the air or not along the keys,
/// or that never pushes the bot up, stays lost.
#[test]
fn other_abilities_push_nothing_up() {
    for (bot, body, ability, is_lost) in [
        ("", "", "AIUseOnGround=false", false),
        ("", "", "AIUseOnGround=false\nAIUseInAir=true", false),
        ("", "", "MainVelocity=400", true),
        ("", "", "MainVelocity=-400\nAIUseInAir=true", true),
        (
            "",
            "",
            "MainVelocity=400\nAIUseInAir=true\nMainVelocitySetToMovementKeys=false",
            true,
        ),
        ("", "Gravity=0", LEAP, true),
        ("", "", "UpVelocity=-900", true),
        ("", "", "AIUseInCombat=false", false),
        ("UseAbilityFrequency=0", "", "", false),
        ("", "Gravity=0", "", false),
    ] {
        let files = convert_boost([bot, body, ""], ability);
        files.assert_records(
            "Box - A.bot",
            &[
                ("EnableEvents?", Value::Bool(false)),
                ("EnableLeap?", Value::Bool(false)),
            ],
        );
        assert_eq!(
            loses_abilities(&files),
            is_lost,
            "{ability}: {}",
            files.report
        );
        if is_lost {
            let reason = "abilities are not converted yet";
            files.assert_section(DASH, Outcome::Approximated, reason);
        } else {
            assert_unused_ability(&files);
        }
    }
}

/// Of several pushes up, a bot keeps the strongest. A dash is converted next to one.
#[test]
fn only_one_push_up_is_kept() {
    let weak = BOOST.replace("900", "400");
    let files = convert_dashes(["", "", ""], &[("Weak", &weak), ("Dash", BOOST)]);
    files.assert_records("Box - A.bot", &timed_jump(900.0, [3.0, 3.0]));
    let reason = "only the strongest of its pushes up";
    assert!(reasons(&files, DASH).contains(reason), "{}", files.report);
    assert!(loses_abilities(&files), "{}", files.report);
    let files = convert_dashes(
        ["NoAiming=true", "", ""],
        &[
            (
                "Side",
                "EndVelocityFactor=0.083333\nNegateGravityForDuration=true",
            ),
            ("Dash", BOOST),
        ],
    );
    files.assert_records("Box - A.bot", &timed_jump(900.0, [3.0, 3.0]));
    files.assert_records("Box - A.bot", &[("EnableBlink?", Value::Bool(true))]);
    files.assert_section(DASH, Outcome::Converted, "");
    files.assert_section("[Movement Ability Profile] Side", Outcome::Converted, "");
}

/// The floor of a map without any is below the bodies of all bots. The player falls on it and is
/// 170 cm high.
#[test]
fn plain_floors_are_below_everybody() {
    let body = with(PROFILES, "Body", "Gravity=0\nMainBBHeight=400");
    let points = [spawn_point(1, 0, 100), spawn_point(2, 500, -900)].join(",");
    let found = read_back(&place_text(&body, &points));
    let map = found.geometry.expect("the map is there").value;
    let bot = map.spawn_groups[0].areas[0].position.z;
    assert_eq!(map.player_spawns[0].position.z - bot, 87.0 - 200.0);
    let floor = Obstacles::of(&map).column(1000.0, 1000.0);
    assert!(floor[0].max <= bot - 200.0, "{floor:?}");
}

/// References to nothing get plain profiles.
#[test]
fn missing_profiles_are_replaced() {
    let reason = "the file has no profile with this name";
    for (section, parts) in [
        ("[Bot Profile]\nName=A\n", 5),
        ("[Bot Profile]\nName=A\nCharacterProfile=Nobody\n", 5),
        ("[Bot Profile]\nName=A\nDodgeProfileNames=Nothing\n", 5),
        ("[Character Profile]\nName=Me\nWeaponProfileNames=Air\n", 4),
        ("", 4),
    ] {
        let files = convert("", section);
        let mut reasons = files.report.entries.iter().flat_map(|it| &it.reasons);
        assert!(reasons.any(|it| it.contains(reason)), "{}", files.report);
        assert!(files.parts.len() <= parts, "{:?}", files.names());
        files.part("Box - A.bot");
        files.part("Box - Me.char");
    }
}

/// Unused profiles are only counted, and other sections are named.
#[test]
fn unused_sections_are_reported() {
    let others = "[Bot Profile]\nName=B\n[Bot Profile]\nName=C\n\
                  [Movement Ability Profile]\nName=Dash\n[Mystery]\n";
    let files = convert("", &format!("{PROFILES}{others}"));
    for (section, reason) in [
        ("[Bot Profile] 2 not used", "nothing in the new scenario"),
        (
            "[Movement Ability Profile] 1 not used",
            "nothing in the new scenario",
        ),
        ("[Mystery] (no name)", "not known"),
    ] {
        files.assert_section(section, Outcome::NotConverted, reason);
    }
    let details = "looks, sounds and some details of movement and weapons";
    files.assert_section(details, Outcome::NotConverted, "not converted yet");
}

/// Converts a bot that has an ability with an exploding weapon. The other settings are for the
/// scenario, the bot, its character, its ability and its weapon.
fn convert_fuse([top, bot, body, ability, weapon]: [&str; 5]) -> Files {
    let sections = with(PROFILES, "A", &format!("UseAbilityFrequency=1\n{bot}"));
    let body = format!("AbilityProfileNames=Fuse.abilwep;;\nMaxHealth=3\n{body}");
    let sections = with(&sections, "Body", &body);
    let ability = format!(
        "[Weapon Ability Profile]\nName=Fuse\nWeaponProfile=Bomb\nChargeTimer=0.09\nDelayAfterUse=0\n\
         AIReuseTimer=0.01\nAIUseOutOfCombat=true\nAIMaxTargDist=900000\nAIMaxTargFOV=360\n\
         {ability}\n"
    );
    let weapon = format!(
        "[Weapon Profile]\nName=Bomb\nType=Projectile\nCategory=SemiAuto\nExplosive=true\n\
         TimeBetweenShots=0.4\nMaxTravelTime=0.3\nRadius=3\nDamageAtCenter=2\nDamageAtEdge=2\n\
         SelfDamageMultiplier=1\nDelayAfterSpawn=0.01\nMuzzleVelocityMin=X=0.1 Y=0 Z=0\n{weapon}\n"
    );
    convert(top, &format!("{sections}{ability}{weapon}"))
}

/// Asserts the life time and the health of a bot, if it has a life time.
#[track_caller]
fn assert_life(files: &Files, life: Option<f32>, health: f32) {
    let life_time = life.map(|life| ("LifeTime", float(life)));
    files.assert_records("Box - A.bot", &Vec::from_iter(life_time));
    files.assert_records(
        "Box - A.bot",
        &[
            ("LifeTime?", Value::Bool(life.is_some())),
            ("Health", float(health)),
        ],
    );
}

/// A bot whose own weapon kills it lives until its last explosion. One right after its spawn takes
/// its health before anybody can hit it. A shot without a flight explodes at once.
#[test]
fn bots_that_kill_themselves_have_a_life_time() {
    let far = "Type=Hitscan\nRadius=10000\nDamageAtCenter=1\nDamageAtEdge=1";
    let slow = format!("{far}\nDelayBeforeShot=0.25");
    for (bot, body, ability, weapon, life, health) in [
        ("", "", "", "", 0.51, 1.0),
        ("", "", "", "TimeBetweenShots=0.25", 0.36, 1.0),
        ("", "", "AIReuseTimer=0.5", "", 0.71, 1.0),
        ("", "", "ChargeTimer=0.95", "", 1.11, 1.0),
        ("AbilityUseTimer=0.6", "MaxHealth=1", "", "", 0.61, 1.0),
        ("", "MaxHealth=1", "", far, 0.1, 1.0),
        ("", "MaxHealth=1", "", &slow, 0.35, 1.0),
        (
            "",
            "MaxHealth=1",
            "ChargesOnSpawn=0\nChargeTimer=0.96",
            far,
            1.0,
            1.0,
        ),
    ] {
        let files = convert_fuse(["", bot, body, ability, weapon]);
        assert_life(&files, Some(life), health);
        assert!(!loses_abilities(&files), "{}", files.report);
        assert!(!reasons(&files, "[Bot Profile] A").contains("in steps"));
    }
    let files = convert_fuse([
        "",
        "",
        "MaxHealth=25",
        "",
        "DamageAtCenter=5\nDamageAtEdge=5",
    ]);
    assert_life(&files, Some(1.71), 20.0);
    assert!(
        reasons(&files, "[Bot Profile] A").contains("in steps"),
        "{}",
        files.report
    );
}

/// A bot only has a life time if its weapon kills it whatever the player does.
#[test]
fn bots_that_do_not_kill_themselves_live_on() {
    for (bot, body, ability, weapon) in [
        ("UseAbilityFrequency=0.5", "", "", ""),
        ("", "", "AIMinTargDist=1000", ""),
        ("", "", "AIMaxSelfHealth=50", ""),
        ("", "", "AIDamageReaction=true", ""),
        ("", "", "AIUseInAir=false", ""),
        ("", "", "MaxCharges=0.5", ""),
        ("", "", "", "Explosive=false"),
        ("", "", "", "SelfDamageMultiplier=0"),
        ("", "", "", "DelayAfterSpawn=0"),
        ("", "", "", "DelayAfterSpawn=0.5"),
        ("", "", "", "Type=Hitscan"),
    ] {
        let files = convert_fuse(["", bot, body, ability, weapon]);
        assert_life(&files, None, 3.0);
        let reasons = reasons(&files, "[Bot Profile] A");
        assert!(reasons.contains(LOST_SHOTS), "{weapon}: {}", files.report);
        assert!(!loses_abilities(&files), "{}", files.report);
    }
}

/// Reason for the shots of abilities.
const LOST_SHOTS: &str = "the shots of its abilities are lost";

/// A weapon ability whose shots do not fly, do not explode and reach nobody does nothing.
#[test]
fn shots_that_reach_nobody_do_nothing() {
    let weapon = "Type=Hitscan\nExplosive=false\nMaxHitscanRange=0.1";
    let files = convert_fuse(["", "", "", "", weapon]);
    assert_life(&files, None, 3.0);
    let reasons = reasons(&files, "[Bot Profile] A");
    assert!(!reasons.contains(LOST_SHOTS), "{}", files.report);
    assert!(!loses_abilities(&files), "{}", files.report);
}

/// A movement ability that only takes health away gives a bot a life time, like a weapon that it kills
/// itself with. A use before anybody can hit the bot is taken off its health.
#[test]
fn abilities_that_take_health_give_a_life_time() {
    let drain = "AbilityDuration=0\nMainVelocity=0\nHealthRestore=-5\nChargesOnSpawn=1\n\
                 ChargeTimer=0.5\nAIReuseTimer=0.01";
    let files = convert_dash(["", "MaxHealth=10", ""], drain);
    let expected = [
        ("Health", float(5.0)),
        ("LifeTime?", flag(true)),
        ("LifeTime", float(0.7)),
    ];
    files.assert_records("Box - A.bot", &expected);
    assert!(!loses_abilities(&files), "{}", files.report);
    let files = convert_dash(["UseAbilityFrequency=0.5", "MaxHealth=10", ""], drain);
    let mean = "it dies after its mean life time, not after a random one";
    assert!(
        reasons(&files, "[Bot Profile] A").contains(mean),
        "{}",
        files.report
    );
}

/// Converts a bot that sprints, with more settings for its character and its ability. It uses the
/// ability every second, which makes it twice as fast for half of that.
fn convert_sprint(body: &str, ability: &str) -> Files {
    let body = format!("AbilityProfileNames=Run.abilsprint;;\n{body}");
    let sections = with(PROFILES, "Body", &body);
    let sprint = format!(
        "[Sprint Ability Profile]\nName=Run\nSpeedModifier=2\nAbilityDuration=0.5\nChargeTimer=0.95\n\
         DelayAfterUse=0\nAIReuseTimer=0.01\nAIDamageReaction=false\n{ability}\n"
    );
    convert("", &format!("{sections}{sprint}"))
}

/// A bot that sprints gets the mean speed for good. Ahead it always sprints, but sideways only if the
/// ability allows that, and its acceleration limits how fast it gets within one sprint.
#[test]
fn sprints_change_the_speed() {
    for (body, ability, speed) in [
        ("", "90DegreeSprint=true", 750.0),
        ("", "", 500.0),
        ("Acceleration=500", "90DegreeSprint=true", 625.0),
        ("", "90DegreeSprint=true\nSpeedModifier=0.5", 375.0),
        (
            "",
            "90DegreeSprint=true\nAIUseInCombat=false\nAIUseOutOfCombat=false",
            500.0,
        ),
    ] {
        let files = convert_sprint(body, ability);
        files.assert_records("Box - A.bot", &[("MovementSpeed", float(speed))]);
        assert!(!loses_abilities(&files), "{}", files.report);
        let steady = "its sprints become a steady speed";
        let has = reasons(&files, "[Bot Profile] A").contains(steady);
        assert_eq!(
            has,
            speed != 500.0 || ability.is_empty(),
            "{ability}: {}",
            files.report
        );
    }
}

/// The melee hits of a target reach the player, and those of a helper reach other bots. Only the
/// pushes of a helper are converted.
#[test]
fn melee_hits_are_reported() {
    for (is_helper, ability, is_lost) in [
        (false, "FlatKnockbackHorizontal=760", true),
        (false, "HurtboxDamage=10", true),
        (false, "", false),
        (true, "HurtboxDamage=10", true),
        (true, "FlatKnockbackHorizontal=760", false),
    ] {
        let pusher = pusher("B", is_helper, ability);
        let files = convert("AddedBots=A.bot;B.bot", &format!("{PROFILES}{pusher}"));
        let reasons = reasons(&files, "[Bot Profile] B");
        let lost = reasons.contains("its melee hits on others are lost");
        assert_eq!(lost, is_lost, "{is_helper} {ability}: {reasons}");
        let unconverted = reasons.contains("abilities are not converted yet");
        assert!(!unconverted, "{is_helper} {ability}: {reasons}");
    }
}

/// An explosion that reaches the player takes points away at the end of the life of a bot, also from
/// a player that nothing can kill.
#[test]
fn bots_that_hurt_the_player_by_their_death_take_points_away() {
    let far = "Type=Hitscan\nDelayBeforeShot=0.35\nRadius=10000\nDamageAtCenter=1\nDamageAtEdge=1";
    let lost = "ScorePerKill=1\nScoreLossPerDamageTaken=0.5";
    for top in [lost, &format!("{lost}\nInvinciblePlayer=true")] {
        let files = convert_fuse([top, "", "MaxHealth=1", "", far]);
        files.assert_records(
            "Box - A.bot",
            &[
                ("EventsCount", float(1.0)),
                ("EventTrigger_1", text("ON DESPAWN")),
                ("EventTriggered_1", text("POINTS PENALTY")),
                ("EventPowerMin_1", float(1.0)),
                ("LifeTime", float(0.45)),
            ],
        );
        let target = "ScoreLossPerDamageTaken=0.5 -> POINTS PENALTY event";
        assert!(
            files.report.to_string().contains(target),
            "{}",
            files.report
        );
    }
    for (top, weapon) in [("ScorePerKill=1", far), (lost, "")] {
        let files = convert_fuse([top, "", "MaxHealth=1", "", weapon]);
        files.assert_records("Box - A.bot", &[("EnableEvents?", Value::Bool(false))]);
    }
}

/// A target that loses its health within 3 s gets the only charge of a melee ability after 2.98 s, so a hit takes
/// points away when nobody kills it in time. That needs a target that uses the ability whatever the player does, a
/// hit that comes at the end and reaches the player in front of the target, and a player who survives it or is
/// invincible.
#[test]
fn melee_hits_at_the_end_of_a_life_take_points_away() {
    let weak = "MaxHealth=1";
    for (top, player, bot, ability, distance, is_kept) in [
        ("", "", "", "", -1200.0, true),
        (
            "",
            "",
            "",
            "AIMaxTargFOV=0.1\nAIMaxTargDist=500",
            -1200.0,
            true,
        ),
        ("InvinciblePlayer=true", weak, "", "", -1200.0, true),
        ("", weak, "", "", -1200.0, false),
        ("", "", "NoAiming=false", "", -1200.0, false),
        ("", "", "UseAbilityFrequency=0.5", "", -1200.0, false),
        ("", "", "", "AIUseOutOfCombat=false", -1200.0, false),
        ("", "", "", "AIMaxSelfHealth=50", -1200.0, false),
        ("", "", "", "ChargesOnSpawn=1", -1200.0, false),
        ("", "", "", "ChargeTimer=2.5", -1200.0, false),
        ("", "", "", "", 1200.0, false),
        ("", "", "", "", -9000.0, false),
    ] {
        let top = format!("ScorePerKill=1\nScoreLossPerDamageTaken=20\n{top}");
        let bot = format!("NoAiming=true\nAbilityUseTimer=0.00001\n{bot}");
        let body =
            "AbilityProfileNames=Hit.abilmelee;;\nMaxHealth=10.485\nHealthRegenPerSec=-3.495";
        let strike = format!(
            "[Melee Ability Profile]\nName=Hit\nHurtboxRadius=4000\nHurtboxDamage=1\nMaxCharges=1\n\
             ChargeTimer=2.98\nChargesOnSpawn=0\nAIReuseTimer=0.00001\nAIUseOutOfCombat=true\n\
             AIUseOnGround=true\nAIUseInAir=true\nAIMinSelfHealth=0\nAIMaxSelfHealth=100\n{ability}\n"
        );
        let files = convert_flight(distance, [&top, player, &bot, body], &strike);
        let case = format!(
            "{top} {player} {bot} {ability} {distance}: {}",
            files.report
        );
        let is_lost =
            reasons(&files, "[Bot Profile] A").contains("its melee hits on others are lost");
        assert_eq!(is_lost, !is_kept, "{case}");
        let expected = if is_kept {
            Vec::from([
                ("LifeTime", float(3.0)),
                ("EventTrigger_1", text("ON DESPAWN")),
                ("EventTriggered_1", text("POINTS PENALTY")),
                ("EventPowerMin_1", float(20.0)),
            ])
        } else {
            Vec::from([("EnableEvents?", flag(false))])
        };
        files.assert_records("Box - A.bot", &expected);
    }
}

/// An ability that sends a bot at the player, with most of its settings at what flying bots have.
const APPROACH: &str = "\
    [Movement Ability Profile]\nName=Go\nMainVelocity=5000\nAbilityDuration=1\nChargeTimer=60\n\
    ChargesOnSpawn=1\nEndVelocityFactor=1\nMainVelocityCanGoVertical=true\n\
    MainVelocitySetToMovementKeys=false\nAIMinTargDist=2000\nAIMaxTargFOV=1\n";

/// A weapon that explodes when it touches the player.
const CONTACT: &str = "\
    [Weapon Profile]\nName=Touch\nType=Projectile\nExplosive=true\nRadius=25\n\
    ExplodesOnContactWithEnemy=true\nDamageAtCenter=100\nDamageAtEdge=100\n\
    SelfDamageMultiplier=10\n";

/// Returns the sections of a player and a bot that nothing slows down, with settings for the player, the bot and
/// its character.
fn flight_sections([player, bot, body]: [&str; 3]) -> String {
    let sections = PROFILES.replace("MaxSpeed=500", "MaxSpeed=0\nGravity=0\nAerialFriction=0");
    let sections = sections.replace("Gun;;\n", &format!("Gun;;\n{player}\n"));
    let sections = with(&sections, "A", &format!("UseAbilityFrequency=1\n{bot}"));
    sections.replace("AerialFriction=0\n", &format!("AerialFriction=0\n{body}\n"))
}

/// Converts a bot that has abilities and that starts at a distance from the player. The other
/// settings are for the scenario, the player, the bot and its character.
fn convert_flight(distance: f64, [top, player, bot, body]: [&str; 4], others: &str) -> Files {
    let sections = flight_sections([player, bot, body]);
    let place = |place, team| {
        format!(
            "\tentity\n\t\ttype PlayerSpawn\n\t\tVector3 position 0.0 0.0 {place:.1}\n\
             \t\tBool8 {team} 0\n"
        )
    };
    let places = [place(0.0, "teamB"), place(distance, "teamA")].concat();
    convert_text(&format!(
        "{TOP}PlayerTeam=1\nBotTeams=2\n{top}\n{sections}{others}[Map Data]\n\
         reflex map version 8\nglobal\n{places}"
    ))
}

/// Asserts that a bot flies straight at the player until it dies, or grows instead, and that nothing of its abilities is lost.
#[track_caller]
fn assert_flight(files: &Files, life: f32, grows: bool) {
    files.assert_records(
        "Box - A.bot",
        &[
            ("LifeTime?", flag(true)),
            ("LifeTime", float(life)),
            ("EnableSizeShifting?", flag(grows)),
        ],
    );
    if grows {
        files.assert_records("Box - A.bot", &[("SizeShiftEndTrigger", text("NONE"))]);
    }
    let map = files.parts.iter().find(|(name, _)| name.ends_with(".map"));
    let mut records = map.expect("there is a map").1.records.iter();
    let has_pads = records.any(|record| {
        let is_full = matches!(&record.value, Value::Structs(pads) if !pads.elements.is_empty());
        record.name.to_string() == "JumpPads" && is_full
    });
    assert_eq!(has_pads, !grows);
    assert!(!loses_abilities(files), "{}", files.report);
}

/// A bot that flies at the player and explodes there does that from a launch pad. It takes points
/// away at the end.
#[test]
fn bots_fly_at_the_player() {
    let top = "ScorePerKill=1\nScoreLossPerDamageTaken=0.5";
    let bot = "UseWeapons=true";
    let body = "AbilityProfileNames=Go.abilmov;;\nWeaponProfileNames=Touch;;";
    let others = format!("{APPROACH}{CONTACT}");
    let files = convert_flight(10_000.0, [top, "", bot, body], &others);
    assert_flight(&files, 2.078, false);
    files.assert_records(
        "Box - A.bot",
        &[
            ("EventTrigger_1", text("ON DESPAWN")),
            ("EventTriggered_1", text("POINTS PENALTY")),
            ("EventPowerMin_1", float(50.0)),
        ],
    );
    assert!(!reasons(&files, "[Bot Profile] A").contains("do not shoot"));
    let regains = format!("{body}\nHealthRegenPerSec=-100");
    let files = convert_flight(10_000.0, [top, "", bot, &regains], &others);
    assert_flight(&files, 1.0, false);
}

/// A bot that flies at the player and has nothing that kills it grows and then keeps its size. Its melee
/// hits on the player are lost.
#[test]
fn bots_that_stay_at_the_player_keep_their_size() {
    let strike = "[Melee Ability Profile]\nName=Hit\nHurtboxDamage=1\nAIMaxTargDist=500\n";
    for (ability, others) in [("", ""), ("Hit.abilmelee", strike)] {
        let body = format!("AbilityProfileNames=Go.abilmov;{ability};");
        let files = convert_flight(
            10_000.0,
            ["", "", "", &body],
            &format!("{APPROACH}{others}"),
        );
        let expected = [
            ("LifeTime?", flag(false)),
            ("EnableSizeShifting?", flag(true)),
            ("EndSizeDuration", float(1e6)),
        ];
        files.assert_records("Box - A.bot", &expected);
        assert!(!loses_abilities(&files), "{}", files.report);
        let found = reasons(&files, "[Bot Profile] A").contains("melee hits on others are lost");
        assert_eq!(found, !ability.is_empty(), "{}", files.report);
    }
}

/// A bot that gets into a zone that kills it on its way to the player dies there, also behind a teleporter. Its melee
/// hits on the player until then take points away.
#[test]
fn bots_that_fly_into_a_deadly_zone_die_there() {
    let body = "AbilityProfileNames=Go.abilmov;Hit.abilmelee;";
    let sections = flight_sections(["", "", body]);
    let target = r#"{"name":"Target","value":"End"}"#;
    let objects = [
        spawn_point(1, 0, 0),
        spawn_point(2, 10_000, 0),
        zone("Teleporter", [4846, -500, -500], [1, 10, 10], target),
        zone(
            "Waypoint",
            [-1000, 0, 0],
            [1; 3],
            r#"{"name":"Name","value":"End"}"#,
        ),
        zone(
            "Hurt",
            [-1100, -100, 0],
            [2, 2, 4],
            r#"{"name":"Kill","value":true}"#,
        ),
    ];
    for (farthest, events) in [
        (6000.0, ("EventPowerMin_1", float(10.0))),
        (100.0, ("EnableEvents?", flag(false))),
    ] {
        let sections = format!(
            "ScorePerKill=5\nScoreLossPerDamageTaken=10\n{sections}{APPROACH}\
             [Melee Ability Profile]\nName=Hit\nHurtboxRadius=4000\nHurtboxDamage=1\nMaxCharges=1\n\
             ChargesOnSpawn=1\nChargeTimer=1\nAIReuseTimer=1\nAIUseInCombat=true\nAIUseOnGround=true\n\
             AIUseInAir=true\nAIMaxSelfHealth=100\nAIMaxTargHealth=100\nAIMaxTargFOV=15\n\
             AIMaxTargDist={farthest}\n"
        );
        let files = convert_text(&place_text(&sections, &objects.join(",")));
        assert_flight(&files, 1.1, false);
        files.assert_records("Box - A.bot", &[events]);
    }
}

/// A bot that flies back when it is near, and only explodes when it is far away, does that too.
#[test]
fn bots_that_fly_back_grow_and_shrink() {
    let back = APPROACH.replace("Name=Go", "Name=Back");
    let back = back
        .replace("=5000", "=-7500")
        .replace("Duration=1", "Duration=0.5");
    let back = format!("{back}AIMinTargDist=0\nAIMaxTargDist=1000\n");
    let gun = |name, limits, radius, damage| {
        format!(
            "[Weapon Ability Profile]\nName={name}\nWeaponProfile={name}\n{limits}\n\
             [Weapon Profile]\nName={name}\nType=Projectile\nExplosive=true\nMaxTravelTime=0.3\n\
             Radius={radius}\nDamageAtCenter={damage}\nDamageAtEdge={damage}\n\
             SelfDamageMultiplier=1\nDelayAfterSpawn=0.01\nMuzzleVelocityMin=X=0.1 Y=0 Z=0\n"
        )
    };
    let hurt = gun(
        "Hurt",
        "AIMinSelfHealth=100\nAIMinTargDist=4000\nAIMaxTargDist=7000",
        3,
        50,
    );
    let end = "AIMaxSelfHealth=51\nAIMinTargDist=7000\nAIMaxTargDist=10000";
    let end = gun("End", end, 10_000, 100);
    let body = "AbilityProfileNames=Go.abilmov;Back.abilmov;Hurt.abilwep;End.abilwep";
    let others = [APPROACH, &back, &hurt, &end].concat();
    for (top, player, has_steps) in [
        ("", "", true),
        ("", "WeaponProfileNames=Strong", false),
        (
            "ScorePerDamage=1\nEnableOverDamage=true",
            "WeaponProfileNames=Strong",
            false,
        ),
        (
            "ScorePerDamage=1\nEnableOverDamage=false",
            "WeaponProfileNames=Strong",
            true,
        ),
    ] {
        let others = format!("{others}[Weapon Profile]\nName=Strong\nDamagePerShot=100\n");
        let files = convert_flight(10_100.0, [top, player, "", body], &others);
        assert_flight(&files, 2.91, true);
        let found = reasons(&files, "[Bot Profile] A").contains("in steps");
        assert_eq!(found, has_steps, "{}", files.report);
    }
}

/// A bot does not grow if something else moves it or the player, or if its weapon goes on at the player.
#[test]
fn other_bots_that_fly_at_the_player_do_not_grow() {
    let others = format!("{APPROACH}{CONTACT}");
    let body = "AbilityProfileNames=Go.abilmov;;\nWeaponProfileNames=Touch;;";
    let shoots = "UseWeapons=true";
    for (player, bot, more, others) in [
        ("MaxSpeed=500", shoots, "", others.clone()),
        ("", shoots, "AerialFriction=1", others.clone()),
        ("", shoots, "MaxSpeed=100", others.clone()),
        ("", shoots, "InvincibleBots=true", others.clone()),
        (
            "",
            shoots,
            "",
            others.replace("Velocity=5000", "Velocity=-5000"),
        ),
        (
            "",
            shoots,
            "",
            others.replace("Vertical=true", "Vertical=false"),
        ),
        (
            "",
            shoots,
            "",
            others.replace("Multiplier=10", "Multiplier=0"),
        ),
    ] {
        let body = format!("{body}\n{more}");
        let files = convert_flight(10_000.0, ["", player, bot, &body], &others);
        files.assert_records("Box - A.bot", &[("EnableSizeShifting?", flag(false))]);
    }
}

/// Returns a block that is 20 m long and high and 1 m thick, with its side towards the middle at this
/// distance to the right, or to the left if it is negative.
fn side_wall(distance: i32) -> String {
    let near = if distance < 0 {
        distance - 100
    } else {
        distance
    };
    format!(
        r#"{{"type":"brush","name":"Clip","mesh":"Cube","rotation":"0.0, 0.0, 0.0",
        "location":"-1000.0, {near}.0, -1000.0","scale":"20.0, 1.0, 20.0"}}"#
    )
}

/// Returns a scenario with a target between walls 800 cm to its left and right, and with bots that push it
/// away from both walls. They stand behind them, and follow the target along them. Helpers in the team of
/// the target push nobody.
fn pushed_aside(ability: &str, teams: &str) -> String {
    let target = with(PROFILES, "Dodge", "MinLRTimeChange=2\nMaxLRTimeChange=3");
    let target = with(&target, "Body", "AirControl=1\nAcceleration=2000");
    let mut objects = vec![side_wall(800), side_wall(-800), slab(-100)];
    objects.extend([spawn_point(1, 0, 100), spawn_point(2, 500, 100)]);
    let mut sections = target;
    for (name, team, side) in [("P3", 4, 900), ("P4", 8, -900)] {
        let point = spawn_point(team, 500, 100);
        objects.push(point.replace("500.0, 0.0,", &format!("500.0, {side}.0,")));
        let helper = pusher(
            name,
            true,
            &format!("{TIMERS}\nHurtboxRadius=300\n{ability}"),
        );
        sections += &with(&helper, &format!("{name} Body"), "MaxSpeed=10000");
    }
    let text = place_text(&sections, &objects.join(","));
    let text = text.replace("BotTeams=2", &format!("BotTeams={teams}"));
    text.replace("AddedBots=A.bot", "AddedBots=A.bot;P3.bot;P4.bot")
}

/// Walls turn a target around farther away in Aimbeast, instead of the pushes of others to the side. Both
/// sides see them equally far. Without a search, and with helpers that push nobody, nothing stands in for
/// them, and the report says what is lost.
#[test]
fn pushes_to_the_side_are_imitated() {
    let aside = "FlatKnockbackHorizontal=30";
    let reason = "no other bot pushes it to the side in Aimbeast";
    let lost = "pushes other bots to the side";
    for (effort, teams, is_imitated) in [
        (Effort::Usual, "2;4;8", true),
        (Effort::Quick, "2;4;8", false),
        (Effort::Usual, "2;2;2", false),
    ] {
        let files = convert_text_with(&pushed_aside(aside, teams), effort);
        let target = reasons(&files, "[Bot Profile] A");
        let helper = reasons(&files, "[Bot Profile] P3");
        let case = format!("{effort:?} {teams}: {target} / {helper}");
        assert_eq!(target.contains(reason), is_imitated, "{case}");
        assert_eq!(
            helper.contains(lost),
            !is_imitated && teams != "2;2;2",
            "{case}"
        );
        let bot = files.part("Box - A.bot");
        let range = |name: &str| {
            let mut records = bot.records.iter();
            let record = records.find(|record| record.name.to_string() == name);
            record.map(|record| format!("{:?}", record.value))
        };
        let sides = ["Left", "Right"].map(|side| range(&format!("{side} Wall Detection Range")));
        assert_eq!(sides[0], sides[1], "{case}");
        let speed = range("MovementSpeed").expect("the bot has a speed");
        let is_faster = speed != format!("{:?}", float(500.0));
        assert_eq!(
            target.contains("it is faster"),
            is_faster,
            "{case}: {speed}"
        );
    }
}

/// A helper that pushes a target away from a wall becomes a look for walls in the report, if the target has one
/// instead of the pushes. It is only left out if the target moves more like before without one, if there is no
/// search, or if the helper pushes nobody.
#[test]
fn helpers_become_a_look_for_walls() {
    let usual = Effort::Usual;
    for (push, effort, teams, is_replaced) in [
        (240, usual, "2;4;8", Some(true)),
        (4, usual, "2;4;8", Some(false)),
        (60, Effort::Quick, "2;4;8", None),
        (60, usual, "2;2;2", None),
    ] {
        let text = pushed_aside(&format!("FlatKnockbackHorizontal={push}"), teams);
        let times = "MinLRTimeChange=0.5\nMaxLRTimeChange=1";
        let text = text.replace("MinLRTimeChange=2\nMaxLRTimeChange=3", times);
        let files = convert_text_with(&text, effort);
        let outcome = if is_replaced == Some(true) {
            Outcome::Approximated
        } else {
            Outcome::NotConverted
        };
        files.assert_section("[Bot Profile] P3", outcome, "this helper is left out");
        let reasons = reasons(&files, "[Bot Profile] P3");
        let case = format!("{push} {effort:?} {teams}: {reasons}");
        let found = ["instead of its pushes to the side", "do not look for walls"];
        let found = found.map(|reason| reasons.contains(reason));
        let expected = [true, false].map(|looks| is_replaced == Some(looks));
        assert_eq!(found, expected, "{case}");
        let name = "Wall Detection Range of A";
        assert_eq!(
            files.report.to_string().contains(name),
            expected[0],
            "{case}"
        );
        let bot = files.part("Box - A.bot");
        let mut records = bot.records.iter();
        let record = records.find(|record| record.name.to_string() == "DisableWallDetection?");
        let is_blind = record.is_some_and(|record| record.value == flag(true));
        assert!(is_replaced.is_none_or(|looks| looks != is_blind), "{case}");
    }
}

/// Returns a waypoint with a name, 1000 cm ahead, so many centimetres to the side and above 0.
fn waypoint(name: &str, side: i32, height: i32) -> String {
    format!(
        r#"{{"type":"gameObject","name":"Waypoint","location":"1000.0, {side}.0, {height}.0",
        "rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0",
        "properties":[{{"name":"Name","value":"{name}"}}]}}"#
    )
}

/// Returns a spawn point of the bots 1000 cm ahead whose bots follow a path along some waypoints.
fn path_start(path: &str, looping: bool) -> String {
    format!(
        r#"{{"type":"gameObject","name":"SpawnPoint","location":"1000.0, 0.0, 400.0",
        "rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0",
        "properties":[{{"name":"TeamMask","value":2}},{{"name":"Path","value":"{path}"}},
        {{"name":"LoopingPath","value":{looping}}}]}}"#
    )
}

/// Converts the common profiles with a flying ball of 500 cm/s and 1000 cm/s² that follows a path
/// along these waypoints.
fn convert_path(path: &str, looping: bool, waypoints: &[String]) -> Files {
    convert_path_with(path, looping, waypoints, "MaxSpeed=0")
}

/// Converts the common profiles like [`convert_path`], with some settings of the player.
fn convert_path_with(path: &str, looping: bool, waypoints: &[String], player: &str) -> Files {
    let body = with(
        PROFILES,
        "Body",
        "MaxSpeed=500\nAcceleration=500\nAirControl=0\nGravity=0\nIsFlyer=true\nFlightObeysPitch=true\n\
         MainBBType=Spheroid",
    );
    let body = with(&body, "Me", player);
    let sections = with(&body, "Dodge", "WaypointLogic=FollowAimAtWaypoint");
    let mut objects = vec![spawn_point(1, 0, 100), path_start(path, looping)];
    objects.extend_from_slice(waypoints);
    convert_text(&place_text(&sections, &objects.join(",")))
}

/// A bot that flies along its view and strafes at a spawn point that is rolled by 30 degrees flies along a slanted line. In the game, `AirControl` counts for nothing
/// then, and its keys add `MaxSpeed` to `Acceleration` in each second (docs C-100). So the new bot has all of its control, and each part of the speed
/// and of both accelerations is as big as that part of the line.
#[test]
fn slanted_lines_need_no_control_in_the_air() {
    let body = "MaxSpeed=1800\nAcceleration=25600\nAirControl=0\nGravity=0\nIsFlyer=true\nFlightObeysPitch=true";
    let sections = PROFILES.replace("MaxSpeed=500", body);
    let sections = with(&sections, "A", "NoAiming=true");
    let sections = with(
        &sections,
        "Dodge",
        "ToggleLeftRight=true\nMinLRTimeChange=99\nMaxLRTimeChange=99",
    );
    let rolled = spawn_point(2, 1000, 400).replace(r#""rotation":"0.0"#, r#""rotation":"30.0"#);
    let files = convert_text(&place_text(
        &sections,
        &[spawn_point(1, 0, 100), rolled].join(","),
    ));
    files.assert_records("Box - A.bot", &[("AirControl", float(1.0))]);
    let level = 0.75_f32.sqrt();
    for (key, expected) in [
        ("MovementSpeed", 1800.0 * level),
        ("MovementAcceleration", 27400.0 * level),
        ("FlyUpSpeed", 900.0),
        ("FlyDownSpeed", 900.0),
        ("FlyUpAcceleration", 13700.0),
        ("FlyDownAcceleration", 13700.0),
    ] {
        files.assert_near("Box - A.bot", key, expected, 0.01);
    }
}

/// Aimbeast draws each spawn point equally often, so one of KovaaKs with twice the `Weight` of another one (0x141068ac0 of
/// 3.9.16) becomes two. The game only takes a number of a property that is written with a fraction.
#[test]
fn weights_of_spawn_points_are_kept() {
    let place = |side: i32, weight: f64| {
        format!(
            r#"{{"type":"gameObject","name":"SpawnPoint","location":"1000.0, {side}.0, 400.0",
            "rotation":"0.0, 0.0, 0.0","scale":"1.0, 1.0, 1.0",
            "properties":[{{"name":"TeamMask","value":2}},{{"name":"Weight","value":{weight:?}}}]}}"#
        )
    };
    let objects = [spawn_point(1, 0, 100), place(0, 1.0), place(500, 2.0)];
    let files = convert_text(&place_text(PROFILES, &objects.join(",")));
    let sides = files.bot_places("Box - Box.map");
    let sides: Vec<_> = sides.iter().map(|place| place[1]).collect();
    assert_eq!(sides, [0.0, 500.0, 500.0], "{}", files.report);
}

/// A bot that follows its path until it fights strafes from the start if it looks for the player, and keeps its path if not.
#[test]
fn paths_until_a_fight_need_a_bot_that_looks_away() {
    let sections = with(PROFILES, "Dodge", "WaypointLogic=FollowUntilCombat");
    let objects = [
        spawn_point(1, 0, 100),
        path_start("a,b", true),
        waypoint("a", 300, 100),
        waypoint("b", -300, 900),
    ];
    for (looks_away, reason) in [
        (
            "false",
            "it would follow its path while it does not see the player",
        ),
        (
            "true",
            "it follows its path even while it fights the player",
        ),
    ] {
        let sections = with(&sections, "A", &format!("NoAiming={looks_away}"));
        let files = convert_text(&place_text(&sections, &objects.join(",")));
        let report = files.report.to_string();
        assert!(report.contains(reason), "{report}");
    }
}

/// A bot that goes to and fro between two waypoints moves sideways and up and down at once, each way for the time that it
/// takes in KovaaKs. That is less than the 2 s for the whole way, because its reach of 110 cm lets it turn before it is there.
/// Each part of its speed and acceleration is as big as that part of the way, and it needs no control in the air for them.
/// It begins at its spawn point with a shorter way, which is a movement of its own, and an event turns its flight around with each new side.
#[test]
fn paths_between_two_waypoints_become_swings() {
    let waypoints = [waypoint("a", 300, 100), waypoint("b", -300, 900)];
    let files = convert_path("a,b", true, &waypoints);
    let expected = [
        ("MovementSpeed", float(300.0)),
        ("MovementAcceleration", float(600.0)),
        ("AirControl", float(1.0)),
        ("Fly System", text("V2 (LMP)")),
        ("FlyUpMinTime", float(99999.0)),
        ("FlyUpMaxTime", float(99999.0)),
        ("FlyDownMinTime", float(99999.0)),
        ("FlyDownMaxTime", float(99999.0)),
        ("FlyUpSpeed", float(400.0)),
        ("FlyDownSpeed", float(400.0)),
        ("FlyUpAcceleration", float(800.0)),
        ("FlySpeedScaledAccelerationDeceleration", Value::Bool(true)),
        ("EventTrigger_1", text("ON DIRECTION CHANGED (L/R)")),
        ("EventTriggered_1", text("FLY UP/DOWN")),
        ("EventPowerMin_1", float(0.0)),
        ("EventPowerMax_1", float(0.0)),
        ("EventChance_2", float(0.0)),
        ("MinimumDistanceThreshold", float(0.0)),
    ];
    files.assert_records("Box - A.bot", &expected);
    let expected = [
        ("LeftMinTime", float(1.95)),
        ("LeftMaxTime", float(1.95)),
        ("RightMinTime", float(1.95)),
        ("RightMaxTime", float(1.95)),
    ];
    files.assert_records("Box - Dodge.lmp", &expected);
    files.assert_records("Box - Dodge 2.lmp", &expected);
    let report = files.report.to_string();
    assert!(!report.contains("paths along waypoints"), "{report}");
    assert!(!report.contains("bots do not follow paths"), "{report}");
    assert!(
        report.contains("its path becomes a movement to and fro"),
        "{report}"
    );
}

/// A path that does not come back to its first waypoint is lost.
#[test]
fn open_paths_are_reported() {
    let waypoints = [waypoint("a", 300, 100), waypoint("b", -300, 900)];
    let files = convert_path("a,b", false, &waypoints);
    let report = files.report.to_string();
    let reason = "it does not follow its path, which does not come back to its first waypoint";
    assert!(report.contains(reason), "{report}");
}

/// Reads a scenario with these bots, whose spawn points have these paths between waypoints.
fn read_paths(bots: &str, starts: &[(&str, bool)]) -> Scenario {
    let body = with(
        PROFILES,
        "Body",
        "MaxSpeed=500\nAcceleration=500\nAirControl=0\nGravity=0\nIsFlyer=true\nFlightObeysPitch=true\nMainBBType=Spheroid",
    );
    let sections = with(&body, "Dodge", "WaypointLogic=FollowAimAtWaypoint");
    let sections = format!(
        "{sections}[Bot Profile]\nName=B\nCharacterProfile=Body\nDodgeProfileNames=Dodge\n"
    );
    let ways = [
        waypoint("a", 300, 100),
        waypoint("b", -300, 900),
        waypoint("c", 0, 500),
    ];
    let starts = starts.iter().map(|(path, loops)| path_start(path, *loops));
    let objects: Vec<_> = [spawn_point(1, 0, 100)]
        .into_iter()
        .chain(ways)
        .chain(starts)
        .collect();
    let text = place_text(&sections, &objects.join(","));
    let teams = vec!["2"; bots.split(';').count()].join(";");
    let text = text.replace("AddedBots=A.bot", &format!("AddedBots={bots}"));
    let text = text.replace("BotTeams=2", &format!("BotTeams={teams}"));
    let (scenario, _) = Kovaaks
        .read(text.as_bytes(), "File", &|_: &FileName| None)
        .expect("the scenario is valid");
    scenario
}

/// A bot whose spawn points have straight paths of their own becomes one for each slope and length of these. A spawn point without a path stays with the bot as it is, and all parts together are as
/// likely as before.
#[test]
fn bots_follow_the_path_of_their_spawn_point() {
    let scenario = read_paths(
        "A.bot",
        &[("a,b", true), ("b,a", true), ("a", false), ("", true)],
    );
    let kinds = &scenario.bots.value.kinds;
    assert!(kinds.len() > 2, "{kinds:?}");
    assert!((kinds.iter().map(|kind| kind.weight).sum::<f64>() - 1.0).abs() < 1e-9);
    let map = &scenario.geometry.as_ref().expect("the map is there").value;
    let places = map.spawn_groups.iter().map(|group| group.areas.len());
    assert_eq!(places.sum::<usize>(), 4);
    let moves = |kind: &&BotKind| {
        let bot = &kind.profile.as_ref().expect("it has one").value;
        let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
        patterns.any(|pattern| pattern.upward.is_some())
    };
    assert_eq!(kinds.iter().filter(|kind| !moves(kind)).count(), 1);
}

/// With two bots of which there is always one each, the parts of a bot only come to its own place.
#[test]
fn parts_of_bots_keep_their_places() {
    let scenario = read_paths("A.bot;B.bot", &[("a,b", true), ("a", false)]);
    let bots = &scenario.bots.value;
    for place in 0..2 {
        let all = bots.kinds.iter().map(|kind| kind.weight_at(place));
        assert!((all.sum::<f64>() - 1.0).abs() < 1e-9, "{:?}", bots.kinds);
    }
    let both = |kind: &BotKind| kind.weight_at(0) > 0.0 && kind.weight_at(1) > 0.0;
    assert!(!bots.kinds.iter().any(both), "{:?}", bots.kinds);
}

/// A bot whose spawn points have paths round three waypoints does not follow any of them, and the report counts them. One with a single spawn point does not have this loss.
#[test]
fn paths_of_several_spawn_points_are_reported() {
    let ways = [
        waypoint("a", 300, 100),
        waypoint("b", -300, 900),
        waypoint("c", 0, 500),
    ];
    let others = [&ways[..], &[path_start("c,b,a", true)]].concat();
    for (objects, is_lost) in [(&ways[..], false), (&others[..], true)] {
        let report = convert_path("a,b,c", true, objects).report.to_string();
        let reason = "a bot only follows a path here if it has a single spawn point";
        assert_eq!(report.contains(reason), is_lost, "{report}");
        assert_eq!(
            report.contains("[Map Data] 2 x SpawnPoint with a Path"),
            is_lost
        );
    }
}

/// Bots that appear somewhere in a volume go to a waypoint from different places, so each goes another way. No movement of all of them does that, and the report says so. From a single spawn point, it becomes a movement.
#[test]
fn paths_from_volumes_are_reported() {
    let start = path_start("a", false);
    let volume = start.replace("SpawnPoint", "SpawnVolume");
    let becomes = "its path becomes a movement";
    let ends = "it does not stop at the end of its path";
    for (start, is_followed) in [(&start, true), (&volume, false)] {
        let body = with(
            PROFILES,
            "Body",
            "MaxSpeed=500\nAcceleration=500\nAirControl=0\nGravity=0\nIsFlyer=true\nFlightObeysPitch=true\nMainBBType=Spheroid",
        );
        let sections = with(&body, "Dodge", "WaypointLogic=FollowAimAtWaypoint");
        let objects = [
            spawn_point(1, 0, 100),
            start.clone(),
            waypoint("a", 300, 900),
        ];
        let files = convert_text(&place_text(&sections, &objects.join(",")));
        let report = files.report.to_string();
        let is_found = report.contains(becomes) || report.contains(ends);
        assert_eq!(is_found, is_followed, "{report}");
    }
}

/// A teleporter of 3 m around the highest waypoint of [`circle`], which moves everybody who gets into it.
const TELEPORTER: &str = r#"{"type":"gameObject","name":"Teleporter","location":"850.0, -150.0, 600.0",
    "rotation":"0.0, 0.0, 0.0","scale":"3.0, 3.0, 3.0","properties":[{"name":"Target","value":"up"}]}"#;

/// Returns the names and the objects of twelve waypoints on a circle of 250 cm.
fn circle() -> (String, Vec<String>) {
    let names = Vec::from_iter((0..12).map(|index| format!("p{index}")));
    let waypoints = names.iter().enumerate().map(|(index, name)| {
        let angle = (index as f64 * 30.0).to_radians();
        let [side, height] = [250.0 * angle.cosine(), 500.0 + 250.0 * angle.sine()];
        waypoint(name, side.round() as i32, height.round() as i32)
    });
    (names.join(","), waypoints.collect())
}

/// A teleporter of the map in the way of a track would take the bot off it, so a block carries the bot along its path instead. A jump pad
/// does nothing to a bot that floats.
#[test]
fn tracks_need_a_way_without_teleporters() {
    let (names, mut waypoints) = circle();
    waypoints.push(waypoint("up", 0, 3000));
    let convert = |zone: String| {
        let objects = [waypoints.as_slice(), &[zone]].concat();
        convert_path(&names, true, &objects).report.to_string()
    };
    let report = convert(TELEPORTER.to_owned());
    assert!(!report.contains("track of "), "{report}");
    assert!(
        report.contains("invisible block that goes round"),
        "{report}"
    );
    let report = convert(TELEPORTER.replace("Teleporter", "JumpPad"));
    assert!(report.contains("track of "), "{report}");
}

/// A bot that goes round along more waypoints follows a track of launch pads if nothing else can get
/// into it: here a player who cannot move, and a loop of twelve waypoints 250 cm around its middle. It
/// floats, has no movement of its own, and keeps its health. Its body is 110 cm wide, so the gates are
/// 140 cm apart, and it gets 15 of them.
#[test]
fn paths_round_waypoints_become_tracks() {
    let (names, waypoints) = circle();
    let files = convert_path(&names, true, &waypoints);
    files.assert_records("", &[("SpawnInOrderID?", flag(false))]);
    let expected = [
        ("EnableBotMovement?", flag(false)),
        ("GravityScale", float(0.0)),
        ("LifeTime?", flag(false)),
    ];
    files.assert_records("Box - A.bot", &expected);
    let report = files.report.to_string();
    let (_, rest) = report
        .split_once("track of ")
        .expect("the path has a track");
    let count: usize = rest
        .split(' ')
        .next()
        .and_then(|it| it.parse().ok())
        .expect("a count");
    let mut records = files.part("Box - Box.map").records.iter();
    let pads = records.find(|record| record.name.to_string() == "JumpPads");
    let Some(Value::Structs(pads)) = pads.map(|record| &record.value) else {
        panic!("the map has launch pads");
    };
    assert_eq!(pads.elements.len(), count, "{report}");
    assert_eq!(count, 15, "{report}");
}

/// A bot that somebody can kill stands on an invisible block that goes round and round along its waypoints, if a track is no way. The block moves on ten times a second, which are 50 cm each at 500 cm/s.
/// Another one stays below the start, where the next bot waits after a kill.
#[test]
fn paths_around_waypoints_become_rides() {
    let waypoints = [
        waypoint("a", 300, 100),
        waypoint("b", -300, 900),
        waypoint("c", 0, 500),
    ];
    let files = convert_path_with("a,b,c", true, &waypoints, "MaxSpeed=300");
    files.assert_records("", &[("SpawnInOrderID?", flag(false))]);
    let expected = [
        ("LifeTime?", flag(false)),
        ("EnableBotMovement?", flag(false)),
        ("GravityScale", float(1.0)),
    ];
    files.assert_records("Box - A.bot", &expected);
    let mut records = files.part("Box - Box.map").records.iter();
    let blocks = records.find(|record| record.name.to_string() == "Containers");
    let Some(Value::Structs(blocks)) = blocks.map(|record| &record.value) else {
        panic!("the map has containers");
    };
    assert_eq!(blocks.elements.len(), 2);
    let report = files.report.to_string();
    assert!(
        report.contains("invisible block that goes round along 40 places"),
        "{report}"
    );
    assert!(
        report.contains("the next bot waits at the start"),
        "{report}"
    );
    assert!(!report.contains("[Dodge Profile] 1 not used"), "{report}");
}
