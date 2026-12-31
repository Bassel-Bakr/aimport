//! Tests for the balls of the player that touch a bot as their way in a frame begins.

use super::*;
use crate::samples::{customs, map, runner};
use crate::session::hands::ground::Past;
use crate::stage::Stage;
use crate::zones::actor::tests::gait;
use crate::zones::actor::{Actor, Height, Manner};
use crate::zones::doors::Doors;
use crate::zones::role::Role;
use contracts::scenario::profiles::{Bot, Pattern};
use contracts::scenario::{BotKind, Bots, Sourced};
use physics::obstacles::Obstacles;
use physics::walls::Turning;
use std::sync::Arc;

/// Lets a ball of 10 cm in radius fly along the x axis for some frames that begins so far from the middle of a bot, which is a ball of 50 cm or else a model of that size. Returns how its
/// way ends, if it does.
fn flown(from: Point, is_model: bool, frames: usize) -> Option<End> {
    let gait = |_: &mut Manner<Turning>| ();
    flown_at(from, (is_model, frames), gait, |_| ())
}

/// Does the same with a change of how the bot moves, and another one of the bot itself as soon as it is there.
fn flown_at(
    from: Point,
    (is_model, frames): (bool, usize),
    change: impl Fn(&mut Manner<Turning>),
    act: impl FnOnce(&mut Actor<Turning>),
) -> Option<End> {
    let map = map(&[]);
    let obstacles = Obstacles::of(&map);
    let bots = Bots {
        count: 1,
        kinds: vec![BotKind {
            name: "Bot".to_owned(),
            weight: 1.0,
            places: Vec::new(),
            profile: Some(Sourced::unsourced(runner())),
        }],
        ..Bots::default()
    };
    let roles = [Role::new(&bots.kinds[0], &bots.kinds, &map, &obstacles)];
    let manners = |bot: &Bot, _: Option<&Pattern>| {
        let mut manner = Manner {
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
        };
        change(&mut manner);
        manner
    };
    let mut rules = customs(&map, 1, 0.0);
    rules.bots[0].is_model = is_model;
    let beat = SIMULATION.play.beat;
    let mut stage = Stage::new(&bots, &roles, &manners, (1, beat), false).ruled_by(&rules);
    stage.fill(0.0, &mut ());
    let mut now = 0.0;
    while stage.slots[0].bot.is_none() {
        stage.open(now + beat);
        stage.step(now, None, &mut ());
        now += beat;
        stage.fill(now, &mut ());
    }
    let actor = &mut stage.slots[0].bot.as_mut().expect("it is there").actor;
    act(actor);
    let (middle, _) = actor.target();
    let past = Past::new(&stage, None, 0.0);
    let ground = Ground {
        stage: &mut stage,
        walls: [&obstacles; 2],
        past: &past,
        times: [0.0; 2],
        at: 0.0,
        seen: 0.0,
    };
    let mut ball = Ball {
        arm: 0,
        toss: Toss {
            speed: 3000.0,
            gravity: 0.0,
            pull: 0.0,
            radius: 10.0,
            predicts: false,
            lift: 0.0,
            splash: 0.0,
            fades: false,
        },
        place: middle + from,
        speed: Point::new(3000.0, 0.0, 0.0),
    };
    (0..frames).find_map(|_| ball.fly(&ground))
}

/// A bot that has moved into a ball is hit by its next flight where the ball is, because the movement of the bot does not notice the ball: its parts only have triangles (0x142e8bf3d to
/// 0x142e8bf41, 0x142b8f901 to 0x142b8f914). The push leads to the nearest place of the bot.
#[test]
fn balls_hit_bots_that_have_moved_into_them() {
    for (from, way) in [
        ([0.0, -55.0], [0.0, 5.0]),
        ([0.0, -45.0], [0.0, 0.0]),
        ([-33.0, -44.0], [3.0, 4.0]),
    ] {
        let [from, way] = [from, way].map(|[x, y]| Point::new(x, y, 0.0));
        let Some(End::Bot(mark, found, far)) = flown(from, false, 1) else {
            panic!("{from:?}");
        };
        assert!((found - way).length() < 1e-6 && !mark.is_head, "{found:?}");
        assert!((far - way.length()).abs() < 1e-6, "{far}");
    }
}

/// Sides that look along the way of a ball do not count (0x180112500), so one that only touches these flies on, as does one that is in the bot.
#[test]
fn balls_leave_bots_through_their_far_side() {
    for from in [[33.0, -44.0], [0.0, 0.0], [20.0, 10.0]] {
        let from = Point::new(from[0], from[1], 0.0);
        assert!(flown(from, false, 20).is_none(), "{from:?}");
    }
}

/// The model of a human has simple shapes, so it notices the ball by its own movement, and the game takes the ball for what was hit (`CTF_UseSimpleAsComplex` in
/// `Char_arena_rigged_Physics_Simple`, 0x142fa92b0).
#[test]
fn models_notice_balls_by_themselves() {
    for from in [[0.0, -55.0], [33.0, -44.0]] {
        let from = Point::new(from[0], from[1], 0.0);
        assert!(matches!(flown(from, true, 1), Some(End::Met)), "{from:?}");
    }
}

/// Balls fly through a bot whose game has switched off its collision, because it found no room for another life (AB_M_BOT `Respawn Bot At Location & Initiate` 2658).
#[test]
fn balls_fly_through_loose_bots() {
    let walks = |manner: &mut Manner<Turning>| manner.gait = Some(Arc::new(gait()));
    let hits = |from: f64, is_loose: bool| {
        let act = |actor: &mut Actor<Turning>| {
            if is_loose {
                actor.come_loose(&mut Doors::default());
            }
        };
        let from = Point::new(from, 0.0, 0.0);
        flown_at(from, (false, 20), walks, act).is_some()
    };
    for from in [-55.0, -150.0] {
        assert_eq!([false, true].map(|it| hits(from, it)), [true, false]);
    }
}
