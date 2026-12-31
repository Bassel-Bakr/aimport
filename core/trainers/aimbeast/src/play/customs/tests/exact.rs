//! Tests of what a run makes of files that lack something, have numbers below 0, or have names that the game does not know (docs/app.md, "What a file says for a run").

use super::*;

/// Which records the files of a run lack, and what the classes of the game have for them (`Bot.defaults`, `LMP.defaults` and `Weapon.defaults`; what is not in there is 0 or empty).
type Lack = Vec<NamedValue>;

/// How many pictures a second has.
const RATE: usize = 60;

/// Returns the records of a bot in the air that moves by its profile, and these.
fn mover(others: Vec<NamedValue>) -> Vec<NamedValue> {
    let own = vec![
        ("CanShoot?", Value::Bool(false)),
        ("EnableBotMovement?", Value::Bool(true)),
        ("DisableWallDetection?", Value::Bool(true)),
        ("MovementSpeed", number(500.0)),
        ("MovementAcceleration", number(8000.0)),
        ("AirControl", number(1.0)),
        ("ForceMaxAirAcceleration?", Value::Bool(true)),
        ("MovementProfile01", text("Go")),
        ("MovementProfile02", text("Go")),
    ];
    changed(own, &others)
}

/// Returns the records of a bot with an event that comes again and again after some seconds.
fn ringing(effect: &'static str, power: f64, others: Vec<NamedValue>) -> Vec<NamedValue> {
    let own = vec![
        ("EnableEvents?", Value::Bool(true)),
        ("EventsCount", number(1.0)),
        ("EventTrigger_1", text("TIMER")),
        ("EventTriggered_1", text(effect)),
        ("EventRandomizeInterval_1?", Value::Bool(false)),
        ("EventInterval_1", number(0.5)),
        ("EventChance_1", number(1.0)),
        ("EventIsRandomized_1?", Value::Bool(false)),
        ("EventPowerMin_1", number(power)),
        ("CanShoot?", Value::Bool(false)),
    ];
    changed(own, &others)
}

/// Returns where the bot of a duel is in each picture in which it is there.
fn places(duel: &Duel, seconds: f64) -> Vec<Point> {
    let (moments, _) = duel.play((seconds * RATE as f64) as usize);
    let bots = moments
        .iter()
        .filter_map(|it| it.bots.iter().flatten().next());
    bots.map(|bot| Point::from(bot.place.map(f64::from)))
        .collect()
}

/// Returns how far such a bot is from its first place in the end.
fn way(duel: &Duel, seconds: f64) -> Point {
    let places = places(duel, seconds);
    let [first, .., last] = places[..] else {
        panic!("the bot is there");
    };
    last - first
}

/// Tells whether two duels tell the same.
fn are_same(one: &Duel, other: &Duel) -> bool {
    let [one, other] = [one, other].map(|duel| format!("{:?}", duel.play(5 * RATE).0));
    one == other
}

/// Checks that a run without some records is the same as with what the class of the game has for them, and another one than with what a new file has.
fn takes_the_class(name: &str, make: impl Fn() -> Duel, lack: Lack) {
    let lacking = Duel {
        lacks: lack.iter().map(|(key, _)| *key).collect(),
        ..make()
    };
    let mut full = make();
    for records in [&mut full.bot, &mut full.weapon, &mut full.movement] {
        records.retain(|(key, _)| !lack.iter().any(|(other, _)| other == key));
        records.extend(lack.iter().cloned());
    }
    assert!(are_same(&lacking, &full), "{name}: not that of the class");
    assert!(!are_same(&lacking, &make()), "{name}: that of a new file");
}

