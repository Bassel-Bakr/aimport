//! Compares how bots walk with recordings of the game.

use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, text};
use crate::file::presets::{BOT_RECORDS, MOVEMENT_RECORDS};
use crate::file::schema::{BOT, MOVEMENT};
use crate::recorded::{
    NAME, Records, SPEED, STEP, both, changes, check_report, moving, read_bot, read_pattern,
    read_weapon, scenario, written,
};
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{First, Half, Pattern, Slowdown, Swing};
use support::recorded::{Finding, Known, Row, Table, compare, compare_equal, compare_within};

/// Highest damage of a hit that the table about lives has.
const DAMAGE: f64 = 40.0;

/// Names of the event that gives a bot its whole speed.
const WHOLE_SPEED: &str = "ON SPAWN SPEED UP/DOWN";

/// How far ahead or to a side of itself a bot chooses its next place.
const AHEAD: f64 = 125.0;

/// Last second of the table about turns.
const END: f64 = 6.0;

/// How long a bot waits before it flies, in that table.
const START: f64 = 0.15;

/// How many movement profiles the longest list has.
const PROFILES: [[&str; 2]; 5] = [
    ["MovementProfile01", "MovementProfileWeight01"],
    ["MovementProfile02", "MovementProfileWeight02"],
    ["MovementProfile03", "MovementProfileWeight03"],
    ["MovementProfile04", "MovementProfileWeight04"],
    ["MovementProfile05", "MovementProfileWeight05"],
];

/// Chance from which on a first direction counts as certain.
const SURE: f64 = 0.99;

/// A new bot always has its whole speed when it appears again. Only a slow-down can change it
/// before, because no new bot has an event that makes it faster.
#[test]
fn bots_appear_with_their_whole_speed() {
    let is_reset = new_events(true) == WHOLE_SPEED;
    Table::read("aimbeast/lives").check(&[], 18, |row| {
        let has_event = is_slowed(row) && is_reset;
        let is_faster = row.text("what happened before").contains("doubled");
        if is_faster || row.is_on("has an event") != has_event {
            return Finding::NoRule;
        }
        compare(&[SPEED], &[row.number("MaxWalkSpeed")])
    });
}

/// The event of a new bot gives it its whole speed. Those that also make it jump in the air are not
/// written.
#[test]
fn bots_start_with_their_whole_speed() {
    Table::read("aimbeast/second_lives").check(&[], 8, |row| {
        let names = row.text("its events").trim_start_matches('-');
        let slows = row.is_on("the hit that killed it slowed it down");
        if names != new_events(slows) {
            return Finding::NoRule;
        }
        compare(&[SPEED], &[row.number("MaxWalkSpeed")])
    });
}

/// Returns the names of the events of a new bot, which hits may slow down.
fn new_events(slows: bool) -> String {
    let mut bot = read_bot(moving(), Vec::new()).value;
    bot.character.health = 100.0;
    let mut weapon = read_weapon(Vec::new()).value;
    weapon.damage.body = DAMAGE;
    weapon.slowdown = slows.then_some(Slowdown::Steady {
        part: 0.5,
        time: 0.2,
    });
    let bot = written(&scenario(bot, weapon), &BOT, &BOT_RECORDS);
    let count = if bot.flag("EnableEvents?") {
        bot.number("EventsCount") as usize
    } else {
        0
    };
    let names = (1..=count).map(|number| {
        let names = ["Trigger", "Triggered"].map(|key| bot.text(&format!("Event{key}_{number}")));
        names.join(" ")
    });
    names.collect::<Vec<_>>().join(", ")
}

/// Tells whether a hit has slowed a bot down in its last life.
fn is_slowed(row: &Row) -> bool {
    row.text("what happened before").contains("slow")
}

