//! Compares the angles of a spread with those of the game.

use super::*;
use crate::recorded::{Table, compare};

/// The spread of the first shot and after many shots is as in the game. The table has about 60
/// frames in a second, and a whole number of them between two shots.
#[test]
fn spread_grows_with_each_shot() {
    Table::read("c003_spread_shots").check(&[], 0, |row| {
        let growth = Growth::read(row.text("growth"));
        let angles = row.numbers("angles");
        let pause = row.number("TimeBetweenShots");
        let frame = pause / (pause * 60.0).round().max(1.0);
        let last = growth.last(pause, frame);
        compare(&[growth.first(), last], &[angles[0], angles[7]])
    });
}
