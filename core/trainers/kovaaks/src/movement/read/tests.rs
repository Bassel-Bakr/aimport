//! Compares the movement of characters with what the game does.

use super::*;
use crate::file::kinds::CHARACTER;
use crate::recorded::{Cells, Finding, Known, Row, Table, compare};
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
