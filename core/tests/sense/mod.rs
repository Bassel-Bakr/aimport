//! Checks that a scenario makes sense as a game reads it, without any conversion. Authors try
//! their scenarios, so in most of them the player can stand, see and aim.

use crate::starts::{Start, TOUCH};
use contracts::scenario::Scenario;
use contracts::scenario::map::{Map, Spawn};
use contracts::scenario::profiles::{Bot, Character, Shape};
use geometry::maths::Maths;
use geometry::solid::{Solid, Surface};
use geometry::space::{Face, Point, hull};
use physics::obstacles::Obstacles;

/// Most places of a bot that are looked at, because it can have thousands.
const PLACES: usize = 50;

/// How high above the ground the feet of a falling body are at most, as a share of its height. If
/// the author puts the point on the floor, they are there or half of the height above it.
const LOW: f64 = 0.6;

/// Largest angle in degrees to a side at which the player sees something, which is half of a
/// normal field of view.
const HALF_VIEW: f64 = 51.5;

/// Speed towards a side of a body that only differs from 0 because numbers are rounded.
const ROUNDING: f64 = 1e-9;

/// What should make sense, in the order of [`check`].
pub const NAMES: [&str; 5] = [
    "a falling player starts near the ground",
    "falling bots start near the ground",
    "nobody appears in a block",
    "the player sees a target ahead",
    "no round body is wider than high",
];

/// The characters of a scenario in its map.
struct Scene<'a> {
    /// The map.
    map: &'a Map,
    /// Everything that stops characters.
    obstacles: Obstacles,
    /// The player.
    player: &'a Character,
    /// Where the player appears first.
    spawn: &'a Spawn,
    /// The bots, with some of the places where each one can appear.
    bots: Vec<(&'a Bot, Vec<Point>)>,
}

/// Tells for everything in [`NAMES`] whether it is true, if a scenario has it.
pub fn check(scenario: &Scenario) -> Option<[Option<bool>; NAMES.len()]> {
    let scene = Scene::new(scenario)?;
    Some([
        scene.player_is_low(),
        scene.bots_are_low(),
        Some(scene.has_room()),
        scene.sees_target(),
        scene.is_upright(),
    ])
}

/// Tells whether all are true, if there are any.
fn all(found: impl IntoIterator<Item = bool>) -> Option<bool> {
    found.into_iter().reduce(|one, other| one && other)
}

impl<'a> Scene<'a> {
    /// Finds the characters, if the player has a place.
    fn new(scenario: &'a Scenario) -> Option<Self> {
        let map = &scenario.geometry.as_ref()?.value;
        let bots = scenario.bots.value.kinds.iter().filter_map(|kind| {
            let areas = map.areas(&kind.name);
            let some = areas.iter().step_by(areas.len().div_ceil(PLACES).max(1));
            let places = some.map(|area| area.position).collect();
            Some((&kind.profile.as_ref()?.value, places))
        });
        Some(Self {
            map,
            obstacles: Obstacles::of(map),
            player: &scenario.player.as_ref()?.value.character,
            spawn: map.player_spawns.first()?,
            bots: bots.collect(),
        })
    }

    /// Tells whether a body starts free and near the ground.
    fn is_low(&self, place: Point, body: &Character) -> bool {
        let start = Start::new(place, body, &self.obstacles);
        let highest = LOW * body.hitbox.height;
        !start.is_in_block && start.fall.is_some_and(|fall| fall <= highest)
    }

    /// Tells whether the player starts near the ground, unless the player floats.
    fn player_is_low(&self) -> Option<bool> {
        let falls = !self.player.movement.floats();
        falls.then(|| self.is_low(self.spawn.position, self.player))
    }

    /// Tells whether all bots that fall start near the ground at half of their places or more.
    fn bots_are_low(&self) -> Option<bool> {
        let falling = self.bots.iter();
        let falling = falling.filter(|(bot, _)| !bot.character.movement.floats());
        all(falling.map(|(bot, places)| {
            let low = places.iter();
            let low = low.filter(|place| self.is_low(**place, &bot.character));
            2 * low.count() >= places.len()
        }))
    }

    /// Tells whether neither the upright axis of a body nor one of its four sides is in a block.
    fn is_free(&self, place: Point, body: &Character) -> bool {
        let radius = body.hitbox.radius;
        let is_in_block = |step: Point| {
            let side = place + step * radius;
            let column = self.obstacles.column(side.x, side.y);
            let mut column = column.iter();
            column.any(|solid| solid.min < place.z - TOUCH && solid.max > place.z + TOUCH)
        };
        let ahead = Point::new(1.0, 0.0, 0.0);
        let right = Point::new(0.0, 1.0, 0.0);
        let sides = [ahead, ahead * -1.0, right, right * -1.0];
        let start = Start::new(place, body, &self.obstacles);
        !start.is_in_block && !sides.into_iter().any(is_in_block)
    }

    /// Tells whether the player and the bots are free at all places.
    fn has_room(&self) -> bool {
        let mut bots = self.bots.iter();
        let has_room = |(bot, places): &(&Bot, Vec<Point>)| {
            let mut places = places.iter();
            places.all(|place| self.is_free(*place, &bot.character))
        };
        self.is_free(self.spawn.position, self.player) && bots.all(has_room)
    }

    /// Tells whether a place of any target is in the field of view with no wall before it.
    fn sees_target(&self) -> Option<bool> {
        let eyes = self.spawn.position + Point::new(0.0, 0.0, self.player.eye_height);
        let walls = self.map.solids.iter();
        let walls = walls.filter(|solid| solid.surface == Surface::Wall);
        let walls: Vec<_> = walls.flat_map(Solid::bodies).map(|it| hull(&it)).collect();
        let targets = self.bots.iter().filter(|(bot, _)| !bot.is_helper);
        let places: Vec<_> = targets.flat_map(|(_, places)| places).collect();
        let mut seen = places.iter().filter(|place| {
            let is_before = |wall: &Vec<Face>| is_between(wall, eyes, ***place);
            self.is_ahead(***place - eyes) && !walls.iter().any(is_before)
        });
        (!places.is_empty()).then(|| seen.next().is_some())
    }

    /// Tells whether a step from the eyes is within the width of the field of view.
    fn is_ahead(&self, step: Point) -> bool {
        let level = |step: Point| Point::new(step.x, step.y, 0.0).unit();
        let ahead = self.spawn.rotation.apply(Point::new(1.0, 0.0, 0.0));
        level(ahead).dot(level(step)) >= HALF_VIEW.to_radians().cosine()
    }

    /// Tells whether all round bodies are at least as high as wide, as the engine of both games
    /// needs them. A ball has no height of its own.
    fn is_upright(&self) -> Option<bool> {
        let bots = self.bots.iter().map(|(bot, _)| &bot.character);
        let bodies = bots.chain([self.player]).map(|body| &body.hitbox);
        let round = bodies.filter(|body| body.shape == Shape::Cylinder);
        all(round.map(|body| body.height >= 2.0 * body.radius - TOUCH))
    }
}

/// Tells whether a convex body with these sides is between two points.
fn is_between(sides: &[Face], from: Point, to: Point) -> bool {
    let step = to - from;
    let (mut enter, mut leave) = (0.0_f64, 1.0_f64);
    for side in sides {
        let left = side.distance - side.normal.dot(from);
        let speed = side.normal.dot(step);
        if speed > ROUNDING {
            leave = leave.min(left / speed);
        } else if speed < -ROUNDING {
            enter = enter.max(left / speed);
        } else if left < 0.0 {
            return false;
        }
    }
    !sides.is_empty() && enter < leave
}
