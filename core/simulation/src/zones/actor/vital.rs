//! The health of a bot, and what its events ask for that is no movement.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::{Actor, Height};
use crate::stage::posture;
use crate::zones::acts::{Cue, Done, Wish};
use crate::zones::agenda::Others;
use crate::zones::carried::Carried;
use crate::zones::gait::Gait;
use crate::zones::glide::Glide;
use crate::zones::reels::Squat;
use crate::zones::role::Role;
use crate::zones::run::mended;
use contracts::scenario::profiles::{Head, Hitbox, Shape};
use geometry::space::{Point, Rotation};
use physics::jet::Burner;
use physics::walls::Rule;
use std::sync::Arc;

impl<'a, R: Rule> Actor<'a, R> {
    /// Tells whether something can take its health away.
    pub fn is_mortal(&self) -> bool {
        !self.role.bot.character.invincible
    }

    /// Tells whether it has another health than its whole one. Steps of its health do nothing before that, even if they take some away
    /// (AB_M_BOT `HealthRegen` 62293).
    pub fn is_hurt(&self) -> bool {
        self.run.health as f32 != self.role.bot.character.health as f32
    }

    /// Changes its health, and tells whether none is left. That alone does not kill it, but the next hit does (AB_M_BOT
    /// `HealthRegen` 62293, `UPDATE HEALTH` 34869).
    pub fn mend(&mut self, amount: f64) -> bool {
        let left = mended(self.run.health, amount, self.role.bot.character.health);
        self.run.health = left.max(f64::MIN_POSITIVE);
        left <= 0.0
    }

    /// Returns where the middle of its target is, and its shape with its size now.
    pub(crate) fn target(&self) -> (Point, Hitbox) {
        let (middle, [wide, tall]) = self.seen();
        let hitbox = self.hitbox();
        let hitbox = Hitbox {
            shape: hitbox.shape,
            radius: hitbox.radius * wide,
            height: hitbox.height * tall,
            head: hitbox.head.map(|head| {
                let radius = head.radius * self.heads[0] * wide / self.build[0];
                let gap = (head.offset - head.radius) * self.raised();
                Head {
                    radius,
                    offset: gap + radius,
                }
            }),
            only_headshots: hitbox.only_headshots,
        };
        (middle, hitbox)
    }

    /// Returns how far the box that it shows reaches ahead and to the sides from its middle, with its size now (AB_M_BOT 2867 and 8192).
    pub(crate) fn sides(&self) -> [f64; 2] {
        let ahead = self.hitbox().radius * self.size[0] / f64::midpoint(1.0, self.aside);
        [ahead, ahead * self.aside]
    }

    /// Returns how the shape that it shows is turned (`Scene::turns`), if somebody can see that because it is a box or leans.
    pub(crate) fn posture(&self) -> Option<[f32; 5]> {
        let is_seen = self.hitbox().shape == Shape::Box || self.run.lean.is_aslant();
        is_seen.then(|| posture(self.turned(), self.aside / f64::midpoint(1.0, self.aside)))
    }

    /// Returns how much further its head is above the top of its body than at first. The game multiplies this way by the size of the bot,
    /// and the body that the head hangs on does that once more (AB_M_BOT `Update Bot Size By Multiplier` 831 and 1391 to 1484).
    pub(super) fn raised(&self) -> f64 {
        self.size[0] * self.size[0] / self.build[0]
    }

    /// Returns where its shots begin, if that is at the top of its body and so far above it.
    pub(crate) fn muzzle(&self, [top, gap]: [f64; 2]) -> Point {
        let (middle, _) = self.seen();
        middle + self.up() * (top * self.size[1] + gap * self.raised())
    }

    /// Returns how it is turned.
    pub(crate) fn turned(&self) -> Rotation {
        let [front, _] = self.front();
        let lean = self.run.lean;
        Rotation::standing(lean.ahead(front), lean.up(front))
    }

