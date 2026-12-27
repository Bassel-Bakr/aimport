//! Writes the blocks of a map as records of a `.map` file (docs/aimbeast-sgo-format.md, section 9).

use crate::AIMBEAST;
use crate::common::blocks::{Block, INVISIBLE};
use crate::common::bodies::half_body;
use crate::common::places::{List, block_records, structs};
use crate::file::format::Value;
use crate::file::parts::{NamedValue, text};
use crate::map::build::{build, tip};
use crate::map::domes::Domes;
use crate::map::scenery::Changes;
use contracts::report::Report;
use contracts::scenario::map::Map;
use contracts::scenario::{BotKind, Sourced};
use geometry::solid::{Solid, Surface};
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
    if let Some(floor) =
        map.missing_floor(bodies.fold(2.0 * AIMBEAST.common_bodies.half_player, f64::max))
    {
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
/// nothing and of the domes.
pub(crate) fn report_surfaces(
    geometry: &Sourced<Map>,
    changes: &Changes,
    domes: &Domes,
    report: &mut Report,
) {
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
    for (count, change, reason) in [
        (
            domes.balls,
            "are whole balls",
            "Aimbeast has no half balls, and nobody sees the other half or gets to it",
        ),
        (
            domes.plates,
            "are built from flat plates",
            "Aimbeast has no hollow half balls, and a whole one would be in the way",
        ),
    ] {
        if count > 0 {
            report.add_value(geometry, Some(format!("{count} domes {change}")), &[reason]);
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
