//! Decides where the player and the bots of a new map appear.
//!
//! A character appears with its middle where its spawn point is, and falls from
//! there if something pulls it down, even if it cannot walk. The player is always
//! 170 cm high.

use crate::common::blocks::Block;
use crate::common::places::block_records;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::number;
use crate::file::parts::text;
use crate::spawn::points::Blocked;
use crate::spawn::points::Points;
use crate::spawn::waves;
use contracts::model::map::Spawn;
use contracts::model::profiles::Range;
use geometry::space::Point;

/// Scale of every spawn point in a known file.
const MARKER_SCALE: f64 = 0.2;

/// Radius in centimetres of the ball that marks a spawn point. A blocked area
/// that touches it blocks the point.
pub(crate) const MARKER: f64 = 50.0 * MARKER_SCALE;

/// Time in seconds for which spawn points near a bot are blocked. The game looks
/// for a free one every 0.02 seconds, and 0 would block a point for ever.
const BLOCKED: f64 = 0.02;

/// Time in seconds in which the game notices that a bot died and looks for a free point, with some
/// to spare.
const NOTICES: f64 = 0.1;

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
        scale: Point::new(MARKER_SCALE, MARKER_SCALE, MARKER_SCALE),
    }
}

/// Builds the records about spawning. The delay does not count for the first
/// bot. Spawn points near the bots are blocked each time that a bot appears. All bots may appear
/// together, or in their order.
pub(crate) fn records(
    delay: Option<Range>,
    [together, in_turn]: [bool; 2],
    points: &Blocked,
) -> Vec<NamedValue> {
    let is_delayed = Value::Bool(delay.is_some());
    let own = delay.unwrap_or(Range::new(0.25, 0.25));
    let radius = (points.radius.unwrap_or_default() - MARKER).max(0.0);
    let blocked = if points.outlasts {
        delay.map_or(0.0, |delay| delay.max) + NOTICES
    } else {
        BLOCKED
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
        ("SpawnInOrderBots?", Value::Bool(in_turn)),
        ("CycleBotProfiles?", Value::Bool(false)),
        ("OnBotCycleFinished", text("RESET CYCLE")),
        ("DisableSpawnOverlapProtection?", Value::Bool(false)),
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
