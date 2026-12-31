//! Decides where the player of a new map appears.
//!
//! A character appears with its middle where its spawn point is, and falls from there if something pulls it down, even if it
//! cannot walk. The player is always 170 cm high.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::bodies::is_still;
use crate::common::hole::{Hole, body, box_solid};
use crate::common::room::Room;
use contracts::scenario::map::{Effect, Map, Spawn};
use contracts::scenario::profiles::{Player, Range};
use geometry::maths::Maths;
use geometry::solid::{Solid, Surface};
use geometry::space::Point;
use physics::PHYSICS;
use physics::obstacles::{Capsule, Obstacles};
use physics::walking::{Body, Walls};
use simulation::zones::Fate;

/// Why a player starts at another place, seen from above.
const ASIDE_OF_WALLS: &str = "the player starts beside a wall that the smaller body was in, because every player is 52 cm wide";

/// Reason for a pit below the player.
const PIT: &str = "every player is 170 cm high, so this one stands in a pit in the floor, with the eyes as high as in the source";

/// Size of the invisible block below a player.
const GROUND_BLOCK: Point = Point::new(100.0, 100.0, 20.0);

/// Where the player starts, and what the map needs for it.
#[derive(Debug)]
pub(crate) struct Start {
    /// Where the player appears.
    pub spawn: Spawn,
    /// An invisible block to stand on.
    pub ground: Option<Solid>,
    /// The space that invisible blocks have to leave free.
    pub hole: Option<Hole>,
    /// What the zones of the map do to the player.
    pub fate: Option<Fate>,
    /// How far the middle of the body is above that in the source.
    pub rise: f64,
    /// The map with a pit in which the player stands, if they do.
    pub pit: Option<Map>,
    /// Whether they could stand in one.
    pub can_dig: bool,
}

impl Start {
    /// Returns how low and how high the middle of the body gets, if zones throw the player along walls that stay.
    pub fn guided_way(&self) -> Option<[f64; 2]> {
        self.hole.as_ref()?.guided?;
        let way = self.fate.as_ref()?.way?;
        Some(way.map(|end| end.z + self.rise))
    }
}

/// A place for the player.
#[derive(Debug, Clone)]
struct Place {
    /// Where the player appears.
    spawn: Spawn,
    /// How far up or down that is from where the source has the player.
    step: f64,
    /// Top of what is below.
    ground: Option<f64>,
    /// Whether the body is in nothing solid.
    has_room: bool,
    /// The hole in what is invisible without which that is not true.
    hole: Option<Hole>,
    /// What the zones of the map do to the player.
    fate: Option<Fate>,
    /// Whether one of them does something before the player lands.
    is_caught: bool,
    /// How far the middle of the body is above that in the source.
    rise: f64,
}

impl Place {
    /// Finds the place at a spawn point. Only the eyes or the feet can be where
    /// the source has them. These are the feet of a player who walks and falls. The
    /// eyes of any other are where they come to rest in the source, or where they start if a zone
    /// catches the player. Then the new body needs room above the ground at its lowest point, too. One
    /// who starts deep in something falls out of it.
    fn new(spawn: &Spawn, player: Option<&Player>, map: &Map, obstacles: &Obstacles) -> Self {
        let Point { x, y, z } = spawn.position;
        let character = player.map(|player| &player.character);
        let floats = character.is_some_and(|character| character.movement.floats());
        let half = match character {
            _ if floats => 0.0,
            Some(character) => character.hitbox.height / 2.0,
            None => AIMBEAST.common_bodies.half_player,
        };
        let lift = character.map_or(0.0, |character| character.hitbox.lift());
        let room = Room::find(&obstacles.column(x, y), z + lift, half + lift);
        let ground = room.map_or_else(
            || fallen(Point::new(x, y, z + lift), obstacles),
            |room| room.ground,
        );
        let fate = character.and_then(|it| Fate::of_player(it, spawn, map, obstacles));
        let catch = fate.as_ref().filter(|fate| !floats && is_caught(fate, map));
        let is_caught = catch.is_some();
        let feet = ground.map_or(z - half, |ground| ground.max(z - half));
        let rest = ground.filter(|_| !floats && !is_caught);
        let rest = rest.map_or(z, |ground| ground + half);
        let watcher = player.filter(|player| floats || is_still(player));
        let rise = watcher.map_or(AIMBEAST.common_bodies.half_player - half, |player| {
            player.character.eye_height - AIMBEAST.common_bodies.eye_height
        });
        let wanted = if watcher.is_some() {
            rest + rise
        } else {
            feet + AIMBEAST.common_bodies.half_player
        };
        let lowest = catch.zip(ground).map_or(wanted, |(fate, ground)| {
            wanted.max(ground + AIMBEAST.common_bodies.half_player + fate.drop)
        });
        let (height, has_room) = room.map_or((lowest, false), |room| {
            room.fit(lowest, AIMBEAST.common_bodies.half_player)
        });
        Self {
            rise: rise + height - wanted,
            is_caught,
            fate,
            spawn: Spawn {
                position: Point::new(x, y, height),
                ..*spawn
            },
            step: height - wanted,
            ground,
            has_room,
            hole: None,
        }
    }

