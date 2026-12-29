//! What characters know about each other (0x143357940, 0x1410a4b10, 0x14106e830 and 0x14106e7d0 in KovaaKs,
//! docs/porting-followup.md, C-108).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::aim::{Aim, End, Eyes};
use super::bodies::{Limb, Limbs, is_apart};
use super::stamps::Stamp;
use super::targets::{Company, Other, Own};
use crate::SIMULATION;
use crate::zones::crowd::Blocker;
use crate::zones::lean::Lean;
use geometry::space::Point;
use physics::heights::dice::Dice;
use physics::obstacles::{Capsule, Obstacles};
use std::cell::Cell;

/// The shapes of a character that never got a profile, on top of those of its cylinder ([`super::bodies::Shells::rest`]).
#[derive(Debug, Clone, Copy, Default)]
pub struct Spare {
    /// Those that everything hits, if somebody can touch them.
    pub limbs: Limbs,
    /// Those that only projectiles hit, if they can.
    pub husk: Limbs,
    /// How the first ones move, as in [`Seen::lumps`].
    pub lumps: [Option<Blocker>; 4],
}

/// What others can know about a character after its last frame.
#[derive(Debug, Clone)]
pub struct Seen {
    /// How it stands in a line of aim.
    pub end: End,
    /// Where it looks: the angle to the right of the x axis, up, and of its tilt, in degrees.
    pub view: [f64; 3],
    /// Its team, or 0 if it has none.
    pub team: i32,
    /// Whether it lives.
    pub lives: bool,
    /// Which part of its health it has left.
    pub health: f64,
    /// Whether it is not there, so that nobody sees or touches it.
    pub is_hidden: bool,
    /// Whether it never comes back.
    pub is_gone: bool,
    /// Whether bots can have it as their target.
    pub is_targetable: bool,
    /// Whether only hits of its head hurt it.
    pub needs_head: bool,
    /// Whether it stands on something.
    pub stands: bool,
    /// Its key to the right, or -1 for the one to the left.
    pub aside: f64,
    /// The capsule around it.
    pub capsule: Capsule,
    /// The parts of its body, if somebody can touch them.
    pub limbs: Limbs,
    /// The shapes of it that only projectiles hit, if they can.
    pub husk: Limbs,
    /// The capsule of it that stops others that move into it, if it does.
    pub blocker: Option<Blocker>,
    /// How its parts that shots hit move, which stop others too. Those with flat sides only have their place here.
    pub lumps: [Option<Blocker>; 4],
    /// The state of the character for which all of this is, if that contains everything.
    pub stamp: Option<Stamp>,
    /// A ball around the parts of its body, once somebody has asked for it since they changed.
    pub around: Cell<Option<(Point, f64)>>,
    /// Its speed as these were found out.
    pub pace: Option<Point>,
    /// The shapes that it has besides, if it never got a profile.
    pub rest: Option<Box<Spare>>,
    /// What its parts and shapes depended on when others saw it last, if they did.
    pub outline: Option<Outline>,
}

/// What the shapes of a character depend on. As long as that is the same, they are too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outline {
    /// Where its profile is in memory.
    pub whose: usize,
    /// Whether it has them now.
    pub is_there: bool,
    /// Whether their bodies follow each change of its size.
    pub follows_all: bool,
    /// Its middle.
    pub middle: Point,
    /// The angle to the right of the x axis at which it looks, in degrees.
    pub front: f64,
    /// How it leans.
    pub(crate) lean: Lean,
    /// How wide and how high it is compared to what is written for it.
    pub scale: [f64; 2],
    /// The share of its height to which it crouches, if it has a size.
    pub share: Option<f64>,
}

impl Seen {
    /// Returns what others know about a character that nobody has seen yet, by how it stands and its capsule.
    pub fn new(end: End, capsule: Capsule) -> Self {
        Self {
            end,
            view: [0.0; 3],
            team: 0,
            lives: false,
            health: 0.0,
            is_hidden: true,
            is_gone: false,
            is_targetable: false,
            needs_head: false,
            stands: false,
            aside: 0.0,
            capsule,
            limbs: [None; 4],
            husk: [None; 4],
            blocker: None,
            lumps: [None; 4],
            stamp: None,
            around: Cell::new(None),
            pace: None,
            rest: None,
            outline: None,
        }
    }

    /// Returns all parts of its body by their numbers, also those that it does not have.
    pub fn all_limbs(&self) -> impl Iterator<Item = &Option<Limb>> {
        self.limbs
            .iter()
            .chain(self.rest.iter().flat_map(|rest| &rest.limbs))
    }

    /// Tells whether a ball is so far away from all parts of its body that no rounding decides whether it touches one.
    pub fn is_away(&self, middle: Point, radius: f64) -> bool {
        let (own, reach) = self.around.get().unwrap_or_else(|| self.ball());
        self.around.set(Some((own, reach)));
        is_apart((own - middle).length(), reach + radius)
    }

    /// Returns a ball around all parts of its body.
    fn ball(&self) -> (Point, f64) {
        let middle = self.end.middle;
        let balls = self.all_limbs().flatten().map(|limb| limb.part.ball());
        let reaches = balls.map(|(place, reach)| (place - middle).length() + reach);
        (middle, reaches.fold(0.0, f64::max))
    }

