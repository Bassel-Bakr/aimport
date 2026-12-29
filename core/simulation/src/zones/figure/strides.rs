//! Moves a character as a capsule among all that is solid for it, as the engine of KovaaKs does it (0x142b3c470).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::leaper::Leaper;
use super::{Figure, Mind};
use crate::SIMULATION;
use crate::growth::part;
use crate::zones::crowd::Blocker;
use geometry::maths::Maths;
use geometry::mesh::Placement;
use geometry::space::Point;
use geometry::turns::{exact, quaternion};
use physics::PHYSICS;
use physics::ground::{Air, Gait, Legs, Meeting, Mode, Soaring, Walker, Way, body};
use physics::obstacles::{Capsule, Form, Solids, Trunk, kept};

/// What a character knows about its way among solids.
#[derive(Debug)]
pub(super) struct Strides {
    /// Its capsule.
    walker: Walker,
    /// The radius of its capsule, and half of its height, as they are written for it.
    pub(super) size: [f64; 2],
    /// The speed that it had as its keys last acted, while somebody could see and touch it (offset 4727 of the Blueprint `FPSCharacter`).
    pub(super) last: Point,
    /// The bodies of others that it cannot move through.
    pub(super) others: Vec<Capsule>,
    /// These with how they move.
    bodies: Vec<Blocker>,
    /// The bodies with flat sides that it cannot move through, and then places for more.
    trunks: Vec<Trunk>,
    /// How many of these there are now.
    full: usize,
    /// Whether it moves through all others.
    pub(super) is_loose: bool,
    /// The directions out of the sides that stopped it in its last frame.
    pub(super) bumps: Vec<Point>,
    /// All that it met then.
    pub(super) met: Vec<Meeting>,
    /// Where it met others in all of its own frames that were over in the last frame of its game.
    clashes: Vec<Meeting>,
    /// The ways that it went in the last frame of its game.
    pub(super) ways: Vec<Way>,
    /// Whether it began to walk while nothing could touch it, so that it has not looked for a floor yet.
    is_lost: bool,
}

impl Strides {
    /// Returns those of a character that has not moved yet.
    pub(super) fn new(middle: Point) -> Self {
        let size = SIMULATION.zones_figure.first_size;
        Self {
            walker: Walker::new(Capsule::upright(middle, size)),
            size,
            last: Point::default(),
            others: Vec::new(),
            bodies: Vec::new(),
            trunks: Vec::new(),
            full: 0,
            is_loose: false,
            bumps: Vec::new(),
            met: Vec::new(),
            clashes: Vec::new(),
            ways: Vec::new(),
            is_lost: false,
        }
    }

    /// Takes over the others that it cannot move through, before it meets anything in a frame.
    pub(super) fn meet(&mut self, others: impl Iterator<Item = Blocker>) {
        self.clashes.clear();
        self.bodies.clear();
        self.bodies.extend(others);
        self.others.clear();
        self.others
            .extend(self.bodies.iter().copied().map(Capsule::from));
    }

    /// Takes over the bodies with flat sides that it cannot move through, each with its form, its place and how it moves. Their numbers come after those of
    /// the round ones.
    pub(super) fn meet_trunks<'a>(
        &mut self,
        trunks: impl Iterator<Item = (Form<'a>, Placement, Blocker)>,
    ) {
        self.full = 0;
        for (form, place, body) in trunks {
            self.bodies.extend([body]);
            if self.full == self.trunks.len() {
                self.trunks.extend([form.trunk()]);
            }
            self.trunks[self.full].put(&form, &place);
            self.full += 1;
        }
    }

    /// Returns the bodies of others that it cannot move through.
    pub(super) fn all_others(&self) -> (&[Capsule], &[Trunk]) {
        (&self.others, &self.trunks[..self.full])
    }

