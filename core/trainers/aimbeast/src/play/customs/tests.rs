//! Tests of bots that shoot, from the files of the game to a run.

mod exact;

use crate::file::format::{StructArray, Tag, TagValue, Value};
use crate::file::parts::{NamedValue, encode, fill, number, text};
use crate::file::presets::{BOT_RECORDS, CHARACTER_RECORDS, MOVEMENT_RECORDS, WEAPON_RECORDS};
use crate::file::schema::{BOT, CHARACTER, Class, MAP, MOVEMENT, SCENARIO, WEAPON};
use crate::map::read::containers::{CONTAINERS, NUMBER, PLACE};
use crate::{AIMBEAST, Aimbeast};
use contracts::run::{Later, Moment, Shot, Turn};
use contracts::scene::{Scene, Show};
use contracts::trainer::{FileName, Trainer};
use geometry::maths::Maths;
use geometry::space::Point;
use simulation::SIMULATION;
use simulation::session::finish;
use std::future::ready;

/// Where the player is.
const PLAYER: [f32; 3] = [0.0, 0.0, 1000.0];

/// The block on which a bot walks.
const FLOOR: &str = "/Game/Aimbeast/Editor/Blocks/SM_Cylinder_2x2.SM_Cylinder_2x2_C";

/// Where the bot is.
const SHOOTER: [f32; 3] = [1000.0, 0.0, 1000.0];

/// What the files of a duel say besides.
#[derive(Default)]
struct Duel {
    /// The bot.
    bot: Vec<NamedValue>,
    /// Its weapon.
    weapon: Vec<NamedValue>,
    /// Its movement profile.
    movement: Vec<NamedValue>,
    /// The player.
    player: Vec<NamedValue>,
    /// The scenario itself.
    scenario: Vec<NamedValue>,
    /// The map.
    map: Vec<NamedValue>,
    /// Which records are in none of the files.
    lacks: Vec<&'static str>,
    /// Whether a wall is between both.
    is_walled: bool,
    /// How the round block is turned that is 100 cm below the bot, if one is there.
    floor: Option<[f32; 4]>,
}

/// Builds a list of things of a map, each with its place and its size.
fn things(list: &'static str, places: &[([f32; 3], [f32; 3])]) -> NamedValue {
    let tag = |name: &'static str, value| Tag {
        name: name.into(),
        array_index: 0,
        value,
    };
    let things = StructArray {
        name: list.into(),
        array_index: 0,
        struct_name: "Transform".into(),
        guid: [0; 16],
        elements: places
            .iter()
            .map(|(place, size)| {
                vec![
                    tag("Translation", TagValue::Vector(*place)),
                    tag("Scale3D", TagValue::Vector(*size)),
                ]
            })
            .collect(),
    };
    (list, Value::Structs(things))
}

/// Returns the damage of the weapon of the player, which kills a new bot with one shot.
fn deadly() -> Vec<NamedValue> {
    let damage = number(AIMBEAST.weapon_read.plain_damage);
    vec![("BodyDamage", damage.clone()), ("HeadDamage", damage)]
}

