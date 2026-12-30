//! Tests of the points of a scenario.

use super::gallery::Gallery;
use super::perfect::Aim;
use super::score;
use crate::samples::{runner, weapon};
use contracts::scenario::profiles::{Bot, Magazine, Player, Projectile, Range, Weapon};
use contracts::scenario::{BotKind, Bots, Order, Scenario, Sourced};
use contracts::score::{Best, FactKind, Score};

/// Returns a bot that dies after some damage and gives points.
fn bot(health: f64) -> Bot {
    let mut bot = runner();
    bot.character.health = health;
    bot.respawn_delay = Range::new(0.0, 0.0);
    bot.scores = true;
    bot
}

/// Returns a scenario of a minute with these bots after each other, a weapon with ten shots a second and a point for each
/// kill.
fn scenario(bots: &[Bot]) -> Scenario {
    let names = bots.iter().zip(0..);
    let kinds = names.map(|(bot, index)| BotKind {
        name: format!("Bot {index}"),
        weight: 1.0,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(bot.clone())),
    });
    let gun = Weapon {
        shot_interval: 0.1,
        ..weapon()
    };
    let mut scenario = Scenario {
        time_limit: Sourced::unsourced(60.0),
        time_scale: Sourced::unsourced(1.0),
        player: Some(Sourced::unsourced(Player {
            character: runner().character,
            weapons: vec![Sourced::unsourced(gun)],
            clear_view: None,
            possession: None,
            above: None,
            rocket: None,
            course: Vec::new(),
            mirrors: Vec::new(),
            touches: false,
            bite: 0.0,
        })),
        bots: Sourced::unsourced(Bots {
            count: 1,
            kinds: kinds.collect(),
            turns: Vec::new(),
            order: Order::InTurn,
            together: false,
        }),
        ..Scenario::default()
    };
    scenario.points.per_kill.value = 1.0;
    scenario
}

/// Returns the weapon of a scenario.
fn gun(scenario: &mut Scenario) -> &mut Weapon {
    let player = scenario.player.as_mut().expect("there is a player");
    &mut player.value.weapons[0].value
}

/// Reckons with a scenario that gives points.
fn reckon(scenario: &Scenario) -> Score {
    score(scenario).expect("there are points")
}

/// Returns the highest score and its time, rounded to thousandths.
fn best(scenario: &Scenario) -> Option<[f64; 2]> {
    let round = |value: f64| (value * 1000.0).round() / 1000.0;
    let Best { points, time } = reckon(scenario).best?;
    Some([points, time].map(round))
}

/// Tells whether a sentence of a kind has these words.
fn says(score: &Score, kind: FactKind, words: &str) -> bool {
    let mut facts = score.facts.iter();
    facts.any(|fact| fact.kind == kind && fact.text.contains(words))
}

/// Each shot kills, and the time ends the run. Shots that are closer than frames all count.
#[test]
fn each_shot_counts() {
    let mut scenario = scenario(&[bot(1.0)]);
    assert_eq!(best(&scenario), Some([600.0, 60.0]));
    assert!(says(&reckon(&scenario), FactKind::Free, "always one"));
    gun(&mut scenario).shot_interval = 0.01;
    assert_eq!(best(&scenario), Some([6000.0, 60.0]));
}

/// A game that is twice as fast has twice as many shots in the same time.
#[test]
fn speed_of_the_game_counts() {
    let mut scenario = scenario(&[bot(1.0)]);
    scenario.time_scale.value = 2.0;
    assert_eq!(best(&scenario), Some([1200.0, 60.0]));
}

/// Ten shots take a second, and the magazine another one, so there are 30 magazines in a minute.
#[test]
fn magazines_are_loaded_again() {
    let mut scenario = scenario(&[bot(1.0)]);
    gun(&mut scenario).magazine = Some(Magazine {
        shots: 10.0,
        reload_time: 1.1,
        shots_per_hit: 0.0,
        shots_per_kill: 0.0,
    });
    assert_eq!(best(&scenario), Some([300.0, 60.0]));
}

/// A bot that comes back after a second limits the score.
#[test]
fn late_bots_limit_the_score() {
    let mut late = bot(1.0);
    late.respawn_delay = Range::new(1.0, 2.0);
    let scenario = scenario(&[late]);
    assert_eq!(best(&scenario), Some([60.0, 60.0]));
    assert!(says(&reckon(&scenario), FactKind::Limit, "for 90% of"));
}

/// The run ends with the last life of the bots or with enough kills.
#[test]
fn runs_end_early() {
    let mut scenario = scenario(&[bot(1.0)]);
    scenario.bot_lives.value = vec![5.0];
    assert_eq!(best(&scenario), Some([5.0, 0.4]));
    scenario.bot_lives.value.clear();
    scenario.kill_limit.value = Some(11.0);
    assert_eq!(best(&scenario), Some([11.0, 1.0]));
}

/// Kills that add more time than they take never end a run.
#[test]
fn some_runs_never_end() {
    let mut scenario = scenario(&[bot(1.0)]);
    scenario.time_per_kill.value = 1.0;
    assert_eq!(best(&scenario), None);
    assert!(says(&reckon(&scenario), FactKind::Limit, "never ends"));
}

