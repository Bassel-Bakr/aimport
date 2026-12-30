//! Compares how bots fly with a recording of the game.

use crate::common::events::read::events;
use crate::file::format::Value;
use crate::file::parts::{number, text};
use crate::file::presets::BOT_RECORDS;
use crate::file::schema::BOT;
use crate::flight::lost::reason;
use crate::recorded::{NAME, Records, STEP, file, moving, read_bot, with_files};
use contracts::scenario::profiles::Flight;
use support::recorded::{Table, compare_within};

/// A flying bot is as fast at each time. How it slows down before it turns around comes from the
/// row, because the neutral scenario has no number for it.
#[test]
fn bots_fly_as_fast() {
    let settings = [
        "FlyUpSpeed",
        "FlyDownSpeed",
        "FlyUpAcceleration",
        "FlyDownAcceleration",
        "FlySpeedScaledAccelerationDeceleration",
    ];
    Table::read("aimbeast/flight_speeds").check(&[], 0, |row| {
        let mut records = row.records(&BOT, &settings);
        records.push(("Fly System", text("V2 (LMP)")));
        let movement = read_bot([moving(), records].concat(), Vec::new())
            .value
            .character
            .movement;
        let flight = movement.flight.expect("the bot flies");
        let braking = row.number("FlyUpDeceleration");
        let is_scaled = !row.is_on("FlySpeedScaledAccelerationDeceleration");
        let braking = if is_scaled {
            braking * flight.up_speed / 500.0
        } else {
            braking
        };
        let mut expected = Vec::new();
        for column in ["speeds while it goes up", "while it goes down"] {
            let cells = row.text(column).split(' ');
            expected.extend(cells.map(|cell| cell.parse::<f64>().expect("it is a speed")));
        }
        compare_within(1.0, &speeds(flight, braking), &expected)
    });
}

/// A bot whose events let it fly does so with its own speed if it says that, and else with the one for its flights.
#[test]
fn events_fly_with_the_right_speed() {
    let speed = |is_own| {
        let records = vec![
            ("Fly System", text("V1")),
            ("MovementSpeed", number(600.0)),
            ("FlyMovementSpeed", number(200.0)),
            ("FlyIndipendedSpeed?", Value::Bool(is_own)),
            ("EnableEvents?", Value::Bool(true)),
            ("EventsCount", number(1.0)),
            ("EventTrigger_1", text("TIMER")),
            ("EventTriggered_1", text("FLY UP/DOWN")),
            ("EventChance_1", number(1.0)),
            ("EventInterval_1", number(1.0)),
            ("EventPowerMin_1", number(300.0)),
        ];
        let bot = read_bot(records, Vec::new()).value;
        let flight = bot.character.movement.flight.expect("the bot flies");
        flight.up_speed
    };
    assert_eq!([speed(false), speed(true)], [200.0, 600.0]);
}

/// Returns the speed up of a bot after each 0.1 s, which flies up for 0.6 s and then down. It slows
/// down with some deceleration first.
fn speeds(flight: Flight, braking: f64) -> Vec<f64> {
    let mut speed = 0.0_f64;
    let mut found = Vec::new();
    for step in 1..=120 {
        speed = if step <= 60 {
            (speed + flight.up_acceleration * STEP).min(flight.up_speed)
        } else if speed > 0.0 {
            (speed - braking * STEP).max(0.0)
        } else {
            (speed - flight.down_acceleration * STEP).max(-flight.down_speed)
        };
        if step % 10 == 0 {
            found.push(speed);
        }
    }
    found
}

/// The game compares the name of a flight with and without its letters: a bot with "v2 (lmp)" has no times, and an event moves it nowhere, but one lets a bot with "v1" fly.
#[test]
fn flights_have_the_letters_of_the_game() {
    let flies = |system: &'static str| {
        let records = vec![
            ("Fly System", text(system)),
            ("FlyMovementSpeed", number(200.0)),
            ("EnableEvents?", Value::Bool(true)),
            ("EventsCount", number(1.0)),
            ("EventTrigger_1", text("TIMER")),
            ("EventTriggered_1", text("FLY UP/DOWN")),
            ("EventChance_1", number(1.0)),
            ("EventInterval_1", number(1.0)),
            ("EventPowerMin_1", number(300.0)),
        ];
        let bot = read_bot(records, Vec::new()).value;
        bot.character.movement.flight.is_some()
    };
    let systems = ["V1", "v1", "V2 (LMP)", "v2 (lmp)"];
    assert_eq!(systems.map(flies), [true, true, true, false]);
}

/// The report says of a bot with "v2 (lmp)" why its events do not let it fly, and not of others.
#[test]
fn reports_name_the_letters_of_a_flight() {
    let why = |system: &'static str| {
        let records = vec![
            ("Fly System", text(system)),
            ("EnableEvents?", Value::Bool(true)),
            ("EventsCount", number(1.0)),
            ("EventTrigger_1", text("TIMER")),
            ("EventTriggered_1", text("FLY UP/DOWN")),
        ];
        with_files(&[file(&BOT, records)], |files| {
            let bot = files.load(&BOT, &BOT_RECORDS, NAME);
            reason(&events(&bot)[0], &bot)
        })
    };
    let words = "not written in capitals";
    let found = ["V1", "V2 (LMP)", "v2 (lmp)"].map(|system| why(system).contains(words));
    assert_eq!(found, [false, false, true]);
}
