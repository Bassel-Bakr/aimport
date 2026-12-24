//! Compares which walls turn bots around with a recording of the game.

use crate::file::format::Value;
use crate::file::parts::number;
use crate::recorded::read_pattern;
use support::recorded::Finding;
use support::recorded::Table;

/// How far a bot looks for walls in each direction.
const RANGES: [&str; 4] = [
    "Left Wall Detection Range",
    "Right Wall Detection Range",
    "Forward Wall Detection Range",
    "Back Wall Detection Range",
];

/// A wall that is always 30 cm away only turns a bot around before its own time of 0.6 s if it counts as close.
#[test]
fn walls_are_close() {
    Table::read("aimbeast/walls").check(&[], 30, |row| {
        if row.text("distances") != "0:30 6:30" {
            return Finding::NoRule;
        }
        let range = row.number("Wall Detection Range of each side");
        let mut bot: Vec<_> = RANGES.iter().map(|key| (*key, number(range))).collect();
        let share = "Wall Detection Horizontal Force Swap Threshold";
        bot.push((share, number(row.number(share))));
        bot.push(("DisableWallDetection?", Value::Bool(false)));
        let walls = read_pattern(bot, Vec::new()).value.walls;
        let turns = row.text("changes of its way").split(' ').nth(1);
        let time = turns.and_then(|turn| turn.split_once(':')?.0.parse().ok());
        let is_early = time.is_some_and(|time: f64| time < 0.6);
        if walls.is_some_and(|walls| walls.gap > 30.0) == is_early {
            Finding::Same
        } else {
            Finding::Different(format!("{walls:?}"))
        }
    });
}
