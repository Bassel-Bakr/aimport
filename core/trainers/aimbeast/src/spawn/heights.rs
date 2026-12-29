//! Reads how high a bot is where it appears, and finds that place in a map.

use crate::AIMBEAST;
use crate::common::bodies::mover;
use crate::common::room::Room;
use crate::file::files::Profile;
use crate::spawn::blocked;
use crate::spawn::blocked::{Body, MOVED, NOWHERE, Rule};
use contracts::scenario::map::{Area, Spawn, SpawnGroup};
use contracts::scenario::profiles::{Hitbox, Range};
use geometry::space::Point;
use physics::obstacles::Obstacles;

/// Lowest and highest distance between the target of a bot and its body.
const HEIGHTS: [&str; 2] = ["HeightFromGroundMin", "HeightFromGroundMax"];

/// Whether that distance is a random one between both. Otherwise it is the first.
const IS_RANDOM: &str = "RandomHeightFromGround?";

/// Reason for a player who would be partly in the ground.
const RAISED: &str = "the spawn point is so low that the player is put on top of the ground";

/// Says how a bot that falls rests lower on the ground than in Aimbeast, if it does.
pub(crate) fn rest_caveat(profile: &Profile) -> Option<&'static str> {
    let is_raised = added_height(profile).max > 0.0;
    is_raised.then_some("it falls down to the ground, but its target stays above that in Aimbeast")
}

/// Says that the target of a bot can be in the ground on which its body stands, if it is lower than that
/// (docs/porting-followup.md, C-007).
pub(crate) fn sunk_caveat(profile: &Profile) -> Option<&'static str> {
    let is_sunk = added_height(profile).min < 0.0;
    is_sunk.then_some(
        "its target is lower than its body in Aimbeast, also where that is in the ground",
    )
}