/// Files that lack the name of a flight, records of a jetpack, a time until the next movement profile, a weight or records of a weapon are played with what the class of the game has.
#[test]
fn missing_records_are_those_of_the_class() {
    let flies = || Duel {
        bot: ringing("FLY UP/DOWN", 300.0, Vec::new()),
        ..Duel::default()
    };
    takes_the_class("Fly System", flies, vec![("Fly System", text("V1"))]);
    let jetpack = || Duel {
        bot: mover(vec![
            ("Fly System", text("JETPACK")),
            ("GravityScale", number(1.0)),
            ("JetpackActivationIntervalMin", number(0.2)),
            ("JetpackActivationIntervalMax", number(0.4)),
            ("JetpackForceMin", number(3000.0)),
            ("JetpackForceMax", number(3000.0)),
            ("JetpackTimeToFullForce", number(0.0)),
            ("JetpackMaxSpeed", number(100.0)),
        ]),
        ..Duel::default()
    };
    for (key, value) in [
        ("JetpackRandomizeActivationInterval", Value::Bool(false)),
        ("JetpackForceMin", number(4000.0)),
        ("JetpackTimeToFullForce", number(0.25)),
        ("JetpackMaxSpeed", number(500.0)),
    ] {
        takes_the_class(key, jetpack, vec![(key, value)]);
    }
    let walks = || Duel {
        bot: mover(vec![
            ("MovementProfilesCount", number(2.0)),
            ("SwapMovementProfiles?", Value::Bool(true)),
            ("CycleMovementProfiles?", Value::Bool(true)),
            ("RandomizeProfileOnSpawn?", Value::Bool(false)),
            ("FinishDodgeBeforeSwap?", Value::Bool(false)),
            ("MovementProfile01OverrideSwapTime", Value::Bool(true)),
            ("MovementProfile02OverrideSwapTime", Value::Bool(true)),
            ("MovementProfile01SwapTimeMin", number(0.3)),
            ("MovementProfile01SwapTimeMax", number(0.3)),
            ("MovementProfile02SwapTimeMin", number(0.3)),
            ("MovementProfile02SwapTimeMax", number(0.3)),
        ]),
        movement: vec![
            ("RightWeight", number(1.0)),
            ("RightMinTime", number(9.0)),
            ("RightMaxTime", number(9.0)),
            ("AvoidRepeatingDodgeDirections", Value::Bool(true)),
        ],
        ..Duel::default()
    };
    let times = [
        ("MovementProfile01SwapTimeMin", number(1.0)),
        ("MovementProfile01SwapTimeMax", number(5.0)),
    ];
    takes_the_class("swap time", walks, times.to_vec());
    let steps = || Duel {
        bot: mover(Vec::new()),
        movement: vec![
            ("ForcedLR?", Value::Bool(false)),
            ("LeftWeight", number(1.0)),
            ("RightWeight", number(1.0)),
            ("RightMinTime", number(0.3)),
            ("RightMaxTime", number(0.3)),
            ("LeftMinTime", number(0.3)),
            ("LeftMaxTime", number(0.3)),
        ],
        ..Duel::default()
    };
    takes_the_class("weight", steps, vec![("LeftWeight", number(0.0))]);
    let shoots = || Duel {
        weapon: vec![
            ("InfiniteAmmo?", Value::Bool(false)),
            ("AmmoCount", number(4.0)),
            ("FireRate", number(600.0)),
        ],
        ..Duel::default()
    };
    takes_the_class("ReloadTime", shoots, vec![("ReloadTime", number(0.0))]);
    takes_the_class("weapon", shoots, vec![("FireRate", number(0.0))]);
}

/// Without `CustomSpawnDelayMax`, each bot waits for `CustomSpawnDelay` exactly (`AI_Spawner_Manager` 1099 and 4469). A file without a way in which bots appear has none (`SpawningSystem`, 591 to 738).
#[test]
fn scenarios_lack_what_their_class_lacks() {
    let duel = |lacks: Vec<&'static str>, most: f64| Duel {
        bot: vec![("LifeTime?", Value::Bool(true)), ("LifeTime", number(0.1))],
        scenario: vec![
            ("CustomSpawnDelay?", Value::Bool(true)),
            ("CustomSpawnDelay", number(0.05)),
            ("CustomSpawnDelayMax", number(most)),
        ],
        lacks,
        ..Duel::default()
    };
    let lacking = duel(vec!["CustomSpawnDelayMax"], 0.25);
    assert!(are_same(&lacking, &duel(Vec::new(), 0.05)));
    assert!(!are_same(&lacking, &duel(Vec::new(), 0.25)));
    let (moments, _) = duel(vec!["SpawningSystem"], 0.25).play(2 * RATE);
    assert!(moments.iter().all(|it| it.bots.iter().all(Option::is_none)));
}

