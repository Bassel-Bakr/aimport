//! Says how a new bot tries its abilities, which it does with all of them alike.
//!
//! An ability only works once it has got its charge back, which starts with its last use
//! (docs/porting-followup.md, C-031 and C-049).

use crate::file::sections::Pair;
use crate::file::text::format_number;
use contracts::scenario::profiles::Range;

/// How often a bot uses an ability by itself.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Timing {
    /// Time from one use to the next.
    pub(crate) pause: Range,
    /// Whether the bot waits that long before its first use, each time that it appears.
    pub(crate) waits: bool,
}

/// How a bot tries its abilities.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Tries {
    /// Time between two tries.
    pub(crate) step: f64,
    /// Mean time that the bot does not want to, once an ability is ready.
    pub(crate) wait: f64,
}

impl Tries {
    /// Returns the settings of an ability that the bot uses by itself this often. Its charge is back
    /// half a step before the try that uses it, so that rounded times do not matter.
    pub(crate) fn charge(&self, timing: Timing) -> Vec<Pair> {
        let charge = (timing.pause.mean() - self.wait - self.step / 2.0).max(0.0);
        vec![
            ("ChargesOnSpawn", format_number(f64::from(!timing.waits))),
            ("ChargeTimer", format_number(charge)),
        ]
    }
}