    /// Returns the direction from its feet to its head.
    pub(super) fn up(&self) -> Point {
        self.axes().map_or(Point::new(0.0, 0.0, 1.0), |[_, up]| up)
    }

    /// Returns its directions ahead and up, if it leans.
    pub(super) fn axes(&self) -> Option<[Point; 2]> {
        let lean = self.run.lean;
        lean.is_aslant().then(|| {
            let [front, _] = self.front();
            [lean.ahead(front), lean.up(front)]
        })
    }

    /// Lets its events do at once what they do because it goes away. A new speed does not stay after that, but a jump is for its next life (AB_M_BOT 6600,
    /// 51222, 1431).
    pub fn part(&mut self, cue: Cue, now: f64) {
        self.acts.hear(cue, now);
        self.conclude(now);
    }

    /// Lives without a file, as its last life has left it: with the health and the size of that and without gravity. Nothing begins its timers and events, so only what
    /// has begun since its death leads it on (AB_M_BOT `Respawn Bot At Location & Initiate` 722 to 1114, `Load Bot Config` 34, `Disable Bot` 434 to 1031).
    pub fn hollow(&mut self, last: &Actor<R>, carried: &Carried) {
        self.is_hollow = true;
        self.run.health = last.run.health;
        self.movement.gravity = 0.0;
        self.acts.unbind(carried.ticks);
        let (walk, flight) = (&mut self.chances.walk, &mut self.chances.flight);
        self.legs = carried.legs.as_ref().map(|legs| legs.revived(0.0, walk));
        let wings = self.manner.wings.as_deref().zip(carried.wings.as_ref());
        self.wings = wings.map(|(wings, last)| wings.revived(last, 0.0, flight));
        (self.bursts, self.take) = (self.manner.bursts.as_deref().cloned(), None);
        let (beat, haste) = (self.manner.beat, self.haste());
        if let Some(wings) = &mut self.wings {
            wings.keep_time(beat);
            wings.hasten(haste);
        }
        self.bursts
            .iter_mut()
            .for_each(|bursts| bursts.keep_time(beat));
        if let Some((bursts, last)) = self.bursts.as_mut().zip(carried.bursts.as_ref()) {
            bursts.go_on_from(last);
        }
        self.share_order();
        self.burner = self.burner.take().map(Burner::idle);
        if self.burner.is_none() && matches!(self.manner.height, Height::Lifted(_)) {
            self.manner.height = Height::Kept;
        }
        if let Some((hops, hopper)) = carried.hops {
            (self.manner.hops, self.hopper) = (Some(hops), hopper);
        }
        self.manner.growth = None;
        self.glide = Glide::after(carried.flown);
        self.hurry();
        (self.scale, self.build, self.trunk) = (last.scale, last.build, last.trunk);
        (self.ends, self.aside, self.heads) = (last.ends, last.aside, last.heads);
        self.fit(0.0);
    }

    /// Gets the body of another kind at an age, because its game has only read that before a try to let it appear has failed (`LoadBotModel` 5477 and 1442 in `AB_M_BOT`). It can
    /// already be decided how wide that is and how long its middle part.
    pub fn dress_as(&mut self, guise: &'a Role<'a>, build: Option<[f64; 2]>, now: f64) {
        let own = (self.manners)(guise.bot, None);
        if let (Some(gait), Some(other)) = (&self.manner.gait, own.gait) {
            let gait = Gait {
                build: other.build,
                ..(**gait).clone()
            };
            self.manner.gait = Some(Arc::new(gait));
        }
        self.guise = Some(guise);
        self.dress(build, self.scale);
        self.fit(now);
    }

    /// Returns the size that its changes have given it, as a multiple of its own one.
    pub(crate) fn scale(&self) -> f64 {
        self.scale
    }

    /// Tells whether it lives without a file.
    pub fn is_hollow(&self) -> bool {
        self.is_hollow
    }

