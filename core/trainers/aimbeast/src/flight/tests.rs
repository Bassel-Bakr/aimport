//! Compares how bots fly with a recording of the game.

use crate::file::parts::text;
use crate::file::schema::BOT;
use crate::recorded::Records;
use crate::recorded::STEP;
use crate::recorded::moving;
use crate::recorded::read_bot;
use contracts::model::profiles::Flight;
use support::recorded::Table;
use support::recorded::compare_within;

/// A flying bot is as fast at each time. How it slows down before it turns around comes from the
/// row, because the model has no number for it.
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
