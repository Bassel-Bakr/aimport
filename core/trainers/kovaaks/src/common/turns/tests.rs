//! Compares the turns of the keys with those of the game.

use super::*;
use crate::file::kinds::DODGE;
use crate::recorded::{Cells, Table, compare_equal, drawn, shown};

/// A bot holds its keys for jumping and crouching in turns, and starts with the one for jumping.
#[test]
fn keys_take_turns() {
    Table::read("c011_turns").check(&[], 0, |row| {
        let dodge = row.settings(&DODGE, &[("AlterateJumpCrouchInput", "true")]);
        let turns = turns(&dodge).expect("the keys take turns");
        let dice = row.dice()[0];
        let keys = match row.text("StandStillUntilHurt") {
            "waits, not hurt" => ["no", "no"],
            _ => ["jump", "crouch"],
        };
        let hold = |key, swing| format!("{key} {}", shown(drawn(swing, dice)));
        let pause = (drawn(turns.pause, dice) > 0.0).then(|| hold("pause", turns.pause));
        let round = [
            Some(hold(keys[0], turns.there)),
            pause.clone(),
            Some(hold(keys[1], turns.back)),
            pause,
        ];
        let expected: Vec<_> = row.text("steps").split(" | ").map(step).collect();
        let found = round.into_iter().flatten().cycle();
        compare_equal(found.take(expected.len()).collect(), expected)
    });
}

/// Returns the key that is pressed in a step of a bot, or the pause, and how long that lasts.
fn step(text: &str) -> String {
    let key = if text.contains("jump pressed") {
        "jump"
    } else if text.contains("crouch pressed") {
        "crouch"
    } else if text.contains("pause") {
        "pause"
    } else {
        "no"
    };
    let time = text.rsplit(' ').next().unwrap_or_default();
    format!("{key} {time}")
}
