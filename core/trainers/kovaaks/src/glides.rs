//! Keeps a player moving who only glides along walls and whom explosions push on
//! (docs/porting-followup.md, C-070).

use crate::distances::FRAME;
use crate::model::Scenario;
use crate::model::map::{Effect, Launch, Map, Spawn, Zone};
use crate::model::profiles::{Bot, Character, Movement, Range};
use crate::model::space::{Point, Rotation};
use crate::obstacles::{Obstacles, Outline};
use crate::walking::{self, Body, Walls, dot, moved};

/// Reason for a bot that does not push the player on any more.
const STEADY: &str = "its explosions keep the player gliding, which zones along the way do instead, always at \
                      the mean speed, so it does not shoot";

/// Reason for a player who starts elsewhere.
const LOWER: &str = "the player starts to glide at once, not after falling down a slope";

/// Speed in centimetres per second with which the played glide starts.
const FIRST: f64 = 900.0;

/// Time in seconds after which the glide does not depend on its start any more.
const SETTLED: f64 = 10.0;

/// Longest time in seconds that is played.
const LONGEST: f64 = 60.0;

/// Shortest time in seconds of a round.
const SHORTEST: f64 = 1.0;

/// Distance in centimetres from its start at which a round is over.
const CLOSE: f64 = 15.0;

/// Least cosine of the angle between two directions that count as the same.
const SAME: f64 = 0.99;

/// Distance in centimetres between the player and a wall that still counts as gliding along it.
const TOUCH: f64 = 3.0;

/// Way in centimetres from one zone to the next.
const SPACING: f64 = 100.0;

/// Size in centimetres of a zone along the way, across it and upwards.
const ZONE: Point = Point::new(20.0, 130.0, 80.0);

/// Distance in centimetres that a zone keeps from other parts of the way.
const APART: f64 = 170.0;

/// Way in centimetres along the round within which parts belong together.
const TOGETHER: f64 = 400.0;

/// Angle in radians by which a zone turns the player to the wall.
const OUTWARD: f64 = 0.14;

/// Distance in centimetres of the player from the wall at the start.
const START: f64 = 50.0;

/// Height in centimetres of the player's feet above the floor at the start.
const DROP: f64 = 100.0;

/// Step in centimetres to measure a slope, and least difference that counts.
const STEP: f64 = 1.0;

/// A bot that shoots at the player and pushes with explosions.
struct Pusher {
    /// Where it is, at the height of the middle of the player.
    place: Point,
    /// Time between its shots.
    interval: f64,
    /// Speed of its projectiles.
    speed: f64,
    /// How far its explosions reach.
    reach: f64,
    /// Speed that each of them gives to the player.
    push: f64,
}

/// A projectile on its way.
struct Shot<'a> {
    /// Who shot it.
    from: &'a Pusher,
    /// Its direction.
    way: Point,
    /// How far it has flown.
    far: f64,
    /// How far it can fly.
    wall: f64,
}

/// Where the player is at some time.
#[derive(Debug, Clone, Copy)]
struct Moment {
    /// The place of its middle, seen from above.
    place: [f64; 2],
    /// Its speed.
    speed: [f64; 2],
    /// The direction away from the wall along which it glides, if there is one.
    wall: Option<[f64; 2]>,
}

/// Everything that decides how the player glides.
struct Rink {
    /// The outlines of what stops the player.
    walls: Vec<Outline>,
    /// What stops shots.
    screens: Obstacles,
    /// The bots that push the player.
    pushers: Vec<Pusher>,
    /// Height of the floor.
    floor: f64,
    /// Radius of the player.
    radius: f64,
}

/// Lets zones keep a player moving who can only glide, instead of the explosions of bots that stand
/// still.
pub(super) fn apply(scenario: &mut Scenario) {
    let Some((map, player)) = scenario.geometry.as_mut().zip(scenario.player.as_mut()) else {
        return;
    };
    let character = &player.value.character;
    let kinds = &mut scenario.bots.value.kinds;
    let bots = kinds
        .iter()
        .filter_map(|kind| Some((kind.name.as_str(), &kind.profile.as_ref()?.value)));
    let bots: Vec<_> = bots.filter(|(_, bot)| pushes(bot)).collect();
    if !glides(&character.movement) || bots.is_empty() || !lay(&mut map.value, character, &bots) {
        return;
    }
    player.caveats.push(LOWER);
    let bots = kinds.iter_mut().filter_map(|kind| kind.profile.as_mut());
    for bot in bots.filter(|bot| pushes(&bot.value)) {
        if let Some(gun) = bot.value.gun.take() {
            *bot = bot.clone().with(&gun).caveat(STEADY);
        }
    }
}

