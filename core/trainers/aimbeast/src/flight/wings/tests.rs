//! Compares flights by the own times of a bot with recordings of the game.

use super::*;
use crate::file::format::Value;
use crate::file::parts::number;
use crate::file::presets::BOT_RECORDS;
use crate::file::schema::BOT;
use crate::recorded::{NAME, Records, both, file, with_files};
use contracts::scenario::profiles::Head;
use geometry::solid::{Shape as Form, Solid, Surface};
use geometry::space::{Point, Rotation};
use physics::heights::dice::Dice;
use physics::obstacles::Obstacles;
use simulation::zones::glide::frame;
use support::recorded::{Row, Table, compare_within};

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

/// Returns how high a bot is after each 0.1 s, as often as the table says.
fn heights(mut wings: Wings, room: &Obstacles, seed: u64, count: usize) -> Vec<f64> {
    let mut dice = Dice(seed);
    let mut height = 0.0;
    wings.begin(0.0, &mut dice);
    let each = (0.1 / frame()).round() as usize;
    let mut fly = |number: usize| {
        wings.look(room, Point::new(0.0, 0.0, height));
        let now = number as f64 * frame();
        height = wings.step(height, 1.0, now, &mut dice).height;
        height
    };
    let all: Vec<_> = (1..=count * each).map(&mut fly).collect();
    all.chunks(each).map(|part| part[each - 1]).collect()
}

/// With the same random numbers, each bot is as high as in the game all the time, whatever its body is and however it
/// chooses, pauses and turns around.
#[test]
fn bots_fly_like_in_the_game() {
    Table::read("aimbeast/flights").check(&[], 0, |row| {
        let mut records = row.records(&BOT, &SETTINGS);
        records.push(("GameVersion", number(2.2)));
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
/// (`Update Movement Speed` 27 to 1739). Without it, it always keeps all.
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
        let (mut height, mut fastest) = (0.0, 0.0);
        let count = (2.0 / frame()).round() as usize;
        for number in 1..=count {
            let next = wings.step(height, 1.0, number as f64 * frame(), &mut dice);
            let flown = (next.height - height) / frame();
            height = next.height;
            fastest = f64::max(fastest, flown);
            let expected = if normalizes {
                f64::max(450.0 * 450.0 - flown * flown, 0.0).sqrt()
            } else {
                450.0
            };
            let found = wings.level(450.0);
            assert!(
                (found - expected).abs() < 1e-6,
                "{number}: {found}, {expected}"
            );
        }
        assert!((fastest - 360.0).abs() < 1e-6, "{fastest}");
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
        for number in 1..=(4.0 / frame()).round() as usize {
            wings.look(&room, Point::new(0.0, 0.0, height));
            height = wings
                .step(height, 1.0, number as f64 * frame(), &mut dice)
                .height;
            highest = f64::max(highest, height);
        }
        let expected = 200.0 - 2.0 - way;
        assert!(
            (highest - expected).abs() < 3.0,
            "{version}: {highest}, {expected}"
        );
    }
}

/// A bot that does not look for floors and ceilings flies through them.
#[test]
fn blind_bots_fly_through_floors() {
    let lowest = |is_blind: bool| {
        let mut records = vec![
            ("DisableWallDetection?", Value::Bool(is_blind)),
            ("GameVersion", number(2.2)),
            ("FlyDownWeight", number(1.0)),
            ("FlyUpWeight", number(0.0)),
        ];
        records.extend(both(["FlyDownMinTime", "FlyDownMaxTime"], 60.0));
        records.extend(both(["FlyDownSpeed", "FlyDownMaxSpeed"], 500.0));
        records.extend(both(["FlyDownAcceleration", "FlyDownDeceleration"], 5000.0));
        records.extend(both(
            ["WallDetectionUpRange", "WallDetectionDownRange"],
            5.0,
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
    assert!(lowest(true) < -800.0, "{}", lowest(true));
    assert!(lowest(false) > -273.0, "{}", lowest(false));
}
