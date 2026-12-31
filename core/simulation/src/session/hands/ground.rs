//! What the shots of the player meet, and what they do there (`AB_C_Trainer` `Hit` and `Miss`, docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::super::shapes::{Form, faces, nearest};
use crate::SIMULATION;
use crate::session::blast::{Blast, Found};
use crate::stage::Stage;
use crate::stage::events::News;
use crate::zones::hero::Hero;
use contracts::run::Strike;
use geometry::space::{Point, Rotation};
use physics::obstacles::Obstacles;
use physics::walls::Rule;

/// A place of a bot that something has hit.
#[derive(Debug, Clone, Copy)]
pub(super) struct Mark {
    /// The place of the bot in the list.
    pub slot: usize,
    /// The number of the bot.
    pub number: u64,
    /// Where that is.
    pub place: Point,
    /// Whether that is on the head.
    pub is_head: bool,
    /// Whether the game counts it. If only hits of the head count, others just push.
    pub counts: bool,
}

/// The target of a bot.
struct Target {
    /// The place of the bot in the list.
    slot: usize,
    /// The number of the bot.
    number: u64,
    /// The middle of its body.
    middle: Point,
    /// How it is turned.
    turn: Rotation,
    /// Its shape.
    form: Form,
    /// Whether it is a model with simple shapes.
    is_model: bool,
}

impl Target {
    /// Returns a place on it that has been hit.
    fn mark(&self, place: Point, is_head: bool) -> Mark {
        Mark {
            slot: self.slot,
            number: self.number,
            place,
            is_head,
            counts: is_head || !self.form.hitbox.only_headshots,
        }
    }

    /// Returns a place as the target sees it.
    fn inside(&self, place: Point) -> Point {
        self.turn.inverse().apply(place - self.middle)
    }

    /// Returns how far the middle of a ball moves in a direction until it touches the target, and whether that is at the head. A ray is one without a radius. What it touches
    /// already does not count.
    fn meets(&self, from: Point, way: Point, radius: f64) -> Option<(f64, bool)> {
        let way = self.turn.inverse().apply(way);
        let inside = self.inside(from);
        let [body, head] = faces(inside, way, radius, &self.form);
        let is_head = head.is_some_and(|head| body.is_none_or(|body| head <= body));
        Some((if is_head { head } else { body }?, is_head))
    }

    /// Tells whether a ball touches it.
    fn is_touched(&self, middle: Point, radius: f64) -> bool {
        let inside = self.inside(middle);
        let mut near = nearest(inside, &self.form).into_iter().flatten();
        near.any(|place| (place - inside).length() < radius)
    }
}

/// Where the bots and the eyes of the player were at a moment.
#[derive(Debug)]
struct Still {
    /// When that was.
    time: f64,
    /// The eyes of the player.
    eyes: Point,
    /// The number and the middle of each bot in the list.
    bots: Vec<Option<(u64, Point)>>,
}

/// Where the bots and the eyes of the player were in the last frames.
#[derive(Debug)]
pub(in crate::session) struct Past {
    /// The frames, of which a new one takes the place of the oldest one.
    frames: Vec<Still>,
    /// The number of the last one.
    last: usize,
}

impl Past {
    /// Begins with the first moment of a run, which is at some time.
    pub fn new<R: Rule>(stage: &Stage<R>, hero: Option<&Hero>, now: f64) -> Self {
        let frames = (0..SIMULATION.session_hands.frames * stage.frames()).map(|_| {
            let mut bots = Vec::new();
            bots.reserve_exact(stage.slots.len());
            Still {
                time: now,
                eyes: Point::default(),
                bots,
            }
        });
        let mut past = Self {
            frames: Vec::new(),
            last: 0,
        };
        past.frames.extend(frames);
        (0..past.frames.len()).for_each(|_| past.write(stage, hero, now));
        past
    }

    /// Writes down where everything is now.
    pub fn write<R: Rule>(&mut self, stage: &Stage<R>, hero: Option<&Hero>, now: f64) {
        self.last = (self.last + 1) % self.frames.len();
        self.rewrite(stage, hero, now);
    }

    /// Writes down where everything is now instead of what it has written down last.
    pub fn rewrite<R: Rule>(&mut self, stage: &Stage<R>, hero: Option<&Hero>, now: f64) {
        let still = &mut self.frames[self.last];
        still.time = now;
        still.eyes = hero.map(Hero::eyes).unwrap_or_default();
        still.bots.clear();
        let bots = stage.slots.iter().map(|slot| slot.bot.as_ref());
        still
            .bots
            .extend(bots.map(|bot| bot.map(|bot| (bot.number, bot.actor.target().0))));
    }

