//! Tests for containers that take bots away: who notices that they touch (docs/app.md).

use super::*;
use crate::samples::trap;
use crate::stage::events::News;
use crate::zones::growth::Growth;

/// Where a trap is that nobody touches, and where one is whose side goes through a bot at the only spawn point.
const PLACES: [Point; 2] = [Point::new(80.0, 1000.0, 50.0), Point::new(80.0, 0.0, 50.0)];

/// Lets some seconds of a run go by that is at a moment, and returns when that ends.
fn pass(stage: &mut Stage<Turning>, now: f64, seconds: f64) -> f64 {
    let frames = (seconds / stage.beat).round() as usize;
    (0..frames).fold(now, |now, _| {
        let until = now + stage.beat;
        stage.open(until);
        stage.glide();
        stage.grow(now);
        stage.step(now, None, &mut ());
        stage.end_moves();
        stage.fill(until, &mut ());
        stage.glide_on();
        until
    })
}

/// Tells whether a bot is still there that has appeared and has come to rest: after a trap has moved from one place to another one if it does that, and then after a push to the side.
fn left(places: [Point; 2], moves: bool, change: impl Fn(&mut Manner<Turning>)) -> [bool; 2] {
    let map = map(&[]);
    let mut rules = customs(&map, 1, 1000.0);
    rules.containers = vec![trap(places, false)];
    staged_by((resting(), &map), (240.0, &rules), change, |stage, now| {
        let mut now = pass(stage, now, 0.5);
        assert!(stage.slots[0].bot.is_some());
        if moves {
            stage.notice(News::Kills(1), now);
        }
        now = pass(stage, now, 0.5);
        let before = stage.slots[0].bot.is_some();
        if let Some(living) = &mut stage.slots[0].bot {
            living.actor.run.leave(Point::new(0.0, 100.0, 0.0));
        }
        pass(stage, now, 0.1);
        [before, stage.slots[0].bot.is_some()]
    })
}

/// Changes nothing of how a bot behaves.
fn same(_: &mut Manner<Turning>) {}

/// A deadly container that moves onto a bot that stands still does nothing before the bot moves (0x142e8bf3d to 0x142e8bf41, 0x142bac46e to 0x142bac499).
#[test]
fn traps_only_take_bots_that_move() {
    assert_eq!(left(PLACES, true, same), [true, false]);
    assert_eq!(left(PLACES, false, same), [true, true]);
}

/// A bot that appears in a deadly container does not hear about it. If that moves, it ends the touch (0x142b9c5cb), so the next movement of the bot is a new one and deadly.
#[test]
fn traps_take_bots_that_appear_in_them_once_they_have_moved() {
    let near = [PLACES[1], PLACES[1] - Point::new(10.0, 0.0, 0.0)];
    assert_eq!(left(near, false, same), [true, true]);
    assert_eq!(left(near, true, same), [true, false]);
}

/// Each step of a change of its size lets a bot ask what it touches, also if it stands still and gets the size that it had (`Update Bot Size By Multiplier` 1999 to 3788 in `AB_M_BOT`).
#[test]
fn traps_take_bots_that_get_a_size() {
    let sized = |manner: &mut Manner<Turning>| {
        manner.growth = Some(Growth {
            sizes: [1.0; 3],
            times: [0.2; 3],
            end: End::Repeats,
        });
    };
    assert_eq!(left(PLACES, true, sized), [false, false]);
    assert_eq!(left(PLACES, false, sized), [true, true]);
}
