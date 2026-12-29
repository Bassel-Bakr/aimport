//! How abilities hit others: melee abilities, and dashes that hurt who is in their way (0x14103cfc0, 0x14103cac0, 0x14103c640, 0x14103c790
//! and 0x14103e640 in KovaaKs, docs/porting-followup.md, C-107).
//!
//! Both have a ball around or ahead of the character that is only there while the ability goes on. It hits somebody as soon as it begins
//! to touch one of the parts of his body, and everybody only once per use.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Arena;
use super::fate::Blow;
use crate::zones::skills::Order;
use std::ops::Range;

/// What the ball of an ability has met.
#[derive(Debug, Clone)]
struct Swing {
    /// The number of its ability.
    skill: usize,
    /// Whether it is there.
    is_on: bool,
    /// Whom it does not hit any more in this use.
    spared: Vec<bool>,
    /// What it touches of each character now.
    near: Vec<Near>,
}

/// The balls of all abilities of a character.
#[derive(Debug, Clone, Default)]
pub struct Swings {
    /// Those of each ability.
    all: Vec<Swing>,
}

impl Swings {
    /// Returns those of a new character with some abilities among some characters.
    pub fn new(abilities: Range<usize>, characters: usize) -> Self {
        let mut swings = Self::default();
        swings.add(abilities, characters);
        swings
    }

    /// Gets those of more abilities among some characters.
    pub fn add(&mut self, abilities: Range<usize>, characters: usize) {
        self.all.extend(abilities.map(|skill| {
            let (mut spared, mut near) = (Vec::new(), Vec::new());
            spared.resize(characters, false);
            near.resize(characters, Near::default());
            Swing {
                skill,
                is_on: false,
                spared,
                near,
            }
        }));
    }

    /// Loses that of an ability which is not there any more.
    pub fn lose(&mut self, skill: usize) {
        self.all.retain(|swing| swing.skill != skill);
    }

    /// Returns that of an ability.
    fn of(&mut self, skill: usize) -> Option<&mut Swing> {
        self.all.iter_mut().find(|swing| swing.skill == skill)
    }

    /// Returns the ability at a place in the list, if its ball is there.
    fn on(&self, place: usize) -> Option<usize> {
        let swing = self.all.get(place)?;
        swing.is_on.then_some(swing.skill)
    }

    /// Tells whether that of an ability is there.
    fn is_on(&self, skill: usize) -> bool {
        self.all
            .iter()
            .any(|swing| swing.skill == skill && swing.is_on)
    }

    /// Tells whether that of an ability does not hit a character any more in this use.
    fn spares(&self, skill: usize, index: usize) -> bool {
        self.all
            .iter()
            .any(|swing| swing.skill == skill && swing.spared[index])
    }

    /// Lets that of an ability begin.
    fn begin(&mut self, skill: usize) {
        self.of(skill)
            .into_iter()
            .for_each(|swing| swing.is_on = true);
    }

    /// Ends that of an ability, which forgets whom it has hit (0x14103c640 and 0x14103d940).
    fn end(&mut self, skill: usize) {
        if let Some(swing) = self.of(skill) {
            swing.is_on = false;
            swing.spared.fill(false);
            swing.near.fill(Near::default());
        }
    }

    /// Lets that of an ability not hit a character any more in this use.
    fn spare(&mut self, skill: usize, index: usize) {
        self.of(skill)
            .into_iter()
            .for_each(|swing| swing.spared[index] = true);
    }

    /// Notices which parts of a character one of them touches now, and tells for how many that has just begun. The first ones are the parts
    /// of his body, and the others those of his model. The model knows the ball only as a whole: if it finds that itself, it counts once,
    /// and the ball still finds each of its parts later (0x142b7b730, 0x142b578e0 and 0x142b607a0).
    fn touch(
        &mut self,
        [skill, index]: [usize; 2],
        [limbs, pieces]: [u32; 2],
        finder: Finder,
    ) -> u32 {
        let Some(near) = self.of(skill).map(|swing| &mut swing.near[index]) else {
            return 0;
        };
        let old = *near;
        let limb_begins = (limbs & !old.limbs).count_ones();
        near.limbs = limbs;
        match finder {
            Finder::Ball => {
                near.pieces = pieces;
                near.is_whole = false;
                let ends = old.is_whole || old.pieces & !pieces != 0;
                let begins = (pieces & !old.pieces).count_ones();
                near.is_known = old.is_known && !ends || begins != 0;
                limb_begins + begins
            }
            Finder::Model => {
                let begins = pieces != 0 && !old.is_known;
                near.is_whole = pieces != 0 && (old.is_whole || begins);
                near.is_known = pieces != 0;
                limb_begins + u32::from(begins)
            }
        }
    }
}

/// Who looks for what touches whom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Finder {
    /// The ball of an ability, because it has moved.
    Ball,
    /// The character, because he has moved or his bones have.
    Model,
}