/// Reads how high the target of a bot is where it appears. The target can be above
/// the body that moves, which is as high (docs/porting-open-questions.md,
/// question 4).
pub(crate) fn height(profile: &Profile, hitbox: &Hitbox) -> Height {
    let keeps = profile.flag("KeepSpawnHeightFromGround?");
    let in_air = profile.flag("SpawnInAir?");
    let half = hitbox.height / 2.0;
    let gap = profile.number("CapsuleHeightMin");
    let [_, moving_half] = mover(is_human(profile), hitbox);
    let body = match (keeps, in_air) {
        (_, false) => gap + half,
        (true, true) => gap + half - moving_half,
        (false, true) => half - moving_half,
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
    let [radius, half] = mover(is_human(profile), hitbox);
    let gap = profile.number("CapsuleHeightMin");
    let lift = if in_air { 0.0 } else { half };
    Body {
        rule,
        radius,
        half,
        rise: (keeps || !in_air).then_some(gap + lift),
    }
}

/// Tells whether a bot has a human body.
fn is_human(profile: &Profile) -> bool {
    profile.text("BotType").eq_ignore_ascii_case("HUMAN")
}

/// Returns how far the target of a bot always is above the body that moves, or below it if that is negative,
/// besides the height of the spawn point.
fn added_height(profile: &Profile) -> Range {
    if profile.flag("KeepSpawnHeightFromGround?") {
        return Range::default();
    }
    let last = usize::from(profile.flag(IS_RANDOM));
    Range::new(profile.signed(HEIGHTS[0]), profile.signed(HEIGHTS[last]))
}

/// Tells whether hits push a bot as if it were in the air, which only depends on where its
/// target appears, above its body or below it (docs/porting-followup.md, C-005).
pub(crate) fn is_off_ground(profile: &Profile) -> bool {
    let count = if profile.flag(IS_RANDOM) { 2 } else { 1 };
    let mut used = HEIGHTS[..count].iter();
    profile.flag("KeepSpawnHeightFromGround?")
        || used.any(|key| profile.signed(key).abs() > AIMBEAST.spawn_heights.on_ground)
}

/// Returns from which to which height above the middle of the place where a bot can appear its target begins at the ground on which its
/// body stands. Without a value, the height of the spawn point decides (AB_M_BOT 366 to 3214, `ApplyKnockback` in `AB_C_Trainer`).
pub(crate) fn begins_low(profile: &Profile) -> Option<Range> {
    if profile.flag("KeepSpawnHeightFromGround?") {
        return None;
    }
    let near = AIMBEAST.spawn_heights.on_ground;
    let mean = added_height(profile).mean();
    Some(Range::new(-near - mean, near - mean))
}

/// Tells whether the target of a bot stays above or below the place that it has on the ground on which the bot
/// itself stands.
pub(crate) fn stays_up(profile: &Profile) -> bool {
    let is_raised = !profile.flag("SpawnInAir?") && added_height(profile) != Range::default();
    profile.flag("KeepSpawnHeightFromGround?") || is_raised
}

/// Tells whether a bot stands on the ground below its target.
pub(crate) fn stands_below(profile: &Profile) -> bool {
    stays_up(profile) && profile.number("GravityScale") > 0.0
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
fn find(points: &[(Spawn, i32)], is_wanted: impl Fn(i32) -> bool) -> Vec<Spawn> {
    let points = points.iter().filter(|(_, group)| is_wanted(*group));
    points.map(|(spawn, _)| *spawn).collect()
}

/// Moves a spawn point so far up that the player is not in the ground, if there is
/// room.
fn raise(mut spawn: Spawn, obstacles: &Obstacles) -> Spawn {
    let Point { x, y, z } = spawn.position;
    let room = Room::find(
        &obstacles.column(x, y),
        z,
        AIMBEAST.common_bodies.half_player,
    );
    if let Some((height, true)) = room.map(|room| room.fit(z, AIMBEAST.common_bodies.half_player)) {
        spawn.position.z = height;
    }
    spawn
}

/// Returns where the target of a bot appears at some spawn points, and what is not as in Aimbeast
/// because a block is there.
fn areas(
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
pub(crate) fn area(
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
    let near = ground.filter(|ground| point.z - ground <= AIMBEAST.spawn_heights.deepest);
    near.unwrap_or(point.z)
}

/// Puts a player on top of the ground who would be partly in it at some spawn points.
pub(crate) fn raise_all(
    spawns: &mut [Spawn],
    obstacles: &Obstacles,
    caveats: &mut Vec<&'static str>,
) {
    for spawn in spawns {
        let raised = raise(*spawn, obstacles);
        if raised != *spawn && !caveats.contains(&RAISED) {
            caveats.push(RAISED);
        }
        *spawn = raised;
    }
}

/// Returns the places of some bots at the points of a map. Those with the same needs share them, and bots
/// without a spawn point of their own use all of them.
pub(crate) fn groups(
    all: &[(Spawn, i32)],
    bots: &[(String, Need)],
    obstacles: &Obstacles,
    caveats: &mut Vec<&'static str>,
) -> Vec<SpawnGroup> {
    let mut needs: Vec<(Need, SpawnGroup)> = Vec::new();
    let mut left = AIMBEAST.spawn_heights.most_places;
    for (name, need) in bots {
        if let Some((_, group)) = needs.iter_mut().find(|(other, _)| other == need) {
            if !group.bots.contains(name) {
                group.bots.push(name.clone());
            }
            continue;
        }
        let mut points = find(all, |group| group == need.group);
        if points.is_empty() && !all.is_empty() {
            points = find(all, |_| true);
            caveats.push("some bots have no spawn point, so they use all of them");
        }
        if points.len() > left {
            points.truncate(left);
            caveats.push("the bots have too many spawn points, so some are left out");
        }
        left -= points.len();
        if points.is_empty() {
            continue;
        }
        let (areas, reason) = areas(&points, need, obstacles);
        caveats.extend(reason);
        let group = SpawnGroup {
            bots: vec![name.clone()],
            areas,
            path: None,
        };
        needs.push((*need, group));
    }
    needs.into_iter().map(|(_, group)| group).collect()
}
