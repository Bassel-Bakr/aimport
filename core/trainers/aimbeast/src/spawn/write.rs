//! Writes the spawn points into a map, and the records of a scenario about when its bots appear.

use crate::AIMBEAST;
use crate::common::blocks::Block;
use crate::common::places::block_records;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number, text};
use crate::spawn::points::{Blocked, Points};
use crate::spawn::waves;
use contracts::scenario::Order;
use contracts::scenario::map::Spawn;
use contracts::scenario::profiles::Range;
use geometry::space::Point;

/// Returns the radius in centimetres of the ball that marks a spawn point. A blocked area
/// that touches it blocks the point.
pub(crate) fn mark() -> f64 {
    AIMBEAST.spawn_write.marker_radius * AIMBEAST.spawn_write.marker_scale
}

/// Builds the records of a map with the spawn points of the bots and of the player.
pub(crate) fn point_records(points: &Points, player: Spawn) -> Vec<NamedValue> {
    let bots = points.all.iter();
    let bots: Vec<_> = bots.map(|spawn| marker("AI_Spawn", spawn)).collect();
    let player = [marker("P_Spawn", &player)];
    let mut records = Vec::new();
    records.extend(block_records(
        ["AISpawnPoints", "AISpawnPointsTransform"],
        &bots,
    ));
    records.push(("AISpawnPointsGroups", Value::Ints(points.groups.clone())));
    records.extend(block_records(
        ["PSpawnPoints", "PSpawnPointsTransform"],
        &player,
    ));
    records
}

/// Builds the block that marks a spawn point.
pub(crate) fn marker(kind: &'static str, spawn: &Spawn) -> Block {
    Block {
        kind,
        position: spawn.position,
        rotation: spawn.rotation,
        scale: Point::new(
            AIMBEAST.spawn_write.marker_scale,
            AIMBEAST.spawn_write.marker_scale,
            AIMBEAST.spawn_write.marker_scale,
        ),
    }
}

/// Builds the records about spawning. The delay does not count for the first
/// bot. Spawn points near the bots are blocked each time that a bot appears. All bots may appear
/// together. They follow the order, for which the game has a list and rounds (docs/porting-followup.md, C-080).
pub(crate) fn records(
    delay: Option<Range>,
    together: bool,
    order: Order,
    points: &Blocked,
) -> Vec<NamedValue> {
    let is_delayed = Value::Bool(delay.is_some());
    let own = delay.unwrap_or(Range::new(0.25, 0.25));
    let radius = (points.radius.unwrap_or_default() - mark()).max(0.0);
    let blocked = if points.outlasts {
        delay.map_or(0.0, |delay| delay.max) + AIMBEAST.spawn_write.notices
    } else {
        AIMBEAST.spawn_write.blocked
    };
    let [system, waits] = waves::records(together);
    vec![
        system,
        ("CustomSpawnDelay?", is_delayed.clone()),
        ("CustomSpawnDelay", number(own.min)),
        ("CustomSpawnDelayMax", number(own.max)),
        ("SkipFirstSpawnDelay?", is_delayed),
        waits,
        ("Spawn Bots Threshold", Value::Float(0.0)),
        ("SpawnInOrderID?", Value::Bool(false)),
        ("SpawnInOrderBots?", Value::Bool(order == Order::InTurn)),
        ("CycleBotProfiles?", Value::Bool(order == Order::Rounds)),
        ("OnBotCycleFinished", text("RESET CYCLE")),
        (
            "DisableSpawnOverlapProtection?",
            Value::Bool(points.nothing),
        ),
        ("SpawnOverlapProtectionDurationType", text("TIME")),
        ("SpawnOverlapProtectionTime", number(blocked)),
        ("SpawnOverlapProtectionShape", Value::Int(0)),
        ("SpawnOverlapProtectionRadius", number(radius)),
        ("SpawnOverlapProtectionBoxScale", Value::Vector([0.0; 3])),
        (
            "SpawnOverlapProtectionRefreshBeforeSpawning?",
            Value::Bool(points.radius.is_some()),
        ),
        (
            "SpawnCollisionHandling",
            text("ALWAYS SPAWN, IGNORE COLLISIONS"),
        ),
    ]
}