/// Tells whether a character keeps its speed on the ground and cannot change it.
fn glides(movement: &Movement) -> bool {
    let brakes = [movement.friction, movement.braking_deceleration];
    let own = [movement.acceleration, movement.jump_speed];
    let is_free = brakes.iter().chain(&own).all(|value| *value == 0.0);
    is_free && movement.speed > 0.0 && movement.gravity > 0.0
}

/// Tells whether a bot stands still and pushes the player with explosions.
fn pushes(bot: &Bot) -> bool {
    bot.patterns.is_empty() && pusher(bot, Point::default()).is_some()
}

/// Returns how a bot at a place pushes the player with explosions, if it does.
fn pusher(bot: &Bot, place: Point) -> Option<Pusher> {
    let weapon = &bot.gun.as_ref()?.value.weapon;
    let bullet = weapon.projectile.filter(|it| it.explosion_radius > 0.0)?;
    let push = weapon.knockback?.level.mean();
    (push > 0.0 && bullet.speed > 0.0 && weapon.shot_interval > 0.0).then_some(Pusher {
        place,
        interval: weapon.shot_interval,
        speed: bullet.speed,
        reach: bullet.explosion_radius,
        push,
    })
}

/// Adds zones along the way that the player glides round and round, and lets the player start above one
/// of them. Tells whether there is such a way.
fn lay(map: &mut Map, player: &Character, bots: &[(&str, &Bot)]) -> bool {
    let Some(spawn) = map.player_spawns.first().copied() else {
        return false;
    };
    let Some((rink, way)) = Rink::find(map, player, bots, spawn.position) else {
        return false;
    };
    let from = [spawn.position.x, spawn.position.y];
    let Some(round) = rink.round(from, way) else {
        return false;
    };
    let gates = gates(&round);
    let near = |moment: &&Moment| gap(moment.place, from);
    let at_walls = gates.iter().filter(|moment| moment.wall.is_some());
    let Some(first) = at_walls.min_by(|one, other| near(one).total_cmp(&near(other))) else {
        return false;
    };
    let speed = mean_speed(&round);
    map.zones
        .extend(gates.iter().map(|gate| rink.zone(gate, speed)));
    let [x, y] = first.place_from_wall(START - rink.radius);
    let height = rink.floor + DROP + player.hitbox.height / 2.0;
    map.player_spawns = vec![Spawn {
        position: Point::new(x, y, height),
        ..spawn
    }];
    true
}

/// Returns the distance between two places.
fn gap(one: [f64; 2], other: [f64; 2]) -> f64 {
    (one[0] - other[0]).hypot(one[1] - other[1])
}

/// Returns the mean speed in a round.
fn mean_speed(round: &[Moment]) -> f64 {
    let speeds = round.iter().map(|it| it.speed[0].hypot(it.speed[1]));
    speeds.sum::<f64>() / round.len() as f64
}

/// Returns moments of a round that are spread evenly, without those near other parts of it.
fn gates(round: &[Moment]) -> Vec<Moment> {
    let mut far = 0.0;
    let ways = round
        .windows(2)
        .map(|pair| gap(pair[0].place, pair[1].place));
    let ways = std::iter::once(0.0).chain(ways);
    let along: Vec<_> = ways
        .map(|way| {
            far += way;
            far
        })
        .collect();
    let count = (far / SPACING).floor().max(1.0);
    let places = (0..count as usize).map(|index| far * index as f64 / count);
    let found = places.map(|place| along.partition_point(|it| *it < place));
    let is_alone = |index: &usize| {
        let others = round.iter().zip(&along);
        others.into_iter().all(|(other, place)| {
            let between = (place - along[*index]).abs();
            between.min(far - between) < TOGETHER || gap(other.place, round[*index].place) > APART
        })
    };
    found.filter(is_alone).map(|index| round[index]).collect()
}

/// Returns the level way downhill on what is below a point, if it slopes.
fn downhill(obstacles: &Obstacles, from: Point) -> Option<[f64; 2]> {
    let depth = |step: Point| obstacles.way(from + step, Point::new(0.0, 0.0, -1.0));
    let here = depth(Point::default())?;
    let ahead = depth(Point::new(STEP, 0.0, 0.0))? - here;
    let right = depth(Point::new(0.0, STEP, 0.0))? - here;
    let length = ahead.hypot(right);
    (length > STEP / 100.0).then(|| [ahead / length, right / length])
}

impl Moment {
    /// Returns the place this much farther away from the wall, if there is one.
    fn place_from_wall(&self, far: f64) -> [f64; 2] {
        let away = self.wall.unwrap_or_default();
        moved(self.place, away, far)
    }
}

