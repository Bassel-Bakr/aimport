//! Compares flights by the own times of a bot with recordings of the game.

use super::*;
use crate::file::files::Purpose;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, text};
use crate::file::presets::BOT_RECORDS;
use crate::file::schema::BOT;
use crate::recorded::{NAME, Records, both, file, with_files, with_files_for};
use contracts::scenario::profiles::Head;
use geometry::solid::{Shape as Form, Solid, Surface};
use geometry::space::{Point, Rotation};
use physics::PHYSICS;
use physics::heights::dice::Dice;
use physics::obstacles::Obstacles;
use simulation::SIMULATION;
use support::recorded::{Known, Row, Table, compare_within};

/// The settings of a bot in the table.
const SETTINGS: [&str; 32] = [
    "BotType",
    "MinimumDistanceThreshold",
    "ForceFullMovement?",
    "FlySpeedScaledAccelerationDeceleration",
    "FlyAvoidRepeatingDodgeDirections",
    "FlyForcedUD?",
    "FlyIgnoreWallDetection",
    "FlyPauseSwap",
    "FlyPauseTimeMin",
    "FlyPauseTimeMax",
    "WallDetectionUpRange",
    "WallDetectionDownRange",
    "CapsuleHideHead?",
    "CapsuleHeadVerticalOffset",
    "FlyUpWeight",
    "FlyUpMinTime",
    "FlyUpMaxTime",
    "FlyUpSpeed",
    "FlyUpMaxSpeed",
    "FlyUpSpeedRandomize?",
    "FlyUpSpeedRandomizeBehaviour",
    "FlyUpAcceleration",
    "FlyUpDeceleration",
    "FlyDownWeight",
    "FlyDownMinTime",
    "FlyDownMaxTime",
    "FlyDownSpeed",
    "FlyDownMaxSpeed",
    "FlyDownSpeedRandomize?",
    "FlyDownSpeedRandomizeBehaviour",
    "FlyDownAcceleration",
    "FlyDownDeceleration",
];

/// The body of a bot that is a ball.
const BALL: Hitbox = Hitbox {
    shape: Shape::Sphere,
    radius: 50.0,
    height: 100.0,
    head: None,
    only_headshots: false,
};

/// How far a height may be from the table, which has a frame more or less for a time that ends between two of them.
const CLOSE: f64 = 1.5;

/// Returns the body of a bot in the table.
fn hitbox(row: &Row<'_>) -> Hitbox {
    let half = row.number("half its height");
    let (shape, radius) = match row.text("BotType") {
        "SPHERE" => (Shape::Sphere, half),
        "BOX" => (Shape::Box, half),
        _ => (Shape::Cylinder, 28.0),
    };
    let head = Head {
        radius: 15.75,
        offset: row.number("CapsuleHeadVerticalOffset") * 0.28 + 15.75,
    };
    Hitbox {
        shape,
        radius,
        height: 2.0 * half,
        head: (shape == Shape::Cylinder && !row.is_on("CapsuleHideHead?")).then_some(head),
        only_headshots: false,
    }
}

/// Returns a floor and a ceiling at two heights.
fn room([floor, ceiling]: [f64; 2]) -> Obstacles {
    let solids = [floor - 500.0, ceiling + 500.0].map(|height| Solid {
        shape: Form::Box,
        position: Point::new(0.0, 0.0, height),
        rotation: Rotation::default(),
        size: Point::new(1000.0, 1000.0, 1000.0),
        surface: Surface::Wall,
    });
    Obstacles::new(&solids)
}

/// How long a step of the table is.
const STEP: f64 = 1.0 / 960.0;

/// How many steps before the first direction of a bot the table begins.
const EARLY: usize = 3;

/// Lets a bot take a step in the order of the table: it looks up and down, flies, and then does what its delays and its timer are for that are over. A run has the
/// order of the engine instead ([`Wings::step`]). The table only has what the Blueprint does, so it leaves out the update that the engine sends as the time line begins (0x143073010). Nobody tells the
/// flight where it is before that, so its first step leads nowhere here too. Returns its height then.
fn step(wings: &mut Wings, room: &Obstacles, height: f64, now: f64, dice: &mut Dice) -> f64 {
    wings.look(room, None, Point::new(0.0, 0.0, height));
    for rule in wings.looks(height) {
        wings.run(*rule, now, dice);
        wings.settle(now, dice);
    }
    wings.begin_frame();
    let flown = wings.fly(height, 1.0, now, dice).unwrap_or(height);
    let delays = wings.count_down(STEP).into_iter().enumerate();
    for (number, _) in delays.filter(|it| it.1) {
        wings.go_on(number, now, dice);
        wings.settle(now, dice);
    }
    if now + PHYSICS.heights.soon >= wings.end() {
        wings.end_timer(now, dice);
        wings.settle(now, dice);
    }
    flown
}

