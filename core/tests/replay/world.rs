//! What a scenario says about its map, its player and its targets, the same for both games.

use geometry::maths::Maths;
use std::collections::BTreeSet;

use super::flights::Climber;
use super::growth::Growth;
use super::habits::Stage;
use super::pads::Thrown;
use super::space::{Body, Turn, Vector, add, length, sub, times};

/// A scenario as one of the games plays it.
#[derive(Debug, Default)]
pub struct World {
    /// The convex parts of all blocks.
    pub solids: Vec<Solid>,
    /// Every place where the player may start.
    pub starts: Vec<Person>,
    /// What the player shoots at.
    pub targets: Vec<Target>,
    /// Number of the targets that are there at once.
    pub count: f64,
    /// What the player shoots with first.
    pub weapon: Option<Weapon>,
    /// Power of the accuracy that multiplies the points at the end, and 0 if it does not.
    pub accuracy: f64,
    /// What cannot be compared, because nothing here knows what the game does with it.
    pub unknown: BTreeSet<String>,
    /// Shapes in the map that are not known, so that no view of it is right.
    pub unknown_shapes: BTreeSet<String>,
    /// Points that are not known, so that none of them can be compared.
    pub unknown_points: BTreeSet<String>,
}

/// A convex part of a block.
#[derive(Debug, Clone)]
pub struct Solid {
    /// Its shape in the map.
    pub body: Body,
    /// Number of its block.
    pub block: usize,
    /// Kind and mesh of its block.
    pub name: String,
    /// Whether everybody sees it.
    pub is_seen: bool,
    /// Whether nobody passes it.
    pub stops_bodies: bool,
    /// Whether no shot passes it.
    pub stops_shots: bool,
}

/// A character at its start.
#[derive(Debug, Clone, Copy)]
pub struct Person {
    /// Middle of the body.
    pub middle: Vector,
    /// Angle in degrees in which it looks, seen from above.
    pub yaw: f64,
    /// Half the height of the body.
    pub half: f64,
    /// How far the eyes are above the middle.
    pub eyes: f64,
    /// Whether nothing pulls it down.
    pub floats: bool,
    /// Whether it can walk or fly.
    pub moves: bool,
}

/// Where a character is once it no longer falls.
#[derive(Debug, Clone, Copy)]
pub struct Rest {
    /// Height of the feet.
    pub feet: f64,
    /// Place of the eyes.
    pub eyes: Vector,
    /// How far it fell, which is endless without a ground, and less than 0 if the ground pushed it
    /// up.
    pub fall: f64,
}

/// Something to shoot at.
#[derive(Debug, Clone)]
pub struct Target {
    /// Name of the bot.
    pub name: String,
    /// Whether the bot is only there for something else than being shot.
    pub is_helper: bool,
    /// Boxes in which the middle of its body appears.
    pub places: Vec<Place>,
    /// The same after its first movement, which puts it out of the walls in which it begins. It is empty if that is not known.
    pub freed: Vec<Place>,
    /// Whether it also moves level, or only up and down.
    pub walks: bool,
    /// Hits until it dies, or endless if nothing kills it.
    pub hits: f64,
    /// The same for hits on the head.
    pub head_hits: f64,
    /// Points for one hit.
    pub hit_points: f64,
    /// Points for its death.
    pub kill_points: f64,
    /// Speed in centimetres per second that a hit of a projectile adds to it along the way of the
    /// shot, while it is on the ground and while it is in the air. It is 0 if the hit kills it.
    pub push: [f64; 2],
    /// Whether it floats and cannot move by itself, at least until something hits it.
    pub hovers: bool,
    /// All dashes that it makes again and again.
    pub dashes: Vec<Dash>,
    /// How far its middle is from that of the player when it touches the player at the same height.
    pub contact: f64,
    /// How it changes its size, if it does.
    pub growth: Option<Growth>,
    /// How launch pads send it at the player, if they do.
    pub thrown: Option<Thrown>,
    /// What moves it up and down, if something pulls it down.
    pub climber: Option<Climber>,
    /// Half of its height.
    pub half: f64,
    /// Where it is right after it appears, if teleporters are at its places.
    pub led: Option<Led>,
    /// How it pushes the others up and down.
    pub shoves: Vec<Shove>,
}

