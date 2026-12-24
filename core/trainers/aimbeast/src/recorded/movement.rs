//! Compares how bots walk, fly, jump and react.

use super::*;
use crate::recorded::Records;
use contracts::model::profiles::Change;
use contracts::model::profiles::First;
use contracts::model::profiles::Flight;
use contracts::model::profiles::Half;
use contracts::model::profiles::Held;
use contracts::model::profiles::Jumps;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Slowdown;
use contracts::model::profiles::Swing;

/// How far ahead or to a side of itself a bot chooses its next place.
const AHEAD: f64 = 125.0;

/// Step of the time in the tables.
const STEP: f64 = 0.01;

/// How much later than its time a jump can be for each jump before it.
const LATE: f64 = 0.011;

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

/// How far a bot looks for walls in each direction.
const RANGES: [&str; 4] = [
    "Left Wall Detection Range",
    "Right Wall Detection Range",
    "Forward Wall Detection Range",
    "Back Wall Detection Range",
];

/// Reads the first pattern of a bot that moves, with these records and this movement profile.
fn read_pattern(bot: Vec<NamedValue>, profile: Vec<NamedValue>) -> Sourced<Pattern> {
    let bot = [moving(), bot].concat();
    read_bot(bot, profile).value.patterns.remove(0)
}

/// The same movement profile follows. A weight of 0 means that it never does.
#[test]
fn movement_profiles_follow_each_other() {
    let known = [Known {
        reason: "no profile follows one with the weight 0 in the list. No known file has that",
        has: |row| {
            let weights = row.numbers("weights of the profiles");
            let dice = row.numbers("dice");
            let after = row.number("profile after") as usize;
            dice.first()
                .is_some_and(|dice| pick(&weights, *dice) != after)
        },
    }];
    Table::read("aimbeast/next_profile").check(&known, 0, |row| {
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
        let bot = read_bot(records, Vec::new()).value;
        let before = row.text("profile before").parse::<usize>();
        let found = if bot.patterns_in_order {
            before.expect("it is a whole number") % bot.patterns.len() + 1
        } else {
            let mut own = bot.patterns.iter().map(|pattern| pattern.value.weight);
            let all = weights
                .iter()
                .map(|weight| if *weight > 0.0 { own.next() } else { None });
            let all: Vec<_> = all.map(Option::unwrap_or_default).collect();
            pick(&all, row.number("dice"))
        };
        compare_equal(found, row.number("profile after") as usize)
    });
}

