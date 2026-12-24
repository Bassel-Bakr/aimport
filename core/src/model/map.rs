//! The map of a scenario: what is solid, where the player and the bots appear, and which zones do
//! something to them.
//!
//! Distances are in centimetres, forward, to the right and up, as in the Unreal
//! Engine.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

use super::Sourced;
use super::profiles::Range;
use super::space::{Point, Rotation, bounds, hull};

mod capsules;

pub use capsules::Capsule;

/// Number of flat sides that stand for a full circle.
const CIRCLE_SIDES: usize = 16;

/// Number of flat sides that stand for a quarter of a large circle.
const QUARTER_SIDES: usize = 8;

/// Gap in centimetres that still counts as no gap.
const TOUCH: f64 = 0.1;

/// Size in centimetres of the floor that a map without anything solid gets.
const FLOOR: Point = Point::new(4000.0, 4000.0, 100.0);

/// Acceleration of a fall with the gravity 1.
pub const GRAVITY: f64 = 980.0;

/// Number that only differs from 0 because numbers are rounded.
const ROUNDING: f64 = 1e-6;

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
    /// Time until that happens.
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

impl Effect {
    /// Returns the speed that a character gets whose middle is at a point, if it gets one on its own.
    /// Nothing can throw a character without gravity, which stands still then.
    pub fn speed(&self, middle: Point, gravity: f64) -> Option<Point> {
        match self {
            Self::Launch(launch) => Some(launch.way * launch.speed.mean()),
            Self::Throw(peak) => {
                let way = *peak - middle;
                let up = (2.0 * GRAVITY * gravity * way.z).sqrt();
                let time = up / (GRAVITY * gravity);
                let level = if time > 0.0 { 1.0 / time } else { 0.0 };
                (way.z >= 0.0).then(|| Point::new(way.x * level, way.y * level, up))
            }
            Self::Hurt(_) | Self::Move(_) => None,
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

/// A solid shape. Each [`Shape`] fills a box around the origin that is 1 long
/// in every direction, which is stretched to the size and then turned.
#[derive(Debug, Clone, PartialEq)]
pub struct Solid {
    /// Its shape.
    pub shape: Shape,
    /// Middle of its box.
    pub position: Point,
    /// How it is turned.
    pub rotation: Rotation,
    /// Length of its box in each direction before the turn, more than 0.
    pub size: Point,
    /// What it stops.
    pub surface: Surface,
}

/// Shape of a solid within a box from -0.5 to 0.5.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// The whole box.
    Box,
    /// The smallest convex body around some points.
    Convex(Vec<Point>),
    /// A round pillar that stands upright.
    Cylinder,
    /// A round wall that stands upright, with the share of its width that is
    /// empty.
    Tube(f64),
    /// A cone that stands on its base.
    Cone,
    /// A ball.
    Ball,
    /// A quarter of an upright pillar of radius 1, with its axis at the lowest
    /// distances forward and to the right.
    Quarter,
    /// What is left of the box without a quarter of a pillar. The axis of that
    /// one is at the highest distances forward and to the right.
    Cove,
}

/// What a solid stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// Characters, shots and looks.
    Wall,
    /// Characters and shots, but nobody sees it.
    Glass,
    /// Only characters.
    CharacterClip,
    /// Only shots.
    ShotClip,
    /// Only looks, so everybody sees it and nothing hits it.
    Scenery,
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
}

/// A box in which bots appear at random, or a point if it has no size.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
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
}

