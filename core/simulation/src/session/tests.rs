//! Tests for runs.

use super::*;
use crate::samples::{map, runner, weapon};
use crate::scene::perform;
use crate::zones::actor::{Height, Manner};
use contracts::run::{Hit, Later, Moment, Seen, Turn};
use contracts::scenario::map::Map;
use contracts::scenario::profiles::{Gun, Knockback, Player, Range};
use contracts::scenario::{BotKind, Bots, Scenario, Sourced};
use contracts::scene::Show;
use geometry::space::Point;
use physics::walls::Turning;
use std::future::ready;
use std::sync::Arc;

/// Returns a scenario with a bot of 100 health that waits for the first hit, and half a second between
/// two bots.
fn scenario() -> Scenario {
    let place: Map = map(&[]);
    let mut bot = runner();
    bot.waits = true;
    bot.character.health = 100.0;
    bot.respawn_delay = Range::new(0.5, 0.5);
    let mut character = bot.character.clone();
    character.movement.speed = 300.0;
    Scenario {
        time_scale: Sourced::unsourced(1.0),
        geometry: Some(Sourced::unsourced(place)),
        player: Some(Sourced::unsourced(Player {
            character,
            weapons: Vec::new(),
            clear_view: None,
            possession: None,
        })),
        bots: Sourced::unsourced(Bots {
            count: 1,
            kinds: vec![BotKind {
                name: "Bot".to_owned(),
                weight: 1.0,
                places: Vec::new(),
                profile: Some(Sourced::unsourced(bot)),
            }],
            ..Bots::default()
        }),
        ..Scenario::default()
    }
}

/// Plays some turns, and returns the last moment of each.
fn play(turns: &[Turn]) -> Vec<Moment> {
    play_in(&scenario(), turns)
}

/// Returns the scenario with bots that hit for 30 health every 0.2 s after they saw the player for 0.5 s, and
/// push up. The player has 100 health.
fn duel() -> Scenario {
    let mut scenario = scenario();
    let player = scenario.player.as_mut().expect("there is one");
    player.value.character.health = 100.0;
    player.value.character.invincible = false;
    player.value.character.movement.gravity = 980.0;
    let bot = scenario.bots.value.kinds[0].profile.as_mut();
    let mut weapon = weapon();
    weapon.damage.body = 30.0;
    weapon.shot_interval = 0.2;
    weapon.knockback = Some(Knockback {
        up: Range::new(300.0, 300.0),
        ..Knockback::default()
    });
    bot.expect("the bot is known").value.gun = Some(Sourced::unsourced(Gun {
        weapon,
        chance: Some(1.0),
        delay: Range::new(0.5, 0.5),
    }));
    scenario
}

/// Bots shoot after their delay and then at each interval, and what they hit loses health, is pushed and dies.
#[test]
fn bots_shoot_at_the_player() {
    let moments = play_in(
        &duel(),
        &[turn(0.4, None), turn(0.65, None), turn(1.6, None)],
    );
    assert_eq!((moments[1].health, moments[1].deaths), (1.0, 0));
    assert!(
        (moments[2].health - 0.7).abs() < 1e-6,
        "{}",
        moments[2].health
    );
    let eyes = |index: usize| moments[index].eyes.expect("there is a player");
    assert!(eyes(2)[2] > eyes(1)[2] + 20.0, "{:?}", eyes(2));
    assert_eq!(moments[3].deaths, 1);
}

/// A wall between both stops all shots.
#[test]
fn walls_protect_the_player() {
    let mut scenario = duel();
    let map = &mut scenario.geometry.as_mut().expect("there is one").value;
    let mut wall = map.solids[0].clone();
    wall.position = Point::new(1500.0, 0.0, 0.0);
    wall.size = Point::new(10.0, 2000.0, 2000.0);
    map.solids.push(wall);
    let moments = play_in(&scenario, &[turn(1.0, None), turn(2.0, None)]);
    assert_eq!((moments[2].health, moments[2].deaths), (1.0, 0));
}

