//! Decides what becomes of solids that everybody sees but that stop nothing. Aimbeast has none, so
//! each one becomes a wall or is left out.
//!
//! One that nobody can get to becomes a wall, because that changes nothing. One that somebody can
//! get to becomes a wall too, because a hole in the room is worse, unless shots at the bots would
//! hit it. Straight ways with one turn show where somebody can get to, so a room behind more
//! corners can be missed.

use super::spawns::{EYE_HEIGHT, place_bots, place_player};
use crate::games::aimbeast::characters;
use crate::model::BotKind;
use crate::model::map::{Map, Spawn};
use crate::model::profiles::Player;
use crate::model::solid::Surface;
use crate::model::space::Point;
use crate::obstacles::Obstacles;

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
pub(super) struct Changes {
    /// How many are walls that somebody can get to.
    pub reached: usize,
    /// How many are left out, because they would stop shots.
    pub left_out: usize,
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

/// Returns the map without solids that stop nothing: they are walls now, or gone.
pub(super) fn settle(map: &Map, player: Option<&Player>, kinds: &[&BotKind]) -> (Map, Changes) {
    let mut map = map.clone();
    let mut changes = Changes::default();
    if map
        .solids
        .iter()
        .all(|solid| solid.surface != Surface::Scenery)
    {
        return (map, changes);
    }
    let scene = Scene::new(&map, player, kinds);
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
    fn new(map: &Map, player: Option<&Player>, kinds: &[&BotKind]) -> Self {
        let obstacles = Obstacles::of(&map);
        let start = place_player(player, map, &obstacles, &mut Vec::new()).spawn;
        let eyes = start.position + Point::new(0.0, 0.0, EYE_HEIGHT);
        let [mut movers, others] = bots(map, kinds, &obstacles, start);
        let spawns = [&movers[..], &others[..]].concat();
        let walks = !player.is_some_and(characters::is_still);
        if walks {
            movers.push(start.position);
        }
        let mut places = vec![start.position, eyes];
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
fn bots(map: &Map, kinds: &[&BotKind], obstacles: &Obstacles, player: Spawn) -> [Vec<Point>; 2] {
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

/// Tests for solids that stop nothing.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::aimbeast::map::box_solid;
    use crate::games::aimbeast::map::spawns::tests::{character, kind};
    use crate::model::map::{Area, SpawnGroup};
    use crate::model::solid::Solid;

    /// Builds a plate that stands across the way forward.
    fn plate([x, y, z]: [f64; 3], surface: Surface) -> Solid {
        let size = Point::new(20.0, 200.0, 200.0);
        box_solid(Point::new(x, y, z), size, surface)
    }

    /// Builds an invisible room between -1000 and 1000 with the player at one end and a bot at the
    /// other.
    fn room() -> Map {
        let walls = [0, 1, 2].into_iter().flat_map(|axis| {
            [-1050.0, 1050.0].map(|far| {
                let (mut place, mut size) = ([0.0; 3], [2100.0; 3]);
                (place[axis], size[axis]) = (far, 100.0);
                box_solid(place.into(), size.into(), Surface::CharacterClip)
            })
        });
        let place = |x| Point::new(x, 0.0, 0.0);
        Map {
            solids: walls.collect(),
            player_spawns: vec![Spawn {
                position: place(-800.0),
                ..Spawn::default()
            }],
            spawn_groups: vec![SpawnGroup {
                path: None,
                bots: vec!["Bot".to_owned()],
                areas: vec![Area {
                    position: place(800.0),
                    ..Area::default()
                }],
            }],
            zones: Vec::new(),
        }
    }

    /// Settles a map whose last solid stops nothing. The player and the bot float with these
    /// speeds. It returns whether there is a wall now, and the changes.
    fn settle_last(map: &Map, [player, bot]: [f64; 2]) -> (bool, [usize; 2]) {
        let mut shooter = character(170.0, 0.0);
        shooter.movement.speed = player;
        let player = Player {
            character: shooter,
            weapons: Vec::new(),
            clear_view: None,
        };
        let mut kind = kind("Bot", 0.0);
        let target = kind.profile.as_mut().expect("the bot is known");
        target.value.character.movement.speed = bot;
        let (new, changes) = settle(map, Some(&player), &[&kind]);
        let is_wall = new.solids.len() == map.solids.len();
        if is_wall {
            let last = new.solids.last().expect("the map has solids");
            assert_eq!(last.surface, Surface::Wall);
        }
        (is_wall, [changes.reached, changes.left_out])
    }

    /// A plate that nobody can get to becomes a wall without a word. In reach, it does the same
    /// with one, or is left out if it is in front of the bot or around somebody.
    #[test]
    fn plates_become_walls_or_go() {
        for (place, speeds, expected) in [
            ([1200.0, 0.0, 0.0], [300.0, 300.0], (true, [0, 0])),
            ([0.0, 0.0, 1200.0], [300.0, 300.0], (true, [0, 0])),
            ([0.0, 700.0, 0.0], [0.0, 0.0], (true, [0, 0])),
            ([0.0, 700.0, 0.0], [0.0, 300.0], (true, [1, 0])),
            ([0.0, 700.0, 0.0], [300.0, 0.0], (false, [0, 1])),
            ([0.0, 0.0, 0.0], [0.0, 300.0], (false, [0, 1])),
            ([0.0, 0.0, 0.0], [0.0, 0.0], (false, [0, 1])),
            ([805.0, 0.0, 0.0], [0.0, 0.0], (false, [0, 1])),
            ([-805.0, 0.0, 0.0], [0.0, 0.0], (false, [0, 1])),
        ] {
            let mut map = room();
            map.solids.push(plate(place, Surface::Scenery));
            assert_eq!(settle_last(&map, speeds), expected, "{place:?} {speeds:?}");
        }
    }

    /// Shots at a bot behind a wall do not count. If that is the only bot and it moves, the player
    /// may aim anywhere.
    #[test]
    fn hidden_bots_come_into_sight() {
        let mut map = room();
        map.solids.push(plate([-600.0, 0.0, 0.0], Surface::Wall));
        map.solids.push(plate([0.0, 700.0, 0.0], Surface::Scenery));
        assert_eq!(settle_last(&map, [0.0, 300.0]), (false, [0, 1]));
        let mut other = map.spawn_groups[0].areas[0];
        other.position = Point::new(0.0, -900.0, 0.0);
        map.spawn_groups[0].areas.push(other);
        assert_eq!(settle_last(&map, [0.0, 300.0]), (true, [1, 0]));
    }
}
