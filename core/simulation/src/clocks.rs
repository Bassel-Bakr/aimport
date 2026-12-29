//! The clocks of characters and projectiles, for the lists in which their timers are written down (docs/logic.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use logic::Ledger;

/// Something with timers. Those up to [`Clock::Passage`] are in the heap of a character, and the others in the one that all share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clock {
    /// What tries its abilities.
    Tries,
    /// One of its abilities.
    Skill,
    /// What looks for its targets.
    Targets,
    /// What aims.
    Aim,
    /// What ends a move of its aim that went too far.
    Settling,
    /// What chooses its keys.
    Moves,
    /// What answers a key of its target after a time of an earlier life, which nobody can stop any more.
    Answer,
    /// What learns the key of its target after such a time.
    Learn,
    /// What lets go of a trigger that is only pulled for a frame.
    Trigger,
    /// One of its weapons.
    Arm,
    /// The choice between its weapons that came with one of the profiles it has loaded.
    Change,
    /// The change of its health.
    Health,
    /// The end of its protection.
    Shield,
    /// What tries to stand up.
    Rise,
    /// The end of its stun.
    Daze,
    /// What lets the help of its player begin later. Each pull of the trigger sets another one.
    Late,
    /// What notes for its looks how high it was, half a second after its last step in the picture (0x141072110). Nothing reads that, but each step sets this
    /// timer anew, which takes a place among those of the character.
    Looks,
    /// The teleporter that takes it after a time.
    Passage,
    /// What lets it come back.
    Return,
    /// What looks for a free place.
    Place,
    /// What lets its jump key work again.
    Jumps,
    /// What takes its highest speed.
    Pace,
    /// What remembers where it is, for the abilities that take it back.
    Trail,
    /// What helps its player to aim.
    Help,
    /// What looks how far the player went.
    Way,
    /// What takes a bot without lives out of the run.
    Leave,
    /// The end of an ability of the last bot of a rotation.
    Relic,
    /// The end of the body that it has left behind.
    Husk,
    /// The end of a projectile, which belongs to nobody.
    Dart,
}

impl Clock {
    /// All of them, in the order of their numbers.
    const ALL: [Self; 29] = [
        Self::Tries,
        Self::Skill,
        Self::Targets,
        Self::Aim,
        Self::Settling,
        Self::Moves,
        Self::Answer,
        Self::Learn,
        Self::Trigger,
        Self::Arm,
        Self::Change,
        Self::Health,
        Self::Shield,
        Self::Rise,
        Self::Daze,
        Self::Late,
        Self::Looks,
        Self::Passage,
        Self::Return,
        Self::Place,
        Self::Jumps,
        Self::Pace,
        Self::Trail,
        Self::Help,
        Self::Way,
        Self::Leave,
        Self::Relic,
        Self::Husk,
        Self::Dart,
    ];

    /// Returns the number of the clock that belongs to something with a number: an ability, a weapon, a profile or a character.
    pub fn number(self, owner: usize) -> usize {
        self as usize + owner * Self::ALL.len()
    }

    /// Returns the clock with a number, and that to which it belongs.
    pub fn of(number: usize) -> (Self, usize) {
        let count = Self::ALL.len();
        (Self::ALL[number % count], number / count)
    }

    /// Returns the list in which it writes, out of one for all.
    pub fn list(self, owner: usize, all: &Ledger) -> Ledger {
        all.of(self.number(owner))
    }
}
