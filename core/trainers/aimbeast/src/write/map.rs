//! Writes the map of a scenario as a `.map` file with everything that is in it: blocks, spawn points, launch pads
//! and teleporters.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use std::error::Error;

use crate::common::blocks::Block;
use crate::common::bodies::is_still;
use crate::common::pads::TrackPad;
use crate::common::rides::Ride;
use crate::file::parts::Parts;
use crate::file::schema::MAP;
use crate::map::build::build;
use crate::map::domes::{Domes, round};
use crate::map::scenery::{Changes, Starts, settle};
use crate::map::write::{obstacles, report_surfaces, with_ground, with_tips};
use crate::path::flights;
use crate::spawn::crowds::{place_bots, places};
use crate::spawn::heights::ground;
use crate::spawn::notes;
use crate::spawn::once::appear_once;
use crate::spawn::player::{is_free, place_player};
use crate::spawn::points;
use crate::spawn::points::{Blocked, Points};
use crate::spawn::seats::Seats;
use crate::spawn::sides::Sides;
use crate::spawn::slots::Tie;
use crate::spawn::write::point_records;
use crate::wall::slopes;
use crate::write::bots::NewBots;
use crate::zone::arrivals::arrivals;
use crate::zone::shoves::Shoves;
use crate::zone::springs::Spring;
use crate::zone::trapdoors::Trapdoor;
use crate::zone::users::Visitor;
use crate::zone::walls;
use crate::{map, zone};
use contracts::choices::Choice;
use contracts::report::Report;
use contracts::scenario::map::{Map, Spawn};
use contracts::scenario::profiles::Player;
use contracts::scenario::{BotKind, Scenario};
use geometry::space::Point;
use physics::obstacles::Obstacles;

/// What a scenario must say about its map.
pub(crate) struct NewMap {
    /// Name of the map.
    pub name: String,
    /// Number of the spawn points that each kind of bots uses.
    pub groups: Vec<i32>,
    /// Which spawn points are blocked.
    pub blocked: Blocked,
    /// Whether something in it ends the run.
    pub ends: bool,
}

/// Reason for places that are left out because bots would touch the launch pads of each other there.
const FEWER: &str = "bots fly at the player from launch pads, so they appear at fewer places that are not too close together";

/// Reason for a player who bounces off walls between zones, each time elsewhere.
const SLOWED: &str =
    "walls do not throw an Aimbeast player back, so zones move the player a bit slower along them";

/// Reason for launch pads before walls that throw the player back.
const BACK: &str = "walls do not throw an Aimbeast player back, so invisible launch pads before them do, with speeds by chance that are about the same, and they also throw bots";

/// Reason for bots that may appear out of the view of a player who only wants them in it.
const ANYWHERE: &str = "new bots appear anywhere, not only where the player looks if possible";

/// What moves bots and the player instead of something in the source.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Helpers<'a> {
    /// Launch pads along the paths of bots.
    pub gates: &'a [TrackPad],
    /// The blocks that carry bots along their paths.
    pub rides: &'a [Ride],
    /// The sides between which bots change.
    pub sides: Option<&'a Sides>,
    /// The places of bots that always come back to their own one.
    pub tie: Option<&'a Tie>,
    /// The places of bots that never come back.
    pub seats: Option<&'a Seats>,
    /// Trapdoors above teleporters.
    pub trapdoors: &'a [Trapdoor],
    /// Launch pads that move the player.
    pub shoves: Option<&'a Shoves>,
    /// The launch pad that throws the player up.
    pub spring: Option<&'a Spring>,
    /// How far up the player looks at the start in degrees, if they float above the map and look down.
    pub view: Option<f64>,
    /// Whether the player may stand in a pit. The plain floor of a map without anything solid never gets one.
    pub digs: bool,
}

