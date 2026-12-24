//! Compares the distance that bots keep with a recording of the game.

use crate::file::format::Value;
use crate::file::schema::BOT;
use crate::recorded::Records;
use crate::recorded::changes;
use crate::recorded::read_pattern;
use support::recorded::Finding;
use support::recorded::Table;
use support::recorded::compare_equal;

/// A bot comes back to the distance that it keeps. What it does within that changes as soon as it
/// has left it once, which no row says.
#[test]
fn bots_keep_the_same_distance() {
    Table::read("aimbeast/distances").check(&[], 20, |row| {
        let ends = ["DistanceFromPlayerMin", "DistanceFromPlayerMax"];
        let mut records = row.records(&BOT, &ends);
        records.push(("KeepDistanceFromPlayer?", Value::Bool(true)));
        records.push(("DisableWallDetection?", Value::Bool(false)));
        let distance = read_pattern(records, Vec::new()).value.distance;
        let distance = distance.expect("the bot keeps a distance");
        let [x, y, z] = row.point("place of the player").axes();
        let now = x.hypot(y).hypot(z);
        let found = if now < distance.min {
            "Back"
        } else if now > distance.max {
            "Forward"
        } else {
            return Finding::NoRule;
        };
        let all = changes(row.text("changes of its way"));
        let mut later = all
            .iter()
            .skip_while(|(time, _)| *time < 0.06 && all.len() > 1);
        let way = later.find(|(_, way)| *way != "None");
        compare_equal(found, way.map_or("None", |(_, way)| way))
    });
}
