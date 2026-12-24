//! Compares how hits slow bots down with a recording of the game.

use crate::file::format::Value;
use crate::file::parts::number;
use crate::recorded::STEP;
use crate::recorded::changes;
use crate::recorded::read_weapon;
use contracts::model::profiles::Slowdown;
use support::recorded::Finding;
use support::recorded::Known;
use support::recorded::Table;
use support::recorded::compare;

/// A slow-down takes the same speed away for the same time, and the last one counts. AimPort
/// reports what differs for bots that crouch.
#[test]
fn slow_downs_are_the_same() {
    let known = [Known {
        reason: "a slow-down for no time lasts for one step, which nobody notices",
        has: |row| row.text("what happens").contains(" for 0 s"),
    }];
    Table::read("aimbeast/speeds").check(&known, 12, |row| {
        let cell = row.text("what happens");
        if !cell
            .split(", ")
            .all(|it| it.starts_with("slow") || it.starts_with(char::is_numeric))
        {
            return Finding::NoRule;
        }
        let speed = row.number("MovementSpeed");
        let mut found = vec![[0.0, speed]];
        let mut end = None;
        for hit in slow_hits(cell) {
            found.extend(end.filter(|end| *end < hit.time).map(|end| [end, speed]));
            let now = speed * hit.part;
            if found.last().is_none_or(|[_, last]| *last != now) {
                found.push([hit.time, now]);
            }
            end = Some(hit.time + hit.duration.max(STEP));
        }
        found.extend(end.map(|end| [end, speed]));
        let expected = changes(row.text("changes"));
        let expected = expected
            .iter()
            .flat_map(|(time, speed)| [*time, speed.parse().expect("it is a speed")]);
        compare(&found.concat(), &expected.collect::<Vec<_>>())
    });
}

/// A hit that slows a bot down, as AimPort reads it.
struct SlowHit {
    /// When it happens.
    time: f64,
    /// Part of the speed that is left.
    part: f64,
    /// How long that lasts.
    duration: f64,
}

/// Reads hits such as `slow 0.5 for 1 s at 0.5, 1 and 1.5, slow 0.8 for 0.3 s at 1`.
fn slow_hits(cell: &str) -> Vec<SlowHit> {
    let mut hits = Vec::new();
    for hit in cell.split("slow ").skip(1) {
        let numbers = hit
            .split([' ', ','])
            .filter_map(|word| word.parse::<f64>().ok());
        let numbers: Vec<_> = numbers.collect();
        let weapon = read_weapon(vec![
            ("SlowEnemyOnHit?", Value::Bool(true)),
            ("SlowEnemyOnHitAmount", number(numbers[0])),
            ("SlowEnemyOnHitDuration", number(numbers[1])),
        ]);
        let Some(Slowdown::Steady {
            part,
            time: duration,
        }) = weapon.value.slowdown
        else {
            continue;
        };
        let times = numbers[2..].iter();
        hits.extend(times.map(|time| SlowHit {
            time: *time,
            part,
            duration,
        }));
    }
    hits
}
