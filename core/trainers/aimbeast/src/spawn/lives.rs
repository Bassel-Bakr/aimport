//! Gives bots a life time that zones kill, because nothing in Aimbeast hurts a bot.

use crate::common::engine::FRAME;
use crate::file::format::Value;
use crate::file::parts::number;
use crate::reaction::pushes::Effect;
use simulation::zones::Fate;

/// Reason for a bot whose lives take different times.
const VARIES: &str = "it dies after the same time in each life instead of when a zone has killed it, \
                      because nothing in Aimbeast hurts bots";

/// Reason for a bot that loses health but mostly lives on.
const SELDOM: &str = "zones seldom or never kill it, so the health that they take away is left out";

/// Adds the life time of a bot to its records, or the reason why it gets none.
pub(crate) fn add(fate: &Fate, effect: &mut Effect) {
    let Some(life) = fate.life() else {
        effect.reasons.extend(fate.is_hurt.then_some(SELDOM));
        return;
    };
    effect.reasons.extend((!life.is_fixed).then_some(VARIES));
    effect.records.extend([
        ("LifeTime?", Value::Bool(true)),
        ("LifeTime", number(life.time.max(FRAME))),
    ]);
}
