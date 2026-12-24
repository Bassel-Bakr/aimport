//! Decides what becomes of solids that everybody sees but that stop nothing. Aimbeast has none, so
//! each one becomes a wall or is left out.
//!
//! One that nobody can get to becomes a wall, because that changes nothing. One that somebody can
//! get to becomes a wall too, because a hole in the room is worse, unless shots at the bots would
//! hit it. Straight ways with one turn show where somebody can get to, so a room behind more
//! corners can be missed.

#[cfg(test)]
mod tests;

use crate::common::bodies::EYE_HEIGHT;
use crate::spawn::write::place_bots;
use contracts::model::BotKind;
use contracts::model::map::Map;
use contracts::model::map::Spawn;
use geometry::solid::Surface;
use geometry::space::Point;
use physics::obstacles::Obstacles;

/// Number of directions in which somebody leaves a place.
const DIRECTIONS: usize = 150;

/// Most places from which somebody goes on in all directions.
const MOST_STARTS: usize = 40;

/// Number of places on the ways from a place where somebody turns.
const TURNS: usize = 3;

/// Share of the way to an obstacle after which somebody turns.
const TURN: f64 = 0.9;

/// Distance in centimetres that stands for a way without an end.
const FAR: f64 = 1e6;

/// Room in centimetres that a bot needs behind its middle.
const BEHIND: f64 = 60.0;

/// Gap in centimetres that still counts as no gap.
const ROUNDING: f64 = 1.0;

/// Most places at which the player may aim if they are not spawn points.
const MOST_AIMS: usize = 200;

/// What became of the solids that stop nothing, apart from those that nobody can get to.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Changes {
    /// How many are walls that somebody can get to.
    pub reached: usize,
    /// How many are left out, because they would stop shots.
    pub left_out: usize,
}

/// Where the player and the bots of a map start.
pub(crate) struct Starts {
    /// The place of the player.
    pub player: Point,
    /// Whether the player can walk.
    pub walks: bool,
    /// The places of the bots that move.
    pub movers: Vec<Point>,
    /// Those of the others.
    pub others: Vec<Point>,
}

/// Where somebody can be, and where shots go.
struct Scene {
    /// Points around the space that somebody can get to.
    places: Vec<Point>,
    /// Where the eyes of the player are at the start.
    eyes: Point,
    /// Where the player may aim.
    aims: Vec<Point>,
}

/// Returns the map without solids that stop nothing: they are walls now, or gone. Where everybody starts
/// between its obstacles is only looked up if there are some.
pub(crate) fn settle(map: &Map, starts: impl FnOnce(&Obstacles) -> Starts) -> (Map, Changes) {
    let mut map = map.clone();
    let mut changes = Changes::default();
    if map
        .solids
        .iter()
        .all(|solid| solid.surface != Surface::Scenery)
    {
        return (map, changes);
    }
    let scene = Scene::new(&map, starts);
    map.solids.retain_mut(|solid| {
        if solid.surface != Surface::Scenery {
            return true;
        }
        let shape = Obstacles::new([&*solid]);
        solid.surface = Surface::Wall;
        if shape.is_behind(&scene.places) {
            return true;
        }
        let stops_shots = scene.is_in_the_way(&shape);
        changes.left_out += usize::from(stops_shots);
        changes.reached += usize::from(!stops_shots);
        !stops_shots
    });
    (map, changes)
}

impl Scene {
    /// Looks around in a map. If the player sees no bot at the start, they come into sight later, so
    /// then the player may aim at any place.
    fn new(map: &Map, starts: impl FnOnce(&Obstacles) -> Starts) -> Self {
        let obstacles = Obstacles::of(map);
        let Starts {
            player,
            walks,
            mut movers,
            others,
        } = starts(&obstacles);
        let eyes = player + Point::new(0.0, 0.0, EYE_HEIGHT);
        let spawns = [&movers[..], &others[..]].concat();
        if walks {
            movers.push(player);
        }
        let mut places = vec![player, eyes];
        places.extend(others);
        places.extend(reach(movers, &obstacles));
        let cover = map.solids.iter();
        let cover = Obstacles::new(cover.filter(|solid| solid.surface.stops_shots()));
        let is_in_sight = |aim: &Point| {
            let way = *aim - eyes;
            let end = cover.way(eyes, way.unit());
            end.is_none_or(|end| end >= way.length() - ROUNDING)
        };
        let mut aims: Vec<_> = spawns.into_iter().filter(is_in_sight).collect();
        if walks || aims.is_empty() {
            aims.extend(thinned(&places, MOST_AIMS).filter(is_in_sight));
        }
        Self { places, eyes, aims }
    }