impl Shape {
    /// Returns the corners of convex bodies that fill the shape together. Round
    /// sides are flat between points on the circle.
    fn bodies(&self) -> Vec<Vec<Point>> {
        let circle = |radius: f64, side: usize| {
            let (sin, cos) = (TAU * side as f64 / CIRCLE_SIDES as f64).sin_cos();
            (radius * cos, radius * sin)
        };
        match self {
            Self::Box => vec![prism(&[(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)])],
            Self::Convex(corners) => vec![corners.clone()],
            Self::Cylinder => {
                let outline: Vec<_> = (0..CIRCLE_SIDES).map(|side| circle(0.5, side)).collect();
                vec![prism(&outline)]
            }
            Self::Tube(inner) => (0..CIRCLE_SIDES)
                .map(|side| {
                    let edge = |radius, side| circle(radius, side);
                    let inner = inner / 2.0;
                    prism(&[
                        edge(inner, side),
                        edge(0.5, side),
                        edge(0.5, side + 1),
                        edge(inner, side + 1),
                    ])
                })
                .collect(),
            Self::Cone => {
                let base = (0..CIRCLE_SIDES).map(|side| circle(0.5, side));
                let base = base.map(|(x, y)| Point::new(x, y, -0.5));
                vec![base.chain([Point::new(0.0, 0.0, 0.5)]).collect()]
            }
            Self::Ball => vec![ball()],
            Self::Quarter => {
                let arc = (0..=QUARTER_SIDES).map(arc);
                let arc = arc.map(|(x, y)| (x - 0.5, y - 0.5));
                vec![prism(&arc.chain([(-0.5, -0.5)]).collect::<Vec<_>>())]
            }
            Self::Cove => (0..QUARTER_SIDES)
                .map(|side| {
                    let [one, other] = [side, side + 1].map(|side| {
                        let (x, y) = arc(side);
                        (0.5 - x, 0.5 - y)
                    });
                    prism(&[(-0.5, -0.5), one, other])
                })
                .collect(),
        }
    }
}

/// Returns a point on the first quarter of a circle of radius 1.
fn arc(side: usize) -> (f64, f64) {
    let (sin, cos) = (FRAC_PI_2 * side as f64 / QUARTER_SIDES as f64).sin_cos();
    (cos, sin)
}

/// Returns the corners of an upright body with the same outline everywhere.
fn prism(outline: &[(f64, f64)]) -> Vec<Point> {
    let ends = [-0.5, 0.5].into_iter();
    ends.flat_map(|z| outline.iter().map(move |(x, y)| Point::new(*x, *y, z)))
        .collect()
}

/// Returns points on a ball: both poles, the equator and a circle between it
/// and each pole.
fn ball() -> Vec<Point> {
    let mut points = vec![Point::new(0.0, 0.0, -0.5), Point::new(0.0, 0.0, 0.5)];
    for height in [-FRAC_PI_4, 0.0, FRAC_PI_4] {
        for side in 0..8 {
            let (sin, cos) = (FRAC_PI_4 * f64::from(side)).sin_cos();
            let radius = height.cos() / 2.0;
            let up = height.sin() / 2.0;
            points.push(Point::new(radius * cos, radius * sin, up));
        }
    }
    points
}

impl Solid {
    /// Returns where a point of the shape's box is in the map.
    pub fn place(&self, point: Point) -> Point {
        self.position + self.rotation.apply(point.scaled(self.size))
    }

    /// Returns the corners in the map of convex bodies that fill the solid
    /// together.
    pub fn bodies(&self) -> Vec<Vec<Point>> {
        let bodies = self.shape.bodies().into_iter();
        bodies
            .map(|corners| corners.into_iter().map(|c| self.place(c)).collect())
            .collect()
    }
}

impl Surface {
    /// Tells whether characters cannot pass.
    pub fn stops_characters(self) -> bool {
        !matches!(self, Self::ShotClip | Self::Scenery)
    }

    /// Tells whether shots cannot pass.
    pub fn stops_shots(self) -> bool {
        !matches!(self, Self::CharacterClip | Self::Scenery)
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
            reach / 2.0 + TOUCH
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
            position: Point::new(0.0, 0.0, top - FLOOR.z / 2.0),
            rotation: Rotation::default(),
            size: FLOOR,
            surface: Surface::Wall,
        })
    }

    /// Returns everything that stops characters.
    pub fn obstacles(&self) -> Obstacles {
        let solids = self.solids.iter();
        Obstacles::new(solids.filter(|solid| solid.surface.stops_characters()))
    }

    /// Returns everything that nobody can see or shoot through.
    pub fn screens(&self) -> Obstacles {
        let solids = self.solids.iter();
        Obstacles::new(solids.filter(|solid| solid.surface.stops_shots()))
    }
}

/// An outline of something solid at some height: the direction out of each of its sides, and how far it
/// reaches there from the origin.
pub type Outline = Vec<([f64; 2], f64)>;

/// Slopes that a character can walk up. They are no walls for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Walkable {
    /// Least part of the direction out of a slope that leads up.
    pub least: f64,
    /// The height at which slopes begin to stop it.
    pub height: f64,
}

/// Some solids, ready to be searched.
#[derive(Debug, Clone, Default)]
pub struct Obstacles {
    /// The convex bodies that it consists of.
    bodies: Vec<Body>,
}

/// Turns to all sides of a body in which its nearest point to another one is found.
const PROJECTIONS: usize = 40;