    /// Dies at an age, and lets its events do what they do then, unless one of these has already ended all that waits. A new speed or a jump that comes after that is for its next
    /// life (`Disable Bot` in `AB_M_BOT`, 0x1429fd730).
    pub fn depart(&mut self, now: f64) {
        self.fallen = None;
        if self.falls == 0 {
            self.end_all(None, now);
        }
        self.falls = self.falls.saturating_sub(1);
        self.acts.die();
    }

    /// Lets the act with a number come that answers to a spawn, although it is dead already.
    pub(crate) fn spawn_dead(&mut self, number: usize, now: f64) {
        self.acts.begin(number, now);
        self.conclude(now);
    }

    /// Lets a frame pass for what has begun since its death: the time of its place, a blink, a crouch and all delays. Others tell which of theirs wait and are over.
    pub(crate) fn pass_dead(&mut self, others: Others) {
        self.goal.begin_frame(self.run.beat);
        self.squat(self.run.beat * self.haste());
        self.squat.iter_mut().for_each(Squat::rest);
        self.pass_dead_delays(others);
        self.goal.end_frame();
    }

    /// Tells whether one of its delays waits, or a blink goes on.
    pub(crate) fn is_waiting(&self) -> bool {
        self.delayed().iter().any(Option::is_some)
    }

    /// Returns the next event after another one that notices that it has died, of those that the game has bound before the spawner or after it.
    pub fn mourner(&self, last: (u32, usize), is_early: bool) -> Option<(u32, usize)> {
        self.acts.mourner(last, is_early)
    }

    /// Lets such an event notice that, and returns what it asks for.
    pub fn mourn(&mut self, mourner: (u32, usize), now: f64) -> Option<Wish> {
        let count = self.acts.asks();
        self.acts.mourn(mourner, now);
        self.conclude(now);
        self.acts.asked_after(count)
    }

    /// Tells whether it dies once more because of such an event, which takes its life ([`crate::zones::acts::Acts::dies_again`]).
    pub fn dies_again(&mut self, (_, number): (u32, usize)) -> bool {
        self.acts.dies_again(number, self.is_mortal())
    }

    /// Tells whether its events for its death always end the run.
    pub fn always_ends(&self) -> bool {
        self.acts.always_ends()
    }

    /// Does what it is time for at the end of its life. A jump is for its next one.
    fn conclude(&mut self, now: f64) {
        let stands = self.run.climb.stands;
        while let Some(done) = self.next_act(now, stands) {
            self.keep(done, now);
        }
    }

    /// Keeps a jump for its next life, and notes that it takes the opposite direction.
    fn keep(&mut self, done: Done, now: f64) {
        match done {
            Done::Push(speed) => {
                let Point { x, y, .. } = self.pace_now();
                self.run.send(Point::new(x, y, speed));
            }
            Done::Turn(_) => self.perform(done, now),
            _ => {}
        }
    }

    /// Takes the next thing that its events have asked for without a timer.
    pub fn asked(&mut self) -> Option<Wish> {
        self.acts.asked()
    }

    /// Takes the next thing that its events have asked for because of the timer of the event with a number.
    pub fn rung(&mut self, number: usize) -> Option<Wish> {
        self.acts.rung(number)
    }

    /// Lets the timer of the event with a number go on after that has ended its life.
    pub fn wind(&mut self, number: usize, now: f64) {
        self.acts.wind(number, now);
    }

    /// Does what is left of what it has heard, although it is dead.
    pub fn stir(&mut self, now: f64) {
        self.conclude(now);
    }

    /// Lets the timer of the event with a number come while it is dead. A jump is for its next life.
    pub(crate) fn ring_dead(&mut self, number: usize, now: f64) {
        let (stands, above) = (self.run.climb.stands, self.headroom());
        if let Some(done) = self.acts.ring(number, now, stands, above) {
            self.keep(done, now);
        }
        self.conclude(now);
    }
}
