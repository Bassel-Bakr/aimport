//! The map of a scenario: what is solid, where the player and the bots appear, and which zones do
//! something to them.
//!
//! Distances are in centimetres, forward, to the right and up, as in the Unreal
//! Engine.

use super::Sourced;
use super::profiles::Range;
use crate::SCENARIO;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Point, Rotation};

/// A map. It may be empty if the source's map cannot be read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Map {
    /// Everything that stops something.
    pub solids: Vec<Solid>,
    /// Where the player can appear.
    pub player_spawns: Vec<Spawn>,
    /// Where the bots can appear.
    pub spawn_groups: Vec<SpawnGroup>,
    /// The zones that do something to characters.
    pub zones: Vec<Zone>,
    /// What everybody sees instead of the shapes of some solids.
    pub looks: Vec<Look>,
    /// The ways out of all gates, one gate after the other.
    pub exits: Vec<Exit>,
    /// What ends the run by a touch while it goes back and forth.
    pub movers: Vec<Mover>,
    /// What stands in the way until enough bots are dead.
    pub doors: Vec<Door>,
    /// The ways out that everybody sees and that open when enough bots are dead.
    pub ways: Vec<Way>,
}

/// An upright box that everybody sees and that stops everything until so many bots are dead.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Door {
    /// Its middle.
    pub place: Point,
    /// How long it is along each axis.
    pub size: Point,
    /// The number of kills after which it is gone. With 0, it never was there.
    pub kills: u32,
}

/// A teleporter for the player that everybody sees and that opens when so many bots are dead.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Way {
    /// Where the middle of the player is in front of it.
    pub place: Point,
    /// The direction in which the player looks who gets there from it. The teleporter is on the other side.
    pub rotation: Rotation,
    /// Where it leads.
    pub passage: Passage,
    /// The number of kills after which it is open. With 0, it always is.
    pub kills: u32,
}

/// Something that goes back and forth on a straight line for the whole run, and ends it when the player touches it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mover {
    /// The two places between which it moves.
    pub ends: [Point; 2],
    /// After how many seconds of the game it first turns, at the first of them. Until then, it comes from the second one.
    pub wait: f64,
    /// How many seconds of the game it takes from one end to the other.
    pub time: f64,
    /// How near its middle comes to the axis of the player at a touch.
    pub reach: f64,
    /// How far everybody sees it reach from its middle.
    pub look: f64,
    /// How slowly it begins and ends each way: the first half of a way grows with this power of the time, and the second half shrinks like that. With 1, it is always as fast.
    pub power: f64,
}

/// The mesh that some solids stand for.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// The numbers of these solids.
    pub solids: std::ops::Range<usize>,
    /// Its parts.
    pub parts: Vec<Patch>,
}

/// The part of a mesh with one material.
#[derive(Debug, Clone, PartialEq)]
pub struct Patch {
    /// Its red, green and blue, if it has the same colour everywhere.
    pub colour: Option<[u8; 3]>,
    /// The corners of its triangles.
    pub triangles: Vec<[Point; 3]>,
}

/// A box that does something to every character that gets into it. Nobody sees it, and it stops nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct Zone {
    /// Middle of the box.
    pub position: Point,
    /// How it is turned.
    pub rotation: Rotation,
    /// Length of the box in each direction before the turn.
    pub size: Point,
    /// What it does.
    pub effect: Effect,
}

/// What a zone does to a character.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Effect {
    /// It takes away health.
    Hurt(Harm),
    /// It moves the character to another place, where it stands still.
    Move(Passage),
    /// It throws the character so that its middle is at this point when it is highest. It does nothing
    /// if the point is lower than the character.
    Throw(Point),
    /// It gives the character a speed instead of its own one.
    Launch(Launch),
    /// It throws the character as chance says. Only a scenario that is played has it.
    Pad(Pad),
    /// It moves the character to one of several places. Only a scenario that is played has it.
    Gate(Gate),
}

/// How a zone hurts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Harm {
    /// Health that it takes away at once, and again after each pause. It is infinite if the zone kills.
    pub damage: f64,
    /// Time from one damage to the next while the character stays in the zone.
    pub pause: f64,
    /// Whether it does nothing to the player.
    pub spares_player: bool,
}

/// Where a zone moves characters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Passage {
    /// Where the character gets.
    pub place: Point,
    /// How far the middle of its body is above that, as a share of its height.
    pub rise: f64,
    /// Where the character looks then.
    pub rotation: Rotation,
    /// Time until that happens. Below 0, it never does.
    pub delay: f64,
}

/// The speed that a zone gives to characters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Launch {
    /// Its direction, with the length 1.
    pub way: Point,
    /// How high it is.
    pub speed: Range,
}

/// A launch pad that draws each of its throws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pad {
    /// How the pad is turned.
    pub rotation: Rotation,
    /// Its direction, seen from the pad.
    pub direction: Rotation,
    /// How fast it throws.
    pub speed: Range,
    /// The angles in degrees by which the throw bends back and to the right.
    pub angles: [Range; 2],
    /// Speed in cm/s to the side for each degree. Without one, the angles turn the throw.
    pub push: Option<f64>,
}

