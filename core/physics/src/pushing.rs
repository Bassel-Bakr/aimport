//! How bots push another one that is near them.
//!
//! A bot that moves only follows the one that it pushes, until something stops its body. So it is always at the
//! place nearest to it that it can get to. One that does not move stays where it appears.

use crate::PHYSICS;
use crate::obstacles::Obstacles;
use contracts::scenario::BotKind;
use contracts::scenario::map::{Area, Map};
use contracts::scenario::profiles::{Bot, Push};
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};

/// A bot that pushes others, or its share if it has several places.
#[derive(Debug, Clone)]
struct Pusher {
    /// The corners of the box in which its middle can be.
    corners: [Point; 2],
    /// Its pushes.
    push: Push,
    /// Its part of the pushes if there are more places than bots.
    share: f64,
    /// How far its eyes are above its middle.
    eyes: f64,
    /// Where it looks if it never looks at anybody.
    view: Option<Point>,
}

impl Pusher {
    /// Returns a bot that appears at a place and pushes others from there.
    fn new(bot: &Bot, push: Push, area: &Area, share: f64, obstacles: &Obstacles) -> Self {
        let start = area.position;
        let movement = &bot.character.movement;
        let follows = movement.speed > 0.0;
        let reaches = [follows, follows, follows && movement.flight.is_some()];
        let body = &bot.character.hitbox;
        let sizes = [body.radius, body.radius, body.height / 2.0];
        let free = |way: [f64; 3]| {
            let far = PHYSICS.pushing.far;
            let found = obstacles.reach(start, Point::from(way) * far);
            found.map_or(far, |(part, _)| part * far)
        };
        let end = |sign: f64| {
            Point::from([0, 1, 2].map(|axis| {
                let way = [0, 1, 2].map(|other| if other == axis { sign } else { 0.0 });
                let far = if reaches[axis] {
                    (free(way) - sizes[axis]).max(0.0)
                } else {
                    0.0
                };
                start.axes()[axis] + sign * far
            }))
        };
        Self {
            corners: [end(-1.0), end(1.0)],
            push,
            share,
            eyes: bot.character.eye_height,
            view: bot.keeps_view.then(|| level(area.rotation)),
        }
    }

    /// Tells whether its ball touches a body with some radius if its eyes are at a place. One that looks at
    /// others has the ball on the way to them.
    fn touches(&self, eyes: Point, body: Point, radius: f64) -> bool {
        let way = body - eyes;
        let view = self.view.unwrap_or_else(|| way.unit());
        let middle = view * (self.push.reach - self.push.ball);
        (way - middle).length() <= self.push.ball + radius
    }

    /// Returns where it is if the one that it pushes is at a place.
    fn place(&self, target: Point) -> Point {
        let [low, high] = self.corners.map(Point::axes);
        let target = target.axes();
        Point::from([0, 1, 2].map(|axis| target[axis].clamp(low[axis], high[axis])))
    }
}

/// All bots that push another one.
#[derive(Debug, Clone, Default)]
pub struct Pushers {
    /// The bots.
    all: Vec<Pusher>,
    /// What they cannot push through.
    screens: Obstacles,
    /// How far the eyes of the pushed bot are above its middle.
    eyes: f64,
}

impl Pushers {
    /// Finds those that push the bot with this name.
    pub fn of(name: &str, kinds: &[BotKind], map: &Map, obstacles: &Obstacles) -> Self {
        let others = kinds.iter().filter(|kind| kind.name != name);
        let all: Vec<_> = others
            .flat_map(|kind| pushers(kind, map, obstacles))
            .collect();
        let screens = if all.is_empty() {
            Obstacles::default()
        } else {
            Obstacles::walls(map)
        };
        let own = kinds.iter().find(|kind| kind.name == name);
        let own = own.and_then(|kind| kind.profile.as_ref());
        Self {
            all,
            screens,
            eyes: own.map_or(0.0, |bot| bot.value.character.eye_height),
        }
    }

    /// Tells whether there are none.
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// Tells whether any of them pushes it to the side.
    pub fn push_aside(&self) -> bool {
        let mut pushes = self.all.iter().map(|pusher| pusher.push);
        pushes.any(|push| push.aside.mean() != 0.0)
    }

    /// Returns the mean acceleration that they give a bot with some radius at a place, or only how they push
    /// it up and down.
    pub fn push(&self, place: Point, radius: f64, aside: bool) -> Point {
        let pushers = self.all.iter();
        let pushers = pushers.filter(|pusher| aside || pusher.push.up != 0.0);
        pushers.fold(Point::default(), |sum, pusher| {
            let from = pusher.place(place);
            let away = place - from;
            let eyes = [from + up(pusher.eyes), place + up(self.eyes)];
            if !pusher.touches(eyes[0], place, radius) || !self.is_free(eyes) {
                return sum;
            }
            let aside = pusher.push.aside.mean() / away.x.hypotenuse(away.y).max(f64::EPSILON);
            sum + Point::new(away.x * aside, away.y * aside, pusher.push.up) * pusher.share
        })
    }

    /// Tells whether nothing is in the way from one place to another, for a line that asks for triangles (0x1410a4b10).
    fn is_free(&self, [from, to]: [Point; 2]) -> bool {
        !self.screens.stops_look(from, to - from)
    }
}

/// Returns a step up.
fn up(height: f64) -> Point {
    Point::new(0.0, 0.0, height)
}

/// Returns the level direction in which a turn looks.
fn level(rotation: Rotation) -> Point {
    let [ahead, ..] = rotation.axes();
    Point::new(ahead.x, ahead.y, 0.0).unit()
}

/// Returns the bots of a kind that push others. Each place has at most one of them, and none appears where
/// the player already is.
fn pushers(kind: &BotKind, map: &Map, obstacles: &Obstacles) -> Vec<Pusher> {
    let Some(bot) = kind.profile.as_ref().map(|bot| &bot.value) else {
        return Vec::new();
    };
    let is_free = |area: &&Area| {
        let mut spawns = map.player_spawns.iter();
        spawns.all(|spawn| (spawn.position - area.position).length() > PHYSICS.pushing.apart)
    };
    let areas = map.areas(&kind.name);
    let free: Vec<_> = areas.iter().filter(is_free).collect();
    let areas = if free.is_empty() {
        areas.iter().collect()
    } else {
        free
    };
    let share = (kind.weight / areas.len() as f64).min(1.0);
    let pushers = areas.iter().flat_map(|area| {
        let pushes = bot.pushes.iter();
        pushes.map(|push| Pusher::new(bot, *push, area, share, obstacles))
    });
    pushers.collect()
}

#[cfg(test)]
mod tests;
