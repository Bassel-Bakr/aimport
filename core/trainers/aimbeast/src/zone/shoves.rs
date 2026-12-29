//! Moves a player whom bots of the source push around, although nobody can push a player in Aimbeast (docs/porting-followup.md, C-041).
//!
//! In a room with a bot at each wall that hits the player back, each wall gets a launch pad that throws about as fast and with as much chance. If bots only give small pushes to a player whom a zone throws up again and again, its launch pads throw a bit to the side.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::zone::things::{PAD, Pad};
use contracts::report::Report;
use contracts::scenario::map::{Effect, Map};
use contracts::scenario::profiles::{Bend, Player, Range, Shove};
use contracts::scenario::{BotKind, Scenario};
use geometry::space::{Point, Rotation};
use physics::heights::dice::Dice;
use physics::obstacles::Obstacles;

/// Reason for bots that hit the player back into a room.
const BACK: &str = "no bot can push a player in Aimbeast, so launch pads at the walls throw them back as fast, and to the side by chance";

/// Reason for bots that push a player who jumps.
const SHAKEN: &str = "no bot can push a player in Aimbeast, so the launch pads throw them a bit to the side by chance";

/// A scenario whose player launch pads move instead of bots.
#[derive(Debug)]
pub(crate) struct Shoves {
    /// The scenario without these bots.
    pub scenario: Scenario,
    /// The launch pads at the walls of a room, and where the player begins in it.
    pub pads: Vec<Pad>,
    /// Highest speed to each side by which launch pads of the source throw the player besides their own.
    pub spread: f64,
}

/// A bot that pushes, with its place and how many there are.
type Shover = (Shove, Point, f64);

/// A side of a room at which a bot hits the player back.
#[derive(Debug, Clone, Copy)]
struct Side {
    /// The axis on which it is.
    axis: usize,
    /// Whether it is on the side of larger numbers.
    is_far: bool,
    /// What the bot does.
    shove: Shove,
    /// How far from the middle of the room the eyes of the player are when the bot hits.
    reach: f64,
    /// How far from there the bot is.
    place: f64,
}

/// The mean speed back into the room, how much it differs, and the highest speed to each side.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Bounce {
    /// The mean speed away from the wall.
    speed: f64,
    /// How far it is from that at most.
    range: f64,
    /// The highest speed along the wall in both directions.
    spread: f64,
}

/// Returns the scenario without the bots that push the player, if launch pads can do that.
pub(crate) fn lay(scenario: &Scenario, report: &mut Report) -> Option<Shoves> {
    let player = &scenario.player.as_ref()?.value;
    let map = &scenario.geometry.as_ref()?.value;
    let kinds = &scenario.bots.value.kinds;
    let shovers = kinds.iter().filter(|kind| is_shover(kind));
    let shovers = shovers.map(|kind| {
        let shove = kind.profile.as_ref()?.value.shove?;
        let area = map.areas(&kind.name).first()?;
        Some((shove, area.position, kind.weight))
    });
    let shovers: Vec<Shover> = shovers.collect::<Option<_>>()?;
    if shovers.is_empty() || kinds.iter().all(is_shover) {
        return None;
    }
    let pads = house(&shovers, player, map).unwrap_or_default();
    let spread = shaken(&shovers, player, map).unwrap_or_default();
    let reason = if !pads.is_empty() {
        BACK
    } else if spread > 0.0 {
        SHAKEN
    } else {
        return None;
    };
    for bot in kinds.iter().filter(|kind| is_shover(kind)) {
        if let Some(bot) = &bot.profile {
            report.add_value(bot, Some("launch pads".to_owned()), &[reason]);
        }
    }
    let mut new = scenario.clone();
    let bots = &mut new.bots.value;
    let left: f64 = shovers.iter().map(|(_, _, count)| count).sum();
    bots.kinds.retain(|kind| !is_shover(kind));
    bots.count = (bots.count - left.round() as i32).max(1);
    Some(Shoves {
        scenario: new,
        pads,
        spread,
    })
}

/// Tells whether a bot pushes the player and is nothing to shoot at, because it gives no points or is too thin to be hit.
fn is_shover(kind: &BotKind) -> bool {
    let bot = kind.profile.as_ref().map(|bot| &bot.value);
    bot.is_some_and(|bot| {
        let is_thin = bot.character.hitbox.radius < AIMBEAST.zone_shoves.thin;
        bot.shove.is_some() && (!bot.scores || is_thin)
    })
}

