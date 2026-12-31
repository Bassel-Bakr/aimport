//! Compares the movement of characters with what the game does.

use super::*;
use crate::file::kinds::CHARACTER;
use crate::recorded::{Cells, Finding, Row, Table, compare, compare_within};
use contracts::scenario::profiles::Half;
use geometry::maths::Maths;
use physics::PHYSICS;
use physics::drag::brake;

use physics::heights::dice::Dice;
use physics::obstacles::Outline;
use physics::walking::{Body, Climb, Drive, Used, Walls, sight};
use support::settings::parse_signed;

/// The speed depends on the direction, and the way on the bias.
#[test]
fn speed_depends_on_the_direction() {
    Table::read("c008_speed").check(&[], 0, |row| {
        let movement = read(&row.settings(&CHARACTER, &[]));
        let top = if row.number("crouched") == 1.0 {
            movement.crouch_speed
        } else {
            movement.speed
        };
        let directions = movement.directions;
        let factors = [
            directions.sideways,
            directions.back,
            directions.back_sideways,
        ];
        let keys = ["aside", "back", "back and aside"].map(|key| row.number(key));
        let free = ["ahead", "ahead and aside", "no key"].map(|key| row.number(key));
        let part = row.number("key ahead") / row.number("key aside");
        let found = factors.map(|factor| top * factor);
        let parts = [directions.ahead_part, directions.back_part];
        compare(
            &[&found, &[top; 3], &parts[..]].concat(),
            &[&keys, &free, &[part; 2][..]].concat(),
        )
    });
}

/// What the jump key does depends on where the body is, and on what the key was used for since it was last up.
#[test]
fn held_keys_make_jumps() {
    Table::read("c011_jumps").check(&[], 160, |row| {
        let keys = [
            ("JumpVelocity", "800"),
            ("AirJumpVelocity", "700"),
            ("AirJumpCount", "2"),
        ];
        if row.text("crouch key") == "held" || row.number("AirJumpExtraControl") != 0.0 {
            return Finding::NoRule;
        }
        let movement = read(&row.settings(&CHARACTER, &keys));
        let stands = row.text("place") == "ground";
        let is_held = row.text("jump key") == "held";
        let left = row.number("air jumps left");
        let mut used = Used {
            ground: row.number("ground key used") == 1.0,
            air: row.number("air key used") == 1.0,
            counts: true,
            since: 0.0,
            life: 0,
        };
        let works = used.works(&movement, [false, is_held], stands, 1.0);
        let jumps = works && (stands || left > 0.0);
        if jumps {
            used.jump(&movement);
        }
        let speed = match movement.air_jumps {
            Some(air) if !stands => air.speed,
            _ => movement.jump_speed.max,
        };
        let up = if jumps { speed } else { 0.0 };
        let left = if jumps && !stands { left - 1.0 } else { left };
        let velocity = row.text("jump (velocity)").split(' ').next();
        let velocity = velocity.unwrap_or_default().rsplit(',').next();
        compare(
            &[up, left, flag(used.ground), flag(used.air)],
            &[
                velocity.and_then(parse_signed).unwrap_or_default(),
                row.number("air jumps left after"),
                row.number("ground key used after"),
                row.number("air key used after"),
            ],
        )
    });
}

/// Returns a flag as the tables write it.
fn flag(is_set: bool) -> f64 {
    f64::from(u8::from(is_set))
}

/// Returns after how many seconds a character jumps for the first time that holds its jump key from its appearance on, in steps of 0.001 s, which have 32 bits like the frames of the game. The timer after which that key
/// counts runs after the keys of its step (0x141073910).
fn first_jump(settings: &[(&'static str, &'static str)], life: usize) -> f64 {
    let movement = read(&CHARACTER.settings(settings.iter().copied()));
    let mut dice = Dice(1);
    let mut climb = Climb::new(None, &mut dice);
    climb.stands = true;
    climb.hold(true);
    if life > 0 {
        climb.come_back();
    }
    let mut steps = (0_u32..1000).filter(|step| {
        let now = f64::from(*step) * f64::from(0.001_f32);
        let jumps = climb.spring(&movement, now, &mut dice).is_some();
        climb.count(&movement, now);
        jumps
    });
    f64::from(steps.next().expect("it jumps")) / 1000.0
}

/// A character does not jump right after it appeared: the first time not for 0.2 s, and later not before its animation is
/// over.
#[test]
fn nobody_jumps_at_once() {
    let [slow, quick] = ["0.5", "0"].map(|time| [("RespawnAnimationDuration", time)]);
    assert_eq!(first_jump(&slow, 0), 0.201);
    assert_eq!(first_jump(&quick, 1), 0.201);
    assert_eq!(first_jump(&slow, 1), 0.62);
}

