//! Compares what events do with a recording of the game.

use crate::file::format::Value;
use crate::file::parts::number;
use crate::file::schema::BOT;
use crate::recorded::Records;
use crate::recorded::both;
use crate::recorded::moving;
use crate::recorded::read_bot;
use contracts::model::profiles::Change;
use support::recorded::Finding;
use support::recorded::Table;
use support::recorded::compare;
use support::recorded::compare_equal;

/// A hit makes a bot turn around if an event says so, unless the bot keeps its way in the air. The
/// event for a jump gives it its speed. All others are reported, or belong to several.
#[test]
fn events_do_the_same() {
    Table::read("aimbeast/events").check(&[], 111, |row| {
        let names = ["EventTrigger_1", "EventTriggered_1"].map(|name| row.text(name));
        let is_turn = names[0] == "ON HIT" && names[1].starts_with("SWITCH DIRECTION");
        let is_jump = names == ["ON JUMP", "JUMP"] && row.is_on("is on the ground");
        if !is_turn && !is_jump {
            return Finding::NoRule;
        }
        let mut records = row.records(
            &BOT,
            &[
                "EventTrigger_1",
                "EventTriggered_1",
                "ForceMaxAirAcceleration?",
            ],
        );
        records.extend([
            ("EnableEvents?", Value::Bool(true)),
            ("EventsCount", number(1.0)),
            ("EventChance_1", number(1.0)),
            ("EventIsRandomized_1?", Value::Bool(false)),
            (
                "EventPowerMin_1",
                number(row.number("EventPowerMin_1 and Max")),
            ),
        ]);
        let mut profile = vec![("CanJump?", Value::Bool(is_jump))];
        for ends in [
            ["LeftMinTime", "LeftMaxTime"],
            ["RightMinTime", "RightMaxTime"],
            ["ForwardMinTime", "ForwardMaxTime"],
            ["BackMinTime", "BackMaxTime"],
        ] {
            profile.extend(both(ends, 1.0));
        }
        let bot = read_bot([moving(), records].concat(), profile).value;
        let movement = bot.character.movement;
        if is_jump {
            return compare(&[movement.jump_speed], &[row.number("pushes up")]);
        }
        let takes = row.is_on("is on the ground") || !movement.keeps_direction;
        let change = bot.patterns[0]
            .value
            .reaction
            .map(|it| it.change)
            .filter(|_| takes);
        let found = [Change::Sideways, Change::Forward].map(|way| change == Some(way));
        let columns = [
            "walks another way left or right",
            "walks another way ahead or back",
        ];
        compare_equal(found, columns.map(|column| row.is_on(column)))
    });
}
