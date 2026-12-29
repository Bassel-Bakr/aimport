//! Tests for bots that look for walls.

use super::*;
use crate::AIMBEAST;

use contracts::scenario::profiles::{Bot, Pattern};
use contracts::scenario::{BotKind, Sourced};
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Point, Rotation};
use physics::PHYSICS;

use physics::obstacles::Obstacles;
use physics::walls::Rule;
use simulation::samples::{map, runner};
use simulation::zones::actor::{Actor, Height, Manner};
use simulation::zones::role::Role;
use std::sync::Arc;
use support::recorded::{Finding, Table};

/// Seconds between two looks in the recorded table.
const STEP: f64 = 0.01;

/// How much earlier or later a turn can be in the table. A bot looks again and again while a wall is
/// close, and each time can be a step later.
const LATE: f64 = 0.045;

/// A bot turns around as far from a wall as it looks, also if that is far.
#[test]
fn bots_turn_around_at_their_range() {
    let mut room = map(&[]);
    room.solids.push(Solid {
        shape: Shape::Box,
        position: Point::new(2550.0, 0.0, 500.0),
        rotation: Rotation::default(),
        size: Point::new(100.0, 5000.0, 1000.0),
        surface: Surface::Wall,
    });
    let kind = BotKind {
        name: "Bot".to_owned(),
        weight: 1.0,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(runner())),
    };
    let obstacles = Obstacles::of(&room);
    let role = Role::new(&kind, &[], &room, &obstacles).expect("there is a place for it");
    for range in [200.0, 1000.0] {
        let manners = |_: &Bot, _: Option<&Pattern>| Manner {
            turns: [0.0, range].map(Looking::new),
            height: Height::Stopped,
            wings: None,
            legs: None,
            bursts: None,
            beat: PHYSICS.clock.frame,
            sweep: None,
            growth: None,
            acts: Arc::default(),
            glider: None,
            hops: None,
            is_raised: false,
            gait: None,
        };
        let mut actor = Actor::new(&role, 1, &manners, false, None);
        let places = (0..240).map(|frame| {
            actor.step(f64::from(frame) * PHYSICS.clock.frame);
            actor.middle().x
        });
        let nearest = 2500.0 - 50.0 - places.fold(0.0, f64::max);
        assert!((nearest - range).abs() < 90.0, "{range} {nearest}");
    }
}

/// The columns with the range and with the share of it.
const SETTINGS: [&str; 2] = [
    "Wall Detection Range of each side",
    "Wall Detection Horizontal Force Swap Threshold",
];

/// Returns the numbers and what belongs to them in a cell such as `0:30 6:30`.
fn pairs(cell: &str) -> Vec<(f64, &str)> {
    let pairs = cell.split(' ').filter_map(|pair| pair.split_once(':'));
    let pairs = pairs.map(|(time, rest)| (time.parse().expect("it is a time"), rest));
    pairs.collect()
}

/// Returns the distance from the wall at a time, which changes evenly between some times.
fn distance_at(now: f64, path: &[(f64, f64)]) -> f64 {
    let part = path.windows(2).find(|pair| now <= pair[1].0);
    let [(start, from), (end, to)] = part.map_or([path[0]; 2], |pair| [pair[0], pair[1]]);
    from + (to - from) * ((now - start) / (end - start).max(STEP))
}

/// Returns when a bot begins to move to which side, while its distance from a wall changes. It moves
/// for 0.6 s to the left and for 0.8 s to the right.
fn turns(range: f64, wall: Side, path: &[(f64, f64)]) -> Vec<(f64, Side)> {
    let mut rule = Looking::new(range);
    let time = |side| if side == Side::Left { 0.6 } else { 0.8 };
    let mut turns = vec![(0.0, Side::Left)];
    let (mut side, mut until) = (Side::Left, time(Side::Left));
    for step in 1..600 {
        let now = f64::from(step) * STEP;
        rule.is_close[wall as usize] = distance_at(now, path) < range;
        let is_over = now >= until;
        let own = [side, side.opposite()][usize::from(rule.allows(side.opposite()))];
        if let Some(next) = rule.look(now).or(is_over.then_some(own)) {
            (side, until) = (next, now + time(next));
        }
        if turns.last().is_some_and(|(_, last)| *last != side) {
            turns.push((now, side));
        }
    }
    turns
}

/// A bot in Aimbeast turns around at the same times near a wall.
#[test]
fn bots_turn_at_walls_like_in_the_game() {
    Table::read("aimbeast/walls").check(&[], 32, |row| {
        let [range, share] = SETTINGS.map(|column| row.number(column));
        if share != AIMBEAST.wall_write.whole {
            return Finding::NoRule;
        }
        let side = |name| match name {
            "Left" | "Back" => Side::Left,
            _ => Side::Right,
        };
        let path = pairs(row.text("distances"));
        let path = path.iter().map(|(time, distance)| {
            let distance = distance.parse().expect("it is a distance");
            (*time, distance)
        });
        let path: Vec<_> = path.collect();
        let found = turns(range, side(row.text("side")), &path);
        let recorded = pairs(row.text("changes of its way"));
        let is_same = found.len() == recorded.len();
        let mut pairs = found.iter().zip(&recorded);
        if is_same
            && pairs.all(|(one, other)| one.1 == side(other.1) && (one.0 - other.0).abs() < LATE)
        {
            Finding::Same
        } else {
            Finding::Different(format!("{found:?}"))
        }
    });
}