    /// Returns the place where the eyes are as high as in the source, if only invisible blocks are
    /// in the way there. These have to get a hole, and what is left of them is the ground.
    fn with_hole(&self, map: &Map, obstacles: &Obstacles) -> Option<Self> {
        let Point { x, y, z } = self.spawn.position;
        let wanted = z - self.step;
        let walls = map.solids.iter();
        let walls = walls.filter(|solid| solid.surface == Surface::Wall);
        let room = Room::find(
            &Obstacles::new(walls).column(x, y),
            wanted,
            AIMBEAST.common_bodies.half_player,
        )?;
        let bottom = wanted - AIMBEAST.common_bodies.half_player - AIMBEAST.common_room.gap;
        let column = obstacles.column(x, y);
        let below = column.iter().rfind(|solid| solid.min < bottom);
        let spawn = Spawn {
            position: Point::new(x, y, wanted),
            ..self.spawn
        };
        (room.fit(wanted, AIMBEAST.common_bodies.half_player) == (wanted, true)).then(|| Self {
            spawn,
            step: 0.0,
            ground: below.map(|solid| solid.max.min(bottom)),
            has_room: true,
            hole: Some(Hole {
                space: body(spawn.position),
                guided: None,
            }),
            rise: self.rise - self.step,
            ..self.clone()
        })
    }

    /// Returns the place in a pit in which the eyes are as high as in the source, if they are too high without that, and the map with the pit. There is none if the player of the source has no room
    /// where they are, because the game puts them elsewhere then.
    fn with_pit(&self, player: &Player, map: &Map, obstacles: &Obstacles) -> Option<(Self, Map)> {
        let down = Point::new(0.0, 0.0, self.step);
        let hitbox = &player.character.hitbox;
        let [_, floats, _] = PHYSICS.ground.heights;
        let own = AIMBEAST.common_bodies.eye_height - player.character.eye_height + floats;
        let middle = self.spawn.position - down + Point::new(0.0, 0.0, own + hitbox.lift());
        let old = Capsule::upright(middle, [hitbox.radius, hitbox.whole() / 2.0]);
        if obstacles.free_step(&old, (&[], &[]), true) != Some(Point::default()) {
            return None;
        }
        let hole = Hole {
            space: body(self.spawn.position - down),
            guided: None,
        };
        let dug = (self.step > 0.0).then(|| hole.dig(map)).flatten()?;
        let place = self.with_hole(&dug, &Obstacles::of(&dug))?;
        Some((place, dug))
    }

    /// Tells whether the player starts elsewhere than at all of some spawn points, seen from above.
    fn is_aside(&self, spawns: &[Spawn]) -> bool {
        spawns.iter().all(|spawn| {
            let step = self.spawn.position - spawn.position;
            step.x.hypotenuse(step.y) > 2.0 * AIMBEAST.common_room.gap
        })
    }

    /// Returns the place of a player whom zones throw about, with a tunnel along the whole way in which the
    /// eyes get as low and as high as in the source. There is none if something visible is in the way.
    fn with_tunnel(&self, player: &Player, map: &Map, obstacles: &Obstacles) -> Option<Self> {
        let fate = self.fate.as_ref()?;
        let [low, high] = fate.way?;
        let rise = self.rise - self.step;
        let half = player.character.hitbox.height / 2.0;
        let guided = Range::new(low.z - half, high.z + half);
        let reach = Point::new(
            AIMBEAST.common_bodies.player_radius + AIMBEAST.spawn_player.aside,
            AIMBEAST.common_bodies.player_radius + AIMBEAST.spawn_player.aside,
            AIMBEAST.common_bodies.half_player + AIMBEAST.common_room.gap,
        );
        let up = Point::new(0.0, 0.0, rise);
        let [from, to] = [low + up - reach, high + up + reach];
        let hole = Hole {
            space: box_solid((from + to) * 0.5, to - from, Surface::CharacterClip),
            guided: Some(guided),
        };
        let start = Point {
            z: low.z + fate.drop + rise,
            ..self.spawn.position
        };
        (!hole.is_closed(map)).then(|| Self {
            spawn: Spawn {
                position: beside(start, guided, obstacles),
                ..self.spawn
            },
            step: 0.0,
            has_room: true,
            hole: Some(hole),
            rise,
            ..self.clone()
        })
    }
}

/// Returns the place nearest to a point where the player's body is beside everything that reaches between
/// some heights.
fn beside(point: Point, heights: Range, obstacles: &Obstacles) -> Point {
    let near = obstacles.outlines(
        [
            heights.min + AIMBEAST.common_room.gap,
            heights.max - AIMBEAST.common_room.gap,
        ],
        point.z,
    );
    let mut body = Body::new([point.x, point.y]);
    body.slide(Walls {
        near: &near,
        others: &[],
        radius: AIMBEAST.common_bodies.player_radius + AIMBEAST.common_room.gap,
        reach: 0.0,
    });
    let [x, y] = body.place;
    Point { x, y, ..point }
}

