//! Compares how bots jump, also with jetpacks, with recordings of the game.

use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use crate::file::parts::text;
use crate::file::schema::BOT;
use crate::file::schema::MOVEMENT;
use crate::recorded::NAME;
use crate::recorded::Records;
use crate::recorded::STEP;
use crate::recorded::both;
use crate::recorded::moving;
use crate::recorded::read_bot;
use crate::recorded::read_pattern;
use contracts::model::profiles::Held;
use contracts::model::profiles::Jumps;
use support::recorded::Finding;
use support::recorded::Table;
use support::recorded::compare_within;

/// How much later than its time a jump can be for each jump before it.
const LATE: f64 = 0.011;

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
