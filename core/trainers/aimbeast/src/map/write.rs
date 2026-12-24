//! Writes the map of a scenario as a `.map` file (docs/aimbeast-sgo-format.md,
//! section 9), and reads such files.
//!
//! The scale of a scenario's map has no effect in the game, so every block has
//! its final size.

#[cfg(test)]
mod tests;

use std::error::Error;

use crate::body::write::is_still;
use crate::common::blocks::Block;
use crate::common::blocks::INVISIBLE;
use crate::common::blocks::build;
use crate::common::blocks::tip;
use crate::file::format::FString;
use crate::file::format::StructArray;
use crate::file::format::Tag;
use crate::file::format::TagValue;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::Parts;
use crate::file::parts::text;
use crate::file::schema::MAP;
use crate::map::scenery::Changes;
use crate::map::scenery::settle;
use crate::path::write::TrackPad;
use crate::spawn::write::Points;
use crate::spawn::write::is_free;
use crate::spawn::write::place_bots;
use crate::spawn::write::place_player;
use crate::wall::slopes;
use crate::write::bots::NewBots;
use crate::zone::write::Things;
use crate::zone::write::Visitor;
use contracts::model::BotKind;
use contracts::model::Scenario;
use contracts::model::Sourced;
use contracts::model::map::Map;
use contracts::model::map::Spawn;
use contracts::model::profiles::Player;
use contracts::report::Report;
use geometry::solid::Shape;
use geometry::solid::Solid;
use geometry::solid::Surface;
use geometry::space::Point;
use geometry::space::Rotation;
use physics::obstacles::Obstacles;

pub(crate) use crate::spawn::write::EYE_HEIGHT;
pub(crate) use crate::spawn::write::HALF_PLAYER;
pub(crate) use crate::spawn::write::Room;
pub(crate) use crate::spawn::write::half_body;
#[cfg(test)]
pub(crate) use crate::zone::write::samples;

/// Scale of every spawn point in a known file.
const MARKER_SCALE: f64 = 0.2;

/// Radius in centimetres of the ball that marks a spawn point. A blocked area
/// that touches it blocks the point.
pub(crate) const MARKER: f64 = 50.0 * MARKER_SCALE;

/// Reason for bots that only block the spawn points that they stand on.
const TOO_FEW: &str = "there are too few spawn points to block those near other bots, because \
                       Aimbeast bots only appear at free ones";

/// Reason for a player whose view stays clear because the last bot did not appear elsewhere.
const AWAY_FROM_LAST: &str =
    "new bots keep away from where the last one died, not from where the player looks";

/// Reason for a player whose view does not stay clear.
const IN_VIEW: &str = "new bots may appear where the player looks";

/// Longest time in seconds for which the player still looks at the place of the last bot if there
/// are others.
const LOOKS_ON: f64 = 0.25;

/// Depth in centimetres below 0 that does not matter, because numbers are rounded.
const ROUNDING: f64 = 0.01;

/// Depth in centimetres below the lowest body from which on a block does not count. Some maps have
/// walls that go down for kilometres, and only what is near the bodies can be in the way of a shot.
const DEEPEST: f64 = 50_000.0;

/// Identifier of the engine's own structs.
const ENGINE: [u8; 16] = [0; 16];

/// A list of things in a map.
pub(crate) struct List {
    /// Name of its record.
    pub(crate) name: &'static str,
    /// Name of the struct of each thing.
    struct_name: &'static str,
    /// Identifier of that struct.
    guid: u128,
}

/// The launch pads.
pub(crate) const PADS: List = List {
    name: "JumpPads",
    struct_name: "Jump_Pad_Struct",
    guid: 0x747a_385d_b822_3944_b99e_a73e_718b_7d38,
};

/// The teleporters.
pub(crate) const PORTALS: List = List {
    name: "Teleporters",
    struct_name: "Teleporter_Struct",
    guid: 0xfb23_f4de_89e3_6348_a2d4_6962_a5f8_4e33,
};

/// The containers of blocks, which a new map never has.
const CONTAINERS: List = List {
    name: "Containers",
    struct_name: "Container_Struct",
    guid: 0xf59a_4723_077d_7e4e_9460_9eb5_a21c_2d4a,
};

/// What a scenario must say about its map.
pub(crate) struct NewMap {
    /// Name of the map.
    pub name: String,
    /// Number of the spawn points that each kind of bots uses.
    pub groups: Vec<i32>,
    /// Which spawn points are blocked.
    pub blocked: Blocked,
}

