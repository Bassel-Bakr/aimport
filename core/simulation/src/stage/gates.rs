//! The spawn points of a game that closes them around its bots (`AI_Spawn`, `AI_Spawner_Manager` `GetNextSpawnPoint`).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::{Living, Slot, Stage};
use crate::zones::gait::Build;
use crate::zones::hero::Hero;
use contracts::scenario::map::Area;
use contracts::scenario::profiles::Range;
use geometry::space::{Point, Rotation};
use geometry::turns::{exact, quaternion};
use logic::beats::ending;
use physics::obstacles::Capsule;
use physics::walls::Rule;

/// Where bots appear, and when no other one can appear there.
#[derive(Debug, Clone, Default)]
pub struct Gates {
    /// All spawn points of the map, in their order.
    pub points: Vec<Gate>,
    /// Where each kind of bot appears at each of these points.
    pub areas: Vec<Vec<Area>>,
    /// How each kind of bot is put at these points.
    pub fittings: Vec<Fitting>,
    /// The group of the points that each kind of bot uses.
    pub groups: Vec<i32>,
    /// Whether the points come one after the other, whatever their groups are.
    pub is_in_turn: bool,
    /// What closes them.
    pub closing: Closing,
    /// How far around a bot they close.
    pub reach: Reach,
    /// For how many seconds. Without a time, they stay closed.
    pub time: f64,
    /// The radius of the ball that marks a point.
    pub mark: f64,
    /// How close no body may be to a point.
    pub room: f64,
    /// Whether each of the points is at the ground (`AI_Spawn` 53 to 855).
    pub lows: Vec<bool>,
}

impl Gates {
    /// Returns the group of the points for the bot with a number, also if no bot has that. It is 0 behind the end of the list and before its begin (`Spawn AI` 3296).
    fn group_of(&self, number: i64) -> i32 {
        let place = usize::try_from(number).ok();
        let group = place.and_then(|place| self.groups.get(place));
        group.copied().unwrap_or_default()
    }
}

/// How a kind of bot is put at a point, and what it does where something else already is (`AdvancedActorTeleport` with `SpawnCollisionHandling`, `AB_M_BOT`
/// 5480, 0x140b70a60).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fitting {
    /// The radius of its body and half of its height with its usual size.
    pub body: [f64; 2],
    /// How large it is in each life, which is decided before it is put there (`AB_M_BOT` 5477).
    pub build: Build,
    /// The place that belongs to each of the points, where the game asks whether the middle of its body has room.
    pub places: Vec<Point>,
    /// Whether it appears half of its height above that, unless it has moved to a free place (0x140b70dc6, 0x140b70f6e, 0x140b70fc9).
    pub lifts: bool,
    /// Whether it asks for room at all.
    pub asks: bool,
    /// Whether it moves to a free place nearby.
    pub moves: bool,
    /// Whether it also appears if there is none.
    pub stays: bool,
}

impl Fitting {
    /// Returns the radius of a body and half of its height, for a build and a multiple of its size.
    fn body(&self, [wide, long]: [f64; 2], scale: f64) -> [f64; 2] {
        let [radius, half] = self.body;
        [
            radius * wide * scale,
            half * (long + self.build.round * wide) * scale,
        ]
    }

    /// Returns how far from its usual place a body with half of its height appears, for the step to a free place if there is one. Without
    /// any, it may not appear. Half of its height is only added if something lifts it, which can be another answer than that for its usual place.
    fn step(&self, free: Option<Point>, half: f64, lifts: bool) -> Option<Point> {
        let own = if self.lifts { self.body[1] } else { 0.0 };
        let way = self.way(free, if lifts { half } else { 0.0 })?;
        Some(way - Point::new(0.0, 0.0, own))
    }

    /// Returns how far from the place where the game asks for room the middle of a body appears that is lifted so far, for the step to a free place if there is one. Without any, it may
    /// not appear.
    fn way(&self, free: Option<Point>, lift: f64) -> Option<Point> {
        let raised = Point::new(0.0, 0.0, lift);
        match free.filter(|_| self.asks) {
            Some(step) if self.moves => Some(step),
            Some(step) if step == Point::default() => Some(raised),
            _ => self.stays.then_some(raised),
        }
    }
}