/// Writes the map for some bots, which may appear in teleporters, if there is more than a name.
pub(crate) fn write(
    scenario: &Scenario,
    bots: &NewBots,
    helpers: Helpers,
    parts: &mut Parts,
    report: &mut Report,
) -> Result<NewMap, Box<dyn Error>> {
    let Helpers {
        gates,
        rides,
        sides,
        tie,
        seats,
        trapdoors,
        shoves,
        spring,
        view: down,
        digs,
    } = helpers;
    let name = &scenario.map.value;
    let Some(geometry) = &scenario.geometry else {
        let reason = "maps are not converted yet, so Aimbeast needs one with this name";
        let view = scenario
            .player
            .as_ref()
            .and_then(|player| player.value.clear_view);
        let anywhere = view.filter(|view| view.is_inverted).map(|_| ANYWHERE);
        let reasons: Vec<_> = [reason].into_iter().chain(anywhere).collect();
        report.add_value(&scenario.map, Some(format!("Map = {name}")), &reasons);
        return Ok(NewMap {
            name: name.clone(),
            groups: vec![1; bots.kinds.len()],
            blocked: Blocked {
                radius: Some(bots.free_radius),
                outlasts: false,
                nothing: bots.meet && bots.free_radius == 0.0,
            },
            ends: false,
        });
    };
    let mut reasons = Vec::new();
    let digs = digs && !geometry.value.solids.is_empty();
    let player = scenario.player.as_ref().map(|player| &player.value);
    let view = player.and_then(|player| player.clear_view);
    let (map, changes, domes) = settled(
        &geometry.value,
        player,
        &bots.kinds,
        sides.map_or(&[], |sides| &sides.ends),
        digs,
    );
    let mut map = with_ground(map, &bots.kinds, &mut reasons);
    reasons.extend(slopes::loss(&map, &bots.kinds));
    let (mut walls, mut invisible, mut obstacles) = built(&map, player);
    let mut start = place_player(player, &map, &obstacles, digs, &mut reasons);
    if start.can_dig {
        report.offer(Choice::Pit);
    }
    if let Some(pit) = start.pit.take() {
        map = pit;
        (walls, invisible, obstacles) = built(&map, player);
    }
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
    let mut visitor = visitor.map(|(player, fate)| Visitor {
        character: &player.character,
        fate,
        walks: !is_still(player),
        rise: start.rise,
        exits: Vec::new(),
    });
    let fates: Vec<_> = fates.collect();
    let floor = |trapdoor: &Trapdoor| ground(trapdoor.place, &obstacles);
    let shafts = trapdoors.iter().map(|it| it.build(floor(it)));
    let shafts: Vec<_> = shafts.collect();
    for shaft in &shafts {
        invisible = shaft.clear(&invisible);
    }
    if let Some(visitor) = &mut visitor {
        let is_shared = |index: &usize| fates.iter().any(|(_, it)| it.touched.contains_key(index));
        for arrival in arrivals([&geometry.value, &map], visitor, &obstacles, &mut reasons) {
            if !is_shared(&arrival.zone) {
                invisible = arrival.hole.cut(&invisible);
                invisible.extend(arrival.walls.iter().flat_map(build));
                visitor.exits.push((arrival.zone, arrival.place));
            }
        }
    }
    let mut things = zone::write::build(
        (
            &map,
            scenario.damage_limit.value,
            scenario.player_lives.value,
        ),
        &fates,
        (visitor.as_ref(), shoves.map_or(0.0, |it| it.spread)),
        &mut reasons,
    );
    things.add_tracks(gates);
    things.rides = rides.to_vec();
    things.add_pads(shoves.map_or(&[], |it| &it.pads));
    things.add_pads(spring.map(|it| it.pad(start.spawn.position)).as_slice());
    let back = scenario.player.as_ref();
    let back = back.map_or_else(Vec::new, |it| walls::pads(&it.value, &map, &obstacles));
    reasons.extend((!back.is_empty()).then_some(BACK));
    things.add_pads(&back);
    let is_thrown = start.guided_way().is_some();
    let bounces = player.is_some_and(|player| player.character.movement.bounces);
    reasons.extend((is_thrown && bounces).then_some(SLOWED));
    things.add_rooms(sides.map_or(&[], |sides| &sides.portals));
    for shaft in &shafts {
        things.add_trapdoor(shaft, &map, visitor.as_ref());
    }
    let mut player = start.spawn;
    let maps = [&map, &geometry.value];
    let (mut points, mut groups) = place_bots(maps, &bots.kinds, &obstacles, player, &mut reasons);
    let flight = flights::common(&bots.kinds);
    let is_less = flight.is_some_and(|(_, body)| points.part(flights::apart(body)));
    reasons.extend(is_less.then_some(FEWER));
    if let Some(tie) = tie {
        let (rooms, starts) = tie.hide(&mut points, &mut groups, (&map, player));
        things.add_rooms(&rooms);
        things.add_tracks(&starts);
    }
    if let Some(seats) = seats {
        seats.give(&mut points, &mut groups, &mut reasons);
    }
    let eyes = player.position + Point::new(0.0, 0.0, AIMBEAST.common_bodies.eye_height);
    let hidden = view.filter(|view| !view.is_inverted);
    let seen = hidden.map_or(0.0, |view| points.seen_radius(view, eyes));
    let NewBots {
        count,
        delay,
        free_radius,
        meet,
        ..
    } = *bots;
    let room = (free_radius, meet);
    let shown = view.filter(|view| view.is_inverted).is_some_and(|view| {
        let middle = player.position - Point::new(0.0, 0.0, start.rise);
        let [front, ..] = player.rotation.axes();
        let all = points.all.len();
        let is_shown = appear_once(bots.kinds.iter().copied())
            && points.show(&view, (middle, front), count, free_radius);
        let left = points.all.len();
        if left < all {
            report.note(notes::in_view(&view, &geometry.value, [left, all]));
        }
        reasons.extend((!is_shown).then_some(ANYWHERE));
        is_shown
    });
    let blocked = if seats.is_some() {
        Blocked {
            radius: None,
            outlasts: false,
            nothing: true,
        }
    } else {
        points::blocked(&points, count, delay, room, seen, &mut reasons)
    };
    if let Some(up) = down {
        let tops = map.solids.iter().flat_map(|solid| solid.bodies()).flatten();
        let top = tops
            .map(|corner| corner.z)
            .fold(player.position.z, f64::max);
        player = things.look_down(player, top, up);
    }
    let goal = scenario.player.as_ref().map(|player| {
        let above = player.value.character.eye_height;
        eyes - Point::new(0.0, 0.0, above)
    });
    if let Some((goal, flight)) = goal.zip(flight) {
        let points = points.all.iter_mut();
        let pads = points.map(|point| flights::launch(point, goal, flight, &obstacles));
        things.add_tracks(&pads.collect::<Vec<_>>());
    }
    let counts = [walls.len(), invisible.len(), points.all.len()];
    let lift = lift(&mut walls, &mut invisible, &mut points, &mut player);
    things.raise(lift);
    walls.extend(things.deadly.iter().chain(&things.last));
    let spawns = point_records(&points, player);
    let records = map::write::records(&walls, &invisible, spawns, things.records());
    let name = parts.add_records(&MAP, name, records)?;
    report.add_value(&scenario.map, Some(format!("Map = {name}")), &[]);
    let mut target = format!(
        "{name}.{} with {} blocks, {} invisible ones, {} spawn points for bots",
        MAP.extension, counts[0], counts[1], counts[2]
    );
    if shown {
        target += " where the player looks at first";
    }
    target += &things.summary();
    if lift > 0.0 {
        target += &format!(", lifted by {lift} cm");
    }
    report.add_value(geometry, Some(target), &reasons);
    report_surfaces(geometry, &changes, &domes, report);
    Ok(NewMap {
        name,
        groups,
        blocked,
        ends: !things.last.is_empty(),
    })
}

