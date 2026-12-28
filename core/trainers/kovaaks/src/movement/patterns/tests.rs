//! Compares the movement patterns with what the game does.

use super::*;
use crate::recorded::{Cells, Finding, Row, Table, compare, compare_key, drawn};
use physics::PHYSICS;
use physics::distances::{Returning, Rule, Way, first_way};
use physics::heights::dice::Dice;
use physics::obstacles::Outline;
use physics::walking::{Body, Own};
use physics::walls::{self, Side, Turning, View, end_time, leads_away, obey};
use std::cell::RefCell;

/// A bot holds its jump key by a chance, on the ground and in the air.
#[test]
fn bots_hold_their_jump_key_by_chance() {
    Table::read("c010_c022_keys").check(&[], 0, |row| {
        let jumps = jumps(&row.settings(&DODGE, &[]));
        let key = jumps.map(|jumps| (jumps.interval, jumps.held));
        let places = ["on the ground", "in the air"];
        let found = places.map(|place| {
            compare_key(
                row,
                &format!("jump key {place}"),
                ["MinJumpTime", "MaxJumpTime"],
                key,
            )
        });
        let [ground, air] = found;
        if ground == Finding::Same { air } else { ground }
    });
}

/// The keys for up and down of a flying bot go by chance or in turns, in which it begins with up.
#[test]
fn fliers_have_two_keys() {
    let (rising, sinking) = (("JumpFrequency", "0.5"), ("CrouchInAirFrequency", "0.25"));
    let turns = ("AlterateJumpCrouchInput", "true");
    for (pairs, expected) in [
        (vec![rising, sinking], [Some(0.5), Some(0.25)]),
        (vec![rising], [Some(0.5), None]),
        (vec![rising, sinking, turns], [None; 2]),
    ] {
        let in_turns = pairs.contains(&turns);
        let settings = DODGE.settings(pairs.into_iter());
        let lifts = lifts(&settings);
        let chances = lifts.map(|key| match key?.held {
            Held::ByChance(chance) => Some(chance),
            Held::InTurns { .. } => None,
        });
        assert_eq!(chances, expected);
        assert_eq!(lifts[1].is_some(), in_turns || expected[1].is_some());
        let first = first_height(&settings).map(|first| first.half);
        assert_eq!(first, in_turns.then_some(Half::There));
    }
}

/// A movement profile lasts for its own time if its longest one is not 0, and else for that of
/// the bot.
#[test]
fn profiles_have_their_own_time() {
    Table::read("c013_profile_time").check(&[], 0, |row| {
        let own = own_time(&row.settings(&DODGE, &[]));
        let keys = match own {
            Some(_) => ["MinProfileChangeTime", "MaxProfileChangeTime"],
            None => ["BotMin", "BotMax"],
        };
        let usual = Range::new(row.number(keys[0]), row.number(keys[1]));
        let time = drawn(own.unwrap_or(usual), row.dice_between(row.dice()[0], keys));
        compare(&[time], &[row.number("seconds")])
    });
}

/// Seconds of a run in the table of turns.
const RUN: f64 = 10.0;

/// The keys of a bot, each with the time at which it begins: 1 to the right, -1 to the left, and 0 in a pause.
type Keys = Vec<(f64, f64)>;

/// Returns the keys of a cell such as `0.000:1 0.671:0`.
fn keys(cell: &str) -> Keys {
    let pairs = cell.split(' ').filter_map(|pair| pair.split_once(':'));
    let number = |text: &str| text.parse().expect("it is a number");
    pairs
        .map(|(time, key)| (number(time), number(key)))
        .collect()
}

/// Returns the keys of the bot of a row in the simulation. Its speed changes evenly toward its key, and a wall on both
/// sides stops it.
fn play(row: &Row) -> Keys {
    let settings = [("ToggleLeftRight", "true")];
    let first = row.text("StrafeOverride");
    let profile = row.settings(&DODGE, &[settings[0], ("InitialRightMovementState", first)]);
    let [most, gain] = ["highest speed", "speed gained"].map(|column| row.number(column));
    let wall = Some(row.number("distance of the walls")).filter(|wall| *wall > 0.0);
    let pattern = pattern("Dodge", 1.0, &profile, &Movement::default(), None);
    let mut dice = Dice(1);
    let mut own = Own::new(pattern.sideways, pattern.first.sideways, &mut dice);
    let ends = Own::new(None, None, &mut dice);
    let [mut rule, _] = Turning::pair(pattern.walls, most);
    let mut body = Body::new([0.0; 2]);
    let front = [[0.0, 1.0], [1.0, 0.0]];
    let mut keys = Keys::new();
    for frame in 0..(RUN / PHYSICS.clock.frame) as usize {
        let now = frame as f64 * PHYSICS.clock.frame;
        let before = now - PHYSICS.clock.frame;
        let away = leads_away(&body, [&own, &ends], front, before);
        walls::Rule::feel(&mut rule, away, before, &mut dice);
        end_time(&mut own, &mut rule, now, &mut dice);
        let view = View::<Outline> {
            now,
            rests: own.rests,
            side: Side::of(&own),
            speed: body.speed[0].abs(),
            pace: 1.0,
            body: &body,
            right: front[1],
            radius: 0.0,
            near: &[],
        };
        obey(&mut own, &mut rule, &view, &mut dice);
        let key = -own.way(now);
        if keys.last().is_none_or(|last| last.1 != key) {
            keys.push((now, key));
        }
        let step = gain * PHYSICS.clock.frame;
        body.speed[0] += (key * most - body.speed[0]).clamp(-step, step);
        body.place[0] += body.speed[0] * PHYSICS.clock.frame;
        let side = body.place[0].signum();
        let hit = wall.filter(|wall| body.place[0] * side >= *wall && body.speed[0] * side > 0.0);
        body.touches[0] = hit.map(|wall| {
            body.place[0] = side * wall;
            body.speed[0] = 0.0;
            [-side, 0.0]
        });
    }
    keys
}

