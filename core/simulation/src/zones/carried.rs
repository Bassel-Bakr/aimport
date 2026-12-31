//! What a bot keeps over its lives in a game that uses the same one again (docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::acts::{Heard, MOST};
use super::agenda::Queue;
use super::bursts::Bursts;
use super::hops::{Hopper, Hops};
use super::legs::Legs;
use super::reels::Squat;
use super::takes::Take;
use super::tries::{Tried, Tries};
use super::wings::Wings;
use geometry::space::Point;
use logic::beats::Delay as Beat;
use physics::heights::dice::Dice;
use physics::jet::{Burner, Jet};

/// What a new life takes over from the last one in the same slot (`Reset Bot Variables` and `Disable Bot` in `AB_M_BOT`).
#[derive(Debug, Clone)]
pub struct Carried {
    /// Seconds of a frame of the game.
    pub beat: f64,
    /// The number of the kind that the bot was.
    pub kind: usize,
    /// When it died, in the time of the game.
    pub died: f64,
    /// How old it was then.
    pub age: f64,
    /// The number of the frame in which it died, and whether that was after the steps of all actors: by a timer.
    pub frame: (u64, bool),
    /// Where it wanted to go then (`NextMovementPosition`).
    pub goal: Point,
    /// How long it has been dead.
    pub pause: f64,
    /// Whether it comes back as the same kind, so that its settings are not read again.
    pub is_same: bool,
    /// How it walked.
    pub legs: Option<Legs>,
    /// How it flew.
    pub wings: Option<Wings>,
    /// Its jetpack, with its settings.
    pub burner: Option<(Jet, Burner)>,
    /// The timer for its jumps, with their settings.
    pub hops: Option<(Hops, Hopper)>,
    /// How often it had jumped since it walked.
    pub count: u32,
    /// How far the last way of its target went up, if that flies only by events (`NextFlyDistance`).
    pub flown: f64,
    /// How much room there was above it, and the speed up of its jumps in the air if that is enough.
    pub above: (f64, Option<f64>),
    /// Whether it stood on the ground when it died.
    pub stood: bool,
    /// The number of the pattern that chance last found.
    pub found: usize,
    /// Its speed as a multiple of its own one, if something has set it after its way down or up last moved.
    pub pace: Option<f64>,
    /// The delays after a touch that go on into its next life.
    pub touches: [Beat; MOST],
    /// When it moves again after each of its events has stopped it while it died.
    pub resumes: [f64; MOST],
    /// When the timers of its events end that have ended its life themselves, and so run on (AB_M_BOT 95747).
    pub ticks: [f64; MOST],
    /// The size that its changes had given it, as a multiple of its own one (`CurrentSizeMultiplier`).
    pub scale: f64,
    /// The parts of the middle of its body and of its speed that the last pattern left it while it crouched.
    pub low: [f64; 2],
    /// The part of its speed that it keeps at the end of its way down, with its own settings.
    pub lowest: f64,
    /// How it goes down and up. The measures of its body are whole sizes here, not parts of its own one.
    pub squat: Option<Squat>,
    /// How fast its time went, which its way down and up still follows.
    pub haste: f64,
    /// The speed that it had when it died.
    pub speed: Point,
    /// The speed with which its next life begins instead of its own, if something has pushed it since it died.
    pub shoved: Option<Point>,
    /// When that was, in the time of the game, or when it last died.
    pub pushed: f64,
    /// Its looping timers.
    pub tries: Option<Tries>,
    /// Its blinks and leaps, if they go on since its death.
    pub bursts: Option<Bursts>,
    /// Its place in a recorded movement, if a delay of that still waits.
    pub take: Option<Take>,
    /// The list of its delays, in which those that still wait keep their places.
    pub(crate) queue: Queue,
    /// What its events have answered to in its lives, and answer to in the next one too.
    pub heard: Heard,
    /// How many lives it has had.
    pub lives: u32,
}

impl Carried {
    /// Tells whether its behavior tree and the bot itself take a step in a frame in which it appears by a timer. Both have been off since the last life,
    /// and nothing steps twice in a frame. A death ends the steps of the bot at once, but the tree only notices it with its next one (0x14337b740,
    /// 0x14337c1e0, 0x143073d6b).
    pub fn steps(&self, frame: u64) -> [bool; 2] {
        let (died, is_late) = self.frame;
        let frames = frame.saturating_sub(died);
        [frames > u64::from(is_late), frames > 0]
    }