impl Duel {
    /// Returns the content of a file that the scenario names, with all records of a new one.
    fn part(&self, name: &FileName) -> Option<Vec<u8>> {
        let (class, records): (&Class, Vec<NamedValue>) = match name.to_string().as_str() {
            "Me.char" => {
                let own = vec![
                    ("Health", number(100.0)),
                    ("Invincible?", Value::Bool(false)),
                    ("GravityScale", number(0.0)),
                ];
                (
                    &CHARACTER,
                    fill(&CHARACTER_RECORDS, changed(own, &self.player)),
                )
            }
            "Foe.bot" => {
                let own = vec![
                    ("BotType", text("SPHERE")),
                    ("CanShoot?", Value::Bool(true)),
                    ("Weapon", text("gun")),
                    ("AverageAccuracy", number(100.0)),
                    ("AverageCritRate", number(0.0)),
                    ("EnableBotMovement?", Value::Bool(false)),
                    ("GravityScale", number(0.0)),
                    ("SpawnInAir?", Value::Bool(true)),
                    ("Health", number(100.0)),
                ];
                (&BOT, fill(&BOT_RECORDS, changed(own, &self.bot)))
            }
            "gun.weap" => {
                let own = vec![
                    ("WeaponType", text("HITSCAN")),
                    ("WeaponCategory", text("SEMI AUTO")),
                    ("FireRate", number(70.0)),
                    ("BulletsPerShot", number(2.0)),
                    ("InfiniteAmmo?", Value::Bool(true)),
                    ("BodyDamage", number(5.0)),
                    ("HeadDamage", number(10.0)),
                    ("GroundKnockback", number(0.0)),
                    ("AirKnockback", number(0.0)),
                ];
                (&WEAPON, fill(&WEAPON_RECORDS, changed(own, &self.weapon)))
            }
            "LG.weap" => (&WEAPON, fill(&WEAPON_RECORDS, deadly())),
            "Go.lmp" => {
                let own = vec![
                    ("LeftWeight", number(1.0)),
                    ("RightWeight", number(0.0)),
                    ("ForcedLR?", Value::Bool(true)),
                    ("LeftMinTime", number(9.0)),
                    ("LeftMaxTime", number(9.0)),
                ];
                (
                    &MOVEMENT,
                    fill(&MOVEMENT_RECORDS, changed(own, &self.movement)),
                )
            }
            "Room.map" => {
                let wall: &[_] = if self.is_walled {
                    &[([500.0, 500.0, 500.0], [0.5, 10.0, 10.0])]
                } else {
                    &[]
                };
                let walls = wall
                    .iter()
                    .map(|_| "/Game/Aimbeast/Editor/Blocks/SM_Cube_1x1.SM_Cube_1x1_C".into());
                let one = [1.0; 3];
                let [x, y, z] = SHOOTER;
                let floor = self.floor.map(|turn| {
                    let mut all = things(
                        "ObjectsTransform",
                        &[([x, y, z - 200.0], [15.0, 15.0, 1.0])],
                    );
                    if let Value::Structs(list) = &mut all.1 {
                        list.elements[0].push(Tag {
                            name: "Rotation".into(),
                            array_index: 0,
                            value: TagValue::Quat(turn),
                        });
                    }
                    (FLOOR.into(), all)
                });
                let (kinds, places) = floor.map_or_else(
                    || (walls.collect(), things("ObjectsTransform", wall)),
                    |(kind, place)| (vec![kind], place),
                );
                let records = vec![
                    ("Objects", Value::Strs(kinds)),
                    places,
                    ("AISpawnPoints", Value::Strs(vec!["a".into()])),
                    things("AISpawnPointsTransform", &[(SHOOTER, one)]),
                    ("AISpawnPointsGroups", Value::Ints(vec![1])),
                    ("PSpawnPoints", Value::Strs(vec!["p".into()])),
                    things("PSpawnPointsTransform", &[(PLAYER, one)]),
                ];
                (&MAP, changed(records, &self.map))
            }
            _ => return None,
        };
        Some(self.written(class, records))
    }

    /// Writes a file without the records that it lacks.
    fn written(&self, class: &Class, mut records: Vec<NamedValue>) -> Vec<u8> {
        records.retain(|(name, _)| !self.lacks.contains(name));
        encode(class, records).expect("the records are small")
    }

    /// Plays it for some pictures, and returns what each of them tells, and the scene.
    fn play(&self, pictures: usize) -> (Vec<Moment>, Scene) {
        self.play_runs(&[pictures])
    }

