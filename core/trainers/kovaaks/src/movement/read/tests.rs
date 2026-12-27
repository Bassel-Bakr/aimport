//! Compares the movement of characters with what the game does.

use super::*;
use crate::file::kinds::CHARACTER;
use crate::recorded::{Cells, Finding, Known, Row, Table, compare, compare_within};
use contracts::scenario::profiles::Half;
use physics::PHYSICS;

use physics::heights::dice::Dice;
use physics::obstacles::Outline;
use physics::walking::{Body, Climb, Walls};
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

/// What a press of the jump key does depends on where the body is and on what it did before.
#[test]
fn jump_key_must_be_new() {
    let ground = Known {
        reason: "a key that is still held at the landing does not count there, which makes the \
                 jumps of most bots a few percent rarer and depends on the whole flight",
        has: |row| {
            let keys = ["AllowBufferedJumps", "place", "jump key", "crouch key"];
            let is_released = keys.map(|key| row.text(key)) == ["false", "air", "up", "up"];
            is_released && row.number("ground key used") == 1.0
        },
    };
    Table::read("c011_jumps").check(&[ground], 160, |row| {
        let keys = [
            ("JumpVelocity", "800"),
            ("AirJumpVelocity", "700"),
            ("AirJumpCount", "2"),
        ];
        let movement = read(&row.settings(&CHARACTER, &keys));
        let is_on_ground = row.text("place") == "ground";
        let is_held = row.text("jump key") == "held";
        let used = row.number(if is_on_ground {
            "ground key used"
        } else {
            "air key used"
        }) == 1.0;
        let left = row.number("air jumps left");
        let has_rule = row.text("crouch key") == "up" && row.number("AirJumpExtraControl") == 0.0;
        if !has_rule {
            return Finding::NoRule;
        }
        let may_jump = is_on_ground || left > 0.0;
        let speed = match movement.air_jumps {
            Some(air) if !is_on_ground => air.speed,
            _ => movement.jump_speed.max,
        };
        let jumps = is_held && !used && may_jump;
        let up = if jumps { speed } else { 0.0 };
        let left = if jumps && !is_on_ground {
            left - 1.0
        } else {
            left
        };
        let key = key_after(row, jumps && !movement.keeps_jumping);
        let velocity = row
            .text("jump (velocity)")
            .split(' ')
            .next()
            .unwrap_or_default();
        let velocity = velocity.rsplit(',').next().and_then(parse_signed);
        compare(
            &[up, left, key],
            &[
                velocity.unwrap_or_default(),
                row.number("air jumps left after"),
                row.number("ground key used after"),
            ],
        )
    });
}

/// Returns 1 if the jump key has no effect on the ground until it is released, and else 0. A jump
/// may have used it up. The neutral scenario only asks whether it was released.
fn key_after(row: &Row, uses_up: bool) -> f64 {
    let is_used = row.text("jump key") == "held" && row.number("ground key used") == 1.0;
    f64::from(u8::from(is_used || uses_up))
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

/// The same for flights along the view. Each second, the engine takes 15% of their speed and turns 15% of it to the keys,
/// for which the neutral scenario has no numbers. With both, these rows would come out exactly.
const GAP_WITH_DRAG: f64 = 0.05;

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
        climb.step(movement, None, None, [f64::MIN, f64::MAX], now, &mut dice);
        let walls = Walls {
            near: &[] as &[Outline],
            others: &[],
            radius: 1.0,
            reach: 1.0,
        };
        body.go(
            movement,
            [0.0, aside],
            [[1.0, 0.0], [0.0, 1.0]],
            false,
            walls,
        );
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

/// Characters that fall, float and fly change their speed like in the game.
#[test]
fn keys_change_the_speed_in_the_air_like_in_the_game() {
    Table::read("c100_movement").check(&[], 0, |row| {
        let movement = read(&row.settings(&CHARACTER, &[]));
        let [aside, up] = speeds(row, &movement);
        let level = gap(&aside, row.text("speed to the right each half a second")) / movement.speed;
        let highest = movement.flight.map(|it| it.up_speed.max(it.down_speed));
        let rise = highest.map(|most| gap(&up, row.text("speed up each half a second")) / most);
        let has_drag = row.text("FlightObeysPitch") == "true";
        let limit = if has_drag { GAP_WITH_DRAG } else { GAP };
        compare_within(limit, &[level, rise.unwrap_or_default()], &[0.0; 2])
    });
}