/// The same movement profile follows. A weight of 0 ends the random choice, which is reported.
#[test]
fn movement_profiles_follow_each_other() {
    Table::read("aimbeast/next_profile").check(&[], 0, |row| {
        let weights = row.numbers("weights of the profiles");
        let mut records = moving();
        records.extend([
            ("MovementProfilesCount", number(weights.len() as f64)),
            ("SwapMovementProfiles?", Value::Bool(true)),
            (
                "CycleMovementProfiles?",
                Value::Bool(row.is_on("CycleMovementProfiles?")),
            ),
        ]);
        for ([name, weight], value) in PROFILES.iter().zip(&weights) {
            records.extend([(*name, text(NAME)), (*weight, number(*value))]);
        }
        let bot = read_bot(records, Vec::new());
        if weights.contains(&0.0) && !row.is_on("CycleMovementProfiles?") {
            return check_report(&bot.caveats, "keeps its movement profile more often");
        }
        let bot = bot.value;
        let before = row.text("profile before").parse::<usize>();
        let found = if bot.patterns_in_order {
            before.expect("it is a whole number") % bot.patterns.len() + 1
        } else {
            let own = bot.patterns.iter().map(|pattern| pattern.value.weight);
            pick(&own.collect::<Vec<_>>(), row.number("dice"))
        };
        compare_equal(found, row.number("profile after") as usize)
    });
}

/// Returns the number of the choice that dice from 0 to 1 fall on.
fn pick(weights: &[f64], dice: f64) -> usize {
    let mut left = dice * weights.iter().sum::<f64>();
    for (number, weight) in (1..).zip(weights) {
        left -= weight;
        if left < 0.0 {
            return number;
        }
    }
    weights.len()
}

/// A bot turns around for the time of the other direction. If AimPort does not say that the game
/// takes the directions by chance, it always does.
#[test]
fn directions_follow_each_other() {
    let known = [Known {
        reason: "the game also takes directions with the weight 0, which are left out in conversions so far",
        has: |row| {
            let weights = row.numbers("their weights");
            let is_sure = row.is_on("Forced?") && row.is_on("AvoidRepeatingDodgeDirections");
            let is_next = chance(row, next(row, &weights)) == 1.0;
            has_rule(row) && has_no_weight(row) && !is_next && (!is_sure || weights == [0.0; 2])
        },
    }];
    Table::read("aimbeast/directions").check(&known, 100, |row| {
        if !has_rule(row) {
            return Finding::NoRule;
        }
        let pattern = read_directions(row);
        let swing = match row.text("way") {
            "LR" => pattern.value.sideways,
            _ => pattern.value.forward,
        };
        let swing = swing.unwrap_or_default();
        let is_sure = chance(row, next(row, &[swing.there.max, swing.back.max])) == 1.0;
        let says_chance = pattern
            .caveats
            .iter()
            .any(|caveat| caveat.contains("at random"));
        compare_equal(says_chance, !is_sure)
    });
}

/// A bot that takes both directions in turns starts with the same one, or with either of them.
#[test]
fn first_directions_are_the_same() {
    Table::read("aimbeast/first_directions").check(&[], 0, |row| {
        let weights = row.numbers("weights of left, right, ahead and back");
        let names = ["LeftWeight", "RightWeight", "ForwardWeight", "BackWeight"];
        let times = [
            "LeftMaxTime",
            "RightMaxTime",
            "ForwardMaxTime",
            "BackMaxTime",
        ];
        let mut records: Vec<_> = names
            .into_iter()
            .zip(weights.iter().map(|it| number(*it)))
            .collect();
        records.extend(times.map(|name| (name, number(1.0))));
        let flags = ["ForcedLR?", "ForcedFB?", "AvoidRepeatingDodgeDirections"];
        records.extend(flags.map(|name| (name, Value::Bool(true))));
        let is_moving = weights.iter().any(|weight| *weight > 0.0);
        let first = if is_moving {
            read_pattern(Vec::new(), records).value.first
        } else {
            First::default()
        };
        let found = [first.sideways, first.forward].map(|start| start.map(|start| start.half));
        let chances = row.numbers("chances");
        let expected = [0, 2].map(|way| match chances[way..way + 2] {
            [there, _] if there > SURE => Some(Half::There),
            [_, back] if back > SURE => Some(Half::Back),
            _ => None,
        });
        compare_equal(found, expected)
    });
}

