//! How bots push another one that is near them.
//!
//! A bot that moves only follows the one that it pushes, until something stops it. So it is always at the
//! place nearest to it that it can get to. One that does not move stays where it appears.

use crate::model::BotKind;
use crate::model::map::{Area, Map};
use crate::model::profiles::{Bot, Push};
use crate::model::space::Point;
use crate::obstacles::Obstacles;

/// How far behind its place a bot looks for walls, so that it also finds one that it touches, and how far
/// from the player another bot has to appear.
const BEHIND: f64 = 1.0;

/// How far a bot can get that nothing stops.
const FAR: f64 = 100_000.0;

/// A bot that pushes others, or its share if it has several places.
#[derive(Debug, Clone)]
struct Pusher {
    /// The corners of the box in which it can be.
    corners: [Point; 2],
    /// Its pushes.
    push: Push,
    /// Its part of the pushes if there are more places than bots.
    share: f64,
}

impl Pusher {
    /// Returns a bot that appears at a place and pushes others from there.
    fn new(bot: &Bot, push: Push, start: Point, share: f64, obstacles: &Obstacles) -> Self {
        let movement = &bot.character.movement;
        let follows = movement.speed > 0.0;
        let reaches = [follows, follows, follows && movement.flight.is_some()];
        let free = |way: [f64; 3]| {
            let way = Point::from(way);
            let found = obstacles.way(start - way * BEHIND, way);
            found.map_or(FAR, |free| (free - BEHIND).max(0.0))
        };
        let end = |sign: f64| {
            Point::from([0, 1, 2].map(|axis| {
                let way = [0, 1, 2].map(|other| if other == axis { sign } else { 0.0 });
                let far = if reaches[axis] { free(way) } else { 0.0 };
                start.axes()[axis] + sign * far
            }))
        };
        Self {
            corners: [end(-1.0), end(1.0)],
            push,
            share,
        }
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
            Obstacles::screens(&map)
        };
        Self { all, screens }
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
            let way = away.length();
            if way - radius > pusher.push.reach || !self.sees(from, away, way) {
                return sum;
            }
            let aside = pusher.push.aside.mean() / away.x.hypot(away.y).max(f64::EPSILON);
            sum + Point::new(away.x * aside, away.y * aside, pusher.push.up) * pusher.share
        })
    }

    /// Tells whether nothing is in the way from a place.
    fn sees(&self, from: Point, away: Point, way: f64) -> bool {
        let ahead = away.unit();
        let blocked = self.screens.way(from - ahead * BEHIND, ahead);
        blocked.is_none_or(|blocked| blocked >= way + BEHIND)
    }
}

/// Returns the bots of a kind that push others. Each place has at most one of them, and none appears where
/// the player already is.
fn pushers(kind: &BotKind, map: &Map, obstacles: &Obstacles) -> Vec<Pusher> {
    let Some(bot) = kind.profile.as_ref().map(|bot| &bot.value) else {
        return Vec::new();
    };
    let is_free = |area: &&Area| {
        let mut spawns = map.player_spawns.iter();
        spawns.all(|spawn| (spawn.position - area.position).length() > BEHIND)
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
        pushes.map(|push| Pusher::new(bot, *push, area.position, share, obstacles))
    });
    pushers.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::heights::pushed::samples::sphere;
    use crate::model::Sourced;
    use crate::model::map::{Spawn, SpawnGroup};
    use crate::model::profiles::Range;
    use crate::model::solid::{Shape, Solid, Surface};
    use crate::model::space::Rotation;

    /// Returns how one or more bots push another one at a place. They appear at some places behind a wall
    /// that is 100 cm thick and 1000 cm to the right, and the player stands at one of them.
    fn push(
        surface: Surface,
        [speed, count]: [f64; 2],
        places: &[f64],
        target: [f64; 2],
    ) -> [f64; 3] {
        let areas = places.iter().map(|x| Area {
            position: Point::new(*x, 1100.0, 0.0),
            ..Area::default()
        });
        let map = Map {
            solids: vec![Solid {
                shape: Shape::Box,
                position: Point::new(0.0, 1050.0, 0.0),
                rotation: Rotation::default(),
                size: Point::new(10_000.0, 100.0, 10_000.0),
                surface,
            }],
            player_spawns: vec![Spawn {
                position: Point::new(5000.0, 1100.0, 0.0),
                ..Spawn::default()
            }],
            spawn_groups: vec![SpawnGroup {
                path: None,
                bots: vec!["Pusher".to_owned()],
                areas: areas.collect(),
            }],
            ..Map::default()
        };
        let mut bot = sphere();
        bot.character.movement.speed = speed;
        bot.pushes = vec![Push {
            up: 50.0,
            aside: Range::new(100.0, 300.0),
            reach: 500.0,
        }];
        let kinds = [BotKind {
            name: "Pusher".to_owned(),
            weight: count,
            profile: Some(Sourced::unsourced(bot)),
        }];
        let pushers = Pushers::of("Target", &kinds, &map, &Obstacles::of(&map));
        assert!(!pushers.is_empty() && pushers.push_aside());
        let [x, y] = target;
        let found = pushers.push(Point::new(x, y, 0.0), 20.0, true).axes();
        let lift = pushers.push(Point::new(x, y, 0.0), 20.0, false);
        assert_eq!(lift.z, found[2], "up and down is always the same");
        found.map(f64::round)
    }

    /// A bot that moves stays right opposite its target, so it pushes it straight away from the wall. One
    /// that does not move pushes it away from its own place.
    #[test]
    fn pushers_follow_their_target_along_walls() {
        let clip = Surface::CharacterClip;
        assert_eq!(
            push(clip, [1000.0, 1.0], &[0.0], [300.0, 800.0]),
            [0.0, -200.0, 50.0]
        );
        assert_eq!(
            push(clip, [0.0, 1.0], &[0.0], [300.0, 800.0]),
            [141.0, -141.0, 50.0]
        );
    }

    /// A push ends at its reach from the surface of the target, and at what shots do not pass.
    #[test]
    fn pushes_have_an_end() {
        let clip = Surface::CharacterClip;
        let moving = [1000.0, 1.0];
        assert_eq!(push(clip, moving, &[0.0], [0.0, 590.0])[1], -200.0);
        assert_eq!(push(clip, moving, &[0.0], [0.0, 570.0])[1], 0.0);
        assert_eq!(push(Surface::Wall, moving, &[0.0], [0.0, 800.0]), [0.0; 3]);
    }

    /// Each place has one bot at most, and none appears where the player is.
    #[test]
    fn pushers_share_their_places() {
        let clip = Surface::CharacterClip;
        let target = [0.0, 800.0];
        for (count, places, expected) in [
            (1.0, &[0.0, 0.0][..], -200.0),
            (4.0, &[0.0, 0.0], -400.0),
            (1.0, &[0.0, 5000.0], -200.0),
        ] {
            let found = push(clip, [1000.0, count], places, target);
            assert_eq!(found[1], expected, "{count} {places:?}");
        }
    }
}
