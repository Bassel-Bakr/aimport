//! The projectiles that fly in a run (0x141076e70, 0x141077e00, 0x14107a500 and 0x142b9cf00 in KovaaKs, docs/porting-followup.md, C-109).
//!
//! In a frame, each of them that already flew moves at its place in the queue, and its own time passes after that. New ones do both one after the other as soon
//! as all that was going on in the frame is done. The game has a setting that lets them get faster, but its code skips that for any other number
//! than 0 (0x14107a56d), so that it never does anything. Another one lets them look for somebody to follow, but that finds nobody, because
//! it looks along a line without any length (0x141077570 and 0x142b0afd0).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

mod paths;

use super::Arena;
use super::arms::{Arm, Dart, Harm, Path};
use super::fate::Blow;
use super::health::single;
use super::recorders::Fresh;
use crate::SIMULATION;
use crate::clocks::Clock;
use crate::zones::figure::rig::turn_of;
use geometry::space::{Point, Rotation};
use paths::Hit;
use std::sync::Arc;

/// What a projectile does something after, once some time is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fuse {
    /// That it was shot.
    Shot,
    /// That it hit somebody.
    Body,
    /// That it hit a wall.
    Wall,
}

/// A projectile that flies.
#[derive(Debug, Clone)]
pub struct Flight {
    /// Its own number, for the timer that takes it away.
    id: usize,
    /// The number of the one who shot it.
    by: usize,
    /// The number of its weapon, if that is still there.
    weapon: Option<usize>,
    /// What that weapon is like.
    arm: Arc<Arm>,
    /// Which shot of the weapon it is.
    shot: usize,
    /// How far the weapon was charged.
    charge: f64,
    /// Where it began.
    start: Point,
    /// Where it is.
    pub place: Point,
    /// Its speed.
    speed: Point,
    /// How often it still bounces off walls before one lets it explode.
    bounces: i64,
    /// Whom it hit last.
    victim: Option<usize>,
    /// Whether it has ever hit a head (+0x30c of the game). All its later hits have the effects of one then.
    has_met_head: bool,
    /// After which part of its last way it hit something, or 1 if it did not, and the direction out of that.
    last: (f64, Point),
    /// For how long it has flown.
    age: f64,
    /// At which age each fuse burns down.
    fuses: [f64; 3],
    /// Whether it lies still.
    is_still: bool,
    /// Whether it has ended and only waits until it is gone. It touches nothing then, but its fuses still burn.
    is_over: bool,
    /// Whether it is no longer there. Its weapon still has it in its list then, and can let it explode where it was.
    pub is_gone: bool,
}

impl Flight {
    /// Tells whether it is one of a character that has not ended.
    pub fn is_from(&self, by: usize) -> bool {
        self.by == by && !self.is_over
    }

    /// Returns how it flies.
    pub fn dart(&self) -> Dart {
        match self.arm.shots[self.shot].path {
            Path::Dart(dart) => dart,
            Path::Ray { .. } | Path::Nowhere => Dart::default(),
        }
    }

    /// Returns its damage.
    fn harm(&self) -> Harm {
        self.arm.shots[self.shot].harm
    }

    /// Lights a fuse, unless that already burns. Its time begins with the next step of the projectile (0x143051140).
    fn light(&mut self, fuse: Fuse, time: f64, beat: f64) {
        let due = &mut self.fuses[fuse as usize];
        if *due == f64::INFINITY {
            *due = self.age + beat + single(time);
        }
    }

    /// Tells whether a fuse burns down in this step, and puts the first one that does out.
    fn burn(&mut self) -> bool {
        let first = self
            .fuses
            .iter_mut()
            .min_by(|one, other| one.total_cmp(other));
        let due = first.filter(|due| **due < self.age);
        due.map(|due| *due = f64::INFINITY).is_some()
    }
}

