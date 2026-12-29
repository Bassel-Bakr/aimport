//! From where on its body a bot looks for walls, a floor and a ceiling (docs/app.md).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use logic::{Memory, Program};

/// The places on a body from which its game looks around, each as a way from its middle. They follow each change of its size (`Get Wall Detection Vectors New`
/// 8487 to 8582 in `AB_M_BOT`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Marks {
    /// How far its sides are away, and its front and its back.
    pub reach: [f64; 2],
    /// How far its lower and its upper end are away.
    pub ends: [f64; 2],
    /// The sizes of the parts at its lower and at its upper end. The look of an old bot is a multiple of that.
    pub sizes: [f64; 2],
}

/// Where rules say from where a bot looks down and up, and how far.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ends {
    /// Where the ways from its middle to the begin of its looks are.
    marks: [usize; 2],
    /// Where it says how far these lead.
    sights: [usize; 2],
    /// Where it says which multiple of the size of the part there that is, or 0 if it does not depend on that.
    shares: [usize; 2],
}

impl Ends {
    /// Finds them in rules.
    pub fn of(program: &Program) -> Result<Self, String> {
        Ok(Self {
            marks: [program.place("down.mark")?, program.place("up.mark")?],
            sights: [
                program.place("floor.sight")?,
                program.place("ceiling.sight")?,
            ],
            shares: [
                program.place("floor.share")?,
                program.place("ceiling.share")?,
            ],
        })
    }

    /// Tells the rules how large the body is now.
    pub fn measure(&self, memory: &mut Memory, marks: &Marks) {
        for end in 0..2 {
            memory.set(self.marks[end], marks.ends[end]);
            see(memory, self.sights[end], self.shares[end], marks.sizes[end]);
        }
    }
}

/// Tells rules how far a look leads that is a multiple of a size, if it is one.
pub(super) fn see(memory: &mut Memory, sight: usize, share: usize, size: f64) {
    let share = memory.get(share);
    if share > 0.0 {
        memory.set(sight, share * size);
    }
}
