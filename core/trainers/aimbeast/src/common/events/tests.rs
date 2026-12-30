//! Compares what events do with a recording of the game.

use crate::common::events::write::{NewEvent, SLOTS, records};
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, text};
use crate::file::schema::BOT;
use crate::recorded::{Records, both, moving, read_bot};
use contracts::scenario::profiles::Change;
use support::recorded::{Finding, Table, compare, compare_equal};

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
            return compare(&[movement.jump_speed.max], &[row.number("pushes up")]);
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

/// The game never unbinds the trigger for a new direction of the flight, so the next bot in the same place does what its own event with that number says. So that trigger has the last number, and numbers without an event do nothing.
#[test]
fn triggers_that_stay_call_nothing() {
    let event = |names| NewEvent {
        names,
        chance: 1.0,
        power: None,
        interval: None,
    };
    let staying = event(["ON DIRECTION CHANGED (U/D)", "SWITCH DIRECTION (L/R)"]);
    let other = event(["ON HIT", "DESTROY"]);
    let value = |records: &[NamedValue], name: &str| {
        let found = records.iter().find(|(key, _)| *key == name);
        found.map(|(_, value)| value.clone())
    };
    let chances = |records: &[NamedValue]| SLOTS.map(|slot| value(records, slot[2]));
    let [never, always] = [0.0, 1.0].map(|chance| Some(number(chance)));
    let of = |[one, two, three, four, five]: [usize; 5]| {
        [one, two, three, four, five].map(|used| [&never, &always][used].clone())
    };
    let found = records(vec![staying, other], &mut Vec::new());
    assert_eq!(chances(&found), of([1, 0, 0, 0, 1]));
    assert_eq!(
        value(&found, "EventTrigger_5"),
        Some(text("ON DIRECTION CHANGED (U/D)"))
    );
    assert_eq!(value(&found, "EventsCount"), Some(number(5.0)));
    let nothing = records(Vec::new(), &mut Vec::new());
    assert_eq!(chances(&nothing), of([0; 5]));
    assert_eq!(value(&nothing, "EnableEvents?"), None);
}