/// Tells whether a zone moves, throws or kills the player at once.
fn is_caught(fate: &Fate, map: &Map) -> bool {
    let mut effects = fate.touched.keys().map(|index| map.zones[*index].effect);
    effects.any(|effect| match effect {
        Effect::Throw(_) | Effect::Launch(_) | Effect::Pad(_) | Effect::Gate(_) => true,
        Effect::Move(passage) => passage.delay == 0.0,
        Effect::Hurt(harm) => harm.damage.is_infinite() && !harm.spares_player,
    })
}

/// Returns the height of the first thing below a point that is not around it.
fn fallen(from: Point, obstacles: &Obstacles) -> Option<f64> {
    let way = obstacles.way(from, Point::new(0.0, 0.0, -1.0))?;
    Some(from.z - way)
}

/// Tells whether the player has enough room at any spawn point, if there are some.
pub(crate) fn is_free(player: Option<&Player>, map: &Map, obstacles: &Obstacles) -> bool {
    let mut places = map
        .player_spawns
        .iter()
        .map(|spawn| Place::new(spawn, player, map, obstacles));
    map.player_spawns.is_empty() || places.any(|place| place.has_room)
}

/// Finds where the player appears: at the first point with ground below and
/// enough room. One who cannot walk gets a hole in invisible blocks if these move the eyes, and a
/// tunnel if there is no room on the way that zones lead. A player who falls gets an invisible block
/// to stand on if there is no ground, or if it is too low for the eyes of one who cannot walk. If something visible is in the way of the right height, there is a pit, unless nobody
/// wants one.
pub(crate) fn place_player(
    player: Option<&Player>,
    map: &Map,
    obstacles: &Obstacles,
    digs: bool,
    reasons: &mut Vec<&'static str>,
) -> Start {
    let top = obstacles.column(0.0, 0.0).last().map_or(0.0, |top| top.max);
    let default = [Spawn {
        position: Point::new(0.0, 0.0, top + AIMBEAST.common_bodies.half_player),
        ..Spawn::default()
    }];
    let spawns = match map.player_spawns.as_slice() {
        [] => {
            reasons.push("the map has no spawn point for the player, so it gets one");
            &default
        }
        [spawn] => std::slice::from_ref(spawn),
        spawns => {
            reasons.push("only one of the spawn points of the player is used");
            spawns
        }
    };
    let places = spawns
        .iter()
        .map(|spawn| Place::new(spawn, player, map, obstacles));
    let rank = |place: &Place| (!place.has_room, place.ground.is_none());
    let best = places.min_by_key(rank);
    let place = best.unwrap_or_else(|| Place::new(&default[0], player, map, obstacles));
    let is_still = player.is_some_and(is_still);
    let is_moved = !place.has_room || place.step.abs() > 2.0 * AIMBEAST.common_room.gap;
    let better = match player.filter(|_| is_still && is_moved) {
        Some(player) if place.is_caught && !place.has_room => {
            place.with_tunnel(player, map, obstacles)
        }
        Some(_) if !place.is_caught => place.with_hole(map, obstacles),
        _ => None,
    };
    let stays = is_still && is_moved && !place.is_caught && better.is_none();
    let pit = player
        .filter(|_| stays)
        .and_then(|player| place.with_pit(player, map, obstacles));
    let can_dig = pit.is_some();
    let (deeper, pit) = pit.filter(|_| digs).unzip();
    reasons.extend(pit.as_ref().map(|_| PIT));
    let place = deeper.or(better).unwrap_or(place);
    let is_guided = place.hole.as_ref().is_some_and(|it| it.guided.is_some());
    if is_guided && place.is_aside(spawns) {
        reasons.push(ASIDE_OF_WALLS);
    }
    if !place.has_room {
        reasons.push("there is not enough room for the player, who may be stuck");
    }
    let falls = player.is_none_or(|player| player.character.movement.gravity > 0.0);
    let gets_away = falls && !place.has_room;
    if gets_away || place.step.abs() > 2.0 * AIMBEAST.common_room.gap {
        reasons.push("the player's eyes are higher or lower, because every player is 170 cm high");
    }
    let feet = place.spawn.position.z - AIMBEAST.common_bodies.half_player;
    let is_too_high = |ground: f64| is_still && feet - ground > AIMBEAST.spawn_player.highest_fall;
    let needs_block = falls && !place.is_caught && place.ground.is_none_or(is_too_high);
    let mut start = Start {
        spawn: place.spawn,
        ground: None,
        hole: place.hole,
        rise: place.rise,
        fate: place.fate,
        pit,
        can_dig,
    };
    if !needs_block || !place.has_room {
        return start;
    }
    reasons.push("the player would fall, so there is an invisible block to stand on");
    let below = Point::new(
        0.0,
        0.0,
        AIMBEAST.common_bodies.half_player + AIMBEAST.common_room.gap + GROUND_BLOCK.z / 2.0,
    );
    start.ground = Some(box_solid(
        place.spawn.position - below,
        GROUND_BLOCK,
        Surface::CharacterClip,
    ));
    start
}
