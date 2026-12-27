//! Gives bots a life time that zones kill, because nothing in Aimbeast hurts a bot.

use crate::AIMBEAST;
use crate::file::format::Value;
use crate::file::parts::{NamedValue, number};
use simulation::zones::Fate;

/// Reason for a bot whose lives take different times.
const VARIES: &str = "it dies after the same time in each life instead of when a zone has killed it, \
                      because nothing in Aimbeast hurts bots";

/// Reason for a bot that loses health but mostly lives on.
const SELDOM: &str = "zones seldom or never kill it, so the health that they take away is left out";

/// Adds the life time of a bot to its records, or the reason why it gets none.
pub(crate) fn add(fate: &Fate, records: &mut Vec<NamedValue>, reasons: &mut Vec<&'static str>) {
    let Some(life) = fate.life() else {
        reasons.extend(fate.is_hurt.then_some(SELDOM));
        return;
    };
    reasons.extend((!life.is_fixed).then_some(VARIES));
    records.extend([
        ("LifeTime?", Value::Bool(true)),
        (
            "LifeTime",
            number(life.time.max(AIMBEAST.common_engine.frame)),
        ),
    ]);
}