impl Arena<'_> {
    /// Lets a weapon shoot a projectile from a place in a direction. It gets a part of the speed of its character, as seen by the camera of that
    /// (0x141079750, 0x141076e70 and 0x14108d9e0).
    pub fn launch(
        &mut self,
        (by, weapon, shot): (usize, usize, usize),
        arm: &Arc<Arm>,
        charge: f64,
        (start, turn): (Point, Rotation),
    ) {
        let Path::Dart(dart) = arm.shots[shot].path else {
            return;
        };
        let being = &mut self.all[by];
        let [least, most] = dart.speed;
        let z = being.dice.span([least.z, most.z]);
        let y = being.dice.span([least.y, most.y]);
        let x = being.dice.span([least.x, most.x]);
        let own = turn_of(being.figure.camera())
            .inverse()
            .apply(being.figure.speed());
        let speed = (Point::new(x, y, z) - dart.start) * charge + dart.start + own * dart.own;
        self.shot += 1;
        let id = self.shot;
        let end = if dart.time > 0.0 {
            self.time + dart.time
        } else {
            f64::INFINITY
        };
        Clock::Dart.list(0, &self.ledger).set(id, end);
        let mut flight = Flight {
            id,
            by,
            weapon: Some(weapon),
            arm: arm.clone(),
            shot,
            charge,
            start,
            place: start,
            speed: turn.apply(speed),
            bounces: dart.bounces,
            victim: None,
            has_met_head: false,
            last: (1.0, Point::default()),
            age: 0.0,
            fuses: [f64::INFINITY; 3],
            is_still: false,
            is_over: false,
            is_gone: false,
        };
        if dart.fuse > 0.0 {
            flight.light(Fuse::Shot, dart.fuse, self.stage.beat);
        }
        self.darts.extend([flight]);
        self.recorders.shoot(id);
    }

    /// Moves a projectile for a frame, unless it is gone. If it stops by that, its movement has no step any more.
    pub fn fly_dart(&mut self, id: usize) {
        let Some(index) = self
            .darts
            .iter()
            .position(|dart| dart.id == id && !dart.is_gone)
        else {
            return;
        };
        self.fly(index);
        if self.darts[index].is_still {
            self.recorders.land(id);
        }
    }

    /// Lets a projectile fly that is new in this frame, for its whole time. Its own step comes after everything else that is in the queue then.
    pub fn begin_dart(&mut self, id: usize) {
        self.fly_dart(id);
        self.recorders.put_off(Fresh::Burn(id));
    }

    /// Lets the own time of a projectile pass.
    pub fn burn_dart(&mut self, id: usize) {
        if let Some(index) = self.darts.iter().position(|dart| dart.id == id) {
            self.burn(index);
        }
    }

    /// Takes all projectiles away, as the run ends (0x1411eba20).
    pub(super) fn end_darts(&mut self) {
        for dart in &mut self.darts {
            self.recorders.forget(dart.id);
            dart.is_gone = true;
            dart.weapon = None;
        }
    }

    /// Forgets the projectiles that are gone.
    pub fn clear_darts(&mut self) {
        self.darts
            .retain(|dart| !dart.is_gone || dart.weapon.is_some());
    }

    /// Lets the own time of a projectile pass (0x14107a500).
    fn burn(&mut self, index: usize) {
        if self.darts[index].is_gone {
            return;
        }
        self.darts[index].age += self.stage.beat;
        while self.darts[index].burn() {
            self.end_flight(index);
        }
    }

    /// Takes the projectile with a number away, whose time is over. It does not explode, but stays in the list of its weapon if it still flew
    /// (+0x370 of the game). That only counts if its weapon can let it wait for its next shot.
    pub fn end_dart(&mut self, id: usize) {
        let Some(dart) = self.darts.iter_mut().find(|dart| dart.id == id) else {
            return;
        };
        let arms = &self.all[dart.by].arms;
        self.recorders.forget(id);
        dart.is_gone = true;
        dart.weapon = dart
            .weapon
            .filter(|weapon| !dart.is_over && arms.lets_wait(*weapon));
    }

    /// Ends a projectile (0x141077280 and 0x141093940). It is still there for a moment, unless its time was over before.
    fn finish_dart(&mut self, index: usize) {
        let dart = &mut self.darts[index];
        if dart.is_gone {
            dart.weapon = None;
            return;
        }
        dart.is_over = true;
        dart.speed = Point::default();
        dart.fuses[Fuse::Shot as usize] = f64::INFINITY;
        Clock::Dart
            .list(0, &self.ledger)
            .set(dart.id, self.time + SIMULATION.arena_darts.after);
    }

    /// Lets the projectiles of a character forget the weapon of an ability, which is not there any more. Nothing they hit notices them then.
    /// Those that it can have in its hands stay the same ones when it becomes another one.
    pub fn forget_weapon(&mut self, by: usize, weapon: usize) {
        for dart in self.darts.iter_mut().filter(|dart| dart.by == by) {
            dart.weapon.take_if(|own| *own == weapon);
        }
    }

    /// Tells whether projectiles are in the list of a weapon. They come out of it when they end, but not when their time is over (0x141093290
    /// and 0x141093940).
    pub fn has_darts(&self, by: usize, weapon: usize) -> bool {
        let mut darts = self.darts.iter();
        darts.any(|dart| dart.by == by && dart.weapon == Some(weapon) && !dart.is_over)
    }

    /// Lets all projectiles in the list of a weapon explode where they are, or where they were last (0x141091260).
    pub fn burst(&mut self, by: usize, weapon: usize) {
        for index in 0..self.darts.len() {
            let dart = &self.darts[index];
            if dart.by == by && dart.weapon == Some(weapon) && !dart.is_over {
                self.end_flight(index);
            }
        }
    }

    /// Lets a projectile explode if its weapon does that, which ends it (0x141077410).
    fn end_flight(&mut self, index: usize) {
        let dart = &self.darts[index];
        let Some(weapon) = dart.weapon else {
            return;
        };
        let (by, place, victim, harm) = (dart.by, dart.place, dart.victim, dart.harm());
        if let Some(blast) = dart.arm.shots[dart.shot].blast {
            let effects = self.effects(index);
            self.explode((by, weapon), &blast, &harm, place, victim, &effects);
        }
        self.finish_dart(index);
    }

    /// Returns the damage and the effects of the hits of a projectile. That is what its weapon has loaded last, and not what the projectile
    /// was shot with (0x14108cc30 and 0x141085500).
    fn effects(&self, index: usize) -> Harm {
        let dart = &self.darts[index];
        let loaded = dart
            .weapon
            .and_then(|weapon| self.all[dart.by].arms.harm(weapon));
        loaded.unwrap_or_else(|| dart.harm())
    }

    /// Lets a projectile notice what it hit (0x141077e00).
    fn meet(&mut self, index: usize, hit: &Hit) {
        let beat = self.stage.beat;
        let dart = &mut self.darts[index];
        if dart.weapon.is_none() {
            return;
        }
        if let Some((victim, is_head)) = hit.victim {
            dart.victim = Some(victim);
            let (by, weapon) = (dart.by, dart.weapon);
            weapon
                .into_iter()
                .for_each(|weapon| self.all[by].arms.count_again(weapon));
            self.count_direct(by, victim);
            self.wound(index, victim, is_head, hit.mark);
            return;
        }
        let [_, rest] = dart.dart().rests;
        if dart.bounces == 0 {
            if rest <= 0.0 {
                self.end_flight(index);
                return;
            }
            dart.light(Fuse::Wall, rest, beat);
        }
        dart.bounces -= 1;
    }

    /// Lets a projectile hurt somebody at a place. Its pushes are its own, and it knows itself whether a head counts (0x141078a10 and
    /// 0x1410786b0).
    fn wound(&mut self, index: usize, victim: usize, is_head: bool, mark: Point) {
        let is_only_head = self.all[victim].member.build.is_only_head;
        let effects = self.effects(index);
        let dart = &mut self.darts[index];
        let (by, weapon, harm) = (dart.by, dart.weapon, dart.harm());
        let is_head = harm.finds_head && (is_head || is_only_head);
        dart.has_met_head |= is_head;
        let has_met_head = dart.has_met_head;
        if is_head || !is_only_head {
            let from = dart.place + Point::new(0.0, 0.0, SIMULATION.arena_darts.below);
            let blow = Blow {
                damage: effects.at((dart.start - mark).length(), dart.charge, is_head),
                by: Some(by),
                from,
                push: harm.push,
            };
            let before = self.before(victim);
            self.hurt(victim, &blow);
            self.note_strike([by, victim], before, is_head);
            self.shove(by, victim, from, harm.flat);
            self.count_hit(by, victim, blow.damage);
            self.count_damage(by, victim, blow.damage);
            if let Some(weapon) = weapon.filter(|_| self.is_mark(by, victim)) {
                self.note_mark([by, weapon]);
            }
        }
        if let Some(weapon) = weapon {
            self.affect((by, weapon), victim, &effects, has_met_head);
        }
        self.stay(index);
    }

    /// Decides how a projectile goes on after it hit somebody (0x141078440).
    fn stay(&mut self, index: usize) {
        let beat = self.stage.beat;
        let dart = &mut self.darts[index];
        let Dart {
            ends,
            rests: [rest, _],
            ..
        } = dart.dart();
        if ends {
            self.finish_dart(index);
        } else if rest <= 0.0 {
            self.end_flight(index);
        } else {
            dart.light(Fuse::Body, rest, beat);
        }
    }
}