/// What a bot closes when it goes away, and also later if somebody asks for that while it is dead.
#[derive(Debug, Clone, Copy)]
pub(super) struct Grave {
    /// Where the middle of its target is.
    pub place: Point,
    /// How it is turned.
    pub turn: Rotation,
    /// The number of the spawn point that it closes with those around it, if its file is too old for closing those around itself (AB_M_BOT 7748).
    pub gate: Option<usize>,
}

/// How a bot appears at a point.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Entrance<'a> {
    /// The area of the point.
    pub area: &'a Area,
    /// The step from there.
    pub step: Point,
    /// How wide it is and how long its middle part is, as parts of its usual size.
    pub build: [f64; 2],
}

/// A spawn point for bots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gate {
    /// Where it is.
    pub place: Point,
    /// How it is turned.
    pub turn: Rotation,
    /// The group that it belongs to.
    pub group: i32,
}

/// What closes spawn points.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Closing {
    /// Nothing does.
    #[default]
    Nothing,
    /// A bot does when it appears and when it goes away.
    Bots,
    /// All bots that are there do before each one that appears, and a bot does when it goes away.
    Fresh,
    /// Only a bot that goes away does.
    Deaths,
    /// A bot does as long as it lives, and for a time after that.
    Lives,
}

/// How far spawn points close around a place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reach {
    /// In a ball with a radius.
    Ball(f64),
    /// The same for a shape that the game does not know. A bot that appears then closes only its own point (`DisableSpawn` 57 to 170 in `AI_Spawn`).
    Unknown(f64),
    /// In a box whose sides are so far away.
    Box([f64; 3]),
}

impl Default for Reach {
    /// Returns a ball without a size.
    fn default() -> Self {
        Self::Ball(0.0)
    }
}

impl Reach {
    /// Tells whether only the point itself closes as a bot appears, because it has no size or no known shape (`AI_Spawn` `DisableSpawn`).
    fn is_none(self) -> bool {
        match self {
            Self::Ball(radius) => radius == 0.0,
            Self::Unknown(_) => true,
            Self::Box(sides) => sides.into_iter().fold(f64::NEG_INFINITY, f64::max) == 0.0,
        }
    }

    /// Tells whether it touches the ball with a radius around a point if it is around a place and turned.
    fn touches(self, place: Point, turn: Rotation, point: Point, mark: f64) -> bool {
        let way = turn.inverse().apply(point - place);
        match self {
            Self::Ball(radius) | Self::Unknown(radius) => way.length() <= radius + mark,
            Self::Box([x, y, z]) => {
                let beside = |far: f64, side: f64| (far.abs() - side).max(0.0);
                let beside = Point::new(beside(way.x, x), beside(way.y, y), beside(way.z, z));
                beside.length() <= mark
            }
        }
    }
}

/// How a spawn point is at a moment.
#[derive(Debug, Clone, Copy)]
pub(super) struct Lock {
    /// Whether no bot can appear there.
    is_closed: bool,
    /// When it opens again by itself.
    pub(super) opens: f64,
    /// How many bots have closed it for their lives. A bot that goes away twice counts twice.
    bots: i64,
}

impl Lock {
    /// Closes it until a moment. Without one, it stays closed (`AI_Spawn` 986).
    fn close(&mut self, until: f64) {
        self.is_closed = true;
        self.opens = until;
    }

    /// Closes it for the life of a bot (`AI_Spawn` 1098).
    fn hold(&mut self) {
        self.is_closed = true;
        self.opens = f64::INFINITY;
        self.bots += 1;
    }

    /// Lets one of the bots go, and lets it open at a moment if that was the last one (AB_M_BOT `Disable Spawn` 339).
    fn release(&mut self, until: f64) {
        self.bots -= 1;
        if self.bots == 0 {
            self.opens = until;
        }
    }

    /// Opens it because its time is over (`AI_Spawn` 981).
    pub(super) fn open(&mut self) {
        *self = Self::default();
    }
}

impl Default for Lock {
    /// Returns a point that nothing has closed.
    fn default() -> Self {
        Self {
            is_closed: false,
            opens: f64::INFINITY,
            bots: 0,
        }
    }
}

