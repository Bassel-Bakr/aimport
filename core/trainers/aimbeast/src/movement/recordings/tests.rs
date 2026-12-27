//! Compares the steps of recordings with those of the game.

use super::*;
use crate::file::presets::MOVEMENT_RECORDS;
use crate::file::schema::RECORDING;
use crate::recorded::{NAME, changes, file, with_files};
use support::recorded::{Finding, Table, compare_equal, compare_within};

/// How many seconds later a step may begin in the table, where each one ends in the next frame.
const LATE: f64 = 0.05;

/// A bot plays six steps from each place that the game draws. Each one lasts for its whole time, the first one of all too, and
/// the last one of all is never played.
#[test]
fn recordings_play_the_same_steps() {
    Table::read("aimbeast/recorded_steps").check(&[], 0, |row| {
        let recording = tape(&changes(row.text("directions")));
        let places = compare_equal(
            recording.places() as f64,
            row.number("places that the game"),
        );
        if places != Finding::Same {
            return places;
        }
        let drawn = row.numbers("places that it drew").into_iter();
        let played = drawn.flat_map(|place| {
            let steps = recording.from_place(place as usize).iter();
            steps
                .enumerate()
                .map(move |(index, step)| (place + index as f64, step.time))
        });
        let mut now = 0.0;
        let mut starts = Vec::new();
        for (index, time) in played {
            starts.extend([now, index]);
            now += time;
        }
        let wanted = changes(row.text("steps that it played")).into_iter();
        let wanted =
            wanted.flat_map(|(time, index)| [time, index.parse().expect("it is a number")]);
        let wanted: Vec<_> = wanted.collect();
        starts.truncate(wanted.len());
        compare_within(LATE, &starts, &wanted)
    });
}

/// Reads a recording with these directions.
fn tape(directions: &[(f64, &str)]) -> Recording {
    let actions = directions.iter().map(|(_, name)| name.replace('+', " "));
    let actions = actions.map(|name| FString::new(&name)).collect();
    let starts = directions.iter().map(|(time, _)| *time as f32).collect();
    let records = vec![
        ("A_Idle_Actions", Value::Strs(actions)),
        ("A_Idle_Times", Value::Floats(starts)),
    ];
    let profile = with_files(&[file(&RECORDING, records)], |files| {
        files.load(&RECORDING, &MOVEMENT_RECORDS, NAME)
    });
    let pattern = read(&profile).value;
    pattern.recording.expect("the game can play it")
}
