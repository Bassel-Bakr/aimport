//! Writes the stop of a bot again and again as a movement ability with a duration and no speed. It
//! keeps the bot in place for that time, while gravity still pulls it down (docs/porting-followup.md,
//! C-031 and C-049). The bot tries it like its other abilities (see [`super::abilities`]).

use crate::dash::abilities::Timing;
use crate::dash::abilities::Tries;
use crate::write::format_number;
use crate::file::sections::Sections;
use crate::file::sections::show;
use crate::file::templates::DASH;
use crate::read::profiles::SHORTEST_TRY;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Freeze;
use contracts::report::Report;

/// Reason for stops of random length.
const SAME_TIME: &str = "its stops all last as long as their mean";

/// Reason for random times between two stops.
const SPREAD: &str = "the times between its stops are random in another way, with the same mean";

/// Reason for a bot that moves when it stops.
const AT_ONCE: &str = "it stops at once and not by braking";

/// Returns how often a bot stops, if it does.
pub(crate) fn timing(bot: &Bot) -> Option<Timing> {
    let freeze = &bot.freeze.as_ref()?.value;
    Some(Timing {
        pause: freeze.pause,
        waits: freeze.waits,
    })
}

/// Writes the ability for the stops of a bot with this name, which tries its abilities like this, and
/// returns the name of the ability.
pub(crate) fn write(
    bot: &Bot,
    name: &str,
    tries: Option<Tries>,
    sections: &mut Sections,
    report: &mut Report,
) -> Option<String> {
    let freeze = bot.freeze.as_ref()?;
    let mut settings = tries?.charge(timing(bot)?);
    let time = freeze.value.time.mean().max(SHORTEST_TRY);
    settings.extend([
        ("AbilityDuration", format_number(time)),
        ("NegateGravityForDuration", false.to_string()),
    ]);
    let name = sections.add(&DASH, &format!("{name} Stop"), settings);
    let reasons = Vec::from_iter(losses(&freeze.value, bot));
    report.add_value(freeze, Some(show(&DASH, &name)), &reasons);
    Some(name)
}

/// Says what the ability cannot do like the stops of a bot.
fn losses(freeze: &Freeze, bot: &Bot) -> impl Iterator<Item = &'static str> + use<> {
    let reasons = [
        (freeze.time.min < freeze.time.max, SAME_TIME),
        (freeze.pause.min < freeze.pause.max, SPREAD),
        (bot.moves_level(), AT_ONCE),
    ];
    let reasons = reasons.into_iter().filter(|(is_lost, _)| *is_lost);
    reasons.map(|(_, reason)| reason)
}
