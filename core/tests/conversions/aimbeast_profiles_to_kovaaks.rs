//! Tests for the conversion of the player, the weapon, the bots and the map from
//! the files of an Aimbeast scenario to KovaaKs, one rule at a time.

use geometry::maths::Maths;
use std::cell::RefCell;

use super::aimbeast_to_kovaaks::{Named, convert_by, convert_with, encode, needed, text, value};
use super::*;
use aimbeast::Aimbeast;
use aimbeast::file::format::{Container, FString, SaveObject, StructArray, Tag, TagValue, Value};
use aimbeast::file::schema::{BOT, CHARACTER, CLASSES, Class, MOVEMENT, SCENARIO, WEAPON};
use contracts::choices::{Choice, Choices};
use contracts::trainer::FileName;
use contracts::{Effort, Options};
use kovaaks::file::format::{Document, Line, Map};

/// A file that a scenario needs: its name with the extension, and its records.
type File<'a> = (&'a str, Vec<Named>);

/// A converted scenario.
struct New {
    /// The new file.
    document: Document<'static>,
    /// What became of every record.
    report: Report,
}

/// Returns the value of the first setting with a key.
fn find<'a>(lines: &'a [Line], wanted: &str) -> Option<&'a str> {
    lines.iter().find_map(|line| match line {
        Line::Pair { key, value } if key == wanted => Some(value.as_ref()),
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

/// Stands for a record that a file lacks.
const LACKING: Value = Value::Raw(Vec::new());

/// Returns the records of a new file of a class with some of them changed. A file that lacks one would have the first value of its class there, which is another bot. So only what is [`LACKING`] is left out.
fn filled(class: &Class, changes: &[Named]) -> Vec<Named> {
    let name = [
        (&BOT, "bot"),
        (&CHARACTER, "character"),
        (&MOVEMENT, "movement"),
        (&WEAPON, "weapon"),
    ];
    let own = name.iter().find(|(known, _)| known.path == class.path);
    let presets: Vec<(&'static str, serde_json::Value)> = own.map_or_else(Vec::new, |(_, name)| {
        constants::read(&format!("aimbeast/presets/{name}"))
    });
    let is_changed = |name: &str| changes.iter().any(|(key, _)| *key == name);
    let left = presets.into_iter().filter(|(name, _)| !is_changed(name));
    let left = left.filter_map(|(name, preset)| Some((name, preset_value(&preset)?)));
    let mut all: Vec<_> = left.collect();
    let there = changes.iter().filter(|(_, value)| *value != LACKING);
    all.extend(there.cloned());
    all
}

/// Returns the first value of a record in a new file, unless it is an empty list.
fn preset_value(preset: &serde_json::Value) -> Option<Value> {
    match preset {
        serde_json::Value::Bool(flag) => Some(Value::Bool(*flag)),
        serde_json::Value::String(known) => Some(text(known.clone().leak())),
        serde_json::Value::Number(number) => Some(match number.as_i64() {
            Some(whole) => Value::Int(whole as i32),
            None => Value::Float(number.as_f64()? as f32),
        }),
        _ => None,
    }
}

/// Writes the file with a name, if it is one of these.
fn find_file(files: &[File], name: &FileName) -> Option<Vec<u8>> {
    let name = name.to_string();
    let (_, records) = files.iter().find(|(file, _)| *file == name)?;
    let mut classes = CLASSES.iter();
    let class = classes.find(|class| name.ends_with(&format!(".{}", class.extension)))?;
    Some(encode(class, filled(class, records)))
}

/// Converts a scenario with some changed records and some files. It has the usual gravity and protection of spawn points, which are 0 in one that lacks them.
fn convert(changes: &[Named], files: &[File]) -> New {
    let usual = [
        ("GravityMultiplier", number(1.0)),
        ("SpawnOverlapProtectionTime", number(1.0)),
    ];
    let is_changed = |name: &str| changes.iter().any(|(key, _)| *key == name);
    let usual = usual.into_iter().filter(|(name, _)| !is_changed(name));
    let records: Vec<_> = usual.chain(changes.iter().cloned()).collect();
    let (document, report) = convert_with(&records, &|name: &FileName| find_file(files, name));
    New { document, report }
}

/// Converts a scenario with one bot and some files to the same game, and returns the value of a
/// record of the first new file of a class.
fn convert_to_itself(files: &[File], class: &Class, key: &str) -> Value {
    let find_file = |name: &FileName| find_file(files, name);
    let scenario = encode(&SCENARIO, needed());
    let result = convert::convert(
        &Aimbeast,
        &Aimbeast,
        &scenario,
        "File",
        "File",
        &find_file,
        Effort::Quick,
    );
    let (new, _) = result.expect("the needed records are there");
    let mut parts = new.parts.iter();
    let part = parts.find(|part| part.extension == class.extension);
    let part = Container::read(&part.expect("the file is there").content);
    let object = SaveObject::decode(&part.expect("the new file is valid").payload, class);
    let mut records = object.expect("the new file is valid").records.into_iter();
    let record = records.find(|record| record.name.to_string() == key);
    record.expect("the record is there").value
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
/// the right, which follow each other, and without a way ahead or back.
fn strafes(left: [f32; 2], right: [f32; 2]) -> Vec<Named> {
    vec![
        ("LeftMinTime", number(left[0])),
        ("LeftMaxTime", number(left[1])),
        ("RightMinTime", number(right[0])),
        ("RightMaxTime", number(right[1])),
        ("AvoidRepeatingDodgeDirections", flag(true)),
        ("ForwardWeight", number(0.0)),
        ("BackWeight", number(0.0)),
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
    let reason = "KovaaKs has no factor for the friction of a stop";
    free.assert_source("Me.char", Outcome::Approximated, reason);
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
        ("Gravity", "1.6875"),
        ("InvinciblePlayer", "false"),
    ];
    free.assert_profile("Character", "Me", &expected);
    let still = convert(&[("DisablePlayerMovement?", flag(true))], &files);
    let expected = [
        ("MaxSpeed", "0.0"),
        ("CanCrouch", "false"),
        ("JumpVelocityMax", "0.0"),
        ("Gravity", "3.375"),
    ];
    still.assert_profile("Character", "Me", &expected);
}

/// Weapons keep their damage, their rate and their magazine. KovaaKs reads at least 0.01 s between two shots (0x1411bb960).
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
    for (rate, pause, outcome) in [
        (6000.0, "0.01", Outcome::Converted),
        (10_000.0, "0.01", Outcome::Approximated),
    ] {
        let fast = convert_weapon(&[("FireRate", number(rate))]);
        fast.assert_profile("Weapon", "LG", &[("TimeBetweenShots", pause)]);
        let reason = if outcome == Outcome::Converted {
            ""
        } else {
            "at most 100 times per second"
        };
        fast.assert_source("LG.weap", outcome, reason);
    }
    let launcher = convert_weapon(&[
        ("WeaponCategory", text("SEMI AUTO")),
        ("WeaponType", text("PROJECTILE")),
        ("ProjectileVelocity", number(3000.0)),
        ("ProjectileBulletRenderScale", number(0.5)),
        ("InfiniteAmmo?", flag(false)),
        ("AmmoCount", number(6.0)),
        ("ReloadTime", number(1.5)),
        ("Spread", number(10.0)),
        ("SpreadMoving", number(0.0)),
    ]);
    let reason = "its spread does not change while aiming down sights or crouching yet";
    launcher.assert_source("LG.weap", Outcome::Approximated, reason);
    assert!(!launcher.report.to_string().contains("projectiles"));
    let expected = [
        ("Type", "Projectile"),
        ("Category", "SemiAuto"),
        ("MuzzleVelocityMax", "X=3000.000 Y=0.000 Z=0.000"),
        ("ProjectileEnemyHitRadius", "25.0"),
        ("MagazineMax", "6"),
        ("ReloadTimeFromEmpty", "1.5"),
        ("SpreadSSA", "1.0,1.0,0.5,0.5"),
        ("SpreadMSA", "1.0,1.0,-1.0,0.0"),
    ];
    launcher.assert_profile("Weapon", "LG", &expected);
    let only_head = convert_weapon(&[("BodyDamage", number(0.0))]);
    let expected = [("DamagePerShot", "20.0"), ("HeadshotMultiplier", "1.0")];
    only_head.assert_profile("Weapon", "LG", &expected);
    let wide = convert_weapon(&[
        ("Spread", number(14.0)),
        ("SpreadMoving", number(30.0)),
        ("SpreadADS", number(1.0)),
        ("SpreadCrouch", number(1.0)),
        ("SpreadADSCrouch", number(1.0)),
    ]);
    wide.assert_source("LG.weap", Outcome::Converted, "");
    let expected = [
        ("SpreadSSH", "1.0,1.0,0.7,0.7"),
        ("SpreadMSH", "1.0,1.0,1.5,1.5"),
        ("CircularSpread", "true"),
    ];
    wide.assert_profile("Weapon", "LG", &expected);
}

/// An explosion does the same damage at any distance, also behind walls, but none to the player.
#[test]
fn explosions_spare_the_player() {
    let weapon = vec![
        ("WeaponType", text("PROJECTILE")),
        ("BodyDamage", number(8.0)),
        ("HeadDamage", number(8.0)),
        ("ProjectileSplashRange", number(200.0)),
    ];
    let launcher = convert(&[], &[("LG.weap", weapon)]);
    let walls = "shots that miss explode at walls too, where they can hurt bots nearby";
    launcher.assert_source("LG.weap", Outcome::Approximated, walls);
    let expected = [
        ("Explosive", "true"),
        ("Radius", "200.0"),
        ("ExplodesOnContactWithEnemy", "true"),
        ("DamageAtCenter", "8.0"),
        ("DamageAtEdge", "8.0"),
        ("SelfDamageMultiplier", "0.0"),
        ("BlockedByWorld", "false"),
    ];
    launcher.assert_profile("Weapon", "LG", &expected);
}

/// Each hit pushes a bot equally hard in Aimbeast, and the height of its target decides by
/// which record. Here the damage and the bot decide it.
#[test]
fn knockback_is_converted() {
    let raised = ("HeightFromGroundMin", number(100.0));
    let keeps = ("KeepSpawnHeightFromGround?", flag(true));
    let nearly = ("HeightFromGroundMin", number(0.5));
    for (ground, air, bot, expected) in [
        (2.0, 5.0, None, ["25.0", "1.0"]),
        (2.0, 5.0, Some(nearly), ["25.0", "1.0"]),
        (2.0, 5.0, Some(raised.clone()), ["25.0", "2.5"]),
        (2.0, 5.0, Some(keeps), ["25.0", "2.5"]),
        (0.0, 5.0, None, ["62.5", "0.0"]),
        (0.0, 5.0, Some(raised), ["62.5", "1.0"]),
        (0.0, 0.0, None, ["0.0", "1.0"]),
    ] {
        let weapon = vec![
            ("BodyDamage", number(8.0)),
            ("HeadDamage", number(8.0)),
            ("GroundKnockback", number(ground)),
            ("AirKnockback", number(air)),
        ];
        let bot = Vec::from_iter(bot);
        let new = convert(&[], &[("LG.weap", weapon), ("A.bot", bot)]);
        new.assert_source("LG.weap", Outcome::Converted, "");
        let [weapon, factor] = expected;
        let expected = [("KnockbackFactor", weapon), ("KnockbackFactorAir", weapon)];
        new.assert_profile("Weapon", "LG", &expected);
        new.assert_profile("Character", "A", &[("DamageKnockbackFactor", factor)]);
        new.assert_profile("Character", "Me", &[("DamageKnockbackFactor", "0.0")]);
    }
}

/// Pushes that do not fit the damage are reported, and so are those that get weaker with the
/// distance from an explosion.
#[test]
fn lost_knockback_is_reported() {
    let explosive = [
        ("WeaponType", text("PROJECTILE")),
        ("ProjectileSplashRange", number(200.0)),
        ("ProjectileScaleKnockbackForce?", flag(true)),
    ];
    for (body, head, kind, expected, reason) in [
        (
            8.0,
            20.0,
            None,
            "25.0",
            "pushes harder the more damage it does",
        ),
        (0.0, 20.0, None, "10.0", ""),
        (0.0, 0.0, None, "0.0", "a hit without damage does not push"),
        (
            8.0,
            8.0,
            Some(explosive),
            "25.0",
            "its explosions push as hard at any distance",
        ),
    ] {
        let mut weapon = vec![
            ("BodyDamage", number(body)),
            ("HeadDamage", number(head)),
            ("GroundKnockback", number(2.0)),
        ];
        weapon.extend(kind.into_iter().flatten());
        let new = convert(&[], &[("LG.weap", weapon)]);
        new.assert_profile("Weapon", "LG", &[("KnockbackFactor", expected)]);
        let outcome = if reason.is_empty() {
            Outcome::Converted
        } else {
            Outcome::Approximated
        };
        new.assert_source("LG.weap", outcome, reason);
    }
}

/// A spread that changes while the player aims down sights or crouches is
/// reported, unless the weapon has none or the scenario does not allow that.
#[test]
fn lost_spread_is_reported() {
    let locked = ("FixedHFOVRange?", flag(true));
    let still = ("DisablePlayerMovement?", flag(true));
    for (spread, factor, rules, is_lost) in [
        ("Spread", ("SpreadADS", 1.0), None, false),
        ("Spread", ("SpreadADS", 0.5), None, true),
        ("Spread", ("SpreadCrouch", 0.0), None, true),
        ("SpreadMoving", ("SpreadADSCrouch", 2.0), None, true),
        ("SpreadMoving", ("SpreadADS", 0.5), Some(&still), true),
        ("Spread", ("SpreadCrouch", 0.5), Some(&locked), true),
        ("Spread", ("SpreadADS", 0.5), Some(&locked), false),
        ("Spread", ("SpreadCrouch", 0.5), Some(&still), false),
        ("Spread", ("SpreadADSCrouch", 0.5), Some(&locked), false),
        ("Spread", ("SpreadADSCrouch", 0.5), Some(&still), false),
        ("BodyDamage", ("SpreadADS", 0.5), None, false),
    ] {
        let same = ["SpreadADS", "SpreadCrouch", "SpreadADSCrouch"].map(|key| (key, number(1.0)));
        let weapon = change(same.to_vec(), &[(factor.0, number(factor.1))]);
        let weapon = change(weapon, &[(spread, number(10.0))]);
        let new = convert(
            rules.map_or(&[], std::slice::from_ref),
            &[("LG.weap", weapon)],
        );
        let (outcome, reason) = if is_lost {
            (Outcome::Approximated, "its spread does not change")
        } else {
            (Outcome::Converted, "")
        };
        new.assert_source("LG.weap", outcome, reason);
    }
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
        ("MainBBHeadOffset", "3.5"),
    ];
    capsule.assert_profile("Character", "A", &expected);
    let ball = convert_bot(vec![
        ("BotType", text("CAPSULE")),
        ("CapsuleRadiusMin", number(0.8)),
        ("CapsuleHeightMin", number(0.02)),
        ("CapsuleHideHead?", flag(false)),
    ]);
    ball.assert_source("A.bot", Outcome::Converted, "");
    let expected = [
        ("MainBBType", "Spheroid"),
        ("MainBBRadius", "28.0"),
        ("MainBBHeadRadius", "17.5"),
        ("MainBBHeadOffset", "-6.0"),
    ];
    ball.assert_profile("Character", "A", &expected);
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

/// The game puts everyone above the spawn point: the middle of a body by its whole height, or
/// the middle of the body with its head. Each character takes that back, so that its body is
/// where it is in the source.
#[test]
fn bodies_appear_at_their_points() {
    let head = [
        ("CapsuleHideHead?", flag(false)),
        ("CapsuleHeadRadiusMin", number(2.0)),
        ("CapsuleHeadVerticalOffset", number(10.0)),
    ];
    let capsule = [
        ("BotType", text("CAPSULE")),
        ("CapsuleHeightMin", number(0.5)),
    ];
    let with_head = [&capsule[..], &head].concat();
    for (bot, height, offset) in [
        (
            vec![("SphereRadiusMin", number(2.0))],
            "100.0",
            "X=0.000 Y=0.000 Z=-100.000",
        ),
        (capsule.to_vec(), "120.0", "X=0.000 Y=0.000 Z=-120.000"),
        (with_head, "120.0", "X=0.000 Y=0.000 Z=-83.250"),
    ] {
        let new = convert_bot(bot);
        let expected = [
            ("MainBBHeight", height),
            ("SpawnOffsetMin", offset),
            ("SpawnOffsetMax", offset),
        ];
        new.assert_profile("Character", "A", &expected);
    }
    let new = convert(&[], &[("Me.char", Vec::new())]);
    let expected = [
        ("SpawnOffsetMin", "X=0.000 Y=0.000 Z=-170.000"),
        ("SpawnOffsetMax", "X=0.000 Y=0.000 Z=-170.000"),
    ];
    new.assert_profile("Character", "Me", &expected);
}

/// A hit that kills fills the magazine again, whether a hit or a kill does that in the source. It
/// may also put back some bullets. Only for bots that survive a hit something is lost.
#[test]
fn refills_are_converted() {
    let [hit, kill] = ["RefillAmmoOnHit?", "RefillAmmoOnKill?"].map(|key| (key, flag(true)));
    let two = ("RefillAmmoOnKillAmount", Value::Int(2));
    for (refills, health, shots, reason) in [
        (vec![], 5.0, "0", ""),
        (vec![hit.clone()], 5.0, "3", ""),
        (vec![hit.clone()], 6.0, "3", "only a hit that kills"),
        (vec![kill.clone()], 6.0, "3", ""),
        (vec![two.clone()], 6.0, "2", ""),
        (vec![two, kill.clone()], 6.0, "3", ""),
        (vec![hit, kill], 5.0, "3", ""),
    ] {
        let weapon = vec![
            ("InfiniteAmmo?", flag(false)),
            ("AmmoCount", number(3.0)),
            ("BodyDamage", number(5.0)),
            ("HeadDamage", number(10.0)),
        ];
        let files = [
            ("LG.weap", change(weapon, &refills)),
            ("A.bot", vec![("Health", number(health))]),
        ];
        let new = convert(&[], &files);
        new.assert_profile("Weapon", "LG", &[("AmmoReloadedOnKill", shots)]);
        let outcome = if reason.is_empty() {
            Outcome::Converted
        } else {
            Outcome::Approximated
        };
        new.assert_source("LG.weap", outcome, reason);
    }
}

/// A hit and a kill each have their own setting for the magazine here.
#[test]
fn refills_stay_apart() {
    let keys = ["RefillAmmoOnHit?", "RefillAmmoOnKill?"];
    for refills in [[true, false], [false, true], [true, true], [false, false]] {
        let mut weapon = vec![("InfiniteAmmo?", flag(false)), ("AmmoCount", number(3.0))];
        weapon.extend(keys.into_iter().zip(refills.map(flag)));
        let files = [("LG.weap", weapon)];
        let found = keys.map(|key| convert_to_itself(&files, &WEAPON, key));
        assert_eq!(found, refills.map(flag));
    }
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

/// A hit stops the gain of health for as long as in Aimbeast, with the step of KovaaKs after it.
#[test]
fn hits_stop_the_gain_of_health() {
    let gains = vec![
        ("EnableHealthRegen?", flag(true)),
        ("HealthRegenAmount", number(5.0)),
        ("HealthRegenInterval", number(0.5)),
    ];
    for (records, delay) in [(gains, "0.2"), (Vec::new(), "0.0")] {
        let expected = [("HealthRegenDelay", delay)];
        convert_bot(records).assert_profile("Character", "A", &expected);
    }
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

/// A human body becomes a cylinder that looks as wide, with a head.
#[test]
fn human_bodies_have_a_head() {
    let human = vec![
        ("BotType", text("HUMAN")),
        ("HumanBodyScaleMin", number(2.0)),
    ];
    let bot = convert(&[("OnlyHeadshot?", flag(true))], &[("A.bot", human)]);
    let expected = [
        ("MainBBType", "Cylindrical"),
        ("MainBBRadius", "46.0"),
        ("MainBBHeight", "324.0"),
        ("MainBBHasHead", "true"),
        ("MainBBHeadRadius", "28.8"),
        ("MainBBHeadOffset", "-12.8"),
        ("HeadshotOnly", "true"),
    ];
    bot.assert_profile("Character", "A", &expected);
    bot.assert_source("A.bot", Outcome::Approximated, "with a ball as its head");
}

/// Headshots get their points by their damage. If the damage does not fit, it changes for bots that die from
/// any headshot, and otherwise the points are lost. Nothing is lost if no bot has a head.
#[test]
fn headshots_get_their_points() {
    let convert_hits = |[body, head]: [f32; 2], [hurt, more]: [f32; 2], health, hides| {
        let points = [
            ("ScorePerBodyHit", number(body)),
            ("ScorePerHeadshot", number(head)),
        ];
        let bot = vec![
            ("BotType", text("CAPSULE")),
            ("CapsuleHideHead?", flag(hides)),
            ("Health", number(health)),
        ];
        let weapon = vec![("BodyDamage", number(hurt)), ("HeadDamage", number(more))];
        convert(&points, &[("A.bot", bot), ("LG.weap", weapon)])
    };
    let cases = [
        (
            [5.0, 10.0],
            [5.0, 10.0],
            100.0,
            false,
            ["0.0", "1.0", "2.0"],
        ),
        (
            [2.0, 3.0],
            [10.0, 20.0],
            100.0,
            false,
            ["1.0", "0.1", "2.0"],
        ),
        (
            [1.0, 3.0],
            [50.0, 50.0],
            50.0,
            false,
            ["0.0", "0.02", "3.0"],
        ),
        ([1.0, 0.0], [5.0, 10.0], 100.0, true, ["1.0", "0.0", "2.0"]),
    ];
    let reason = "headshots count as body hits";
    for (points, damage, health, hides, [per_hit, per_damage, factor]) in cases {
        let new = convert_hits(points, damage, health, hides);
        new.assert_top("ScorePerHit", per_hit);
        new.assert_top("ScorePerDamage", per_damage);
        new.assert_profile("Weapon", "LG", &[("HeadshotMultiplier", factor)]);
        assert!(!new.report.to_string().contains(reason), "{points:?}");
    }
    let new = convert_hits([1.0, 3.0], [5.0, 10.0], 100.0, false);
    new.assert_top("ScorePerHit", "1.0");
    new.assert_top("ScorePerDamage", "0.0");
    new.assert_source("ScorePerHeadshot=3", Outcome::Approximated, reason);
}

/// Movement profiles keep their times, also if the bot finishes its way first.
#[test]
fn movement_profiles_are_converted() {
    let fast = change(
        strafes([0.2, 0.4], [0.2, 0.4]),
        &[
            ("ForwardWeight", number(1.0)),
            ("BackWeight", number(1.0)),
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
        ("MaxTargetDistance", "100000.0"),
        ("InitialLeftRightStrafeResetBehavior", "EverySpawn"),
        ("InitialForwardBackStrafeResetBehavior", "EverySpawn"),
        ("InitialRightMovementState", "Random"),
        ("InitialForwardMovementState", "Random"),
    ];
    new.assert_profile("Dodge", "Slow", &expected);
    let turns = "always turns around when its movement profile changes in Aimbeast";
    new.assert_source("A.bot", Outcome::Approximated, turns);
    new.assert_source("Slow.lmp", Outcome::Converted, "");
    let expected = [("ToggleForwardBack", "true"), ("MaxFBTimeChange", "0.5")];
    new.assert_profile("Dodge", "Fast", &expected);
    new.assert_source("Fast.lmp", Outcome::Approximated, "directions alternate");
    let expected = [
        ("DodgeProfileMinChangeTime", "0.1"),
        ("DodgeProfileMaxChangeTime", "2.0"),
    ];
    let new = convert_swaps(true);
    new.assert_profile("Bot", "A", &expected);
    let expected = [("InitialLeftRightStrafeResetBehavior", "InitialSpawn")];
    new.assert_profile("Dodge", "Slow", &expected);
}

/// Weights only give the first direction of a bot that takes both in turns. It takes it in each life.
#[test]
fn first_directions_are_converted() {
    let weights = |left, right| [("LeftWeight", number(left)), ("RightWeight", number(right))];
    let turns = |is_on| [("AvoidRepeatingDodgeDirections", flag(is_on))];
    for (weights, in_turns, first, reset, back) in [
        (weights(1.0, 1.0), true, "Random", "InitialSpawn", "1.0"),
        (weights(1.0, 0.0), true, "Left", "EverySpawn", "1.0"),
        (weights(0.0, 1.0), true, "Right", "EverySpawn", "1.0"),
        (weights(1.0, 0.0), false, "Random", "InitialSpawn", "0.0"),
    ] {
        let strafes = change(strafes([0.4, 0.8], [0.4, 0.8]), &weights);
        let files = [
            ("A.bot", moving(&["Slow"])),
            ("Slow.lmp", change(strafes, &turns(in_turns))),
        ];
        let expected = [
            ("ToggleLeftRight", "true"),
            ("InitialRightMovementState", first),
            ("InitialLeftRightStrafeResetBehavior", reset),
            ("RightStrafeTimeMult", back),
        ];
        convert(&[], &files).assert_profile("Dodge", "Slow", &expected);
    }
}

/// A bot that takes the opposite direction at each change of its movement profile takes both in turns, if
/// that comes at least once in each direction (docs/porting-followup.md, C-077).
#[test]
fn directions_change_with_the_profile() {
    let random = "chooses the next direction at random";
    for (is_opposite, finishes, swap, is_random) in [
        (true, true, 0.1, false),
        (true, true, 0.4, false),
        (true, true, 0.5, true),
        (true, false, 0.1, true),
        (false, true, 0.1, true),
    ] {
        let swaps = [
            ("SwapProfileTimeMin", number(0.1)),
            ("SwapProfileTimeMax", number(swap)),
            ("FinishDodgeBeforeSwap?", flag(finishes)),
            ("ChooseOppositeDirectionOnSwapLR?", flag(is_opposite)),
        ];
        let repeats = [
            ("AvoidRepeatingDodgeDirections", flag(false)),
            ("RightWeight", number(if is_random { 1.0 } else { 0.0 })),
        ];
        let way = change(strafes([0.4, 0.8], [0.4, 0.8]), &repeats);
        let files = [
            ("A.bot", change(moving(&["Slow", "Fast"]), &swaps)),
            ("Slow.lmp", way.clone()),
            ("Fast.lmp", way),
        ];
        let new = convert(&[], &files);
        new.assert_profile("Dodge", "Slow", &[("RightStrafeTimeMult", "1.0")]);
        let found = entries(&new.report, "Slow.lmp");
        assert_eq!(found[0].1.contains(random), is_random, "{}", new.report);
    }
}

/// A bot that flies up and down in turns does so with a weight of 0 for one direction, too. One that chooses each
/// time does it at random (docs/porting-followup.md, C-077).
#[test]
fn flights_in_turns_are_told_from_random_ones() {
    let random = "between up and down at random";
    for (in_turns, down, is_random) in [(true, 1.0, false), (true, 0.0, false), (false, 1.0, true)]
    {
        let flight = [
            ("Fly System", text("V2 (LMP)")),
            ("FlyAvoidRepeatingDodgeDirections", flag(in_turns)),
            ("FlyDownWeight", number(down)),
            ("FlyUpMinTime", number(0.5)),
            ("FlyDownMinTime", number(0.5)),
        ];
        let new = convert_bot(change(moving(&["Slow"]), &flight));
        let expected = [
            ("AlterateJumpCrouchInput", "true"),
            ("ToggleUpDownMinTime", "0.5"),
            ("ToggleUpDownMaxTime", "1.0"),
        ];
        new.assert_profile("Dodge", "Slow", &expected);
        let report = new.report.to_string();
        assert_eq!(report.contains(random), is_random, "{report}");
    }
}

/// A bot that always flies up or down first still does so in a new scenario of the same game.
#[test]
fn first_flights_stay_the_same() {
    for (up, down) in [(1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        let flight = [
            ("Fly System", text("V2 (LMP)")),
            ("FlyAvoidRepeatingDodgeDirections", flag(true)),
            ("FlyUpWeight", number(up)),
            ("FlyDownWeight", number(down)),
        ];
        let bot = change(moving(&["Slow"]), &flight);
        let files = [("A.bot", bot), ("Slow.lmp", Vec::new())];
        for (key, expected) in [("FlyUpWeight", up), ("FlyDownWeight", down)] {
            let found = convert_to_itself(&files, &BOT, key);
            assert_eq!(found, number(expected), "{key} of {up} and {down}");
        }
    }
}

/// A bot that only flies up and down waits for a hit if its flight does.
#[test]
fn waiting_flights_are_converted() {
    let flights = [
        ["ON SPAWN", "SPEED UP/DOWN (FLY)"],
        ["ON HIT", "SPEED UP/DOWN (FLY)"],
    ];
    let events = jump_events(&[(flights[0], 1.0, 0.0), (flights[1], 1.0, 1.0)]);
    for (speed, waits) in [(0.0, "true"), (500.0, "false")] {
        let flight = [
            ("Fly System", text("V2 (LMP)")),
            ("FlyAvoidRepeatingDodgeDirections", flag(true)),
            ("MovementSpeed", number(speed)),
        ];
        let bot = change(change(moving(&["Slow"]), &events), &flight);
        let new = convert(&[], &[("A.bot", bot), ("Slow.lmp", Vec::new())]);
        new.assert_profile("Bot", "A", &[("StandStillUntilHurt", waits)]);
    }
}

/// A movement profile with its own time keeps it, and is no loss, also if the bot finishes its way first.
#[test]
fn own_times_of_movement_profiles_are_converted() {
    for finishes in [false, true] {
        let changes = [
            ("SwapProfileTimeMin", number(0.1)),
            ("SwapProfileTimeMax", number(2.0)),
            ("MovementProfile01OverrideSwapTime", flag(true)),
            ("MovementProfile01SwapTimeMin", number(0.1)),
            ("MovementProfile01SwapTimeMax", number(0.8)),
            ("FinishDodgeBeforeSwap?", flag(finishes)),
        ];
        let files = [
            ("Slow.lmp", strafes([0.4, 1.2], [0.1, 0.3])),
            ("Fast.lmp", strafes([0.2, 0.4], [0.2, 0.4])),
            ("A.bot", change(moving(&["Slow", "Fast"]), &changes)),
        ];
        let new = convert(&[], &files);
        let keys = ["MinProfileChangeTime", "MaxProfileChangeTime"];
        assert_eq!(
            keys.map(|key| new.get("Dodge", "Slow", key)),
            ["0.1", "0.8"]
        );
        assert_eq!(keys.map(|key| new.get("Dodge", "Fast", key)), ["0.0"; 2]);
        let keys = ["DodgeProfileMinChangeTime", "DodgeProfileMaxChangeTime"];
        assert_eq!(keys.map(|key| new.get("Bot", "A", key)), ["0.1", "2.0"]);
        let found = entries(&new.report, "A.bot").remove(0).1;
        assert!(!found.contains("equally long"), "{found}");
    }
}

/// The mean of how far a bot moves ahead and back for each part sideways counts every movement
/// profile by its time: here, the way ahead lasts twice as long as the way back.
#[test]
fn diagonals_count_by_their_time() {
    let ahead = [
        ("ForwardMaxTime", number(0.5)),
        ("ForwardWeight", number(1.0)),
    ];
    let back = [("BackMaxTime", number(0.5)), ("BackWeight", number(1.0))];
    let changes = [
        ("ForwardAngleMultiplier", number(0.75)),
        ("BackAngleMultiplier", number(0.0)),
        ("SwapProfileTimeMin", number(1.0)),
        ("SwapProfileTimeMax", number(1.0)),
        ("MovementProfile01OverrideSwapTime", flag(true)),
        ("MovementProfile01SwapTimeMin", number(2.0)),
        ("MovementProfile01SwapTimeMax", number(2.0)),
    ];
    let times = strafes([0.4, 0.8], [0.4, 0.8]);
    let files = [
        ("Ahead.lmp", change(times.clone(), &ahead)),
        ("Back.lmp", change(times, &back)),
        ("A.bot", change(moving(&["Ahead", "Back"]), &changes)),
    ];
    let new = convert(&[], &files);
    new.assert_profile("Character", "A", &[("ForwardSpeedBias", "0.461538")]);
}

/// Converts a bot that keeps a distance of 4 to 7 metres, after changing its
/// records and those of its movement profile.
fn convert_keeper(changes: &[Named], pattern: &[Named]) -> New {
    convert(&[], &keeper(changes, pattern))
}

/// Returns the files of that bot.
fn keeper(changes: &[Named], pattern: &[Named]) -> [File<'static>; 2] {
    let keeps = [
        ("KeepDistanceFromPlayer?", flag(true)),
        ("DistanceFromPlayerMin", number(400.0)),
        ("DistanceFromPlayerMax", number(700.0)),
        ("DisableWallDetection?", flag(false)),
    ];
    let bot = change(change(moving(&["Slow"]), &keeps), changes);
    let times = change(
        strafes([0.4, 0.8], [0.4, 0.8]),
        &[("AvoidRepeatingDodgeDirections", flag(false))],
    );
    [("A.bot", bot), ("Slow.lmp", change(times, pattern))]
}

/// A bot that left its distance crosses all 300 cm of it before it turns around,
/// at the speed that is left while it also moves sideways.
#[test]
fn distances_are_crossed() {
    let no_sides = [
        ("LeftWeight", number(0.0)),
        ("RightWeight", number(0.0)),
        ("ForcedLR?", flag(false)),
    ];
    let angles = [
        ("ForwardAngleMultiplier", number(0.75)),
        ("BackAngleMultiplier", number(0.0)),
    ];
    let old = [angles[0].clone(), ("GameVersion", number(1.5))];
    for (changes, pattern, time, back) in [
        (&[][..], &no_sides[..], "0.6", "1.0"),
        (&angles, &[], "1.0", "0.0"),
        (&old, &[], "1.0", "1.0"),
    ] {
        let new = convert_keeper(changes, pattern);
        let expected = [
            ("MinTargetDistance", "400.0"),
            ("MaxTargetDistance", "700.0"),
            ("ToggleForwardBack", "true"),
            ("MinFBTimeChange", time),
            ("MaxFBTimeChange", time),
            ("ForwardTimeMult", "1.0"),
            ("BackTimeMult", back),
        ];
        new.assert_profile("Dodge", "Slow", &expected);
        let reason = "it gets the time of the way between them";
        new.assert_source("Slow.lmp", Outcome::Approximated, reason);
    }
}

/// With enough time, a bot that crosses its distance gets longer times than the way takes at its full speed, because it
/// has to gain that first. Its ends stay close to those of its distance.
#[test]
fn distances_are_searched() {
    let body = [
        ("MovementAcceleration", number(2000.0)),
        ("GroundFriction", number(4.0)),
        ("BrakingFriction", number(2.0)),
        ("GravityScale", number(1.0)),
    ];
    let files = keeper(&body, &[]);
    let find = |name: &FileName| find_file(&files, name);
    let (document, report) = convert_by(&[], &find, Effort::Usual.into());
    let new = New { document, report };
    let get = |key| -> f64 {
        new.get("Dodge", "Slow", key)
            .parse()
            .expect("it is a number")
    };
    let longest = get("MaxFBTimeChange") * get("ForwardTimeMult").max(get("BackTimeMult"));
    assert!(longest > 0.9, "{longest}");
    for (key, end) in [("MinTargetDistance", 400.0), ("MaxTargetDistance", 700.0)] {
        assert!((get(key) - end).abs() < 90.0, "{key}: {}", get(key));
    }
    new.assert_source(
        "Slow.lmp",
        Outcome::Approximated,
        "it has other ends and times",
    );
}

/// A bot moves as much ahead and back for each part sideways as in Aimbeast. If both
/// differ and it does both, it gets the mean by their times. Nothing of a way ahead is
/// left as 0.01, because 0 would mean 1.
#[test]
fn diagonals_are_converted() {
    let mean = "one number for ahead and back";
    for (ahead, back, version, times, bias, reason) in [
        (0.5, 0.5, 1.8, [0.5, 0.5], "0.5", ""),
        (0.75, 0.0, 1.8, [0.5, 0.5], "0.333333", mean),
        (0.75, 0.0, 1.8, [0.5, 0.25], "0.461538", mean),
        (0.75, 0.25, 1.5, [0.5, 0.5], "0.75", ""),
        (0.75, 0.25, 1.8, [0.5, 0.0], "0.75", ""),
        (0.75, 0.25, 1.8, [0.0, 0.5], "0.25", ""),
        (0.0, 0.25, 1.8, [0.5, 0.0], "0.01", ""),
    ] {
        let angles = [
            ("ForwardAngleMultiplier", number(ahead)),
            ("BackAngleMultiplier", number(back)),
            ("GameVersion", number(version)),
        ];
        let weights = times.map(|time| number(f32::from(time > 0.0)));
        let takes_both = times.iter().all(|time| *time > 0.0);
        let pattern = [
            ("ForwardWeight", weights[0].clone()),
            ("BackWeight", weights[1].clone()),
            ("ForwardMinTime", number(times[0])),
            ("ForwardMaxTime", number(times[0])),
            ("BackMinTime", number(times[1])),
            ("BackMaxTime", number(times[1])),
            ("ForcedFB?", flag(takes_both)),
        ];
        let files = [
            ("A.bot", change(moving(&["Slow"]), &angles)),
            (
                "Slow.lmp",
                change(strafes([0.4, 0.8], [0.4, 0.8]), &pattern),
            ),
        ];
        let new = convert(&[], &files);
        let expected = [
            ("ForwardSpeedBias", bias),
            ("StrafeSpeedMult", "1.0"),
            ("BackSpeedMult", "1.0"),
            ("MaxSpeed", "500.0"),
        ];
        new.assert_profile("Character", "A", &expected);
        new.assert_source("Slow.lmp", Outcome::Converted, "");
        let outcome = if reason.is_empty() {
            Outcome::Converted
        } else {
            Outcome::Approximated
        };
        new.assert_source("A.bot", outcome, reason);
    }
}

/// The next direction is only sure if the bot always takes one and never the last one again. The
/// game has the switch for that off if an old file lacks it.
#[test]
fn random_directions_are_reported() {
    for (forced, avoids, is_sure) in [
        (true, Some(true), true),
        (true, Some(false), false),
        (true, None, false),
        (false, Some(true), false),
        (false, Some(false), false),
    ] {
        let mut pattern = change(
            strafes([0.4, 0.8], [0.4, 0.8]),
            &[("ForcedLR?", flag(forced))],
        );
        pattern.retain(|(name, _)| *name != "AvoidRepeatingDodgeDirections");
        pattern.push((
            "AvoidRepeatingDodgeDirections",
            avoids.map_or(LACKING, flag),
        ));
        let files = [("A.bot", moving(&["Slow"])), ("Slow.lmp", pattern)];
        let new = convert(&[], &files);
        if is_sure {
            new.assert_source("Slow.lmp", Outcome::Converted, "");
        } else {
            new.assert_source("Slow.lmp", Outcome::Approximated, "at random");
        }
    }
}

/// The game rounds the bullets of a magazine. From version 2.1 on, each reload takes another time
/// between two limits.
#[test]
fn magazines_and_reloads_are_read() {
    let reason = "another time to reload each time";
    for (version, longest, time, caveat) in [
        (2.0, 2.5, "1.5", ""),
        (2.1, 2.5, "2.0", reason),
        (2.1, 1.5, "1.5", ""),
    ] {
        let weapon = vec![
            ("InfiniteAmmo?", flag(false)),
            ("AmmoCount", number(5.6)),
            ("ReloadTime", number(1.5)),
            ("ReloadTimeMax", number(longest)),
            ("GameVersion", number(version)),
            ("EnableRecoil?", flag(true)),
        ];
        let new = convert(&[], &[("LG.weap", weapon)]);
        let expected = [("MagazineMax", "6"), ("ReloadTimeFromEmpty", time)];
        new.assert_profile("Weapon", "LG", &expected);
        let outcome = if caveat.is_empty() {
            Outcome::Converted
        } else {
            Outcome::Approximated
        };
        new.assert_source("LG.weap", outcome, caveat);
    }
}

/// A bot with a single distance never crosses it, and one that stops at once
/// when it is back stays there. Without a search for walls, the game does not
/// look at the distance.
#[test]
fn distances_are_kept() {
    let single = [("DistanceFromPlayerMin", number(700.0))];
    let stops = [("AvoidRepeatingDodgeDirections", flag(true))];
    let blind = [("DisableWallDetection?", flag(true))];
    let random = (Outcome::Approximated, "at random");
    for (changes, pattern, min, max, (outcome, reason)) in [
        (&single[..], &[][..], "700.0", "700.0", random),
        (&[], &stops, "400.0", "700.0", (Outcome::Converted, "")),
        (&blind, &[], "0.0", "100000.0", random),
    ] {
        let new = convert_keeper(changes, pattern);
        let expected = [
            ("MinTargetDistance", min),
            ("MaxTargetDistance", max),
            ("ToggleForwardBack", "false"),
        ];
        new.assert_profile("Dodge", "Slow", &expected);
        new.assert_source("Slow.lmp", outcome, reason);
    }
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

/// A bot that stops before it turns around does so in KovaaKs, too. One that only does it by a
/// chance stops for less time instead. A cooldown is no pause.
#[test]
fn pauses_are_converted() {
    let cooldown = [
        ("EnableMovement/FlyDodgeCooldown", flag(true)),
        ("Movement/FlyDodgeCooldownMin", number(0.5)),
        ("Movement/FlyDodgeCooldownMax", number(0.5)),
    ];
    let mut joins = cooldown.to_vec();
    joins.push(("EnableJoinDirectionsBelowCooldown", flag(true)));
    let ahead = [
        ("ForwardWeight", 1.0),
        ("BackWeight", 1.0),
        ("ForwardMaxTime", 1.0),
        ("BackMaxTime", 1.0),
    ];
    let ahead = ahead.map(|(key, time)| (key, number(time)));
    let stops = |chance: f32| {
        vec![
            ("LR Swap Pause Chance", number(chance)),
            ("LR Swap Pause Time", number(0.25)),
            ("LR Swap Pause Time Max", number(0.5)),
        ]
    };
    for (bot, profile, pause, reason) in [
        (&[][..], stops(1.0), ["0.25", "0.5"], ""),
        (&[], stops(0.0), ["0.0", "0.0"], ""),
        (
            &[],
            stops(0.5),
            ["0.125", "0.25"],
            "only stops at some changes",
        ),
        (&cooldown, Vec::new(), ["0.0", "0.0"], ""),
        (
            &cooldown,
            ahead.to_vec(),
            ["0.0", "0.0"],
            "a bit later if it has just changed another one",
        ),
        (
            &joins,
            ahead.to_vec(),
            ["0.0", "0.0"],
            "at once with another one",
        ),
    ] {
        let bot = change(moving(&["Slow"]), bot);
        let profile = change(strafes([0.5, 1.0], [0.5, 1.0]), &profile);
        let new = convert(&[], &[("A.bot", bot), ("Slow.lmp", profile)]);
        let keys = ["StrafeSwapMinPause", "StrafeSwapMaxPause"];
        let expected = [(keys[0], pause[0]), (keys[1], pause[1])];
        new.assert_profile("Dodge", "Slow", &expected);
        let found = entries(&new.report, "Slow.lmp");
        assert!(found[0].1.contains(reason), "{}", new.report);
        assert_eq!(found[0].1.is_empty(), reason.is_empty(), "{}", new.report);
    }
}

/// Converts a bot that repeats recorded movement, after changing its records. The conversion may use recordings or
/// not.
fn convert_tape(changes: &[Named], uses_recordings: bool) -> New {
    let actions = ["Left", "Left", "Idle", "Right", "Left", "Right", "End"];
    let actions = actions.map(|action| action.into()).to_vec();
    let bot = change(moving(&["Tape"]), &[("MovementProfilesType", text("TDS"))]);
    let bot = change(bot, changes);
    let starts = vec![0.0, 0.5, 1.0, 1.5, 2.0, 3.0, 3.5, f32::INFINITY];
    let tape = vec![
        ("A_Idle_Actions", Value::Strs(actions)),
        ("A_Idle_Times", Value::Floats(starts)),
    ];
    let files = [("A.bot", bot), ("Tape.tds", tape)];
    let options = Options {
        effort: Effort::Quick,
        choices: Choices::default().with(Choice::Recordings, uses_recordings),
    };
    let (document, report) = convert_by(&[], &|name| find_file(&files, name), options);
    New { document, report }
}

/// If recordings are wanted, each place of a recorded movement becomes a profile with one that lasts as long.
#[test]
fn recorded_movement_is_repeated() {
    let new = convert_tape(&[], true);
    let expected = [
        ("PlaybackProfile", "Tape 001"),
        ("PlaybackOptions.OverrideMovement", "true"),
        ("PlaybackOptions.OverrideRotation", "false"),
        ("ToggleLeftRight", "false"),
        ("MinProfileChangeTime", "3.5"),
        ("MaxProfileChangeTime", "3.5"),
    ];
    new.assert_profile("Dodge", "Tape 001", &expected);
    assert_eq!(new.get("Bot", "A", "DodgeProfileNames"), "Tape 001");
    let mut entries = new.report.entries.iter();
    let is_random = |reason: &&str| reason.contains("random");
    assert!(!entries.any(|entry| entry.reasons.iter().any(|it| is_random(&&**it))));
}

/// Without the option for recordings, recorded movement becomes random, and the report names the option.
#[test]
fn recorded_movement_is_random_at_first() {
    let new = convert_tape(&[], false);
    let expected = [
        ("PlaybackProfile", ""),
        ("ToggleLeftRight", "true"),
        ("MinLRTimeChange", "1.0"),
        ("RightStrafeTimeMult", "0.5"),
    ];
    new.assert_profile("Dodge", "Tape", &expected);
    let reason = "The option for recordings brings it closer";
    new.assert_source("Tape.tds", Outcome::Approximated, reason);
}

/// A bot without any speed never moves, so its recorded movement is no loss, and no recording helps.
#[test]
fn recorded_movement_needs_speed() {
    for uses_recordings in [false, true] {
        let new = convert_tape(&[("MovementSpeed", number(0.0))], uses_recordings);
        new.assert_profile("Dodge", "Tape", &[("PlaybackProfile", "")]);
        let mut entries = new.report.entries.iter();
        let is_named = |reason: &&'static str| reason.contains("recorded movement");
        assert!(!entries.any(|entry| entry.reasons.iter().any(|it| is_named(&&**it))));
    }
}

/// A recorded movement of a bot that keeps a distance gets the times between its changes, of which one that
/// never ends does not count. It moves from one end of its distance to the other, although its recording never leads ahead or
/// back. The option for recordings changes nothing.
#[test]
fn recorded_movement_with_a_distance_becomes_random() {
    let changes = [
        ("KeepDistanceFromPlayer?", flag(true)),
        ("DistanceFromPlayerMin", number(400.0)),
        ("DistanceFromPlayerMax", number(700.0)),
        ("DisableWallDetection?", flag(false)),
    ];
    let new = convert_tape(&changes, true);
    let expected = [
        ("PlaybackProfile", ""),
        ("ToggleForwardBack", "true"),
        ("MinFBTimeChange", "0.848528"),
        ("MinTargetDistance", "400.0"),
        ("MinLRTimeChange", "1.0"),
        ("MaxLRTimeChange", "1.0"),
        ("LeftStrafeTimeMult", "1.0"),
        ("RightStrafeTimeMult", "0.5"),
        ("StrafeSwapMaxPause", "0.25"),
    ];
    new.assert_profile("Dodge", "Tape", &expected);
    new.assert_source("Tape.tds", Outcome::Approximated, "similar times");
}

/// Converts a bot with a jetpack: its times until it starts and until it stops, and the
/// chance of each.
fn convert_jetpack([interval, duration]: [[f32; 2]; 2], [starts, stops]: [f32; 2]) -> New {
    let records = [
        ("BotType", text("BOX")),
        ("Fly System", text("JETPACK")),
        ("GravityScale", number(1.0)),
        ("AirControl", number(0.5)),
        ("ForceMaxAirAcceleration?", flag(true)),
        ("JetpackTimeToFullForce", number(0.0)),
        ("JetpackActivationIntervalMin", number(interval[0])),
        ("JetpackActivationIntervalMax", number(interval[1])),
        ("JetpackForceDurationMin", number(duration[0])),
        ("JetpackForceDurationMax", number(duration[1])),
        ("JetpackActivationChance", number(starts)),
        ("JetpackDeactivationChance", number(stops)),
    ];
    convert_bot(change(moving(&["Slow"]), &records))
}

/// A jetpack that always starts and always stops after its times has a key that is held in
/// turns with another one. The time that it is off for longer is the pause before and after
/// that one.
#[test]
fn jetpacks_in_turns_are_converted() {
    let [short, long] = [[0.25, 0.5], [0.5, 1.0]];
    for (times, [least, most], [shortest, longest]) in [
        ([long, long], ["0.5", "1.0"], ["0.0", "0.0"]),
        ([long, short], ["0.25", "0.5"], ["0.125", "0.25"]),
    ] {
        let new = convert_jetpack(times, [1.0, 1.0]);
        new.assert_profile("Character", "A", &[("HasJetpack", "true")]);
        let expected = [
            ("AlterateJumpCrouchInput", "true"),
            ("ToggleUpDownMinTime", least),
            ("ToggleUpDownMaxTime", most),
            ("UpDownSwapPauseMinTime", shortest),
            ("UpDownSwapPauseMaxTime", longest),
        ];
        new.assert_profile("Dodge", "Slow", &expected);
        new.assert_source("A.bot", Outcome::Converted, "");
    }
}

/// A jetpack that starts by some chance after an interval, and stops by another one
/// after a time, is as long on and off on average. It is the same if both times
/// and the chances fit together.
#[test]
fn jetpacks_are_converted() {
    let [short, long] = [[0.2, 0.4], [0.4, 0.8]];
    let reason = "as long as in Aimbeast on average";
    for (times, chances, [least, most, chance], result) in [
        ([short, short], [0.75, 0.25], ["0.2", "0.4", "0.75"], Ok(())),
        (
            [short, long],
            [0.75, 0.5],
            ["0.2", "0.4", "0.75"],
            Err(reason),
        ),
        (
            [short, long],
            [1.0, 1.0],
            ["0.133333", "0.266667", "0.666667"],
            Err(reason),
        ),
        ([long, long], [1.0, 0.0], ["0.4", "0.8", "1.0"], Ok(())),
    ] {
        let new = convert_jetpack(times, chances);
        let expected = [
            ("HasJetpack", "true"),
            ("JetpackThrust", "4000.0"),
            ("JetpackMaxZVelocity", "500.0"),
            ("JetpackAirControlWithThrust", "0.5"),
            ("Gravity", "1.6875"),
        ];
        new.assert_profile("Character", "A", &expected);
        let expected = [
            ("JumpFrequency", chance),
            ("MinJumpTime", least),
            ("MaxJumpTime", most),
        ];
        new.assert_profile("Dodge", "Slow", &expected);
        let (outcome, reason) = match result {
            Ok(()) => (Outcome::Converted, ""),
            Err(reason) => (Outcome::Approximated, reason),
        };
        new.assert_source("A.bot", outcome, reason);
    }
}

/// Converts a bot that jumps, with changes to itself and to its movement profile.
fn convert_jumper(bot: &[Named], pattern: &[Named]) -> New {
    let jumper = [
        ("BotType", text("BOX")),
        ("GravityScale", number(1.0)),
        ("JumpVelocity", number(230.0)),
    ];
    let bot = change(change(moving(&["Slow"]), &jumper), bot);
    let jumps = vec![
        ("CanJump?", flag(true)),
        ("AvoidRepeatingDodgeDirections", flag(true)),
        ("LeftWeight", number(0.0)),
        ("RightWeight", number(0.0)),
        ("ForwardWeight", number(0.0)),
        ("BackWeight", number(0.0)),
    ];
    convert(&[], &[("A.bot", bot), ("Slow.lmp", change(jumps, pattern))])
}

/// Records with the weights of the directions of a blink.
const BLINK_WAYS: [&str; 8] = [
    "BlinkForwardWeight",
    "BlinkBackWeight",
    "BlinkLeftWeight",
    "BlinkRightWeight",
    "BlinkLeftForwardWeight",
    "BlinkLeftBackWeight",
    "BlinkRightForwardWeight",
    "BlinkRightBackWeight",
];

/// Returns the records of the event with a number, which makes a bot jump.
fn jump_event(number: usize, names: [&'static str; 2], chance: f32, power: f32) -> Vec<Named> {
    const KEYS: [[&str; 6]; 2] = [
        [
            "EventTrigger_1",
            "EventTriggered_1",
            "EventIsRandomized_1?",
            "EventChance_1",
            "EventPowerMin_1",
            "EventPowerMax_1",
        ],
        [
            "EventTrigger_2",
            "EventTriggered_2",
            "EventIsRandomized_2?",
            "EventChance_2",
            "EventPowerMin_2",
            "EventPowerMax_2",
        ],
    ];
    let [trigger, effect, random, own_chance, least, most] = KEYS[number - 1];
    vec![
        (trigger, text(names[0])),
        (effect, text(names[1])),
        (random, flag(false)),
        (own_chance, Value::Float(chance)),
        (least, Value::Float(power)),
        (most, Value::Float(power)),
    ]
}

/// Returns the records of all events of a bot.
fn jump_events(events: &[([&'static str; 2], f32, f32)]) -> Vec<Named> {
    let count = events.len() as f32;
    let mut records = vec![
        ("EnableEvents?", flag(true)),
        ("EventsCount", number(count)),
    ];
    for (index, (names, chance, power)) in events.iter().enumerate() {
        records.extend(jump_event(index + 1, *names, *chance, *power));
    }
    records
}

/// A bot that appears and then jumps.
const ON_SPAWN: [&str; 2] = ["ON SPAWN", "JUMP (IN AIR)"];

/// A bot that gets another speed for each jump off the ground.
const ON_JUMP: [&str; 2] = ["ON JUMP", "JUMP"];

/// A bot with jumps in the air has one less than Aimbeast counts, because that counts the one from the ground too. A higher chance than a
/// key can have needs a bot that jumps at each landing while it holds its key. How often they jump is checked with the timers of both
/// games (`feel/jumps.rs`).
#[test]
fn jumps_are_converted() {
    for ([timer, chance], count, expected) in [
        ([3.0, 0.63], 1, ["0", "false"]),
        ([0.3, 0.48], 4, ["3", "false"]),
        ([0.5, 0.75], 1, ["0", "false"]),
        ([0.5, 0.8], 1, ["0", "true"]),
        ([0.5, 0.9], 3, ["2", "false"]),
        ([0.05, 1.0], 1, ["0", "true"]),
        ([0.05, 0.984_375], 1, ["0", "false"]),
    ] {
        let pattern = [
            ("JumpTimer", number(timer)),
            ("JumpChance", number(chance)),
            ("JumpMaxCount", Value::Int(count)),
        ];
        let new = convert_jumper(&[], &pattern);
        let found = new.get("Dodge", "Slow", "MinJumpTime");
        assert_eq!(new.get("Dodge", "Slow", "MaxJumpTime"), found);
        let mut body = vec![
            ("AirJumpCount", expected[0]),
            ("CanPogoJump", expected[1]),
            ("JumpVelocityMax", "230.0"),
            ("HasJetpack", "false"),
        ];
        if count > 1 {
            body.push(("AirJumpVelocity", "230.0"));
        }
        new.assert_profile("Character", "A", &body);
        new.assert_source("A.bot", Outcome::Converted, "");
        new.assert_source("Slow.lmp", Outcome::Converted, "");
    }
}

/// A bot that always jumps after its time holds its jump key in every second interval of half
/// that time. Only at the shortest time, one without jumps in the air never lets go of it.
#[test]
fn sure_jumps_are_converted() {
    for (timer, count, time) in [(0.5, 1, "0.25"), (0.5, 3, "0.25"), (0.05, 3, "0.025")] {
        let pattern = [
            ("JumpTimer", number(timer)),
            ("JumpChance", number(1.0)),
            ("JumpMaxCount", Value::Int(count)),
        ];
        let new = convert_jumper(&[], &pattern);
        let expected = [
            ("AlterateJumpCrouchInput", "true"),
            ("UpDownSwapPauseMinTime", "0.0"),
            ("UpDownSwapPauseMaxTime", "0.0"),
        ];
        new.assert_profile("Dodge", "Slow", &expected);
        assert_near(new.get("Dodge", "Slow", "ToggleUpDownMinTime"), time);
        assert_near(new.get("Dodge", "Slow", "ToggleUpDownMaxTime"), time);
        let air_jumps = (count - 1).to_string();
        let expected = [
            ("AirJumpCount", air_jumps.as_str()),
            ("CanPogoJump", "false"),
            ("CanCrouch", "false"),
        ];
        new.assert_profile("Character", "A", &expected);
        new.assert_source("A.bot", Outcome::Converted, "");
        new.assert_source("Slow.lmp", Outcome::Converted, "");
    }
}

/// A bot that always swaps its movement profile before its first try never jumps, because each swap starts the timer anew. One that jumps
/// at each try holds its key in turns.
#[test]
fn profiles_that_end_before_a_try_never_jump() {
    let convert_swapping = |timer, chance, in_order| {
        let bot = [
            ("GravityScale", number(1.0)),
            ("JumpVelocity", number(230.0)),
            ("CycleMovementProfiles?", flag(in_order)),
            ("SwapProfileTimeMin", number(1.0)),
            ("SwapProfileTimeMax", number(3.0)),
        ];
        let jumps = vec![
            ("CanJump?", flag(true)),
            ("JumpTimer", number(timer)),
            ("JumpChance", number(chance)),
        ];
        let bot = change(moving(&["Slow", "Fast"]), &bot);
        let files = [("A.bot", bot), ("Slow.lmp", jumps), ("Fast.lmp", vec![])];
        convert(&[], &files)
    };
    for in_order in [false, true] {
        let new = convert_swapping(4.0, 0.48, in_order);
        assert_numbers(&new, "Dodge", "Slow", &[("JumpFrequency", 0.0)]);
        let new = convert_swapping(1.0, 1.0, in_order);
        new.assert_profile("Dodge", "Slow", &[("AlterateJumpCrouchInput", "true")]);
    }
}

/// Asserts that two numbers are almost the same.
#[track_caller]
fn assert_near(found: &str, expected: &str) {
    let [one, other] = [found, expected].map(|it| it.parse::<f64>().expect("it is a number"));
    assert!((one - other).abs() < 1e-5, "{found} instead of {expected}");
}

/// One event stands for the speed of the jumps off the ground, and one for the first
/// decision of a bot. It also says which of two chances the bot has. Any other event is not
/// what a held key does.
#[test]
fn events_of_jumps_are_converted() {
    let pattern = |chance, count| {
        [
            ("JumpTimer", number(0.3)),
            ("JumpChance", number(chance)),
            ("JumpMaxCount", Value::Int(count)),
        ]
    };
    for (events, (chance, count), [own_chance, ground], lost) in [
        (
            vec![(ON_SPAWN, 0.2, 230.0), (ON_JUMP, 1.0, 300.0)],
            (0.48, 4),
            ["0.2", "300.0"],
            [false; 2],
        ),
        (
            vec![(ON_SPAWN, 0.8, 230.0), (ON_JUMP, 1.0, 300.0)],
            (0.48, 4),
            ["0.8", "300.0"],
            [false; 2],
        ),
        (
            vec![(ON_SPAWN, 1.0, 230.0)],
            (0.0, 1),
            ["1.0", "230.0"],
            [false; 2],
        ),
        (
            vec![(ON_SPAWN, 0.4, 230.0), (ON_JUMP, 0.5, 300.0)],
            (0.48, 4),
            ["0.2", "230.0"],
            [true; 2],
        ),
        (
            vec![(ON_SPAWN, 0.2, 500.0), (ON_JUMP, 1.0, -300.0)],
            (0.48, 4),
            ["0.2", "230.0"],
            [true; 2],
        ),
        (
            vec![(ON_SPAWN, 0.2, 230.0)],
            (0.48, 1),
            ["0.2", "230.0"],
            [true, false],
        ),
    ] {
        let new = convert_jumper(&jump_events(&events), &pattern(chance, count));
        assert_near(new.get("Dodge", "Slow", "JumpFrequency"), own_chance);
        new.assert_profile("Character", "A", &[("JumpVelocityMax", ground)]);
        let names = ["A.bot: ON SPAWN, JUMP (IN AIR)", "A.bot: ON JUMP, JUMP"];
        let found = names.map(|name| !entries(&new.report, name).is_empty());
        assert_eq!(found, lost, "{events:?}: {}", new.report);
    }
}

/// A hit that turns a bot around between left and right.
const TURNS_SIDEWAYS: [&str; 2] = ["ON HIT", "SWITCH DIRECTION (L/R)"];

/// A hit that turns a bot around between ahead and back.
const TURNS_AHEAD: [&str; 2] = ["ON HIT", "SWITCH DIRECTION (F/B)"];

/// A bot that turns around at any hit by a chance ignores the others. It only has one kind of
/// reaction, so any other event for hits is lost, and so is one for a way that it never goes.
#[test]
fn turns_at_hits_are_converted() {
    let sideways = ("DamageReactionChangesDirection", TURNS_SIDEWAYS);
    let ahead = ("DamageReactionChangesFB", TURNS_AHEAD);
    let walks = vec![
        ("ForwardWeight", number(1.0)),
        ("BackWeight", number(1.0)),
        ("ForwardMaxTime", number(1.0)),
        ("BackMaxTime", number(1.0)),
    ];
    let stays = vec![("ForwardWeight", number(0.0)), ("BackWeight", number(0.0))];
    let freezes = ["ON HIT", "FREEZE"];
    for (events, pattern, expected, lost) in [
        (vec![TURNS_SIDEWAYS], stays.clone(), Some(sideways), None),
        (vec![TURNS_AHEAD], walks.clone(), Some(ahead), None),
        (
            vec![TURNS_SIDEWAYS, TURNS_AHEAD],
            walks,
            Some(sideways),
            Some(TURNS_AHEAD),
        ),
        (
            vec![TURNS_AHEAD, TURNS_SIDEWAYS],
            stays.clone(),
            Some(sideways),
            Some(TURNS_AHEAD),
        ),
        (vec![freezes], stays, None, Some(freezes)),
    ] {
        let case = format!("{events:?}");
        let events: Vec<_> = events.into_iter().map(|names| (names, 0.3, 1.0)).collect();
        let bot = change(moving(&["Slow"]), &jump_events(&events));
        let new = convert(&[], &[("A.bot", bot), ("Slow.lmp", pattern)]);
        for (key, _) in [sideways, ahead] {
            let is_on = expected.is_some_and(|(found, _)| found == key);
            assert_eq!(new.get("Dodge", "Slow", key), is_on.to_string(), "{case}");
        }
        if expected.is_some() {
            let expected = [
                ("DamageReactionTriggersProfileChange", "false"),
                ("TargetStrafeOverride", "Ignore"),
                ("DamageReactionChanceToIgnore", "0.7"),
                ("DamageReactionMinimumDelay", "0.0"),
                ("DamageReactionMaximumDelay", "0.0"),
                ("DamageReactionCooldown", "0.01"),
                ("DamageReactionThreshold", "0.0"),
                ("DamageReactionResetTimer", "0.0"),
            ];
            new.assert_profile("Dodge", "Slow", &expected);
        }
        for names in [TURNS_SIDEWAYS, TURNS_AHEAD, freezes] {
            let source = format!("A.bot: {}, {}", names[0], names[1]);
            let is_lost = !entries(&new.report, &source).is_empty();
            assert_eq!(is_lost, lost == Some(names), "{case}: {}", new.report);
        }
    }
}

/// Nothing changes the chance to turn around at a hit between two files of the same game, if the
/// bot survives one.
#[test]
fn turns_at_hits_stay_the_same() {
    let mut records = jump_events(&[(TURNS_SIDEWAYS, 0.3, 1.0)]);
    records.push(("Invincible?", flag(true)));
    let bot = change(moving(&["Slow"]), &records);
    let files = [("A.bot", bot), ("Slow.lmp", Vec::new())];
    let expected = [
        ("EnableEvents?", flag(true)),
        ("EventTrigger_1", text("ON HIT")),
        ("EventTriggered_1", text("SWITCH DIRECTION (L/R)")),
        ("EventChance_1", number(0.3)),
    ];
    for (key, expected) in expected {
        assert_eq!(convert_to_itself(&files, &BOT, key), expected, "{key}");
    }
}

/// An event that changes the speed of a bot when it appears.
const SPEED_AT_SPAWN: [&str; 2] = ["ON SPAWN", "SPEED UP/DOWN"];

/// An event that changes the speed of a bot when it is hit.
const SPEED_AT_HITS: [&str; 2] = ["ON HIT", "SPEED UP/DOWN"];

/// A bot that always stops when it appears and always gets its speed when it is hit waits for a
/// hit. Any other events that change its speed are lost.
#[test]
fn waiting_is_converted() {
    let stop = (SPEED_AT_SPAWN, 1.0, 0.0);
    let start = (SPEED_AT_HITS, 1.0, 1.0);
    let random = vec![
        ("EventIsRandomized_2?", flag(true)),
        ("EventPowerMax_2", number(2.0)),
    ];
    for (events, others, waits) in [
        ([stop, start], Vec::new(), true),
        ([start, stop], Vec::new(), true),
        ([stop, start], random, false),
        ([stop, (SPEED_AT_HITS, 0.5, 1.0)], Vec::new(), false),
        ([stop, (SPEED_AT_HITS, 1.0, 1.5)], Vec::new(), false),
        ([(SPEED_AT_SPAWN, 1.0, 0.5), start], Vec::new(), false),
    ] {
        let events = change(jump_events(&events), &others);
        let bot = change(moving(&["Slow"]), &events);
        let new = convert(&[], &[("A.bot", bot), ("Slow.lmp", Vec::new())]);
        let expected = [("StandStillUntilHurt", if waits { "true" } else { "false" })];
        new.assert_profile("Bot", "A", &expected);
        for source in ["ON SPAWN", "ON HIT"] {
            let source = format!("A.bot: {source}, SPEED UP/DOWN");
            let is_lost = !entries(&new.report, &source).is_empty();
            assert_eq!(is_lost, !waits, "{events:?}: {}", new.report);
        }
    }
}

/// A bot that keeps the view of its spawn point does not aim in KovaaKs.
#[test]
fn bots_that_keep_their_view_do_not_aim() {
    for (keeps_view, expected) in [(true, "true"), (false, "false")] {
        let bot = change(
            moving(&["Slow"]),
            &[("LockRotationOnSpawn?", flag(keeps_view))],
        );
        let new = convert(&[], &[("A.bot", bot), ("Slow.lmp", Vec::new())]);
        new.assert_profile("Bot", "A", &[("NoAiming", expected)]);
    }
}

/// An event that gives a bot its own speed when it appears changes nothing in KovaaKs, where a bot
/// always has that.
#[test]
fn whole_speed_at_the_start_is_not_lost() {
    for (power, is_lost) in [(1.0, false), (1.5, true)] {
        let bot = change(
            moving(&["Slow"]),
            &jump_events(&[(SPEED_AT_SPAWN, 1.0, power)]),
        );
        let new = convert(&[], &[("A.bot", bot), ("Slow.lmp", Vec::new())]);
        let found = entries(&new.report, "A.bot: ON SPAWN, SPEED UP/DOWN");
        assert_eq!(!found.is_empty(), is_lost, "{power}: {}", new.report);
    }
}

/// The events of a waiting bot change nothing about its jumps, and here it does not jump before
/// the first hit. Other events are still lost.
#[test]
fn waiting_jumpers_are_reported() {
    let events = jump_events(&[(SPEED_AT_SPAWN, 1.0, 0.0), (SPEED_AT_HITS, 1.0, 1.0)]);
    let new = convert_jumper(&events, &[]);
    new.assert_profile("Bot", "A", &[("StandStillUntilHurt", "true")]);
    let reason = "it also jumps or flies up and down before the first hit";
    new.assert_source("A.bot", Outcome::Approximated, reason);
    let new = convert_jumper(&events, &[("CanJump?", flag(false))]);
    new.assert_source("A.bot", Outcome::Converted, "");
}

/// A bot that a hit slows down gets its speed back evenly here, which takes twice as long. One
/// that stops for a time also does so here. It is only reported if a bot shows the difference.
#[test]
fn slowing_hits_are_converted() {
    let keys = [
        "StunDuration",
        "TaggingDuration",
        "TaggingHitFactor",
        "TaggingMaxFactor",
    ];
    let nothing = ["0.0", "0.0", "1.0", "1.0"];
    let [evenly, jumps] = [
        "its speed comes back evenly",
        "also keeps it from jumping and flying up and down",
    ];
    let still = vec![("EnableBotMovement?", flag(false))];
    let weak = vec![("Health", number(8.0))];
    let strong = [
        ("Health", number(100.0)),
        ("GravityScale", number(1.0)),
        ("JumpVelocity", number(230.0)),
    ];
    let jumping = vec![("CanJump?", flag(true))];
    for ([amount, time], bot, pattern, expected, reason) in [
        (
            [0.5, 1.5],
            vec![],
            vec![],
            ["0.0", "3.0", "0.5", "0.5"],
            evenly,
        ),
        ([0.5, 1.5], still, vec![], ["0.0", "3.0", "0.5", "0.5"], ""),
        ([0.5, 1.5], weak, vec![], ["0.0", "3.0", "0.5", "0.5"], ""),
        ([0.0, 1.5], vec![], vec![], ["1.5", "0.0", "1.0", "1.0"], ""),
        (
            [0.0, 1.5],
            vec![],
            jumping,
            ["1.5", "0.0", "1.0", "1.0"],
            jumps,
        ),
        ([0.5, 0.0], vec![], vec![], nothing, ""),
        ([1.0, 1.5], vec![], vec![], nothing, ""),
        (
            [1.5, 1.5],
            vec![],
            vec![],
            nothing,
            "hits do not make a bot faster",
        ),
    ] {
        let weapon = vec![
            ("BodyDamage", number(8.0)),
            ("HeadDamage", number(8.0)),
            ("SlowEnemyOnHit?", flag(true)),
            ("SlowEnemyOnHitAmount", number(amount)),
            ("SlowEnemyOnHitDuration", number(time)),
        ];
        let bot = change(change(moving(&["Slow"]), &strong), &bot);
        let files = [("LG.weap", weapon), ("A.bot", bot), ("Slow.lmp", pattern)];
        let new = convert(&[], &files);
        let expected: Vec<_> = keys.into_iter().zip(expected).collect();
        new.assert_profile("Weapon", "LG", &expected);
        let outcome = if reason.is_empty() {
            Outcome::Converted
        } else {
            Outcome::Approximated
        };
        new.assert_source("LG.weap", outcome, reason);
    }
}

/// Each hit gives a bot that waited its whole speed again, so it is not slowed down in the
/// source, but here it is. Nothing changes its events between two files of the same game.
#[test]
fn waiting_bots_are_slowed() {
    let events = jump_events(&[(SPEED_AT_SPAWN, 1.0, 0.0), (SPEED_AT_HITS, 1.0, 1.0)]);
    let bot = change(moving(&["Slow"]), &events);
    let bot = change(bot, &[("Health", number(100.0))]);
    for (slows, outcome, reason) in [
        (true, Outcome::Approximated, "hits do not slow it down"),
        (false, Outcome::Converted, ""),
    ] {
        let weapon = vec![
            ("BodyDamage", number(8.0)),
            ("SlowEnemyOnHit?", flag(slows)),
        ];
        let files = [
            ("LG.weap", weapon),
            ("A.bot", bot.clone()),
            ("Slow.lmp", Vec::new()),
        ];
        convert(&[], &files).assert_source("A.bot", outcome, reason);
        for (key, expected) in &events {
            let found = convert_to_itself(&files, &BOT, key);
            assert_eq!(found, *expected, "{key}");
        }
    }
}

/// Returns the records of a jetpack that only stands for the jump key.
fn jump_key() -> Vec<Named> {
    let mut records = vec![
        ("Fly System", text("JETPACK")),
        ("JetpackJumpBeforeActivation", flag(true)),
        ("JetpackActivationDelayAfterJumpMin", number(0.0)),
        ("JetpackActivationDelayAfterJumpMax", number(0.0)),
        ("JetpackActivationIntervalMin", number(0.5)),
        ("JetpackActivationIntervalMax", number(1.0)),
        ("JetpackForceDurationMin", number(0.5)),
        ("JetpackForceDurationMax", number(1.0)),
        ("JetpackActivationChance", number(0.75)),
        ("JetpackDeactivationChance", number(0.25)),
        ("JetpackForceMin", number(0.0)),
        ("JetpackForceMax", number(0.0)),
        ("JetpackTimeToFullForce", number(0.0)),
        ("JetpackMaxSpeed", number(1_000_000.0)),
    ];
    records.extend(jump_events(&[(ON_SPAWN, 0.75, 230.0)]));
    records
}

/// A jetpack without force that makes the bot jump each time it starts is its jump key, and
/// a bot with such a key never runs out of jumps. Any other difference than in
/// [`keys_with_other_times_are_converted`] makes it a jetpack.
#[test]
fn endless_jumps_are_converted() {
    let still = [("CanJump?", flag(false))];
    let new = convert_jumper(&jump_key(), &still);
    let expected = [
        ("HasJetpack", "false"),
        ("AirJumpCount", "1000"),
        ("AirJumpVelocity", "230.0"),
        ("JumpVelocityMax", "230.0"),
        ("CanPogoJump", "false"),
    ];
    new.assert_profile("Character", "A", &expected);
    let expected = [
        ("JumpFrequency", "0.75"),
        ("MinJumpTime", "0.5"),
        ("MaxJumpTime", "1.0"),
    ];
    new.assert_profile("Dodge", "Slow", &expected);
    new.assert_source("A.bot", Outcome::Converted, "");
    let spawn = "A.bot: ON SPAWN, JUMP (IN AIR)";
    assert!(entries(&new.report, spawn).is_empty(), "{}", new.report);
    let turns = [
        ("JetpackActivationChance", number(1.0)),
        ("JetpackDeactivationChance", number(1.0)),
        ("EventChance_1", number(1.0)),
    ];
    let new = convert_jumper(&change(jump_key(), &turns), &still);
    let expected = [("HasJetpack", "false"), ("AirJumpCount", "1000")];
    new.assert_profile("Character", "A", &expected);
    let expected = [
        ("AlterateJumpCrouchInput", "true"),
        ("ToggleUpDownMinTime", "0.5"),
        ("ToggleUpDownMaxTime", "1.0"),
    ];
    new.assert_profile("Dodge", "Slow", &expected);
    assert!(entries(&new.report, spawn).is_empty(), "{}", new.report);
    for (bot, pattern) in [
        (("JetpackForceMax", number(100.0)), still[0].clone()),
        (("JetpackAllowJumpInAir", flag(false)), still[0].clone()),
        (
            ("JetpackMinCeilingClearance", number(9.0)),
            still[0].clone(),
        ),
        (
            ("JetpackForceActivateWhenGrounded", flag(true)),
            still[0].clone(),
        ),
        (("JetpackMaxSpeed", number(100.0)), still[0].clone()),
        (("JumpVelocity", number(0.0)), still[0].clone()),
        (
            ("JetpackActivationDelayAfterJumpMax", number(0.2)),
            still[0].clone(),
        ),
        (
            ("JetpackMaxSpeed", number(1_000_000.0)),
            ("CanJump?", flag(true)),
        ),
    ] {
        let name = format!("{} {}", bot.0, pattern.0);
        let new = convert_jumper(&change(jump_key(), &[bot]), &[pattern]);
        assert_eq!(new.get("Character", "A", "HasJetpack"), "true", "{name}");
        assert_eq!(new.get("Character", "A", "AirJumpCount"), "0", "{name}");
        let reason = "does not jump before its jetpack starts";
        new.assert_source("A.bot", Outcome::Approximated, reason);
        assert_eq!(entries(&new.report, spawn).len(), 1, "{name}");
    }
}

/// A jetpack for the jump key stays one if it starts by itself close to the ground, or if it is on and
/// off at times that no key has. The bot then jumps as often on average.
#[test]
fn keys_with_other_times_are_converted() {
    let rhythm = "on and off for as long as in Aimbeast on average";
    for (record, reason, chance) in [
        (
            ("JetpackMinFloorClearance", number(9.0)),
            "it does not jump by itself close to the ground",
            "0.75",
        ),
        (("JetpackDeactivationChance", number(0.75)), rhythm, "0.5"),
        (("JetpackForceDurationMin", number(1.0)), rhythm, "0.8"),
    ] {
        let name = record.0;
        let still = ("CanJump?", flag(false));
        let new = convert_jumper(&change(jump_key(), &[record]), &[still]);
        let expected = [("HasJetpack", "false"), ("AirJumpCount", "1000")];
        new.assert_profile("Character", "A", &expected);
        assert_eq!(new.get("Dodge", "Slow", "JumpFrequency"), chance, "{name}");
        new.assert_source("A.bot", Outcome::Approximated, reason);
    }
}

/// What differs between the jumps of a bot and those here is reported.
#[test]
fn lost_jumps_are_reported() {
    let pattern = |count| {
        vec![
            ("CanJump?", flag(true)),
            ("JumpMaxCount", Value::Int(count)),
        ]
    };
    let jumper = [
        ("GravityScale", number(1.0)),
        ("JumpVelocity", number(230.0)),
    ];
    let bot = change(moving(&["Slow", "Fast"]), &jumper);
    let files = [
        ("A.bot", bot.clone()),
        ("Slow.lmp", pattern(2)),
        ("Fast.lmp", pattern(4)),
    ];
    let new = convert(&[], &files);
    new.assert_profile("Character", "A", &[("AirJumpCount", "3")]);
    let reason = "as many jumps in the air with each movement profile";
    new.assert_source("A.bot", Outcome::Approximated, reason);
    let jetpack = change(bot, &[("Fly System", text("JETPACK"))]);
    let new = convert(&[], &[("A.bot", jetpack), ("Slow.lmp", pattern(2))]);
    let expected = [
        ("AirJumpCount", "0"),
        ("HasJetpack", "true"),
        ("JumpVelocityMax", "230.0"),
    ];
    new.assert_profile("Character", "A", &expected);
    let reason = "whenever its jetpack starts there";
    new.assert_source("A.bot", Outcome::Approximated, reason);
}

/// A bot without gravity does not press the keys for jumping, with which it would fly up and down in KovaaKs. If only its
/// target floats, the jumps of its body are reported.
#[test]
fn floating_bots_do_not_jump() {
    let raised = ("KeepSpawnHeightFromGround?", flag(true));
    let floating = ("GravityScale", number(0.0));
    let moves = ("ForceMaxAirAcceleration?", flag(true));
    for (bot, is_lost) in [(raised, true), (floating, false)] {
        let new = convert_jumper(&[bot, moves.clone()], &[("JumpChance", number(1.0))]);
        assert_eq!(new.get("Dodge", "Slow", "AlterateJumpCrouchInput"), "false");
        assert_eq!(new.get("Dodge", "Slow", "JumpFrequency"), "0.0");
        let reason = "with the jumps of the body";
        if is_lost {
            new.assert_source("Slow.lmp", Outcome::Approximated, reason);
        } else {
            new.assert_source("Slow.lmp", Outcome::Converted, "");
        }
    }
}

/// A bot with a jetpack only jumps off the ground if a movement profile or the start of its jetpack does
/// that. The speed of its jumps alone means nothing.
#[test]
fn unused_jumps_stay_unused() {
    for (first, speed) in [(false, "0.0"), (true, "800.0")] {
        let bot = [
            ("Fly System", text("JETPACK")),
            ("JumpVelocity", number(800.0)),
            ("JetpackJumpBeforeActivation", flag(first)),
        ];
        let files = [
            ("A.bot", change(moving(&["Slow"]), &bot)),
            ("Slow.lmp", vec![("CanJump?", flag(false))]),
        ];
        let expected = [("HasJetpack", "true"), ("JumpVelocityMax", speed)];
        convert(&[], &files).assert_profile("Character", "A", &expected);
    }
}

/// A bot has the highest speed of falling that it has in Aimbeast, where it may slow down to it after a while. In KovaaKs, the limit
/// counts for its whole speed, and there is none if it is 0.
#[test]
fn falling_speeds_are_converted() {
    let gradually = Err("slows down gradually");
    for (limits, speed, drag, gravity, expected, result) in [
        (true, 360.0, 0.0, 1.0, "360.0", Ok(())),
        (true, 360.0, 40.0, 1.0, "393.75", gradually),
        (true, 360.0, 40.0, 0.0, "360.0", Ok(())),
        (true, 0.0, 0.0, 1.0, "0.001", Ok(())),
        (false, 360.0, 40.0, 1.0, "0.0", Ok(())),
    ] {
        let new = convert_bot(vec![
            ("BotType", text("BOX")),
            ("GravityScale", number(gravity)),
            ("LimitTerminalVelocity?", flag(limits)),
            ("TerminalVelocity", number(speed)),
            ("TerminalVelocityDrag", number(drag)),
        ]);
        new.assert_profile("Character", "A", &[("TerminalVelocity", expected)]);
        let (outcome, reason) = match result {
            Ok(()) => (Outcome::Converted, ""),
            Err(reason) => (Outcome::Approximated, reason),
        };
        new.assert_source("A.bot", outcome, reason);
    }
}

/// A target that stays above its body in Aimbeast comes down here. A ball is as
/// large as its body, so it rests at the same height.
#[test]
fn raised_targets_come_down() {
    let falls = ("GravityScale", number(1.0));
    let raised = ("HeightFromGroundMin", number(100.0));
    let keeps = ("KeepSpawnHeightFromGround?", flag(true));
    let cube = ("BotType", text("BOX"));
    for (records, reason) in [
        (vec![falls.clone()], ""),
        (vec![falls.clone(), raised], "its target stays above that"),
        (vec![falls.clone(), keeps], ""),
        (vec![falls, cube], ""),
        (Vec::new(), ""),
    ] {
        let new = convert_bot(records);
        let found = entries(&new.report, "A.bot");
        let count = usize::from(!reason.is_empty());
        assert_eq!(found.len(), 1, "{}", new.report);
        assert!(found[0].1.contains(reason), "{}", new.report);
        assert_eq!(
            found[0].1.split("; ").filter(|it| !it.is_empty()).count(),
            count
        );
    }
}

/// Bots fly by their own times, or because an event moves them. A slow one also accelerates
/// slowly.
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
        ("FlightAccelUp", "2457.6"),
        ("FlightAccelDown", "4096.0"),
    ];
    own.assert_profile("Character", "A", &expected);
    let expected = [
        ("AlterateJumpCrouchInput", "true"),
        ("ToggleUpDownMinTime", "0.5"),
        ("ToggleUpDownMaxTime", "1.0"),
    ];
    own.assert_profile("Dodge", "Slow", &expected);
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
    let reason = "up and down at random in Aimbeast, but here in turn";
    event.assert_source("A.bot", Outcome::Approximated, reason);
    let second = "A.bot: TIMER, FLY UP/DOWN";
    event.assert_source(second, Outcome::NotConverted, "not converted yet");
}

/// An event that lets a bot fly less far than its shortest way takes that one (`FlyUp/Down`). One that may lead further has the mean of all of its
/// ways, of which the shortest one comes most often.
#[test]
fn events_fly_the_shortest_way_at_least() {
    for (power, shortest, speed, times) in [
        (100.0, 450.0, 150.0, ["3.0", "3.0"]),
        (500.0, 200.0, 250.0, ["0.8", "1.52"]),
    ] {
        let records = [
            ("GravityScale", number(1.0)),
            ("EnableEvents?", flag(true)),
            ("EventsCount", number(1.0)),
            ("EventChance_1", number(1.0)),
            ("EventPowerMin_1", number(-power)),
            ("EventPowerMax_1", number(power)),
            ("FlyMovementSpeed", number(speed)),
            ("MinimumDistanceThreshold", number(shortest)),
        ];
        let new = convert_bot(change(moving(&["Slow"]), &records));
        let [least, most] = times;
        let expected = [
            ("ToggleUpDownMinTime", least),
            ("ToggleUpDownMaxTime", most),
        ];
        new.assert_profile("Dodge", "Slow", &expected);
    }
}

/// Returns the records of a movement profile that tries to crouch after each time by a chance, for
/// a time between two ends.
fn crouching(timer: f32, chance: f32, [min, max]: [f32; 2]) -> Vec<Named> {
    let crouching = [
        ("CanCrouch?", flag(true)),
        ("CrouchTimer", number(timer)),
        ("CrouchChance", number(chance)),
        ("CrouchTimeMin", number(min)),
        ("CrouchTimeMax", number(max)),
        ("CrouchSpeedMultiplier", number(0.5)),
        ("CrouchHeightMultiplier", number(0.6)),
    ];
    change(strafes([0.5, 1.0], [0.5, 1.0]), &crouching)
}

/// Returns the records of a bot that moves with some movement profiles and has a capsule as its
/// body, which is 170 high with its round ends.
fn capsule(profiles: &[&'static str]) -> Vec<Named> {
    change(moving(profiles), &[("BotType", text("CAPSULE"))])
}

/// Asserts some numbers of a profile.
#[track_caller]
fn assert_numbers(new: &New, kind: &str, name: &str, expected: &[(&str, f64)]) {
    for (key, expected) in expected {
        assert_near(new.get(kind, name, key), &expected.to_string());
    }
}

/// Returns the records of a bot with a speed of 500 cm/s that strafes and blinks along its movement:
/// 600 cm in 0.125 s, each 3 s.
fn blinking(changes: &[Named]) -> Vec<Named> {
    let blink = [
        ("EnableBlink?", flag(true)),
        ("BlinkTowardsMovDir?", flag(true)),
        ("BlinkChance", number(1.0)),
        ("BlinkInterval", number(3.0)),
        ("BlinkDistanceMin", number(602.0)),
        ("BlinkDistanceMax", number(602.0)),
        ("BlinkDuration", number(0.125)),
        ("BlinkInterpolationType", text("LINEAR")),
    ];
    change(change(moving(&["Slow"]), &blink), changes)
}

/// Converts a bot that strafes with these records.
fn convert_strafing(bot: Vec<Named>) -> New {
    let way = strafes([1.0, 1.0], [1.0, 1.0]);
    convert(&[], &[("A.bot", bot), ("Slow.lmp", way)])
}

/// A bot that blinks along its movement gets an ability for that, which leads as far in the same time
/// and leaves it with its own speed. It tries that in even steps of about 0.1 s, and the last one
/// before the end of its pause just comes too early. The first dash needs a whole pause, too.
#[test]
fn blinks_become_dashes() {
    let new = convert_strafing(blinking(&[]));
    new.assert_profile("Character", "A", &[("AbilityProfileNames", "A.abilmov;;;")]);
    let expected = [
        ("MainVelocitySetToMovementKeys", "true"),
        ("LockDirectionForDuration", "true"),
        ("MaxCharges", "1.0"),
        ("ChargesOnSpawn", "0.0"),
        ("AIReuseTimer", "0.001"),
        ("AIUseInCombat", "true"),
        ("AIUseOutOfCombat", "true"),
        ("AIUseOnGround", "true"),
        ("AIUseInAir", "true"),
        ("AIDamageReaction", "false"),
    ];
    new.assert_profile("Movement Ability", "A", &expected);
    let expected = [
        ("AbilityDuration", 0.125),
        ("MainVelocity", 4800.0),
        ("EndVelocityFactor", 500.0 / 4800.0),
        ("ChargeTimer", 2.95),
    ];
    assert_numbers(&new, "Movement Ability", "A", &expected);
    let expected = [("AbilityUseTimer", 0.1), ("UseAbilityFrequency", 1.0)];
    assert_numbers(&new, "Bot", "A", &expected);
    let report = new.report.to_string();
    assert!(!report.contains("dash"), "{report}");
}

/// A pause that is no whole number of steps gets others. If it is random, or a blink only comes by a
/// chance, the bot decides by a chance at each step after the shortest one, so that the mean time is
/// the same.
#[test]
fn pauses_between_dashes_are_converted() {
    for (pause, chance, step, frequency) in [
        ([0.25, 0.25], 1.0, 0.25 / 3.0, 1.0),
        ([0.01, 0.01], 1.0, 0.01, 1.0),
        ([2.0, 4.0], 1.0, 0.1, 0.1 / 1.1),
        ([2.0, 4.0], 0.5, 0.1, 0.1 / 4.1),
        ([3.0, 3.0], 0.8, 0.1, 0.1 / 0.85),
    ] {
        let records = [
            ("BlinkRandomizeInterval", flag(pause[0] < pause[1])),
            ("BlinkInterval", number(pause[0])),
            ("BlinkIntervalMax", number(pause[1])),
            ("BlinkChance", number(chance)),
        ];
        let new = convert_strafing(blinking(&records));
        let expected = [
            ("AbilityUseTimer", step),
            ("UseAbilityFrequency", frequency),
            ("UseAbilityFreqMinTime", step),
            ("UseAbilityFreqMaxTime", step),
        ];
        assert_numbers(&new, "Bot", "A", &expected);
        let charge = [("ChargeTimer", f64::from(pause[0]) - step / 2.0)];
        assert_numbers(&new, "Movement Ability", "A", &charge);
        let report = new.report.to_string();
        let varies = report.contains("the times between its dashes are random in another way");
        assert_eq!(varies, frequency < 1.0, "{report}");
    }
}

/// A blink in a single direction stays there if that is ahead or back. Any other one follows the keys
/// of the bot, and one that draws its direction does, too.
#[test]
fn directions_of_blinks_are_converted() {
    let side = "its dashes follow its movement and not always the same side";
    let drawn = "its dashes follow its movement, not a direction that is drawn";
    for (ways, along, speed, reason) in [
        (
            &["BlinkForwardWeight"][..],
            "false",
            4800.0,
            "it stands still for a moment after a dash",
        ),
        (
            &["BlinkBackWeight"],
            "false",
            -4800.0,
            "it stands still for a moment after a dash",
        ),
        (&["BlinkLeftWeight"], "true", 4800.0, side),
        (&["BlinkRightWeight"], "true", 4800.0, side),
        (&["BlinkLeftForwardWeight"], "true", 4800.0, drawn),
        (
            &["BlinkLeftWeight", "BlinkRightWeight"],
            "true",
            4800.0,
            drawn,
        ),
    ] {
        let mut records = vec![("BlinkTowardsMovDir?", flag(false))];
        records.extend(BLINK_WAYS.map(|way| (way, number(0.0))));
        records.extend(ways.iter().map(|way| (*way, number(0.5))));
        let new = convert_strafing(blinking(&records));
        let keys = [("MainVelocitySetToMovementKeys", along)];
        new.assert_profile("Movement Ability", "A", &keys);
        let expected = [("MainVelocity", speed)];
        assert_numbers(&new, "Movement Ability", "A", &expected);
        let report = new.report.to_string();
        assert!(report.contains(reason), "{report}");
    }
}

/// A bot that has no direction to blink in does not dash.
#[test]
fn blinks_without_a_direction_do_nothing() {
    let mut records = vec![("BlinkTowardsMovDir?", flag(false))];
    records.extend(BLINK_WAYS.map(|way| (way, number(0.0))));
    let new = convert_strafing(blinking(&records));
    new.assert_profile("Character", "A", &[("AbilityProfileNames", ";;;")]);
    let report = new.report.to_string();
    assert!(!report.contains("dash"), "{report}");
}

/// Whatever a dash cannot do like a blink is reported, and only then.
#[test]
fn losses_of_blinks_are_reported() {
    for (name, value, reason) in [
        (
            "BlinkDistanceMin",
            number(302.0),
            "its dashes are all equally long",
        ),
        (
            "BlinkInterpolationType",
            text("EASE OUT"),
            "its dashes are equally fast from their start",
        ),
        (
            "EnableBlinkWallDetection?",
            flag(true),
            "its dashes do not avoid walls",
        ),
        ("BlinkAngleMax", number(20.0), "its dashes stay level"),
        ("EnableBotMovement?", flag(false), ""),
        ("BlinkChance", number(0.0), ""),
    ] {
        let new = convert_strafing(blinking(&[(name, value)]));
        let report = new.report.to_string();
        assert!(report.contains(reason), "{name}: {report}");
        let dashes = new.get("Character", "A", "AbilityProfileNames") == "A.abilmov;;;";
        let is_none = ["EnableBotMovement?", "BlinkChance"].contains(&name);
        assert_eq!(dashes, !is_none, "{name}");
    }
    for right in [0.0, 1.0] {
        let mut records = vec![("BlinkTowardsMovDir?", flag(false))];
        records.extend(BLINK_WAYS.map(|way| (way, number(0.0))));
        records.push(("EnableBotMovement?", flag(false)));
        let sides = [
            ("BlinkLeftWeight", number(1.0)),
            ("BlinkRightWeight", number(right)),
        ];
        let still = change(change(blinking(&[]), &records), &sides);
        let report = convert_strafing(still).report.to_string();
        assert!(report.contains("it does not dash to the sides"), "{report}");
    }
}

/// A bot may go on in the direction of its dash, which is a loss unless it dashes along its movement
/// anyway (docs/porting-followup.md, C-077).
#[test]
fn ways_after_dashes_are_reported() {
    let goes_on = ("Override Movement Dir To Blink Dir?", flag(true));
    for (is_along, is_lost) in [(true, false), (false, true)] {
        let changes = [goes_on.clone(), ("BlinkTowardsMovDir?", flag(is_along))];
        let report = convert_strafing(blinking(&changes)).report.to_string();
        let reason = "goes on in the direction of its dash";
        assert_eq!(report.contains(reason), is_lost, "{report}");
    }
}

/// A bot that blinks at hits gets an ability that only hits use, almost at once and by the same chance. Its
/// charge and its reaction are back by the end of the dash.
#[test]
fn blinks_at_hits_become_reactions() {
    let changes = [("BlinkOnHit?", flag(true)), ("BlinkChance", number(0.5))];
    let new = convert_strafing(blinking(&changes));
    new.assert_profile("Character", "A", &[("AbilityProfileNames", "A.abilmov;;;")]);
    let expected = [
        ("AIUseInCombat", "false"),
        ("AIUseOutOfCombat", "false"),
        ("AIDamageReaction", "true"),
    ];
    new.assert_profile("Movement Ability", "A", &expected);
    let expected = [
        ("AIDamageReactionIgnoreChance", 0.5),
        ("AIDamageReactionMaxDelay", 0.01),
        ("AIDamageReactionCooldown", 0.125),
        ("ChargeTimer", 0.125),
        ("ChargesOnSpawn", 1.0),
        ("AbilityDuration", 0.125),
    ];
    assert_numbers(&new, "Movement Ability", "A", &expected);
    let report = new.report.to_string();
    assert!(!report.contains("dash"), "{report}");
}

/// A newer bot draws the time of each blink, or it has a speed instead.
#[test]
fn newer_blinks_have_other_times() {
    for (kind, time) in [("TIME", 0.25), ("SPEED", 0.15)] {
        let new = convert_strafing(blinking(&[
            ("GameVersion", number(2.0)),
            ("BlinkDurationMax", number(0.375)),
            ("BlinkDurationType", text(kind)),
            ("BlinkSpeedMin", number(3000.0)),
            ("BlinkSpeedMax", number(5000.0)),
        ]));
        assert_numbers(&new, "Movement Ability", "A", &[("AbilityDuration", time)]);
    }
}

/// A bot crouches as often and as long on average as in Aimbeast, and is as fast and as low
/// meanwhile. A success while it crouches starts the time anew.
#[test]
fn crouching_is_converted() {
    for (timer, chance, time, interval, frequency) in [
        (2.0, 0.25, [0.5, 1.5], 0.875, 0.125),
        (2.0, 1.0, [0.5, 1.5], 0.5, 0.5),
        (0.5, 0.5, [0.75, 0.75], 0.468_75, 0.625),
        (0.5, 1.0, [1.0, 1.0], 0.5, 1.0),
    ] {
        let slow = crouching(timer, chance, time);
        let new = convert(&[], &[("A.bot", capsule(&["Slow"])), ("Slow.lmp", slow)]);
        let expected = [
            ("CanCrouch", "true"),
            ("CanCrouchInAir", "true"),
            ("CanJumpFromCrouch", "true"),
            ("CrouchAnimationSpeed", "6.0"),
        ];
        new.assert_profile("Character", "A", &expected);
        let expected = [
            ("MaxSpeed", 500.0),
            ("MaxCrouchSpeed", 250.0),
            ("CrouchHeightModifier", 130.0 / 170.0),
        ];
        assert_numbers(&new, "Character", "A", &expected);
        let expected = [
            ("CrouchOnGroundFrequency", frequency),
            ("CrouchInAirFrequency", frequency),
            ("MinCrouchTime", interval),
            ("MaxCrouchTime", interval),
        ];
        assert_numbers(&new, "Dodge", "Slow", &expected);
        let differs = !entries(&new.report, "Slow.lmp")[0].1.is_empty();
        assert_eq!(differs, frequency < 1.0, "{}", new.report);
    }
}

/// Only some bodies crouch in Aimbeast, and they need a timer, a chance and a change for that.
#[test]
fn useless_crouching_changes_nothing() {
    let nothing = [
        ("CrouchSpeedMultiplier", number(1.0)),
        ("CrouchHeightMultiplier", number(1.0)),
    ];
    for (kind, changes) in [
        ("SPHERE", Vec::new()),
        ("BOX", Vec::new()),
        ("CAPSULE", vec![("CanCrouch?", flag(false))]),
        ("CAPSULE", vec![("CrouchTimer", number(0.0))]),
        ("CAPSULE", vec![("CrouchChance", number(0.0))]),
        ("CAPSULE", nothing.to_vec()),
    ] {
        let bot = change(moving(&["Slow"]), &[("BotType", text(kind))]);
        let slow = change(crouching(2.0, 0.25, [0.5, 1.5]), &changes);
        let new = convert(&[], &[("A.bot", bot), ("Slow.lmp", slow)]);
        let expected = [("CanCrouch", "false"), ("MaxSpeed", "500.0")];
        new.assert_profile("Character", "A", &expected);
        new.assert_source("Slow.lmp", Outcome::Converted, "");
    }
}

/// A bot can have its own numbers for crouching, which replace those of its movement profiles.
#[test]
fn bots_crouch_by_their_own_numbers() {
    let own = [
        ("OverrideCrouchSpeedM?", flag(true)),
        ("OverrideCrouchSpeed", number(0.75)),
        ("OverrideCrouchHeightM?", flag(true)),
        ("OverrideCrouchHeight", number(0.0)),
    ];
    let bot = change(capsule(&["Slow"]), &own);
    let slow = crouching(2.0, 0.25, [0.5, 1.5]);
    let new = convert(&[], &[("A.bot", bot), ("Slow.lmp", slow)]);
    let expected = [
        ("MaxCrouchSpeed", 375.0),
        ("CrouchHeightModifier", 70.0 / 170.0),
    ];
    assert_numbers(&new, "Character", "A", &expected);
}

/// A bot is equally fast and low with all its movement profiles while it crouches in KovaaKs. The
/// mean counts by how long it crouches with each.
#[test]
fn crouching_speeds_are_mixed() {
    let slow = crouching(2.0, 0.25, [0.5, 1.5]);
    let often = crouching(2.0, 1.0, [0.5, 1.0]);
    let fast = change(often, &[("CrouchSpeedMultiplier", number(0.9))]);
    let files = [
        ("A.bot", capsule(&["Slow", "Fast"])),
        ("Slow.lmp", slow),
        ("Fast.lmp", fast),
    ];
    let new = convert(&[], &files);
    assert_numbers(&new, "Character", "A", &[("MaxCrouchSpeed", 400.0)]);
    let reason = "equally fast and low with all its movement profiles while it crouches";
    new.assert_source("A.bot", Outcome::Approximated, reason);
}

/// The key for crouching moves a flying bot down, so it does not crouch and always has the mean
/// of its speeds. KovaaKs only lets it hold that key if it can crouch (`CanCrouchByProfile`), but it does not crouch by that, because it cannot in the air.
#[test]
fn flying_bots_do_not_crouch() {
    let flies = [
        ("Fly System", text("V2 (LMP)")),
        ("FlyUpMinTime", number(0.5)),
        ("FlyDownMinTime", number(0.5)),
        ("GravityScale", number(1.0)),
    ];
    let slow = crouching(2.0, 0.25, [0.5, 1.5]);
    let files = [
        ("A.bot", change(capsule(&["Slow"]), &flies)),
        ("Slow.lmp", slow),
    ];
    let new = convert(&[], &files);
    let expected = [("CanCrouch", "true"), ("CanCrouchInAir", "false")];
    new.assert_profile("Character", "A", &expected);
    assert_numbers(&new, "Character", "A", &[("MaxSpeed", 468.75)]);
    let reason = "so it always has the mean of its speeds";
    new.assert_source("A.bot", Outcome::Approximated, reason);
    let expected = [
        ("CrouchInAirFrequency", "0.0"),
        ("CrouchOnGroundFrequency", "0.0"),
    ];
    new.assert_profile("Dodge", "Slow", &expected);
}

/// Returns the records of a bot that moves to both sides with this gravity and this control
/// in the air, and that may take new directions there.
fn steering(gravity: f32, control: f32, steers: bool) -> Vec<Named> {
    let records = [
        ("BotType", text("BOX")),
        ("GravityScale", number(gravity)),
        ("JumpVelocity", number(230.0)),
        ("AirControl", number(control)),
        ("MovementAcceleration", number(4000.0)),
        ("ForceMaxAirAcceleration?", flag(steers)),
    ];
    change(moving(&["Slow"]), &records)
}

/// A body that floats only has a part of its acceleration, which does not count for a flight
/// here. One that walks below its target has all of it.
#[test]
fn control_in_the_air_is_converted() {
    let flies = ("Fly System", text("V2 (LMP)"));
    let in_turns = [("FlyAvoidRepeatingDodgeDirections", flag(true))];
    let keeps = ("KeepSpawnHeightFromGround?", flag(true));
    let on_ground = ("SpawnInAir?", flag(false));
    for (bot, changes, [is_flyer, control, acceleration]) in [
        (
            steering(0.0, 0.25, true),
            vec![],
            ["false", "0.25", "4000.0"],
        ),
        (steering(0.0, 1.0, true), vec![], ["true", "1.0", "4000.0"]),
        (
            steering(0.0, 0.0, false),
            vec![],
            ["false", "0.0", "4000.0"],
        ),
        (steering(1.0, 0.5, true), vec![], ["false", "0.5", "4000.0"]),
        (
            steering(0.0, 0.25, true),
            vec![flies.clone()],
            ["true", "1.0", "1000.0"],
        ),
        (
            steering(1.0, 0.0, false),
            vec![flies.clone()],
            ["true", "1.0", "4000.0"],
        ),
        (
            steering(1.0, 0.0, false),
            vec![keeps.clone(), on_ground.clone()],
            ["true", "1.0", "4000.0"],
        ),
        (
            steering(1.0, 0.0, false),
            vec![keeps, on_ground, flies],
            ["true", "1.0", "4000.0"],
        ),
    ] {
        let files = [
            ("A.bot", change(change(bot, &in_turns), &changes)),
            ("Slow.lmp", strafes([1.0; 2], [1.0; 2])),
        ];
        let new = convert(&[], &files);
        let expected = [
            ("IsFlyer", is_flyer),
            ("AirControl", control),
            ("Acceleration", acceleration),
        ];
        new.assert_profile("Character", "A", &expected);
        new.assert_source("A.bot", Outcome::Converted, "");
    }
}

/// A jetpack only changes the control in the air if it has its own one.
#[test]
fn control_with_a_jetpack_is_converted() {
    for (has_own, expected) in [(false, "0.5"), (true, "0.75")] {
        let jetpack = [
            ("Fly System", text("JETPACK")),
            ("JetpackOverrideAirControl", flag(has_own)),
            ("JetpackAirControl", number(0.75)),
        ];
        let new = convert_bot(change(steering(1.0, 0.5, true), &jetpack));
        let expected = [
            ("AirControl", "0.5"),
            ("JetpackAirControlWithThrust", expected),
        ];
        new.assert_profile("Character", "A", &expected);
    }
}

/// A bot that keeps its last direction in the air takes new ones there after the conversion,
/// which only matters if it is there and can move to a side.
#[test]
fn lost_directions_in_the_air_are_reported() {
    let jumps = ("CanJump?", flag(true));
    for (bot, pattern, is_lost) in [
        (steering(0.0, 0.5, false), None, true),
        (steering(0.0, 0.5, true), None, false),
        (steering(0.0, 0.0, false), None, false),
        (steering(1.0, 0.5, false), None, false),
        (steering(1.0, 0.5, false), Some(jumps.clone()), true),
        (steering(1.0, 0.5, true), Some(jumps.clone()), false),
        (steering(1.0, 0.0, false), Some(jumps), false),
    ] {
        let mut slow = strafes([1.0; 2], [1.0; 2]);
        slow.extend(pattern);
        let new = convert(&[], &[("A.bot", bot), ("Slow.lmp", slow)]);
        let (outcome, reason) = if is_lost {
            let reason = "it also takes new directions in the air";
            (Outcome::Approximated, reason)
        } else {
            (Outcome::Converted, "")
        };
        new.assert_source("A.bot", outcome, reason);
    }
}

/// Between two files of the same game, a bot that keeps its last direction in the air still
/// does. Only one that walks and that hits lift off the ground must turn around there.
#[test]
fn kept_directions_stay_the_same() {
    for (knockback, steers) in [(0.0, false), (2.0, true)] {
        let weapon = vec![
            ("BodyDamage", number(8.0)),
            ("GroundKnockback", number(knockback)),
        ];
        let bot = change(steering(1.0, 0.0, false), &[("Health", number(100.0))]);
        let files = [
            ("LG.weap", weapon),
            ("A.bot", bot),
            ("Slow.lmp", strafes([1.0; 2], [1.0; 2])),
        ];
        let found = convert_to_itself(&files, &BOT, "ForceMaxAirAcceleration?");
        assert_eq!(found, flag(steers), "{knockback}");
    }
}

/// The delay of the scenario is the one of every bot, but not if they spawn at
/// once.
#[test]
fn spawn_delay_is_the_bots_own() {
    let delay = |system: &'static str| {
        let rules = [
            ("SpawningSystem", text(system)),
            ("CustomSpawnDelay?", flag(true)),
            ("CustomSpawnDelay", number(0.5)),
            ("CustomSpawnDelayMax", number(0.75)),
        ];
        let new = convert(&rules, &[("A.bot", Vec::new())]);
        let [min, max] =
            ["MinRespawnDelay", "MaxRespawnDelay"].map(|key| new.get("Character", "A", key));
        [min, max, new.get("Bot", "A", "UseMinimumRespawnTime")].map(str::to_owned)
    };
    assert_eq!(delay("NORMAL"), ["0.5", "0.75", "false"]);
    assert_eq!(delay("INSTANT"), ["0.001", "0.001", "true"]);
}

/// The longest delay is never below the shortest one, also if the file has a smaller one or none (`AI_Spawner_Manager` 4469).
#[test]
fn the_longest_spawn_delay_is_at_least_the_shortest() {
    let delay = |most: Option<f32>| {
        let mut rules = vec![
            ("CustomSpawnDelay?", flag(true)),
            ("CustomSpawnDelay", number(2.0)),
        ];
        rules.extend(most.map(|most| ("CustomSpawnDelayMax", number(most))));
        let new = convert(&rules, &[("A.bot", Vec::new())]);
        ["MinRespawnDelay", "MaxRespawnDelay"].map(|key| new.get("Character", "A", key).to_owned())
    };
    for most in [None, Some(0.01)] {
        assert_eq!(delay(most), ["2.0", "2.0"], "{most:?}");
    }
}

/// A bot does not appear within the blocked area around another one, which
/// reaches to the edge of the ball that marks a point. It never appears in the body of another one, unless the scenario
/// switches that off (`AI_Spawner_Manager`, offsets 3430 and 4200).
#[test]
fn spawn_points_near_bots_are_blocked() {
    let area = [
        ("SpawnOverlapProtectionShape", Value::Int(1)),
        (
            "SpawnOverlapProtectionBoxScale",
            Value::Vector([5000.0, 75.0, 80.0]),
        ),
    ];
    let wide = ("SpawnOverlapProtectionRadius", number(200.0));
    let follows = ("SpawnOverlapProtectionRefreshBeforeSpawning?", flag(true));
    let off = ("DisableSpawnOverlapProtection?", flag(true));
    let lasts = ("SpawnOverlapProtectionDurationType", text("BOT LIFETIME"));
    let short = ("SpawnOverlapProtectionTime", number(0.02));
    let moves = moving(&["Slow"]);
    for (rules, bot, radius, reason) in [
        (&[][..], &[][..], "35.0", "for a time"),
        (&[short], &[], "35.0", ""),
        (std::slice::from_ref(&wide), &[], "210.0", "for a time"),
        (&[wide.clone(), follows.clone()], &[], "210.0", ""),
        (&[wide.clone(), off], &[], "0.0", ""),
        (&[wide.clone(), lasts.clone()], &[], "210.0", ""),
        (
            &[wide.clone(), lasts],
            &moves,
            "210.0",
            "even if it has moved away",
        ),
        (&[&area[..], &[follows]].concat(), &[], "85.0", "narrowest"),
    ] {
        let files = [
            ("A.bot", bot.to_vec()),
            ("Slow.lmp", strafes([1.0; 2], [1.0; 2])),
        ];
        let new = convert(rules, &files);
        new.assert_profile("Character", "A", &[("BlockedSpawnRadius", radius)]);
        let outcome = if reason.is_empty() {
            Outcome::Converted
        } else {
            Outcome::Approximated
        };
        new.assert_source("Bots=A", outcome, reason);
    }
}

/// A bot whose capsule reaches into a block does not appear there, or moves out of it, as the rule of
/// the scenario says. Bots that have no other place appear there anyway.
#[test]
fn bots_keep_out_of_blocks() {
    let wall = (
        "SM_Cube_1x1",
        [500.0, 0.0, 100.0],
        STRAIGHT,
        [2.0, 2.0, 5.0],
    );
    let free = [600.0, 500.0, 400.0];
    let edge = [480.0, -100.0, 400.0];
    let deep = [600.0, -100.0, 400.0];
    let place = |[x, y, z]: [f32; 3]| format!("{x:.6}, {y:.6}, {z:.6}");
    let moved = place([475.0, -100.0, 400.0]);
    let adjust = "TRY TO ADJUST LOCATION,  BUT ALWAYS SPAWN";
    let adjust_or_drop = "TRY TO ADJUST LOCATION,  DON'T SPAWN IF STILL COLLIDING";
    for (rule, points, expected, reason) in [
        ("X", &[free, edge][..], vec![place(free), place(edge)], ""),
        ("DO NOT SPAWN", &[free, edge], vec![place(free)], ""),
        (
            adjust,
            &[free, edge],
            vec![place(free), moved.clone()],
            "moved out",
        ),
        (
            adjust_or_drop,
            &[free, edge],
            vec![place(free), moved],
            "moved out",
        ),
        (
            "DO NOT SPAWN",
            &[deep],
            vec![place(deep)],
            "at each of its spawn points",
        ),
    ] {
        let points = Vec::from_iter(points.iter().map(|point| (1, *point)));
        let files = [("Box.map", map(&[wall], &points)), ("A.bot", Vec::new())];
        let new = convert(&[("SpawnCollisionHandling", text(rule))], &files);
        let found = Vec::from_iter(new.places(2).into_iter().map(|[place, _]| place));
        assert_eq!(found, expected, "{rule}");
        let source = format!("SpawnCollisionHandling={rule}");
        new.assert_source(&source, Outcome::Approximated, reason);
    }
}

/// A bot turns around when it comes to a wall, unless it does not look for walls.
#[test]
fn turns_at_walls_are_converted() {
    for (is_blind, turns) in [(false, "true"), (true, "false")] {
        let looks = [("DisableWallDetection?", flag(is_blind))];
        let bot = change(moving(&["Slow"]), &looks);
        let files = [("A.bot", bot), ("Slow.lmp", strafes([1.0; 2], [1.0; 2]))];
        let new = convert(&[], &files);
        let expected = [
            ("CounterStrafeOnCollision", turns),
            ("BlockedMovementPercent", "0.0"),
        ];
        new.assert_profile("Dodge", "Slow", &expected);
        let (outcome, reason) = if is_blind {
            (Outcome::Converted, "")
        } else {
            (Outcome::Approximated, "shortly before a wall")
        };
        new.assert_source("A.bot", outcome, reason);
    }
}

/// A wall behind a bot turns it around. KovaaKs needs an end of its distance from the player for that, which only fits if the
/// player stays in place and there is time to search for it.
#[test]
fn walls_behind_bots_become_ends() {
    let wall = (
        "SM_Cube_1x1",
        [300.0, 1000.0, 100.0],
        STRAIGHT,
        [1.0, 20.0, 5.0],
    );
    let there = [
        ("ForwardWeight", number(1.0)),
        ("ForwardMinTime", number(0.6)),
        ("ForwardMaxTime", number(0.6)),
        ("BackWeight", number(1.0)),
        ("BackMinTime", number(2.0)),
        ("BackMaxTime", number(2.0)),
        ("LeftWeight", number(0.0)),
        ("RightWeight", number(0.0)),
        ("ForcedLR?", flag(false)),
        ("ForcedFB?", flag(true)),
    ];
    let bot = |is_blind| {
        change(
            steering(1.0, 1.0, true),
            &[("DisableWallDetection?", flag(is_blind))],
        )
    };
    let reason = "only walls at its sides turn a bot around in KovaaKs";
    for (stays, is_blind, effort, has_ends) in [
        (true, false, Effort::Usual, true),
        (true, false, Effort::Quick, false),
        (true, true, Effort::Usual, false),
        (false, false, Effort::Usual, false),
    ] {
        let files = [
            ("Box.map", map(&[wall], &[(1, [0.0, 0.0, 150.0])])),
            ("A.bot", bot(is_blind)),
            ("Slow.lmp", change(strafes([1.0; 2], [1.0; 2]), &there)),
            ("Me.char", vec![("MovSpeed", number(700.0))]),
        ];
        let rules = [("DisablePlayerMovement?", flag(stays))];
        let find_file = |name: &FileName| find_file(&files, name);
        let (document, report) = convert_by(&rules, &find_file, effort.into());
        let new = New { document, report };
        let far: f64 = new
            .get("Dodge", "Slow", "MaxTargetDistance")
            .parse()
            .expect("it is a number");
        assert_eq!((500.0..800.0).contains(&far), has_ends, "{far}");
        let found = entries(&new.report, "Slow.lmp");
        let is_reported = found.iter().any(|(_, found)| found.contains(reason));
        assert_eq!(is_reported, has_ends, "{found:?}");
    }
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
    let classes = blocks
        .iter()
        .map(|(kind, ..)| FString::new(&format!("/Game/Aimbeast/Editor/Blocks/{kind}.{kind}_C")));
    let tag = |name: &'static str, value| Tag {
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

/// A slope that is a floor in KovaaKs but was none for the player is in the report. Others are not.
#[test]
fn other_slopes_are_reported() {
    for (angle, limit, is_changed) in [
        (42.0_f32, 40.0, true),
        (30.0, 40.0, false),
        (50.0, 40.0, false),
        (42.0, 44.765, false),
        (30.0, 0.0, true),
    ] {
        let half = (angle / 2.0).to_radians();
        let turn = [0.0, half.sine(), 0.0, half.cosine()];
        let ramp = ("SM_Cube_1x1", [0.0, 0.0, 300.0], turn, [4.0, 4.0, 1.0]);
        let character = vec![
            ("MovSpeed", number(700.0)),
            ("GravityScale", number(2.0)),
            ("MaxWalkableAngle", number(limit)),
        ];
        let files = [
            ("Me.char", character),
            ("Box.map", map(&[ramp], &[(1, [500.0, 0.0, 150.0])])),
        ];
        let new = convert(&[], &files);
        let found = new.report.to_string().contains("walk up slopes");
        assert_eq!(found, is_changed, "{angle} {limit}: {}", new.report);
    }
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
        ["500.000000, 10.000000, 126.000000", "B"],
        ["600.000000, 20.000000, 400.000000", "A (group 2)"],
    ];
    assert_eq!(new.places(2), expected);
    new.assert_source("Box.map", Outcome::Approximated, "on top of the ground");
}

/// A random height goes straight up, also from a spawn point that is tilted. A KovaaKs volume is
/// turned with its bots, so it is not tilted either.
#[test]
fn random_heights_are_upright() {
    let mut records = map(&[], &[(1, [500.0, 10.0, 400.0])]);
    let tilted = (
        "AI_Spawn",
        [500.0, 10.0, 400.0],
        [0.0, 0.5, 0.0, 0.75_f32.sqrt()],
        [0.2; 3],
    );
    let names = ["AISpawnPoints", "AISpawnPointsTransform"];
    records.retain(|(name, _)| !names.contains(name));
    records.extend(blocks(names, &[tilted]));
    let random = [
        ("HeightFromGroundMin", number(100.0)),
        ("HeightFromGroundMax", number(300.0)),
        ("RandomHeightFromGround?", flag(true)),
        ("SpawnInAir?", flag(false)),
    ];
    let new = convert(&[], &[("Box.map", records), ("A.bot", random.to_vec())]);
    let place = new
        .objects("SpawnVolume")
        .pop()
        .expect("the bot has a place");
    assert_eq!(place["scale"], "0.000000, 0.000000, 2.000000");
    let rotation = place["rotation"].as_str().expect("it is text");
    assert_eq!(rotation.replace('-', ""), "0.000000, 0.000000, 0.000000");
}

/// The game does not clamp a height below 0, so such a target is lower than its body (`AB_M_BOT.txt` L6553-6616). The
/// report says that it can be in the ground.
#[test]
fn targets_can_be_lower_than_their_body() {
    let reason = "its target is lower than its body in Aimbeast, also where that is in the ground";
    for (lowest, height) in [(0.0, 126), (-10.0, 116)] {
        let map = map(&[], &[(1, [500.0, 10.0, 400.0])]);
        let bot = change(
            vec![("SpawnInAir?", flag(false))],
            &[("HeightFromGroundMin", number(lowest))],
        );
        let new = convert(&[], &[("Box.map", map), ("A.bot", bot)]);
        let place = new
            .objects("SpawnPoint")
            .pop()
            .expect("the bot has a place");
        assert_eq!(
            place["location"],
            format!("500.000000, 10.000000, {height}.000000")
        );
        assert_eq!(
            new.report.to_string().contains(reason),
            lowest < 0.0,
            "{}",
            new.report
        );
    }
}

/// A bot on the ground is as high as half its capsule, which is as large as a ball.
/// One that keeps the height of its spawn point has its target above itself, by as
/// much as that point is above the ground. Any other height is added, and may be
/// random, from the lowest one up to the highest one. Such a target never comes down.
#[test]
fn targets_have_their_height() {
    let keeps = ("KeepSpawnHeightFromGround?", flag(true));
    let on_ground = ("SpawnInAir?", flag(false));
    let heights = [
        ("HeightFromGroundMin", number(100.0)),
        ("HeightFromGroundMax", number(300.0)),
    ];
    let random = [
        &heights[..],
        &[("RandomHeightFromGround?", flag(true)), on_ground.clone()],
    ]
    .concat();
    let point = "1.000000, 1.000000, 1.000000";
    let volume = "0.000000, 0.000000, 2.000000";
    for (bot, name, height, scale, gravity) in [
        (vec![on_ground.clone()], "SpawnPoint", 126, point, "3.375"),
        (
            vec![keeps.clone(), on_ground],
            "SpawnPoint",
            426,
            point,
            "0.0",
        ),
        (vec![keeps], "SpawnPoint", 401, point, "0.0"),
        (heights.to_vec(), "SpawnPoint", 500, point, "3.375"),
        (random, "SpawnVolume", 226, volume, "0.0"),
    ] {
        let map = map(&[], &[(1, [500.0, 10.0, 400.0])]);
        let bot_records = change(bot, &[("GravityScale", number(2.0))]);
        let new = convert(&[], &[("Box.map", map), ("A.bot", bot_records)]);
        let place = new.objects(name).pop().expect("the bot has a place");
        assert_eq!(
            place["location"],
            format!("500.000000, 10.000000, {height}.000000")
        );
        assert_eq!(place["scale"], scale);
        new.assert_profile("Character", "A", &[("Gravity", gravity)]);
    }
}

/// A mirrored box is the same as one on the other side of its origin, and nothing of it is lost.
#[test]
fn mirrored_boxes_are_kept() {
    let convert = |x, scale| {
        let block = ("SM_Wall_2x4", [x, 0.0, 100.0], QUARTER, scale);
        convert(&[], &[("Box.map", map(&[block], &[(1, [-500.0; 3])]))])
    };
    let [mirrored, plain] = [
        convert(900.0, [1.0, -2.0, 1.0]),
        convert(500.0, [1.0, 2.0, 1.0]),
    ];
    let [mirrored, plain] = [mirrored, plain].map(|new| new.objects("Default").to_vec());
    assert_eq!(plain.len(), 2);
    assert_eq!(mirrored, plain);
}

/// What a map has no place for is added, and unknown things are reported.
#[test]
fn odd_maps_are_completed() {
    let nan = [f32::NAN; 3];
    let odd = [
        ("SM_Angle_1x1_A", [0.0; 3], STRAIGHT, [-1.0, 1.0, 1.0]),
        ("Kill_Block", [0.0; 3], STRAIGHT, [1.0; 3]),
        ("SM_Cube_1x1", nan, [0.0; 4], [f32::INFINITY; 3]),
    ];
    let new = convert(&[], &[("Box.map", map(&odd, &[]))]);
    let reason = "no spawn point for the bots";
    new.assert_source("Box.map", Outcome::Approximated, reason);
    for (source, reason) in [
        ("Box.map: 1 x SM_Angle_1x1_A", "mirrored"),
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
    let places = map(&[], &[(1, [500.0, 0.0, -900.0])]).split_off(2);
    let low = convert(&[], &[("Box.map", places)]);
    let floor = low.objects("Default")[0]["location"].clone();
    assert_eq!(floor, "-2000.000000, -2000.000000, -1085.000000");
}

/// Keys of the first three events of a bot: trigger, effect, whether the interval is random, its
/// ends, whether the power is random, the chance, and the ends of the power.
const TIMER_KEYS: [[&str; 9]; 3] = [
    [
        "EventTrigger_1",
        "EventTriggered_1",
        "EventRandomizeInterval_1?",
        "EventInterval_1",
        "EventIntervalMax_1",
        "EventIsRandomized_1?",
        "EventChance_1",
        "EventPowerMin_1",
        "EventPowerMax_1",
    ],
    [
        "EventTrigger_2",
        "EventTriggered_2",
        "EventRandomizeInterval_2?",
        "EventInterval_2",
        "EventIntervalMax_2",
        "EventIsRandomized_2?",
        "EventChance_2",
        "EventPowerMin_2",
        "EventPowerMax_2",
    ],
    [
        "EventTrigger_3",
        "EventTriggered_3",
        "EventRandomizeInterval_3?",
        "EventInterval_3",
        "EventIntervalMax_3",
        "EventIsRandomized_3?",
        "EventChance_3",
        "EventPowerMin_3",
        "EventPowerMax_3",
    ],
];

/// Returns the records of a bot on the ground with events that its timers start, each with what it
/// does, the ends of its interval and the ends of its power. Each always comes.
fn timer_events(events: &[(&'static str, [f32; 2], [f32; 2])]) -> Vec<Named> {
    let mut records = vec![
        ("SpawnInAir?", flag(false)),
        ("GravityScale", number(1.0)),
        ("EnableEvents?", flag(true)),
        ("EventsCount", number(events.len() as f32)),
    ];
    for (keys, (effect, interval, power)) in TIMER_KEYS.iter().zip(events) {
        let [
            trigger,
            triggered,
            random_time,
            least_time,
            most_time,
            random,
            chance,
            least,
            most,
        ] = *keys;
        records.extend([
            (trigger, text("TIMER")),
            (triggered, text(effect)),
            (random_time, flag(interval[0] < interval[1])),
            (least_time, number(interval[0])),
            (most_time, number(interval[1])),
            (random, flag(power[0] < power[1])),
            (chance, number(1.0)),
            (least, number(power[0])),
            (most, number(power[1])),
        ]);
    }
    records
}

/// A bot that a timer pushes up gets an ability for that, which it tries in even steps. The charge
/// keeps the mean time between two pushes, and the first one needs a whole pause.
#[test]
fn timer_jumps_become_pushes_up() {
    for (effect, in_air) in [("JUMP (IN AIR)", true), ("JUMP", false)] {
        let events = timer_events(&[(effect, [4.0, 5.0], [1200.0, 1200.0])]);
        let new = convert_strafing(change(moving(&["Slow"]), &events));
        let names = [("AbilityProfileNames", "A Push.abilmov;;;")];
        new.assert_profile("Character", "A", &names);
        let expected = [
            ("AIUseInAir", in_air.to_string()),
            ("AIUseOnGround", "true".to_owned()),
            ("NegateGravityForDuration", "true".to_owned()),
        ];
        for (key, value) in expected {
            assert_eq!(
                new.get("Movement Ability", "A Push", key),
                value,
                "{effect}"
            );
        }
        let expected = [
            ("UpVelocity", 1200.0),
            ("MainVelocity", 0.0),
            ("AbilityDuration", 0.0),
            ("ChargesOnSpawn", 0.0),
            ("ChargeTimer", 4.5 - 0.5 - 0.05),
        ];
        assert_numbers(&new, "Movement Ability", "A Push", &expected);
        let expected = [("AbilityUseTimer", 0.1), ("UseAbilityFrequency", 0.1 / 0.6)];
        assert_numbers(&new, "Bot", "A", &expected);
        let source = format!("A.bot: TIMER, {effect}");
        let report = new.report.to_string();
        assert!(
            !report.contains("this event is not converted yet"),
            "{report}"
        );
        assert!(report.contains(&source), "{report}");
    }
}

/// A bot that a timer stops gets an ability that keeps it in place for the mean time of a stop,
/// while it still falls.
#[test]
fn timer_freezes_become_stops() {
    let events = timer_events(&[("FREEZE", [2.0, 4.0], [0.2, 0.45])]);
    let new = convert_strafing(change(moving(&["Slow"]), &events));
    let names = [("AbilityProfileNames", "A Stop.abilmov;;;")];
    new.assert_profile("Character", "A", &names);
    let expected = [
        ("NegateGravityForDuration", "false"),
        ("AbilityBlocksMovement", "true"),
        ("AIUseInAir", "true"),
        ("AIUseOnGround", "true"),
    ];
    new.assert_profile("Movement Ability", "A Stop", &expected);
    let expected = [
        ("AbilityDuration", 0.325),
        ("MainVelocity", 0.0),
        ("UpVelocity", 0.0),
        ("ChargeTimer", 3.0 - 1.0 - 0.05),
    ];
    assert_numbers(&new, "Movement Ability", "A Stop", &expected);
    let expected = [("AbilityUseTimer", 0.1), ("UseAbilityFrequency", 0.1 / 1.1)];
    assert_numbers(&new, "Bot", "A", &expected);
    let report = new.report.to_string();
    assert!(
        !report.contains("this event is not converted yet"),
        "{report}"
    );
    assert!(
        report.contains("its stops all last as long as their mean"),
        "{report}"
    );
}

/// A bot with a dash, a push up and a stop gets all three abilities. They share the steps of its
/// tries and the chance that it wants to, which the least random times decide, so each charge keeps
/// the mean time of its ability.
#[test]
fn several_abilities_share_their_tries() {
    let events = timer_events(&[
        ("JUMP (IN AIR)", [4.0, 5.0], [1200.0, 1200.0]),
        ("FREEZE", [2.0, 4.0], [0.3, 0.3]),
    ]);
    let new = convert_strafing(blinking(&events));
    let names = "A.abilmov;A Push.abilmov;A Stop.abilmov;";
    new.assert_profile("Character", "A", &[("AbilityProfileNames", names)]);
    assert_numbers(&new, "Movement Ability", "A", &[("ChargeTimer", 2.95)]);
    assert_numbers(&new, "Movement Ability", "A Push", &[("ChargeTimer", 4.45)]);
    assert_numbers(&new, "Movement Ability", "A Stop", &[("ChargeTimer", 2.95)]);
    let expected = [("AbilityUseTimer", 0.1), ("UseAbilityFrequency", 1.0)];
    assert_numbers(&new, "Bot", "A", &expected);
    let report = new.report.to_string();
    assert!(report.contains("the times between its pushes up are random in another way"));
    assert!(report.contains("the times between its stops are random in another way"));
}

/// Stops after blinks and after changes of direction become one stop that comes as often. A bot that
/// never blinks has none of the first kind, and the report says so.
#[test]
fn stops_after_blinks_and_turns_come_by_themselves() {
    let freeze = ("FREEZE", [1.0, 1.0], [0.1, 0.3]);
    let changes = [
        ("EventTrigger_1", text("ON BLINK")),
        ("EventChance_1", number(0.6)),
        ("EventTrigger_2", text("ON DIRECTION CHANGED (L/R)")),
        ("EventChance_2", number(0.3)),
    ];
    let events = change(timer_events(&[freeze, freeze]), &changes);
    let new = convert_strafing(blinking(&events));
    let names = [("AbilityProfileNames", "A.abilmov;A Stop.abilmov;;")];
    new.assert_profile("Character", "A", &names);
    let mean = 1.0 / (0.6 / 3.0 + 0.3 * 1.0);
    let expected = [("AbilityDuration", 0.2), ("ChargeTimer", mean - 0.05)];
    assert_numbers(&new, "Movement Ability", "A Stop", &expected);
    let report = new.report.to_string();
    assert!(report.contains("at other moments"), "{report}");
    let new = convert_strafing(change(moving(&["Slow"]), &events));
    let expected = [("AbilityDuration", 0.2)];
    assert_numbers(&new, "Movement Ability", "A Stop", &expected);
    let source = "A.bot: ON BLINK, FREEZE";
    new.assert_source(source, Outcome::NotConverted, "the bot does not blink");
}

/// A bot whose speed changes by a timer or at hits always has its mean speed.
#[test]
fn changed_speeds_become_the_mean() {
    for (trigger, reason) in [("TIMER", "a timer changes it"), ("ON HIT", "hits give it")] {
        let events = timer_events(&[("SPEED UP/DOWN", [0.5, 0.5], [1.0, 2.0])]);
        let events = change(events, &[("EventTrigger_1", text(trigger))]);
        let new = convert_strafing(change(moving(&["Slow"]), &events));
        new.assert_profile("Character", "A", &[("MaxSpeed", "750.0")]);
        new.assert_source("A.bot", Outcome::Approximated, reason);
    }
}

/// Two events that change between the own speed of a bot and another one become crouching in turns.
#[test]
fn speeds_in_turns_become_crouching() {
    for (round, own, is_in_turns) in [(20.05, 1.0, true), (15.0, 1.0, false), (20.05, 1.5, false)] {
        let events = timer_events(&[
            ("SPEED UP/DOWN", [10.0; 2], [2.0; 2]),
            ("SPEED UP/DOWN", [round; 2], [own; 2]),
        ]);
        let events = change(events, &[("BotType", text("CAPSULE"))]);
        let new = convert_strafing(change(moving(&["Slow"]), &events));
        new.assert_profile("Character", "A", &[("MaxSpeed", "500.0")]);
        let turns = new.get("Dodge", "Slow", "AlterateJumpCrouchInput");
        assert_eq!(turns == "true", is_in_turns, "{round} {own}: {turns}");
        if is_in_turns {
            new.assert_profile("Character", "A", &[("MaxCrouchSpeed", "1000.0")]);
            assert_numbers(&new, "Dodge", "Slow", &[("ToggleUpDownMinTime", 10.0)]);
        }
    }
}

/// A bot that sometimes turns ahead or back when it changes its side does that by itself as often. One
/// that moves in neither direction does not.
#[test]
fn turns_ahead_come_by_themselves() {
    for (weight, turns) in [(1.0, "true"), (0.0, "false")] {
        let changes = [
            ("EventTrigger_1", text("ON DIRECTION CHANGED (L/R)")),
            ("EventChance_1", number(0.5)),
        ];
        let events = timer_events(&[("SWITCH DIRECTION (F/B)", [1.0; 2], [1.0; 2])]);
        let bot = change(change(moving(&["Slow"]), &events), &changes);
        let weights = [
            ("ForwardWeight", number(weight)),
            ("BackWeight", number(weight)),
        ];
        let profile = change(strafes([1.0; 2], [1.0; 2]), &weights);
        let new = convert(&[], &[("A.bot", bot), ("Slow.lmp", profile)]);
        new.assert_profile("Dodge", "Slow", &[("ToggleForwardBack", turns)]);
        if turns == "true" {
            let expected = [("MinFBTimeChange", 1.0), ("MaxFBTimeChange", 3.0)];
            assert_numbers(&new, "Dodge", "Slow", &expected);
            new.assert_source("Slow.lmp", Outcome::Approximated, "between ahead and back");
        }
    }
}

/// Points that a bot gives at first and loses over its life become points for the health that it has
/// left. That needs a weapon that kills it at once, and points that are used up at its end.
#[test]
fn fading_points_depend_on_health() {
    let events = [
        ("POINTS BONUS", [1.0; 2], [150.0; 2]),
        ("POINTS PENALTY", [0.02; 2], [2.0; 2]),
    ];
    let by_health = "for the health that the bot has left";
    for (life, health, points, outcome, reason) in [
        (1.5, 0.5, "300.0", Outcome::Approximated, by_health),
        (1.5, 1e6, "0.0", Outcome::NotConverted, "kills it at once"),
        (3.0, 0.5, "0.0", Outcome::NotConverted, "when a bot appears"),
    ] {
        let changes = [
            ("EventTrigger_1", text("ON SPAWN")),
            ("LifeTime?", flag(true)),
            ("LifeTime", number(life)),
            ("Health", number(health)),
        ];
        let bot = change(moving(&["Slow"]), &timer_events(&events));
        let new = convert_strafing(change(bot, &changes));
        new.assert_top("ScorePerDamage", points);
        let capped = if points == "0.0" { "true" } else { "false" };
        new.assert_top("EnableOverDamage", capped);
        let source = "A.bot: ON SPAWN, POINTS BONUS";
        new.assert_source(source, outcome, reason);
    }
}

/// The gate of `Spawn AI` (offsets 4981 to 5277) opens at the threshold and closes at `BotNumber`, so all bots come back once no
/// more than that are left. A spawn group does the same if none may be left, and otherwise the report says so.
#[test]
fn bots_come_back_once_few_are_left() {
    for (system, left, group, outcome) in [
        ("NORMAL", 0.0, "1", Outcome::Converted),
        ("INSTANT", 0.0, "1", Outcome::Converted),
        ("NORMAL", 1.0, "0", Outcome::Approximated),
        ("INSTANT", 1.0, "0", Outcome::Approximated),
    ] {
        let rules = [
            ("BotNumber", Value::Int(4)),
            ("Enable Spawn Bots Threshold?", flag(true)),
            ("Spawn Bots Threshold", number(left)),
            ("SpawningSystem", text(system)),
            ("SpawnOverlapProtectionTime", number(0.02)),
        ];
        let new = convert(&rules, &[("A.bot", Vec::new())]);
        new.assert_top("AddedBots", "A.bot;A.bot;A.bot;A.bot");
        let mut sections = new.document.sections.iter();
        let own = sections.find_map(|section| find(&section.lines, "SpawnGroup"));
        assert_eq!(own, Some(group), "{system}, {left}");
        new.assert_source("Enable Spawn Bots Threshold?=true", outcome, "");
    }
}

/// Events that no other game has are lost, each with its own reason.
#[test]
fn lost_events_have_reasons() {
    for (effect, reason) in [
        ("TIME PENALTY", "takes time away"),
        ("POINTS PENALTY", "takes points away"),
        ("POINTS BONUS", "when a bot appears"),
        ("CYCLE BOTS", "not converted yet"),
    ] {
        let events = timer_events(&[(effect, [1.0; 2], [1.0; 2])]);
        let new = convert_strafing(change(moving(&["Slow"]), &events));
        let source = format!("A.bot: TIMER, {effect}");
        new.assert_source(&source, Outcome::NotConverted, reason);
    }
}

/// Timer jumps and stops stay events between two files of the same game.
#[test]
fn timer_events_stay_the_same() {
    let events = timer_events(&[
        ("JUMP (IN AIR)", [4.0, 5.0], [1200.0, 1200.0]),
        ("FREEZE", [2.0, 4.0], [0.3, 0.3]),
    ]);
    let files = [("A.bot", change(moving(&[]), &events))];
    for (key, expected) in [
        ("EventTriggered_1", text("JUMP (IN AIR)")),
        ("EventTriggered_2", text("FREEZE")),
        ("EventPowerMin_2", number(0.3)),
        ("EventIntervalMax_2", number(4.0)),
    ] {
        assert_eq!(convert_to_itself(&files, &BOT, key), expected, "{key}");
    }
}

/// Converts a scenario whose single bot hops along its spawn points in their order, and dies just before every second
/// check for a spawn: 16 points around an upright square of 200 cm, 50 cm apart. The bot has more settings.
fn convert_hops(settings: &[Named]) -> New {
    let corners = [[0.0, 0.0], [200.0, 0.0], [200.0, 200.0], [0.0, 200.0]];
    let mut places = Vec::new();
    for (index, corner) in corners.iter().enumerate() {
        let next = corners[(index + 1) % corners.len()];
        for step in 0..4 {
            let share = step as f32 / 4.0;
            let [y, z] = [0, 1].map(|axis| corner[axis] + (next[axis] - corner[axis]) * share);
            places.push((1, [500.0, y, 400.0 + z]));
        }
    }
    let mut bot = vec![("LifeTime?", flag(true)), ("LifeTime", number(0.039))];
    bot.extend_from_slice(settings);
    let files = [("A.bot", bot), ("Box.map", map(&[], &places))];
    convert(&[("SpawnInOrderID?", flag(true))], &files)
}

/// A high bot flies along its path too.
#[test]
fn high_bots_fly_along_paths() {
    let high = [
        ("BotType", text("CAPSULE")),
        ("CapsuleHideHead?", flag(false)),
    ];
    let new = convert_hops(&high);
    assert_eq!(new.get("Character", "A", "IsFlyer"), "true");
}

/// A bot that hops along a square follows a path along it, and flies for that. Only the corners get waypoints, and the
/// speed is the distance between two points, which are 50 cm apart, in a life of 0.039 s.
#[test]
fn hops_become_paths() {
    let new = convert_hops(&[]);
    assert_eq!(new.objects("Waypoint").len(), 4, "{}", new.report);
    let spawns = new.objects("SpawnPoint");
    let mut paths = spawns
        .iter()
        .filter(|spawn| spawn["properties"][2]["value"] != "");
    let path = paths.next().expect("a spawn point has a path");
    assert_eq!(
        path["properties"][2]["value"],
        "Path1_1,Path1_2,Path1_3,Path1_4"
    );
    assert_eq!(path["properties"][3]["value"], true);
    assert_eq!(
        new.get("Dodge", "A Path", "WaypointLogic"),
        "FollowAimAtWaypoint"
    );
    assert_near(new.get("Character", "A", "MaxSpeed"), "1282.051256");
    for (key, expected) in [
        ("IsFlyer", "true"),
        ("FlightObeysPitch", "true"),
        ("FlightVelocityUp", "1282.051256"),
        ("Gravity", "0.0"),
    ] {
        assert_eq!(new.get("Character", "A", key), expected, "{key}");
    }
    let report = new.report.to_string();
    assert!(!report.contains("spawn points in their order"), "{report}");
    assert!(report.contains("ten times a second"), "{report}");
    assert!(report.contains("4 waypoints of a looping path"), "{report}");
}

/// A recording moves the player, although the scenario turns the player's own keys off, and those do nothing meanwhile. In
/// KovaaKs, it is the same in each run.
#[test]
fn possessions_are_converted() {
    let character = vec![
        ("Weapon", text("Gun")),
        ("MovSpeed", number(700.0)),
        ("JumpVelocity", number(900.0)),
        ("EnablePossession?", flag(true)),
        ("PossessionMovProfile", text("Tape")),
    ];
    let actions = [
        "Idle", "Left", "Right", "Left", "Back", "Right", "Left", "Idle",
    ];
    let actions = actions.map(|action| action.into()).to_vec();
    let starts = (0..8).map(|index| 0.5 * index as f32).collect();
    let tape = vec![
        ("A_Idle_Actions", Value::Strs(actions)),
        ("A_Idle_Times", Value::Floats(starts)),
    ];
    let files = [("Me.char", character), ("Tape.tds", tape)];
    for is_stopped in [false, true] {
        let new = convert(&[("DisablePlayerMovement?", flag(is_stopped))], &files);
        let expected = [
            ("MaxSpeed", "700.0"),
            ("CanCrouch", "false"),
            ("JumpVelocityMax", "0.0"),
            ("PlaybackOnSpawn", "Tape"),
            ("PlaybackOptions.PlaybackMode", "Input"),
            ("PlaybackOptions.OverrideMovement", "true"),
            ("PlaybackOptions.OverrideRotation", "false"),
            ("PlaybackOptions.OverrideWeapons", "false"),
            ("PlaybackOptions.LoopUponCompletion", "true"),
        ];
        new.assert_profile("Character", "Me", &expected);
        for reason in ["the same in each run", "walls do not turn"] {
            new.assert_source("Tape.tds", Outcome::Approximated, reason);
        }
    }
    let lost = convert(&[], &files[..1]);
    lost.assert_source("Tape.tds", Outcome::NotConverted, "too few steps");
}
