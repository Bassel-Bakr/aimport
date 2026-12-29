//! All that decides what others are told about a character, as bits. As long as these are the same, nobody has to work that out again.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::being::Being;
use super::changes::Changes;
use crate::zones::figure::NUMBERS;

/// How many numbers of a character count besides those of its body.
const OWN: usize = 4;

/// The state of a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    /// Where its profile is in memory.
    whose: usize,
    /// The bits of the numbers of its body.
    body: [u64; NUMBERS],
    /// Those of its other numbers.
    own: [u64; OWN],
    /// What is so about its body, as bits, and about the rest of it.
    facts: [u32; 2],
}

impl Being<'_> {
    /// Returns its state, unless it has changed in a way that this does not contain, or has shapes that have to be put somewhere each time.
    pub fn stamp(&self) -> Option<Stamp> {
        let is_plain = !self.changes.has(Changes::ALL)
            && self.spare.is_none()
            && self.worn().is_none()
            && !self.figure.is_put();
        is_plain.then(|| {
            let (body, facts) = self.figure.stamp();
            let [_, aside] = self.figure.mind.held().ways;
            Stamp {
                whose: std::ptr::from_ref(self.member).addr(),
                body: body.map(f64::to_bits),
                own: [
                    self.sway(),
                    self.health.left,
                    aside,
                    f64::from(self.slot.team),
                ]
                .map(f64::to_bits),
                facts: [
                    facts,
                    u32::from(self.health.is_alive()) | u32::from(self.has_left) << 1,
                ],
            }
        })
    }
}