/// What the last tries to find a spawn point have left. The game never clears it, so a try that finds none goes on with it (`GetNextSpawnPoint` 164 to 222
/// and 1139 to 1168, whose answer goes to the variable of the caller, 0x14150d89b to 0x14150d8e9).
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Search {
    /// The number of the last point if they come in turn (`LastSpawnIndex`).
    turn: Option<usize>,
    /// The number of the point that the game looks at now (`NextSpawn`).
    gate: usize,
    /// The kind and the point for which it last reckoned the place where a bot appears (`GroundPoint`).
    origin: [usize; 2],
    /// Whether a bot may appear there (`Choosed Spawner`).
    is_found: bool,
}

impl Search {
    /// Lets the points that come in turn begin with the first one again. All else stays as it is (`Start Spawning AI` 6530).
    pub(super) fn begin_anew(&mut self) {
        self.turn = None;
    }

    /// Notes a point for a kind of bot. A closed one is none. Without a bot, the last place and the last answer stay.
    fn note(&mut self, gate: usize, is_closed: bool, kind: Option<usize>) {
        self.gate = gate;
        if is_closed {
            self.is_found = false;
        } else if let Some(kind) = kind {
            (self.origin, self.is_found) = ([kind, gate], true);
        }
    }
}

/// A bot that has appeared without a file, because chance chose a number that belongs to none. Nobody sees it, and it takes a place among those that are
/// there (`LoadBotModel` 6506 to 6521 and `Load Bot Config` 5834 in AB_M_BOT).
#[derive(Debug, Clone, Copy)]
pub(super) struct Husk {
    /// The number of the spawn point that it closes with those around it.
    gate: usize,
    /// Its body.
    body: Capsule,
}

