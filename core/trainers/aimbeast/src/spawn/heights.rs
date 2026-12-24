//! Reads how high a bot is where it appears, and finds that place in a map.

use crate::common::bodies::HALF_PLAYER;
use crate::common::room::Room;
use crate::file::files::Profile;
use crate::spawn::blocked;
use crate::spawn::blocked::Body;
use crate::spawn::blocked::MOVED;
use crate::spawn::blocked::NOWHERE;
use crate::spawn::blocked::Rule;
use contracts::model::map::Area;
use contracts::model::map::Spawn;
use contracts::model::profiles::Hitbox;
use contracts::model::profiles::Range;
use geometry::space::Point;
use physics::obstacles::Obstacles;

/// Highest distance between the target of a bot and its body for which hits push it as if it
/// were on the ground.
const ON_GROUND: f64 = 0.5;

/// How far in centimetres the game looks for the ground below a spawn point.
const DEEPEST: f64 = 10_000.0;

/// Reason for a player who would be partly in the ground.
pub(crate) const RAISED: &str =
    "the spawn point is so low that the player is put on top of the ground";

/// Says how a bot that falls rests lower on the ground than in Aimbeast, if it does.
pub(crate) fn rest_caveat(profile: &Profile) -> Option<&'static str> {
    let is_raised = added_height(profile) != Range::default();
    is_raised.then_some("it falls down to the ground, but its target stays above that in Aimbeast")
}

/// Reads how high the target of a bot is where it appears. The target can be above
/// the body that moves, which is as high (docs/porting-open-questions.md,
/// question 4).
pub(crate) fn height(profile: &Profile, hitbox: &Hitbox) -> Height {
    let keeps = profile.flag("KeepSpawnHeightFromGround?");
    let in_air = profile.flag("SpawnInAir?");
    let half = hitbox.height / 2.0;
    let gap = profile.number("CapsuleHeightMin");
    let body = match (keeps, in_air) {
        (_, false) => gap + half,
        (true, true) => gap,
        (false, true) => 0.0,
    };
    let added = added_height(profile);
    Height {
        is_from_ground: !keeps && !in_air,
        above: Range::new(body + added.min, body + added.max),
    }
}

/// Reads where the capsule of a bot is where it appears, which its target can be far above
/// (docs/porting-open-questions.md, question 4).
pub(crate) fn body(profile: &Profile, hitbox: &Hitbox, rule: Rule) -> Body {
    let keeps = profile.flag("KeepSpawnHeightFromGround?");
    let in_air = profile.flag("SpawnInAir?");
    let half = hitbox.height / 2.0;
    let gap = profile.number("CapsuleHeightMin");
    let lift = if in_air { 0.0 } else { half };
    Body {
        rule,
        radius: hitbox.radius,
        half,
        rise: (keeps || !in_air).then_some(gap + lift),
    }
}

/// Returns how far the target of a bot always is above the body that moves,
/// besides the height of the spawn point.
fn added_height(profile: &Profile) -> Range {
    if profile.flag("KeepSpawnHeightFromGround?") {
        return Range::default();
    }
    let [switch, min, max] = [
        "RandomHeightFromGround?",
        "HeightFromGroundMin",
        "HeightFromGroundMax",
    ];
    profile.switched_range(switch, min, max)
}

/// Tells whether hits push a bot as if it were in the air, which only depends on where its
/// target appears (docs/porting-followup.md, C-005).
pub(crate) fn is_off_ground(profile: &Profile) -> bool {
    let Range { min, max } = added_height(profile);
    let highest = min.abs().max(max.abs());
    profile.flag("KeepSpawnHeightFromGround?") || highest > ON_GROUND
}

/// Tells whether the target of a bot stays above the ground on which the bot
/// itself stands.
pub(crate) fn stays_up(profile: &Profile) -> bool {
    let is_raised = !profile.flag("SpawnInAir?") && added_height(profile) != Range::default();
    profile.flag("KeepSpawnHeightFromGround?") || is_raised
}

/// What a bot needs to appear.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Need {
    /// Number of the spawn points that it uses.
    pub group: i32,
    /// How high its target is.
    pub height: Height,
    /// Its body, if the scenario keeps that out of blocks.
    pub body: Option<blocked::Body>,
}

/// How high the target of a bot is where it appears.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Height {
    /// Whether it depends on the ground below the spawn point, and not on that
    /// point.
    pub is_from_ground: bool,
    /// How far the middle of the target is above that, which can be random.
    pub above: Range,
}

/// Returns the spawn points of some groups.
pub(crate) fn find(points: &[(Spawn, i32)], is_wanted: impl Fn(i32) -> bool) -> Vec<Spawn> {
    let points = points.iter().filter(|(_, group)| is_wanted(*group));
    points.map(|(spawn, _)| *spawn).collect()
}

/// Moves a spawn point so far up that the player is not in the ground, if there is
/// room.
pub(crate) fn raise(mut spawn: Spawn, obstacles: &Obstacles) -> Spawn {
    let Point { x, y, z } = spawn.position;
    let room = Room::find(&obstacles.column(x, y), z, HALF_PLAYER);
    if let Some((height, true)) = room.map(|room| room.fit(z, HALF_PLAYER)) {
        spawn.position.z = height;
    }
    spawn
}

/// Returns where the target of a bot appears at some spawn points, and what is not as in Aimbeast
/// because a block is there.
pub(crate) fn areas(
    points: &[Spawn],
    need: &Need,
    obstacles: &Obstacles,
) -> (Vec<Area>, Option<&'static str>) {
    let place = |spawn: &Spawn, step: Point| {
        let mut area = area(spawn, need.height, obstacles);
        area.position = area.position + step;
        area
    };
    let step = |spawn: &Spawn| match need.body {
        Some(body) => body.step(spawn.position, obstacles),
        None => Some(Point::default()),
    };
    let steps = points.iter().map(|spawn| (spawn, step(spawn)));
    let found = steps.filter_map(|(spawn, step)| Some((spawn, step?)));
    let found = Vec::from_iter(found);
    if found.is_empty() {
        let all = points.iter().map(|spawn| place(spawn, Point::default()));
        return (all.collect(), Some(NOWHERE));
    }
    let is_moved = found.iter().any(|(_, step)| *step != Point::default());
    let areas = found.into_iter().map(|(spawn, step)| place(spawn, step));
    (areas.collect(), is_moved.then_some(MOVED))
}

/// Returns where the target of a bot appears at a spawn point.
fn area(
    spawn: &Spawn,
    Height {
        is_from_ground,
        above,
    }: Height,
    obstacles: &Obstacles,
) -> Area {
    let mut position = spawn.position;
    if is_from_ground {
        position.z = ground(position, obstacles);
    }
    position.z += above.mean();
    Area {
        position,
        rotation: spawn.rotation,
        size: Point::new(0.0, 0.0, above.max - above.min),
        ..Area::default()
    }
}

/// Returns the height of the ground below a spawn point. Without any, the game
/// uses the point itself.
pub(crate) fn ground(point: Point, obstacles: &Obstacles) -> f64 {
    let column = obstacles.column(point.x, point.y);
    let below = column.iter().rev().find(|solid| solid.min <= point.z);
    let ground = below.map(|solid| solid.max.min(point.z));
    let near = ground.filter(|ground| point.z - ground <= DEEPEST);
    near.unwrap_or(point.z)
}
