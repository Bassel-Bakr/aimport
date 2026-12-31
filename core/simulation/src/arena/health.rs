//! The health of characters (0x14106bbf0, 0x1410703a0, 0x141070d60 and 0x141072000 in KovaaKs, docs/porting-followup.md, C-107).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::SIMULATION;
use logic::{Ledger, When};

/// How much a character can take.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vigor {
    /// Its highest health.
    pub most: f64,
    /// How much it gets back in a second. Below 0, it loses that much, as if it hit itself.
    pub gain: f64,
    /// For how long it gets nothing back after a hit.
    pub pause: f64,
    /// Whether nothing takes any of its health.
    pub is_safe: bool,
    /// Whether it cannot hurt itself.
    pub spares_itself: bool,
    /// Whether its team cannot hurt it.
    pub spares_mates: bool,
}

/// Who hits a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// Nobody, but something on the map.
    Nothing,
    /// The character itself.
    Itself,
    /// Another one of its team, if it has one.
    Mate,
    /// Any other one.
    Other,
}

/// What a hit does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Hit {
    /// Whether the character lived when it was hit, so that it looks at its target anew.
    pub is_felt: bool,
    /// Whether it lost health by it, so that who hit it takes part in its death.
    pub counts: bool,
    /// Whether it dies by it.
    pub kills: bool,
}

/// What the time of a character brings next for its health, and when (+0xe88 of the game).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Next {
    /// The end of the pause after a hit.
    Rested(f64),
    /// Some health.
    Gain(f64),
}

/// The health of a character. It has a time of its own, which goes on in each of its frames, also while it is dead.
#[derive(Debug, Clone)]
pub struct Health {
    /// How much it can take.
    vigor: Vigor,
    /// How much it has left.
    pub left: f64,
    /// All damage that it was dealt while it lived, over all of its lives.
    pub taken: f64,
    /// Whether nothing takes any of its health, because it has only just appeared.
    pub is_protected: bool,
    /// Where it writes down when that ends. Each time that it appears has its own end, and any of them ends it.
    shield: Ledger,
    /// Where it writes down when something comes next.
    ledger: Ledger,
    /// What comes next.
    next: Option<Next>,
}

/// Returns the nearest number of 32 bits. The game keeps health and damage, and each result with them, as such numbers.
pub(super) fn single(value: f64) -> f64 {
    f64::from(value as f32)
}

impl Vigor {
    /// Returns the same with numbers of 32 bits.
    fn rounded(self) -> Self {
        Self {
            most: single(self.most),
            gain: single(self.gain),
            pause: single(self.pause),
            ..self
        }
    }

    /// Tells whether it changes its health by itself.
    fn changes(&self) -> bool {
        self.gain.abs() > SIMULATION.arena_health.least
    }
}

impl Health {
    /// Returns the health of a new character, which writes its timers down in two lists: what comes next, and when nothing protects it any more.
    /// It has none before it first appears (0x141072000).
    pub fn new(vigor: Vigor, now: f64, [ledger, shield]: [Ledger; 2]) -> Self {
        let mut health = Self {
            vigor: vigor.rounded(),
            left: 0.0,
            taken: 0.0,
            is_protected: false,
            shield,
            ledger,
            next: None,
        };
        health.turn_into(vigor, now);
        health
    }

    /// Becomes that of a new character, or of the next bot of a rotation. It gets health back from now on or after its pause. That pause has a
    /// timer that no hit stops, and until then, health goes on to come back as before (0x1410717e0). Without a pause, the first step comes at once.
    /// If the character has already come back by then and gets less by that, this returns the damage (0x141070d60).
    pub fn turn_into(&mut self, vigor: Vigor, now: f64) -> Option<f64> {
        self.vigor = vigor.rounded();
        if vigor.pause > 0.0 {
            self.ledger.add(When::At(now + vigor.pause));
            return None;
        }
        self.rise(now)
    }

    /// Begins to change by itself in steps, if it does.
    fn begin(&mut self, now: f64) {
        let next = now + single(SIMULATION.arena_health.step);
        self.plan(self.vigor.changes().then_some(Next::Gain(next)));
    }

    /// Begins to change by itself, with the first step at once. Returns the damage of that if it gets less (0x141070d60).
    fn rise(&mut self, now: f64) -> Option<f64> {
        self.begin(now);
        self.step()
    }

    /// Lets something else come next.
    fn plan(&mut self, next: Option<Next>) {
        self.next = next;
        let due = match next {
            Some(Next::Rested(time) | Next::Gain(time)) => time,
            None => f64::INFINITY,
        };
        self.ledger.set(0, due);
    }

    /// Is full again.
    pub fn fill(&mut self) {
        self.left = self.vigor.most;
    }

    /// Is protected for a time, if there is one (0x141064560).
    pub fn protect(&mut self, time: f64, now: f64) {
        if time > 0.0 {
            self.is_protected = true;
            self.shield.add(When::At(now + time));
        }
    }

    /// Tells whether the character lives.
    pub fn is_alive(&self) -> bool {
        self.left > 0.0
    }

    /// Gets some health if the character lives.
    pub fn heal(&mut self, health: f64) {
        if self.is_alive() {
            self.left = single(self.left + single(health)).clamp(0.0, self.vigor.most);
        }
    }

    /// Takes some damage. Damage below 0 heals.
    pub fn hit(&mut self, damage: f64, by: By, now: f64) -> Hit {
        if damage < 0.0 {
            self.heal(-damage);
            return Hit::default();
        }
        if !self.is_alive() {
            return Hit::default();
        }
        let damage = single(damage);
        self.taken = single(self.taken + damage);
        let is_spared = match by {
            By::Itself => self.vigor.spares_itself,
            By::Mate => self.vigor.spares_mates,
            By::Nothing | By::Other => false,
        };
        let counts = !(is_spared || self.vigor.is_safe || self.is_protected);
        if counts {
            self.left = single(self.left - damage).clamp(0.0, self.vigor.most);
            if self.vigor.pause > 0.0 {
                self.plan(Some(Next::Rested(now + self.vigor.pause)));
            }
        }
        Hit {
            is_felt: true,
            counts,
            kills: counts && !self.is_alive(),
        }
    }

    /// Runs one of its timers: the one for what comes next, or that of a pause that no hit stops. Returns the damage that the character does to
    /// itself then, if it does.
    pub fn wake(&mut self, timer: usize, now: f64) -> Option<f64> {
        if timer > 0 {
            return self.rise(now);
        }
        match self.next? {
            Next::Rested(_) => self.rise(now),
            Next::Gain(time) => self.gain(time),
        }
    }

    /// Is not protected any more.
    pub fn bare(&mut self) {
        self.is_protected = false;
    }

    /// Changes by itself as it was planned for a time. Returns the damage if it gets less.
    fn gain(&mut self, time: f64) -> Option<f64> {
        let next = time + single(SIMULATION.arena_health.step);
        self.next = Some(Next::Gain(next));
        self.ledger.again(0, next);
        self.step()
    }

    /// Changes by a step, if the character lives and its health changes at all. Returns the damage if it gets less (0x1410703a0).
    fn step(&mut self) -> Option<f64> {
        let gain = single(self.vigor.gain * single(SIMULATION.arena_health.step));
        if gain > 0.0 && self.vigor.changes() {
            self.heal(gain);
            return None;
        }
        (self.is_alive() && self.vigor.changes()).then_some(-gain)
    }
}

#[cfg(test)]
mod tests;