/// What the ball of an ability touches of a character.
#[derive(Debug, Clone, Copy, Default)]
struct Near {
    /// Which parts of his body, with one bit for each.
    limbs: u32,
    /// Which parts of his model it knows, with one bit for each.
    pieces: u32,
    /// Whether it knows the model as a whole.
    is_whole: bool,
    /// Whether the model knows the ball.
    is_known: bool,
}

impl Arena<'_> {
    /// Does what the abilities of a character still have to do to others and to itself, right after they lived for a frame or a timer of
    /// them ran. Whoever is in the ball of one that begins is hit at once, where he stood after the last movement. What they do to its
    /// weapons is not part of a run yet.
    pub(super) fn carry_out(&mut self, index: usize) {
        while let Some(order) = self.all[index].figure.order() {
            match order {
                Order::Strike(skill) => {
                    self.all[index].swings.begin(skill);
                    self.swing(index, skill);
                }
                Order::Calm(skill) => self.all[index].swings.end(skill),
                Order::Hurt(damage) => self.strike(index, &Blow::still(damage, Some(index))),
                Order::Dash(skill) => self.all[index].figure.dash(skill, self.now),
                Order::Recall(skill) => self.begin_recall(index, skill),
                Order::Back(skill, left) => self.go_back(index, skill, left),
                Order::Arrive(skill) => self.end_recall(index, skill),
                Order::Grip(grip) => self.grip(index, grip),
            }
        }
    }

    /// Lets the balls of all abilities notice that a character has moved, turned, appeared or gone. That is when they hit everybody whom
    /// they did not touch when they began.
    pub(super) fn clash(&mut self, index: usize) {
        for place in 0..self.all[index].swings.all.len() {
            if let Some(skill) = self.all[index].swings.on(place) {
                self.swing(index, skill);
            }
        }
        for by in (0..self.all.len()).filter(|by| *by != index) {
            for place in 0..self.all[by].swings.all.len() {
                if let Some(skill) = self.all[by].swings.on(place) {
                    self.reach([by, skill, index], Finder::Model);
                }
            }
        }
    }

    /// Lets the ball of an ability notice all others.
    fn swing(&mut self, by: usize, skill: usize) {
        for index in (0..self.all.len()).filter(|index| *index != by) {
            self.reach([by, skill, index], Finder::Ball);
        }
    }

    /// Lets the ball of an ability notice which parts of a character it touches now, and hit him for each that it has just met.
    fn reach(&mut self, [by, skill, index]: [usize; 3], finder: Finder) {
        let being = &self.all[by];
        if !being.swings.is_on(skill) {
            return;
        }
        let Some((middle, radius)) = being.figure.ball(skill, being.lift()) else {
            return;
        };
        let bits = |(part, is_near): (usize, bool)| u32::from(is_near) << part;
        let seen = &self.seen[index];
        let is_away = seen.is_away(middle, radius);
        let limbs = seen.all_limbs().enumerate().filter(|_| !is_away);
        let limbs = limbs.map(|(part, limb)| {
            (
                part,
                limb.is_some_and(|limb| limb.part.meets(&[middle; 2], radius)),
            )
        });
        let pieces = self.all[index].feelers().iter().enumerate();
        let pieces = pieces.map(|(part, piece)| (part, piece.part.meets(&[middle; 2], radius)));
        let limbs = limbs.map(bits).fold(0, |all, bit| all | bit);
        let pieces = pieces.map(bits).fold(0, |all, bit| all | bit);
        for _ in 0..self.all[by]
            .swings
            .touch([skill, index], [limbs, pieces], finder)
        {
            self.slash(by, skill, index);
        }
    }

    /// Lets an ability hit a character that its ball has just met, unless it already did in this use. A melee ability spares its own team
    /// and everybody behind a wall, and only the latter can still be hit later. Like shots, neither kind does anything to those who are
    /// protected (0x141451620 and 0x14106fa10).
    fn slash(&mut self, by: usize, skill: usize, index: usize) {
        let being = &self.all[by];
        let Some((strike, is_melee)) = being.figure.strike(skill) else {
            return;
        };
        if being.swings.spares(skill, index) {
            return;
        }
        let from = being.figure.middle();
        if is_melee {
            let [own, other] = [by, index].map(|index| &self.seen[index]);
            if own.is_mate(other) {
                self.all[by].swings.spare(skill, index);
                return;
            }
            if !self.stage.walls.is_free(other.end.camera, own.end.camera) {
                return;
            }
        }
        let blow = Blow {
            damage: strike.damage,
            by: Some(by),
            from,
            push: strike.push,
        };
        let before = self.before(index);
        self.hurt(index, &blow);
        self.note_strike([by, index], before, false);
        if is_melee {
            let from = self.all[by].figure.middle();
            self.shove(by, index, from, strike.flat);
        }
        self.all[by].swings.spare(skill, index);
    }
}
