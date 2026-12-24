//! Writes the dash of a bot as a movement ability.
//!
//! The bot tries it like its other abilities (see [`super::abilities`]). If the times between two
//! dashes are random, it decides about that at each step by a chance, so the mean time is right. A
//! dash that hits make is a reaction to damage at once, and the bot never tries it
//! (docs/porting-followup.md, C-046).

use crate::dash::abilities::Timing;
use crate::dash::abilities::Tries;
use crate::file::sections::Pair;
use crate::file::sections::Sections;
use crate::file::sections::show;
use crate::file::templates::DASH;
use crate::read::profiles::SHORTEST_TRY;
use crate::write::format_number;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Dash;
use contracts::model::profiles::Heading;
use contracts::model::profiles::Pattern;
use contracts::report::Report;

/// Reason for random times between two dashes.
const SPREAD: &str = "the times between its dashes are random in another way, with the same mean";

/// Reason for a dash to one side.
const ONE_SIDE: &str = "its dashes follow its movement and not always the same side";

/// Reason for a bot that stands still and dashes to one side.
const NO_SIDES: &str = "it does not dash to the sides";

/// Reason for a bot that dashes along its movement and sometimes stands still.
const AHEAD: &str = "it dashes ahead while it makes a pause";

/// Reason for a bot that moves on in another direction than that of its dash.
const STOPS: &str = "it stands still for a moment after a dash";

/// Returns how often a bot makes its dash by itself, if it does.
pub(crate) fn timing(bot: &Bot) -> Option<Timing> {
    let dash = &bot.dash.as_ref()?.value;
    let is_timed = dash.hits.is_none() && can_dash(dash, bot);
    is_timed.then_some(Timing {
        pause: dash.pause,
        waits: dash.waits,
    })
}

/// Tells whether a bot can make its dash: one to a side needs a direction.
fn can_dash(dash: &Dash, bot: &Bot) -> bool {
    !is_side(dash.heading) || bot.has_direction()
}

/// Writes the ability for the dash of a bot with this name, which tries its abilities like this, and
/// returns the name of the ability.
pub(crate) fn write(
    bot: &Bot,
    name: &str,
    tries: Option<Tries>,
    sections: &mut Sections,
    report: &mut Report,
) -> Option<String> {
    let dash = bot.dash.as_ref()?;
    if !can_dash(&dash.value, bot) {
        report.add_value(dash, None, &[NO_SIDES]);
        return None;
    }
    let speed = bot.character.movement.speed;
    let mut settings = ability(&dash.value, speed);
    if let Some(chance) = dash.value.hits {
        settings.extend(reaction(&dash.value, chance));
    } else if let (Some(tries), Some(timing)) = (tries, timing(bot)) {
        settings.extend(tries.charge(timing));
    }
    let name = sections.add(&DASH, name, settings);
    let reasons = Vec::from_iter(losses(&dash.value, bot));
    report.add_value(dash, Some(show(&DASH, &name)), &reasons);
    Some(name)
}

/// Tells whether a dash always leads to the same side.
pub(crate) fn is_side(heading: Heading) -> bool {
    matches!(heading, Heading::Left | Heading::Right)
}

/// Tells whether a dash follows the keys of the bot and not its view.
pub(crate) fn is_along(heading: Heading) -> bool {
    heading == Heading::Moving || is_side(heading)
}

/// Returns the settings of the ability without its charge, for a bot with this speed. After a dash
/// along its movement, the bot goes on with its own speed.
fn ability(dash: &Dash, speed: f64) -> Vec<Pair> {
    let time = dash.time.max(SHORTEST_TRY);
    let dash_speed = dash.way / time;
    let rest = if is_along(dash.heading) {
        (speed / dash_speed).min(1.0)
    } else {
        0.0
    };
    let direction = if dash.heading == Heading::Back {
        -1.0
    } else {
        1.0
    };
    vec![
        ("AbilityDuration", format_number(time)),
        ("MainVelocity", format_number(direction * dash_speed)),
        (
            "MainVelocitySetToMovementKeys",
            is_along(dash.heading).to_string(),
        ),
        ("EndVelocityFactor", format_number(rest)),
    ]
}

/// Returns the settings of an ability that only hits use, with a chance that each one does. Its charge
/// is back by the end of the dash, and so is the reaction.
fn reaction(dash: &Dash, chance: f64) -> Vec<Pair> {
    let ready = format_number(dash.time.max(SHORTEST_TRY));
    vec![
        ("AIUseInCombat", false.to_string()),
        ("AIUseOutOfCombat", false.to_string()),
        ("ChargesOnSpawn", format_number(1.0)),
        ("ChargeTimer", ready.clone()),
        ("AIDamageReaction", true.to_string()),
        ("AIDamageReactionIgnoreChance", format_number(1.0 - chance)),
        ("AIDamageReactionMinDelay", format_number(0.0)),
        ("AIDamageReactionMaxDelay", format_number(0.0)),
        ("AIDamageReactionCooldown", ready),
        ("AIDamageReactionThreshold", format_number(0.0)),
    ]
}

/// Says what the ability cannot do like the dash of a bot.
fn losses(dash: &Dash, bot: &Bot) -> impl Iterator<Item = &'static str> + use<> {
    let is_along = is_along(dash.heading);
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    let reasons = [
        (dash.pause.min < dash.pause.max, SPREAD),
        (is_side(dash.heading), ONE_SIDE),
        (is_along && patterns.any(Pattern::stands_still), AHEAD),
        (!is_along && bot.moves_level(), STOPS),
    ];
    let reasons = reasons.into_iter().filter(|(is_lost, _)| *is_lost);
    reasons.map(|(_, reason)| reason)
}
