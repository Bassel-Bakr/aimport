//! How a bot of Aimbeast moves as a capsule (docs/app.md). The movement component moves it after the time lines that already run and before
//! anything else of its frame happens, which counts from the next frame on.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::super::crowd::Blocker;
use super::super::feet::Feet;
use super::super::reels::Squat;
use super::{Actor, Cue, Done, Height};
use crate::SIMULATION;
use geometry::space::Point;
use physics::PHYSICS;
use physics::jet::{Burner, Jet};
use physics::obstacles::Capsule;
use physics::walls::Rule;

impl<R: Rule> Actor<'_, R> {
    /// Moves as a capsule from now on, if its game does that. The same body may have walked at the end of its last life.
    pub(super) fn step_up(&mut self, has_walked: Option<bool>) {
        let hitbox = self.hitbox();
        let gait = self.manner.gait.as_ref();
        self.run.feet = gait.map(|gait| Feet::new(hitbox, PHYSICS.ground.peaks, gait.jump));
        let blank = gait.map(|gait| gait.blank);
        let has_walked =
            has_walked.unwrap_or_else(|| blank.is_some_and(|blank| self.run.has_lain(blank)));
        let up = self.up();
        if let Some(feet) = &mut self.run.feet {
            feet.has_walked = Some(has_walked);
            feet.lean(up);
        }
    }

    /// Tells it about the others that it cannot move through, which are bots with collisions, and the player if it has them itself. All of
    /// them are on the channel `Pawn`, which only bots without collisions ignore (`LoadBotModel` in `AB_M_BOT` 10292 to 10346).
    pub(super) fn meet_all(&mut self, others: impl Iterator<Item = Blocker>) {
        let guest = self.guest().map(|body| {
            Blocker::from(body)
                .moving(self.pace)
                .drifting(self.drift)
                .turning(Point::new(0.0, 0.0, self.spin))
        });
        let is_solid = self.is_solid;
        let all = others.chain(guest).filter(|_| is_solid);
        if let Some(feet) = &mut self.run.feet {
            feet.meet(all);
        }
    }

    /// Returns one of the others that it has touched in its last frame, of those that it was told about.
    pub fn pushed(&self, number: usize) -> Option<usize> {
        let feet = self.run.feet.as_ref()?;
        feet.pushes(SIMULATION.zones_acts.touch_level).nth(number)
    }

    /// Hears what it has touched in its movement, after all that it has come to there has done what it does (0x142bac582 and 0x142bac609 before
    /// 0x142bac76d).
    pub(crate) fn touch(&mut self, now: f64) {
        let level = SIMULATION.zones_acts.touch_level;
        if self
            .run
            .feet
            .as_ref()
            .is_some_and(|feet| feet.has_met(level))
        {
            self.nudge(now);
        }
    }

    /// Hears that somebody else has touched it, and answers at once (`Event1ComponentHit` 98702).
    pub fn nudge(&mut self, now: f64) {
        self.acts.hear(Cue::Touch, now);
        self.answer(now);
    }

    /// Moves for a frame. Its controller turns it before what carries it takes it along (0x1429ff9da), as far as some others leave room for that. After
    /// that, the last launch counts (0x1429ffac8). Each time that it reaches a floor, it does what that lets it do before it goes on.
    pub(super) fn march(&mut self, others: &[Capsule], now: f64) {
        self.heat_up();
        let most = self.manner.hops.map(|hops| hops.most);
        self.run.spring(
            most.or(self.manner.gait.as_ref().map(|gait| gait.jumps))
                .unwrap_or(1),
        );
        self.bow(now);
        let way = self.steer(now);
        let front = self.facing();
        self.carrier = self.run.ride(others);
        let front = self.facing_along(front);
        self.faced = Some(front);
        let up = self.run.lean.up(front[0]);
        if let Some(feet) = &mut self.run.feet {
            feet.lean(up);
            feet.look(self.run.view.unwrap_or(front)[0], self.run.beat);
        }
        self.run.blast();
        let mut landing = self.run.tread(&self.movement, way);
        let mut has_landed = false;
        while let Some(rest) = landing {
            let falls = self.falls;
            self.reach_floor(now);
            has_landed = self.falls == falls;
            landing = self.run.go_on(&self.movement, way, rest);
        }
        self.stood = self.run.climb.stands;
        if has_landed {
            let hops = self.manner.hops.as_ref();
            self.hopper.land(
                hops,
                self.run.spring.count,
                (now + self.run.beat, self.run.beat),
                &mut self.chances.height,
            );
        }
    }

    /// Does what it does as it reaches a floor, before it begins to walk there. A new speed counts for the rest of its frame, but a launch only for the
    /// next one, with the level speed of this moment (0x142a04a46, 0x142b413a0).
    fn reach_floor(&mut self, now: f64) {
        self.acts.hear(Cue::Land, now);
        self.answer(now);
    }

    /// Lets its jetpack push it and brakes what falls too fast, after its movement and all that came of that (`ReceiveTick` in `AB_M_BOT`).
    pub(crate) fn tick(&mut self, now: f64) {
        if self.run.feet.is_none() {
            return;
        }
        self.blaze(now);
        self.brake_fall();
    }

    /// Lets the time line of its jetpack run for a frame before its body moves, which has another control in the air while it is on (`Update Jetpack Air
    /// Control`, 105811 in `AB_M_BOT`).
    fn heat_up(&mut self) {
        if let (Height::Lifted(jet), Some(burner)) = (self.manner.height, &mut self.burner) {
            burner.lead(&jet, self.run.frame);
            let control = jet.control.filter(|_| burner.is_on());
            self.movement.air_control =
                control.unwrap_or(self.role.bot.character.movement.air_control);
        }
    }

    /// Tells whether its time lines run before anybody moves, which is so for a body that moves as a capsule by itself.
    pub(super) fn is_ahead(&self) -> bool {
        self.run.feet.is_some() && self.role.path.is_none() && self.role.bot.approach.is_none()
    }

    /// Lets the time lines of its size, its crouch and its flight run for a frame of its body, before anybody moves. In the game, the movement waits for the
    /// controller, while nothing holds up the time lines of the same group (0x142bf2720, 0x143073d30, 0x14306bca0 and 0x1411e1ac0). So a flight that takes a part of
    /// the speed of the bot already does so in the movement of the same frame (`FlyUp/Down_TL__UpdateFunc` 78569 in `AB_M_BOT`).
    pub(crate) fn change_ahead(&mut self, now: f64) {
        if !self.is_ahead() {
            return;
        }
        let frame = self.run.beat * self.haste();
        let goes = self.squat.as_ref().is_some_and(Squat::runs);
        if let Some(squat) = &mut self.squat {
            squat.lead(false);
        }
        self.grow(frame);
        self.squat(frame);
        if let Some(squat) = &mut self.squat {
            squat.rest();
        }
        if let Some(squat) = &mut self.squat {
            squat.lead(goes);
        }
        self.fit(now + self.run.beat);
        if self.decides() {
            self.flap_anew(now + self.run.beat);
        }
    }

    /// Begins the time until its jetpack starts, if it has one that has not done so yet (`InitFlySystem` 4278 in `AB_M_BOT`).
    pub(super) fn fire_up(&mut self) {
        if let Height::Lifted(jet) = self.manner.height {
            let dice = &mut self.chances.height;
            self.burner
                .get_or_insert_with(|| Burner::new(&jet, 0.0, self.run.beat, dice));
        }
    }

    /// Lets its jetpack ask for a speed up, brake its fall or start close to the floor at the end of its movement, before what falls too fast is braked
    /// (`Jetpack Apply Force` 104793 and `Jetpack Braking` 8052 in `AB_M_BOT`).
    fn blaze(&mut self, now: f64) {
        let Height::Lifted(jet) = self.manner.height else {
            return;
        };
        let [room, above] = [self.legroom(), self.headroom()];
        let below = if self.stood {
            0.0
        } else {
            room.max(f64::MIN_POSITIVE)
        };
        let dice = &mut self.chances.height;
        let burner = self
            .burner
            .get_or_insert_with(|| Burner::new(&jet, now, self.run.beat, dice));
        let (times, speed) = ([now + self.run.beat, self.run.frame], self.run.climb.speed);
        let boost = burner.push(
            &raise(&jet, room - below),
            ([below, above], self.stood),
            speed,
            times,
            dice,
        );
        self.run.climb.speed = boost.speed;
        if let Some(up) = boost.launch {
            let Point { x, y, .. } = self.run.speed();
            self.run.send(Point::new(x, y, up));
        }
        self.jump_up(boost.jumps, &jet, now);
    }

    /// Lets its jetpack try to start, or to stop, because the timer for that is over.
    pub(super) fn end_blaze(&mut self, starts: bool, now: f64) {
        let (Height::Lifted(jet), Some(burner)) = (self.manner.height, &mut self.burner) else {
            return;
        };
        let dice = &mut self.chances.height;
        if starts {
            let jumps = burner.try_to_start(&jet, self.stood, now, dice);
            self.jump_up(jumps, &jet, now);
        } else {
            burner.try_to_stop(&jet, now, dice);
        }
    }

    /// Lets the force of its jetpack grow at the end of the frame in which that has started.
    pub(super) fn warm(&mut self) {
        if let (Height::Lifted(jet), Some(burner)) = (self.manner.height, &mut self.burner) {
            burner.grow(&jet, self.run.frame);
        }
    }

    /// Jumps before its jetpack starts, if that wants it and there is room for it (`Jump In Air` in `AB_M_BOT`).
    fn jump_up(&mut self, jumps: bool, jet: &Jet, now: f64) {
        let hop = jet.jump.filter(|hop| jumps && self.headroom() >= hop.room);
        if let Some(hop) = hop {
            self.perform(Done::Push(hop.speed), now);
        }
    }

    /// Returns how much room there is on a line down from the lower end of its target (`Check Floor Clearance` 75 to 539 in `AB_M_BOT`).
    fn legroom(&self) -> f64 {
        let obstacles = self.run.traveler.obstacles;
        let way = obstacles.way(self.middle(), Point::new(0.0, 0.0, -1.0));
        let low = self.marks().ends[0];
        let far = way.map_or(SIMULATION.zones.endless, |way| (way - low).max(0.0));
        far.min(self.guest_way(low, Point::new(0.0, 0.0, -1.0)))
    }
}

/// Returns a jetpack for feet that have so much less room below them than the target. Without a least room to the floor, it stays without one
/// (`Check Floor Clearance` 0).
fn raise(jet: &Jet, room: f64) -> Jet {
    let [floor, ceiling] = jet.clearances;
    let floor = if floor == 0.0 { 0.0 } else { floor - room };
    Jet {
        clearances: [floor, ceiling],
        ..*jet
    }
}
