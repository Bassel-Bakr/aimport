//! Compares where bots appear with the game.

use super::*;
use crate::file::kinds::CHARACTER;
use crate::recorded::{Cells, Finding, Row, Table, bot, compare, scenario};
use geometry::space::Point;
use support::settings::parse_signed;

/// A bot appears at a point with no other body near it that the player does not see, if there is
/// one. Nothing in the neutral scenario stands for the inverted rule.
#[test]
fn bots_appear_away_from_others() {
    Table::read("spawn_choice").check(&[], 60, |row| {
        let keys = [
            "MainBBRadius",
            "BlockedSpawnRadius",
            "BlockSpawnDistance",
            "BlockSpawnFOV",
            "InvertBlockedSpawn",
        ];
        let body = keys.map(|key| format!("{key}={}", row.text(key)));
        let scenario = scenario("", "", &body.join("\n"));
        let player = scenario.player.as_ref().expect("the player is there");
        let view = player.value.clear_view;
        if view.is_none() && row.number("BlockSpawnFOV") * row.number("BlockSpawnDistance") > 0.0 {
            return Finding::NoRule;
        }
        let sizes = ["MainBBRadius", "BlockedSpawnRadius"].map(|key| (key, row.text(key)));
        let radius = point_radius(&row.settings(&CHARACTER, &sizes));
        let points: Vec<_> = row.text("points").split(';').map(numbers).collect();
        let others = row.text("other bodies").split(';').filter(|it| *it != "-");
        let others: Vec<_> = others.map(numbers).collect();
        let is_free = |point: &[f64]| others.iter().all(|other| distance(point, other) > radius);
        let is_clear = |point: &[f64]| view.is_none_or(|view| !is_seen(row, view, point));
        let all = 0..points.len();
        let free = all.clone().filter(|it| is_free(&points[*it]));
        let free: Vec<_> = free.collect();
        let clear = free.iter().copied().filter(|it| is_clear(&points[*it]));
        let groups = [clear.collect(), free.clone(), all.collect()];
        let group = groups.iter().find(|group| !group.is_empty());
        let chosen = draw(group.expect("there are points"), &points, row.dice()[0]);
        compare(&[chosen as f64], &[row.number("chosen point")])
    });
}

/// Tells whether a point is in the part of the player's view that stays clear.
fn is_seen(row: &Row, view: ClearView, point: &[f64]) -> bool {
    let player = numbers(row.text("place of the player"));
    let [x, y, z] = [0, 1, 2].map(|axis| point[axis] - player[axis]);
    let aim = numbers(row.text("view"));
    let turns = [z.atan2(x.hypot(y)), y.atan2(x)].map(f64::to_degrees);
    let is_near = |axis: usize| {
        let turn = turns[axis] - aim[axis];
        ((turn + 180.0).rem_euclid(360.0) - 180.0).abs() <= view.angle
    };
    distance(point, &player) <= view.reach && is_near(0) && is_near(1)
}

/// The game measures from the point to the middle of the other body, so one that is far above its
/// own point does not block it. Two bodies with collisions still keep 2.5 times their radius between their middles.
#[test]
fn bodies_above_their_points_block_less() {
    for (body, radius) in [
        ("BlockedSpawnRadius=350\nMainBBHeight=210", 280.0),
        ("BlockedSpawnRadius=350\nMainBBHeight=350", 0.0),
        ("BlockedSpawnRadius=350\nMainBBHeight=400", 0.0),
        ("MainBBRadius=100\nMainBBHeight=90", 120.0),
        (
            "MainBBRadius=100\nMainBBHeight=90\nVerticalSpawnOffset=-90",
            150.0,
        ),
    ] {
        let free = |collides: bool| {
            let rest = format!(
                "MainBBHasHead=false\nDisableCharacterCollision={}",
                !collides
            );
            let scenario = scenario("", "", &format!("{rest}\n{body}"));
            let bot = bot(&scenario);
            (bot.free_radius, bot.character.hitbox.radius)
        };
        assert_eq!(free(false).0, radius, "{body}");
        let (between, width) = free(true);
        assert_eq!(between, radius.max(2.5 * width), "{body}");
    }
}

/// The room for a new body reaches 1.5 of its radii to the body of the player (0x141064600 of 3.9.16), and the radius
/// around its point to the middle of the player (0x141068ac0). Only the room depends on the collisions.
/// The player has the same body here.
#[test]
fn players_block_like_bots() {
    for (blocked, collides, expected) in [
        (0.0, true, 250.0),
        (0.0, false, 150.0),
        (400.0, true, 400.0),
    ] {
        let body = format!(
            "MainBBRadius=100\nMainBBHeight=200\nMainBBHasHead=false\nVerticalSpawnOffset=-200\nBlockedSpawnRadius={blocked}\n\
             DisableCharacterCollision={}",
            !collides
        );
        let scenario = scenario("", "", &body);
        assert_eq!(
            bot(&scenario).player_radius,
            expected,
            "{blocked}, {collides}"
        );
    }
}

/// Reads numbers with commas between them.
fn numbers(text: &str) -> Vec<f64> {
    text.split(',').filter_map(parse_signed).collect()
}

/// Returns the distance between two points.
fn distance(one: &[f64], other: &[f64]) -> f64 {
    (Point::new(one[0], one[1], one[2]) - Point::new(other[0], other[1], other[2])).length()
}

/// Draws one of some points by their weights, which are the fourth numbers.
fn draw(indices: &[usize], points: &[Vec<f64>], dice: f64) -> usize {
    let total: f64 = indices.iter().map(|index| points[*index][3]).sum();
    let mut left = total * dice;
    for index in indices {
        left -= points[*index][3];
        if left <= 0.0 {
            return *index;
        }
    }
    indices[indices.len() - 1]
}