/// Returns how high a bot is after each 0.1 s, as often as the table says.
fn heights(wings: Wings, room: &Obstacles, seed: u64, count: usize) -> Vec<f64> {
    let (mut wings, mut dice) = (wings.with_frames(STEP), Dice(seed));
    let (mut now, mut height) = (0.0, 0.0);
    wings.begin(now, &mut dice);
    while wings.end() == f64::INFINITY {
        now += STEP;
        height = step(&mut wings, room, height, now, &mut dice);
    }
    let each = (0.1 / STEP).round() as usize;
    let mut fly = |number: usize| {
        height = step(
            &mut wings,
            room,
            height,
            now + number as f64 * STEP,
            &mut dice,
        );
        height
    };
    let all: Vec<_> = (1..=count * each - EARLY).map(&mut fly).collect();
    (1..=count)
        .map(|part| all[part * each - EARLY - 1])
        .collect()
}

/// With the same random numbers, each bot is as high as in the game all the time, whatever its body is and however it
/// chooses, pauses and turns around.
#[test]
fn bots_fly_like_in_the_game() {
    let known = [
        Known {
            reason: "the numbers of the table have 53 bits, but the game draws one of 32,768, and so close to the floor each step draws one",
            has: |row| row.text("seed") == "703" && row.text("BotType") != "BOX",
        },
        Known {
            reason: "the numbers of the table have 53 bits, by which three steps of 1/960 s are over with the third one after a pause too close to the floor, but with those of the game with the fourth one (AB_M_BOT 4443, 0x1408416d0)",
            has: |row| row.text("seed") == "706" && row.text("BotType") != "BOX",
        },
    ];
    Table::read("aimbeast/flights").check(&known, 0, |row| {
        let mut records = row.records(&BOT, &SETTINGS);
        records.extend([
            ("GameVersion", number(2.2)),
            ("EnableBotMovement?", Value::Bool(true)),
        ]);
        let bot = [file(&BOT, records)];
        let wings = with_files(&bot, |files| {
            wings(&files.load(&BOT, &BOT_RECORDS, NAME), &hitbox(row))
        });
        let room = room(["floor", "ceiling"].map(|name| row.number(name)));
        let expected = row.text("heights").split(' ');
        let expected = expected.map(|cell| cell.parse().expect("it is a height"));
        let expected: Vec<f64> = expected.collect();
        let seed = row.number("seed") as u64;
        compare_within(
            CLOSE,
            &heights(wings, &room, seed, expected.len()),
            &expected,
        )
    });
}

/// With the switch, a bot keeps what the speed of its flight leaves of its whole speed: `sqrt(speed² - v²)`, or nothing, after each step
/// (`Update Movement Speed` 27 to 1739). Without it, it always keeps all. The speed of the flight grows as in `Update Fly V2 Acceleration` (971 and 1953 to 2843), in numbers of 32 bits, until it flies
/// 360 cm/s. In the frame in which it begins, it does so twice (AB_M_BOT 77934, 0x143073010).
#[test]
fn flights_take_their_part_of_the_speed() {
    let cases = [(true, false), (true, true), (false, false)];
    for (normalizes, is_scaled) in cases {
        let bot = [file(
            &BOT,
            vec![
                ("GameVersion", number(2.2)),
                ("DisableWallDetection?", Value::Bool(true)),
                ("FlyNormalizeMovementSpeed", Value::Bool(normalizes)),
                (
                    "FlySpeedScaledAccelerationDeceleration",
                    Value::Bool(is_scaled),
                ),
                ("FlyUpWeight", number(1.0)),
                ("FlyDownWeight", number(0.0)),
                ("FlyUpMinTime", number(5.0)),
                ("FlyUpMaxTime", number(5.0)),
                ("FlyUpSpeed", number(360.0)),
                ("FlyUpAcceleration", number(500.0)),
            ],
        )];
        let mut wings = with_files(&bot, |files| {
            wings(&files.load(&BOT, &BOT_RECORDS, NAME), &BALL)
        });
        let mut dice = Dice(1);
        wings.begin(0.0, &mut dice);
        let (mut height, mut share, mut own) = (0.0, 0.0_f32, 0.0_f32);
        let frame = SIMULATION.play.beat as f32;
        let count = (2.0 / SIMULATION.play.beat).round() as usize;
        for number in 1..=count {
            let place = Point::new(0.0, 0.0, height);
            let next = wings.step(
                &Obstacles::default(),
                place,
                number as f64 * SIMULATION.play.beat,
                &mut dice,
            );
            let steps = match (next != height, height == 0.0) {
                (true, true) => 2,
                (is_flying, _) => usize::from(is_flying),
            };
            for _ in 0..steps {
                own += (frame * 500.0).min(360.0 - own);
                share += (frame * (500.0 / 1000.0 * 2.0)).min(1.0 - share);
            }
            height = next;
            let flown = if is_scaled { own } else { 360.0 * share };
            let expected = if normalizes {
                (450.0_f32 * 450.0 - flown * flown).sqrt()
            } else {
                450.0
            };
            let found = wings.level(450.0);
            assert_eq!(found, f64::from(expected), "{number}");
        }
        assert_eq!([own, share], [360.0, 1.0]);
    }
}