/// Returns how often a bot presses another key, and for how long none.
fn sums(keys: &Keys) -> [f64; 2] {
    let ends = keys.iter().skip(1).map(|key| key.0).chain([RUN]);
    let rests = keys.iter().zip(ends).filter(|(key, _)| key.1 == 0.0);
    [keys.len() as f64, rests.map(|(key, end)| end - key.0).sum()]
}

/// Bots turn around and pause like in the game. A bot that is close to one of the limits of its rule can do something
/// else after one frame more, in the game too, so nine of ten have to do the same and all of them together.
#[test]
fn bots_turn_and_pause_like_in_the_game() {
    let all = RefCell::new(Vec::new());
    Table::read("c039_turns").check(&[], 0, |row| {
        let pair = [play(row), keys(row.text("keys"))].map(|keys| sums(&keys));
        all.borrow_mut().push(pair);
        Finding::Same
    });
    let all = all.into_inner();
    let is_same = |[found, wanted]: &&[[f64; 2]; 2]| {
        (found[0] - wanted[0]).abs() <= 1.0 + 0.05 * wanted[0] && (found[1] - wanted[1]).abs() < 0.5
    };
    let same = all.iter().filter(is_same).count();
    let sum = |who: usize, what: usize| all.iter().map(|pair| pair[who][what]).sum::<f64>();
    let [turns, rests] = [0, 1].map(|what| sum(0, what) / sum(1, what));
    assert!(same * 10 >= all.len() * 9, "{same} of {}", all.len());
    assert!(
        (0.97..1.03).contains(&turns) && (0.97..1.03).contains(&rests),
        "{turns} {rests}"
    );
}

/// Seconds between two distances in the table of bots that keep one.
const PACE: f64 = 0.5;

/// Returns the distances of the bot of a row at the times in its table, if a rule says where it moves at a time and a
/// distance: 1 ahead, and -1 back. Its speed changes evenly toward that.
fn distances(row: &Row, mut rule: impl FnMut(f64, f64) -> f64) -> Vec<f64> {
    let [mut away, most, gain] = [
        "first distance",
        "highest speed",
        "speed gained in a second",
    ]
    .map(|it| row.number(it));
    let [mut speed, step] = [0.0_f64, gain * PHYSICS.clock.frame];
    let each = (PACE / PHYSICS.clock.frame).round() as usize;
    let count = row.text("distance each half a second").split(' ').count();
    let mut found = Vec::with_capacity(count);
    for frame in 0..count * each {
        if frame.is_multiple_of(each) {
            found.push(away);
        }
        let key = rule(frame as f64 * PHYSICS.clock.frame, away);
        speed += (-key * most - speed).clamp(-step, step);
        away += speed * PHYSICS.clock.frame;
    }
    found
}

/// Bots keep their distance like in the game, also with factors for their times, which their first way does not have. One
/// that is just inside of its distance when it turns can go on to the other end, in the game too with other frames, so nine
/// of ten have to be within half a metre all the time.
#[test]
fn bots_keep_their_distance_like_in_the_game() {
    let gaps = RefCell::new([Vec::new(), Vec::new()]);
    Table::read("c038_returns").check(&[], 0, |row| {
        let profile = row.settings(&DODGE, &[("ToggleForwardBack", "true")]);
        let pattern = pattern("Dodge", 1.0, &profile, &Movement::default(), None);
        let swing = pattern.forward.expect("it moves ahead and back");
        let kept = pattern.distance.expect("it keeps a distance");
        let mut own = Own::new(Some(swing), pattern.first.forward, &mut Dice(1));
        let first = if own.is_back { Way::Back } else { Way::Ahead };
        let mut seeds = (1..).filter(|seed| first_way(&mut Dice(*seed)) == first);
        let seed = seeds.next().expect("some run begins like that");
        let mut returning = Returning::new(kept, swing, Dice(seed));
        let by_times = distances(row, |now, away| {
            own.pass(now, &mut Dice(1));
            match away {
                _ if away > kept.max => 1.0,
                _ if away < kept.min => -1.0,
                _ => own.way(now),
            }
        });
        let by_rule = distances(row, |now, away| match returning.way(0, now, away) {
            Way::Ahead => 1.0,
            Way::Level => 0.0,
            Way::Back => -1.0,
        });
        let cell = row.text("distance each half a second");
        let wanted: Vec<f64> = cell.split(' ').filter_map(|it| it.parse().ok()).collect();
        for (gaps, found) in gaps.borrow_mut().iter_mut().zip([by_times, by_rule]) {
            let pairs = found.iter().zip(&wanted);
            gaps.push(
                pairs
                    .map(|(one, other)| (one - other).abs())
                    .fold(0.0, f64::max),
            );
        }
        Finding::Same
    });
    for gaps in gaps.into_inner() {
        let near = gaps.iter().filter(|gap| **gap < 50.0).count();
        assert!(near * 10 >= gaps.len() * 9, "{near} of {}", gaps.len());
    }
}
