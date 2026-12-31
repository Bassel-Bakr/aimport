//! Compares how bots are played with the code of the game.

use super::*;
use crate::file::format::Value;
use crate::file::parts::{number, text};
use crate::recorded::{NAME, file, read_bot, with_files};

/// Returns what lets a bot with a flight of this name fly by events: its wings, and else how close a floor and a ceiling have to be to turn its ways around.
fn flight(system: &'static str) -> (bool, Option<[f64; 2]>) {
    let records = || {
        vec![
            ("Fly System", text(system)),
            ("EnableBotMovement?", Value::Bool(true)),
            ("Up Wall Detection Range", number(80.0)),
            ("Down Wall Detection Range", number(40.0)),
            ("EnableEvents?", Value::Bool(true)),
            ("EventsCount", number(1.0)),
            ("EventTrigger_1", text("TIMER")),
            ("EventTriggered_1", text("FLY UP/DOWN")),
        ]
    };
    let bot = read_bot(records(), Vec::new()).value;
    with_files(&[file(&BOT, records())], |files| {
        let profile = files.load(&BOT, &BOT_RECORDS, NAME);
        let own = own(&bot, &profile, None, files);
        let ranges = own.glider.map(|glider| {
            if glider.turns {
                glider.ranges
            } else {
                [f64::NEG_INFINITY; 2]
            }
        });
        (own.wings.is_some(), ranges)
    })
}

/// A floor and a ceiling only turn the ways of events around if the name of the flight is written as in the game (AB_M_BOT 74334), but these also move a bot with "v1" (73905).
/// The other flight never becomes this one, whatever its letters are.
#[test]
fn flights_turn_around_by_the_letters_of_their_name() {
    assert_eq!(flight("V1"), (false, Some([40.0, 80.0])));
    assert_eq!(flight("v1"), (false, Some([f64::NEG_INFINITY; 2])));
    assert_eq!(flight("V2 (LMP)"), (true, None));
    assert_eq!(flight("v2 (lmp)"), (true, None));
}