    /// Returns the speed that it has after it met something. Who bounces off walls gets the speed that it had as its keys last acted, seen in
    /// the mirror of that, unless it stands (0x14106fd70).
    pub(super) fn speed_after(&self, met: Option<&Meeting>, bounces: bool) -> Point {
        let bounce = met.filter(|_| bounces && self.walker.mode != Mode::Walking);
        bounce.map_or(self.walker.speed, |met| self.mirrored(met.normal))
    }

    /// Returns the speed that it had as its keys last acted, seen in the mirror of a side with this direction out of it.
    fn mirrored(&self, out: Point) -> Point {
        self.last - out * (2.0 * self.last.dot(out))
    }

    /// Returns what rounding has added to its speed in the game since it last moved.
    pub(super) fn slip(&self) -> Point {
        self.walker.slip()
    }

    /// Forgets the floor below it.
    pub(super) fn forget(&mut self) {
        self.walker.floor = None;
    }

    /// Returns the direction out of the floor that carries it.
    pub(super) fn out(&self) -> Option<Point> {
        let floor = self.walker.floor.filter(|floor| floor.walks);
        floor.map(|floor| floor.hit.side)
    }
}

impl Figure<'_> {
    /// Returns its capsule in the size that it has now, with which it looks for floors and for room (0x142b1b630). It leans with its body as it
    /// moves (0x141043640, 0x142b4b790, 0x142b79190, 0x141044200 and 0x142b3e4b0), but not as it looks for a floor (0x142b372b0).
    pub fn capsule(&self) -> Capsule {
        let ([radius, half], [width, height]) = (self.strides.size, self.scale);
        let capsule = Capsule::upright(self.run.middle(), [radius * width, half * height]);
        if self.is_aslant() {
            let axis = self.tilted(capsule.axis);
            return Capsule {
                axis,
                turn: Some(self.turn()),
                ..capsule
            };
        }
        let turn = kept(quaternion([0.0, self.mind.front() as f32, 0.0]));
        Capsule {
            turn: Some(exact(turn)),
            ..capsule
        }
    }

    /// Returns the body of its capsule, which is what others meet.
    pub fn body(&self) -> Capsule {
        body(self.capsule(), self.build())
    }

    /// Returns how wide and how high that body is, compared to its capsule (0x142e8a520).
    fn build(&self) -> [f64; 2] {
        std::array::from_fn(|axis| part(self.grown[axis], self.scale[axis]))
    }

    /// Has its feet where they were before it became another bot, whose middle and half of whose height are given. The game does not count here
    /// that it has another size. If it does not fly along its view, it walks from then on, also in the air: It loses its speed up or down there
    /// unless it keeps that as it lands (0x1410717e0, 0x141073510 and 0x141043d50).
    pub(super) fn stand_anew(&mut self, middle: Point, before: f64) {
        let [_, half] = self.strides.size;
        let up = Point::new(0.0, 0.0, half - before);
        self.run.put(middle + up);
        let soars = self.soars();
        let climb = &mut self.run.climb;
        if soars || climb.stands {
            return;
        }
        climb.stands = true;
        if !self.movement.rules.keeps_fall {
            climb.speed = 0.0;
        }
        self.strides.forget();
        self.strides.is_lost = true;
    }

    /// Walks from now on in a new life, also in the air, unless it flies along its view. The game looks for a floor at once, but finds none
    /// while nothing can touch the character, and keeps it walking until somebody can see it. Then it looks as far down as the character can
    /// step, and puts it on what it finds. Without a floor there, it begins to fall without any time left for that in this frame (0x1410458c0,
    /// 0x142b36920, 0x142b3f7f0 and 0x142b4b030).
    pub(super) fn begin_to_walk(&mut self) {
        let walks = !self.soars();
        self.run.climb.stands = walks;
        self.strides.forget();
        self.strides.is_lost = walks;
        self.mind.feel_ground(walks);
    }

    /// Walks from now on where everything can already touch it, after it had no way of moving. So it knows its floor before it moves
    /// (0x1410392f0 and 0x141043d50).
    pub(super) fn walk_again(&mut self) {
        let climb = &mut self.run.climb;
        climb.stands = true;
        if !self.movement.rules.keeps_fall {
            climb.speed = 0.0;
        }
        self.strides.forget();
        self.strides.is_lost = false;
        self.mind.feel_ground(true);
    }

    /// Tells whether it goes on standing if it is put to a place at once among the bodies of others: if a floor carried it before, one is near
    /// there, and it has no speed up (0x142b3be40). Who has just begun to stand first looks for the floor where it was. Who has not looked for one
    /// yet is on none.
    pub(super) fn stands_at(&mut self, place: Point) -> bool {
        let is_lost = std::mem::take(&mut self.strides.is_lost);
        let (capsule, build, speed) = (self.capsule(), self.build(), self.run.speed());
        let is_solid = !self.is_recalled();
        let is_loose = self.strides.is_loose;
        let gait = self.gait();
        let Strides {
            walker,
            others,
            trunks,
            full,
            bumps,
            met,
            ways,
            ..
        } = &mut self.strides;
        let mut solids = Solids {
            obstacles: self.run.traveler.obstacles,
            others,
            trunks: &trunks[..*full],
            is_solid,
            is_loose,
            bumps,
            met,
            ways,
            without: None,
        };
        (walker.capsule, walker.speed, walker.mode) = (capsule, speed, Mode::Walking);
        walker.build = build;
        if walker.floor.is_none() && !is_lost {
            walker.settle(&gait, &mut solids);
        }
        let is_carried = walker
            .floor
            .is_some_and(|floor| floor.walks && floor.hit.other.is_none());
        walker.capsule = Capsule {
            middle: place,
            ..capsule
        };
        is_carried && walker.jump(&gait, &solids)
    }

    /// Returns how its capsule moves now.
    fn mode(&self) -> Mode {
        match (
            self.soars() && self.movement.flight.is_some(),
            self.run.climb.stands,
        ) {
            (true, _) => Mode::Flying,
            (false, true) => Mode::Walking,
            (false, false) => Mode::Falling,
        }
    }

    /// Tells whether a floor carries it where it is, if somebody can see it and it moves as a capsule (0x141044070).
    pub(super) fn finds_floor(&mut self) -> Option<bool> {
        if self.is_hidden() || !self.movement.rules.sweeps {
            return None;
        }
        let (capsule, mode, gait) = (self.capsule(), self.mode(), self.gait());
        let is_loose = self.strides.is_loose;
        let Strides {
            walker,
            others,
            trunks,
            full,
            bumps,
            met,
            ways,
            ..
        } = &mut self.strides;
        let solids = Solids {
            obstacles: self.run.traveler.obstacles,
            others,
            trunks: &trunks[..*full],
            is_solid: true,
            is_loose,
            bumps,
            met,
            ways,
            without: None,
        };
        (walker.capsule, walker.mode) = (capsule, mode);
        Some(walker.is_carried(&gait, &solids))
    }

    /// Moves by itself again after a recording: It walks if a floor carries it and falls if none does, also if it flew along its view before.
    /// If it already moved that way, nothing changes, and it knows the same floor as before the recording (0x141044070, 0x142b46a60
    /// and 0x141043d50).
    pub(super) fn resume(&mut self, stands: bool) {
        let mode = if stands { Mode::Walking } else { Mode::Falling };
        if self.mode() == mode {
            return;
        }
        if self.soars() {
            self.movement.flight = None;
        }
        let climb = &mut self.run.climb;
        climb.stands = stands;
        if stands && !self.movement.rules.keeps_fall {
            climb.speed = 0.0;
        }
        self.strides.forget();
        self.strides.is_lost = false;
    }

    /// Returns where it met others in the last frame of its game, one after the other.
    pub fn clash(&self, place: usize) -> Option<Meeting> {
        self.strides.clashes.get(place).copied()
    }

    /// Notices a hit, and tells whether it has got on the ground or left it since its keys last did something (0x14106fd70).
    fn feel_hit(&mut self) -> bool {
        let has_changed = self.run.climb.stands != self.stood;
        self.is_shaken |= has_changed;
        has_changed
    }

    /// Tells once whether a hit has shaken it with which it got on the ground or left it (0x14106fd70).
    pub fn is_shaken(&mut self) -> bool {
        std::mem::take(&mut self.is_shaken)
    }

    /// Notices that somebody else has run into it. That does the same as a hit of its own: It may bounce, and may get slower (0x14106fd70 and
    /// 0x142b5ed80).
    pub fn be_hit(&mut self, meeting: &Meeting) {
        let run = &mut self.run;
        if self.movement.bounces && !run.climb.stands {
            let speed = self.strides.mirrored(meeting.normal);
            run.body.speed = [speed.x, speed.y];
            run.climb.speed = speed.z;
        }
        if self.feel_hit() {
            self.run.body.be_hit(&self.movement);
        }
    }

    /// Returns how it walks.
    fn gait(&self) -> Gait {
        let least = self.movement.steepest_slope.to_radians().cosine();
        Gait::new(self.movement.step_height, least)
    }

    /// Returns the speed to which jumps and launches add theirs. Who keeps its speed as it lands has the one along the last floor on which it
    /// walked, without a part of its speed down (0x141042b60).
    pub(super) fn kept_speed(&self) -> Point {
        let rules = &self.movement.rules;
        if !(rules.sweeps && rules.keeps_fall) {
            return self.speed();
        }
        let mut speed = self.strides.walker.along;
        if speed.z < 0.0 && rules.ramp_jump > 0.0 {
            speed.z *= 1.0 - rules.ramp_jump;
        }
        speed
    }

    /// Uses its keys for up and down if it flies with speeds of its own for them, as the game does each time that it asks for the jump key: after
    /// it has moved and as that key goes down, for the length of a frame of the game. Who leaves the floor by its key for up is launched with its
    /// level speed in its next frame, unless its speed up has friction. That takes the place of what a jump pad has just given it. Pushes and
    /// launches that come later still count. With friction, its key for up lets it fall at once, also if it had no way of moving (0x14106c810,
    /// 0x141060b10 and 0x1410620e0).
    pub(super) fn use_wings(&mut self, now: f64) {
        let flight = self.movement.flight.filter(|flight| flight.whole.is_none());
        let Some(flight) = flight.filter(|_| self.movement.rules.sweeps) else {
            return;
        };
        let kept = self.kept_speed();
        let [is_pulled, leaves] = self
            .run
            .climb
            .wing(&flight, self.run.beat, now, &mut self.dice);
        self.is_light |= !is_pulled;
        let [rises, _] = self.run.climb.holds(&self.movement, now);
        self.is_dead &= flight.restarts || !rises;
        if leaves && flight.restarts {
            self.run.climb.stands = true;
            self.throw(Point::new(kept.x, kept.y, flight.start));
        }
    }

    /// Gets the speed up that pushes and launches give it, and returns what the air does to it then (0x142b3c470 and 0x141042fa0).
    fn rise_up(&mut self) -> Air {
        let (climb, movement) = (&mut self.run.climb, &self.movement);
        if let Some(([up, away], [x, y])) = climb.thrown.as_mut().zip(self.tossed) {
            let speed = Point::new(x, y, *up);
            *away = self
                .strides
                .out()
                .map_or(f64::INFINITY, |out| speed.dot(out));
        }
        climb.heave(movement);
        climb.take_off();
        let most = PHYSICS.heights.fastest_fall;
        Air {
            pull: movement.gravity,
            fastest: movement.fall_speed.unwrap_or(most).min(most),
            is_light: self.is_light,
            keeps_fall: movement.rules.keeps_fall,
            skips_landing: movement.rules.skips_landing,
            peaks: 0,
        }
    }

    /// Moves for one of its own frames, where its keys lead it along these directions ahead and to the right, or along its view while it flies
    /// that way, with where its keys for jumping and crouching lead it. While nobody can touch it, nothing is in its way: It does not move if it
    /// walks, and falls through everything (0x142b3f7f0 and 0x141044200).
    pub(super) fn sweep(
        &mut self,
        (keys, front): ([f64; 2], [[f64; 2]; 2]),
        view: Option<(f64, [[f64; 3]; 3])>,
    ) {
        let mut air = self.rise_up();
        self.be_urged();
        self.prepare();
        let is_solid = !self.is_hidden();
        let is_lost = is_solid && std::mem::take(&mut self.strides.is_lost);
        let soaring = self.soaring(keys, view);
        let (capsule, build, speed) = (self.capsule(), self.build(), self.run.speed());
        let is_loose = self.strides.is_loose;
        let is_player = matches!(self.mind, Mind::Player(_));
        let gait = self.gait();
        let (run, movement) = (&mut self.run, &self.movement);
        let Strides {
            walker,
            others,
            trunks,
            full,
            bodies,
            bumps,
            met,
            ways,
            ..
        } = &mut self.strides;
        let (others, bodies) = (&*others, &*bodies);
        bumps.clear();
        met.clear();
        (walker.capsule, walker.build, walker.speed) = (capsule, build, speed);
        (walker.is_player, walker.was_put) = (is_player, false);
        let mut solids = Solids {
            obstacles: run.traveler.obstacles,
            others,
            trunks: &trunks[..*full],
            is_solid,
            is_loose,
            bumps,
            met,
            ways,
            without: None,
        };
        run.body.follow(movement, keys);
        let leap = run.climb.next_jump(movement, &mut self.dice);
        let legs = Legs {
            body: &mut run.body,
            movement,
            keys,
            front,
            soaring,
            control: run.climb.control.unwrap_or(movement.air_control),
        };
        let mut legs = Leaper {
            legs,
            leap,
            dice: &mut self.dice,
            bodies,
        };
        if is_solid && !is_lost && walker.mode == Mode::Walking && walker.floor.is_none() {
            walker.stand(&gait, &mut solids, &mut legs);
        }
        let has_landed = walker.act((&gait, &mut air), &mut solids, &mut legs, run.frame);
        self.is_light = air.is_light;
        let is_put = walker.was_put && walker.capsule.middle != capsule.middle;
        self.arrive(has_landed);
        if is_put {
            self.be_put();
        }
    }

    /// Lets its capsule know how it moves now.
    fn prepare(&mut self) {
        let mode = self.mode();
        let walker = &mut self.strides.walker;
        walker.mode = mode;
        if walker.mode != Mode::Walking {
            walker.floor = None;
            self.strides.is_lost = false;
        }
    }

    /// Returns how it flies along its view, if it does that.
    fn soaring(&self, keys: [f64; 2], view: Option<(f64, [[f64; 3]; 3])>) -> Option<Soaring> {
        let whole = self.movement.flight.and_then(|flight| flight.whole)?;
        view.map(|(up, view)| Soaring {
            whole,
            keys: [keys[0], keys[1], up],
            view,
        })
    }

    /// Is where its capsule has got to in a frame. Who bounces off walls does that off the last thing that it met.
    fn arrive(&mut self, has_landed: bool) {
        let out = self.strides.out();
        let clashes = self
            .strides
            .met
            .iter()
            .filter(|meeting| meeting.other.is_some());
        self.strides.clashes.extend(clashes);
        let speed = self
            .strides
            .speed_after(self.strides.met.last(), self.movement.bounces);
        let Strides { walker, met, .. } = &self.strides;
        let stands = walker.mode == Mode::Walking;
        let run = &mut self.run;
        run.shift(walker.capsule.middle);
        run.body.speed = [speed.x, speed.y];
        run.body.wanted = [walker.wanted.x, walker.wanted.y];
        run.out = out.unwrap_or(Point::new(0.0, 0.0, 1.0));
        (run.climb.speed, run.climb.wanted) = (speed.z, walker.wanted.z);
        run.climb.stands = stands;
        let hits = has_landed || !met.is_empty();
        let is_shaken = hits && self.feel_hit();
        self.run.body.finish(&self.movement, is_shaken);
    }
}
