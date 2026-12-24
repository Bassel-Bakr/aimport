//! Writes the map of a scenario as a `.map` file (docs/aimbeast-sgo-format.md,
//! section 9), and reads such files.
//!
//! The scale of a scenario's map has no effect in the game, so every block has
//! its final size.

use crate::common::blocks::Block;
use crate::common::blocks::INVISIBLE;
use crate::common::bodies::HALF_PLAYER;
use crate::common::bodies::half_body;
use crate::common::places::List;
use crate::common::places::block_records;
use crate::common::places::structs;
use crate::file::format::Value;
use crate::file::parts::NamedValue;
use crate::file::parts::text;
use crate::map::build::build;
use crate::map::build::tip;
use crate::map::scenery::Changes;
use contracts::model::BotKind;
use contracts::model::Sourced;
use contracts::model::map::Map;
use contracts::report::Report;
use geometry::solid::Solid;
use geometry::solid::Surface;
use physics::obstacles::Obstacles;

/// The containers of blocks, which a new map never has.
const CONTAINERS: List = List {
    name: "Containers",
    struct_name: "Container_Struct",
    guid: 0xf59a_4723_077d_7e4e_9460_9eb5_a21c_2d4a,
};

/// Returns the map with a ground if it has nothing solid. It is so low that the player's eyes can be
/// at the spawn point.
pub(crate) fn with_ground(
    mut map: Map,
    kinds: &[&BotKind],
    reasons: &mut Vec<&'static str>,
) -> Map {
    let bodies = kinds.iter().filter_map(|kind| kind.profile.as_ref());
    let bodies = bodies.map(|bot| half_body(&bot.value.character.hitbox));
    if let Some(floor) = map.missing_floor(bodies.fold(2.0 * HALF_PLAYER, f64::max)) {
        reasons.push("there is nothing solid in the map, so it gets a plain floor");
        map.solids.push(floor);
    }
    map
}

/// Builds the visible and the invisible blocks of a map, in which nothing visible is left that
/// stops nothing.
pub(crate) fn blocks(map: &Map) -> (Vec<Block>, Vec<Block>) {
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
/// the player, who needs some that is free. The new body may be taller than the old one and hang into a
/// cone.
pub(crate) fn with_tips(
    invisible: Vec<Block>,
    map: &Map,
    is_free: impl Fn(&Obstacles) -> bool,
) -> Vec<Block> {
    let tips: Vec<_> = map.solids.iter().flat_map(tip).collect();
    if tips.is_empty() {
        return invisible;
    }
    let all = [invisible.as_slice(), &tips].concat();
    if is_free(&obstacles(map, &all)) {
        all
    } else {
        invisible
    }
}

/// Returns what stops characters in the new map, where most invisible shapes are
/// hollow.
pub(crate) fn obstacles(map: &Map, invisible: &[Block]) -> Obstacles {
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

/// Reports the solids that the game has nothing equal for, with what became of those that stop
/// nothing.
pub(crate) fn report_surfaces(geometry: &Sourced<Map>, changes: &Changes, report: &mut Report) {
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

/// Builds all records of a map in the order of the newest known files, with those of its spawn points and
/// of its zones.
pub(crate) fn records(
    walls: &[Block],
    invisible: &[Block],
    spawns: Vec<NamedValue>,
    zones: [NamedValue; 2],
) -> Vec<NamedValue> {
    let mut records = Vec::new();
    records.extend(block_records(["Objects", "ObjectsTransform"], walls));
    records.extend(block_records(
        ["InvisibleWalls", "InvisibleWallsTransform"],
        invisible,
    ));
    records.extend(spawns);
    records.extend(zones);
    records.push(structs(&CONTAINERS, Vec::new()));
    records.push(("LastEdited", text("01/01/2026")));
    records.push(("GameVersion", Value::Float(1.8)));
    records
}