/// A hit multiplies the speed in each direction.
#[test]
fn hits_slow_down_each_direction() {
    Table::read("c017_slow_speed").check(&[], 0, |row| {
        let keys = [("StrafeSpeedMult", "0.8"), ("BackSpeedMult", "0.5")];
        let movement = read(&row.settings(&CHARACTER, &keys));
        let directions = movement.directions;
        let factor = match row.text("direction") {
            "aside" => directions.sideways,
            "back" => directions.back,
            "back and aside" => directions.back_sideways,
            _ => 1.0,
        };
        let speed = movement.speed * factor * row.number("factor");
        compare(&[speed], &[row.number("speed")])
    });
}

/// Seconds between two speeds in the table of characters in the air.
const PACE: f64 = 0.5;

/// Largest mean gap between the speeds of a run and those of the game, as a share of the highest speed. With 144 and with
/// 480 frames per second, the game itself is up to 0.013 apart in the rows of the table, and up to 0.022 in nine of ten of
/// 1,000 random falls, where the rounding of a speed decides when friction acts.
const GAP: f64 = 0.02;

/// Returns the keys of a row for the sides and for up and down, each with its first frame.
fn keys(row: &Row) -> Vec<(usize, [f64; 2])> {
    let read = |key: &str| {
        let parts: Vec<f64> = key.split(':').filter_map(parse_signed).collect();
        (parts[0] as usize, [parts[1], parts[2]])
    };
    row.text("keys").split(' ').map(read).collect()
}

/// Plays the keys of a row for a character that never lands. Returns its speeds to the right and up at the times of the
/// table.
fn speeds(row: &Row, movement: &Movement) -> [Vec<f64>; 2] {
    let keys = keys(row);
    let mut dice = Dice(1);
    let (mut body, mut climb) = (Body::new([0.0; 2]), Climb::new(None, &mut dice));
    let each = (PACE / PHYSICS.clock.frame).round() as usize;
    let count = row.text("speed up each half a second").split(' ').count();
    let mut found = [Vec::new(), Vec::new()];
    for frame in 0..count * each {
        let now = frame as f64 * PHYSICS.clock.frame;
        let held = keys.iter().take_while(|(first, _)| *first <= frame).last();
        let [aside, up] = held.map_or([0.0; 2], |(_, keys)| *keys);
        let half = if up < 0.0 { Half::Back } else { Half::There };
        climb.upward.hold((up != 0.0).then_some(half), now);
        if movement.flight.is_none_or(|flight| flight.whole.is_none()) {
            climb.step(movement, None, None, [f64::MIN, f64::MAX], now, &mut dice);
        }
        let walls = Walls {
            near: &[] as &[Outline],
            others: &[],
            radius: 1.0,
            reach: 1.0,
        };
        if movement.flight.is_some_and(|flight| flight.whole.is_some()) {
            let ways = ([0.0, aside, up], sight([1.0, 0.0, 0.0]));
            body.soar(movement, &mut climb, ways, (walls, [f64::MIN, f64::MAX]));
        } else {
            body.go(
                movement,
                [0.0, aside],
                [[1.0, 0.0], [0.0, 1.0]],
                false,
                walls,
            );
        }
        if (frame + 1).is_multiple_of(each) {
            found[0].push(body.speed[1]);
            found[1].push(climb.speed);
        }
    }
    found
}

/// Returns the mean gap between some speeds and those in a cell.
fn gap(found: &[f64], cell: &str) -> f64 {
    let wanted = cell.split(' ').filter_map(parse_signed);
    let gaps = found
        .iter()
        .zip(wanted)
        .map(|(one, other)| (one - other).abs());
    gaps.sum::<f64>() / found.len() as f64
}

/// Characters that fall, float and fly change their speed like in the game. Who flies along the view has the same speed up as to the sides, but none of the rows has a key
/// for that.
#[test]
fn keys_change_the_speed_in_the_air_like_in_the_game() {
    Table::read("c100_movement").check(&[], 0, |row| {
        let movement = read(&row.settings(&CHARACTER, &[]));
        let [aside, up] = speeds(row, &movement);
        let level = gap(&aside, row.text("speed to the right each half a second")) / movement.speed;
        let highest = movement.flight.map(|it| {
            if it.whole.is_some() {
                movement.speed
            } else {
                it.up_speed.max(it.down_speed)
            }
        });
        let rise = highest.map(|most| gap(&up, row.text("speed up each half a second")) / most);
        compare_within(GAP, &[level, rise.unwrap_or_default()], &[0.0; 2])
    });
}

/// Keys of a flight: for how many frames each leads up, down or nowhere.
const FLIGHT: [(usize, f64); 7] = [
    (20, 1.0),
    (12, 0.0),
    (20, 1.0),
    (15, -1.0),
    (30, 0.0),
    (40, 1.0),
    (60, 0.0),
];