    /// Plays several runs of it one after the other, each for some pictures, and returns what each of these and each begin tell, and the scene.
    fn play_runs(&self, runs: &[usize]) -> (Vec<Moment>, Scene) {
        let records = vec![
            ("CharacterProfile", text("Me")),
            ("Map", text("Room")),
            ("Bots", Value::Strs(vec!["Foe".into()])),
            ("BotsGroups", Value::Ints(vec![1])),
            ("BotNumber", Value::Int(1)),
            ("SpawningSystem", text("NORMAL")),
            ("TimeLimit", number(60.0)),
            ("TimeScale", number(1.0)),
            ("BotsWeight", Value::Floats(vec![1.0])),
        ];
        let file = self.written(&SCENARIO, changed(records, &self.scenario));
        let frames = SIMULATION.play.frames();
        let runs = runs.iter().enumerate().flat_map(|(run, pictures)| {
            let again = (run > 0).then(|| Turn {
                restarts: true,
                ..Turn::default()
            });
            again.into_iter().chain((1..=*pictures).map(|picture| Turn {
                until: (picture * frames) as f64 * SIMULATION.play.beat,
                ..Turn::default()
            }))
        });
        let mut turns = runs.collect::<Vec<_>>().into_iter();
        let mut all = Vec::new();
        let mut talk = |moments: Vec<Moment>| {
            all.extend(moments);
            let next: Later<_> = Box::pin(ready(turns.next()));
            next
        };
        let show = Show::Play {
            seed: 1,
            talk: &mut talk,
        };
        let find = |name: &FileName| self.part(name);
        let scene = finish(Aimbeast.play(&file, "Duel", &find, show));
        let scene = scene
            .expect("no turn has to wait")
            .expect("the files are valid");
        (all, scene)
    }
}

/// Returns the records of a file with some of them replaced.
fn changed(own: Vec<NamedValue>, others: &[NamedValue]) -> Vec<NamedValue> {
    let is_kept = |(name, _): &NamedValue| !others.iter().any(|(other, _)| other == name);
    own.into_iter()
        .filter(is_kept)
        .chain(others.iter().cloned())
        .collect()
}

/// Returns the shots of a run with the number of the picture after which each of them came.
fn shots(moments: &[Moment]) -> Vec<(usize, Shot)> {
    let shots = moments.iter().enumerate();
    shots
        .flat_map(|(picture, moment)| moment.shots.iter().map(move |shot| (picture, *shot)))
        .collect()
}

/// A bot pulls its trigger in the frame in which it appears (`InitializeBot` 72750 in `AB_M_BOT`), which it does as the timer of the spawner has run once, but no shot comes from that
/// (326 and 1415). Each pull sets its timer anew (95932), so 60 / 70 s become 206 frames. `SEMI AUTO` shoots `BulletsPerShot` times at each pull (35894).
#[test]
fn bots_shoot_at_the_times_of_the_game() {
    let (moments, _) = Duel::default().play(200);
    let beat = SIMULATION.play.beat;
    let after = |time: f64| (time / beat).floor() as usize + 1;
    let [first, apart] = [after(SIMULATION.stage.timer), after(60.0 / 70.0)];
    assert_eq!(apart, 206);
    let pulls = (1..4).map(|pull| (first + pull * apart).div_ceil(SIMULATION.play.frames()));
    let expected: Vec<_> = pulls.flat_map(|picture| [picture; 2]).collect();
    let pictures: Vec<_> = shots(&moments)
        .iter()
        .map(|(picture, _)| *picture)
        .collect();
    assert_eq!(pictures, expected);
    let health = moments.last().map(|moment| moment.health);
    assert_eq!(health, Some(0.7));
}

/// A hit counts as one of the head by chance, wherever it is (1365 to 1799 in `AB_M_BOT`).
#[test]
fn hits_of_the_head_are_chance() {
    let duel = Duel {
        bot: vec![("AverageCritRate", number(100.0))],
        ..Duel::default()
    };
    let (moments, _) = duel.play(60);
    assert_eq!(moments.last().map(|moment| moment.health), Some(0.8));
}