/// A run without any bots goes on, whether a file asks for less than none or lacks the number (`Spawn AI` 4929).
#[test]
fn runs_can_be_without_bots() {
    let numbers = [-3, 0].map(|count| Duel {
        scenario: vec![("BotNumber", Value::Int(count))],
        ..Duel::default()
    });
    let lacks = Duel {
        lacks: vec!["BotNumber"],
        ..Duel::default()
    };
    for duel in numbers.into_iter().chain([lacks]) {
        let (moments, _) = duel.play(RATE);
        assert!(moments.len() > 10);
        assert!(moments.iter().all(|it| it.bots.iter().all(Option::is_none)));
    }
}

/// The share of a direction is its weight divided by the sum of both, so two weights below 0 are as good as two above it (`LoadMovementProfile` 7107 and AB_M_BOT 63973). A time of 0 or less begins no
/// timer, so the bot keeps the direction for which it has drawn that (72483).
#[test]
fn walks_take_numbers_below_zero() {
    let walk = |others: Vec<NamedValue>| Duel {
        bot: mover(Vec::new()),
        movement: changed(
            vec![
                ("ForcedLR?", Value::Bool(false)),
                ("AvoidRepeatingDodgeDirections", Value::Bool(false)),
                ("RightMinTime", number(0.3)),
                ("RightMaxTime", number(0.3)),
                ("LeftMinTime", number(0.3)),
                ("LeftMaxTime", number(0.3)),
                ("RightWeight", number(3.0)),
                ("ForwardWeight", number(0.0)),
                ("BackWeight", number(0.0)),
            ],
            &others,
        ),
        ..Duel::default()
    };
    let below = [("LeftWeight", number(-1.0)), ("RightWeight", number(-3.0))];
    assert!(are_same(&walk(below.to_vec()), &walk(Vec::new())));
    let turns = |least: f64| {
        let times = ["LeftMinTime", "RightMinTime"].map(|key| (key, number(least)));
        let walk = walk([times.to_vec(), vec![("ForcedLR?", Value::Bool(true))]].concat());
        let places = places(&walk, 10.0);
        let steps: Vec<_> = places
            .windows(2)
            .map(|it| (it[1].y - it[0].y).signum())
            .collect();
        let late = &steps[8 * RATE..];
        late.windows(2).any(|it| it[0] != it[1])
    };
    assert_eq!([0.2, -3.0].map(turns), [true, false]);
}

/// A bot leaps and blinks backwards with a distance below 0 (AB_M_BOT 14878, and `Get Blink End Location` 253 to 850).
#[test]
fn leaps_and_blinks_go_backwards() {
    let goes = |least: f64| {
        let blink = vec![
            ("EnableBlink?", Value::Bool(true)),
            ("BlinkRandomizeInterval", Value::Bool(false)),
            ("BlinkInterval", number(0.5)),
            ("BlinkChance", number(1.0)),
            ("BlinkForwardWeight", number(1.0)),
            ("BlinkRightWeight", number(0.0)),
            ("BlinkLeftWeight", number(0.0)),
            ("BlinkDistanceMin", number(least)),
            ("BlinkDistanceMax", number(least)),
            ("BlinkAngleMin", number(0.0)),
            ("BlinkAngleMax", number(0.0)),
        ];
        let leap = vec![
            ("EnableLeap?", Value::Bool(true)),
            ("LeapRandomizeInterval", Value::Bool(false)),
            ("LeapInterval", number(0.5)),
            ("LeapChance", number(1.0)),
            ("LeapForwardWeight", number(1.0)),
            ("LeapRightWeight", number(0.0)),
            ("LeapLeftWeight", number(0.0)),
            ("LeapDistanceMin", number(least)),
            ("LeapDistanceMax", number(least)),
        ];
        [blink, leap].map(|records| {
            let duel = Duel {
                bot: changed(ringing("NONE", 0.0, Vec::new()), &records),
                ..Duel::default()
            };
            way(&duel, 1.2).x
        })
    };
    let (ahead, back) = (goes(300.0), goes(-300.0));
    assert!(ahead.iter().all(|way| *way < -100.0), "{ahead:?}");
    assert!(back.iter().all(|way| *way > 100.0), "{back:?}");
}