/// Which spawn points the bots block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Blocked {
    /// Radius around a bot, unless the points would run out.
    pub radius: Option<f64>,
    /// Whether a bot that died still blocks its points when the next one appears.
    pub outlasts: bool,
}

/// Writes the map for some bots, if there is more than a name.
pub(crate) fn write(
    model: &Scenario,
    bots: &NewBots,
    gates: &[TrackPad],
    parts: &mut Parts,
    report: &mut Report,
) -> Result<NewMap, Box<dyn Error>> {
    let name = &model.map.value;
    let Some(geometry) = &model.geometry else {
        let reason = "maps are not converted yet, so Aimbeast needs one with this name";
        report.add_value(&model.map, Some(format!("Map = {name}")), &[reason]);
        return Ok(NewMap {
            name: name.clone(),
            groups: vec![1; bots.kinds.len()],
            blocked: Blocked {
                radius: Some(bots.free_radius),
                outlasts: false,
            },
        });
    };
    let mut reasons = Vec::new();
    let player = model.player.as_ref().map(|player| &player.value);
    let view = player.and_then(|player| player.clear_view);
    let (map, changes) = settle(&geometry.value, player, &bots.kinds);
    let map = with_ground(map, &bots.kinds, &mut reasons);
    let map = with_ends(map, &bots.kinds, &mut reasons);
    let (mut walls, invisible) = blocks(&map);
    let mut invisible = with_tips(invisible, &map, player);
    let obstacles = obstacles(&map, &invisible);
    let start = place_player(player, &map, &obstacles, &mut reasons);
    if let Some(hole) = &start.hole {
        invisible = hole.cut(&invisible);
    }
    invisible.extend(start.ground);
    let fates = bots
        .kinds
        .iter()
        .zip(&bots.fates)
        .filter_map(|(kind, fate)| {
            let character = &kind.profile.as_ref()?.value.character;
            Some((character, fate.as_ref()?))
        });
    let visitor = player.zip(start.fate.as_ref());
    let visitor = visitor.map(|(player, fate)| Visitor {
        character: &player.character,
        fate,
        walks: !is_still(player),
        rise: start.rise,
    });
    let fates: Vec<_> = fates.collect();
    let mut things = crate::zone::write::build(&map, &fates, visitor.as_ref(), &mut reasons);
    things.add_tracks(gates);
    let mut player = start.spawn;
    let (mut points, groups) = place_bots(&map, &bots.kinds, &obstacles, player, &mut reasons);
    let eyes = player.position + Point::new(0.0, 0.0, EYE_HEIGHT);
    let seen = view.map_or(0.0, |view| points.seen_radius(view, eyes));
    let blocked = blocked(&points, bots, seen, &mut reasons);
    let counts = [walls.len(), invisible.len(), points.all.len()];
    let lift = lift(&mut walls, &mut invisible, &mut points, &mut player);
    things.raise(lift);
    walls.extend(&things.deadly);
    let records = records(&walls, &invisible, &points, player, &things);
    let name = parts.add_records(&MAP, name, records)?;
    report.add_value(&model.map, Some(format!("Map = {name}")), &[]);
    let mut target = format!(
        "{name}.{} with {} blocks, {} invisible ones, {} spawn points for bots",
        MAP.extension, counts[0], counts[1], counts[2]
    ) + &things.summary();
    if lift > 0.0 {
        target += &format!(", lifted by {lift} cm");
    }
    report.add_value(geometry, Some(target), &reasons);
    report_surfaces(geometry, &changes, report);
    Ok(NewMap {
        name,
        groups,
        blocked,
    })
}

/// Decides which spawn points the bots block. The player sees those within a radius around the
/// last bot, if any. A dead bot only blocks its points for a short time, so only the living ones
/// can use them up.
fn blocked(points: &Points, bots: &NewBots, seen: f64, reasons: &mut Vec<&'static str>) -> Blocked {
    let lasting = |count: i32, radius: f64| {
        let lasts = points.last(count, radius.max(MARKER));
        lasts.then_some(radius)
    };
    if seen > 0.0 {
        let looks_on = bots.delay.is_none_or(|delay| delay.max <= LOOKS_ON);
        let radius = lasting(bots.count.max(2), seen.max(bots.free_radius));
        let radius = radius.filter(|_| looks_on || bots.count == 1);
        reasons.push(if radius.is_some() {
            AWAY_FROM_LAST
        } else {
            IN_VIEW
        });
        if radius.is_some() {
            return Blocked {
                radius,
                outlasts: true,
            };
        }
    }
    let radius = lasting(bots.count, bots.free_radius);
    if radius.is_none() {
        reasons.push(TOO_FEW);
    }
    Blocked {
        radius: radius.or_else(|| lasting(bots.count, 0.0)),
        outlasts: false,
    }
}