/// Tells whether a shot aims at a point that is so far off the middle of the player along each axis. The game ends its line at the direction times 500,000 without
/// the place of the bot (859 to 938 in `AB_M_BOT`), so the point is on the line from the bot in the direction of that end.
fn is_off([from, to]: [Point; 2], player: Point, [least, most]: [f64; 2]) -> bool {
    let way = (to - from).unit();
    let half = from.dot(way);
    let end =
        from + way * ((half * half - from.dot(from) + 500_000.0_f64.whole_power(2)).sqrt() - half);
    let aim = end.unit();
    let step = 0.1;
    let mut points = (0..20_000).map(|part| from + aim * (f64::from(part) * step) - player);
    points.any(|off| {
        off.axes()
            .iter()
            .all(|far| (least - step..=most + step).contains(&far.abs()))
    })
}

/// With the chance `AverageAccuracy`, a shot goes at most 10 cm beside the middle of the player along each axis, and else 150 to 300 cm (`Accuracy Offset`). The
/// second kind never hits, because it passes the player on two sides at least.
#[test]
fn shots_are_as_far_off_as_in_the_game() {
    for (accuracy, range, damage) in [(100.0, [0.0, 10.0], true), (0.0, [150.0, 300.0], false)] {
        let duel = Duel {
            bot: vec![("AverageAccuracy", number(accuracy))],
            weapon: vec![("FireRate", number(6000.0)), ("BodyDamage", number(0.01))],
            ..Duel::default()
        };
        let (moments, _) = duel.play(120);
        let player = moments[0].eyes.expect("there is a player").map(f64::from);
        let shots = shots(&moments);
        assert!(shots.len() > 100, "{}", shots.len());
        let player = Point::from(player) - Point::new(0.0, 0.0, 75.0);
        let mut ends = shots
            .iter()
            .map(|(_, shot)| [shot.from, shot.to].map(|place| Point::from(place.map(f64::from))));
        assert!(ends.all(|ends| is_off(ends, player, range)), "{accuracy}");
        assert_eq!(
            moments.last().is_some_and(|moment| moment.health < 1.0),
            damage
        );
    }
}

/// A bot whose view of the player is blocked does not shoot (`IsBotInCover?`).
#[test]
fn walls_stop_bots_from_shooting() {
    let duel = Duel {
        is_walled: true,
        ..Duel::default()
    };
    let (moments, _) = duel.play(200);
    assert!(shots(&moments).is_empty());
    assert_eq!(moments.last().map(|moment| moment.health), Some(1.0));
}

/// Blocks with a shape that changes in a mirror are there too if a scale mirrors them, and stop looks like any other (`Main_GI` 57960 to 58083).
#[test]
fn mirrored_blocks_stop_looks() {
    let is_seen = |side: f32| {
        let duel = Duel {
            map: vec![
                (
                    "Objects",
                    Value::Strs(vec![
                        "/Game/Aimbeast/Editor/Blocks/SM_Cube_1x1_P.SM_Cube_1x1_P_C".into(),
                    ]),
                ),
                things(
                    "ObjectsTransform",
                    &[([500.0, side * 500.0, 500.0], [0.5, side * 10.0, 10.0])],
                ),
            ],
            ..Duel::default()
        };
        let (moments, _) = duel.play(40);
        !shots(&moments).is_empty()
    };
    assert_eq!([1.0, -1.0].map(is_seen), [false, false]);
}

/// A projectile takes its time to the player.
#[test]
fn projectiles_fly_to_the_player() {
    let duel = Duel {
        weapon: vec![
            ("WeaponType", text("PROJECTILE")),
            ("ProjectileVelocity", number(2000.0)),
            ("ProjectileGravityScale", number(0.0)),
            ("BulletsPerShot", number(1.0)),
        ],
        ..Duel::default()
    };
    let (moments, _) = duel.play(120);
    let hit = moments.iter().position(|moment| moment.health < 1.0);
    let time = hit
        .map(|picture| moments[picture].time)
        .expect("it arrives");
    let time = time - 60.0 / 70.0;
    assert!((0.45..0.55).contains(&time), "{time}");
    assert_eq!(moments[120].health, 0.95);
}

