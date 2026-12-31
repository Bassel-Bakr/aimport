//! What the player and the weapons of bots do when their timers end, among all others of a run.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Fire;
use super::hands::Hands;
use super::hands::ground::{Ground, Past};
use crate::stage::Stage;
use crate::stage::alarms::{Alarm, Crew};
use crate::stage::fields::Came;
use crate::zones::agenda::ARMED;
use crate::zones::hero::Hero;
use logic::beats::Since;
use physics::obstacles::Obstacles;
use physics::walls::Rule;

/// The player, whom a recording may lead, and the weapons of bots.
pub(crate) struct Guard<'x, 'a, 'b> {
    /// The player, if there is one.
    pub hero: Option<&'x mut Hero<'b>>,
    /// The weapons of bots.
    pub fire: &'x mut Fire<'a>,
}

impl<'a, R: Rule> Crew<'a, R> for Guard<'_, '_, '_> {
    fn end(&self, stage: &Stage<'a, R>, alarm: Alarm) -> f64 {
        let never = f64::INFINITY;
        match alarm {
            Alarm::Reins(number) => self.hero.as_ref().map_or(never, |hero| hero.bell(number)),
            Alarm::Shot(slot) => self.fire.pulls(stage, slot),
            _ => never,
        }
    }

    fn pass(&mut self, _: &mut Stage<'a, R>) {
        if let Some(hero) = &mut self.hero {
            hero.pass_bells();
        }
    }

    fn ring(&mut self, stage: &mut Stage<'a, R>, alarm: Alarm, now: f64) -> bool {
        let Some(hero) = &mut self.hero else {
            return false;
        };
        match alarm {
            Alarm::Reins(number) => {
                stage.warn(hero);
                hero.ring(number)
            }
            Alarm::Shot(slot) => {
                self.fire.pull(stage, slot, hero, now);
                settle(stage, self.fire, hero);
                false
            }
            _ => false,
        }
    }

    fn arm(&mut self, _: &mut Stage<'a, R>, _: f64) {}

    fn follow(&mut self, stage: &mut Stage<'a, R>, now: f64) {
        if let Some(hero) = &mut self.hero {
            self.fire.meet_new(stage, hero, now);
            settle(stage, self.fire, hero);
        }
    }

    fn delayed(&self, slot: usize) -> [Since; ARMED] {
        self.fire.delayed(slot)
    }

    fn count_down(&mut self, stage: &Stage<'a, R>, slot: usize) -> [bool; ARMED] {
        self.fire.count_down(stage, slot)
    }

    fn go_on(&mut self, stage: &mut Stage<'a, R>, slot: usize, delay: usize) {
        if let Some(hero) = &mut self.hero {
            self.fire.go_on_after(stage, (slot, delay), hero);
            settle(stage, self.fire, hero);
        }
    }

    fn free(&mut self, slot: usize) {
        self.fire.free(slot);
    }

    fn act(&mut self, stage: &mut Stage<'a, R>, now: f64) {
        if let Some(hero) = &mut self.hero {
            if hero.act() {
                self.fire.meet(stage, hero);
                stage.meet(hero, Came::Moved, now + stage.beat);
            }
            stage.face(hero);
            stage.admit(hero);
        }
    }
}

/// Tells the run what the shots of bots have done to the player and to things of the map.
fn settle<R: Rule>(stage: &mut Stage<R>, fire: &mut Fire, hero: &Hero) {
    fire.ends().for_each(|way| stage.end_ball(&way));
    stage.look_at_deaths(hero.deaths - hero.falls);
}

/// The same with the weapon of a player who plays.
pub(super) struct Band<'x, 'a, 'b> {
    /// The player and the weapons of bots.
    pub guard: Guard<'x, 'a, 'b>,
    /// The weapon of the player, if there is one.
    pub hands: Option<&'x mut Hands<'a>>,
    /// Where all were in the last frames.
    pub past: &'x mut Past,
    /// What stops rays, and what ends the way of balls.
    pub walls: [&'a Obstacles; 2],
    /// When the frame began, and how long ago the player saw what they shoot at.
    pub times: [f64; 2],
}

impl<'a> Band<'_, 'a, '_> {
    /// Lets the weapon do something at a moment, and returns what that says.
    fn hold<R: Rule, T>(
        &mut self,
        stage: &mut Stage<'a, R>,
        now: f64,
        act: impl FnOnce(&mut Hands<'a>, &mut Ground<'_, 'a, R>) -> T,
    ) -> Option<T> {
        let (hands, hero) = self.hands.as_mut().zip(self.guard.hero.as_mut())?;
        let [begin, late] = self.times;
        hands.follow(hero);
        self.past.rewrite(stage, Some(hero), now);
        let mut ground = Ground {
            stage,
            walls: self.walls,
            past: self.past,
            times: [now; 2],
            at: begin,
            seen: now - late,
        };
        Some(act(hands, &mut ground))
    }
}

impl<'a, R: Rule> Crew<'a, R> for Band<'_, 'a, '_> {
    fn end(&self, stage: &Stage<'a, R>, alarm: Alarm) -> f64 {
        match alarm {
            Alarm::Weapon => self.hands.as_ref().map_or(f64::INFINITY, |hands| {
                hands.ends(stage.is_over(), stage.beat)
            }),
            _ => self.guard.end(stage, alarm),
        }
    }

    fn pass(&mut self, stage: &mut Stage<'a, R>) {
        self.guard.pass(stage);
    }

    fn ring(&mut self, stage: &mut Stage<'a, R>, alarm: Alarm, now: f64) -> bool {
        match alarm {
            Alarm::Weapon => self.hold(stage, now, Hands::ring).unwrap_or_default(),
            _ => self.guard.ring(stage, alarm, now),
        }
    }

    fn arm(&mut self, stage: &mut Stage<'a, R>, now: f64) {
        if self
            .hands
            .as_ref()
            .is_some_and(|hands| hands.is_behind(stage))
        {
            self.hold(stage, now, Hands::switch);
        }
    }

    fn follow(&mut self, stage: &mut Stage<'a, R>, now: f64) {
        self.guard.follow(stage, now);
        self.arm(stage, now);
    }

    fn delayed(&self, slot: usize) -> [Since; ARMED] {
        self.guard.fire.delayed(slot)
    }

    fn count_down(&mut self, stage: &Stage<'a, R>, slot: usize) -> [bool; ARMED] {
        self.guard.fire.count_down(stage, slot)
    }

    fn go_on(&mut self, stage: &mut Stage<'a, R>, slot: usize, delay: usize) {
        self.guard.go_on(stage, slot, delay);
    }

    fn free(&mut self, slot: usize) {
        self.guard.fire.free(slot);
    }

    fn act(&mut self, stage: &mut Stage<'a, R>, now: f64) {
        self.guard.act(stage, now);
        let end = now + stage.beat;
        self.past.write(stage, self.guard.hero.as_deref(), end);
        let Some((hands, hero)) = self.hands.as_mut().zip(self.guard.hero.as_mut()) else {
            return;
        };
        let [_, late] = self.times;
        hands.follow(hero);
        let mut ground = Ground {
            stage,
            walls: self.walls,
            past: self.past,
            times: [end; 2],
            at: now,
            seen: end - late,
        };
        hands.pass(hero, &mut ground);
    }
}