/// A ceiling turns a bot around if it is less than 50 cm away and its look meets it. That of a bot from before version 1.9 ends 19 times
/// half its size from it (offsets 52340, 53268, 53533 and 54398), so a ball of 4 cm only sees 38 cm.
#[test]
fn old_bots_only_turn_at_what_they_see() {
    let tiny = Hitbox {
        radius: 2.0,
        height: 4.0,
        ..BALL
    };
    for (version, way) in [(2.2, 50.0), (1.8, 38.0)] {
        let mut records = vec![
            ("GameVersion", number(version)),
            ("EnableBotMovement?", Value::Bool(true)),
            ("FlyUpWeight", number(1.0)),
            ("FlyDownWeight", number(0.0)),
        ];
        records.extend(both(["FlyUpMinTime", "FlyUpMaxTime"], 60.0));
        records.extend(both(["FlyDownMinTime", "FlyDownMaxTime"], 60.0));
        records.extend(both(["FlyUpSpeed", "FlyDownSpeed"], 100.0));
        records.extend(both(["FlyUpAcceleration", "FlyDownAcceleration"], 1e5));
        records.extend(both(["FlyUpDeceleration", "FlyDownDeceleration"], 1e5));
        let bot = [file(&BOT, records)];
        let mut wings = with_files(&bot, |files| {
            wings(&files.load(&BOT, &BOT_RECORDS, NAME), &tiny)
        });
        let room = room([-1000.0, 200.0]);
        let mut dice = Dice(1);
        wings.begin(0.0, &mut dice);
        let (mut height, mut highest) = (0.0, 0.0);
        for number in 1..=(4.0 / SIMULATION.play.beat).round() as usize {
            height = wings.step(
                &room,
                Point::new(0.0, 0.0, height),
                number as f64 * SIMULATION.play.beat,
                &mut dice,
            );
            highest = f64::max(highest, height);
        }
        let expected = 200.0 - 2.0 - way;
        assert!(
            (highest - expected).abs() < 3.0,
            "{version}: {highest}, {expected}"
        );
    }
}

/// A bot that does not look for floors and ceilings flies through them, and so does one whose looks have no length: the engine casts none that is not longer than 1e-8 cm (0x142b4e7f0).
#[test]
fn blind_bots_fly_through_floors() {
    let lowest = |is_blind: bool, range: f64| {
        let mut records = vec![
            ("EnableBotMovement?", Value::Bool(true)),
            ("DisableWallDetection?", Value::Bool(is_blind)),
            ("GameVersion", number(2.2)),
            ("FlyDownWeight", number(1.0)),
            ("FlyUpWeight", number(0.0)),
        ];
        records.extend(both(["FlyDownMinTime", "FlyDownMaxTime"], 60.0));
        records.extend(both(["FlyDownSpeed", "FlyDownMaxSpeed"], 500.0));
        records.extend(both(["FlyDownAcceleration", "FlyDownDeceleration"], 5000.0));
        records.extend(both(
            ["Up Wall Detection Range", "Down Wall Detection Range"],
            range,
        ));
        let body = Hitbox {
            shape: Shape::Sphere,
            radius: 25.0,
            height: 50.0,
            head: None,
            only_headshots: false,
        };
        let bot = [file(&BOT, records)];
        let wings = with_files(&bot, |files| {
            wings(&files.load(&BOT, &BOT_RECORDS, NAME), &body)
        });
        let all = heights(wings, &room([-300.0, 300.0]), 1, 20);
        all.into_iter().fold(0.0, f64::min)
    };
    for (is_blind, range, falls) in [(true, 5.0, true), (false, 0.0, true), (false, 5.0, false)] {
        let found = lowest(is_blind, range);
        assert_eq!(found < -800.0, falls, "{is_blind} {range}: {found}");
        assert!(falls || found >= -273.0, "{is_blind} {range}: {found}");
    }
}