/// Steepness of a side below which it counts as a floor or a ceiling, which no outline has.
const FLAT: f64 = 0.01;

/// A convex body.
#[derive(Debug, Clone)]
struct Body {
    /// Lowest distance along each axis.
    low: Point,
    /// Highest distance along each axis.
    high: Point,
    /// Direction of each side, and its distance from the origin.
    sides: Vec<(Point, f64)>,
}

impl Body {
    /// Tells whether it is closer to a point than a distance.
    fn is_within(&self, point: Point, distance: f64) -> bool {
        let gap = |at: f64, low: f64, high: f64| (low - at).max(at - high).max(0.0);
        let to_box = Point::new(
            gap(point.x, self.low.x, self.high.x),
            gap(point.y, self.low.y, self.high.y),
            gap(point.z, self.low.z, self.high.z),
        );
        let mut sides = self.sides.iter();
        to_box.length() < distance
            && sides.all(|(normal, side)| normal.dot(point) - side < distance)
            && (self.nearest(point) - point).length() < distance
    }

    /// Returns its point that is nearest to another one, by turns to all of its sides (Dykstra's projection).
    fn nearest(&self, point: Point) -> Point {
        let mut found = point;
        let mut left_over = vec![0.0_f64; self.sides.len()];
        for _ in 0..PROJECTIONS {
            for ((normal, side), left) in self.sides.iter().zip(&mut left_over) {
                let beyond = normal.dot(found) + *left - side;
                found = found + *normal * (*left - beyond.max(0.0));
                *left = beyond.max(0.0);
            }
        }
        found
    }

    /// Builds the smallest body around some points.
    fn new(corners: &[Point]) -> Self {
        let (low, high) = bounds(corners);
        let sides = hull(corners).into_iter();
        Self {
            low,
            high,
            sides: sides.map(|side| (side.normal, side.distance)).collect(),
        }
    }

    /// Builds the body of a box.
    fn cuboid(solid: &Solid) -> Self {
        let axes = solid.rotation.axes();
        let half = (solid.size * 0.5).axes().map(f64::abs);
        let sides = axes.into_iter().zip(half).flat_map(|(axis, half)| {
            let middle = axis.dot(solid.position);
            [(axis, half + middle), (axis * -1.0, half - middle)]
        });
        let edges = axes.into_iter().zip(half);
        let reach = edges.fold(Point::default(), |sum, (axis, half)| {
            sum + Point::from(axis.axes().map(f64::abs)) * half
        });
        Self {
            low: solid.position - reach,
            high: solid.position + reach,
            sides: sides.collect(),
        }
    }

    /// Builds the bodies of a solid.
    fn all(solid: &Solid) -> Vec<Self> {
        if solid.shape == Shape::Box {
            return vec![Self::cuboid(solid)];
        }
        let bodies = solid.bodies().into_iter();
        bodies.map(|corners| Self::new(&corners)).collect()
    }

    /// Returns the heights between which the body is above a point.
    fn column(&self, x: f64, y: f64) -> Option<Range> {
        let is_near =
            (self.low.x..=self.high.x).contains(&x) && (self.low.y..=self.high.y).contains(&y);
        if !is_near {
            return None;
        }
        let mut heights = Range::new(self.low.z, self.high.z);
        for (normal, distance) in &self.sides {
            let left = distance - normal.x * x - normal.y * y;
            if normal.z.abs() < ROUNDING {
                if left < -ROUNDING {
                    return None;
                }
            } else if normal.z > 0.0 {
                heights.max = heights.max.min(left / normal.z);
            } else {
                heights.min = heights.min.max(left / normal.z);
            }
        }
        (heights.min <= heights.max).then_some(heights)
    }

    /// Tells whether a point is in the box around the body, or nearly.
    fn is_near(&self, point: Point) -> bool {
        let [low, high] = [point - self.low, self.high - point].map(Point::axes);
        low.iter().chain(&high).all(|distance| *distance >= -TOUCH)
    }

    /// Tells whether a point is in the body.
    fn contains(&self, point: Point) -> bool {
        let mut sides = self.sides.iter();
        self.is_near(point) && sides.all(|(normal, distance)| normal.dot(point) <= *distance)
    }