/// Returns the speed up of a character in the air after each frame of [`FLIGHT`], like `HandleJump` of the game sets it (0x141060b10
/// without `UseAerialVerticalFriction` and 0x1410620e0 with it, in 3.9.16) before gravity changes it while the character falls. With that friction, there is no
/// gravity in the frame after a key (0x141045c30 and 0x141044200).
fn flown(settings: &Settings) -> Vec<f64> {
    let number = |key| settings.number(key).unwrap_or_default();
    let frame = PHYSICS.clock.frame;
    let pull = number("Gravity") * 800.0 * frame;
    let has_friction = settings.flag("UseAerialVerticalFriction");
    let [turning, stopping] = [
        "AerialVerticalTurningFriction",
        "AerialVerticalBreakingFriction",
    ]
    .map(|key| (number(key) * frame).min(1.0));
    let (mut speed, mut held, mut last) = (0.0, 0.0, 0.0);
    let keys = FLIGHT.iter().flat_map(|&(count, way)| vec![way; count]);
    let step = |way: f64| {
        held = if way == last { held + frame } else { frame };
        last = way;
        let [most, gain] = if way > 0.0 {
            ["FlightVelocityUp", "FlightAccelUp"].map(number)
        } else {
            ["FlightVelocityDown", "FlightAccelDown"].map(number)
        };
        let ahead = way * speed;
        speed = match (has_friction, way == 0.0) {
            (false, true) if pull == 0.0 => 0.0,
            (false, true) => speed,
            (true, true) => speed * (1.0 - stopping),
            (false, false) => way * (held * gain).min(most),
            (true, false) if ahead < 0.0 => {
                way * (ahead * (1.0 - turning) + gain * frame).min(most)
            }
            (true, false) => way * (ahead + gain * frame).min(most),
        };
        if !has_friction || way == 0.0 {
            speed -= pull;
        }
        speed
    };
    keys.map(step).collect()
}

/// Gravity pulls a flying character while it uses no key, and also on its way if it has its own friction up and down. A frame
/// of gravity may lie between the speeds, because the game takes it away after it has set the speed of a key.
#[test]
fn gravity_pulls_flying_characters_like_in_the_game() {
    let own = [
        ["2.45", "false", "0", "0", "2050", "0", "1900", "0"],
        ["0", "false", "0", "0", "500", "400", "1200", "900"],
        ["0.35", "false", "0", "0", "210", "180", "1440", "1440"],
        ["1", "true", "10", "0", "333", "333", "1600", "1600"],
        ["0.3", "true", "100000", "0", "180", "270", "180", "270"],
        ["0.3", "true", "3", "2", "550", "640", "550", "640"],
    ];
    for values in own {
        let keys = [
            "Gravity",
            "UseAerialVerticalFriction",
            "AerialVerticalTurningFriction",
            "AerialVerticalBreakingFriction",
            "FlightVelocityUp",
            "FlightVelocityDown",
            "FlightAccelUp",
            "FlightAccelDown",
        ];
        let settings = keys.into_iter().zip(values);
        let settings = CHARACTER.settings(settings.chain([("IsFlyer", "true")]));
        let movement = read(&settings);
        let mut dice = Dice(1);
        let mut climb = Climb::new(None, &mut dice);
        let ways = FLIGHT.iter().flat_map(|&(count, way)| vec![way; count]);
        let limit = movement.gravity * PHYSICS.clock.frame + 1e-6;
        for (frame, (way, expected)) in ways.zip(flown(&settings)).enumerate() {
            let now = frame as f64 * PHYSICS.clock.frame;
            let half = if way < 0.0 { Half::Back } else { Half::There };
            climb.upward.hold((way != 0.0).then_some(half), now);
            climb.step(&movement, None, None, [f64::MIN, f64::MAX], now, &mut dice);
            let gap = (climb.speed - expected).abs();
            assert!(
                gap <= limit,
                "{values:?} {frame}: {} and {expected}",
                climb.speed
            );
        }
    }
}

/// A character that is too fast slows down in all directions together. A hundredth of its speed may differ if it gets too fast in
/// the middle of a frame.
#[test]
fn drags_brake_in_all_directions() {
    Table::read("c103_drag").check(&[], 0, |row| {
        let movement = read(&row.settings(&CHARACTER, &[]));
        let [before, gains, expected] =
            ["speed before", "acceleration", "speed after"].map(|column| row.numbers(column));
        let gains: Vec<_> = gains
            .iter()
            .map(|gain| gain * PHYSICS.clock.frame)
            .collect();
        let mut body = Body::new([0.0; 2]);
        let mut climb = Climb::new(None, &mut Dice(1));
        body.speed = [before[0] + gains[0], before[1] + gains[1]];
        climb.speed = before[2] + gains[2];
        body.drive = Drive::none([before[0], before[1]]);
        body.drive.gain = [gains[0], gains[1]];
        climb.drive = Drive::none(before[2]);
        climb.drive.gain = gains[2];
        brake(&movement, &mut body, &mut climb);
        let limit = 1.0 + 0.01 * expected[0].hypotenuse(expected[1]).hypotenuse(expected[2]);
        compare_within(
            limit,
            &[body.speed[0], body.speed[1], climb.speed],
            &expected,
        )
    });
}