impl<'a, R: Rule> Stage<'a, R> {
    /// Returns the spawn points of the game.
    fn gates(&self) -> Option<&'a Gates> {
        self.customs.map(|customs| &customs.gates)
    }

    /// Returns the next point for a kind of bot (`GetNextSpawnPoint`). Chance chooses one of the open points of its group, or all points come in turn, and
    /// then nothing happens if the next one is closed. If a group has no open point, the last one stays, whatever
    /// its group is.
    pub(super) fn next_gate(
        &mut self,
        number: i64,
        kind: Option<usize>,
        now: f64,
    ) -> Option<usize> {
        let gates = self.gates()?;
        if gates.closing == Closing::Fresh {
            (0..self.spawned.len()).for_each(|place| self.shut(self.spawned[place], now));
        }
        if let Some(gate) = self.look(gates, number) {
            self.search.note(gate, self.locks[gate].is_closed, kind);
        }
        self.search.is_found.then_some(self.search.gate)
    }

    /// Returns the point at which the game looks for the bot with a number, if there is one.
    fn look(&mut self, gates: &Gates, number: i64) -> Option<usize> {
        if gates.is_in_turn {
            let last = gates.points.len().checked_sub(1)?;
            let next = self.search.turn.filter(|gate| *gate != last);
            self.search.turn = Some(next.map_or(0, |gate| gate + 1));
            return self.search.turn;
        }
        let group = gates.group_of(number);
        let locks = &self.locks;
        let points = gates.points.iter().zip(locks).enumerate();
        let open = points.filter(|(_, (gate, lock))| gate.group == group && !lock.is_closed);
        let number = self.dice.pick(open.clone().count());
        open.map(|(index, _)| index).nth(number)
    }

    /// Tells whether a point is closed or somebody is there, so that nobody appears at it (`Spawn AI` 4200).
    pub(super) fn is_taken(&self, point: usize) -> bool {
        let gates = self
            .gates()
            .filter(|gates| gates.closing != Closing::Nothing);
        gates.is_some_and(|gates| {
            self.locks[point].is_closed || self.is_occupied(gates, gates.points[point].place)
        })
    }

    /// Returns how a kind of bot appears at the place that was reckoned last, unless something is there that keeps it away. That place can be one for another
    /// kind, whose height above the ground counts then. One without a file never appears in the air (`Respawn Bot At Location & Initiate` 922). Each try draws its size anew, as a multiple of what the last life in its slot had in the end,
    /// or has now if it goes on. If there is no room, that size is all that this returns.
    pub(super) fn entrance(
        &mut self,
        index: usize,
        kind: usize,
        is_empty: bool,
    ) -> Result<Entrance<'a>, Option<[f64; 2]>> {
        let gates = self.gates().ok_or(None)?;
        let [other, point] = self.search.origin;
        let area = gates.areas.get(kind).and_then(|areas| areas.get(point));
        let area = area.ok_or(None)?;
        let fitting = gates.fittings.get(kind).ok_or(None)?;
        let role = self.roles[kind].as_ref().ok_or(None)?;
        let build = fitting.build.draw(&mut self.builds);
        let slot = &self.slots[index];
        let scale = match (&slot.bot, &slot.carried) {
            (Some(living), _) => living.actor.scale(),
            (None, carried) => carried.as_ref().map_or(1.0, |it| it.scale),
        };
        let [radius, half] = fitting.body(build, scale);
        let place = |fitting: &Fitting| fitting.places.get(point).copied();
        let middle = gates.fittings.get(other).and_then(place).ok_or(None)?;
        let own = place(fitting).ok_or(None)?;
        self.gather_bodies(Some(index), self.slots[index].bulk.is_solid);
        let axis = area.rotation.axes()[2];
        let [roll, pitch, yaw] = area.rotation.degrees();
        let turn = Some(exact(quaternion(
            [pitch, yaw, roll].map(|angle| angle as f32),
        )));
        let body = Capsule {
            middle,
            radius,
            half,
            axis,
            turn,
            coat: 0.0,
        };
        let free = fitting
            .asks
            .then(|| role.room(&body, &self.bodies))
            .flatten();
        let step = fitting.step(free, half, fitting.lifts || is_empty);
        let step = step.ok_or(Some(build))? + (middle - own);
        Ok(Entrance { area, step, build })
    }

    /// Tells whether the target of a bot that appears at the place that was reckoned last, so high above the middle of its area, begins at the ground
    /// (AB_M_BOT 366 to 3214).
    pub(super) fn begins_low(&self, kind: usize, height: f64) -> bool {
        let own = self.custom(kind).and_then(|custom| custom.begins_low);
        match own {
            Some(Range { min, max }) => (min..=max).contains(&height),
            None => self
                .gates()
                .and_then(|gates| gates.lows.get(self.search.origin[1]).copied())
                .unwrap_or(true),
        }
    }

    /// Lets the bot of a slot appear without a file in its first life. The class says nothing about its size, so that is 0 if it has not read the body of a file before
    /// (`Respawn Bot At Location & Initiate` 5472 to 5496). It also asks for room at its place, and tells whether it may appear (1442 to 1626 and 2658).
    pub(super) fn come_empty(&mut self, index: usize, gate: usize, now: f64) -> bool {
        let Some(gates) = self.gates() else {
            return false;
        };
        let [kind, point] = self.search.origin;
        let Some((fitting, role)) = gates.fittings.get(kind).zip(self.roles[kind].as_ref()) else {
            return false;
        };
        let Some(place) = fitting.places.get(point).copied() else {
            return false;
        };
        self.gather_bodies(Some(index), self.slots[index].bulk.is_solid);
        let turn = gates.points[point].turn.upright();
        let axis = turn.axes()[2];
        let guise = self.slots[index]
            .shell
            .guise
            .and_then(|kind| self.custom(kind));
        let [radius, half] = guise.map_or([0.0; 2], |custom| custom.body);
        let mut body = Capsule {
            middle: place,
            radius,
            half,
            axis,
            turn: Some(turn),
            coat: 0.0,
        };
        let free = fitting
            .asks
            .then(|| role.room(&body, &self.bodies))
            .flatten();
        let Some(way) = fitting.way(free, half) else {
            self.slots[index].fail(gate, None);
            return false;
        };
        body.middle = place + way;
        self.slots[index].husk = Some(Husk { gate, body });
        self.spawned.extend([index]);
        self.pool.retain(|other| *other != Some(index));
        self.close_behind(index, gate, now);
        true
    }

    /// Tells whether the body of a bot or of the player touches the ball around a point (`AI_Spawn` `IsAnyBotInRange?`). A bot has the size that it has
    /// now, also while it crouches (AB_M_BOT 7373 to 7416).
    fn is_occupied(&self, gates: &Gates, point: Point) -> bool {
        let is_near = |body: Capsule| {
            let way = point - body.middle;
            let long = (body.half - body.radius).max(0.0);
            let inside = body.axis * way.dot(body.axis).clamp(-long, long);
            (way - inside).length() <= body.radius + gates.room
        };
        let mut bots = self.slots.iter().filter_map(Slot::felt);
        let mut husks = self.slots.iter().filter_map(|slot| slot.husk);
        let body = |living: &Living<R>| Some(living.actor.trunk(self.custom(living.dress())?.body));
        bots.any(|living| body(living).is_some_and(is_near))
            || husks.any(|husk| is_near(husk.body))
            || self.guest.is_some_and(is_near)
    }

    /// Tells where the body of the player is, and whether the game has destroyed it.
    pub(crate) fn admit(&mut self, hero: &Hero) {
        self.is_deserted = hero.is_gone();
        self.guest = (!hero.is_lost()).then(|| hero.capsule());
    }

    /// Closes what a bot closes that has just appeared at a point (`Spawn AI` 3890 to 4776).
    pub(super) fn close_behind(&mut self, index: usize, point: usize, now: f64) {
        let Some(gates) = self.gates() else {
            return;
        };
        match gates.closing {
            Closing::Bots => self.close(gates, point, now),
            Closing::Lives => {
                let Gate { place, turn, .. } = gates.points[point];
                let mut held = std::mem::take(&mut self.slots[index].held);
                held.clear();
                let points = gates.points.iter().enumerate();
                held.extend(points.filter_map(|(other, gate)| {
                    let is_near = gates.reach.touches(place, turn, gate.place, gates.mark);
                    (other == point || is_near).then_some(other)
                }));
                held.iter().for_each(|held| self.locks[*held].hold());
                self.slots[index].held = held;
            }
            Closing::Nothing | Closing::Fresh | Closing::Deaths => {}
        }
    }

    /// Closes a point, and all others within its reach (`AI_Spawn` `DisableSpawn`).
    fn close(&mut self, gates: &Gates, point: usize, now: f64) {
        let Gate { place, turn, .. } = gates.points[point];
        self.locks[point].close(now + ending(gates.time, self.beat));
        if !gates.reach.is_none() {
            self.close_around(gates, place, turn, now);
        }
    }

    /// Closes all points within the reach of a place.
    fn close_around(&mut self, gates: &Gates, place: Point, turn: Rotation, now: f64) {
        let until = now + ending(gates.time, self.beat);
        for (lock, gate) in self.locks.iter_mut().zip(&gates.points) {
            if gates.reach.touches(place, turn, gate.place, gates.mark) {
                lock.close(until);
            }
        }
    }

    /// Returns what a bot closes where it is now, or where it died. One without a file counts as one from before version 1.4 (AB_M_BOT `Disable Spawn` 687).
    pub(super) fn grave(&self, index: usize) -> Option<Grave> {
        let slot = &self.slots[index];
        let Some(living) = &slot.bot else {
            return slot.grave;
        };
        let is_old =
            living.shell.is_blank || self.custom(living.kind).is_some_and(|custom| custom.is_old);
        Some(Grave {
            place: living.actor.middle(),
            turn: living.actor.turned(),
            gate: slot.gate.filter(|_| is_old),
        })
    }

    /// Closes what a bot closes that goes away, or that is asked to before another one appears. A dead one can be asked to as well, and then lets go of
    /// the points of its last life once more (AB_M_BOT `Disable Spawn` 7723 to 7789).
    pub(super) fn shut(&mut self, index: usize, now: f64) {
        let now = now.max(self.until);
        let gates = self
            .gates()
            .filter(|gates| gates.closing != Closing::Nothing);
        let (Some(gates), false) = (gates, self.slots[index].is_lost) else {
            return;
        };
        let slot = &self.slots[index];
        if gates.closing == Closing::Lives && !slot.held.is_empty() {
            for held in &slot.held {
                self.locks[*held].release(now + ending(gates.time, self.beat));
            }
            return;
        }
        if let Some(husk) = slot.husk {
            self.close(gates, husk.gate, now);
            return;
        }
        match self.grave(index) {
            Some(Grave {
                gate: Some(gate), ..
            }) => self.close(gates, gate, now),
            Some(Grave { place, turn, .. }) => self.close_around(gates, place, turn, now),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests;