impl Shot<'_> {
    /// Moves it for a frame, and returns the speed that the player at a place gets, or nothing if it flies
    /// on. A hit pushes along the shot, and an explosion at a wall away from there.
    fn fly(&mut self, player: Point, radius: f64) -> Option<[f64; 2]> {
        let before = self.far;
        self.far += self.from.speed * FRAME;
        let way = player - self.from.place;
        let along = way.dot(self.way);
        let hits = way.cross(self.way).length() < radius && (before..=self.far).contains(&along);
        let off = way - self.way * self.wall;
        let push = if hits {
            self.way
        } else if self.far < self.wall {
            return None;
        } else if off.length() < self.from.reach {
            off.unit()
        } else {
            Point::default()
        };
        Some([push.x * self.from.push, push.y * self.from.push])
    }
}

impl Rink {
    /// Collects what decides how the player glides, with the way in which the slope below the player
    /// leads.
    fn find(
        map: &Map,
        player: &Character,
        bots: &[(&str, &Bot)],
        spawn: Point,
    ) -> Option<(Self, [f64; 2])> {
        let down = Point::new(0.0, 0.0, -1.0);
        let solids = || map.solids.iter();
        let bodies = Obstacles::new(solids().filter(|it| it.surface.stops_characters()));
        let place = map.areas(bots.first()?.0).first()?.position;
        let inside = Point::new(spawn.x, spawn.y, place.z);
        let floor = place.z - bodies.way(inside, down)?;
        let middle = floor + player.hitbox.height / 2.0;
        let places = bots.iter().flat_map(|(name, bot)| {
            let areas = map.areas(name).iter();
            areas.filter_map(|area| {
                pusher(bot, Point::new(area.position.x, area.position.y, middle))
            })
        });
        let rink = Self {
            walls: bodies.outlines([middle - STEP, middle + STEP], middle),
            screens: Obstacles::new(solids().filter(|it| it.surface.stops_shots())),
            pushers: places.collect(),
            floor,
            radius: player.hitbox.radius,
        };
        Some((rink, downhill(&bodies, spawn)?))
    }

    /// Returns one round of the way that the player glides at last, or nothing if there is none.
    fn round(&self, from: [f64; 2], way: [f64; 2]) -> Option<Vec<Moment>> {
        let moments = self.play(from, way);
        let settled = (SETTLED / FRAME) as usize;
        let start = settled
            + moments
                .get(settled..)?
                .iter()
                .position(|it| it.wall.is_some())?;
        let least = start + (SHORTEST / FRAME) as usize;
        let first = moments[start];
        let is_back = |moment: &Moment| {
            let speeds = [first.speed, moment.speed].map(|it| it[0].hypot(it[1]));
            let turned = dot(first.speed, moment.speed) / (speeds[0] * speeds[1]);
            gap(first.place, moment.place) < CLOSE && turned > SAME
        };
        let length = moments.get(least..)?.iter().position(is_back)?;
        Some(moments[start..least + length].to_vec())
    }

    /// Plays how the player glides from a place in a direction.
    fn play(&self, from: [f64; 2], way: [f64; 2]) -> Vec<Moment> {
        let mut body = Body::new(from);
        body.speed = way.map(|part| part * FIRST);
        let mut shots = Vec::new();
        let frames = 0..(LONGEST / FRAME) as usize;
        let moments = frames.map(|frame| {
            let player = Point::new(body.place[0], body.place[1], self.floor);
            shots.extend(self.shoot(frame, player));
            shots.retain_mut(|shot: &mut Shot| {
                let level = Point::new(player.x, player.y, shot.from.place.z);
                let push = shot.fly(level, self.radius);
                body.speed = moved(body.speed, push.unwrap_or_default(), 1.0);
                push.is_none()
            });
            body.slide(Walls {
                near: &self.walls,
                radius: self.radius,
                reach: 0.0,
            });
            Moment {
                place: body.place,
                speed: body.speed,
                wall: self.wall(body.place),
            }
        });
        moments.collect()
    }

    /// Returns the direction away from the wall at which the player is, if there is one.
    fn wall(&self, place: [f64; 2]) -> Option<[f64; 2]> {
        let walls = self.walls.iter();
        let walls = walls.map(|outline| walking::distance(outline, place));
        let nearest = walls.min_by(|one, other| one.0.total_cmp(&other.0));
        let nearest = nearest.filter(|(far, _)| *far < self.radius + TOUCH);
        nearest.map(|(_, away)| away)
    }

