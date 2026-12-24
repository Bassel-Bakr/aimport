//! Compares points and scores with recordings of the game.

use crate::Aimbeast;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use crate::file::parts::text;
use crate::file::schema::BOT;
use crate::file::schema::SCENARIO;
use crate::recorded::NAME;
use crate::recorded::Records;
use crate::recorded::file;
use crate::recorded::moving;
use crate::recorded::read_bot;
use crate::recorded::read_weapon;
use crate::recorded::scenario;
use contracts::Effort;
use contracts::model::Multipliers;
use contracts::model::Scenario;
use contracts::report::Report;
use contracts::trainer::FileName;
use contracts::trainer::Trainer;
use support::recorded::Finding;
use support::recorded::Known;
use support::recorded::Row;
use support::recorded::Table;
use support::recorded::compare;

/// Points of a run in the table about scores.
const POINTS: f64 = 1000.0;

/// Reads a scenario with these records, whose only bot has some others.
fn read_scenario(records: Vec<NamedValue>, bot: Vec<NamedValue>) -> Scenario {
    let mut all = vec![
        ("CharacterProfile", text(NAME)),
        ("Map", text(NAME)),
        ("TimeLimit", number(60.0)),
        ("TimeScale", number(1.0)),
        ("Bots", Value::Strs(vec![NAME.into()])),
        ("BotNumber", Value::Int(1)),
    ];
    all.extend(records);
    let scenario = file(&SCENARIO, all).content;
    let bot = file(&BOT, bot).content;
    let find = |name: &FileName| (name.to_string() == "file.bot").then(|| bot.clone());
    let found = Aimbeast.read(&scenario, NAME, &find);
    found.expect("the scenario can be read").0
}

/// Returns what the model multiplies the points of the table's run by: 64 % accuracy, 25 % of
/// the hits on the head, 49 damage, 4 kills for each death, and 16 s left.
fn factor(multipliers: &Multipliers) -> f64 {
    let Multipliers {
        accuracy,
        damage_efficiency,
        kill_efficiency,
        critical_rate,
        damage_done,
        kills_per_death,
        time_left,
    } = multipliers;
    assert_eq!([damage_efficiency.value, kill_efficiency.value], [0.0; 2]);
    let powers = [
        (0.64, accuracy),
        (0.25, critical_rate),
        (49.0, damage_done),
        (4.0, kills_per_death),
        (16.0, time_left),
    ];
    let factors = powers.map(|(base, power)| f64::powf(base, power.value));
    factors.into_iter().product()
}

/// A run gets the same score.
#[test]
fn scores_are_the_same() {
    Table::read("aimbeast/scores").check(&[], 2, |row| {
        if row.text("ScoringSystem") != "NORMAL" {
            return Finding::NoRule;
        }
        let names = ["PrimaryScoreMultiplier", "SecondaryScoreMultiplier"];
        let model = read_scenario(row.records(&SCENARIO, &names), Vec::new());
        let found = POINTS * factor(&model.multipliers);
        compare(&[found], &[row.number("final score")])
    });
}

/// Returns a scenario that gives points for kills and multiplies them by powers of the accuracy
/// and of another part, which is 0 for both at the start.
fn scored(accuracy: f64, critical_rate: f64) -> Scenario {
    let mut model = scenario(
        read_bot(moving(), Vec::new()).value,
        read_weapon(Vec::new()).value,
    );
    model.points.per_kill.value = 10.0;
    model.multipliers.accuracy.value = accuracy;
    model.multipliers.critical_rate.value = critical_rate;
    model
}

/// Writes a scenario, reads it again, and returns what multiplies its score.
fn rewritten(model: &Scenario) -> Multipliers {
    let new = Aimbeast.write(model, Effort::Quick, &mut Report::default());
    let new = new.expect("the scenario can be written");
    let found = Aimbeast.read(&new.content, NAME, &|_| None);
    found.expect("the scenario can be read").0.multipliers
}

/// A new scenario multiplies by the same power, if two square roots are enough for that.
#[test]
fn new_scenarios_multiply_by_the_same() {
    for powers in [[0.0; 2], [0.5, 0.0], [1.0, 0.0], [0.5, 0.5], [0.0, 1.0]] {
        let found = rewritten(&scored(powers[0], powers[1]));
        assert_eq!([found.accuracy.value, found.critical_rate.value], powers);
    }
    let found = rewritten(&scored(1.0, 1.0));
    assert_eq!(
        [found.accuracy.value, found.critical_rate.value],
        [1.0, 0.0]
    );
}

/// A run that is scored by its time left has that as its score. If the accuracy counts too, the
/// score is the square root of both, which ranks runs in the same order.
#[test]
fn new_races_rank_runs_by_the_same() {
    for (accuracy, expected) in [(0.0, [0.0, 1.0]), (1.0, [0.5, 0.5])] {
        let mut model = scored(accuracy, 0.0);
        model.points.per_kill.value = 0.0;
        model.points.per_second_left.value = 1.0;
        model.kill_limit.value = Some(20.0);
        let found = rewritten(&model);
        assert_eq!([found.accuracy.value, found.time_left.value], expected);
    }
}

/// Returns the points of a row and the factor of its bot.
fn value_and_factor(row: &Row) -> [f64; 2] {
    ["its value", "multiplier of the bot"].map(|name| row.number(name))
}

/// Returns the points of a row before they are rounded.
fn points(row: &Row) -> f64 {
    value_and_factor(row).into_iter().product()
}

/// A hit or a kill gives as many points. Points for the life of a bot are no number of the model.
#[test]
fn hits_and_kills_give_the_same_points() {
    let factors = [
        ("ScorePerBodyHit", "BodyHitScoreMultiplier"),
        ("ScorePerHeadshot", "HeadshotScoreMultiplier"),
        ("ScorePerKill", "KillScoreMultiplier"),
    ];
    let known = [
        Known {
            reason: "AimPort gives no points below 0. No known file has them",
            has: |row| !row.is_on("DivideByLifetime") && points(row) < -0.5,
        },
        Known {
            reason: "AimPort rounds the points before the factor of the bot. It changes no known file",
            has: |row| {
                let [value, factor] = value_and_factor(row);
                let is_counted = !row.is_on("DivideByLifetime") && value > 0.0;
                is_counted && points(row).round() != (value.round() * factor).round()
            },
        },
    ];
    Table::read("aimbeast/points").check(&known, 36, |row| {
        let names = factors.iter().find(|(key, _)| *key == row.text("key"));
        let (key, multiplier) = *names.expect("the key gives points");
        if row.is_on("DivideByLifetime") {
            return Finding::NoRule;
        }
        let records = vec![(key, number(row.number("its value")))];
        let bot = vec![(multiplier, number(row.number("multiplier of the bot")))];
        let points = read_scenario(records, bot).points;
        let found = [&points.per_body_hit, &points.per_headshot, &points.per_kill];
        let found = found.map(|points| points.value).into_iter().sum();
        compare(&[found], &[row.number("added points")])
    });
}
