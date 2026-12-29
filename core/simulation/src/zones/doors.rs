//! The launch pads and teleporters of a map, which all characters use together (`LaunchPad` and `Teleporter` of Aimbeast).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Run;
use super::lean::Lean;
use super::passing::Things;
use contracts::scenario::map::{Effect, Exit, Gate, Map, Pad, Zone};
use geometry::gaps::gap;
use geometry::space::{Point, Rotation};
use logic::beats::Delay;
use physics::ground::Way;
use physics::heights::dice::Dice;
use physics::obstacles::{Capsule, sweep};

/// A box of a map that notices the bodies that touch it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trigger {
    /// Its middle.
    pub middle: Point,
    /// How it is turned.
    pub turn: Rotation,
    /// How far its sides are from its middle.
    pub sides: [f64; 3],
    /// Whether only its sides notice something, as those of a mesh do, and not what is wholly inside of it.
    pub is_hollow: bool,
}

impl Trigger {
    /// Returns the box of a launch pad or of a teleporter, which only notices others with its sides. Other zones have none.
    pub(crate) fn of(zone: &Zone) -> Option<Self> {
        let is_hollow = match zone.effect {
            Effect::Pad(_) => false,
            Effect::Gate(_) => true,
            _ => return None,
        };
        Some(Self {
            middle: zone.position,
            turn: zone.rotation,
            sides: zone.size.axes().map(|side| side.abs() / 2.0),
            is_hollow,
        })
    }

    /// Returns the middles of the round ends of a body, as seen from its own middle and turn.
    fn ends(&self, body: &Capsule) -> [Point; 2] {
        let back = self.turn.inverse();
        let straight = (body.half - body.radius).max(0.0);
        [-straight, straight].map(|up| back.apply(body.middle + body.axis * up - self.middle))
    }

    /// Returns its corners, as seen from its own middle and turn.
    fn corners(&self) -> [Point; 8] {
        let [x, y, z] = self.sides;
        std::array::from_fn(|corner| {
            let side = |bit: usize, side: f64| if corner >> bit & 1 == 0 { -side } else { side };
            Point::new(side(0, x), side(1, y), side(2, z))
        })
    }

    /// Tells whether a body with these ends and this radius is wholly inside without touching its sides, which a hollow one does not notice.
    fn is_lost(&self, ends: &[Point; 2], radius: f64) -> bool {
        let is_deep = |end: &Point| {
            let sides = end.axes().into_iter().zip(self.sides);
            sides
                .into_iter()
                .all(|(part, side)| part.abs() + radius <= side)
        };
        self.is_hollow && ends.iter().all(is_deep)
    }

    /// Tells whether a body touches it.
    pub fn touches(&self, body: &Capsule) -> bool {
        let ends = self.ends(body);
        !self.is_lost(&ends, body.radius) && gap(&ends, &self.corners()).length() < body.radius
    }

    /// Returns the part of a way after which its body comes to it. The sides of a mesh do not notice what comes from within
    /// (0x180101720 and 0x1800f8a80 in PhysX).
    pub fn first(&self, way: &Way) -> Option<f64> {
        let body = &way.capsule;
        let far = Point::from(self.sides).length() + body.half + body.radius + way.step.length();
        let start = self.ends(body);
        if (body.middle - self.middle).length() > far || self.is_lost(&start, body.radius) {
            return None;
        }
        if gap(&start, &self.corners()).length() <= body.radius {
            return Some(0.0);
        }
        let step = self.turn.inverse().apply(way.step);
        let ends = |step| start.map(|end| end + step);
        sweep(ends, &self.corners(), body.radius, step).map(|(part, _)| part)
    }
}

/// What a teleporter remembers, whoever uses it.
#[derive(Debug, Clone, Copy, Default)]
struct Door {
    /// Whether it is closed.
    is_closed: bool,
    /// Whether somebody went through it since the last one left its box.
    is_used: bool,
    /// The number of its next way out.
    turn: usize,
    /// The number that chance chose last.
    drawn: usize,
    /// The delay after which it opens again because somebody left its box.
    left: Delay,
    /// The number of the gate that it looked at last (`CurrentTeleport`).
    other: Option<usize>,
    /// The delay after which that opens again.
    out: Delay,
}

/// What all teleporters of a map remember. There is one for each zone of the map.
#[derive(Debug, Clone, Default)]
pub(crate) struct Doors(Vec<Door>);