/// Returns the launch pads of a room with a bot at each of its six sides, if nothing but them moves the player.
fn house(shovers: &[Shover], player: &Player, map: &Map) -> Option<Vec<Pad>> {
    let movement = &player.character.movement;
    let drag = movement.drag?;
    let is_adrift = movement.gravity == 0.0 && movement.acceleration == 0.0;
    if !is_adrift || movement.flight.is_some() || shovers.len() != 6 {
        return None;
    }
    let places = shovers.iter().map(|(_, place, _)| place.axes());
    let ends = places.fold([[f64::INFINITY, f64::NEG_INFINITY]; 3], |ends, place| {
        std::array::from_fn(|axis| {
            [
                ends[axis][0].min(place[axis]),
                ends[axis][1].max(place[axis]),
            ]
        })
    });
    let middle = Point::from(ends.map(|[low, high]| f64::midpoint(low, high)));
    let sides: Vec<_> = shovers
        .iter()
        .map(|it| side(it, middle))
        .collect::<Option<_>>()?;
    let bounces = bounces(&sides, drag.speed)?;
    let start = map.player_spawns.first()?.position;
    let eyes = start + Point::new(0.0, 0.0, player.character.eye_height);
    let obstacles = Obstacles::of(map);
    let pad = |(side, bounce): (&Side, &Bounce), [place, size]: [Point; 2]| Pad {
        block: PAD.fill(place, Rotation::default(), size),
        speed: side.inward() * bounce.speed,
        range: bounce.range,
        spreads: [bounce.spread; 2],
        is_straight: false,
    };
    if !player.course.is_empty() {
        return Some(along(&player.course, middle, &sides, &obstacles));
    }
    let all = || sides.iter().zip(&bounces);
    let way = |side: &Side| side.reach + side.inward().dot(eyes - middle);
    let nearest = all().min_by(|one, other| way(one.0).total_cmp(&way(other.0)))?;
    let thin = AIMBEAST.zone_shoves.thinnest;
    let body = eyes - Point::new(0.0, 0.0, AIMBEAST.common_bodies.eye_height);
    let first = pad(nearest, [body, Point::new(thin, thin, thin)]);
    let walls = all().map(|it| pad(it, it.0.room(middle, &sides, &obstacles)));
    Some(walls.chain([first]).collect())
}

/// Returns the launch pads along a run of the source: one at each bend, which throws the player straight to the next one as fast as there, and smaller ones all over the walls behind these for a player who gets off that way. Each of them throws like the bend that is nearest.
fn along(course: &[Bend], middle: Point, sides: &[Side], obstacles: &Obstacles) -> Vec<Pad> {
    let numbers = &AIMBEAST.zone_shoves;
    let bodies = &AIMBEAST.common_bodies;
    let up = Point::new(0.0, 0.0, bodies.eye_height);
    let room = |side: &Side| side.farthest(middle, obstacles) - numbers.before;
    let mut ends = [[0.0; 2]; 3];
    for side in sides {
        ends[side.axis][usize::from(side.is_far)] = room(side);
    }
    let within = |place: Point| {
        let way = (place - middle).axes();
        let way: [f64; 3] =
            std::array::from_fn(|axis| way[axis].clamp(-ends[axis][0], ends[axis][1]));
        middle + Point::from(way)
    };
    let places: Vec<_> = course.iter().map(|bend| within(bend.place)).collect();
    let speeds = course.iter().enumerate().map(|(index, bend)| {
        let next = places.get(index + 1).map(|next| *next - places[index]);
        next.map_or(bend.speed, |way| way.unit() * bend.speed.length())
    });
    let speeds: Vec<_> = speeds.collect();
    let pad = |place: Point, size: Point, speed: Point| Pad {
        block: PAD.fill(place, Rotation::default(), size),
        speed,
        range: 0.0,
        spreads: [0.0; 2],
        is_straight: false,
    };
    let thin = Point::new(numbers.thinnest, numbers.thinnest, numbers.thinnest);
    let mut pads = vec![pad(places[0] - up, thin, speeds[0])];
    let mut turns = Vec::new();
    for index in 1..places.len() {
        let change = speeds[index] - speeds[index - 1];
        let side = sides.iter().max_by(|one, other| {
            let [one, other] = [one, other].map(|side| side.inward().dot(change));
            one.total_cmp(&other)
        });
        let Some(side) = side else { continue };
        let (place, size) = side.touched(places[index] - up);
        pads.push(pad(place, size, speeds[index]));
        turns.push((side.axis, side.is_far, places[index], speeds[index]));
    }
    for side in sides {
        for (eyes, place, size) in side.cells(middle, sides, obstacles) {
            let own = turns
                .iter()
                .filter(|(axis, is_far, ..)| *axis == side.axis && *is_far == side.is_far);
            let nearest = own.min_by(|one, other| {
                let [one, other] = [one, other].map(|turn| (turn.2 - eyes).length());
                one.total_cmp(&other)
            });
            let speed =
                nearest.map_or_else(|| side.inward() * speeds[0].length(), |(.., speed)| *speed);
            pads.push(pad(place, size, speed));
        }
    }
    pads
}

