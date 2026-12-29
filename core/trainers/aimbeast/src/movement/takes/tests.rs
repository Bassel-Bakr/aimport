//! Tests for saved movement.

use super::*;
use crate::AIMBEAST;
use crate::file::files::parse;
use contracts::scenario::profiles::{Recording, Step};

/// Returns what somebody presses who goes in these directions.
fn press(sideways: Option<Half>, forward: Option<Half>) -> Press {
    Press {
        sideways,
        forward,
        ..Press::default()
    }
}

/// Returns a movement with frames of some seconds.
fn take(frames: &[Press], length: f64) -> Take {
    Take {
        name: "A".to_owned(),
        moves: Moves::keys(frames, length),
    }
}

/// Returns the steps of a file with their starts.
fn read(saved: &Saved) -> Vec<(String, f32)> {
    let object = parse(&saved.parts[0].content, &RECORDING).expect("it is valid");
    let find = |key: &str| {
        let mut records = object.records.iter();
        let record = records.find(|record| record.name.to_string() == key);
        &record.expect("it is there").value
    };
    let (Value::Floats(times), Value::Strs(actions)) =
        (find("A_Idle_Times"), find("A_Idle_Actions"))
    else {
        panic!("these are lists");
    };
    assert_eq!(object.records.len(), 27);
    let actions = actions.iter().map(FString::to_string);
    actions.zip(times.iter().copied()).collect()
}

/// Every direction has the name of the game, and there is a step that is never played at the end.
#[test]
fn directions_become_steps() {
    use Half::{Back, There};
    let holds = [
        press(Some(There), None),
        press(Some(Back), None),
        press(None, None),
        press(Some(There), Some(There)),
        press(Some(Back), Some(Back)),
        press(None, Some(Back)),
    ];
    let saved = save(&take(&holds, 0.5)).expect("it can be written");
    assert_eq!(saved.losses, [FREE, MIXED]);
    assert_eq!(saved.parts[0].file_name(), "A.tds");
    let steps = read(&saved);
    let names: Vec<_> = steps.iter().map(|(name, _)| name.as_str()).collect();
    let expected = [
        "Left",
        "Right",
        "Idle",
        "Forward Left",
        "Back Right",
        "Back",
        "Idle",
    ];
    assert_eq!(names, expected);
    assert!((steps[1].1 - 0.5).abs() < 1e-6 && (steps[6].1 - 3.0).abs() < 1e-6);
}

/// Few long steps are split until the game has enough of them, and keep their time together.
#[test]
fn few_steps_are_split() {
    let left = press(Some(Half::There), None);
    let right = press(Some(Half::Back), None);
    let take = take(&[left, left, left, right], 1.0);
    let steps = read(&save(&take).expect("it can be written"));
    assert_eq!(steps.len(), AIMBEAST.movement_recordings.run + 1);
    let turn = steps.iter().find(|(name, _)| name == "Right");
    let turn = turn.expect("it goes there").1;
    assert!((turn - 3.0).abs() < 1e-5, "{turn}");
    assert!((steps[AIMBEAST.movement_recordings.run].1 - 4.0).abs() < 1e-5);
}

/// Jumps are left out and reported, and do not cut a direction in two.
#[test]
fn jumps_are_reported() {
    let left = press(Some(Half::There), None);
    let jump = Press {
        jumps: true,
        ..left
    };
    assert_eq!(steps(&[(left, 1.0), (jump, 1.0)]), [("Left", 2.0)]);
    let saved = save(&take(&[left, jump], 1.0)).expect("it can be written");
    assert_eq!(saved.losses, [FREE, MIXED, LEVEL]);
}

/// Places have no recording.
#[test]
fn places_are_refused() {
    let take = Take {
        name: "A".to_owned(),
        moves: Moves::places(&[Default::default(); 2], 1.0, true),
    };
    assert!(save(&take).is_err());
}

/// Returns a possession whose steps go to the left and to the right in turns, and last 0.5 s.
fn possession(count: usize, run: usize, turns: bool) -> Possession {
    let halves = [Half::There, Half::Back].into_iter().cycle();
    let steps = halves.take(count).map(|half| Step {
        sideways: Some(half),
        forward: None,
        time: 0.5,
    });
    Possession {
        name: "A".to_owned(),
        recording: Recording {
            steps: steps.collect(),
            run,
        },
        turns,
        stands: None,
        whims: None,
    }
}

/// A recording of this game stays the same, and any other one says what the game does otherwise.
#[test]
fn recordings_of_players_are_written() {
    let count = |records: &[NamedValue]| {
        let mut records = records.iter();
        let actions = records.find(|(name, _)| *name == "A_Idle_Actions");
        match actions {
            Some((_, Value::Strs(actions))) => actions.len(),
            _ => 0,
        }
    };
    let (records, reasons) = super::possession(
        &possession(9, AIMBEAST.movement_recordings.run, true),
        false,
    );
    assert_eq!((count(&records), reasons), (10, Vec::new()));
    let (records, reasons) = super::possession(&possession(9, 9, false), true);
    assert_eq!(count(&records), 10);
    assert_eq!(reasons, [MIXED, TURNS, NO_JUMPS]);
    let (records, reasons) = super::possession(&possession(2, 2, false), false);
    assert_eq!((count(&records), reasons), (7, vec![TURNS]));
}

/// A step without a direction does not stop the player: `AB_C_Trainer` (53821 to 53849) then takes the place of the player for
/// the next direction. So the report says it, but only for a recording that has such a step.
#[test]
fn pauses_of_recordings_are_reported() {
    let mut possession = possession(9, AIMBEAST.movement_recordings.run, true);
    assert!(super::possession(&possession, false).1.is_empty());
    possession.recording.steps[4].sideways = None;
    assert_eq!(super::possession(&possession, false).1, [PAUSES]);
}

/// Chance asks every 0.2 s whether the player jumps, so the first question after a landing comes 0.1 s later on average. Who stands longer jumps with a lower chance, and who jumps at once always does.
#[test]
fn recorded_players_jump_by_chance() {
    for (stands, expected) in [
        (None, 0.0),
        (Some(0.0), 1.0),
        (Some(0.1), 1.0),
        (Some(0.9), 0.2),
    ] {
        let mut possession = possession(9, AIMBEAST.movement_recordings.run, true);
        possession.stands = stands;
        let (records, reasons) = super::possession(&possession, true);
        let mut records = records.iter();
        let found = records.find(|(name, _)| *name == "JumpChance");
        assert_eq!(found, Some(&("JumpChance", number(expected))), "{stands:?}");
        let reason = if stands.is_some() { JUMPS } else { NO_JUMPS };
        assert_eq!(reasons, [reason], "{stands:?}");
    }
}