/// Where teleporters lead a ball that appears in them.
#[derive(Debug, Clone)]
pub struct Led {
    /// The radius of the ball.
    pub radius: f64,
    /// Where it gets out.
    pub places: Vec<Place>,
}

/// How a bot pushes all others up, or down, that are near it.
#[derive(Debug, Clone, Copy)]
pub struct Shove {
    /// The acceleration up, which is negative if it pushes them down.
    pub strength: f64,
    /// How far it reaches from its middle.
    pub reach: f64,
}

/// A fast move of a bot that comes again and again.
#[derive(Debug, Clone, Copy)]
pub struct Dash {
    /// Where it leads.
    pub heading: Heading,
    /// How far it leads without a wall in the way.
    pub way: f64,
    /// How long it takes.
    pub time: f64,
    /// Mean time from one to the next.
    pub pause: f64,
}

/// Where a dash leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heading {
    /// The way that the bot walks.
    Moving,
    /// The way that the bot looks.
    Ahead,
    /// Away from where the bot looks.
    Back,
    /// To the left of the bot.
    Left,
    /// To the right of the bot.
    Right,
    /// Another way, or a random one of several.
    Other,
}

/// Where something appears at random.
#[derive(Debug, Clone, Copy)]
pub struct Place {
    /// Its middle.
    pub middle: Vector,
    /// How its box is turned.
    pub turn: Turn,
    /// Half the size of its box, or nothing for a point.
    pub half: Vector,
    /// Half the size of a second box, which is not turned and moves each point of the first one.
    pub spread: Vector,
}

/// Most tries to find the nearest place. Each one gets closer to it.
const TRIES: usize = 100;

/// Returns what is left of a step after the part that a box allows.
fn beyond(step: Vector, half: Vector) -> Vector {
    [0, 1, 2].map(|axis| step[axis] - step[axis].clamp(-half[axis], half[axis]))
}

impl Place {
    /// Returns a point.
    pub fn point(middle: Vector) -> Self {
        Self {
            middle,
            turn: Turn::NONE,
            half: [0.0; 3],
            spread: [0.0; 3],
        }
    }

    /// Returns all places on the straight way between two points.
    pub fn between([from, to]: [Vector; 2]) -> Self {
        let way = sub(to, from);
        let pitch = way[2]
            .arctangent_over(way[0].hypotenuse(way[1]))
            .to_degrees();
        let yaw = way[1].arctangent_over(way[0]).to_degrees();
        Self {
            turn: Turn::rotator([0.0, pitch, yaw]),
            half: [length(way) / 2.0, 0.0, 0.0],
            ..Self::point(add(from, times(way, 0.5)))
        }
    }

    /// Returns how far a point is above or below it, if it is not tilted.
    pub fn rise(&self, point: Vector) -> f64 {
        let step = (point[2] - self.middle[2]).abs();
        (step - self.half[2] - self.spread[2]).max(0.0)
    }

    /// Returns how far a point is away, without looking at the height. The boxes take turns to allow
    /// as much of the step to it as they can.
    pub fn gap(&self, point: Vector) -> f64 {
        let step = sub(point, self.middle);
        let in_box = |step| self.turn.apply(beyond(self.turn.undo(step), self.half));
        let mut moved = [0.0; 3];
        let mut gap = f64::INFINITY;
        for _ in 0..TRIES {
            let rest = add(in_box(sub(step, moved)), moved);
            let left = beyond(rest, self.spread);
            moved = sub(rest, left);
            let closer = left[0].hypotenuse(left[1]);
            if closer >= gap {
                break;
            }
            gap = closer;
        }
        gap
    }
}