/// Returns the side of a room at which a bot is, if it is clearly on one.
fn side((shove, place, _): &Shover, middle: Point) -> Option<Side> {
    let way = (*place - middle).axes();
    let axis = (0..3).max_by(|one, other| way[*one].abs().total_cmp(&way[*other].abs()))?;
    let others = (0..3).filter(|other| *other != axis);
    let aside = others.map(|other| way[other].abs()).fold(0.0, f64::max);
    let place = way[axis].abs();
    (2.0 * aside < place && place > shove.reach).then_some(Side {
        axis,
        is_far: way[axis] > 0.0,
        shove: *shove,
        reach: place - shove.reach,
        place,
    })
}

impl Side {
    /// Returns the direction back into the room.
    fn inward(&self) -> Point {
        let mut axes = [0.0; 3];
        axes[self.axis] = if self.is_far { -1.0 } else { 1.0 };
        Point::from(axes)
    }

    /// Returns the middle and the size of a launch pad that the new body touches when its eyes are where the bot hit those of the source.
    fn room(&self, middle: Point, sides: &[Self], obstacles: &Obstacles) -> [Point; 2] {
        let bodies = &AIMBEAST.common_bodies;
        let body = match (self.axis, self.is_far) {
            (2, true) => bodies.half_player - bodies.eye_height,
            (2, false) => bodies.half_player + bodies.eye_height,
            _ => bodies.player_radius,
        };
        let wall = self.wall(middle, obstacles).unwrap_or(self.place);
        let inner = (self.reach + body).min(wall - AIMBEAST.zone_shoves.thinnest);
        let outer = self.place.max(wall);
        let mut size: [f64; 3] = std::array::from_fn(|axis| {
            let sides = sides.iter().filter(|side| side.axis == axis);
            2.0 * sides.map(|side| side.place).fold(0.0, f64::max)
        });
        size[self.axis] = outer - inner;
        let place = middle - self.inward() * f64::midpoint(inner, outer);
        [place, Point::from(size)]
    }

    /// Returns how far the surface of the new body on this side is from its eyes.
    fn surface(&self) -> f64 {
        let bodies = &AIMBEAST.common_bodies;
        match (self.axis, self.is_far) {
            (2, true) => bodies.half_player - bodies.eye_height,
            (2, false) => bodies.half_player + bodies.eye_height,
            _ => bodies.player_radius,
        }
    }

    /// Returns how far from the middle of the room the eyes of the new body can get before it touches the wall.
    fn farthest(&self, middle: Point, obstacles: &Obstacles) -> f64 {
        let wall = obstacles.way(middle, self.inward() * -1.0);
        wall.unwrap_or(self.place).min(self.place) - self.surface()
    }

    /// Returns the middle and the size of a launch pad that touches this side of a body whose middle is at a place, and that it also touches if it comes a bit beside that.
    fn touched(&self, body: Point) -> (Point, Point) {
        let numbers = &AIMBEAST.zone_shoves;
        let bodies = &AIMBEAST.common_bodies;
        let half = if self.axis == 2 {
            bodies.half_player
        } else {
            bodies.player_radius
        };
        let mut size: [f64; 3] = std::array::from_fn(|axis| {
            if axis == 2 {
                numbers.thinnest
            } else {
                2.0 * numbers.beside
            }
        });
        size[self.axis] = numbers.thickness;
        let out = self.inward() * -(half + numbers.thickness / 2.0);
        (body + out, Point::from(size))
    }

    /// Returns the cells of this wall, behind all other launch pads: where the eyes are of whoever touches the middle of one, and its middle and size.
    fn cells(
        &self,
        middle: Point,
        sides: &[Self],
        obstacles: &Obstacles,
    ) -> Vec<(Point, Point, Point)> {
        let numbers = &AIMBEAST.zone_shoves;
        let count = numbers.cells;
        let reach = |axis: usize| {
            let sides = sides.iter().filter(|side| side.axis == axis);
            sides.map(|side| side.place).fold(0.0, f64::max)
        };
        let [first, second] = [0, 1, 2]
            .into_iter()
            .filter(|axis| *axis != self.axis)
            .collect::<Vec<_>>()[..]
        else {
            return Vec::new();
        };
        let eyes = self.farthest(middle, obstacles) - numbers.behind;
        let depth = eyes + self.surface() + numbers.thickness / 2.0;
        let cells = (0..count).flat_map(|row| (0..count).map(move |column| [row, column]));
        let cells = cells.map(|cell| {
            let mut aside = [0.0; 3];
            let mut size = [numbers.thickness; 3];
            for (axis, number) in [first, second].into_iter().zip(cell) {
                let step = 2.0 * reach(axis) / count as f64;
                aside[axis] = (number as f64 + 0.5) * step - reach(axis);
                size[axis] = step;
            }
            let aside = middle + Point::from(aside);
            let out = self.inward() * -1.0;
            (aside + out * eyes, aside + out * depth, Point::from(size))
        });
        cells.collect()
    }