impl Doors {
    /// Lets a frame pass for the delays after which teleporters open (`Teleporter` 854 to 904, 2076 and 3858). A teleporter has no frame of its own
    /// (0x142a405e3), so these end after all have moved and before the timers of a frame (0x142d604c9). One that somebody has gone through opens the one
    /// that it has looked at last, which can be another one than the way out if somebody has touched it since then (L23).
    pub(crate) fn pass(&mut self, frame: f64) {
        for index in 0..self.0.len() {
            let door = &mut self.0[index];
            if door.left.pass(frame) {
                (door.is_closed, door.is_used) = (false, false);
            }
            let is_over = door.out.pass(frame);
            if let Some(other) = door.other.filter(|_| is_over) {
                self.0[other].is_closed = false;
            }
        }
    }

    /// Makes room for all zones of a map at the first time.
    pub(crate) fn fit(&mut self, map: &Map) {
        if self.0.is_empty() {
            self.0.resize(map.zones.len(), Door::default());
        }
    }

    /// Notices that somebody has left the thing with a number, which opens a teleporter some time later (`Teleporter` 854 to 904).
    pub(crate) fn leave(&mut self, map: &Map, index: usize) {
        if let Some(Effect::Gate(gate)) = map.zones.get(index).map(|zone| zone.effect) {
            self.0[index].left.begin(gate.pause);
        }
    }

    /// Lets somebody touch a teleporter, which closes it, and returns the way out if it leads anywhere now. Otherwise it has looked at all others, up to the
    /// last one of the map (`Teleporter` 868 to 2131).
    fn enter<'a>(
        &mut self,
        index: usize,
        (gate, last): (Gate, Option<usize>),
        exits: &'a [Exit],
        dice: &mut Dice,
    ) -> Option<&'a Exit> {
        let door = &mut self.0[index];
        if std::mem::replace(&mut door.is_closed, true) {
            return None;
        }
        if gate.is_random && exits.iter().any(|exit| exit.gate.is_some()) {
            door.drawn = dice
                .weigh(exits.iter().map(|exit| exit.weight))
                .unwrap_or(door.drawn);
            door.turn = door.drawn;
        }
        door.other = last;
        let exit = exits.get(door.turn)?;
        let other = exit.gate?;
        if std::mem::replace(&mut door.is_used, true) {
            return None;
        }
        door.other = Some(other);
        self.0[other].is_closed = true;
        Some(exit)
    }
}

impl Run<'_> {
    /// Gets the speed of a launch pad instead of its own when it moves next (`LaunchPad` 1079 to 2248).
    pub(super) fn toss(&mut self, pad: Pad) {
        let speed = pad.speed([(); 3].map(|()| self.dice.roll()));
        self.fling(speed);
    }

    /// Goes through a teleporter with a number, and returns the speed that it gets there. The view stays as it is, also with `ResetRotation`: that only counts
    /// for `AB_B_T_C`, which is not the player of a scenario (`Teleporter` 1242 to 1309, `Main_GI` L1958). It stands upright from then on, unless its own step turns it back (`LockRotationOnSpawn?`, `AB_M_BOT` 59720), because the way out gives it no turn at
    /// all (`Teleporter` 1150). The way out may be blocked (0x142a4cd20 and 0x142d53320), and then it stays, but the teleporters close all the same. What carried it
    /// before does not any more, but what is below it there does (0x1429ff230). So the body looks along the x axis until its controller turns it again.
    pub(super) fn pass_through(
        &mut self,
        Things {
            doors,
            others,
            above,
            size,
            ..
        }: &mut Things,
        (index, gate): (usize, Gate),
    ) -> Option<Point> {
        let [first, count] = gate.exits;
        let map = self.traveler.map;
        let exits = &map.exits[first..first + count];
        let is_other = |number: &usize| {
            *number != index && matches!(map.zones[*number].effect, Effect::Gate(_))
        };
        let last = (0..map.zones.len()).rev().find(is_other);
        let exit = doors.enter(index, (gate, last), exits, &mut self.dice)?;
        let door = &mut doors.0[index];
        door.out.begin(gate.pause);
        let there = Capsule::upright(exit.place, *size);
        let free = self
            .traveler
            .obstacles
            .free_step(&there, (others, &[]), false)?;
        door.turn = if door.turn + 1 == count {
            0
        } else {
            door.turn + 1
        };
        let speed = gate.speed.unwrap_or_else(|| self.speed().length());
        let [ahead, _, _] = exit.rotation.axes();
        self.leaned.get_or_insert(self.lean);
        self.lean = Lean::default();
        self.feet.iter_mut().for_each(|feet| feet.lean(there.axis));
        self.face([1.0, 0.0]);
        self.put(exit.place + free - *above);
        self.rest();
        Some(ahead * speed)
    }
}
