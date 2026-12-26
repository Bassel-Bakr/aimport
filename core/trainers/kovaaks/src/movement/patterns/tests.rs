//! Compares the movement patterns with what the game does.

use super::*;
use crate::recorded::{Cells, Finding, Row, Table, compare, compare_key, drawn};
use physics::distances::FRAME;
use physics::heights::dice::Dice;
use physics::obstacles::Outline;
use physics::walking::{Body, Own};
use physics::walls::{Side, Turning, View, end_time, leads_away, obey};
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
    for frame in 0..(RUN / FRAME) as usize {
        let now = frame as f64 * FRAME;
        end_time(&mut own, &mut rule, now, &mut dice);
        let view = View::<Outline> {
            now,
            rests: own.rests,
            side: Side::of(&own),
            speed: body.speed[0].abs(),
            leads_away: leads_away(&body, [&own, &ends], front, now),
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
        let step = gain * FRAME;
        body.speed[0] += (key * most - body.speed[0]).clamp(-step, step);
        body.place[0] += body.speed[0] * FRAME;
        let side = body.place[0].signum();
        let hit = wall.filter(|wall| body.place[0] * side >= *wall && body.speed[0] * side > 0.0);
        body.touches = hit.map(|wall| {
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