/// A gravity below 0 lets a bot fall upwards, as fast as the same one above 0 lets it fall down (`Load Bot Config` 15982, 0x1429fea80). A limit for its fall below 0 leads up, because the game only asks whether the bot falls
/// faster than that (`Check & Limit Terminal Velocity` 82 to 392), and takes it at once if the share for that is not above 0 (0x14129468e).
#[test]
fn falls_take_numbers_below_zero() {
    let falls = |others: Vec<NamedValue>| {
        let duel = Duel {
            bot: changed(
                vec![
                    ("CanShoot?", Value::Bool(false)),
                    ("GravityScale", number(1.0)),
                ],
                &others,
            ),
            ..Duel::default()
        };
        way(&duel, 0.8).z
    };
    let [down, up] = [1.0, -1.0].map(|scale| falls(vec![("GravityScale", number(scale))]));
    assert!(down < -100.0, "{down}");
    assert!((down + up).abs() < 1.0, "{down} {up}");
    let limited = falls(vec![
        ("LimitTerminalVelocity?", Value::Bool(true)),
        ("TerminalVelocity", number(-500.0)),
        ("TerminalVelocityDrag", number(-1.0)),
    ]);
    assert!(limited > 0.0, "{limited}");
}

/// Several jumps in the air have the speed of the file also below 0, so they push the bot down (AB_M_BOT 86215).
#[test]
fn jumps_lead_down_with_a_speed_below_zero() {
    let duel = Duel {
        bot: mover(vec![
            ("EnableMultipleJump?", Value::Bool(true)),
            ("MultipleJumpInterval", number(0.2)),
            ("MultipleJumpChance", number(1.0)),
            ("JumpVelocity", number(-200.0)),
        ]),
        ..Duel::default()
    };
    assert!(way(&duel, 1.0).z < -50.0);
}

/// The times until a try to jump, until the next movement profile and until an event can be drawn from both sides of 0, and then the timer does not begin (AB_M_BOT 97116 and 88727).
#[test]
fn times_from_below_zero_end_for_good() {
    let rings = |least: f64| {
        let bot = ringing(
            "JUMP (IN AIR)",
            100.0,
            vec![
                ("EventRandomizeInterval_1?", Value::Bool(true)),
                ("EventInterval_1", number(least)),
                ("EventIntervalMax_1", number(0.3)),
                ("GravityScale", number(1.0)),
            ],
        );
        let places = places(
            &Duel {
                bot,
                ..Duel::default()
            },
            6.0,
        );
        let last = places[5 * RATE..].windows(2);
        last.map(|it| it[1].z - it[0].z).any(|step| step > 0.0)
    };
    assert_eq!([0.2, -3.0].map(rings), [true, false]);
}

/// A bot that goes from a size of 1 to one of -1 has none in the middle of that way, and is as large as at first in the end (AB_M_BOT 101840, 0x142eb4d50). With a time below 0, the way is over in its first
/// frame (0x143079cb0).
#[test]
fn sizes_go_through_zero() {
    let sizes = |time: f64| {
        let duel = Duel {
            bot: vec![
                ("CanShoot?", Value::Bool(false)),
                ("EnableSizeShifting?", Value::Bool(true)),
                ("SizeShiftingType", text("SEQUENCE")),
                ("InitialSizeMultiplier", number(1.0)),
                ("MidSizeMultiplier", number(-1.0)),
                ("EndSizeMultiplier", number(-1.0)),
                ("InitialSizeDuration", number(time)),
                ("MidSizeDuration", number(100.0)),
            ],
            ..Duel::default()
        };
        let (moments, _) = duel.play(3 * RATE);
        let bots = moments
            .iter()
            .filter_map(|it| it.bots.iter().flatten().next());
        bots.map(|bot| bot.size[0]).collect::<Vec<_>>()
    };
    let slow = sizes(2.0);
    assert!((slow[RATE / 2] - 0.5).abs() < 0.05, "{}", slow[RATE / 2]);
    assert!(slow[RATE] < 0.05, "{}", slow[RATE]);
    assert!((slow[RATE * 3 / 2] - 0.5).abs() < 0.05);
    assert!((slow[RATE * 5 / 2] - 1.0).abs() < 1e-3);
    assert!((sizes(-1.0)[5] - 1.0).abs() < 1e-3);
}