/// Tells whether a row says what follows one of the two directions. The first one is random, and
/// AimPort reports what differs after a change of the movement profile.
fn has_rule(row: &Row) -> bool {
    row.text("direction before") != "None" && !row.is_on("has to change after a swap")
}

/// Returns the number of the direction that follows if a bot takes each in turn that is more than
/// 0 here, or 2 if it takes none.
fn next(row: &Row, directions: &[f64]) -> usize {
    let second = row.text("the two directions").split(',').nth(1);
    let before = usize::from(second == Some(row.text("direction before")));
    let mut ways = [1 - before, before].into_iter();
    ways.find(|way| directions[*way] > 0.0).unwrap_or(2)
}

/// Returns the chance of a direction with such a number.
fn chance(row: &Row, number: usize) -> f64 {
    row.number(
        [
            "chance of the first",
            "chance of the second",
            "chance of None",
        ][number],
    )
}

/// Tells whether one of the two directions of a row has no weight.
fn has_no_weight(row: &Row) -> bool {
    row.numbers("their weights").contains(&0.0)
}

/// Reads the movement of a row about directions. The bot does not move any other way.
fn read_directions(row: &Row) -> Sourced<Pattern> {
    let is_sideways = row.text("way") == "LR";
    let names = if is_sideways {
        [
            ["LeftWeight", "LeftMinTime", "LeftMaxTime"],
            ["RightWeight", "RightMinTime", "RightMaxTime"],
        ]
    } else {
        [
            ["ForwardWeight", "ForwardMinTime", "ForwardMaxTime"],
            ["BackWeight", "BackMinTime", "BackMaxTime"],
        ]
    };
    let times = [[0.5, 1.0], [2.0, 4.0]];
    let mut records = row.records(&MOVEMENT, &["AvoidRepeatingDodgeDirections"]);
    let (forced, others) = if is_sideways {
        ("ForcedLR?", ["ForwardWeight", "BackWeight"])
    } else {
        ("ForcedFB?", ["LeftWeight", "RightWeight"])
    };
    records.extend(others.map(|weight| (weight, number(0.0))));
    records.push((forced, Value::Bool(row.is_on("Forced?"))));
    let weights = row.numbers("their weights");
    for (([weight, min, max], own), times) in names.into_iter().zip(weights).zip(times) {
        let values = [own, times[0], times[1]].map(number);
        records.extend([weight, min, max].into_iter().zip(values));
    }
    read_pattern(Vec::new(), records)
}

/// A bot walks to the same place, seen from itself. In the air, it may keep its last directions.
#[test]
fn bots_walk_to_the_same_place() {
    Table::read("aimbeast/places").check(&[], 0, |row| {
        let mut records = row.records(&BOT, &["GameVersion", "ForceMaxAirAcceleration?"]);
        let factors = row.numbers("ForwardAngleMultiplier,BackAngleMultiplier");
        records.push(("ForwardAngleMultiplier", number(factors[0])));
        records.push(("BackAngleMultiplier", number(factors[1])));
        let movement = read_bot([moving(), records].concat(), Vec::new()).value;
        let movement = movement.character.movement;
        let keeps = movement.keeps_direction && !row.is_on("is on the ground");
        let column = ["new directions", "directions before"][usize::from(keeps)];
        let (aside, ahead) = row.text(column).split_once(" + ").expect("there are two");
        let way = |name: &str, [plus, minus]: [&str; 2]| {
            f64::from(name == plus) - f64::from(name == minus)
        };
        let y = way(aside, ["Right", "Left"]);
        let x = way(ahead, ["Forward", "Back"]);
        let directions = movement.directions;
        let part = match x {
            _ if y == 0.0 => 1.0,
            1.0 => directions.ahead_part,
            _ => directions.back_part,
        };
        compare(&[x * part * AHEAD, y * AHEAD, 0.0], &row.numbers("place"))
    });
}

