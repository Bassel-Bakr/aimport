//! What the things of a map do to who touches them: boxes that take somebody away or end the run (AB_M_BOT 51128, AB_C_Trainer 65270),
//! launch pads and teleporters.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Stage;
use super::containers::Container;
use super::customs::Customs;
use crate::SIMULATION;
use crate::zones::doors::Trigger;
use crate::zones::hero::{Hero, is_outside};
use crate::zones::passing::{Round, Snare, Things};
use crate::zones::role::Role;
use contracts::scenario::map::Effect;
use contracts::scene::BlockNews;
use geometry::space::Point;
use physics::ground::Way;
use physics::walls::Rule;

/// A box that takes away whoever touches it, or that ends the run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Field {
    /// Where it is.
    pub trigger: Trigger,
    /// Whether it ends the run instead.
    pub ends: bool,
    /// Whether it does nothing to the player.
    pub spares_player: bool,
}

impl<'a, R: Rule> Stage<'a, R> {
    /// Returns the boxes of the map.
    fn fields(&self) -> &'a [Field] {
        self.customs.map_or(&[], |customs| &customs.fields)
    }

    /// Returns the blocks of the map that change during a run.
    pub(super) fn changing(&self) -> &'a [Container] {
        self.customs.map_or(&[], |customs| &customs.containers)
    }

    /// Returns the blocks of the map that have changed since somebody asked that last.
    pub(crate) fn blocks(&self) -> impl Iterator<Item = BlockNews> {
        self.containers.told()
    }

    /// Moves the blocks of the map that change for a frame. They do that before anybody else moves in it, and notice nobody. Whoever stands on one goes along at the begin of
    /// their own movement, and whoever touches one hears about that after it.
    pub(crate) fn glide(&mut self) {
        if self.changing().is_empty() {
            return;
        }
        self.containers.glide(self.changing());
        self.spread();
    }

    /// Moves the blocks that have begun to since the others moved in this frame.
    pub(crate) fn glide_on(&mut self) {
        if self.containers.glide_on(self.changing()) {
            self.spread();
        }
    }

    /// Ends the first movements of a frame: blocks that have begun to move meanwhile do so too, and then the physics knows how fast all of them were.
    pub(crate) fn end_moves(&mut self) {
        self.glide_on();
        self.containers.measure();
    }

    /// Lets the obstacles and all others know where the blocks are now.
    fn spread(&mut self) {
        self.containers.settle();
        self.note_blockers();
    }

    /// Notes which boxes of the map do something now: first the still ones and then those that change. Some of them spare the player.
    fn note_boxes(&mut self, is_player: bool) {
        let still = self.fields().iter().map(|field| (Some(*field), 0));
        let boxes = still.chain(self.containers.fields(self.changing()));
        let counts = |field: &Field| !(is_player && field.spares_player);
        self.boxes.clear();
        self.boxes.extend(boxes.map(|(field, shifts)| Snare {
            trigger: field.filter(counts).map(|field| field.trigger),
            shifts,
        }));
    }

    /// Lets the things of the map do what they do to a bot that has come somewhere. One that a box takes away is no kill, and only a
    /// `Kill_Block` lets it do what it does when it disappears (AB_M_BOT 51222), but a container does not. A bot that has just appeared does not hear
    /// about boxes, because it is still disabled then (AB_M_BOT 2117, 5480 and 5495), and neither does it later before it has left them.
    pub(super) fn cross(&mut self, index: usize, came: Came, now: f64) {
        if self.slots[index].felt().is_none() {
            return;
        }
        self.note_boxes(false);
        let is_solid = self.slots[index].blocker().is_some();
        self.gather_bodies(Some(index), is_solid);
        let mut round = std::mem::take(&mut self.round);
        self.tell(index, &mut round, came, now);
        self.round = round;
    }

    /// Lets a bot that is about to appear notice what it touches where it lay before with its new size. The game lets others touch it again there and only then puts
    /// it at its place, so a launch pad there throws it into its new life (AB_M_BOT 5478, 5499 and then 5480, 5501, 0x142a495c6). A dead one does not move,
    /// because nobody leads it (0x142a0f4e7 to 0x142a0f512, 0x1429ef853).
    pub(super) fn rise(&mut self, index: usize, now: f64) {
        let slot = &mut self.slots[index];
        let lying = slot.lying;
        let Some(living) = &mut slot.bot else {
            return;
        };
        let place = living.actor.standing();
        living.actor.set_down(lying);
        self.cross(index, Came::Appears, now);
        if let Some(living) = &mut self.slots[index].bot {
            living.actor.set_down(place);
        }
    }

    /// Lets a bot notice what it came to, until nothing is left or it is gone. A container that kills asks for the player first, so it does nothing any more once
    /// the body of the player has left the world (`AB_M_BOT` 51572 to 51740).
    fn tell(&mut self, index: usize, round: &mut Round, came: Came, now: f64) {
        let still = self.fields();
        let Some(living) = &mut self.slots[index].bot else {
            return;
        };
        let Some(custom) = self
            .customs
            .and_then(|customs| customs.bots.get(living.dress()))
        else {
            return;
        };
        let outline = living.actor.outline(custom.body);
        let (above, size, axis) = outline;
        let things = Things {
            doors: &mut self.doors,
            boxes: &self.boxes,
            others: &self.bodies,
            above,
            size,
            axis,
        };
        if came == Came::Moved {
            living.actor.pass_by(round, &things);
        } else {
            round.begin();
        }
        while let Some(number) = self.next_touch(index, round, outline) {
            if came == Came::Appears {
                continue;
            }
            if ends_run(self.customs, number) {
                if !self.is_deserted {
                    self.end_run();
                }
                continue;
            }
            if number < still.len() {
                self.despawn(index, now);
            } else if self.is_deserted {
                continue;
            } else {
                self.remove(index, now);
            }
            return;
        }
    }

    /// Lets a bot with an outline go on with its round, and returns the number of the next box that it hears about, if it is still there.
    fn next_touch(
        &mut self,
        index: usize,
        round: &mut Round,
        (above, size, axis): (Point, [f64; 2], Point),
    ) -> Option<usize> {
        let mut things = Things {
            doors: &mut self.doors,
            boxes: &self.boxes,
            others: &self.bodies,
            above,
            size,
            axis,
        };
        self.slots[index]
            .bot
            .as_mut()?
            .actor
            .notice(round, &mut things)
    }

    /// Lets a ball that is gone at the end of a way leave the teleporters that it has touched there. They open some time later, because they do not ask who it
    /// is that leaves them (0x142a337d0, 0x142d509f0, 0x142a32e60 and 0x142b8140f, `Teleporter` 3858).
    pub(crate) fn end_ball(&mut self, way: &Way) {
        let Some(map) = self.roles.iter().flatten().next().map(Role::map) else {
            return;
        };
        let far = way.step.length();
        let further = if far > 0.0 {
            1.0 + SIMULATION.zones.rounding / far
        } else {
            0.0
        };
        let way = Way {
            step: way.step * further,
            ..*way
        };
        self.doors.fit(map);
        for (number, zone) in map.zones.iter().enumerate() {
            let trigger = Trigger::of(zone).filter(|_| matches!(zone.effect, Effect::Gate(_)));
            if trigger.is_some_and(|trigger| trigger.first(&way).is_some()) {
                self.doors.leave(map, number);
            }
        }
    }

    /// Takes a bot away before its step if it has left the world. The game destroys it then (0x142a37df0, 0x142e9b680) without a word to anybody, so
    /// nobody counts a death, no other bot takes its place, and what it keeps closed stays closed. One of the last run that lives on only leaves empty places in the list of those that wait, where chance
    /// can still find it (`Reset Bots Pool` 689, 0x14151f13d).
    pub(super) fn lose(&mut self, index: usize) {
        let Some(living) = &mut self.slots[index].bot else {
            return;
        };
        let custom = self
            .customs
            .and_then(|customs| customs.bots.get(living.dress()));
        if custom.is_some_and(|custom| is_outside(&living.actor.trunk(custom.body))) {
            living.actor.leave_all(&mut self.doors);
            let slot = &mut self.slots[index];
            (slot.bot, slot.is_lost) = (None, true);
            self.vanish(index);
            self.unmark(index);
            self.empty_places(index);
        }
    }

    /// Empties all places of a bot that is gone in the list of those that wait, if it is there. Another one can take its slot then.
    fn empty_places(&mut self, index: usize) {
        if self.pool.contains(&Some(index)) {
            let places = self.pool.iter_mut();
            places
                .filter(|place| **place == Some(index))
                .for_each(|place| *place = None);
            self.slots[index].dismiss();
        }
    }

    /// Notes the bodies that the one of a bot, or else of the player, cannot get into. There are none for a bot that others pass.
    pub(super) fn gather_bodies(&mut self, own: Option<usize>, is_solid: bool) {
        self.bodies.clear();
        if !is_solid {
            return;
        }
        let others = self.blockers.iter().enumerate();
        let others = others.filter(|(other, _)| Some(*other) != own);
        let others = others.filter_map(|(_, blocker)| blocker.as_ref());
        self.bodies.extend(others.map(|blocker| blocker.capsule()));
        let guest = self.guest.filter(|_| own.is_some());
        self.bodies.extend(guest);
    }

    /// Lets the things of the map do what they do to the player who has come somewhere. A box that takes somebody away puts the player at the begin
    /// of a new life, where launch pads throw them again (AB_C_Trainer 2348, 2390). The same happens at the begin of a run (4125).
    pub(crate) fn meet(&mut self, hero: &mut Hero, came: Came, now: f64) {
        if hero.is_gone() {
            return hero.leave_all(&mut self.doors);
        }
        self.note_boxes(true);
        self.gather_bodies(None, true);
        let mut round = std::mem::take(&mut self.round);
        let (hitbox, axis) = (hero.body(), hero.up());
        let size = [hitbox.radius, hitbox.height / 2.0];
        let things = Things {
            doors: &mut self.doors,
            boxes: &self.boxes,
            others: &self.bodies,
            above: Point::default(),
            size,
            axis,
        };
        match came {
            Came::Moved => hero.pass_by(&mut round, &things),
            Came::Appears => {
                round.begin();
                round.look_and_throw();
            }
        }
        while let Some(number) = self.next_touch_of(hero, &mut round, (size, axis)) {
            if ends_run(self.customs, number) {
                self.end_run();
            } else if hero.fall(now) {
                round.look_and_throw();
            }
        }
        let bots = self.slots.iter_mut().filter_map(|slot| slot.bot.as_mut());
        bots.for_each(|living| {
            round
                .again
                .iter()
                .for_each(|number| living.actor.throw_again(*number))
        });
        self.round = round;
    }

    /// Hurts the player, and tells whether they die of it. The things of the map do at the place of the next life what they do there before anything else happens, so a throw of a launch pad is the
    /// last push until then, and the push of the hit itself comes after it (AB_C_Trainer 64898, 66240 and 66788, AB_M_BOT 1799 and 2065). A death that ends the run leads to no new place
    /// (AB_C_Trainer 65065).
    pub(crate) fn hurt(&mut self, hero: &mut Hero, damage: f64) -> bool {
        let is_last = self.dies_once();
        let is_dead = hero.suffer(damage, Point::default(), is_last);
        if is_dead && !is_last && hero.comes_back() {
            let old = hero.drop_pushes();
            self.meet(hero, Came::Appears, hero.next());
            hero.keep_pushes(old);
        }
        is_dead
    }

    /// Lets the player go on with a round, and returns the number of the next box that they hear about.
    fn next_touch_of(
        &mut self,
        hero: &mut Hero,
        round: &mut Round,
        (size, axis): ([f64; 2], Point),
    ) -> Option<usize> {
        let mut things = Things {
            doors: &mut self.doors,
            boxes: &self.boxes,
            others: &self.bodies,
            above: Point::default(),
            size,
            axis,
        };
        hero.notice(round, &mut things)
    }
}

/// How somebody came to where the things of a map notice them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Came {
    /// By their own movement.
    Moved,
    /// They have just appeared there.
    Appears,
}

/// Tells whether the box with a number ends the run instead of taking somebody away. The still boxes come before those that change.
fn ends_run(customs: Option<&Customs>, number: usize) -> bool {
    customs.is_some_and(|customs| match customs.fields.get(number) {
        Some(field) => field.ends,
        None => {
            let container = &customs.containers[number - customs.fields.len()];
            container.touch.is_some_and(|touch| touch.ends_run)
        }
    })
}

#[cfg(test)]
mod tests;