/// Plays some turns of a scenario, and returns the last moment of each.
fn play_in(scenario: &Scenario, turns: &[Turn]) -> Vec<Moment> {
    let mut turns = turns.iter();
    let mut last = Vec::new();
    let mut talk = |mut moments: Vec<Moment>| {
        last.extend(moments.pop());
        let next: Later<_> = Box::pin(ready(turns.next().cloned()));
        next
    };
    let show = Show::Play {
        seed: 1,
        talk: &mut talk,
    };
    let run = perform(scenario, show, |bot, _| Manner {
        turns: Turning::pair(None, bot.character.movement.speed),
        height: Height::Stopped,
        wings: None,
        legs: None,
        bursts: None,
        sweep: None,
        growth: None,
        acts: Arc::default(),
        glider: None,
        hops: None,
        is_raised: false,
    });
    finish(run).expect("no turn has to wait");
    last
}

/// Returns a turn until some time, with a hit on the bot with a number if one is wanted. It happened later
/// than the turn began, so it counts from there.
fn turn(until: f64, hit: Option<(u64, f64)>) -> Turn {
    let hits = hit.map(|(number, damage)| Hit {
        slot: 0,
        number,
        damage,
        time: until - 0.1,
    });
    Turn {
        until,
        hits: hits.into_iter().collect(),
        ..Turn::default()
    }
}

/// The first hit wakes a bot, enough of them kill it, and the next one appears after the delay.
#[test]
fn hits_wake_and_kill() {
    let moments = play(&[
        turn(0.5, None),
        turn(1.0, Some((1, 60.0))),
        turn(1.4, Some((1, 60.0))),
        turn(2.0, Some((1, 60.0))),
    ]);
    let bots: Vec<_> = moments.iter().map(|it| it.bots[0].clone()).collect();
    let place = |index: usize| bots[index].as_ref().map(|bot: &Seen| bot.place[0]);
    assert_eq!(place(0), Some(0.0));
    assert_eq!(place(1), Some(0.0));
    assert!(place(2) > Some(300.0), "{:?}", place(2));
    let health = bots[2].as_ref().map(|bot| bot.health);
    assert_eq!(health, Some(40.0));
    assert_eq!(bots[3], None);
    let next = bots[4].as_ref().expect("the next bot is there");
    assert_eq!((next.number, next.health), (2, 100.0));
}

/// A dead bot waits until all others of its group are dead, and then all of them come back after the delay of the one that
/// died last, which `FUN_141204630` of KovaaKs draws for each of them. One without a group does not wait.
#[test]
fn groups_come_back_at_once() {
    let mut scenario = scenario();
    let bots = &mut scenario.bots.value;
    let (count, kind) = (3, bots.kinds[0].clone());
    bots.count = count;
    bots.kinds = [(Some(4), 0.5), (Some(4), 1.0), (None, 0.5)]
        .into_iter()
        .map(|(group, delay)| {
            let mut kind = kind.clone();
            let bot = &mut kind.profile.as_mut().expect("the bot is known").value;
            (bot.group, bot.respawn_delay) = (group, Range::new(delay, delay));
            kind
        })
        .collect();
    let kill = |slot: usize, number: u64, until: f64| {
        let mut turn = turn(until, Some((number, 200.0)));
        turn.hits[0].slot = slot;
        turn
    };
    let turns = [
        kill(0, 1, 0.5),
        kill(2, 3, 0.6),
        turn(1.5, None),
        kill(1, 2, 1.6),
        turn(2.2, None),
        turn(2.7, None),
    ];
    let moments = play_in(&scenario, &turns);
    let there = moments
        .iter()
        .map(|it| [0, 1, 2].map(|slot| it.bots[slot].is_some()));
    let expected = [
        [true; 3],
        [false, true, true],
        [false, true, false],
        [false, true, true],
        [false, false, true],
        [false, false, true],
        [true; 3],
    ];
    assert_eq!(there.collect::<Vec<_>>(), expected);
}

/// The player moves by the keys, and bots look where the player is.
#[test]
fn players_move() {
    let turns = [1.0, 2.0].map(|until| Turn {
        keys: [0.0, 5.0],
        ..turn(until, (until == 1.0).then_some((1, 0.0)))
    });
    let moments = play(&turns);
    let last = moments.last().expect("there are three");
    let eyes = last.eyes.expect("there is a player");
    assert!((eyes[1] - 600.0).abs() < 15.0, "{eyes:?}");
    let bot = last.bots[0].as_ref().expect("the bot lives");
    assert!(bot.place[1] > 50.0, "{bot:?}");
    assert!((last.time - 2.0).abs() < 0.02);
}
