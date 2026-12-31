//! Tests for what a run leaves to the next one.

use super::*;
use crate::SIMULATION;
use crate::samples::{customs, map, runner};
use crate::stage::customs::Customs;
use crate::stage::events::Feat;
use crate::stage::gates::Closing;
use crate::zones::actor::tests::gait;
use crate::zones::actor::{Height, Manner, Manners};
use crate::zones::role::Role;
use contracts::scenario::profiles::{Bot, Pattern};
use contracts::scenario::{BotKind, Bots, Order, Sourced};
use geometry::space::Point;
use physics::obstacles::{Capsule, Obstacles};
use physics::walls::Turning;
use std::sync::Arc;

/// Returns how a bot moves that stays where it is.
fn still(bot: &Bot, _: Option<&Pattern>) -> Manner<Turning> {
    Manner {
        turns: Turning::pair(None, bot.character.movement.speed),
        height: Height::Stopped,
        wings: None,
        legs: None,
        bursts: None,
        beat: SIMULATION.play.beat,
        sweep: None,
        growth: None,
        acts: Arc::default(),
        glider: None,
        hops: None,
        is_raised: false,
        gait: None,
    }
}

/// Returns how one moves by the rules of Aimbeast that does nothing by itself.
fn walking(bot: &Bot, pattern: Option<&Pattern>) -> Manner<Turning> {
    Manner {
        gait: Some(Arc::new(gait())),
        ..still(bot, pattern)
    }
}

