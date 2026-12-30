//! Says why an event of a bot is lost (docs/porting-followup.md, C-065 and C-069).

use crate::common::events::acts::only_turns;
use crate::common::events::read::{Event, ON_BLINK};
use crate::file::files::Profile;

/// Reason for an event that nothing is known about.
const UNKNOWN: &str = "this event is not converted yet";

/// Reason for an event after each blink of a bot that has none.
const NO_BLINK: &str = "it never happens, because the bot does not blink";

/// Reason for an event that lets a bot fly whose flight has a name in other small or capital letters than in the game.
const NO_FLIGHT: &str =
    "it never moves the bot, because `Fly System` is not written in capitals as in the game";

/// Reasons for effects that no other game has.
const EFFECTS: [(&str, &str); 3] = [
    (
        "TIME PENALTY",
        "no other known game takes time away during a run",
    ),
    (
        "POINTS PENALTY",
        "no other known game takes points away while a bot is alive",
    ),
    (
        "POINTS BONUS",
        "no other known game gives points when a bot appears or by a timer",
    ),
];

/// Returns the reason why an event of a bot is lost.
pub(crate) fn reason(event: &Event, bot: &Profile) -> &'static str {
    if event.starts_with(ON_BLINK) && !bot.flag("EnableBlink?") {
        return NO_BLINK;
    }
    if event.does("FLY UP/DOWN") && only_turns(bot) {
        return NO_FLIGHT;
    }
    let mut effects = EFFECTS.into_iter();
    let found = effects.find(|(effect, _)| event.does(effect));
    found.map_or(UNKNOWN, |(_, reason)| reason)
}