/// Bots that only wait for a time are no targets, and the next one is there at once.
#[test]
fn timers_are_skipped() {
    let mut timer = bot(1.0);
    timer.scores = false;
    let scenario = scenario(&[timer.clone(), bot(1.0)]);
    assert_eq!(best(&scenario), Some([600.0, 60.0]));
    assert_eq!(score(&self::scenario(&[timer])), None);
}

/// Somebody who clicks has rows by kills a second. A run that needs more shots than the weapon has is left out.
#[test]
fn clicks_have_kills_a_second() {
    let mut scenario = scenario(&[bot(1.0)]);
    scenario.losses.per_miss.value = 0.5;
    let table = reckon(&scenario).table;
    assert_eq!(table.columns, ["100%", "90%", "80%", "70%"]);
    assert_eq!(table.rows[0].name, "1");
    let points: Vec<_> = table.rows[0].points.iter().flatten().collect();
    assert_eq!(points.len(), 4);
    assert!((points[2] - 52.5).abs() < 1e-9);
    gun(&mut scenario).shot_interval = 0.5;
    let table = reckon(&scenario).table;
    assert_eq!(table.rows[3].name, "2");
    let is_there: Vec<_> = table.rows[3].points.iter().map(Option::is_some).collect();
    assert_eq!(is_there, [true, false, false, false]);
}

/// Without a loss for misses, one column is enough.
#[test]
fn even_columns_are_one() {
    let table = reckon(&scenario(&[bot(1.0)])).table;
    assert!(table.columns.is_empty());
    assert!(table.rows.iter().all(|row| row.points.len() == 1));
}

/// Somebody who tracks has rows by accuracy, and nobody to compete with.
#[test]
fn tracking_has_accuracies() {
    let mut scenario = scenario(&[bot(100.0)]);
    scenario.points.per_kill.value = 0.0;
    scenario.points.per_damage.value = 1.0;
    let score = reckon(&scenario);
    assert_eq!(score.table.label, "Accuracy");
    let points: Vec<_> = score.table.rows.iter().map(|row| row.points[0]).collect();
    let accuracies = [600.0, 540.0, 480.0, 420.0, 360.0, 300.0];
    assert_eq!(points, accuracies.map(Some));
    assert_eq!(score.duel, None);
}

/// With the cost that the helper names, the fast and the careful player get the same.
#[test]
fn duels_can_be_level() {
    let mut scenario = scenario(&[bot(1.0)]);
    let duel = reckon(&scenario).duel.expect("somebody clicks");
    assert_eq!([duel.fast.rate, duel.careful.rate], [2.5, 1.5]);
    assert_eq!([duel.fast.points, duel.careful.points], [150.0, 90.0]);
    assert_eq!([duel.level, duel.balanced], [Some(1.2), Some(1.2)]);
    scenario.losses.per_miss.value = 1.2;
    scenario.losses.stops_at_zero = true;
    let duel = reckon(&scenario).duel.expect("somebody clicks");
    assert!((duel.fast.points - duel.careful.points).abs() < 3.0);
    assert_eq!(duel.level, Some(1.2));
}

/// If the accuracy multiplies the score, a miss has to cost less for that.
#[test]
fn accuracy_changes_what_is_level() {
    let mut scenario = scenario(&[bot(1.0)]);
    scenario.multipliers.accuracy.value = 1.0;
    let duel = reckon(&scenario).duel.expect("somebody clicks");
    assert_eq!(duel.balanced, Some(1.2));
    assert!(duel.level.is_some_and(|level| level < 1.0));
}

/// Returns the damage that gives points of a shot with some bullets at a bot, if only the health that is left does.
fn counted(health: f64, bullets: f64, projectile: Option<Projectile>) -> f64 {
    let mut scenario = scenario(&[bot(health)]);
    scenario.points.capped_damage.value = true;
    let weapon = gun(&mut scenario);
    weapon.damage.body = 30.0;
    weapon.bullets = bullets;
    weapon.projectile = projectile;
    let weapon = weapon.clone();
    let mut gallery = Gallery::new(&scenario);
    gallery.fill(0.0);
    gallery.shoot(0, &weapon, Aim::Body, 0.0).damage
}

/// Bullets that hit at once all count up to the health before the shot (0x141088cb0 and 0x141084a50 of KovaaKs 3.9.16).
#[test]
fn bullets_are_capped_alone() {
    assert_eq!(counted(100.0, 1.0, None), 30.0);
    assert_eq!(counted(20.0, 1.0, None), 20.0);
    assert_eq!(counted(100.0, 5.0, None), 150.0);
    assert_eq!(counted(20.0, 5.0, None), 100.0);
}

/// Projectiles count up to the health after their damage (0x1410786b0 and 0x141078a10 of KovaaKs 3.9.16).
#[test]
fn projectiles_that_kill_give_nothing() {
    let bullet = Some(Projectile {
        speed: 10_000.0,
        gravity: 0.0,
        radius: 10.0,
        explosion_radius: 0.0,
        has_trail: false,
    });
    assert_eq!(counted(30.0, 1.0, bullet), 0.0);
    assert_eq!(counted(50.0, 1.0, bullet), 20.0);
    assert_eq!(counted(100.0, 1.0, bullet), 30.0);
    assert_eq!(counted(70.0, 3.0, bullet), 40.0);
}