/// Returns the map with a ground if it has nothing solid. It is so low that the player's eyes can be
/// at the spawn point.
fn with_ground(mut map: Map, kinds: &[&BotKind], reasons: &mut Vec<&'static str>) -> Map {
    let bodies = kinds.iter().filter_map(|kind| kind.profile.as_ref());
    let bodies = bodies.map(|bot| half_body(&bot.value.character.hitbox));
    if let Some(floor) = map.missing_floor(bodies.fold(2.0 * HALF_PLAYER, f64::max)) {
        reasons.push("there is nothing solid in the map, so it gets a plain floor");
        map.solids.push(floor);
    }
    map
}

/// Returns the map with walls that are large enough at the ends of the slopes along which bots fly.
fn with_ends(mut map: Map, kinds: &[&BotKind], reasons: &mut Vec<&'static str>) -> Map {
    let bots = kinds
        .iter()
        .filter_map(|kind| Some((&kind.name, kind.profile.as_ref()?)));
    let mut stay = true;
    for (name, bot) in bots {
        stay &= slopes::widen(&mut map, name, &bot.value);
    }
    reasons.extend((!stay).then_some(slopes::LEAVES));
    map
}

/// Builds a box that is not turned.
pub(crate) fn box_solid(position: Point, size: Point, surface: Surface) -> Solid {
    Solid {
        shape: Shape::Box,
        position,
        rotation: Rotation::default(),
        size,
        surface,
    }
}

/// Builds the visible and the invisible blocks of a map, in which nothing visible is left that
/// stops nothing.
fn blocks(map: &Map) -> (Vec<Block>, Vec<Block>) {
    let (mut walls, mut invisible) = (Vec::new(), Vec::new());
    for solid in &map.solids {
        match solid.surface {
            Surface::Wall => walls.extend(build(solid)),
            Surface::Glass | Surface::CharacterClip => invisible.extend(build(solid)),
            Surface::ShotClip | Surface::Scenery => {}
        }
    }
    (walls, invisible)
}

/// Returns the invisible blocks of a map with the tips of its cones, unless a tip takes the room of
/// the player. The new body may be taller than the old one and hang into a cone.
fn with_tips(invisible: Vec<Block>, map: &Map, player: Option<&Player>) -> Vec<Block> {
    let tips: Vec<_> = map.solids.iter().flat_map(tip).collect();
    if tips.is_empty() {
        return invisible;
    }
    let all = [invisible.as_slice(), &tips].concat();
    if is_free(player, map, &obstacles(map, &all)) {
        all
    } else {
        invisible
    }
}

/// Returns what stops characters in the new map, where most invisible shapes are
/// hollow.
fn obstacles(map: &Map, invisible: &[Block]) -> Obstacles {
    let walls = map
        .solids
        .iter()
        .filter(|solid| solid.surface == Surface::Wall);
    let invisible = invisible.iter().map(|block| INVISIBLE.solid(block));
    let map = Map {
        solids: walls.cloned().chain(invisible).collect(),
        ..Map::default()
    };
    Obstacles::of(&map)
}

/// Moves everything in a map up by the same whole number of centimetres, so that no body at its spawn
/// point is below 0, and no block either, unless it is below [`DEEPEST`]. The level of the game seems
/// to have an invisible plane at 0 that stops shots. Returns the distance, which is 0 if nothing is
/// that low.
fn lift(
    walls: &mut [Block],
    invisible: &mut [Block],
    points: &mut Points,
    player: &mut Spawn,
) -> f64 {
    let bots = points.all.iter().zip(&points.halves);
    let bots = bots.map(|(spawn, half)| spawn.position.z - half);
    let body = bots.fold(player.position.z - HALF_PLAYER, f64::min);
    let blocks = walls.iter().chain(&*invisible).map(Block::lowest);
    let lowest = blocks.fold(body, f64::min).max(body - DEEPEST);
    let lift = (-lowest - ROUNDING).ceil().max(0.0);
    for block in walls.iter_mut().chain(invisible) {
        block.position.z += lift;
    }
    for spawn in points.all.iter_mut().chain([player]) {
        spawn.position.z += lift;
    }
    lift
}

