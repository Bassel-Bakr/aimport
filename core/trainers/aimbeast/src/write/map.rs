//! Writes the map of a scenario as a `.map` file with everything that is in it: blocks, spawn points, launch pads
//! and teleporters.

#[cfg(test)]
mod tests;

use crate::common::blocks::Block;
use crate::common::bodies::EYE_HEIGHT;
use crate::common::bodies::HALF_PLAYER;
use crate::common::bodies::is_still;
use crate::common::pads::TrackPad;
use crate::file::parts::Parts;
use crate::file::schema::MAP;
use crate::map;
use crate::map::build::build;
use crate::map::scenery::Changes;
use crate::map::scenery::Starts;
use crate::map::scenery::settle;
use crate::map::write::obstacles;
use crate::map::write::report_surfaces;
use crate::map::write::with_ground;
use crate::map::write::with_tips;
use crate::spawn::crowds::place_bots;
use crate::spawn::crowds::places;
use crate::spawn::player::is_free;
use crate::spawn::player::place_player;
use crate::spawn::points;
use crate::spawn::points::Blocked;
use crate::spawn::points::Points;
use crate::spawn::write::point_records;
use crate::wall::slopes::with_ends;
use crate::write::bots::NewBots;
use crate::zone;
use crate::zone::users::Visitor;
use contracts::model::BotKind;
use contracts::model::Scenario;
use contracts::model::map::Map;
use contracts::model::map::Spawn;
use contracts::model::profiles::Player;
use contracts::report::Report;
use geometry::space::Point;
use physics::obstacles::Obstacles;
use std::error::Error;

/// Depth in centimetres below the lowest body from which on a block does not count. Some maps have
/// walls that go down for kilometres, and only what is near the bodies can be in the way of a shot.
const DEEPEST: f64 = 50_000.0;

/// Depth in centimetres below 0 that does not matter, because numbers are rounded.
const ROUNDING: f64 = 0.01;

/// What a scenario must say about its map.
pub(crate) struct NewMap {
    /// Name of the map.
    pub name: String,
    /// Number of the spawn points that each kind of bots uses.
    pub groups: Vec<i32>,
    /// Which spawn points are blocked.
    pub blocked: Blocked,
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
    let (map, changes) = settled(&geometry.value, player, &bots.kinds);
    let map = with_ground(map, &bots.kinds, &mut reasons);
    let map = with_ends(map, &bots.kinds, &mut reasons);
    let (mut walls, invisible) = map::write::blocks(&map);
    let has_room = |obstacles: &Obstacles| is_free(player, &map, obstacles);
    let mut invisible = with_tips(invisible, &map, has_room);
    let obstacles = obstacles(&map, &invisible);
    let start = place_player(player, &map, &obstacles, &mut reasons);
    if let Some(hole) = &start.hole {
        invisible = hole.cut(&invisible);
    }
    invisible.extend(start.ground.iter().flat_map(build));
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
    let mut things = zone::write::build(&map, &fates, visitor.as_ref(), &mut reasons);
    things.add_tracks(gates);
    let mut player = start.spawn;
    let (mut points, groups) = place_bots(&map, &bots.kinds, &obstacles, player, &mut reasons);
    let eyes = player.position + Point::new(0.0, 0.0, EYE_HEIGHT);
    let seen = view.map_or(0.0, |view| points.seen_radius(view, eyes));
    let NewBots {
        count,
        delay,
        free_radius,
        ..
    } = *bots;
    let blocked = points::blocked(&points, count, delay, free_radius, seen, &mut reasons);
    let counts = [walls.len(), invisible.len(), points.all.len()];
    let lift = lift(&mut walls, &mut invisible, &mut points, &mut player);
    things.raise(lift);
    walls.extend(&things.deadly);
    let spawns = point_records(&points, player);
    let records = map::write::records(&walls, &invisible, spawns, things.records());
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

/// Returns the map without solids that stop nothing, and how many of them are walls now or gone.
pub(crate) fn settled(map: &Map, player: Option<&Player>, kinds: &[&BotKind]) -> (Map, Changes) {
    settle(map, |obstacles| {
        let start = place_player(player, map, obstacles, &mut Vec::new()).spawn;
        let [movers, others] = places(map, kinds, obstacles, start);
        Starts {
            player: start.position,
            walks: !player.is_some_and(is_still),
            movers,
            others,
        }
    })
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