/// Returns the number of the choice that dice from 0 to 1 fall on.
fn pick(weights: &[f64], dice: f64) -> usize {
    let mut left = dice * weights.iter().sum::<f64>();
    for (number, weight) in (1..).zip(weights) {
        left -= weight;
        if *weight > 0.0 && left <= 1e-6 {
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
        reason: "the game does not always leave a direction with the weight 0 out. No known file has one",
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
    let forced = if is_sideways {
        "ForcedLR?"
    } else {
        records.extend(["LeftWeight", "RightWeight"].map(|weight| (weight, number(0.0))));
        "ForcedFB?"
    };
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

/// Reads changes such as `0.00:Left 1.00:Right`.
fn changes(cell: &str) -> Vec<(f64, &str)> {
    let words = cell.split(' ').filter_map(|word| word.split_once(':'));
    let changes = words.map(|(time, way)| (time.parse().expect("the cell has times"), way));
    changes.collect()
}

/// A bot comes back to the distance that it keeps. What it does within that changes as soon as it
/// has left it once, which no row says.
#[test]
fn bots_keep_the_same_distance() {
    Table::read("aimbeast/distances").check(&[], 20, |row| {
        let ends = ["DistanceFromPlayerMin", "DistanceFromPlayerMax"];
        let mut records = row.records(&BOT, &ends);
        records.push(("KeepDistanceFromPlayer?", Value::Bool(true)));
        records.push(("DisableWallDetection?", Value::Bool(false)));
        let distance = read_pattern(records, Vec::new()).value.distance;
        let distance = distance.expect("the bot keeps a distance");
        let [x, y, z] = row.point("place of the player").axes();
        let now = x.hypot(y).hypot(z);
        let found = if now < distance.min {
            "Back"
        } else if now > distance.max {
            "Forward"
        } else {
            return Finding::NoRule;
        };
        let all = changes(row.text("changes of its way"));
        let mut later = all
            .iter()
            .skip_while(|(time, _)| *time < 0.06 && all.len() > 1);
        let way = later.find(|(_, way)| *way != "None");
        compare_equal(found, way.map_or("None", |(_, way)| way))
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

/// Returns the records of a movement profile that goes left and right for a second each, and ahead
/// and back for some time each.
fn ways(ahead: f64) -> Vec<NamedValue> {
    let mut records = Vec::new();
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
    let Some(Swing { there, back, pause }) = swing else {
        return vec![0.0];
    };
    let times = [there, back].map(|time| time.mean() + pause.mean());
    let mut ways = times.iter().cycle();
    let starts = std::iter::successors(Some(0.0), |start| Some(start + ways.next()?));
    starts
        .take_while(|start| *start < END + STEP / 2.0)
        .collect()
}

/// A slow-down takes the same speed away for the same time, and the last one counts. AimPort
/// reports what differs for bots that crouch.
#[test]
fn slow_downs_are_the_same() {
    let known = [Known {
        reason: "a slow-down for no time lasts for one step, which nobody notices",
        has: |row| row.text("what happens").contains(" for 0 s"),
    }];
    Table::read("aimbeast/speeds").check(&known, 12, |row| {
        let cell = row.text("what happens");
        if !cell
            .split(", ")
            .all(|it| it.starts_with("slow") || it.starts_with(char::is_numeric))
        {
            return Finding::NoRule;
        }
        let speed = row.number("MovementSpeed");
        let mut found = vec![[0.0, speed]];
        let mut end = None;
        for hit in slow_hits(cell) {
            found.extend(end.filter(|end| *end < hit.time).map(|end| [end, speed]));
            let now = speed * hit.part;
            if found.last().is_none_or(|[_, last]| *last != now) {
                found.push([hit.time, now]);
            }
            end = Some(hit.time + hit.duration.max(STEP));
        }
        found.extend(end.map(|end| [end, speed]));
        let expected = changes(row.text("changes"));
        let expected = expected
            .iter()
            .flat_map(|(time, speed)| [*time, speed.parse().expect("it is a speed")]);
        compare(&found.concat(), &expected.collect::<Vec<_>>())
    });
}

/// A hit that slows a bot down, as AimPort reads it.
struct SlowHit {
    /// When it happens.
    time: f64,
    /// Part of the speed that is left.
    part: f64,
    /// How long that lasts.
    duration: f64,
}

/// Reads hits such as `slow 0.5 for 1 s at 0.5, 1 and 1.5, slow 0.8 for 0.3 s at 1`.
fn slow_hits(cell: &str) -> Vec<SlowHit> {
    let mut hits = Vec::new();
    for hit in cell.split("slow ").skip(1) {
        let numbers = hit
            .split([' ', ','])
            .filter_map(|word| word.parse::<f64>().ok());
        let numbers: Vec<_> = numbers.collect();
        let weapon = read_weapon(vec![
            ("SlowEnemyOnHit?", Value::Bool(true)),
            ("SlowEnemyOnHitAmount", number(numbers[0])),
            ("SlowEnemyOnHitDuration", number(numbers[1])),
        ]);
        let Some(Slowdown::Steady {
            part,
            time: duration,
        }) = weapon.value.slowdown
        else {
            continue;
        };
        let times = numbers[2..].iter();
        hits.extend(times.map(|time| SlowHit {
            time: *time,
            part,
            duration,
        }));
    }
    hits
}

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

/// Reads the time between two tries to jump of a bot that always succeeds, and how many jumps it
/// has in the air.
fn jumping(bot: Vec<NamedValue>, mut profile: Vec<NamedValue>) -> (Option<f64>, u32) {
    profile.push(("CanJump?", Value::Bool(true)));
    profile.push(("JumpChance", number(1.0)));
    let mut bot = read_bot([moving(), bot].concat(), profile).value;
    let jumps = bot.patterns.remove(0).value.jumps;
    let interval = jumps.map(|Jumps { interval, held }| match held {
        Held::InTurns { pause } => 2.0 * (interval.mean() + pause.mean()),
        Held::ByChance(_) => interval.mean(),
    });
    let air_jumps = bot.character.movement.air_jumps;
    (interval, air_jumps.map_or(0, |jumps| jumps.count))
}

/// A bot tries to jump equally often, and jumps as often as it can in the air. No file in this
/// version has the settings that count from version 2.1 on.
#[test]
fn bots_jump_at_the_same_times() {
    Table::read("aimbeast/jumps").check(&[], 96, |row| {
        if row.number("GameVersion of the profile") >= 2.1 {
            return Finding::NoRule;
        }
        let timer = row.numbers("JumpTimer,JumpTimerMax")[0];
        let mut profile = vec![("JumpTimer", number(timer))];
        profile.push((
            "JumpMaxCount",
            Value::Int(row.number("JumpMaxCount") as i32),
        ));
        let (interval, air_jumps) = jumping(Vec::new(), profile);
        let interval = interval.expect("the bot jumps");
        let words = |column: &str| {
            row.text(column)
                .split(' ')
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let numbers = |column: &str| {
            let words = words(column).into_iter();
            words
                .map(|word| word.parse::<f64>().expect("it is a time"))
                .collect::<Vec<_>>()
        };
        let tries = numbers("times of these tries");
        let own = (1..=tries.len()).map(|number| number as f64 * interval);
        let finding = compare_within(LATE * tries.len() as f64, &own.collect::<Vec<_>>(), &tries);
        if finding != Finding::Same {
            return finding;
        }
        let answers = row
            .text("answers of the dice")
            .chars()
            .map(|answer| answer == 'y');
        let wanted = tries.iter().zip(answers).filter(|(_, answer)| *answer);
        let air_time = row.number("time in the air after each jump");
        let found = jumps_of(wanted.map(|(time, _)| *time), air_time, air_jumps);
        compare_within(STEP / 2.0, &found, &numbers("times of the jumps"))
    });
}

/// Returns which tries make a bot jump that is in the air for some time after each jump.
fn jumps_of(tries: impl Iterator<Item = f64>, air_time: f64, air_jumps: u32) -> Vec<f64> {
    let mut found: Vec<f64> = Vec::new();
    let mut left = air_jumps;
    for time in tries {
        let lands = found.last().map_or(0.0, |last| last + air_time);
        if time >= lands - STEP / 2.0 {
            left = air_jumps;
        } else if left == 0 {
            continue;
        } else {
            left -= 1;
        }
        found.push(time);
    }
    found
}

/// A bot that swaps its movement profile tries equally often to jump with each.
#[test]
fn swapped_profiles_jump_as_often() {
    Table::read("aimbeast/jump_swaps").check(&[], 24, |row| {
        if row.number("GameVersion of the profile") >= 2.1 {
            return Finding::NoRule;
        }
        let stay = row.number("SwapProfileTime");
        let mut bot = row.records(&BOT, &["FinishDodgeBeforeSwap?"]);
        bot.extend([
            ("MovementProfilesCount", number(2.0)),
            ("MovementProfile02", text(NAME)),
            ("SwapMovementProfiles?", Value::Bool(true)),
            ("CycleMovementProfiles?", Value::Bool(true)),
        ]);
        bot.extend(both(["SwapProfileTimeMin", "SwapProfileTimeMax"], stay));
        let (interval, _) = jumping(bot, row.records(&MOVEMENT, &["JumpTimer"]));
        let found = interval.map_or(0.0, |interval| stay / interval);
        let tries = changes_of_tries(row.text("times of the tries"), stay);
        compare_within(0.01, &[found], &[tries])
    });
}

/// Returns how many of some tries happen before the first swap.
fn changes_of_tries(cell: &str, stay: f64) -> f64 {
    let times = cell.split(' ').filter_map(|word| word.parse::<f64>().ok());
    times.filter(|time| *time < stay).count() as f64
}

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

/// A jetpack adds as much to the speed up, which has the same limit.
#[test]
fn jetpacks_are_as_strong() {
    Table::read("aimbeast/jetpack_force").check(&[], 0, |row| {
        let mut records = row.records(&BOT, &["JetpackMaxSpeed"]);
        records.push(("Fly System", text("JETPACK")));
        records.extend(both(
            ["JetpackForceMin", "JetpackForceMax"],
            row.number("force"),
        ));
        let movement = read_bot([moving(), records].concat(), Vec::new())
            .value
            .character
            .movement;
        let jetpack = movement.jetpack.expect("the bot has a jetpack");
        let before = row.number("speed up after braking");
        let gain = jetpack.acceleration * row.number("time of the frame");
        let after = (before + gain).min(jetpack.speed);
        compare_within(1e-3, &[after - before], &[row.number("added speed")])
    });
}

/// A jetpack is on for the same part of its time. AimPort reports that it does not jump first.
#[test]
fn jetpacks_are_on_as_long() {
    Table::read("aimbeast/jetpack_times").check(&[], 20, |row| {
        if row.is_on("JetpackJumpBeforeActivation") {
            return Finding::NoRule;
        }
        let times = row.numbers("JetpackActivationInterval,JetpackForceDuration");
        let answers = row
            .text("answers of the dice")
            .chars()
            .map(|answer| answer == 'y');
        let found: Vec<_> = burns(times[0], times[1], answers).concat();
        let words = row.text("when it is on and off").split(' ');
        let expected: Vec<_> = words.filter_map(|word| word.parse().ok()).collect();
        let finding = compare_within(1e-6, &found, &expected);
        if finding != Finding::Same {
            return finding;
        }
        let chances = [0.4, 0.7];
        let mean = [times[0] / chances[0], times[1] / chances[1]];
        let own = jetpack_share(times[0], times[1], chances);
        compare_within(1e-3, &[own], &[mean[1] / (mean[0] + mean[1])])
    });
}

/// Returns when a jetpack goes on and off for the answers of the dice: it asks to start after
/// each interval, and to stop after each time that it burns.
fn burns(interval: f64, duration: f64, answers: impl Iterator<Item = bool>) -> Vec<Vec<f64>> {
    let mut found = Vec::new();
    let mut time = 0.0;
    for answer in answers {
        let is_on = found.len() % 2 == 1;
        time += if is_on { duration } else { interval };
        if answer {
            found.push(vec![time]);
        }
    }
    found
}

/// Returns for how much of its time AimPort lets a jetpack be on that starts and stops by chances.
fn jetpack_share(interval: f64, duration: f64, [starts, stops]: [f64; 2]) -> f64 {
    let mut records = vec![
        ("Fly System", text("JETPACK")),
        ("JetpackActivationChance", number(starts)),
        ("JetpackDeactivationChance", number(stops)),
    ];
    records.extend(both(
        [
            "JetpackActivationIntervalMin",
            "JetpackActivationIntervalMax",
        ],
        interval,
    ));
    records.extend(both(
        ["JetpackForceDurationMin", "JetpackForceDurationMax"],
        duration,
    ));
    match read_pattern(records, Vec::new()).value.jumps {
        Some(Jumps {
            held: Held::ByChance(share),
            ..
        }) => share,
        _ => 0.0,
    }
}

/// A wall that is always 30 cm away only turns a bot around before its own time of 0.6 s if it counts as close.
#[test]
fn walls_are_close() {
    Table::read("aimbeast/walls").check(&[], 30, |row| {
        if row.text("distances") != "0:30 6:30" {
            return Finding::NoRule;
        }
        let range = row.number("Wall Detection Range of each side");
        let mut bot: Vec<_> = RANGES.iter().map(|key| (*key, number(range))).collect();
        let share = "Wall Detection Horizontal Force Swap Threshold";
        bot.push((share, number(row.number(share))));
        bot.push(("DisableWallDetection?", Value::Bool(false)));
        let walls = read_pattern(bot, Vec::new()).value.walls;
        let turns = row.text("changes of its way").split(' ').nth(1);
        let time = turns.and_then(|turn| turn.split_once(':')?.0.parse().ok());
        let is_early = time.is_some_and(|time: f64| time < 0.6);
        if walls.is_some_and(|walls| walls.gap > 30.0) == is_early {
            Finding::Same
        } else {
            Finding::Different(format!("{walls:?}"))
        }
    });
}
