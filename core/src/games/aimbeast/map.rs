//! Writes the map of a scenario as a `.map` file (docs/aimbeast-sgo-format.md,
//! section 9), and reads such files.
//!
//! The scale of a scenario's map has no effect in the game, so every block has
//! its final size.

use std::error::Error;

use super::bots::NewBots;
use super::format::{FString, StructArray, Tag, TagValue, Value};
use super::parts::{NamedValue, Parts, text};
use super::schema::MAP;
use crate::model::map::{Map, Obstacles, Shape, Solid, Spawn, Surface};
use crate::model::profiles::Player;
use crate::model::space::{Point, Rotation};
use crate::model::{BotKind, Scenario, Sourced};
use crate::report::Report;
use blocks::{Block, INVISIBLE, build, tip};
use scenery::{Changes, settle};
use spawns::{Points, half_body, is_free, place_bots, place_player};

mod blocks;
mod meshes;
pub(super) mod read;
mod scenery;
mod spawns;

pub(super) use spawns::{EYE_HEIGHT, HALF_PLAYER, Room};

/// Scale of every spawn point in a known file.
const MARKER_SCALE: f64 = 0.2;

/// Radius in centimetres of the ball that marks a spawn point. A blocked area
/// that touches it blocks the point.
pub(super) const MARKER: f64 = 50.0 * MARKER_SCALE;

/// Reason for bots that do not block any spawn points.
const TOO_FEW: &str = "there are too few spawn points to block those near other bots, because \
                       Aimbeast bots only appear at free ones";

/// Identifier of the engine's own structs.
const ENGINE: [u8; 16] = [0; 16];

/// The lists of things that a new map never has, with their structs.
const NOTHING: [(&str, &str, [u8; 16]); 3] = [
    (
        "JumpPads",
        "Jump_Pad_Struct",
        0x747a_385d_b822_3944_b99e_a73e_718b_7d38_u128.to_be_bytes(),
    ),
    (
        "Teleporters",
        "Teleporter_Struct",
        0xfb23_f4de_89e3_6348_a2d4_6962_a5f8_4e33_u128.to_be_bytes(),
    ),
    (
        "Containers",
        "Container_Struct",
        0xf59a_4723_077d_7e4e_9460_9eb5_a21c_2d4a_u128.to_be_bytes(),
    ),
];

/// What a scenario must say about its map.
pub(super) struct NewMap {
    /// Name of the map.
    pub name: String,
    /// Number of the spawn points that each kind of bots uses.
    pub groups: Vec<i32>,
    /// Whether the bots may block spawn points without using them all up.
    pub has_enough_points: bool,
}

/// Writes the map for some bots, if there is more than a name.
pub(super) fn write(
    model: &Scenario,
    bots: &NewBots,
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
            has_enough_points: true,
        });
    };
    let mut reasons = Vec::new();
    let player = model.player.as_ref().map(|player| &player.value);
    let (map, changes) = settle(&geometry.value, player, &bots.kinds);
    let map = with_ground(map, &bots.kinds, &mut reasons);
    let (walls, invisible) = blocks(&map);
    let mut invisible = with_tips(invisible, &map, player);
    let obstacles = obstacles(&map, &invisible);
    let (player, ground) = place_player(player, &map, &obstacles, &mut reasons);
    invisible.extend(ground);
    let (points, groups) = place_bots(&map, &bots.kinds, &obstacles, player, &mut reasons);
    let has_enough_points = points.last(bots.count, bots.free_radius.max(MARKER));
    if bots.free_radius > 0.0 && !has_enough_points {
        reasons.push(TOO_FEW);
    }
    let counts = [walls.len(), invisible.len(), points.all.len()];
    let records = records(&walls, &invisible, &points, player);
    let name = parts.add_records(&MAP, name, records)?;
    report.add_value(&model.map, Some(format!("Map = {name}")), &[]);
    let target = format!(
        "{name}.{} with {} blocks, {} invisible ones, {} spawn points for bots",
        MAP.extension, counts[0], counts[1], counts[2]
    );
    report.add_value(geometry, Some(target), &reasons);
    report_surfaces(geometry, &changes, report);
    Ok(NewMap {
        name,
        groups,
        has_enough_points,
    })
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

/// Builds a box that is not turned.
fn box_solid(position: Point, size: Point, surface: Surface) -> Solid {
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
    map.obstacles()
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
fn class(kind: &str) -> FString {
    FString::from(format!("/Game/Aimbeast/Editor/Blocks/{kind}.{kind}_C").as_str())
}

/// Builds a field of a transform.
fn field(name: &str, value: TagValue) -> Tag {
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

/// Builds the two lists for some blocks: their classes, and where they are.
fn block_records(names: [&'static str; 2], blocks: &[Block]) -> [NamedValue; 2] {
    let transforms = blocks.iter().map(|block| {
        let Rotation { x, y, z, w } = block.rotation;
        let rotation = TagValue::Quat([x, y, z, w].map(|part| part as f32));
        vec![
            field("Rotation", rotation),
            field("Translation", vector(block.position)),
            field("Scale3D", vector(block.scale)),
        ]
    });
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
fn marker(kind: &'static str, spawn: &Spawn) -> Block {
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
    records.extend(NOTHING.map(|(name, struct_name, guid)| {
        let nothing = StructArray {
            name: name.into(),
            array_index: 0,
            struct_name: struct_name.into(),
            guid,
            elements: Vec::new(),
        };
        (name, Value::Structs(nothing))
    }));
    records.push(("LastEdited", text("01/01/2026")));
    records.push(("GameVersion", Value::Float(1.8)));
    records
}