/// Where a container is that is a wall between both, and its size.
const BETWEEN: [[f32; 3]; 2] = [[500.0, 500.0, 500.0], [0.5, 10.0, 10.0]];

/// Builds a container with the number of a block, which has a place and a size.
fn contained(number: i32, [place, size]: [[f32; 3]; 2]) -> NamedValue {
    let tag = |name: &'static str, value| Tag {
        name: name.into(),
        array_index: 0,
        value,
    };
    let place = vec![
        tag("Translation", TagValue::Vector(place)),
        tag("Scale3D", TagValue::Vector(size)),
    ];
    let container = vec![
        tag(NUMBER, TagValue::Int(number)),
        tag(PLACE, TagValue::Transform(place)),
    ];
    let containers = StructArray {
        name: CONTAINERS.into(),
        array_index: 0,
        struct_name: "Container".into(),
        guid: [0; 16],
        elements: vec![container],
    };
    (CONTAINERS, Value::Structs(containers))
}

/// A container that is unseen (31) stops the balls of bots, but neither their looks nor their other shots (`UpdateBlockCollisions` 767 to 1285 in
/// `Container`). One that kills (29) lets both pass (204 to 722).
#[test]
fn unseen_containers_stop_only_balls() {
    let is_hurt = |block: i32, kind: &'static str| {
        let duel = Duel {
            weapon: vec![
                ("WeaponType", text(kind)),
                ("ProjectileVelocity", number(2000.0)),
                ("ProjectileGravityScale", number(0.0)),
            ],
            map: vec![contained(block, BETWEEN)],
            ..Duel::default()
        };
        let (moments, _) = duel.play(100);
        assert!(!shots(&moments).is_empty(), "{block} {kind}");
        moments.last().is_some_and(|moment| moment.health < 1.0)
    };
    let found = [29, 31].map(|block| ["HITSCAN", "PROJECTILE"].map(|kind| is_hurt(block, kind)));
    assert_eq!(found, [[true, true], [true, false]]);
}

/// A container that kills takes away a bot that falls into it, but not once the player is out of the world, because it asks for the player first (`AB_M_BOT` 51572 to 51740).
/// A `Kill_Block` always does it (51143 to 51241).
#[test]
fn containers_do_not_kill_without_a_player() {
    let below = [[500.0, 500.0, 0.0], [10.0, 10.0, 0.5]];
    let block = vec![
        (
            "Objects",
            Value::Strs(vec![
                "/Game/Aimbeast/Editor/Blocks/Kill_Block.Kill_Block_C".into(),
            ]),
        ),
        things("ObjectsTransform", &[(below[0], below[1])]),
    ];
    let is_left = |mut map: Vec<NamedValue>, height: f32| {
        map.push(things(
            "PSpawnPointsTransform",
            &[([0.0, 0.0, height], [1.0; 3])],
        ));
        let duel = Duel {
            bot: vec![("GravityScale", number(1.0))],
            map,
            ..Duel::default()
        };
        let (moments, _) = duel.play(150);
        let bots = moments
            .last()
            .map(|moment| moment.bots.iter().flatten().count());
        bots.expect("it is played") > 0
    };
    let container = || vec![contained(29, below)];
    let far = -1_048_600.0;
    assert_eq!(
        [PLAYER[2], far].map(|height| is_left(container(), height)),
        [false, true]
    );
    assert_eq!(
        [PLAYER[2], far].map(|height| is_left(block.clone(), height)),
        [false, false]
    );
}

/// Returns how many bots with a file are there at last, if the only bot of the list has some weights and two should be there.
fn seen_in_rounds(weights: &[f32], spawning: Vec<NamedValue>) -> usize {
    let mut scenario = vec![
        ("CycleBotProfiles?", Value::Bool(true)),
        ("BotNumber", Value::Int(2)),
        ("BotsWeight", Value::Floats(weights.to_vec())),
        ("DisableSpawnOverlapProtection?", Value::Bool(true)),
    ];
    scenario.extend(spawning);
    let duel = Duel {
        scenario,
        ..Duel::default()
    };
    let (moments, _) = duel.play(60);
    let last = moments.last().expect("it is played");
    last.bots.iter().flatten().count()
}

