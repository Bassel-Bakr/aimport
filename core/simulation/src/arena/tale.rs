//! Notes what the weapons of the player do, for those who watch him play (docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::Arena;
use geometry::space::Point;

/// What the weapons of the player have done since somebody asked.
#[derive(Debug, Clone, Default)]
pub struct Tale {
    /// Whether somebody asks at all.
    pub is_told: bool,
    /// Where each of his rays began and ended.
    pub rays: Vec<[Point; 2]>,
    /// Whom he has hit.
    pub strikes: Vec<Strike>,
}

impl Tale {
    /// Forgets everything.
    pub fn clear(&mut self) {
        self.rays.clear();
        self.strikes.clear();
    }
}

/// A hit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strike {
    /// The number of the character among all.
    pub victim: usize,
    /// How often that had died before.
    pub deaths: u32,
    /// The health that this took from it.
    pub damage: f64,
    /// Whether this hit its head.
    pub is_head: bool,
    /// Whether it died of this.
    pub is_kill: bool,
}

/// How a character was before a hit.
#[derive(Debug, Clone, Copy)]
pub struct Before {
    /// How often it had died.
    deaths: u32,
    /// Its health.
    health: f64,
}

impl Arena<'_> {
    /// Tells whether what a character does is noted.
    fn notes(&self, index: usize) -> bool {
        self.tale.is_told && self.player == Some(index)
    }

    /// Notes a ray.
    pub(super) fn note_ray(&mut self, index: usize, ray: [Point; 2]) {
        if self.notes(index) {
            self.tale.rays.extend([ray]);
        }
    }

    /// Notes a bullet that counts for the accuracy and could do some damage (+0x290 of a weapon, 0x14108ef50 and 0x141093290).
    pub(super) fn note_bullet(&mut self, [index, weapon]: [usize; 2], possible: f64) {
        self.count_bullet([index, weapon], possible);
        self.all[index].arms.count(weapon, [1, 0]);
    }

    /// Tells whether a hit counts for the accuracy: only one at a bot of another team that does not turn the points off (0x141088cb0,
    /// 0x14108aca0 and 0x141078350).
    pub(super) fn is_mark(&self, index: usize, victim: usize) -> bool {
        let other = &self.all[victim];
        other.wits.is_some()
            && !other.member.traits.is_uncounted
            && !self.seen[index].is_mate(&self.seen[victim])
    }

    /// Notes a hit that counts for the accuracy (+0x288 of a weapon).
    pub(super) fn note_mark(&mut self, [index, weapon]: [usize; 2]) {
        self.count_mark([index, weapon]);
        self.all[index].arms.count(weapon, [0, 1]);
    }

    /// Returns how a character is before a hit.
    pub(super) fn before(&self, victim: usize) -> Before {
        let being = &self.all[victim];
        Before {
            deaths: being.lives.deaths,
            health: being.health.left,
        }
    }

    /// Notes that a character has hit somebody who was in another state before.
    pub(super) fn note_strike(
        &mut self,
        [index, victim]: [usize; 2],
        before: Before,
        is_head: bool,
    ) {
        if !self.notes(index) || before.health <= 0.0 {
            return;
        }
        let health = &self.all[victim].health;
        self.tale.strikes.extend([Strike {
            victim,
            deaths: before.deaths,
            damage: before.health - health.left.max(0.0),
            is_head,
            is_kill: !health.is_alive(),
        }]);
    }
}
