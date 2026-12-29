//! Compares points and scores with recordings of the game.

use crate::Aimbeast;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, text};
use crate::file::schema::{BOT, SCENARIO};
use crate::recorded::{NAME, Records, check_report, file, moving, read_bot, read_weapon, scenario};
use crate::score::factor::event_points;
use contracts::Effort;
use contracts::report::Report;
use contracts::scenario::{Multipliers, Scenario};
use contracts::trainer::{FileName, Trainer};
use geometry::maths::Maths;
use support::recorded::{Finding, Table, compare};

/// Points of a run in the table about scores.
const POINTS: f64 = 1000.0;

/// Reads a scenario with these records, whose only bot has some others, and reports what is lost.
fn read_scenario(records: Vec<NamedValue>, bot: Vec<NamedValue>) -> (Scenario, Report) {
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
    found.expect("the scenario can be read")
}

/// Returns what the neutral scenario multiplies the points of the table's run by: 64 % accuracy, 25 % of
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
    let factors = powers.map(|(base, power)| f64::power(base, power.value));
    factors.into_iter().product()
}

/// The other game counts each bullet of a shot as a shot and as a hit, so one bullet in the place of three gets the points of
/// all of them.
#[test]
fn one_bullet_scores_for_all_of_a_shot() {
    let mut weapon = read_weapon(Vec::new()).value;
    weapon.is_automatic = true;
    weapon.bullets = 3.0;
    let mut scenario = scenario(read_bot(moving(), Vec::new()).value, weapon);
    scenario.points.per_body_hit.value = 2.0;
    scenario.points.per_headshot.value = 2.0;
    scenario.losses.per_miss.value = 0.5;
    let score = |shots: f64, hits: f64| 2.0 * hits - 0.5 * (shots - hits);
    let points = event_points(&scenario);
    let [body, head, miss] = [1, 2, 3].map(|index: usize| points[index].value);
    assert_eq!(
        [body, head, -miss],
        [score(3.0, 3.0), score(3.0, 3.0), score(3.0, 0.0)]
    );
}

/// A run gets the same score.
#[test]
fn scores_are_the_same() {
    Table::read("aimbeast/scores").check(&[], 2, |row| {
        if row.text("ScoringSystem") != "NORMAL" {
            return Finding::NoRule;
        }
        let names = ["PrimaryScoreMultiplier", "SecondaryScoreMultiplier"];
        let (scenario, _) = read_scenario(row.records(&SCENARIO, &names), Vec::new());
        let found = POINTS * factor(&scenario.multipliers);
        compare(&[found], &[row.number("final score")])
    });
}

/// Returns a scenario that gives points for kills and multiplies them by powers of the accuracy
/// and of another part, which is 0 for both at the start.
fn scored(accuracy: f64, critical_rate: f64) -> Scenario {
    let mut scenario = scenario(
        read_bot(moving(), Vec::new()).value,
        read_weapon(Vec::new()).value,
    );
    scenario.points.per_kill.value = 10.0;
    scenario.multipliers.accuracy.value = accuracy;
    scenario.multipliers.critical_rate.value = critical_rate;
    scenario
}

/// Writes a scenario, reads it again, and returns what multiplies its score.
fn rewritten(scenario: &Scenario) -> Multipliers {
    let new = Aimbeast.write(scenario, Effort::Quick.into(), &mut Report::default());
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
        let mut scenario = scored(accuracy, 0.0);
        scenario.points.per_kill.value = 0.0;
        scenario.points.per_second_left.value = 1.0;
        scenario.kill_limit.value = Some(20.0);
        let found = rewritten(&scenario);
        assert_eq!([found.accuracy.value, found.time_left.value], expected);
    }
}

/// A hit or a kill gives as many points. Those below 0 are reported. Points for the life of a bot are no number of the neutral scenario.
#[test]
fn hits_and_kills_give_the_same_points() {
    let factors = [
        ("ScorePerBodyHit", "BodyHitScoreMultiplier"),
        ("ScorePerHeadshot", "HeadshotScoreMultiplier"),
        ("ScorePerKill", "KillScoreMultiplier"),
    ];
    Table::read("aimbeast/points").check(&[], 36, |row| {
        let names = factors.iter().find(|(key, _)| *key == row.text("key"));
        let (key, multiplier) = *names.expect("the key gives points");
        if row.is_on("DivideByLifetime") {
            return Finding::NoRule;
        }
        let records = vec![(key, number(row.number("its value")))];
        let bot = vec![(multiplier, number(row.number("multiplier of the bot")))];
        let (scenario, report) = read_scenario(records, bot);
        let points = scenario.points;
        let found = [&points.per_body_hit, &points.per_headshot, &points.per_kill];
        if row.number("its value") < 0.0 {
            let reasons = report.entries.iter().flat_map(|entry| &entry.reasons);
            return check_report(&Vec::from_iter(reasons.copied()), "not a usable number");
        }
        let found = found.map(|points| points.value).into_iter().sum();
        compare(&[found], &[row.number("added points")])
    });
}