/// A bot changes its directions at the same times. The cooldown only postpones a change if another
/// one was just before it, which AimPort reports.
#[test]
fn bots_turn_at_the_same_times() {
    Table::read("aimbeast/pauses").check(&[], 20, |row| {
        let flies = row.is_on("flies up and down");
        let ahead = row.text("its ways").split(" for ").nth(1);
        let ahead = ahead.map(|end| {
            end.trim_end_matches(" s each")
                .parse()
                .expect("it is a time")
        });
        let has_cooldown = row.is_on("EnableMovement/FlyDodgeCooldown");
        if has_cooldown && (flies || ahead.is_some()) {
            return Finding::NoRule;
        }
        let mut bot = flying(flies);
        bot.push(("EnableMovement/FlyDodgeCooldown", Value::Bool(has_cooldown)));
        let cooldown = [
            "Movement/FlyDodgeCooldownMin",
            "Movement/FlyDodgeCooldownMax",
        ];
        let time = row.numbers("Movement/FlyDodgeCooldownMin and Max");
        bot.extend(
            time.first()
                .into_iter()
                .flat_map(|time| both(cooldown, *time)),
        );
        let pattern = read_pattern(bot, ways(ahead.unwrap_or(0.0)));
        compare_within(STEP, &starts(&pattern.value), &recorded_starts(row))
    });
}

/// A bot makes the same pauses before it goes on in the other direction.
#[test]
fn pauses_are_the_same() {
    let on_the_ground = [
        "LR Swap Pause Chance",
        "LR Swap Pause Time",
        "LR Swap Pause Time Max",
        "FB Swap Pause Chance",
        "FB Swap Pause Time",
        "FB Swap Pause Time Max",
    ];
    let in_flight = ["FlyPauseSwap", "FlyPauseTimeMin", "FlyPauseTimeMax"];
    Table::read("aimbeast/swap_pauses").check(&[], 0, |row| {
        let has = |column: &str| row.text(column) != "-";
        let mut bot = flying(has("FlyPauseSwap"));
        bot.extend(row.records(&BOT, &in_flight));
        let ahead = if has("FB Swap Pause Chance") {
            0.7
        } else {
            0.0
        };
        let profile = [ways(ahead), row.records(&MOVEMENT, &on_the_ground)].concat();
        let pattern = read_pattern(bot, profile).value;
        compare_within(2.0 * STEP, &starts(&pattern), &recorded_starts(row))
    });
}

/// A bot that rests with one of its movement profiles moves again with the other one, by the times that AimPort writes.
#[test]
fn resting_bots_move_again() {
    let mut bot = read_bot(moving(), ways(0.7)).value;
    let mut rest = bot.patterns[0].clone();
    rest.value.name = "Rest".to_owned();
    (rest.value.sideways, rest.value.forward) = (None, None);
    bot.patterns.insert(0, rest);
    let weapon = read_weapon(Vec::new()).value;
    let scenario = scenario(bot, weapon);
    assert!(written(&scenario, &BOT, &BOT_RECORDS).flag("FinishDodgeBeforeSwap?"));
    let profile = written(&scenario, &MOVEMENT, &MOVEMENT_RECORDS);
    Table::read("aimbeast/resting_profiles").check(&[], 24, |row| {
        let keys = match row.text("its ways") {
            "left and right" => ["LeftMinTime", "LeftMaxTime", "RightMinTime", "RightMaxTime"],
            _ => [
                "ForwardMinTime",
                "ForwardMaxTime",
                "BackMinTime",
                "BackMaxTime",
            ],
        };
        let time = row.number("MinTime and MaxTime");
        if keys
            .iter()
            .any(|key| (profile.number(key) - time).abs() > 1e-6)
        {
            return Finding::NoRule;
        }
        compare_within(5.0, &[100.0], &[row.number("time with a direction")])
    });
}