    /// Returns how far a point is at least from anything that counts as near the body, in a direction
    /// that is given by the inverse of each of its parts. It is not a number if the way misses that.
    fn way_to_box(&self, from: Point, inverse: Point) -> f64 {
        let margin = Point::new(TOUCH, TOUCH, TOUCH) * 2.0;
        let low = (self.low - margin - from).scaled(inverse).axes();
        let high = (self.high + margin - from).scaled(inverse).axes();
        let ends = low.into_iter().zip(high);
        let (start, end) = ends.fold((0.0_f64, f64::INFINITY), |(start, end), (low, high)| {
            (start.max(low.min(high)), end.min(low.max(high)))
        });
        if start <= end { start } else { f64::NAN }
    }

    /// Returns how far a point is from the body in a direction, and the direction out of the side that it meets,
    /// unless it is inside.
    fn meet(&self, from: Point, direction: Point) -> Option<(f64, Point)> {
        let mut way = Range::new(f64::NEG_INFINITY, f64::INFINITY);
        let mut out = Point::default();
        for (normal, distance) in &self.sides {
            let left = distance - normal.dot(from);
            let speed = normal.dot(direction);
            if speed.abs() < ROUNDING {
                if left < 0.0 {
                    return None;
                }
            } else if speed > 0.0 {
                way.max = way.max.min(left / speed);
            } else if left / speed > way.min {
                (way.min, out) = (left / speed, *normal);
            }
        }
        let is_hit = way.min > 0.0 && way.min <= way.max + ROUNDING;
        (is_hit && self.is_near(from + direction * way.min)).then_some((way.min, out))
    }

    /// Returns its outline at a height, or at the nearest one that it has. Slopes that somebody can walk up have
    /// their own height.
    fn outline(&self, height: f64, walkable: Option<Walkable>) -> Outline {
        let level = height.clamp(self.low.z, self.high.z);
        let sides = self.sides.iter().filter_map(|(normal, distance)| {
            let own = walkable.filter(|slopes| normal.z >= slopes.least);
            let height = own.map_or(level, |slopes| slopes.height);
            let length = normal.x.hypot(normal.y);
            let direction = [normal.x / length, normal.y / length];
            (length > FLAT).then(|| (direction, (distance - normal.z * height) / length))
        });
        sides.collect()
    }

    /// Tells whether one flat side has all points in front of it.
    fn is_behind(&self, points: &[Point]) -> bool {
        self.sides.iter().any(|(normal, distance)| {
            let mut points = points.iter();
            points.all(|point| normal.dot(*point) >= distance - TOUCH)
        })
    }
}

impl Obstacles {
    /// Collects some solids.
    pub fn new<'a>(solids: impl IntoIterator<Item = &'a Solid>) -> Self {
        Self {
            bodies: solids.into_iter().flat_map(Body::all).collect(),
        }
    }

    /// Returns how far a point can move in a direction of length 1 until it gets into something.
    /// What it is already in does not count.
    pub fn way(&self, from: Point, direction: Point) -> Option<f64> {
        self.meet(from, direction).map(|(way, _)| way)
    }

    /// Returns the same, and the direction out of the side that the point meets.
    pub fn meet(&self, from: Point, direction: Point) -> Option<(f64, Point)> {
        let inverse = Point::from(direction.axes().map(f64::recip));
        self.bodies.iter().fold(None, |nearest, body| {
            let most = nearest.map_or(f64::INFINITY, |(way, _)| way);
            let is_open = body.way_to_box(from, inverse) <= most;
            let found = is_open.then(|| body.meet(from, direction)).flatten();
            found.filter(|(way, _)| *way < most).or(nearest)
        })
    }

    /// Returns the outlines of everything between two heights, each at some height or the nearest one that
    /// it has.
    pub fn outlines(&self, ends: [f64; 2], height: f64) -> Vec<Outline> {
        self.outlines_for(ends, height, None)
    }

    /// Returns the same for somebody who can walk up some slopes.
    pub fn outlines_for(
        &self,
        [low, high]: [f64; 2],
        height: f64,
        walkable: Option<Walkable>,
    ) -> Vec<Outline> {
        let bodies = self.bodies.iter();
        let near = bodies.filter(|body| body.low.z < high && body.high.z > low);
        near.map(|body| body.outline(height, walkable)).collect()
    }

    /// Tells whether the upper side of something is steeper than one angle in degrees, but not than another.
    pub fn has_slope(&self, [low, high]: [f64; 2]) -> bool {
        let heights = [high, low].map(|angle| angle.to_radians().cos());
        let mut sides = self.bodies.iter().flat_map(|body| &body.sides);
        sides.any(|(normal, _)| (heights[0]..heights[1]).contains(&normal.z))
    }

    /// Tells whether something is around a point.
    pub fn contains(&self, point: Point) -> bool {
        self.bodies.iter().any(|body| body.contains(point))
    }

    /// Tells whether a ball around a point touches anything.
    pub fn touch(&self, middle: Point, radius: f64) -> bool {
        self.bodies
            .iter()
            .any(|body| body.is_within(middle, radius))
    }

    /// Tells whether everything has a flat side with all points in front of it, so that nobody who
    /// only gets to these points and between them touches anything.
    pub fn is_behind(&self, points: &[Point]) -> bool {
        self.bodies.iter().all(|body| body.is_behind(points))
    }

    /// Returns the heights at which something is above or below a point, with
    /// the lowest first. Touching bodies count as one.
    pub fn column(&self, x: f64, y: f64) -> Vec<Range> {
        let bodies = self.bodies.iter();
        let mut found: Vec<_> = bodies.filter_map(|body| body.column(x, y)).collect();
        found.sort_by(|a, b| a.min.total_cmp(&b.min));
        let mut merged: Vec<Range> = Vec::new();
        for next in found {
            match merged.last_mut() {
                Some(last) if next.min <= last.max + TOUCH => last.max = last.max.max(next.max),
                _ => merged.push(next),
            }
        }
        merged
    }
}