/// A bot whose flight is written in small letters never takes a direction by itself, and events only let it turn, of which nobody hears the first time in a life (AB_M_BOT 24165).
/// With the name of the game, it flies.
#[test]
fn flights_in_small_letters_move_nothing() {
    let flown = |system: &'static str| {
        let records = vec![
            ("Fly System", text(system)),
            ("EnableBotMovement?", Value::Bool(true)),
            ("ForceFullMovement?", Value::Bool(false)),
            ("FlyUpWeight", number(1.0)),
            ("FlyDownWeight", number(0.0)),
            ("FlyUpMinTime", number(100.0)),
            ("FlyUpMaxTime", number(100.0)),
            ("FlyUpSpeed", number(300.0)),
            ("FlyUpAcceleration", number(1000.0)),
        ];
        let mut wings = with_files(&[file(&BOT, records)], |files| {
            wings(&files.load(&BOT, &BOT_RECORDS, NAME), &BALL)
        });
        let (room, dice) = (room([-10_000.0, 10_000.0]), &mut Dice(1));
        let (mut height, mut turns) = (0.0, Vec::new());
        wings.begin(0.0, dice);
        for frame in 1..=960 {
            let now = f64::from(frame) * SIMULATION.play.beat;
            if frame % 480 == 0 {
                turns.push(wings.send(-200.0, now, dice));
                wings.settle(now, dice);
            }
            height = wings.step(&room, Point::new(0.0, 0.0, height), now, dice);
        }
        (height != 0.0, turns)
    };
    assert_eq!(
        ["V2 (LMP)", "v2 (lmp)"].map(flown),
        [(true, vec![true; 2]), (false, vec![false, true])]
    );
}

/// A bot whose flight is written in small letters keeps its own speed also with `FlyNormalizeMovementSpeed`, because the game compares the name in these letters there (AB_M_BOT `Update Movement
/// Speed` 27). With the name of the game, a speed below 0 loses its sign.
#[test]
fn flights_in_small_letters_take_no_part_of_the_speed() {
    let level = |system: &'static str| {
        let records = vec![
            ("Fly System", text(system)),
            ("FlyNormalizeMovementSpeed", Value::Bool(true)),
        ];
        let wings = with_files(&[file(&BOT, records)], |files| {
            wings(&files.load(&BOT, &BOT_RECORDS, NAME), &BALL)
        });
        wings.level(-450.0)
    };
    assert_eq!(["V2 (LMP)", "v2 (lmp)"].map(level), [450.0, -450.0]);
}

/// Returns a ball that flies by its own times, as a run reads its file.
fn flying(records: Vec<NamedValue>) -> Wings {
    let own = vec![
        ("MovementProfilesType", text("LEGACY")),
        ("Fly System", text("V2 (LMP)")),
        ("GameVersion", number(2.0)),
        ("EnableBotMovement?", Value::Bool(true)),
        ("FlyForcedUD?", Value::Bool(false)),
        ("FlyUpMinTime", number(0.5)),
        ("FlyUpMaxTime", number(0.5)),
        ("FlyDownMinTime", number(0.5)),
        ("FlyDownMaxTime", number(0.5)),
    ];
    let bot = [file(&BOT, [own, records].concat())];
    with_files_for(Purpose::Play, &bot, |files| {
        wings(&files.load(&BOT, &BOT_RECORDS, NAME), &BALL)
    })
}

/// The chance of a direction is its weight divided by the sum of both, so two below 0 are as good as two above it (AB_M_BOT 101425 to 101630).
#[test]
fn flights_take_weights_below_zero() {
    let fly = |[up, down]: [f64; 2]| {
        let weights = vec![("FlyUpWeight", number(up)), ("FlyDownWeight", number(down))];
        heights(flying(weights), &room([-10_000.0, 10_000.0]), 3, 40)
    };
    assert_eq!(fly([-1.0, -3.0]), fly([1.0, 3.0]));
    assert_ne!(fly([-1.0, -3.0]), fly([0.0, 0.0]));
}

/// With a range below 0, a bot looks for its ceiling below the highest point of its body, so the floor is one. As soon as it flies, its first step leads below that. The second one of the same frame leads
/// back above the floor, because the lower end of its way is now the higher one and counts first (`Get Wall Detection Vectors New` 3003 to 3263, AB_M_BOT 52204 to 52989, 77934 and `Resolve Next Fly
/// Location` 308, 0x143073010).
#[test]
fn flights_look_the_other_way_with_a_range_below_zero() {
    let first = |range: f64| {
        let mut wings = flying(vec![
            ("Up Wall Detection Range", number(range)),
            ("FlyDownWeight", number(0.0)),
        ]);
        let (room, mut dice) = (room([-100.0, 10_000.0]), Dice(3));
        wings.begin(0.0, &mut dice);
        let mut heights = (1..).map(|number| {
            let now = f64::from(number) * SIMULATION.play.beat;
            wings.step(&room, Point::default(), now, &mut dice)
        });
        heights.find(|height| *height != 0.0)
    };
    assert!(first(200.0).is_some_and(|height| height > 0.0));
    assert_eq!(first(-200.0), Some(-100.0 + BALL.radius + 2.0));
}