    /// Lets the time until the next life pass, for a bot of a kind. What has begun since its death goes on meanwhile and can still change its speed. Where a spawner uses
    /// the dead bot again, that has done all of this itself, and no time is left.
    pub fn rest(&mut self, kind: usize, now: f64, dice: &mut Dice) {
        let time = now - self.died;
        self.is_same = self.kind == kind;
        let (over, birth) = (self.age + time, self.died - self.age);
        let mut last = self.age;
        let mut moment = self.next(last);
        while moment <= over {
            self.bow(moment - last);
            self.go_on(moment, birth + moment, dice);
            self.bow(self.beat);
            if let Some(squat) = &mut self.squat {
                squat.rest();
            }
            last = moment;
            moment = self.next(moment);
        }
        self.bow(over - last);
        if let Some(squat) = &mut self.squat {
            squat.rest();
        }
        if let Some(legs) = &mut self.legs {
            legs.pass(over);
        }
        if let Some(wings) = &mut self.wings {
            wings.pass(over);
        }
        if let Some(tries) = &mut self.tries {
            tries.appear(over, dice);
        }
        self.hops = self.hops.map(|(hops, hopper)| (hops, hopper.since(over)));
        self.resumes = self.resumes.map(|it| it - over);
        self.pause += time;
        (self.died, self.age) = (now, 0.0);
    }

    /// Returns when one of its timers ends next, which is at least a frame after a moment.
    fn next(&self, moment: f64) -> f64 {
        let legs = self.legs.as_ref().map_or(f64::INFINITY, Legs::next);
        let wings = self.wings.as_ref().map_or(f64::INFINITY, Wings::next);
        let tries = self.tries.as_ref().map_or(f64::INFINITY, Tries::next);
        let resumes = self.resumes.into_iter().fold(f64::INFINITY, f64::min);
        let hops = self.hops.as_ref().map_or(f64::INFINITY, |(_, hopper)| {
            let waits = hopper.delayed().iter().any(Option::is_some);
            if waits { moment } else { hopper.due() }
        });
        legs.min(wings)
            .min(tries)
            .min(resumes)
            .min(hops)
            .max(moment + self.beat)
    }

    /// Lets the time line of a crouch run for a time that has begun since its death, if it has not done so yet. The next life is built
    /// with its whole height (`LoadBotModel` 6351 in `AB_M_BOT`).
    fn bow(&mut self, time: f64) {
        if time <= 0.0 {
            return;
        }
        let share = self
            .squat
            .as_mut()
            .and_then(|squat| squat.step(time * self.haste));
        if let Some(share) = share {
            self.pace = Some(1.0 + (self.lowest - 1.0) * share);
        }
    }

    /// Lets its timers run at a moment at which it is dead, which is also given in the time of the game.
    fn go_on(&mut self, moment: f64, now: f64, dice: &mut Dice) {
        if let Some(legs) = &mut self.legs {
            legs.rest(moment, dice);
        }
        if let Some(wings) = &mut self.wings {
            wings.rest(moment, dice);
        }
        for resumes in self.resumes.iter_mut().filter(|it| **it <= moment) {
            *resumes = f64::INFINITY;
            self.pace = Some(1.0);
        }
        if let Some((hops, hopper)) = &mut self.hops {
            let times = (moment, self.beat);
            if hopper.count_down(self.beat).contains(&true) {
                hopper.begin(Some(hops), self.count, times, dice);
            }
            if hopper.wants(hops, (self.count, self.stood), self.above.0, times, dice) {
                hopper.jump();
            }
        }
        let tried = self.tries.as_mut().map(|tries| tries.step(moment, dice));
        self.answer(tried.unwrap_or_default(), now);
        if let Some(tries) = self
            .tries
            .as_mut()
            .filter(|_| tried.is_some_and(|tried| tried.jumps))
        {
            tries.count(moment, dice);
        }
    }

    /// Does what its looping timers and their delays have led to at a time of the game.
    fn answer(&mut self, tried: Tried, now: f64) {
        let is_low = self.tries.as_ref().is_some_and(Tries::is_low);
        if let Some(squat) = self.squat.as_mut().filter(|_| tried.bends) {
            squat.go(is_low);
        }
        if tried.stops || tried.moves {
            self.pace = Some(if tried.moves { 1.0 } else { 0.0 });
        }
        if tried.jumps {
            self.leap(now);
        }
    }

    /// Jumps in the air at a time of the game at which it is dead. Its body does not move then, but keeps that until its next life, which begins with it, unless a
    /// shot has pushed it later (`Jump In Air` 7860 in `AB_M_BOT`, 0x1429fd730).
    pub fn leap(&mut self, at: f64) {
        if let Some(up) = self.above.1.filter(|_| at > self.pushed) {
            self.shoved = Some(Point::new(self.speed.x, self.speed.y, up));
        }
    }

    /// Gets a speed for its next life at a time of the game, which takes the place of the last one (0x1429fd730).
    pub fn launch(&mut self, speed: Point, at: f64) {
        (self.shoved, self.pushed) = (Some(speed), self.pushed.max(at));
    }
}
