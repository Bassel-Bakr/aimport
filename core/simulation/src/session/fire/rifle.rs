//! Bots that shoot at the player by the rules of their game (AB_M_BOT 0 to 2207, 95857).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Fire;
use crate::SIMULATION;
use crate::session::shapes::{Form, faces};
use crate::stage::customs::{Pull, Rifle};
use crate::stage::{Stage, numbers};
use crate::zones::agenda::{ARMED, Other};
use crate::zones::hero::Hero;
use contracts::run::Shot;
use geometry::space::Point;
use logic::beats::{Delay, Since, ending};
use physics::walls::Rule;
use std::array::from_fn;

/// What a bot does with its rifle.
#[derive(Debug, Clone, Copy)]
pub(super) struct Trigger {
    /// The number of the bot, or 0 for a dead one.
    number: u64,
    /// How many bots the game had made for its place. A new one begins its bursts anew.
    made: u32,
    /// The number of the last kind that it was which had a rifle. It keeps that until it gets another one (`Load Bot Config` 14096).
    kind: Option<usize>,
    /// When it is pulled next.
    next: f64,
    /// Shots that are left.
    ammo: f64,
    /// The delay after which it is full again, while it is filled.
    fills: Delay,
    /// How many shots its burst has had. Nothing begins that count anew but the end of a burst (80 to 271).
    count: u32,
    /// Whether a burst goes on, so that a pull does nothing (29592).
    is_busy: bool,
    /// The delay after which that goes on.
    pause: Delay,
    /// Which delays of its weapon the bot was waiting for when a timer of this frame ended its life, in the order of [`Other`].
    stuck: [bool; ARMED],
}

impl Trigger {
    /// Belongs to no bot.
    pub(super) fn of_nobody() -> Self {
        Self {
            number: 0,
            made: 0,
            kind: None,
            next: f64::INFINITY,
            ammo: 0.0,
            fills: Delay::default(),
            count: 0,
            is_busy: false,
            pause: Delay::default(),
            stuck: [false; ARMED],
        }
    }

    /// Forgets what it waits for, because the bot has died (`Disable Bot` 636).
    fn die(&mut self) {
        (self.number, self.next) = (0, f64::INFINITY);
        (self.fills, self.pause) = (Delay::default(), Delay::default());
    }

    /// Begins the next life of the bot, which can pull it at once (`Reset Shooting` 103926). What has begun while it was dead goes on.
    fn appear(&mut self, number: u64) {
        (self.number, self.is_busy) = (number, false);
    }

    /// Takes the rifle of a kind.
    fn take(&mut self, kind: usize, rifle: &Rifle) {
        (self.kind, self.ammo) = (Some(kind), rifle.ammo);
    }

    /// Returns how many shots come from a pull. It does nothing if something is between the bot and the player.
    fn pull(&mut self, rifle: &Rifle, (now, beat): (f64, f64), is_open: impl Fn() -> bool) -> u32 {
        self.next = now + ending(rifle.interval, beat);
        if !is_open() {
            return 0;
        }
        match rifle.pull {
            Pull::Volley(count) => count,
            Pull::Burst if self.is_busy => 0,
            Pull::Burst => {
                self.is_busy = true;
                self.go_on(rifle.burst)
            }
        }
    }

    /// Goes on with a burst, and returns how many shots come from it now. It ends after the pause that follows its last one (80 to 341).
    fn go_on(&mut self, (most, pause): (u32, f64)) -> u32 {
        self.count += 1;
        if self.count > most {
            (self.count, self.is_busy) = (0, false);
            return 0;
        }
        self.pause.begin(pause);
        1
    }

    /// Gives back some shots after a kill (`OnBotKilledPlayer` 96328).
    fn refill(&mut self, rifle: &Rifle) {
        if rifle.refill > 0.0 {
            self.ammo = (self.ammo + rifle.refill).min(rifle.ammo).max(0.0);
        }
    }
}

