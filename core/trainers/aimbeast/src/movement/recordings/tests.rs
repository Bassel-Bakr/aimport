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
    let actions: Vec<_> = actions.collect();
    let starts: Vec<_> = directions.iter().map(|(time, _)| *time as f32).collect();
    let pattern = read(&recorded(&actions, &starts)).value;
    pattern.recording.expect("the game can play it")
}

/// Reads the file of a recording with these actions, which begin at these times.
fn recorded(actions: &[String], starts: &[f32]) -> Profile {
    let actions = actions.iter().map(|name| FString::new(name)).collect();
    let records = vec![
        ("A_Idle_Actions", Value::Strs(actions)),
        ("A_Idle_Times", Value::Floats(starts.to_vec())),
    ];
    with_files(&[file(&RECORDING, records)], |files| {
        files.load(&RECORDING, &MOVEMENT_RECORDS, NAME)
    })
}

/// An action behind the last time is a step too. Each time that is missing is 0, so such a step ends with the next frame (`AB_C_Trainer` 15468 to 15674). How many places the
/// game can draw depends on the times alone (58753).
#[test]
fn actions_without_a_time_are_steps() {
    let actions = ["Left", "Right", "Left", "Nowhere", "Right"].map(str::to_owned);
    let [usual, ..] = takes(&recorded(&actions, &[0.0, 1.5])).lists;
    let steps = usual
        .steps
        .iter()
        .map(|step| step.map(|step| (step.sideways, step.time)));
    let [left, right] = [Some(Half::There), Some(Half::Back)];
    let expected = [
        Some((left, 1.5)),
        Some((right, -1.5)),
        Some((left, 0.0)),
        None,
        Some((right, 0.0)),
    ];
    assert_eq!(steps.collect::<Vec<_>>(), expected);
    assert_eq!(usual.times, 2);
}