/// A player with a health below 0 dies of each hit that does not give enough of it, also of one that gives some (`UpdateCharacter` 5281 and AB_C_Trainer 64573 to 64680).
#[test]
fn players_with_less_than_no_health_die_of_each_hit() {
    let deaths = |health: f64| {
        let duel = Duel {
            weapon: vec![("BodyDamage", number(-10.0))],
            player: vec![("Health", number(health))],
            ..Duel::default()
        };
        let (moments, _) = duel.play(2 * RATE);
        let deaths = moments.last().map_or(0, |it| it.deaths as usize);
        [deaths, shots(&moments).len()]
    };
    assert_eq!([100.0, 0.0].map(deaths), [[0, 4]; 2]);
    assert_eq!(deaths(-50.0), [4; 2]);
}

/// Events only let a target fly whose flight has one of two names, in any letters (AB_M_BOT 73905 to 74005). For `STEP` and for names that the game does not know, no time line begins, so nothing moves the target
/// (7373 to 8204). So also a power of 0, with which a way is over as it begins, does nothing then.
#[test]
fn targets_fly_by_the_names_of_the_game() {
    let goes = |system: &'static str, curve: &'static str, power: f64| {
        let duel = Duel {
            bot: ringing(
                "FLY UP/DOWN",
                300.0,
                vec![
                    ("Fly System", text(system)),
                    ("FlyInterpType", text(curve)),
                    ("FlyEaseBlendExp", number(power)),
                    ("DisableWallDetection?", Value::Bool(true)),
                ],
            ),
            ..Duel::default()
        };
        way(&duel, 1.5).z > 100.0
    };
    let flies = |system, curve| goes(system, curve, 2.0);
    let systems = ["V1", "v1", "DISABLED", "JETPACK", "SOMETHING"];
    let flown = systems.map(|system| flies(system, "LINEAR"));
    assert_eq!(flown, [true, true, false, false, false]);
    let curves = ["", "smooth 1", "EASE IN OUT", "EASEINOUT", "STEP", "BOUNCE"];
    let flown = curves.map(|curve| flies("V1", curve));
    assert_eq!(flown, [true, true, true, false, false, false]);
    let flown = ["EASE IN", "EASEIN"].map(|curve| goes("V1", curve, 0.0));
    assert_eq!(flown, [true, false]);
}

/// The game copies nothing of a bot whose kind of movement profiles it does not know (`Load Bot Config` 48 to 191), so it neither moves nor shoots nor falls.
#[test]
fn bots_with_unknown_profiles_do_nothing() {
    let shoots = |kind: &'static str| {
        let duel = Duel {
            bot: changed(
                mover(vec![("GravityScale", number(1.0))]),
                &[
                    ("CanShoot?", Value::Bool(true)),
                    ("MovementProfilesType", text(kind)),
                ],
            ),
            ..Duel::default()
        };
        let (moments, _) = duel.play(RATE);
        let way = way(&duel, 1.0).length();
        (!shots(&moments).is_empty(), way > 1.0)
    };
    assert_eq!(shoots("LEGACY"), (true, true));
    assert_eq!(shoots("NEW"), (false, false));
}

