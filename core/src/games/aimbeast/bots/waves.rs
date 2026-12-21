//! Writes bots that all appear at once, as soon as all of them are dead (docs/porting-followup.md,
//! C-062).
//!
//! The game looks every 0.02 s whether bots are missing. With a threshold of 0, it only adds some if
//! there are none, and with instant spawns it then adds all of them at once.

use crate::games::aimbeast::format::Value;
use crate::games::aimbeast::parts::NamedValue;
use crate::model::BotKind;

/// The records for bots that appear together, as a report shows them.
pub(super) const TARGET: &str =
    ", SpawningSystem = INSTANT, Enable Spawn Bots Threshold? = true, Spawn Bots Threshold = 0";

/// Longest delay in seconds that nobody notices.
const NOTICED: f64 = 0.1;

/// Reason for bots that should come back later.
const AT_ONCE: &str =
    "all bots come back at once when the last one is dead, because instant spawns have no delay";

/// Returns the records that decide whether all bots appear together.
pub(in crate::games::aimbeast) fn records(together: bool) -> [NamedValue; 2] {
    let system = if together { "INSTANT" } else { "NORMAL" };
    [
        ("SpawningSystem", Value::Str(system.into())),
        ("Enable Spawn Bots Threshold?", Value::Bool(together)),
    ]
}

/// Says that some of these bots lose their delay, if somebody notices that.
pub(super) fn loss(kinds: &[&BotKind]) -> Option<&'static str> {
    let bots = kinds.iter().filter_map(|kind| kind.profile.as_ref());
    let mut delays = bots.map(|bot| bot.value.respawn_delay.max);
    delays.any(|delay| delay > NOTICED).then_some(AT_ONCE)
}