/// With more weights than bots, no other round begins after the first one, and the run does not end with it either. The next bots have no file, so nobody sees them (`Spawn AI` 2027 to
/// 2702).
#[test]
fn rounds_with_too_many_weights_never_end() {
    assert_eq!(seen_in_rounds(&[1.0], Vec::new()), 2);
    assert_eq!(seen_in_rounds(&[1.0, 1.0], Vec::new()), 1);
    let ends = || vec![("OnBotCycleFinished", text("END SESSION"))];
    assert_eq!(seen_in_rounds(&[1.0], ends()), 0);
    assert_eq!(seen_in_rounds(&[1.0, 1.0], ends()), 1);
}

/// The player appears exactly at the spawn point, also if the feet or even the middle of the body are in a block there (`Main_GI` 66677).
#[test]
fn players_start_in_the_ground() {
    let block = "/Game/Aimbeast/Editor/Blocks/SM_Cube_1x1.SM_Cube_1x1_C";
    let map = |height: f32, thick: f32| {
        vec![
            ("Objects", Value::Strs(vec![block.into()])),
            things(
                "ObjectsTransform",
                &[([-200.0, 200.0, height], [4.0, 4.0, thick])],
            ),
        ]
    };
    let maps = [
        Vec::new(),
        map(550.0, 4.0),
        map(620.0, 4.0),
        map(1005.0, 0.1),
    ];
    let [free, low, high, thin] = maps.map(|map| {
        let duel = Duel {
            map,
            ..Duel::default()
        };
        let (moments, _) = duel.play(1);
        moments.first().and_then(|moment| moment.eyes)
    });
    assert!(free.is_some());
    assert_eq!([low, high, thin], [free; 3]);
}

/// In a map without a spawn point, the player starts 100 cm above its middle, and the bots play as always (`Main_GI` 66192 to 66677).
#[test]
fn players_start_without_a_spawn_point() {
    let [with, without] = [vec![], vec!["PSpawnPoints", "PSpawnPointsTransform"]].map(|lacks| {
        let duel = Duel {
            lacks,
            ..Duel::default()
        };
        let (moments, _) = duel.play(60);
        assert!(!shots(&moments).is_empty());
        let eyes = moments.first().and_then(|moment| moment.eyes);
        eyes.expect("the player is there")
    });
    let [x, y, z] = PLAYER;
    let [aside, along, above] = without;
    assert_eq!([aside + x, along + y, above + z - 100.0], with);
}

/// A death takes the player to a spawn point, and without one the player goes on falling where they are (`AB_C_Trainer` 65734 to 65963).
#[test]
fn deaths_only_lead_to_spawn_points() {
    let [with, without] = [vec![], vec!["PSpawnPoints", "PSpawnPointsTransform"]].map(|lacks| {
        let duel = Duel {
            weapon: vec![("BodyDamage", number(1000.0))],
            player: vec![("GravityScale", number(1.0))],
            scenario: vec![("GravityMultiplier", number(1.0))],
            lacks,
            ..Duel::default()
        };
        let (moments, _) = duel.play(60);
        let first = moments.iter().position(|moment| moment.deaths > 0);
        let first = first.expect("the player dies");
        let height = |moment: &Moment| moment.eyes.expect("the player is there")[2];
        height(&moments[first]) - height(&moments[first - 1])
    });
    assert!(with > 0.0 && without < 0.0, "{with} {without}");
}

/// Nobody knows where the shots of a human begin, so it does not shoot, and the scene says that.
#[test]
fn scenes_say_that_humans_do_not_shoot() {
    let duel = Duel {
        bot: vec![("BotType", text("HUMAN"))],
        ..Duel::default()
    };
    let (moments, scene) = duel.play(200);
    assert!(shots(&moments).is_empty());
    assert!(scene.unplayed.iter().any(|it| it.contains("HUMAN")));
    let (_, scene) = Duel::default().play(1);
    assert!(scene.unplayed.is_empty(), "{:?}", scene.unplayed);
}

