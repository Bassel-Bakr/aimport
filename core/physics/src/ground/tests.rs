//! Compares how somebody moves with the instructions of the game.

use super::slip;
use geometry::space::Point;
use support::recorded::{Row, Table, compare_equal};

/// Returns the speed after a frame in numbers of 32 bits.
fn speed(row: &Row) -> [f32; 3] {
    let point = |name: &str| {
        let [x, y, z] = ["x", "y", "z"].map(|axis| row.number(&format!("{name} {axis}")));
        Point::new(x, y, z)
    };
    let (from, way) = (point("place"), point("way"));
    let time = row.number("time of the frame");
    let speed = way * (1.0 / time) + slip(from, from + way, time);
    speed.axes().map(|axis| axis as f32)
}

/// The speed that somebody takes from the way of a frame has the same bits as in the game.
#[test]
fn speeds_are_rounded_like_in_the_game() {
    Table::read("c039_rounding").check(&[], 0, |row| {
        let expected = ["speed x", "speed y", "speed z"].map(|axis| row.number(axis) as f32);
        compare_equal(speed(row), expected)
    });
}

/// A bot whose speed has to be the highest one counts as slow just as often as in the game.
#[test]
fn slow_bots_are_the_same_as_in_the_game() {
    Table::read("c039_rounding").check(&[], 0, |row| {
        let [x, y, z] = speed(row);
        let [most, part] =
            ["highest speed", "BlockedMovementPercent"].map(|key| row.number(key) as f32);
        let limit = most * part;
        let is_slow = x * x + y * y + z * z < limit * limit;
        compare_equal(is_slow, row.is_on("is slow"))
    });
}