/// Tests for the solids of a map.
#[cfg(test)]
mod tests {
    use super::*;

    /// A ball touches a box at its sides as soon as it is close enough, and at a corner only if that is close enough.
    #[test]
    fn balls_touch_corners_late() {
        let solid = Solid {
            shape: Shape::Box,
            position: Point::default(),
            rotation: Rotation::default(),
            size: Point::new(20.0, 20.0, 20.0),
            surface: Surface::Wall,
        };
        let walls = Obstacles::new([&solid]);
        let touches = |x, y| walls.touch(Point::new(x, y, 0.0), 10.0);
        assert!(touches(19.0, 0.0) && touches(0.0, 0.0) && !touches(21.0, 0.0));
        assert!(touches(16.5, 16.5) && !touches(17.5, 17.5));
    }

    /// A box also fits in one that is turned another way, whichever of them is turned.
    #[test]
    fn boxes_fit_in_turned_ones() {
        let size = Point::new(100.0, 20.0, 5.0);
        let turns = [0.0, 90.0].map(|yaw| Rotation::from_degrees(0.0, 0.0, yaw));
        for (own, other) in [(turns[0], turns[1]), (turns[1], turns[0])] {
            let area = Area {
                turn: own,
                size,
                ..Area::default()
            };
            let found = area.size_along(other);
            assert!((found - Point::new(20.0, 100.0, 5.0)).length() < 1e-9);
            assert!((area.size_along(own) - size).length() < 1e-9);
        }
    }

    /// Builds a map with one solid that is 200 long, 100 wide and 40 high.
    fn map(shape: Shape, rotation: Rotation) -> Map {
        Map {
            solids: vec![Solid {
                shape,
                position: Point::new(1000.0, 0.0, 20.0),
                rotation,
                size: Point::new(200.0, 100.0, 40.0),
                surface: Surface::Wall,
            }],
            ..Map::default()
        }
    }

    /// Asserts that the solids of a map are at these heights above a point.
    #[track_caller]
    fn assert_column(map: &Map, [x, y]: [f64; 2], expected: &[[f64; 2]]) {
        let found = map.obstacles().column(x, y);
        let is_near = |(found, expected): (&Range, &[f64; 2])| {
            (found.min - expected[0]).abs() < 0.5 && (found.max - expected[1]).abs() < 0.5
        };
        assert_eq!(found.len(), expected.len(), "{found:?} {expected:?}");
        assert!(
            found.iter().zip(expected).all(is_near),
            "{found:?} {expected:?}"
        );
    }

    /// A box is where its size and turn say.
    #[test]
    fn boxes_are_placed() {
        let straight = map(Shape::Box, Rotation::default());
        assert_column(&straight, [1090.0, 40.0], &[[0.0, 40.0]]);
        assert_column(&straight, [1040.0, 90.0], &[]);
        let turned = map(Shape::Box, Rotation::from_degrees(0.0, 0.0, 90.0));
        assert_column(&turned, [1090.0, 40.0], &[]);
        assert_column(&turned, [1040.0, 90.0], &[[0.0, 40.0]]);
    }

