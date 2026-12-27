//! Compares what the game takes for settings that are missing.

use super::*;
use crate::file::text::parse_vector;
use crate::recorded::{Finding, Table, compare, compare_equal};

/// Settings that the game sets to 0 first, and then to what its file `ProfileDefaults` has.
const REPLACED: [&str; 3] = ["BackSpeedMult", "ForwardSpeedBias", "StrafeSpeedMult"];

/// A key that a file leaves out has the value of the game.
#[test]
fn missing_keys_have_the_defaults_of_the_game() {
    Table::read("reader_defaults").check(&[], 3, |row| {
        let kinds = [&BOT, &CHARACTER, &DODGE].into_iter();
        let mut kinds = kinds.filter(|kind| kind.name == row.text("section"));
        let settings = kinds.next().expect("the kind is known").read(None);
        let key = row.text("key");
        if REPLACED.contains(&key) {
            Finding::NoRule
        } else if row.numbers("value").len() == 3 {
            compare(
                &parse_vector(settings.text(key)).axes(),
                &row.numbers("value"),
            )
        } else if ["true", "false"].contains(&row.text("value")) {
            compare_equal(settings.text(key), row.text("value"))
        } else {
            compare_equal(settings.number(key), Some(row.number("value")))
        }
    });
}