/// Lets something happen in a run in which so many bots of a single kind have appeared, after a change of its rules.
fn within(
    count: i32,
    change: impl FnOnce(&mut Customs),
    check: impl FnOnce(&mut Stage<'_, Turning>),
) {
    within_by(&still, count, change, check);
}

/// Does the same with bots that move in some way.
fn within_by(
    manners: Manners<'_, Turning>,
    count: i32,
    change: impl FnOnce(&mut Customs),
    check: impl FnOnce(&mut Stage<'_, Turning>),
) {
    let mut map = map(&[]);
    map.spawn_groups[0].bots = vec!["a".to_owned()];
    let mut rules = customs(&map, 1, 0.0);
    rules.spawning.delay = None;
    change(&mut rules);
    let bots = Bots {
        kinds: vec![BotKind {
            name: "a".to_owned(),
            weight: 1.0,
            places: Vec::new(),
            profile: Some(Sourced::unsourced(runner())),
        }],
        count,
        order: Order::Random,
        ..Bots::default()
    };
    let obstacles = Obstacles::of(&map);
    let roles = [Role::new(&bots.kinds[0], &bots.kinds, &map, &obstacles)];
    let start = (1, SIMULATION.play.beat);
    let mut stage = Stage::new(&bots, &roles, manners, start, false).ruled_by(&rules);
    stage.begin_clock(1.0);
    while stage.spawned.len() < count as usize {
        stage.choose(0);
        stage.place(0.0);
    }
    check(&mut stage);
}

/// Returns the numbers of the slots whose bots live.
fn alive(stage: &Stage<Turning>) -> Vec<usize> {
    let slots = stage.slots.iter().enumerate();
    slots
        .filter(|(_, slot)| slot.bot.is_some())
        .map(|(index, _)| index)
        .collect()
}

/// The game goes through its list of bots by numbers while each one that goes away takes itself out of it, and puts whoever is at the same number after that into the pool too. So every other bot lives on and is in
/// the pool all the same, and an odd number leaves an empty place (`Reset Bots Pool` 344 to 757 in `AI_Spawner_Manager`).
#[test]
fn every_other_bot_lives_on_in_the_pool() {
    for count in 1..6 {
        within(
            count,
            |_| {},
            |stage| {
                let there = stage.spawned.clone();
                stage.run(Task::End, 1.0);
                let gap = (count % 2 == 1).then_some(None);
                let expected: Vec<_> = there.iter().copied().map(Some).chain(gap).collect();
                assert_eq!(stage.pool, expected, "{count}");
                let mut left: Vec<_> = there.into_iter().skip(1).step_by(2).collect();
                left.sort_unstable();
                assert_eq!(alive(stage), left, "{count}");
                assert!(stage.spawned.is_empty());
            },
        );
    }
}

/// A run that begins again keeps that list and those who live, also if the end of the last one has already put the bots back. One that ends nobody's run does it now (`Start Spawning AI` 5985).
#[test]
fn the_pool_stays_for_the_next_run() {
    for is_ended in [true, false] {
        within(
            3,
            |_| {},
            |stage| {
                let there = stage.spawned.clone();
                if is_ended {
                    stage.run(Task::End, 1.0);
                }
                stage.forget(2.0);
                stage.begin_clock(1.0);
                stage.restart(2.0);
                let expected = [Some(there[0]), Some(there[1]), Some(there[2]), None];
                assert_eq!(stage.pool, expected);
                assert_eq!(alive(stage), [there[1]]);
                assert!(stage.spawned.is_empty() && !stage.is_over());
            },
        );
    }
}

/// An empty place lets nobody appear in a try, and stays there for the next run, so there is one more after each run with a single bot (`Spawn Bot From Pool` 107 to 515, `Spawn AI` 3516).
#[test]
fn empty_places_waste_tries() {
    let runs = 4;
    let mut wasted = 0;
    within(
        1,
        |_| {},
        |stage| {
            for run in 1..=runs {
                stage.run(Task::End, f64::from(run));
                stage.forget(f64::from(run));
                stage.begin_clock(1.0);
                stage.restart(f64::from(run));
                let gaps = stage.pool.iter().filter(|entry| entry.is_none()).count();
                assert_eq!((gaps, stage.pool.len()), (run as usize, run as usize + 1));
                stage.choose(0);
                stage.place(f64::from(run));
                while stage.spawned.is_empty() {
                    wasted += 1;
                    stage.place(f64::from(run));
                }
            }
        },
    );
    assert!(wasted > 0);
}

/// Chance can take a bot out of the pool that still lives. That one begins a new life without a death, which knows that it is not the first one, and is in the list only once then. If the player kills it before that, it is in the pool
/// twice (`OnBotDisabled` 10413, `Array_RemoveItem` at 3641).
#[test]
fn those_who_live_on_get_a_new_life() {
    for is_killed in [false, true] {
        within(
            2,
            |_| {},
            |stage| {
                stage.run(Task::End, 1.0);
                stage.forget(1.0);
                stage.begin_clock(1.0);
                stage.restart(1.0);
                let left = alive(stage)[0];
                let last = stage.slots[left].last;
                if is_killed {
                    stage.hit(left, last, f64::INFINITY, 1.0);
                    assert_eq!((stage.kills, alive(stage).len()), (1, 0));
                }
                let there = stage.pool.iter().filter(|it| **it == Some(left));
                assert_eq!(there.count(), 1 + usize::from(is_killed));
                while stage.spawned.len() < 2 {
                    stage.choose(0);
                    stage.place(2.0);
                }
                assert!(stage.pool.is_empty() && stage.slots[left].ghost.is_none());
                assert!(stage.slots[left].last > last);
                assert!(stage.slots[left].was_used);
                assert_eq!(stage.kills, u32::from(is_killed));
            },
        );
    }
}

/// Each run begins with the number of bots that the scenario says. Fewer after an event come back as new ones, and of more, the last ones of the pool go away, with all of its empty places if one of them is among these
/// (`Update Bots Number` 910 and 1100 to 1701).
#[test]
fn the_number_of_bots_is_that_of_the_scenario_again() {
    for (count, asked, expected) in [(3, 1, 3), (3, 5, 3), (2, 0, 2)] {
        within(
            count,
            |rules| {
                rules.events.all = vec![crate::stage::events::Event {
                    cue: crate::stage::events::Cue::Miss,
                    chance: 1.0,
                    feats: vec![Feat::Count(asked)],
                }];
            },
            |stage| {
                stage.miss(1.0);
                assert_eq!(stage.asked, asked);
                stage.run(Task::End, 1.0);
                stage.forget(1.0);
                stage.begin_clock(1.0);
                stage.restart(1.0);
                assert_eq!((stage.asked, stage.most), (i64::from(count), expected));
                let bots = stage.pool.iter().flatten().count();
                assert_eq!(bots, expected, "{asked}: {:?}", stage.pool);
            },
        );
    }
}

/// All spawn points are open as a run begins, also those that a bot of the last one has closed for its life (`Start Spawning AI` 6374, `AI_Spawn` 942).
#[test]
fn spawn_points_open_for_the_next_run() {
    within(
        1,
        |rules| rules.gates.closing = Closing::Lives,
        |stage| {
            stage.run(Task::End, 1.0);
            assert!(stage.is_taken(0));
            stage.forget(1.0);
            stage.begin_clock(1.0);
            stage.restart(1.0);
            assert!(!stage.is_taken(0));
        },
    );
}

/// The last answers of chance stay, and so does the try for the bots that have just gone away, but the choice of the next bot begins with the first one again (`Start Spawning AI` 6485 to 6575).
#[test]
fn chance_keeps_its_last_answers() {
    within(
        1,
        |_| {},
        |stage| {
            let spawner = stage.spawner.as_mut().expect("there is one");
            (spawner.drawn, spawner.opened) = (7, 8);
            stage.run(Task::End, 1.0);
            stage.forget(1.0);
            stage.begin_clock(1.0);
            stage.restart(1.0);
            let spawner = stage.spawner.as_ref().expect("there is one");
            assert_eq!((spawner.drawn, spawner.opened, spawner.current), (7, 8, -1));
            assert!(spawner.next > 1.0 && spawner.next < f64::INFINITY);
            stage.spawn(1.0);
            assert_eq!(stage.spawner.as_ref().map(|it| it.current), Some(0));
        },
    );
}

/// Begins the next run after the end of the last one at a moment, and returns the place of the bot that lives on.
fn begin_next(stage: &mut Stage<Turning>, now: f64) -> usize {
    stage.run(Task::End, now);
    stage.forget(now);
    stage.begin_clock(1.0);
    stage.restart(now);
    alive(stage)[0]
}

/// A bot that lives on and finds no room for a new life goes on where it is. Nothing touches it any more, it has no file, and it still waits for another life, which a later try can give it (AB_M_BOT `Respawn Bot At Location &
/// Initiate` 1034 to 2691).
#[test]
fn those_without_room_go_on_with_their_life() {
    let rules = |rules: &mut Customs| {
        let fitting = &mut rules.gates.fittings[0];
        (fitting.asks, fitting.stays) = (true, false);
        fitting.places[0].z += 100.0;
    };
    within_by(&walking, 2, rules, |stage| {
        let left = begin_next(stage, 1.0);
        let last = stage.slots[left].last;
        stage
            .slots
            .iter_mut()
            .for_each(|slot| slot.bulk.is_solid = true);
        let place = stage.customs.expect("it has rules").gates.fittings[0].places[0];
        stage.guest = Some(Capsule::upright(place, [50.0; 2]));
        while stage.slots[left].felt().is_some() {
            stage.choose(0);
            stage.place(2.0);
        }
        assert_eq!((alive(stage), stage.slots[left].last), (vec![left], last));
        assert!(stage.slots[left].shell.is_blank && !stage.slots[left].shell.is_hidden);
        assert!(stage.pool.contains(&Some(left)) && stage.spawned.is_empty());
        stage.guest = None;
        while stage.spawned.len() < 2 {
            stage.choose(0);
            stage.place(3.0);
        }
        assert!(stage.slots[left].felt().is_some() && stage.slots[left].last > last);
        assert!(!stage.slots[left].shell.is_blank);
    });
}

/// The game destroys a bot that lives on and leaves the world, but it stays in the list of those that wait. So a try that takes it brings nobody (`Spawn AI` 3516, 0x14151f13d).
#[test]
fn lost_bots_of_the_last_run_waste_tries() {
    within(
        2,
        |_| {},
        |stage| {
            let left = begin_next(stage, 1.0);
            let count = stage.pool.len();
            let place = stage.pool.iter().position(|it| *it == Some(left));
            let living = stage.slots[left].bot.as_mut().expect("it lives on");
            living.actor.set_down(Point::new(0.0, 0.0, -1e9));
            stage.lose(left);
            assert!(alive(stage).is_empty());
            assert_eq!(stage.pool.len(), count);
            assert_eq!(stage.pool[place.expect("it waits")], None);
            assert!(!stage.pool.contains(&Some(left)));
        },
    );
}