    /// Tells whether something would stop shots, or is around the player.
    fn is_in_the_way(&self, shape: &Obstacles) -> bool {
        let is_hit = |aim: &Point| {
            let way = *aim - self.eyes;
            let near = shape.way(self.eyes, way.unit());
            near.is_some_and(|near| near < way.length() + BEHIND)
        };
        shape.contains(self.eyes) || self.aims.iter().any(is_hit)
    }
}

/// Returns where the bots that move appear, and where the others do.
pub(crate) fn bots(
    map: &Map,
    kinds: &[&BotKind],
    obstacles: &Obstacles,
    player: Spawn,
) -> [Vec<Point>; 2] {
    let (points, numbers) = place_bots(map, kinds, obstacles, player, &mut Vec::new());
    let movers = kinds.iter().zip(numbers).filter(|(kind, _)| moves(kind));
    let movers: Vec<_> = movers.map(|(_, number)| number).collect();
    let mut found = [Vec::new(), Vec::new()];
    for (spawn, group) in points.all.iter().zip(points.groups) {
        found[usize::from(!movers.contains(&group))].push(spawn.position);
    }
    found
}

/// Tells whether a bot leaves the place where it appears.
fn moves(kind: &BotKind) -> bool {
    let bot = kind
        .profile
        .as_ref()
        .map(|bot| &bot.value.character.movement);
    bot.is_none_or(|movement| movement.speed > 0.0 || !movement.floats())
}

/// Returns at most some of the points, evenly spread.
fn thinned(points: &[Point], most: usize) -> impl Iterator<Item = Point> + use<> {
    let step = points.len().div_ceil(most).max(1);
    let points: Vec<_> = points.iter().copied().step_by(step).collect();
    points.into_iter()
}

/// Returns directions that are spread evenly.
fn directions() -> impl Iterator<Item = Point> {
    let turn = std::f64::consts::PI * (3.0 - 5.0_f64.sqrt());
    (0..DIRECTIONS).map(move |index| {
        let up = 1.0 - (2.0 * index as f64 + 1.0) / DIRECTIONS as f64;
        let (sin, cos) = (turn * index as f64).sin_cos();
        let width = (1.0 - up * up).sqrt();
        Point::new(width * cos, width * sin, up)
    })
}

/// Returns points around the space that somebody can get to from some places.
fn reach(starts: Vec<Point>, obstacles: &Obstacles) -> Vec<Point> {
    let mut turns = Vec::new();
    let mut found = Vec::new();
    for start in thinned(&starts, MOST_STARTS) {
        let (ends, hits) = leave(start, obstacles);
        let step = hits.len().div_ceil(TURNS).max(1);
        let hits = hits.into_iter().step_by(step);
        turns.extend(hits.map(|hit| start + (hit - start) * TURN));
        found.extend(ends);
    }
    for start in thinned(&turns, MOST_STARTS) {
        found.extend(leave(start, obstacles).0);
    }
    found.extend(starts);
    found
}

/// Returns the ends of all ways from a place, and those of them that are at an obstacle.
fn leave(start: Point, obstacles: &Obstacles) -> (Vec<Point>, Vec<Point>) {
    let mut ends = Vec::new();
    let mut hits = Vec::new();
    for direction in directions() {
        let way = obstacles.way(start, direction);
        let end = start + direction * way.unwrap_or(FAR);
        ends.push(end);
        if way.is_some() {
            hits.push(end);
        }
    }
    (ends, hits)
}
