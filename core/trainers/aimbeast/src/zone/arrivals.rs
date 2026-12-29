//! Room for the player where teleporters lead, because every player has the same body (docs/porting-followup.md, C-041).

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::hole::{Hole, box_solid};
use crate::common::room::Room;
use crate::zone::users::Visitor;
use contracts::scenario::map::{Effect, Map, Passage};
use geometry::solid::{Solid, Surface};
use geometry::space::{Point, bounds};
use physics::obstacles::{Capsule, Obstacles};

/// Reason for teleporters with something visible where they lead.
const CLOSED: &str = "some teleporters do nothing, because every player is 52 cm wide and 170 cm high, which does not fit where they lead";

/// Reason for teleporters whose ways out get more room.
const WIDENED: &str = "every player is 52 cm wide, so there is more room between invisible walls where some teleporters lead";

/// A place at which the player comes out of a teleporter, and what the new body needs there.
#[derive(Debug)]
pub(crate) struct Arrival {
    /// The number of the zone that leads there.
    pub zone: usize,
    /// Where the middle of the body gets.
    pub place: Point,
    /// The space that invisible blocks have to leave free.
    pub hole: Hole,
    /// Invisible walls that hold the player as others did before.
    pub walls: Vec<Solid>,
}

/// Returns those at which the new body has no room among the obstacles of the new map. The first map is that of the source, and the second one has all that the new one shows.
pub(crate) fn arrivals(
    [source, new]: [&Map; 2],
    visitor: &Visitor,
    obstacles: &Obstacles,
    reasons: &mut Vec<&'static str>,
) -> Vec<Arrival> {
    let old = Obstacles::of(source);
    let zones = new.zones.iter().enumerate();
    let mut all = Vec::new();
    for (zone, it) in zones {
        let is_used = visitor.walks || visitor.fate.touched.contains_key(&zone);
        let Effect::Move(passage) = it.effect else {
            continue;
        };
        if !is_used || passage.delay > AIMBEAST.zone_write.short {
            continue;
        }
        let end = End::new(&passage, visitor);
        if end.is_free(obstacles) || !end.was_free(&old) {
            continue;
        }
        let arrival = end.arrive(zone, &old, new);
        reasons.push(if arrival.is_some() { WIDENED } else { CLOSED });
        all.extend(arrival);
    }
    all
}

/// The end of a passage.
struct End {
    /// The middle of the old body there.
    old: Capsule,
    /// The middle of the new one.
    new: Capsule,
}

impl End {
    /// Returns that of a passage for a player.
    fn new(passage: &Passage, visitor: &Visitor) -> Self {
        let body = &visitor.character.hitbox;
        let up = Point::new(0.0, 0.0, passage.rise * body.height);
        let bodies = &AIMBEAST.common_bodies;
        Self {
            old: Capsule::upright(passage.place + up, [body.radius, body.height / 2.0]),
            new: Capsule::upright(
                passage.place + up + Point::new(0.0, 0.0, visitor.rise),
                [bodies.player_radius, bodies.half_player],
            ),
        }
    }

    /// Tells whether the engine finds room for the new body.
    fn is_free(&self, obstacles: &Obstacles) -> bool {
        obstacles.free_step(&self.new, (&[], &[]), false).is_some()
    }

    /// Tells whether it did so for the old one.
    fn was_free(&self, obstacles: &Obstacles) -> bool {
        obstacles.free_step(&self.old, (&[], &[]), false).is_some()
    }

    /// Returns how far the old body could go to a side, but no farther than the new one is wide.
    fn way(&self, obstacles: &Obstacles, side: Point) -> f64 {
        let way = obstacles.way(self.old.middle, side);
        let way = way.map_or(f64::INFINITY, |way| (way - self.old.radius).max(0.0));
        way.min(self.new.radius)
    }

    /// Returns what the new body needs, or nothing if something that everybody sees is in the way.
    fn arrive(&self, zone: usize, old: &Obstacles, new: &Map) -> Option<Arrival> {
        let Point { x, y, z } = self.old.middle;
        let walls = new.solids.iter();
        let walls = walls.filter(|solid| solid.surface == Surface::Wall);
        let half = self.new.half;
        let wanted = z - self.old.half + half;
        let room = Room::find(&Obstacles::new(walls).column(x, y), wanted, half)?;
        let (height, fits) = room.fit(wanted, half);
        let sides = [
            Point::new(-1.0, 0.0, 0.0),
            Point::new(1.0, 0.0, 0.0),
            Point::new(0.0, -1.0, 0.0),
            Point::new(0.0, 1.0, 0.0),
        ];
        let ways = sides.map(|side| self.way(old, side));
        let gap = AIMBEAST.common_room.gap;
        let [left, right, back, ahead] = ways.map(|way| way + self.new.radius + gap);
        let bottom = height - half - gap;
        let mut space = [
            Point::new(x - left, y - back, bottom),
            Point::new(x + right, y + ahead, height + half + gap),
        ];
        space[1].z = top(new, space);
        let hole = Hole {
            space: filled(space),
            guided: None,
        };
        let held = |(side, way): (Point, f64)| {
            (way < self.new.radius).then(|| filled(beside(space, side)))
        };
        (fits && !hole.is_closed(new)).then(|| Arrival {
            zone,
            place: Point::new(x, y, height),
            hole,
            walls: sides.into_iter().zip(ways).filter_map(held).collect(),
        })
    }
}

/// Returns how high the invisible blocks go that are in a space between two corners or above it without a gap.
fn top(map: &Map, [low, high]: [Point; 2]) -> f64 {
    let clips = map.solids.iter();
    let clips = clips.filter(|it| matches!(it.surface, Surface::CharacterClip | Surface::Glass));
    let boxes = clips.map(|it| bounds(&it.bodies().concat()));
    let near = boxes.filter(|(from, to)| {
        let is_over = from.x < high.x && to.x > low.x && from.y < high.y && to.y > low.y;
        is_over && from.z < high.z && to.z > low.z
    });
    near.fold(high.z, |top, (_, to)| top.max(to.z))
}

/// Returns the corners of a wall on one side of a space.
fn beside([low, high]: [Point; 2], side: Point) -> [Point; 2] {
    let thick = AIMBEAST.zone_arrivals.wall;
    let around = Point::new(thick, thick, 0.0);
    let [mut from, mut to] = [low - around, high + around];
    match (side.x, side.y) {
        (x, _) if x < 0.0 => to.x = low.x,
        (x, _) if x > 0.0 => from.x = high.x,
        (_, y) if y < 0.0 => to.y = low.y,
        _ => from.y = high.y,
    }
    [from, to]
}

/// Fills the space between two corners.
fn filled([low, high]: [Point; 2]) -> Solid {
    box_solid((low + high) * 0.5, high - low, Surface::CharacterClip)
}