/// A weapon.
#[derive(Debug, Clone, Copy)]
pub struct Weapon {
    /// Shots until it is empty, or endless.
    pub shots: f64,
    /// Shots that a hit puts back.
    pub back_after_hit: f64,
    /// Shots that a kill puts back.
    pub back_after_kill: f64,
    /// What it shoots, or none for rays.
    pub projectile: Option<Projectile>,
}

/// A shot that needs time to get somewhere.
#[derive(Debug, Clone, Copy)]
pub struct Projectile {
    /// Distance in centimetres from its middle at which it hits something.
    pub radius: f64,
    /// Speed in centimetres per second.
    pub speed: f64,
    /// Acceleration of its fall in cm/s².
    pub gravity: f64,
    /// Distance in centimetres at which it also hurts others when it hits a bot, or 0.
    pub blast: f64,
    /// Damage to others next to the hit and at the largest distance, as parts of that of the hit.
    pub blast_damage: [f64; 2],
    /// Whether it explodes at walls although it does not when it hits a bot.
    pub only_at_walls: bool,
    /// Whether its explosion can hurt the player.
    pub hurts_player: bool,
}

/// How deep in centimetres a point may be in a block because numbers are rounded.
const ROUNDING: f64 = 1.0;

impl World {
    /// Adds a target. One with the same name is the same bot, which may have more places.
    pub fn add_target(&mut self, target: Target) {
        let is_it = |it: &&mut Target| it.name == target.name && it.is_helper == target.is_helper;
        let Some(known) = self.targets.iter_mut().find(is_it) else {
            self.targets.push(target);
            return;
        };
        known.places.extend(target.places);
        known.freed.extend(target.freed);
        known.walks |= target.walks;
        let order = |one: &Place, other: &Place| one.middle.partial_cmp(&other.middle);
        known
            .places
            .sort_by(|one, other| order(one, other).expect("the places are numbers"));
        known.places.dedup_by_key(|place| place.middle);
    }

    /// Puts every target where teleporters lead it.
    pub fn follow(&mut self) {
        for target in &mut self.targets {
            if let Some(led) = &target.led {
                target.places.clone_from(&led.places);
            }
        }
    }

    /// Moves everything down by a distance.
    pub fn lower(&mut self, distance: f64) {
        let step = [0.0, 0.0, -distance];
        for solid in &mut self.solids {
            solid.body = solid.body.placed([1.0; 3], &Turn::NONE, step);
        }
        let starts = self.starts.iter_mut().map(|start| &mut start.middle);
        let places = self.targets.iter_mut().flat_map(|it| &mut it.places);
        for middle in starts.chain(places.map(|place| &mut place.middle)) {
            *middle = add(*middle, step);
        }
    }

    /// Returns the first block that a ray enters among some, with the way to it.
    pub fn first(
        &self,
        eye: Vector,
        direction: Vector,
        is_wanted: impl Fn(&Solid) -> bool,
    ) -> Option<(f64, &Solid)> {
        let solids = self.solids.iter().filter(|solid| is_wanted(solid));
        let hits = solids.filter_map(|solid| Some((solid.body.enter(eye, direction)?, solid)));
        hits.min_by(|one, other| one.0.total_cmp(&other.0))
    }

    /// Returns the height of the ground below a point. A way down between two blocks that touch there misses both, but no body falls
    /// through, so the ground right beside it counts, too.
    pub fn ground(&self, point: Vector) -> Option<f64> {
        let above = add(point, [0.0, 0.0, ROUNDING]);
        let beside = [
            [0.0; 2],
            [ROUNDING, 0.0],
            [-ROUNDING, 0.0],
            [0.0, ROUNDING],
            [0.0, -ROUNDING],
        ];
        let grounds = beside.into_iter().filter_map(|[x, y]| {
            let from = add(above, [x, y, 0.0]);
            let hit = self.first(from, [0.0, 0.0, -1.0], |solid| solid.stops_bodies);
            hit.map(|(way, _)| above[2] - way)
        });
        grounds.max_by(f64::total_cmp)
    }

