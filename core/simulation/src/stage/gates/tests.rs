//! Tests for where bots appear.

use super::*;
use crate::SIMULATION;
use crate::samples::{customs, map, runner};
use crate::stage::chain::Task;
use crate::stage::customs::Customs;
use crate::stage::events::{Cue, Event, Feat};
use crate::zones::actor::{Height, Manner};
use crate::zones::role::Role;
use contracts::scenario::profiles::{Bot, Pattern};
use contracts::scenario::{BotKind, Bots, Order, Sourced};
use physics::obstacles::Obstacles;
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

/// Lets something happen in a run with a single kind of bot, after a change of its rules.
fn within(
    change: impl FnOnce(&mut Customs, &mut Bot),
    check: impl FnOnce(&mut Stage<'_, Turning>),
) {
    let mut map = map(&[]);
    map.spawn_groups[0].bots = vec!["a".to_owned()];
    let mut rules = customs(&map, 1, 0.0);
    rules.spawning.delay = None;
    let mut bot = runner();
    change(&mut rules, &mut bot);
    let bots = Bots {
        kinds: vec![BotKind {
            name: "a".to_owned(),
            weight: 1.0,
            places: Vec::new(),
            profile: Some(Sourced::unsourced(bot)),
        }],
        count: 1,
        order: Order::Rounds,
        ..Bots::default()
    };
    let obstacles = Obstacles::of(&map);
    let roles = [Role::new(&bots.kinds[0], &bots.kinds, &map, &obstacles)];
    let start = (1, SIMULATION.play.beat);
    let mut stage = Stage::new(&bots, &roles, &still, start, true).ruled_by(&rules);
    check(&mut stage);
}

/// A bot without a file goes away like one from before version 1.4: it closes the point at which it has appeared, wherever it is (AB_M_BOT `Disable Spawn` 687, 1416). One with a newer file
/// only closes what is near.
#[test]
fn bots_without_a_file_close_their_point() {
    let rules = |rules: &mut Customs, _: &mut Bot| {
        rules.gates.closing = Closing::Deaths;
        rules.gates.reach = Reach::Ball(1.0);
        rules.gates.points[0].place.x += 500.0;
    };
    within(rules, |stage| {
        let closed = [(0, 1.0), (-1, 2.0)].map(|(kind, now)| {
            stage.choose(kind);
            stage.place(now);
            assert_eq!(stage.spawned, [0]);
            stage.run(Task::Die(0), now + 0.5);
            assert!(stage.spawned.is_empty());
            stage.locks[0].is_closed
        });
        assert_eq!(closed, [false, true]);
    });
}

/// `END SESSION` after a round stops the spawner and the events first, and only then asks the player to end the run. So both are over too if nobody is there to do that (`Spawn AI`
/// 2745 to 3001).
#[test]
fn rounds_end_without_a_player() {
    let rules = |rules: &mut Customs, _: &mut Bot| {
        rules.spawning.ends_round = true;
        rules.spawning.weights = 1;
    };
    within(rules, |stage| {
        stage.is_deserted = true;
        stage.timers = vec![7.0];
        for _ in 0..2 {
            stage.beat_once(0.0);
        }
        assert_eq!((stage.spawned.len(), &stage.timers[..]), (1, &[7.0][..]));
        stage.run(Task::Die(0), 1.0);
        stage.beat_once(1.0);
        assert_eq!(stage.timers, [f64::INFINITY]);
        assert!(
            stage
                .spawner
                .as_ref()
                .is_some_and(|it| it.next == f64::INFINITY)
        );
    });
}

/// A bot that appears in the air has the place of the point itself, but without its file, half of its height is added like for all others (`Respawn Bot At Location & Initiate` 922). Who has moved to a
/// free place stays there.
#[test]
fn bots_without_a_file_stand_on_their_point() {
    let step = |lifts: bool, is_lifted: bool, moves: bool| {
        let fitting = Fitting {
            body: [30.0, 90.0],
            lifts,
            asks: true,
            moves,
            stays: true,
            ..Fitting::default()
        };
        let free = moves.then_some(Point::new(5.0, 0.0, 0.0));
        let step = fitting.step(free, 100.0, is_lifted).expect("it appears");
        [step.x, step.z]
    };
    assert_eq!(step(false, false, false), [0.0, 0.0]);
    assert_eq!(step(false, true, false), [0.0, 100.0]);
    assert_eq!(step(true, true, false), [0.0, 10.0]);
    assert_eq!(step(false, true, true), [5.0, 0.0]);
    assert_eq!(step(true, true, true), [5.0, -90.0]);
}

/// Chance can take a number that belongs to no bot, if there are more weights than bots. It has the group that the list says for it.
#[test]
fn numbers_without_a_bot_have_a_group() {
    let gates = Gates {
        groups: vec![4, 5, 6],
        ..Gates::default()
    };
    let groups = [-1, 0, 2, 3].map(|number| gates.group_of(number));
    assert_eq!(groups, [0, 4, 6, 0]);
}

/// A bot that an event takes away while an explosion goes through the bots that it has found is still hit, and dies once more if that takes its health (AB_M_BOT 59480 to 47941 does not ask whether it is
/// there).
#[test]
fn explosions_hit_bots_that_are_gone() {
    let rules = |_: &mut Customs, bot: &mut Bot| {
        (bot.character.health, bot.character.invincible) = (10.0, false);
    };
    within(rules, |stage| {
        stage.choose(0);
        stage.place(0.0);
        let number = stage.slots[0].last;
        stage.run(Task::Die(0), 0.0);
        assert!(stage.slots[0].bot.is_none());
        assert!(!stage.wound(0, number + 1, (10.0, None), 0.0));
        assert!(!stage.wound(0, number, (4.0, None), 0.0));
        assert!(stage.wound(0, number, (6.0, None), 0.0));
        assert_eq!(stage.kills, 1);
    });
}

/// The event of a kill can destroy the bot that has just died. The game still tells the others that it has gone (`AB_M_BOT` 47851 to 47941, `OnBotDisabled` 10413 to 7800 in
/// `AI_Spawner_Manager`).
#[test]
fn destroyed_bots_still_count_as_gone() {
    let event = |cue: Cue, feat: Feat| Event {
        cue,
        chance: 1.0,
        feats: vec![feat],
    };
    let rules = |rules: &mut Customs, bot: &mut Bot| {
        (bot.character.health, bot.character.invincible) = (10.0, false);
        rules.events.all = vec![
            event(Cue::Kills(1.0), Feat::Count(0)),
            event(Cue::Bots(0.0), Feat::Arm(1)),
        ];
    };
    within(rules, |stage| {
        stage.choose(0);
        stage.place(0.0);
        stage.hit(0, stage.slots[0].last, 10.0, 0.0);
        assert_eq!((stage.kills, stage.there()), (1, 0));
        assert_eq!(stage.arm, 1);
    });
}