    /// Returns how far the floor or the ceiling is from the middle of the room, if this side is one of these.
    fn wall(&self, middle: Point, obstacles: &Obstacles) -> Option<f64> {
        let column = (self.axis == 2).then(|| obstacles.column(middle.x, middle.y))?;
        let ways = column.iter().map(|solid| {
            if self.is_far {
                solid.min - middle.z
            } else {
                middle.z - solid.max
            }
        });
        ways.filter(|way| *way > 0.0).reduce(f64::min)
    }

    /// Returns a push of the bot. It follows the player along its wall, so it pushes straight away from that, or in any direction from below and above.
    fn push(&self, dice: &mut Dice) -> Point {
        let aside = dice.between([self.shove.aside.min, self.shove.aside.max]);
        let up = dice.between([self.shove.up.min, self.shove.up.max]);
        let level = if self.axis == 2 {
            let turn = Rotation::from_degrees(0.0, 0.0, dice.between([0.0, 360.0]));
            turn.apply(Point::new(1.0, 0.0, 0.0))
        } else {
            self.inward()
        };
        level * aside + Point::new(0.0, 0.0, up)
    }
}

/// Lets a point fly through the room for long, and returns how it leaves each side. Each bot adds its push to the speed, and the drag of the source cuts that to its highest one at once.
fn bounces(sides: &[Side], fastest: f64) -> Option<Vec<Bounce>> {
    let numbers = &AIMBEAST.zone_shoves;
    let mut dice = Dice(numbers.seed);
    let mut found: Vec<Vec<[f64; 3]>> = vec![Vec::new(); sides.len()];
    let (mut place, mut speed) = (Point::default(), sides.first()?.inward() * fastest);
    for _ in 0..numbers.draws {
        let ways = sides.iter().enumerate().filter_map(|(index, side)| {
            let out = -side.inward().dot(speed);
            let left = side.reach + side.inward().dot(place);
            (out > 0.0).then_some((index, (left / out).max(0.0)))
        });
        let (index, time) = ways.min_by(|one, other| one.1.total_cmp(&other.1))?;
        place = place + speed * time;
        speed = speed + sides[index].push(&mut dice);
        let length = speed.length();
        if length > fastest {
            speed = speed * (fastest / length);
        }
        let inward = sides[index].inward();
        let back = inward.dot(speed);
        if back <= 0.0 {
            speed = speed - inward * (2.0 * back);
        }
        let aside = (speed - inward * back).length();
        found[index].push([back.abs(), back * back, aside * aside]);
    }
    found.iter().map(|all| bounce(all)).collect()
}

/// Returns the launch pad whose throws have the same mean speed away from the wall as some others, and differ as much in all directions. Each comes from an even draw, whose ends are `√3` times as far away as its numbers are on average.
fn bounce(all: &[[f64; 3]]) -> Option<Bounce> {
    let count = all.len() as f64;
    let mean = |index: usize| all.iter().map(|it| it[index]).sum::<f64>() / count;
    let [speed, square, aside] = [0, 1, 2].map(mean);
    (count > 0.0).then(|| Bounce {
        speed,
        range: (3.0 * (square - speed * speed).max(0.0)).sqrt().min(speed),
        spread: (3.0 * aside / 2.0).sqrt(),
    })
}

/// Returns the highest speed to each side with which launch pads have to throw a player besides their own, so that the player lands as far beside as bots push them during a flight. The pushes add up to a speed that differs more and more, so the way differs by `√(q · t³ / 3)`, where `q` is how much the pushes of a second do, and
/// one speed from the start does the same if it differs by `√(q · t / 3)`.
fn shaken(shovers: &[Shover], player: &Player, map: &Map) -> Option<f64> {
    let gravity = player.character.movement.gravity;
    let mut throwing = map.zones.iter();
    let zone = throwing.find(|zone| matches!(zone.effect, Effect::Throw(_)))?;
    let is_small = |(shove, place, _): &Shover| {
        shove.up == Range::default() && (*place - zone.position).length() <= shove.reach
    };
    if gravity <= 0.0 || !shovers.iter().all(is_small) {
        return None;
    }
    let up = zone.effect.speed(zone.position, gravity)?.z;
    let time = 2.0 * up / gravity;
    let pushes = shovers.iter().map(|(shove, _, count)| {
        let width = shove.aside.max - shove.aside.min;
        let mean = shove.aside.mean();
        count * (width * width / 12.0 + mean * mean) / shove.pause
    });
    Some((pushes.sum::<f64>() / 2.0 * time).sqrt())
}