    /// Returns all shapes of it that only projectiles hit, in the same way.
    pub fn all_husks(&self) -> impl Iterator<Item = &Option<Limb>> {
        self.husk
            .iter()
            .chain(self.rest.iter().flat_map(|rest| &rest.husk))
    }

    /// Returns the parts of its body that it has, each with how it moves if it stops others.
    pub fn bodies(&self) -> impl Iterator<Item = (&Limb, Option<Blocker>)> {
        let rest = self
            .rest
            .iter()
            .flat_map(|rest| rest.limbs.iter().zip(rest.lumps));
        let all = self.limbs.iter().zip(self.lumps).chain(rest);
        all.filter_map(|(limb, body)| Some((limb.as_ref()?, body)))
    }

    /// Tells whether another one is in its team.
    pub fn is_mate(&self, other: &Self) -> bool {
        self.team != 0 && self.team == other.team
    }
}

/// What stops lines and characters on a map.
#[derive(Debug, Clone, Copy)]
pub struct Walls<'a> {
    /// What stops characters.
    pub bodies: &'a Obstacles,
    /// What stops both characters and shots, which is what keeps a bot from its target.
    pub blocks: &'a Obstacles,
    /// What nobody can see through.
    pub screens: &'a Obstacles,
    /// What has the type `WorldStatic`: props and cut blocks. Whole blocks have `WorldDynamic`.
    pub statics: &'a Obstacles,
}

/// Tells whether nothing is between two places for a line that asks for the triangles of meshes, so that nothing is full for it.
fn is_open(obstacles: &Obstacles, from: Point, to: Point) -> bool {
    !obstacles.stops_look(from, to - from)
}

impl Walls<'_> {
    /// Tells whether a line that asks for triangles gets from one place to another (0x1410a4b10).
    pub fn is_free(&self, from: Point, to: Point) -> bool {
        is_open(self.blocks, from, to)
    }

    /// Tells whether a line gets from one place to another that asks for simple bodies, as those of explosions do.
    pub fn lets_through(&self, from: Point, to: Point) -> bool {
        self.blocks.line(from, to - from).is_none()
    }

    /// Tells whether there is room to stand up (0x1410747b0).
    pub fn has_room(&self, from: Point, to: Point) -> bool {
        self.screens.line(from, to - from).is_none()
    }

    /// Returns where a line between two places meets something of the type `WorldStatic`, for the pose in the air (0x142d2bfa0 with the first type
    /// of objects). It asks for simple bodies.
    pub fn meets(&self, from: Point, to: Point) -> Option<Point> {
        let way = to - from;
        self.statics
            .line(from, way)
            .map(|(far, _)| from + way * far)
    }

    /// Tells whether something can be seen from another place.
    pub fn is_clear(&self, from: Point, to: Point) -> bool {
        is_open(self.screens, from, to)
    }

    /// Tells whether a bot sees somebody from a place: the middle of the body, or its top if it is near.
    pub fn sees(&self, from: Point, seen: &Seen) -> bool {
        let middle = seen.end.middle;
        let top = middle + Point::new(0.0, 0.0, seen.capsule.half);
        is_open(self.screens, from, middle)
            || (middle - from).length() <= SIMULATION.arena_sight.near
                && is_open(self.screens, from, top)
    }
}

/// A bot among others that chooses a target, and that aims at it.
pub struct Around<'b> {
    /// What stops lines.
    pub walls: Walls<'b>,
    /// All characters.
    pub all: &'b [Seen],
    /// The number of the bot.
    pub index: usize,
    /// Whether it has a waypoint and follows nobody instead.
    pub leads: bool,
    /// How it aims.
    pub aim: &'b mut Aim,
    /// What it knows to aim.
    pub eyes: Eyes,
    /// Where it looks.
    pub view: [f64; 3],
}

/// Lets a bot know its target for its aim.
pub fn face(eyes: &mut Eyes, all: &[Seen], [index, target]: [usize; 2]) {
    let other = &all[target];
    eyes.target = Some(other.end);
    eyes.is_foe = !all[index].is_mate(other);
}

impl Company for Around<'_> {
    fn count(&self) -> usize {
        self.all.len()
    }

    fn own(&self) -> Own {
        let own = &self.all[self.index];
        Own {
            is_alive: own.lives,
            is_hidden: own.is_hidden,
            has_team: own.team != 0,
            leads: self.leads,
        }
    }

    fn other(&self, index: usize) -> Other {
        let (own, other) = (&self.all[self.index], &self.all[index]);
        let from = own.end.middle + Point::new(0.0, 0.0, SIMULATION.arena_sight.eyes);
        Other {
            is_self: index == self.index,
            is_mate: own.is_mate(other),
            lives: other.lives,
            is_hidden: other.is_hidden || other.is_gone,
            is_targetable: other.is_targetable && !other.is_gone,
            away: (other.end.middle - from).length(),
            is_seen: self.walls.sees(from, other),
        }
    }

    fn is_free(&self, index: usize) -> bool {
        let [own, other] = [self.index, index].map(|index| self.all[index].end.middle);
        self.walls.is_free(own, other)
    }

    fn take(&mut self, index: usize, dice: &mut Dice) {
        face(&mut self.eyes, self.all, [self.index, index]);
        self.aim.take(&self.eyes, &mut self.view, dice);
    }
}
