//! Keeps a player moving who only glides along walls and whom explosions push on
//! (docs/porting-followup.md, C-070).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use contracts::scenario::Scenario;
use contracts::scenario::map::{Effect, Launch, Map, Spawn, Zone};
use contracts::scenario::profiles::{Bot, Character, Movement, Range};
use geometry::maths::Maths;
use geometry::space::{Point, Rotation};
use physics::PHYSICS;

use physics::obstacles::{Obstacles, Outline};
use physics::walking;
use physics::walking::{Body, Walls, dot, moved};

/// Reason for a bot that does not push the player on any more.
const STEADY: &str = "its explosions keep the player gliding, which zones along the way do instead, always at \
                      the mean speed, so it does not shoot";

/// Reason for a player who starts elsewhere.
const LOWER: &str = "the player starts to glide at once, not after falling down a slope";

/// Size in centimetres of a zone along the way, across it and upwards.
const ZONE: Point = Point::new(20.0, 130.0, 80.0);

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
pub(crate) fn apply(scenario: &mut Scenario) {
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
    let own = [movement.acceleration, movement.jump_speed.max];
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
    let [x, y] = first.place_from_wall(KOVAAKS.flight_glides.start - rink.radius);
    let height = rink.floor + KOVAAKS.flight_glides.drop + player.hitbox.height / 2.0;
    map.player_spawns = vec![Spawn {
        position: Point::new(x, y, height),
        ..spawn
    }];
    true
}

/// Returns the distance between two places.
fn gap(one: [f64; 2], other: [f64; 2]) -> f64 {
    (one[0] - other[0]).hypotenuse(one[1] - other[1])
}

/// Returns the mean speed in a round.
fn mean_speed(round: &[Moment]) -> f64 {
    let speeds = round.iter().map(|it| it.speed[0].hypotenuse(it.speed[1]));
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
    let count = (far / KOVAAKS.flight_glides.spacing).floor().max(1.0);
    let places = (0..count as usize).map(|index| far * index as f64 / count);
    let found = places.map(|place| along.partition_point(|it| *it < place));
    let is_alone = |index: &usize| {
        let others = round.iter().zip(&along);
        others.into_iter().all(|(other, place)| {
            let between = (place - along[*index]).abs();
            between.min(far - between) < KOVAAKS.flight_glides.together
                || gap(other.place, round[*index].place) > KOVAAKS.flight_glides.apart
        })
    };
    found.filter(is_alone).map(|index| round[index]).collect()
}

/// Returns how far it is from a point down to something.
fn depth_below(obstacles: &Obstacles, from: Point) -> Option<f64> {
    let far = PHYSICS.pushing.far;
    obstacles
        .line(from, Point::new(0.0, 0.0, -far))
        .map(|(part, _)| part * far)
}

/// Returns the level way downhill on what is below a point, if it slopes.
fn downhill(obstacles: &Obstacles, from: Point) -> Option<[f64; 2]> {
    let depth = |step: Point| depth_below(obstacles, from + step);
    let here = depth(Point::default())?;
    let ahead = depth(Point::new(KOVAAKS.flight_glides.step, 0.0, 0.0))? - here;
    let right = depth(Point::new(0.0, KOVAAKS.flight_glides.step, 0.0))? - here;
    let length = ahead.hypotenuse(right);
    (length > KOVAAKS.flight_glides.step / 100.0).then(|| [ahead / length, right / length])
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
        self.far += self.from.speed * PHYSICS.clock.frame;
        let way = player - self.from.place;
        let along = way.dot(self.way);
        let hits = way.cross(self.way).length() < radius && (before..=self.far).contains(&along);
        let off = way - self.way * self.wall;
        let push = if hits {
            self.way
        } else if self.far < self.wall {
            return None;
        } else if off.length() < self.from.reach {
            Point::new(off.x, off.y, 0.0).unit()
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
        let solids = || map.solids.iter();
        let bodies = Obstacles::new(solids().filter(|it| it.surface.stops_characters()));
        let place = map.areas(bots.first()?.0).first()?.position;
        let inside = Point::new(spawn.x, spawn.y, place.z);
        let floor = place.z - depth_below(&bodies, inside)?;
        let middle = floor + player.hitbox.height / 2.0;
        let places = bots.iter().flat_map(|(name, bot)| {
            let areas = map.areas(name).iter();
            areas.filter_map(|area| {
                pusher(bot, Point::new(area.position.x, area.position.y, middle))
            })
        });
        let rink = Self {
            walls: bodies.outlines(
                [
                    middle - KOVAAKS.flight_glides.step,
                    middle + KOVAAKS.flight_glides.step,
                ],
                middle,
            ),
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
        let settled = (KOVAAKS.flight_glides.settled / PHYSICS.clock.frame) as usize;
        let start = settled
            + moments
                .get(settled..)?
                .iter()
                .position(|it| it.wall.is_some())?;
        let least = start + (KOVAAKS.flight_glides.shortest / PHYSICS.clock.frame) as usize;
        let first = moments[start];
        let is_back = |moment: &Moment| {
            let speeds = [first.speed, moment.speed].map(|it| it[0].hypotenuse(it[1]));
            let turned = dot(first.speed, moment.speed) / (speeds[0] * speeds[1]);
            gap(first.place, moment.place) < KOVAAKS.flight_glides.close
                && turned > KOVAAKS.flight_glides.same
        };
        let length = moments.get(least..)?.iter().position(is_back)?;
        Some(moments[start..least + length].to_vec())
    }

    /// Plays how the player glides from a place in a direction.
    fn play(&self, from: [f64; 2], way: [f64; 2]) -> Vec<Moment> {
        let mut body = Body::new(from);
        body.speed = way.map(|part| part * KOVAAKS.flight_glides.first);
        let mut shots = Vec::new();
        let frames = 0..(KOVAAKS.flight_glides.longest / PHYSICS.clock.frame) as usize;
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
                others: &[],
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
        let nearest = nearest.filter(|(far, _)| *far < self.radius + KOVAAKS.flight_glides.touch);
        nearest.map(|(_, away)| away)
    }

    /// Returns the shots of a frame, which each bot shoots that sees the player.
    fn shoot(&self, frame: usize, player: Point) -> impl Iterator<Item = Shot<'_>> {
        self.pushers.iter().filter_map(move |from| {
            let every = (from.interval / PHYSICS.clock.frame).round().max(1.0) as usize;
            let way = Point::new(player.x, player.y, from.place.z) - from.place;
            let far = PHYSICS.pushing.far;
            let wall = self.screens.line(from.place, way.unit() * far)?.0 * far;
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
            rotation: Rotation::standing(along, up),
            size: ZONE,
            effect: Effect::Launch(Launch {
                way: (along * KOVAAKS.flight_glides.outward.cosine()
                    + to_wall * KOVAAKS.flight_glides.outward.sine())
                .unit(),
                speed: Range::new(speed, speed),
            }),
        }
    }
}