    /// Each round shape fills the right part of its box.
    #[test]
    fn round_shapes_are_filled() {
        let none = Rotation::default();
        let full = [[0.0, 40.0]];
        for (shape, points, expected) in [
            (Shape::Cylinder, [1000.0, 0.0], &full[..]),
            (Shape::Cylinder, [1090.0, 45.0], &[]),
            (Shape::Tube(0.5), [1000.0, 0.0], &[]),
            (Shape::Tube(0.5), [1075.0, 0.0], &full),
            (Shape::Tube(0.5), [1000.0, -37.0], &full),
            (Shape::Cone, [1000.0, 0.0], &full),
            (Shape::Cone, [1050.0, 0.0], &[[0.0, 20.0]]),
            (Shape::Ball, [1000.0, 0.0], &full),
            (Shape::Ball, [1090.0, 45.0], &[]),
            (Shape::Quarter, [910.0, -45.0], &full),
            (Shape::Quarter, [1090.0, 45.0], &[]),
            (Shape::Quarter, [1090.0, -45.0], &full),
            (Shape::Cove, [910.0, -45.0], &full),
            (Shape::Cove, [1000.0, 0.0], &[]),
            (Shape::Cove, [1090.0, 45.0], &[]),
            (Shape::Cove, [902.0, 30.0], &full),
        ] {
            assert_column(&map(shape, none), points, expected);
        }
    }

    /// A ramp is high at its back, and solids that stop only shots are no
    /// obstacles.
    #[test]
    fn convex_shapes_have_slopes() {
        let outline = [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5)];
        let corners = outline
            .into_iter()
            .flat_map(|(x, z)| [-0.5, 0.5].map(|y| Point::new(x, y, z)));
        let mut ramp = map(Shape::Convex(corners.collect()), Rotation::default());
        assert_column(&ramp, [925.0, 10.0], &[[0.0, 35.0]]);
        assert_column(&ramp, [1075.0, 10.0], &[[0.0, 5.0]]);
        ramp.solids[0].surface = Surface::ShotClip;
        assert_column(&ramp, [925.0, 10.0], &[]);
    }

    /// A straight way ends at the nearest solid that the point is not in, and only points around
    /// which something is are in it.
    #[test]
    fn ways_end_at_solids() {
        let mut two = map(Shape::Box, Rotation::from_degrees(0.0, 0.0, 90.0));
        let mut far = two.solids[0].clone();
        far.position.x = 2000.0;
        two.solids.push(far);
        let obstacles = two.obstacles();
        let way = |x, y, forward| {
            let found = obstacles.way(Point::new(x, y, 20.0), Point::new(forward, 0.0, 0.0));
            found.map(f64::round)
        };
        assert_eq!(way(0.0, 0.0, 1.0), Some(950.0));
        assert_eq!(way(0.0, 110.0, 1.0), None);
        assert_eq!(way(1000.0, 0.0, 1.0), Some(950.0));
        assert_eq!(way(1500.0, 0.0, -1.0), Some(450.0));
        assert_eq!(way(0.0, 0.0, -1.0), None);
        assert!(obstacles.contains(Point::new(2040.0, 90.0, 30.0)));
        assert!(!obstacles.contains(Point::new(2060.0, 90.0, 30.0)));
    }

    /// Something is behind some points if they are all on the outer side of one of its sides, which
    /// may touch it.
    #[test]
    fn solids_are_behind_points() {
        let obstacles = map(Shape::Box, Rotation::default()).obstacles();
        let [before, above, beyond] =
            [[0.0, 20.0], [1000.0, 40.0], [2000.0, 20.0]].map(|[x, z]| Point::new(x, 0.0, z));
        assert!(obstacles.is_behind(&[before]));
        assert!(obstacles.is_behind(&[above, Point::new(0.0, 0.0, 41.0)]));
        assert!(!obstacles.is_behind(&[before, above]));
        assert!(!obstacles.is_behind(&[before, beyond]));
        assert!(!obstacles.is_behind(&[Point::new(1000.0, 0.0, 20.0)]));
    }

    /// Solids that touch count as one, and others are in their order.
    #[test]
    fn columns_are_merged() {
        let mut tower = map(Shape::Box, Rotation::default());
        for height in [200.0, 60.0] {
            let mut next = tower.solids[0].clone();
            next.position.z = height;
            tower.solids.push(next);
        }
        assert_column(&tower, [1000.0, 0.0], &[[0.0, 80.0], [180.0, 220.0]]);
    }
}
