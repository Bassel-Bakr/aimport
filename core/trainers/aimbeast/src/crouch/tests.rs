//! Compares how bots crouch with recordings of the game.

use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use crate::file::parts::scenario_text;
use crate::file::parts::text;
use crate::file::schema::MOVEMENT;
use crate::recorded::Records;
use crate::recorded::SPEED;
use crate::recorded::both;
use crate::recorded::moving;
use crate::recorded::read_bot;
use contracts::model::profiles::Crouching;
use contracts::model::profiles::Held;
use support::recorded::Finding;
use support::recorded::Row;
use support::recorded::Table;
use support::recorded::compare_equal;
use support::recorded::compare_within;

/// Number of tries to crouch for a mean time.
const TRIES: usize = 400_000;

/// Returns the records of a capsule with the settings of a row for crouching.
fn croucher(row: &Row) -> Vec<NamedValue> {
    let mut records = moving();
    records.push(("BotType", text("CAPSULE")));
    records.extend(both(
        ["CapsuleHeightMin", "CapsuleHeightMax"],
        row.number("CapsuleHeight"),
    ));
    if let [height, speed] = row.numbers("own height and speed")[..] {
        records.extend([
            ("OverrideCrouchHeightM?", Value::Bool(true)),
            ("OverrideCrouchHeight", number(height)),
            ("OverrideCrouchSpeedM?", Value::Bool(true)),
            ("OverrideCrouchSpeed", number(speed)),
        ]);
    }
    records
}

/// A bot that crouches is as high and as fast. AimPort does not say that going down and up takes a
/// moment.
#[test]
fn crouching_bots_have_the_same_size() {
    let names = ["CrouchHeightMultiplier", "CrouchSpeedMultiplier"];
    Table::read("aimbeast/crouch_shape").check(&[], 154, |row| {
        let time = row.number("second");
        let is_down = (0.75..=1.5).contains(&time);
        if !is_down && (0.5..1.75).contains(&time) && time != 0.5 {
            return Finding::NoRule;
        }
        let mut profile = row.records(&MOVEMENT, &names);
        profile.extend([
            ("CanCrouch?", Value::Bool(true)),
            ("CrouchTimer", number(0.5)),
            ("CrouchChance", number(0.5)),
        ]);
        let bot = read_bot(croucher(row), profile).value;
        let crouching = bot.patterns[0].value.crouching.filter(|_| is_down);
        let [height, speed] = crouching.map_or([1.0; 2], |it| [it.height, it.speed]);
        let half = bot.character.hitbox.height * height / 2.0;
        let columns = ["half of its height", "MaxWalkSpeed"];
        let expected = columns.map(|column| row.number(column));
        compare_within(1e-3, &[half, SPEED * speed], &expected)
    });
}

/// Returns when a bot goes down and up for the answers of the dice: it tries after each time, and
/// a success starts the time that it stays down anew.
fn moves(timer: f64, time: f64, answers: impl IntoIterator<Item = bool>) -> Vec<[f64; 2]> {
    let mut found: Vec<[f64; 2]> = Vec::new();
    for (number, _) in (1..).zip(answers).filter(|(_, answer)| *answer) {
        let now = f64::from(number) * timer;
        match found.last_mut() {
            Some([_, up]) if now < *up + 1e-6 => *up = now + time,
            _ => found.push([now, now + time]),
        }
    }
    found
}

/// Reads how a bot of some type crouches with these settings.
fn crouching(kind: &str, can: bool, [timer, time, chance]: [f64; 3]) -> Option<Crouching> {
    let mut bot = moving();
    bot.push(("BotType", scenario_text(kind)));
    let mut profile = vec![
        ("CanCrouch?", Value::Bool(can)),
        ("CrouchTimer", number(timer)),
        ("CrouchChance", number(chance)),
    ];
    profile.extend(both(["CrouchTimeMin", "CrouchTimeMax"], time));
    read_bot(bot, profile).value.patterns[0].value.crouching
}

/// A bot goes down and up as [`moves`] says, and AimPort has the mean times of that.
#[test]
fn bots_crouch_as_long() {
    Table::read("aimbeast/crouch_times").check(&[], 0, |row| {
        let (timer, kind) = row
            .text("CrouchTimer")
            .split_once(" for ")
            .unwrap_or_default();
        let time = row.number("CrouchTimeMin");
        if !kind.is_empty() {
            let (kind, can) = kind.split_once(", CanCrouch? ").expect("the cell has both");
            let timer = timer.parse().expect("the cell starts with a number");
            let tries = crouching(kind, can == "yes", [timer, time, 0.5]).is_some();
            let found = if tries { "tries" } else { "never tries" };
            return compare_equal(found, row.text("moves"));
        }
        let timer = row.number("CrouchTimer");
        let answers = row
            .text("answers of the dice")
            .chars()
            .map(|answer| answer == 'y');
        let found = moves(timer, time, answers);
        let found = found.iter().flat_map(|[down, up]| [*down, *up]);
        let words = row.text("moves").split(' ');
        let expected: Vec<f64> = words.filter_map(|word| word.parse().ok()).collect();
        let finding = compare_within(1e-3, &found.collect::<Vec<_>>(), &expected);
        if finding == Finding::Same {
            mean_times(timer, time)
        } else {
            finding
        }
    });
}

/// Compares the mean times of many tries with those of AimPort.
fn mean_times(timer: f64, time: f64) -> Finding {
    let chance = 0.3;
    let mut seed = 1_u32;
    let answers = std::iter::repeat_with(move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(seed) / f64::from(u32::MAX) < chance
    });
    let found = moves(timer, time, answers.take(TRIES));
    let count = found.len() as f64;
    let down = found.iter().map(|[down, up]| up - down).sum::<f64>() / count;
    let all = (found[found.len() - 1][1] - found[0][0]) / count;
    let Some(Crouching {
        interval,
        held: Held::ByChance(share),
        ..
    }) = crouching("CAPSULE", true, [timer, time, chance])
    else {
        return Finding::Different("it does not crouch".to_owned());
    };
    let interval = interval.mean();
    let own = [
        interval / (1.0 - share),
        interval / (1.0 - share) + interval / share,
    ];
    compare_within(0.02 * all, &own, &[down, all])
}