impl Fire<'_> {
    /// Tells which delays of the weapon of a bot wait, and since when, in the order of [`Other`].
    pub(crate) fn delayed(&self, index: usize) -> [Since; ARMED] {
        let Trigger { pause, fills, .. } = &self.triggers[index];
        [pause.since(), fills.since(), self.slows[index].since()]
    }

    /// Notices which bots have died, and forgets what their weapons still wait for (AB_M_BOT `Disable Bot` 636).
    pub(crate) fn mourn<R: Rule>(&mut self, stage: &Stage<R>) {
        for ((trigger, slow), slot) in self
            .triggers
            .iter_mut()
            .zip(&mut self.slows)
            .zip(&stage.slots)
        {
            let number = slot.bot.as_ref().map(|bot| bot.number);
            if trigger.made != slot.made() {
                *trigger = Trigger {
                    made: slot.made(),
                    ..Trigger::of_nobody()
                };
                *slow = Delay::default();
            }
            if trigger.number != 0 && number != Some(trigger.number) {
                if slot.is_stuck() {
                    let (waits, stuck) = (
                        [trigger.pause.waits(), trigger.fills.waits(), slow.waits()],
                        trigger.stuck,
                    );
                    trigger.stuck = from_fn(|delay| stuck[delay] || waits[delay]);
                }
                trigger.die();
                *slow = Delay::default();
            }
        }
    }

    /// Forgets the delays of a weapon that were asked for while the same ones of the last life were still in their list (0x142a14d55).
    pub(crate) fn free(&mut self, index: usize) {
        let trigger = &mut self.triggers[index];
        let stuck = std::mem::take(&mut trigger.stuck);
        let delays = [
            &mut trigger.pause,
            &mut trigger.fills,
            &mut self.slows[index],
        ];
        delays
            .into_iter()
            .zip(stuck)
            .filter(|it| it.1)
            .for_each(|(delay, _)| *delay = Delay::default());
    }

    /// Lets a frame pass for these delays, and tells which of them are over. What begins after a death goes on although the bot is dead (0x142d572c0).
    pub(crate) fn count_down<R: Rule>(&mut self, stage: &Stage<R>, index: usize) -> [bool; ARMED] {
        self.mourn(stage);
        let frame = self.beat;
        let Trigger { pause, fills, .. } = &mut self.triggers[index];
        [
            pause.pass(frame),
            fills.pass(frame),
            self.slows[index].pass(frame),
        ]
    }

    /// Does what the weapon of a bot has waited for with one of these delays: it shoots once more, it is full again, or the player is as fast as before (L51, L160 to
    /// L163, AB_M_BOT 96613 and L790). A dead bot does not shoot, but its burst goes on (326 to 341).
    pub(crate) fn go_on_after<R: Rule>(
        &mut self,
        stage: &mut Stage<R>,
        (index, delay): (usize, usize),
        hero: &mut Hero,
    ) {
        self.mourn(stage);
        if delay == Other::Slow as usize {
            return hero.slow(None);
        }
        let own = self.triggers[index]
            .kind
            .and_then(|kind| stage.custom(kind)?.rifle.as_ref());
        let Some(rifle) = own else {
            return;
        };
        let trigger = &mut self.triggers[index];
        if delay == Other::Refill as usize {
            trigger.ammo = rifle.ammo;
            return;
        }
        let count = trigger.go_on(rifle.burst);
        let bot = stage.slots[index].bot.as_ref();
        let from = bot.map(|bot| bot.actor.muzzle(rifle.muzzle));
        if let Some(from) = from.filter(|_| count > 0) {
            self.fire(rifle, (stage, index, from), hero);
        }
    }

    /// Lets the new balls of the bots fly after everybody has moved, and all of them notice the player if something has moved the player into one since then. All of
    /// that comes before the timers of the frame.
    pub fn pass<R: Rule>(&mut self, stage: &mut Stage<R>, hero: &mut Hero) {
        self.fly(self.flown, stage, hero);
        self.collide(stage, hero);
        self.flown = self.balls.len();
    }

    /// Returns when the timer of the weapon of a bot ends.
    pub(crate) fn pulls<R: Rule>(&self, stage: &Stage<R>, index: usize) -> f64 {
        let own = rifle(stage, index).filter(|(number, ..)| self.triggers[index].number == *number);
        own.map_or(f64::INFINITY, |_| self.triggers[index].next)
    }

    /// Lets the bots pull their triggers that have just appeared, which they do at once (`InitializeBot` 72750). No shot comes from that and none is used up, because a bot only
    /// counts as alive after it (326, and `Respawn Bot At Location & Initiate` 1114, 1415, 2701 and 2736). The first shot of a burst counts among those of it, though (80).
    pub(crate) fn meet_new<R: Rule>(&mut self, stage: &Stage<R>, hero: &mut Hero, now: f64) {
        self.mourn(stage);
        for index in 0..stage.slots.len() {
            let trigger = &mut self.triggers[index];
            let new = stage.slots[index]
                .bot
                .as_ref()
                .filter(|bot| bot.number != trigger.number);
            let Some(bot) = new else {
                continue;
            };
            trigger.appear(bot.number);
            if let Some((_, rifle, _)) = rifle(stage, index) {
                trigger.take(bot.kind, rifle);
                self.squeeze(stage, index, hero, now);
            }
        }
    }

    /// Lets a bot with a rifle pull its trigger, and shoot by that.
    pub(crate) fn pull<R: Rule>(
        &mut self,
        stage: &mut Stage<R>,
        index: usize,
        hero: &mut Hero,
        now: f64,
    ) {
        let Some((_, rifle, from)) = rifle(stage, index) else {
            return;
        };
        for _ in 0..self.squeeze(stage, index, hero, now) {
            self.fire(rifle, (stage, index, from), hero);
        }
    }

    /// Lets a bot with a rifle pull its trigger, and returns how many shots come from that.
    fn squeeze<R: Rule>(&mut self, stage: &Stage<R>, index: usize, hero: &Hero, now: f64) -> u32 {
        let Some((_, rifle, from)) = rifle(stage, index) else {
            return 0;
        };
        let mut trigger = self.triggers[index];
        let way = (hero.place() - from).unit();
        let is_open = || self.look(stage, index, (from, way), hero).0.is_some();
        let count = trigger.pull(rifle, (now, self.beat), is_open);
        self.triggers[index] = trigger;
        count
    }

    /// Lets the balls of the timers of a frame fly, and returns the shots of the whole frame, also those of the balls.
    pub fn shots<R: Rule>(&mut self, stage: &mut Stage<R>, hero: &mut Hero) -> &mut Vec<Shot> {
        self.fly(self.flown, stage, hero);
        &mut self.shots
    }

    /// Fills the rifle of a bot that has killed the player by something else than a shot (AB_C_Trainer L2332, AB_M_BOT `OnBotKilledPlayer` 96328).
    pub(in crate::session) fn reward<R: Rule>(&mut self, stage: &Stage<R>, index: usize) {
        let own = rifle(stage, index).filter(|(number, ..)| self.triggers[index].number == *number);
        if let Some((_, rifle, _)) = own {
            self.triggers[index].refill(rifle);
        }
    }

    /// Returns how far a shot of a bot flies in a direction until a wall or another bot stops it. Each bot does that with the shape that it
    /// shows, turned as it is (AB_M_BOT `LoadBotModel` 9259 to 14857).
    fn stop<R: Rule>(&self, stage: &Stage<R>, own: usize, from: Point, way: Point) -> Option<f64> {
        let slots = stage.slots.iter().enumerate();
        let others = slots.filter(|(index, _)| *index != own);
        let others = others.filter_map(|(_, slot)| slot.bot.as_ref());
        let bodies = others.filter_map(|other| {
            let (middle, form) = Form::of(&other.actor);
            let turn = other.actor.turned().inverse();
            faces(turn.apply(from - middle), turn.apply(way), 0.0, &form)
                .into_iter()
                .flatten()
                .reduce(f64::min)
        });
        bodies.chain(self.screens.way(from, way)).reduce(f64::min)
    }

    /// Returns how far a line of a bot leads from a place in a direction until it meets the player, if nothing else is before that, and until it meets something else. A body that the game has destroyed
    /// or that has left the world is never there. A line that begins in the body of the player meets it at once, unlike one that begins in a block or in another bot (`IsBotInCover?` 106 to 539,
    /// 0x18002f150 of `PhysX3Common_x64.dll`).
    fn look<R: Rule>(
        &self,
        stage: &Stage<R>,
        index: usize,
        (from, way): (Point, Point),
        hero: &Hero,
    ) -> (Option<f64>, Option<f64>) {
        let wall = self.stop(stage, index, from, way);
        let body = hero.capsule().way(from, way);
        let is_first = |body: &f64| !hero.is_lost() && wall.is_none_or(|wall| *body < wall);
        (body.filter(is_first), wall)
    }

    /// Shoots once, or begins to fill the rifle if it is empty. The push of a shot leads from where it began to the place that it hits, so there is none if these are the same
    /// (`ApplyKnockback` 174 to 363).
    fn fire<R: Rule>(
        &mut self,
        rifle: &Rifle,
        (stage, index, from): (&mut Stage<R>, usize, Point),
        hero: &mut Hero,
    ) {
        let trigger = &mut self.triggers[index];
        if let Some(reload) = rifle.reload.filter(|_| trigger.ammo <= 0.0) {
            if !trigger.fills.waits() {
                trigger
                    .fills
                    .begin(self.dice.span([reload.min, reload.max]));
            }
            return;
        }
        trigger.ammo -= 1.0;
        if let Some(toss) = rifle.toss {
            self.toss(rifle, toss, (stage, index, from), hero);
            return;
        }
        let near = SIMULATION.session_fire.near;
        let aside = self.aside(rifle.accuracy, near, SIMULATION.session_fire.miss);
        let aim = (hero.place() + aside - from).unit();
        let end = aim * SIMULATION.session_fire.far;
        let way = (end - from).unit();
        let (hit, wall) = self.look(stage, index, (from, way), hero);
        if let Some(far) = hit {
            let part = usize::from(self.dice.chance(rifle.crit));
            self.punch = Some([rifle.punch[part], rifle.shakes]);
            let push = if far > 0.0 { way } else { Point::default() };
            self.hurt((rifle, rifle.damage[part]), (stage, index), push, hero);
            if let Some([factor, time]) = rifle.slowdown {
                hero.slow(Some(factor));
                self.slows[index].begin_anew(time);
            }
        }
        let far = hit.or(wall).unwrap_or((end - from).length());
        self.shots.extend([Shot {
            from: numbers(from),
            to: numbers(from + way * far),
        }]);
    }

    /// Returns how far aside of the player a shot goes, by the chance to go close (`Accuracy Offset`).
    pub(super) fn aside(&mut self, accuracy: f64, near: [f64; 2], miss: [f64; 2]) -> Point {
        let is_close = self.dice.chance(accuracy);
        Point::from([(); 3].map(|()| {
            if is_close {
                self.dice.span(near)
            } else {
                self.off(miss)
            }
        }))
    }

    /// Returns how far a miss is off along an axis, at least and at most by these.
    fn off(&mut self, miss: [f64; 2]) -> f64 {
        let far = self.dice.span(miss);
        if self.dice.roll() < 0.5 { far } else { -far }
    }

    /// Hurts and pushes the player. A kill may give shots back (AB_M_BOT `OnBotKilledPlayer` 96328).
    pub(super) fn hurt<R: Rule>(
        &mut self,
        (rifle, damage): (&Rifle, f64),
        (stage, slot): (&mut Stage<R>, usize),
        way: Point,
        hero: &mut Hero,
    ) {
        let [ground, air] = rifle.knockback;
        let speed = if hero.stands() { ground } else { air };
        let is_dead = stage.hurt(hero, damage);
        hero.shove(way * speed);
        if is_dead {
            self.triggers[slot].refill(rifle);
        }
    }
}

/// Returns the number of the bot in a slot, its rifle and where the shots of that begin, if it has one.
fn rifle<'a, R: Rule>(stage: &Stage<'a, R>, index: usize) -> Option<(u64, &'a Rifle, Point)> {
    let bot = stage.slots[index]
        .bot
        .as_ref()
        .filter(|bot| !bot.actor.is_hollow())?;
    let rifle = stage.custom(bot.kind)?.rifle.as_ref()?;
    Some((bot.number, rifle, bot.actor.muzzle(rifle.muzzle)))
}

#[cfg(test)]
mod tests;