/// Reports the solids that the game has nothing equal for, with what became of those that stop
/// nothing.
fn report_surfaces(geometry: &Sourced<Map>, changes: &Changes, report: &mut Report) {
    let solids = geometry.value.solids.iter();
    let count = |surface| solids.clone().filter(|s| s.surface == surface).count();
    let glass = count(Surface::Glass);
    if glass > 0 {
        let target = format!("{glass} invisible walls that shots pass");
        let reason = "invisible walls in Aimbeast do not stop shots";
        report.add_value(geometry, Some(target), &[reason]);
    }
    let clips = count(Surface::ShotClip);
    if clips > 0 {
        let target = format!("{clips} walls that only stop shots are left out");
        let reason = "Aimbeast has no walls that only stop shots";
        report.add_value(geometry, Some(target), &[reason]);
    }
    for (count, change, reason) in [
        (
            changes.reached,
            "are solid",
            "everything visible in Aimbeast is solid, and somebody can get to these",
        ),
        (
            changes.left_out,
            "are left out",
            "everything visible in Aimbeast is solid, and these would stop shots at the bots",
        ),
    ] {
        if count > 0 {
            let target = format!("{count} visible blocks that stop nothing {change}");
            report.add_value(geometry, Some(target), &[reason]);
        }
    }
    let is_rebuilt = |solid: &&Solid| {
        matches!(solid.surface, Surface::Glass | Surface::CharacterClip) && build(solid).len() > 1
    };
    let rebuilt = solids.clone().filter(is_rebuilt).count();
    if rebuilt > 0 {
        let target = format!("{rebuilt} invisible walls built from several boxes");
        let reason = "only boxes can be invisible in Aimbeast, so thin ones follow each side";
        report.add_value(geometry, Some(target), &[reason]);
    }
}

/// Returns the path of a block's class.
pub(crate) fn class(kind: &str) -> FString {
    FString::new(&format!("/Game/Aimbeast/Editor/Blocks/{kind}.{kind}_C"))
}

/// Builds a field of a transform.
pub(crate) fn field(name: &'static str, value: TagValue) -> Tag {
    Tag {
        name: name.into(),
        array_index: 0,
        value,
    }
}

/// Returns three distances as the file has them.
fn vector(point: Point) -> TagValue {
    let largest = f64::from(f32::MAX);
    TagValue::Vector(
        point
            .axes()
            .map(|axis| axis.clamp(-largest, largest) as f32),
    )
}

/// Returns where a block is.
pub(crate) fn transform(block: &Block) -> Vec<Tag> {
    let Rotation { x, y, z, w } = block.rotation;
    let rotation = TagValue::Quat([x, y, z, w].map(|part| part as f32));
    vec![
        field("Rotation", rotation),
        field("Translation", vector(block.position)),
        field("Scale3D", vector(block.scale)),
    ]
}

/// Builds a list of things from their fields.
pub(crate) fn structs(list: &List, elements: Vec<Vec<Tag>>) -> NamedValue {
    let things = StructArray {
        name: list.name.into(),
        array_index: 0,
        struct_name: list.struct_name.into(),
        guid: list.guid.to_be_bytes(),
        elements,
    };
    (list.name, Value::Structs(things))
}

/// Builds the two lists for some blocks: their classes, and where they are.
fn block_records(names: [&'static str; 2], blocks: &[Block]) -> [NamedValue; 2] {
    let transforms = blocks.iter().map(transform);
    let transforms = StructArray {
        name: names[1].into(),
        array_index: 0,
        struct_name: "Transform".into(),
        guid: ENGINE,
        elements: transforms.collect(),
    };
    let classes = blocks.iter().map(|block| class(block.kind));
    [
        (names[0], Value::Strs(classes.collect())),
        (names[1], Value::Structs(transforms)),
    ]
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

/// Builds all records of a map in the order of the newest known files.
fn records(
    walls: &[Block],
    invisible: &[Block],
    points: &Points,
    player: Spawn,
    things: &Things,
) -> Vec<NamedValue> {
    let bots: Vec<_> = points
        .all
        .iter()
        .map(|spawn| marker("AI_Spawn", spawn))
        .collect();
    let player = [marker("P_Spawn", &player)];
    let mut records = Vec::new();
    records.extend(block_records(["Objects", "ObjectsTransform"], walls));
    records.extend(block_records(
        ["InvisibleWalls", "InvisibleWallsTransform"],
        invisible,
    ));
    records.extend(block_records(
        ["AISpawnPoints", "AISpawnPointsTransform"],
        &bots,
    ));
    records.push(("AISpawnPointsGroups", Value::Ints(points.groups.clone())));
    records.extend(block_records(
        ["PSpawnPoints", "PSpawnPointsTransform"],
        &player,
    ));
    records.extend(things.records());
    records.push(structs(&CONTAINERS, Vec::new()));
    records.push(("LastEdited", text("01/01/2026")));
    records.push(("GameVersion", Value::Float(1.8)));
    records
}