impl Pad {
    /// Returns the speed of a throw, with random shares from 0 to 1 for its speed and both angles.
    pub fn speed(&self, shares: [f64; 3]) -> Point {
        let ranges = [self.speed, self.angles[0], self.angles[1]];
        let drawn = |index: usize| {
            let Range { min, max } = ranges[index];
            min + (max - min) * shares[index]
        };
        let [height, x, y] = [drawn(0), drawn(1), drawn(2)];
        let throw = self.push.map_or_else(
            || {
                let [_, _, up] = Rotation::from_degrees(y, x, 0.0).axes();
                up * height
            },
            |push| Point::new(-x * push, y * push, height),
        );
        self.rotation.apply(self.direction.apply(throw))
    }
}

/// A teleporter that closes behind everybody.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gate {
    /// The number of its first way out in the list of the map, and how many it has.
    pub exits: [usize; 2],
    /// Whether chance chooses the way out instead of taking them in turn.
    pub is_random: bool,
    /// Speed of everybody who gets out, if they do not keep their own.
    pub speed: Option<f64>,
    /// How long it stays closed after somebody left it, or got out there.
    pub pause: f64,
}

/// A way out of a gate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Exit {
    /// The number of the zone that is the gate there, if there is one.
    pub gate: Option<usize>,
    /// Where the middle of the character gets.
    pub place: Point,
    /// How this place is turned. The character leaves ahead.
    pub rotation: Rotation,
    /// How likely chance chooses it, compared with the others.
    pub weight: f64,
}

impl Effect {
    /// Returns the speed that a character gets whose middle is at a point, if it gets one on its own.
    /// Nothing can throw a character without gravity, which keeps its speed.
    pub fn speed(&self, middle: Point, gravity: f64) -> Option<Point> {
        match self {
            Self::Launch(launch) => Some(launch.way * launch.speed.mean()),
            Self::Throw(peak) => {
                let way = *peak - middle;
                let up = (2.0 * gravity * way.z).sqrt();
                let time = up / gravity;
                let level = if time > 0.0 { 1.0 / time } else { 0.0 };
                let is_thrown = way.z >= 0.0 && gravity > 0.0;
                is_thrown.then(|| Point::new(way.x * level, way.y * level, up))
            }
            Self::Hurt(_) | Self::Move(_) | Self::Pad(_) | Self::Gate(_) => None,
        }
    }
}

/// Returns how far an upright capsule reaches from its middle in a direction.
pub fn reach(way: Point, radius: f64, half: f64) -> f64 {
    radius + (half - radius).max(0.0) * way.z.abs()
}

impl Zone {
    /// Returns how high it is after the turn.
    pub fn height(&self) -> f64 {
        let axes = self.rotation.axes().into_iter().zip(self.size.axes());
        axes.map(|(axis, length)| axis.z.abs() * length).sum()
    }

    /// Returns the direction through the nearest side of the box if an upright capsule is partly in it.
    pub fn side(&self, middle: Point, radius: f64, half: f64) -> Option<Point> {
        let way = self.position - middle;
        let axes = self.rotation.axes().into_iter().zip(self.size.axes());
        let sides = axes.map(|(axis, length)| {
            let step = axis.dot(way);
            let depth = length / 2.0 + reach(axis, radius, half) - step.abs();
            (depth, axis * step.signum())
        });
        let (depth, side) = sides.min_by(|a, b| a.0.total_cmp(&b.0))?;
        (depth > 0.0).then_some(side)
    }
}

/// A place where the player appears.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spawn {
    /// Where the middle of the body is.
    pub position: Point,
    /// Where the player looks.
    pub rotation: Rotation,
}

/// Places that the same bots use. Every place is equally likely.
#[derive(Debug, Clone, PartialEq)]
pub struct SpawnGroup {
    /// Names of the bots. Each bot is in one group at most.
    pub bots: Vec<String>,
    /// The places, at least one.
    pub areas: Vec<Area>,
    /// The way that its bots follow again and again instead of their own movement, if they do.
    pub path: Option<Sourced<Path>>,
}

/// A closed way along points, which bots follow with a steady speed.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    /// The points that the middle of a body passes, in their order. The way starts at the first
    /// one, and goes back to it after the last one.
    pub points: Vec<Point>,
    /// Speed along the way.
    pub speed: f64,
    /// Where the bot really is during a run, if somebody has played it.
    pub trip: Option<Trip>,
}

/// The way of a bot in a whole run, from where it appears on.
#[derive(Debug, Clone, PartialEq)]
pub struct Trip {
    /// The places of the middle of its body, one after each step.
    pub places: Vec<Point>,
    /// Seconds of the game in a step.
    pub step: f64,
}

impl Trip {
    /// Returns where the bot is some seconds after it has appeared. It stays at the last place.
    pub fn at(&self, time: f64) -> Option<Point> {
        let passed = time / self.step;
        let index = passed.floor() as usize;
        let from = *self.places.get(index).or(self.places.last())?;
        let to = self.places.get(index + 1).copied().unwrap_or(from);
        Some(from + (to - from) * passed.fract())
    }