/// Builds the visible and the invisible blocks of a map with a player, and what both stop.
fn built(map: &Map, player: Option<&Player>) -> (Vec<Block>, Vec<Block>, Obstacles) {
    let (walls, invisible) = map::write::blocks(map);
    let has_room = |obstacles: &Obstacles| is_free(player, map, obstacles);
    let invisible = with_tips(invisible, map, has_room);
    let obstacles = obstacles(map, &invisible);
    (walls, invisible, obstacles)
}

/// Returns the map without solids that stop nothing and with balls for its domes, and what became of both. Bots can also come out of teleporters at some points.
pub(crate) fn settled(
    map: &Map,
    player: Option<&Player>,
    kinds: &[&BotKind],
    ends: &[Point],
    digs: bool,
) -> (Map, Changes, Domes) {
    let starts = |obstacles: &Obstacles| {
        let start = place_player(player, map, obstacles, digs, &mut Vec::new()).spawn;
        let [movers, mut others] = places(map, kinds, obstacles, start);
        others.extend(ends);
        Starts {
            player: start.position,
            walks: !player.is_some_and(is_still),
            movers,
            others,
        }
    };
    let (settled, changes) = settle(map, starts);
    let (rounded, domes) = round(settled, starts);
    (rounded, changes, domes)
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
    let body = bots.fold(
        player.position.z - AIMBEAST.common_bodies.half_player,
        f64::min,
    );
    let blocks = walls.iter().chain(&*invisible).map(Block::lowest);
    let lowest = blocks
        .fold(body, f64::min)
        .max(body - AIMBEAST.write_map.deepest);
    let lift = (-lowest - AIMBEAST.write_map.rounding).ceil().max(0.0);
    for block in walls.iter_mut().chain(invisible) {
        block.position.z += lift;
    }
    for spawn in points.all.iter_mut().chain([player]) {
        spawn.position.z += lift;
    }
    lift
}