/// Builds the only event of a scenario, which comes by a timer and asks for some numbers of bots at the same moment, one after the other.
fn asking(counts: &[i32]) -> Vec<NamedValue> {
    let tag = |name: &'static str, value| Tag {
        name: name.into(),
        array_index: 0,
        value,
    };
    let list = |name: &'static str, elements| StructArray {
        name: name.into(),
        array_index: 0,
        struct_name: name.into(),
        guid: [0; 16],
        elements,
    };
    let effects = counts.iter().map(|count| {
        vec![
            tag(
                "EventTriggered_1",
                TagValue::Str("UPDATE BOT AMOUNT".into()),
            ),
            tag("NewBotAmount_1", TagValue::Int(*count)),
        ]
    });
    let event = vec![
        tag("EventTrigger_1", TagValue::Str("TIMER".into())),
        tag("EventChance_1", TagValue::Float(1.0)),
        tag("IntervalMin_1", TagValue::Float(0.5)),
        tag("IntervalMax_1", TagValue::Float(0.5)),
        tag("EventTriggeredAmount_1", TagValue::Int(counts.len() as i32)),
        tag(
            "EventsTriggered_1",
            TagValue::Structs(list("EventsTriggered", effects.collect())),
        ),
    ];
    vec![
        ("DisableSpawnOverlapProtection?", Value::Bool(true)),
        ("Enable Events?", Value::Bool(true)),
        ("Events Amount", Value::Int(1)),
        ("Events", Value::Structs(list("Events", vec![event]))),
    ]
}

/// An event can ask for less than no bots, which lets none be there. The next larger number brings as many new ones into the pool as the difference, but only that number is there at the same time
/// (`Update Bots Number` 858 to 980 in `AI_Spawner_Manager`).
#[test]
fn events_can_ask_for_less_than_no_bots() {
    let there = |counts: &[i32]| {
        let duel = Duel {
            scenario: asking(counts),
            ..Duel::default()
        };
        let (moments, _) = duel.play(RATE * 9 / 10);
        let last = moments.last().expect("it is played");
        (
            last.bots.len(),
            last.bots.iter().filter(|bot| bot.is_some()).count(),
        )
    };
    assert_eq!(there(&[-2]).1, 0);
    assert_eq!(there(&[0, 1]), (1, 1));
    assert_eq!(there(&[-2, 1]), (3, 1));
}

/// A block that takes a bot away does so in both lists of a map, also in that of the walls that nobody sees (`Main_GI` 58679 to 58964).
#[test]
fn invisible_blocks_take_bots_away() {
    let dies = |list: Option<[&'static str; 2]>| {
        let [x, y, z] = SHOOTER;
        let one = [([x, y + 300.0, z], [1.0; 3]), ([x, y - 300.0, z], [1.0; 3])];
        let map = list.map(|[names, places]| {
            let block = "/Game/Aimbeast/Editor/Blocks/Kill_Block.Kill_Block_C";
            vec![
                (names, Value::Strs(vec![block.into(), block.into()])),
                things(places, &one),
            ]
        });
        let duel = Duel {
            bot: mover(Vec::new()),
            map: map.unwrap_or_default(),
            ..Duel::default()
        };
        let (moments, _) = duel.play(2 * RATE);
        let last = moments.last().expect("it is played");
        last.bots.iter().all(Option::is_none)
    };
    assert!(!dies(None));
    assert!(dies(Some(["Objects", "ObjectsTransform"])));
    assert!(dies(Some(["InvisibleWalls", "InvisibleWallsTransform"])));
}

/// A block in the list of the walls that nobody sees is hidden, whatever its kind is (`Main_GI` 59088), and still stops the shots of a bot. One in the other list is a plain wall.
#[test]
fn blocks_among_the_invisible_walls_are_unseen() {
    let play = |[names, places]: [&'static str; 2]| {
        let block = "/Game/Aimbeast/Editor/Blocks/SM_Cube_1x1.SM_Cube_1x1_C";
        let duel = Duel {
            map: vec![
                (names, Value::Strs(vec![block.into()])),
                things(places, &[([500.0, 500.0, 500.0], [0.5, 10.0, 10.0])]),
            ],
            ..Duel::default()
        };
        let (moments, scene) = duel.play(2 * RATE);
        let is_hurt = moments.iter().any(|moment| moment.health < 1.0);
        let kinds: Vec<_> = scene.solids.iter().map(|thing| thing.kind).collect();
        (kinds, is_hurt)
    };
    assert_eq!(play(["Objects", "ObjectsTransform"]), (vec!["wall"], false));
    let hidden = play(["InvisibleWalls", "InvisibleWallsTransform"]);
    assert_eq!(hidden, (vec!["unseen"], false));
}