/// A bot with an angle of 0 and without any control in the air only walks on a block if the direction out of that leads up by exactly 1 with the numbers of the game
/// (0x1429fd320 and 0x142b5e400). It does on a block that is turned by half a turn with a tiny error, as in "FMSS RENOVATED". On one that is turned by 35 degrees, it soon only slides on
/// with its first speed, although both are level.
#[test]
fn bots_without_slopes_walk_where_the_game_lets_them() {
    let half = 17.5_f64.to_radians();
    let around = [0.0, 0.0, half.sine() as f32, half.cosine() as f32];
    let askew = [
        4.768_370_2e-7,
        -2.384_179_5e-7,
        0.999_999_94,
        3.576_279_8e-7,
    ];
    for (turn, walks) in [(askew, true), (around, false)] {
        let duel = Duel {
            bot: vec![
                ("CanShoot?", Value::Bool(false)),
                ("EnableBotMovement?", Value::Bool(true)),
                ("SpawnInAir?", Value::Bool(false)),
                ("GravityScale", number(2.2)),
                ("MovementSpeed", number(500.0)),
                ("MovementAcceleration", number(8000.0)),
                ("MaxWalkableFloorAngle", number(0.0)),
                ("AirControl", number(0.0)),
                ("MovementProfilesType", text("LEGACY")),
                ("MovementProfilesCount", number(1.0)),
                ("MovementProfile01", text("Go")),
            ],
            floor: Some(turn),
            ..Duel::default()
        };
        let (moments, _) = duel.play(120);
        let bots = moments
            .iter()
            .filter_map(|it| it.bots.iter().flatten().next());
        let places: Vec<_> = bots.map(|bot| bot.place).collect();
        let steps = places.windows(2).skip(60);
        let steps = steps.map(|it| (it[1][0] - it[0][0]).hypot(it[1][1] - it[0][1]));
        let picture = SIMULATION.play.frames() as f64 * SIMULATION.play.beat;
        let slowest = f64::from(steps.fold(f32::INFINITY, f32::min)) / picture;
        assert_eq!(slowest > 450.0, walks, "{turn:?}: {slowest}");
    }
}

/// Of two bots, one lives on when a run begins again: it keeps its health and shoots before the first bot of the new run can, whose delay is 1 s. Then it gets a new life like any other (`Reset Bots Pool` 344 to 757 in
/// `AI_Spawner_Manager`, `Respawn Bot At Location & Initiate` in `AB_M_BOT`).
#[test]
fn bots_that_live_on_still_shoot() {
    let duel = Duel {
        scenario: vec![
            ("BotNumber", Value::Int(2)),
            ("CustomSpawnDelay?", Value::Bool(true)),
            ("CustomSpawnDelay", number(1.0)),
            ("CustomSpawnDelayMax", number(1.0)),
            ("DisableSpawnOverlapProtection?", Value::Bool(true)),
        ],
        ..Duel::default()
    };
    let (first, _) = duel.play(180);
    let (moments, _) = duel.play_runs(&[180, 180, 180]);
    assert_eq!(moments[..first.len()], first[..]);
    let there = |moment: &Moment| moment.bots.iter().flatten().count();
    for begin in [181, 362] {
        assert_eq!(there(&moments[begin - 1]), 2);
        assert_eq!((moments[begin].time, there(&moments[begin])), (0.0, 1));
        assert_eq!(moments[begin].health, 1.0);
        let early = &moments[begin..begin + 58];
        assert!(early.iter().all(|moment| there(moment) == 1));
        assert!(!shots(early).is_empty());
        let mut later = moments[begin..begin + 180].iter();
        assert!(later.any(|moment| there(moment) == 2));
    }
}
