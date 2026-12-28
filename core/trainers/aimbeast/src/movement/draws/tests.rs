//! Compares the next directions of bots with those of the game.

use super::*;
use crate::file::format::Value;
use crate::file::parts::number;
use crate::file::presets::MOVEMENT_RECORDS;
use crate::file::schema::MOVEMENT;
use crate::recorded::{NAME, file, with_files};
use contracts::scenario::profiles::Half;
use support::recorded::{Finding, Table, compare_within};

/// How exact the chances in the table are.
const EXACT: f64 = 1e-6;

/// Each next direction has the same chance and lasts as long as in the game, unless the bot takes both in turns or has to turn
/// around after a change of its movement profile. In the table, the bot also moves to both sides if it draws a way ahead or back.
/// It has only one of the two times that a rest ahead or back can take there (`AB_M_BOT`, offsets 71309 to 71348), so those are not compared.
#[test]
fn next_directions_have_the_same_chances() {
    Table::read("aimbeast/directions").check(&[], 90, |row| {
        let way = if row.text("way") == "LR" { SIDES } else { ENDS };
        let [is_forced, avoids] =
            ["Forced?", "AvoidRepeatingDodgeDirections"].map(|key| row.is_on(key));
        let is_mean = row.text("the switches of the game") == "all";
        if (is_forced && avoids) || row.is_on("has to change after a swap") || !is_mean {
            return Finding::NoRule;
        }
        let mut records = vec![
            (way.forced, Value::Bool(is_forced)),
            ("AvoidRepeatingDodgeDirections", Value::Bool(avoids)),
        ];
        records.extend(["LeftWeight", "RightWeight"].map(|key| (key, number(1.0))));
        let (weights, times) = if way.others.is_empty() {
            let times = ["LeftMinTime", "LeftMaxTime", "RightMinTime", "RightMaxTime"];
            (["LeftWeight", "RightWeight"], times)
        } else {
            let times = [
                "ForwardMinTime",
                "ForwardMaxTime",
                "BackMinTime",
                "BackMaxTime",
            ];
            (["ForwardWeight", "BackWeight"], times)
        };
        records.retain(|(key, _)| !weights.contains(key));
        records.extend(
            weights
                .into_iter()
                .zip(row.numbers("their weights").into_iter().map(number)),
        );
        records.extend(times.into_iter().zip([0.5, 1.0, 2.0, 4.0].map(number)));
        let draws = with_files(&[file(&MOVEMENT, records)], |files| {
            way.draws(&files.load(&MOVEMENT, &MOVEMENT_RECORDS, NAME))
        });
        let last = match row.text("direction before") {
            "None" => None,
            "Left" | "Forward" => Some(Half::There),
            _ => Some(Half::Back),
        };
        let found = draws.after(last);
        let wanted = ["chance of the first", "chance of the second"].map(|key| row.number(key));
        let times = row.named_cells().filter(|(name, _)| *name == "its time");
        let rest = times
            .last()
            .filter(|_| way.others.is_empty() && wanted.iter().sum::<f64>() < 1.0 - EXACT);
        let rest = rest.map(|(_, cell)| {
            cell.split(',')
                .map(|time| time.parse().expect("it is a time"))
        });
        let wanted: Vec<f64> = wanted
            .into_iter()
            .chain(rest.into_iter().flatten())
            .collect();
        let found = found.into_iter().chain([draws.rest.min, draws.rest.max]);
        compare_within(
            EXACT,
            &found.take(wanted.len()).collect::<Vec<_>>(),
            &wanted,
        )
    });
}

/// The similar movement in turns goes on as long as all in a row in one direction, and rests for the same share of the time.
#[test]
fn similar_movement_lasts_as_long() {
    let second = Range::new(1.0, 1.0);
    let draws = |chance: f64, turns| Draws {
        chances: [chance; 2],
        turns,
        times: [second; 2],
        rest: second,
    };
    for (draws, [way, pause]) in [
        (draws(0.5, None), [2.0, 0.0]),
        (draws(0.25, None), [4.0 / 3.0, 4.0 / 3.0]),
        (draws(0.25, Some([0.5; 2])), [1.0, 1.0]),
    ] {
        let swing = similar(&draws, Range::default());
        let found = [swing.there.mean(), swing.back.mean(), swing.pause.mean()];
        assert_eq!(
            compare_within(EXACT, &found, &[way, way, pause]),
            Finding::Same
        );
    }
}