    /// Returns how many seconds it lasts.
    pub fn time(&self) -> f64 {
        self.places.len() as f64 * self.step
    }
}

/// A box in which bots appear at random, or a point if it has no size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    /// Middle of the box, which is also where the middle of a body is if the box
    /// has no size.
    pub position: Point,
    /// Where the bots look.
    pub rotation: Rotation,
    /// How the box is turned.
    pub turn: Rotation,
    /// Length of the box in each direction before the turn.
    pub size: Point,
    /// Length along each axis of the map of a random step that the size has in it. Bots do not
    /// appear in the corners of a turned box that are out of its reach.
    pub spread: Point,
    /// How far the middle of a body is from the place that the map names. The player's view counts from that place.
    pub step: Point,
    /// How often bots appear here compared to the other areas.
    pub weight: f64,
}

impl Default for Area {
    /// Returns a point at the origin that is as likely as any other.
    fn default() -> Self {
        Self {
            position: Point::default(),
            rotation: Rotation::default(),
            turn: Rotation::default(),
            size: Point::default(),
            spread: Point::default(),
            step: Point::default(),
            weight: 1.0,
        }
    }
}

impl Area {
    /// Returns the size of the smallest box with another turn that this box fits in.
    pub fn size_along(&self, turn: Rotation) -> Point {
        let edges = self.turn.axes();
        Point::from(turn.axes().map(|axis| {
            let parts = edges.map(|edge| axis.dot(edge).abs());
            Point::from(parts).dot(self.size)
        }))
    }

    /// Returns the size without the random step.
    pub fn fixed_size(&self) -> Point {
        let steps = Self {
            size: self.spread,
            ..Self::default()
        };
        self.size - steps.size_along(self.turn)
    }

    /// Returns where bots appear. The box and the random step make a shape together, of which each
    /// side is along an axis of both or along two of one.
    pub fn reach(&self) -> Reach {
        let axes = [self.turn, Rotation::default()]
            .map(Rotation::axes)
            .concat();
        let lengths = [self.fixed_size(), self.spread].map(Point::axes).concat();
        let most = |side: Point| {
            let edges = axes.iter().zip(&lengths);
            let reach: f64 = edges
                .map(|(axis, length)| side.dot(*axis).abs() * length)
                .sum();
            reach / 2.0 + SCENARIO.map.touch
        };
        let sides = (1..axes.len()).flat_map(|count| {
            let (others, one) = (axes[..count].iter(), axes[count]);
            others.map(move |other| one.cross(*other).unit())
        });
        Reach(sides.map(|side| (side, most(side))).collect())
    }

    /// Returns the lowest height in the box.
    fn lowest(&self) -> f64 {
        self.position.z - self.size_along(Rotation::default()).z / 2.0
    }
}

/// Where bots of an area appear, seen from its middle: the directions of its sides, with the highest
/// distance along each.
#[derive(Debug)]
pub struct Reach(Vec<(Point, f64)>);

impl Reach {
    /// Tells whether bots appear at a distance from the middle.
    pub fn contains(&self, distance: Point) -> bool {
        let mut sides = self.0.iter();
        sides.all(|(side, most)| side.dot(distance).abs() <= *most)
    }
}

impl Map {
    /// Returns the places where a bot can appear.
    pub fn areas(&self, bot: &str) -> &[Area] {
        let mut groups = self.spawn_groups.iter();
        let group = groups.find(|group| group.bots.iter().any(|name| name == bot));
        group.map_or(&[], |group| &group.areas)
    }

    /// Returns the shortest and the longest way from a place of the player to one
    /// of a bot, if both have some.
    pub fn distances(&self, bot: &str) -> Option<Range> {
        let areas = self.areas(bot);
        let ways = self.player_spawns.iter().flat_map(|player| {
            areas.iter().map(|area| {
                let way = (area.position - player.position).length();
                let reach = area.size.length() / 2.0;
                Range::new((way - reach).max(0.0), way + reach)
            })
        });
        ways.reduce(|one, other| Range::new(one.min.min(other.min), one.max.max(other.max)))
    }

    /// Returns a plain floor if nothing is solid. It is at 0, or lower if somebody is there whose
    /// body reaches this far down.
    pub fn missing_floor(&self, reach: f64) -> Option<Solid> {
        let spawns = self.player_spawns.iter().map(|spawn| spawn.position.z);
        let areas = self.spawn_groups.iter().flat_map(|group| &group.areas);
        let places = spawns.chain(areas.map(Area::lowest));
        let top = places.map(|place| place - reach).fold(0.0, f64::min);
        self.solids.is_empty().then_some(Solid {
            shape: Shape::Box,
            position: Point::new(0.0, 0.0, top - SCENARIO.map.floor[2] / 2.0),
            rotation: Rotation::default(),
            size: Point::new(
                SCENARIO.map.floor[0],
                SCENARIO.map.floor[1],
                SCENARIO.map.floor[2],
            ),
            surface: Surface::Wall,
        })
    }
}

#[cfg(test)]
mod tests;