    /// Returns the height of the ground below the middle of a body, which is too wide to fall between two blocks that
    /// touch each other.
    fn floor(&self, middle: Vector) -> Option<f64> {
        let steps = [
            [0.0; 3],
            [ROUNDING, 0.0, 0.0],
            [-ROUNDING, 0.0, 0.0],
            [0.0, ROUNDING, 0.0],
            [0.0, -ROUNDING, 0.0],
        ];
        let grounds = steps.map(|step| self.ground(add(middle, step)));
        grounds.into_iter().flatten().max_by(f64::total_cmp)
    }

    /// Returns where a body appears that would touch blocks (`FindTeleportSpot`, docs/porting-followup.md, C-063). The
    /// shortest ways out of all of them are added up, and the body moves up or down by that, or else sideways, or else
    /// both. It stays where it is if there is no room at any of these places.
    pub fn beside_blocks(&self, middle: Vector, size: [f64; 2]) -> Vector {
        let ways = |place: Vector| {
            let solids = self.solids.iter().filter(|solid| solid.stops_bodies);
            let ways = solids.filter_map(move |solid| solid.body.way_out(place, size));
            ways.filter(|way| length(*way) > ROUNDING)
        };
        let [x, y, z] = ways(middle).fold([0.0; 3], add);
        let steps = [[0.0; 3], [0.0, 0.0, z], [x, y, 0.0], [x, y, z]];
        let mut places = steps.map(|step| add(middle, step)).into_iter();
        let free = places.find(|place| ways(*place).next().is_none());
        free.unwrap_or(middle)
    }

    /// Returns the height of the ceiling above a point.
    pub fn ceiling(&self, point: Vector) -> Option<f64> {
        let below = sub(point, [0.0, 0.0, ROUNDING]);
        let hit = self.first(below, [0.0, 0.0, 1.0], |solid| solid.stops_bodies);
        hit.map(|(way, _)| below[2] + way)
    }

    /// Returns the height of the room in which a target appears first, which may be endless.
    pub fn room(&self, target: &Target) -> f64 {
        let middle = target.places.first().map(|place| place.middle);
        let height = middle.and_then(|it| Some(self.ceiling(it)? - self.ground(it)?));
        height.unwrap_or(f64::INFINITY)
    }

    /// Returns the room of a target with the pushes of all other bots, or none if nothing pushes it
    /// away from the floor or the ceiling there.
    pub fn stage(&self, target: &Target) -> Option<Stage> {
        let middle = target.places.first()?.middle;
        let [ground, ceiling] = [self.ground(middle)?, self.ceiling(middle)?];
        let others = self.targets.iter().filter(|it| it.name != target.name);
        let [mut reach, mut strength] = [[0.0; 2]; 2];
        for other in others {
            let Some(place) = other.places.first() else {
                continue;
            };
            let gaps = [place.middle[2] - ground, ceiling - place.middle[2]];
            for shove in &other.shoves {
                let end = usize::from(shove.strength < 0.0);
                if gaps[end] + shove.reach > 0.0 {
                    reach[end] = gaps[end] + shove.reach;
                    strength[end] = shove.strength.abs();
                }
            }
        }
        (strength != [0.0; 2]).then_some(Stage {
            room: ceiling - ground - 2.0 * target.half,
            start: middle[2] - ground - target.half,
            reach,
            strength,
        })
    }

    /// Lets a character fall on what is below its middle.
    pub fn rest(&self, person: &Person) -> Rest {
        let Person { middle, half, .. } = *person;
        let ground = if person.floats {
            Some(middle[2] - half)
        } else {
            self.floor(middle)
        };
        let feet = ground.unwrap_or(f64::NEG_INFINITY);
        let height = if feet.is_finite() {
            feet + half
        } else {
            middle[2]
        };
        Rest {
            feet,
            eyes: [middle[0], middle[1], height + person.eyes],
            fall: middle[2] - half - feet,
        }
    }
}