/// Returns the records of a bot that flies up and down, if it does.
fn flying(flies: bool) -> Vec<NamedValue> {
    if !flies {
        return Vec::new();
    }
    let mut records = vec![("Fly System", text("V2 (LMP)"))];
    records.extend(both(["FlyUpMinTime", "FlyUpMaxTime"], 1.1));
    records.extend(both(["FlyDownMinTime", "FlyDownMaxTime"], 1.1));
    records
}

/// Returns the records of a movement profile that goes left and right in turns for a second each, and ahead
/// and back for some time each.
fn ways(ahead: f64) -> Vec<NamedValue> {
    let flags = ["ForcedLR?", "ForcedFB?", "AvoidRepeatingDodgeDirections"];
    let mut records = Vec::from(flags.map(|name| (name, Value::Bool(true))));
    records.extend(both(["LeftMinTime", "LeftMaxTime"], 1.0));
    records.extend(both(["RightMinTime", "RightMaxTime"], 1.0));
    records.extend(both(["ForwardMinTime", "ForwardMaxTime"], ahead));
    records.extend(both(["BackMinTime", "BackMaxTime"], ahead));
    records
}

/// Returns when a bot starts to go in each direction: to its sides, then ahead and back, and then
/// up and down.
fn starts(pattern: &Pattern) -> Vec<f64> {
    let mut found = [turns(pattern.sideways), turns(pattern.forward), vec![0.0]].concat();
    if pattern.upward.is_some() {
        found.extend(turns(pattern.upward).iter().map(|time| time + START));
    }
    found.retain(|time| *time < END + STEP / 2.0);
    found
}

/// Returns when the bot of a row starts to go in each direction, without the pauses in between.
fn recorded_starts(row: &Row) -> Vec<f64> {
    let columns = ["left and right", "ahead and back", "up and down"];
    let cells = columns
        .into_iter()
        .flat_map(|column| changes(row.text(column)));
    let starts = cells.filter(|(time, way)| *time == 0.0 || *way != "None");
    starts.map(|(time, _)| time).collect()
}

/// Returns when a movement in two directions begins and changes. One that the bot does not have is
/// nowhere from the start.
fn turns(swing: Option<Swing>) -> Vec<f64> {
    let Some(Swing {
        there, back, pause, ..
    }) = swing
    else {
        return vec![0.0];
    };
    let times = [there, back].map(|time| time.mean() + pause.mean());
    let mut ways = times.iter().cycle();
    let starts = std::iter::successors(Some(0.0), |start| Some(start + ways.next()?));
    starts
        .take_while(|start| *start < END + STEP / 2.0)
        .collect()
}

/// A direction without a time lasts for good, and any other one ends within the run.
#[test]
fn directions_without_a_time_last() {
    Table::read("aimbeast/lasting_directions").check(&[], 0, |row| {
        let is_sideways = row.text("way") == "LR";
        let (forced, names) = if is_sideways {
            ("ForcedLR?", ["Left", "Right"])
        } else {
            ("ForcedFB?", ["Forward", "Back"])
        };
        let mut records = row.records(&MOVEMENT, &["AvoidRepeatingDodgeDirections"]);
        records.push((forced, Value::Bool(row.is_on("Forced?"))));
        let all = ["LeftWeight", "RightWeight", "ForwardWeight", "BackWeight"];
        let weight = |name: &str| f64::from(names.iter().any(|own| name.starts_with(own)));
        records.extend(all.map(|name| (name, number(weight(name)))));
        for keys in [
            ["LeftMinTime", "LeftMaxTime"],
            ["RightMinTime", "RightMaxTime"],
            ["ForwardMinTime", "ForwardMaxTime"],
            ["BackMinTime", "BackMaxTime"],
        ] {
            records.extend(both(keys, row.number("time")));
        }
        let pattern = read_pattern(Vec::new(), records).value;
        let swing = if is_sideways {
            pattern.sideways
        } else {
            pattern.forward
        };
        let swing = swing.expect("the bot moves");
        let ends = [swing.there, swing.back].map(|time| time.min < 20.0);
        compare_equal(ends, [row.is_on("changes"); 2])
    });
}