    /// Returns the last frame until a time and the next one after that, with the part of the way between them.
    fn around(&self, time: f64) -> (&Still, &Still, f64) {
        let count = self.frames.len();
        let frame = |back: usize| &self.frames[(self.last + count - back) % count];
        let back = (0..count)
            .find(|back| frame(*back).time <= time)
            .unwrap_or(count - 1);
        let (old, new) = (frame(back), frame(back.saturating_sub(1)));
        let span = new.time - old.time;
        let part = if span > 0.0 {
            ((time - old.time) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (old, new, part)
    }

    /// Returns where the eyes of the player were.
    pub fn eyes(&self, time: f64) -> Point {
        let (old, new, part) = self.around(time);
        between(old.eyes, new.eyes, part)
    }

    /// Returns where the middle of a bot was, if the player saw it then.
    fn middle(&self, slot: usize, number: u64, time: f64) -> Option<Point> {
        let (old, new, part) = self.around(time);
        let at = |still: &Still| {
            still
                .bots
                .get(slot)
                .copied()
                .flatten()
                .filter(|(own, _)| *own == number)
        };
        let (_, from) = at(old)?;
        Some(at(new).map_or(from, |(_, to)| between(from, to, part)))
    }
}

/// Returns a place on the way between two others, as the page shows it. It does not show the way of a jump to another place.
fn between(from: Point, to: Point, part: f64) -> Point {
    let way = to - from;
    if way.length() > SIMULATION.session_hands.jump {
        from
    } else {
        from + way * part
    }
}

/// What the shots of the player can meet, and what counts them.
pub(in crate::session) struct Ground<'g, 'a, R> {
    /// The bots.
    pub stage: &'g mut Stage<'a, R>,
    /// What stops rays, and what ends the way of balls.
    pub walls: [&'g Obstacles; 2],
    /// Where the bots were.
    pub past: &'g Past,
    /// The time now, and that at the end of the frame.
    pub times: [f64; 2],
    /// When the timer ended that is behind what happens now. All else of a frame comes before its timers, and what these begin comes after them
    /// (0x142d5faf0).
    pub at: f64,
    /// When the picture was that the player sees.
    pub seen: f64,
}

impl<R: Rule> Ground<'_, '_, R> {
    /// Returns all targets where they are now, or where the player sees them.
    fn targets(&self, is_seen: bool) -> impl Iterator<Item = Target> {
        let bots = self.stage.slots.iter().enumerate();
        bots.filter_map(move |(slot, own)| {
            let bot = own.felt()?;
            let (now, form) = Form::of(&bot.actor);
            let middle = if is_seen {
                self.past.middle(slot, bot.number, self.seen)?
            } else {
                now
            };
            Some(Target {
                slot,
                number: bot.number,
                middle,
                turn: bot.actor.turned(),
                form,
                is_model: self
                    .stage
                    .custom(bot.kind)
                    .is_some_and(|custom| custom.is_model),
            })
        })
    }

    /// Returns what a ray hits first that leads from a place in a direction: where that is, if it hits anything, and which bot it is.
    pub(super) fn ray(&self, from: Point, way: Point, reach: f64) -> (Option<Point>, Option<Mark>) {
        let wall = self.walls[0].way(from, way).filter(|far| *far <= reach);
        let first = first(self.targets(true), (from, way, 0.0), wall.unwrap_or(reach));
        let far = first.as_ref().map(|(far, _)| *far).or(wall);
        (far.map(|far| from + way * far), first.map(|(_, mark)| mark))
    }

    /// Returns which bot a ball touches first on its way, and how far that is, if it is nearer than something.
    pub(super) fn sweep(
        &self,
        from: Point,
        way: Point,
        radius: f64,
        near: f64,
    ) -> Option<(f64, Mark)> {
        first(self.targets(false), (from, way, radius), near)
    }

    /// Tells whether a bot has noticed a ball that it touches. Only a model does, because it asks for that with its own simple shapes, and all other parts of bots have nothing but
    /// triangles (0x142e8bf3d to 0x142e8bf41).
    pub(super) fn is_noticed(&self, middle: Point, radius: f64) -> bool {
        self.targets(false)
            .any(|target| target.is_model && target.is_touched(middle, radius))
    }

    /// Returns the bot that a ball touches already as its way in a direction begins, if it does. The first one of the list counts here.
    pub(super) fn touched(&self, middle: Point, way: Point, radius: f64) -> Option<Mark> {
        let ball = Blast { middle, radius };
        let mut found = (0..self.stage.slots.len())
            .filter_map(|slot| Some((slot, ball.meets(self.stage, slot, way)?)));
        let (slot, found) = found.next()?;
        self.found(slot, found)
    }

    /// Returns the bot in which a ball begins, if it does in any. If it begins in the body and in the head, the body counts here.
    pub(super) fn begun(&self, middle: Point, radius: f64) -> Option<Mark> {
        let mut targets = self
            .targets(false)
            .filter(|target| target.is_touched(middle, radius));
        let target = targets.next()?;
        let inside = target.inside(middle);
        let [body, _] = nearest(inside, &target.form);
        let is_body = body.is_some_and(|place| (place - inside).length() < radius);
        Some(target.mark(Point::default(), !is_body))
    }

    /// Returns the place where an explosion or a ball has found the bot at a place of the list.
    pub(super) fn found(&self, slot: usize, found: Found) -> Option<Mark> {
        let target = self.targets(false).find(|target| target.slot == slot)?;
        Some(target.mark(found.place, found.is_head))
    }

    /// Hurts a bot with the weapon that has a number, and counts that (`Hit` 34222 to 36905). A bot that dies of it is still there. The game does nothing with
    /// a damage of 0 (0x142c8b8a8).
    pub(super) fn hit(&mut self, mark: &Mark, arm: usize) -> Strike {
        let armed = self.stage.customs.and_then(|customs| customs.arms.get(arm));
        let slow = armed.and_then(|armed| armed.slow);
        let weapon = armed.and_then(|armed| armed.weapon.as_ref());
        let damage = weapon.map_or(0.0, |weapon| {
            if mark.is_head {
                weapon.damage.head
            } else {
                weapon.damage.body
            }
        });
        let Mark {
            slot,
            number,
            is_head,
            ..
        } = *mark;
        self.stage.count(slot, number, (damage, is_head));
        let is_kill = if damage == 0.0 {
            self.stage.graze(slot, number, slow, self.times[0]);
            false
        } else {
            let now = self.times[0];
            self.stage
                .halting(|stage| stage.wound(slot, number, (damage, slow), now))
        };
        Strike {
            slot,
            number,
            damage: damage as f32,
            is_head,
            is_kill,
        }
    }

    /// Tells the events of the scenario that the player has killed one more (`T_HUD` `UpdateScoreKill` 2202).
    pub(super) fn tell_kill(&mut self) {
        let (kills, now) = (self.stage.kills, self.times[0]);
        self.stage
            .halting(|stage| stage.notice(News::Kills(kills), now));
    }

    /// Ends the run if there are exactly enough kills now, after these events (`T_HUD` 2592 and 506).
    pub(super) fn look_at_kills(&mut self) {
        self.stage.look_at_kills();
    }

    /// Counts a miss (`Miss` 33554).
    pub(super) fn miss(&mut self) {
        let now = self.times[0];
        self.stage.halting(|stage| stage.miss(now));
    }

    /// Ends the run if there have been enough misses now, after the events of the last one (`Miss` 33928).
    pub(super) fn look_at_misses(&mut self) {
        self.stage.look_at_misses();
    }

    /// Takes a bot away that the player has killed, after the events for that.
    pub(super) fn finish(&mut self, slot: usize) {
        let now = self.times[0];
        self.stage.halting(|stage| stage.finish(slot, now));
    }
}

/// Returns which target a ball touches first on its way, and how far that is, if it is nearer than something.
fn first(
    targets: impl Iterator<Item = Target>,
    (from, way, radius): (Point, Point, f64),
    near: f64,
) -> Option<(f64, Mark)> {
    let hits = targets.filter_map(|target| {
        target
            .meets(from, way, radius)
            .map(|(far, is_head)| (far, is_head, target))
    });
    let hits = hits.filter(|(far, ..)| *far < near);
    let (far, is_head, target) = hits.min_by(|(one, ..), (other, ..)| one.total_cmp(other))?;
    let end = from + way * far;
    let [body, head] = nearest(target.inside(end), &target.form);
    let place = if is_head { head } else { body }?;
    Some((
        far,
        target.mark(target.middle + target.turn.apply(place), is_head),
    ))
}