    /// Returns the shots of a frame, which each bot shoots that sees the player.
    fn shoot(&self, frame: usize, player: Point) -> impl Iterator<Item = Shot<'_>> {
        self.pushers.iter().filter_map(move |from| {
            let every = (from.interval / FRAME).round().max(1.0) as usize;
            let way = Point::new(player.x, player.y, from.place.z) - from.place;
            let wall = self.screens.way(from.place, way.unit())?;
            let is_shot = frame.is_multiple_of(every) && wall > way.length();
            is_shot.then(|| Shot {
                from,
                way: way.unit(),
                far: 0.0,
                wall,
            })
        })
    }

    /// Builds the zone at a moment, which sends the player on along the wall.
    fn zone(&self, moment: &Moment, speed: f64) -> Zone {
        let along = Point::new(moment.speed[0], moment.speed[1], 0.0).unit();
        let away = moment.wall.unwrap_or_default();
        let to_wall = Point::new(-away[0], -away[1], 0.0);
        let width = if moment.wall.is_some() {
            ZONE.y / 2.0 - self.radius
        } else {
            0.0
        };
        let [x, y] = moment.place_from_wall(width);
        let up = Point::new(0.0, 0.0, 1.0);
        Zone {
            position: Point::new(x, y, self.floor + ZONE.z / 2.0),
            rotation: Rotation::from_axes([along, up.cross(along), up]),
            size: ZONE,
            effect: Effect::Launch(Launch {
                way: (along * OUTWARD.cos() + to_wall * OUTWARD.sin()).unit(),
                speed: Range::new(speed, speed),
            }),
        }
    }
}

/// Tests for players who only glide.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::solid::{Shape, Solid, Surface};

    /// Returns a rink around a bot at 0 whose wall has some equal sides at a distance of 500.
    fn rink(sides: usize) -> Rink {
        let side = |index: usize| {
            let angle = index as f64 / sides as f64 * std::f64::consts::TAU;
            let out = [angle.cos(), angle.sin()];
            let right = [-out[1], out[0]];
            let back = out.map(|part| -part);
            let left = right.map(|part| -part);
            vec![(out, 520.0), (back, -500.0), (right, 90.0), (left, 90.0)]
        };
        let screen = Solid {
            shape: Shape::Tube(0.9),
            position: Point::default(),
            rotation: Rotation::default(),
            size: Point::new(1120.0, 1120.0, 200.0),
            surface: Surface::Wall,
        };
        Rink {
            walls: (0..sides).map(side).collect(),
            screens: Obstacles::new([&screen]),
            pushers: vec![Pusher {
                place: Point::default(),
                interval: 0.2,
                speed: 2000.0,
                reach: 512.0,
                push: 45.0,
            }],
            floor: -48.0,
            radius: 16.0,
        }
    }

    /// The pushes make up for what the bends of the wall take away, so the speed stays about the same,
    /// and zones all around lead along the wall.
    #[test]
    fn explosions_keep_the_player_gliding() {
        let rink = rink(24);
        let round = rink
            .round([0.0, 450.0], [1.0, 0.0])
            .expect("the player goes round");
        let speed = mean_speed(&round);
        assert!((700.0..1100.0).contains(&speed), "{speed}");
        let gates = gates(&round);
        assert!((25..40).contains(&gates.len()), "{}", gates.len());
        for gate in &gates {
            let Effect::Launch(launch) = rink.zone(gate, speed).effect else {
                panic!("a zone gives a speed");
            };
            let out = Point::new(gate.place[0], gate.place[1], 0.0).unit();
            assert!(launch.way.dot(out) > 0.0, "{gate:?}");
            assert!(launch.way.cross(out).z > 0.9, "{gate:?}");
        }
    }

    /// Without explosions, nothing keeps the player going.
    #[test]
    fn bends_slow_the_player_down() {
        let mut rink = rink(24);
        rink.pushers.clear();
        let last = rink.play([0.0, 450.0], [1.0, 0.0]).pop().expect("it moves");
        assert!(last.speed[0].hypot(last.speed[1]) < 200.0, "{last:?}");
    }

    /// Only a character without any friction, acceleration and jump glides.
    #[test]
    fn only_free_characters_glide() {
        let free = Movement {
            speed: 1000.0,
            gravity: 1.0,
            friction: 0.0,
            acceleration: 0.0,
            braking_deceleration: 0.0,
            jump_speed: 0.0,
            ..Movement::default()
        };
        assert!(glides(&free));
        assert!(!glides(&Movement {
            friction: 4.0,
            ..free.clone()
        }));
        assert!(!glides(&Movement {
            acceleration: 1.0,
            ..free
        }));
    }
}
