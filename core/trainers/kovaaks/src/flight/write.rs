//! Writes the push up that a bot gives itself again and again as a movement ability without a
//! duration. It sets the speed up once, and may add to the level speed. The bot tries it like its
//! other abilities (see [`super::abilities`]), and only on the ground unless the push also comes in
//! the air (docs/porting-followup.md, C-034 and C-049).

use crate::dash::abilities::Timing;
use crate::dash::abilities::Tries;
use crate::dash::write::is_along;
use crate::dash::write::is_side;
use crate::file::sections::Pair;
use crate::file::sections::Sections;
use crate::file::sections::show;
use crate::file::templates::DASH;
use crate::write::format_number;
use contracts::model::profiles::Boost;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Heading;
use contracts::report::Report;

/// Time in seconds that nobody notices.
const UNNOTICED: f64 = 0.02;

/// Reason for random times between two pushes.
const SPREAD: &str =
    "the times between its pushes up are random in another way, with the same mean";

/// Reason for a push that leads to one side.
const ONE_SIDE: &str = "its pushes follow its movement and not always the same side";

/// Reason for a bot that pushes itself up sooner after a landing.
const LANDING: &str = "it pushes itself up sooner after a landing";

/// Returns how often a bot pushes itself up, if it does.
pub(crate) fn timing(bot: &Bot) -> Option<Timing> {
    let boost = &bot.boost.as_ref()?.value;
    Some(Timing {
        pause: boost.pause,
        waits: boost.waits,
    })
}

/// Writes the ability for the push up of a bot with this name, which tries its abilities like this,
/// and returns the name of the ability.
pub(crate) fn write(
    bot: &Bot,
    name: &str,
    tries: Option<Tries>,
    sections: &mut Sections,
    report: &mut Report,
) -> Option<String> {
    let boost = bot.boost.as_ref()?;
    let tries = tries?;
    let mut settings = tries.charge(timing(bot)?);
    settings.extend(ability(&boost.value));
    let name = sections.add(&DASH, &format!("{name} Push"), settings);
    let reasons = Vec::from_iter(losses(&boost.value, tries));
    report.add_value(boost, Some(show(&DASH, &name)), &reasons);
    Some(name)
}

/// Returns the settings of the ability without its charge.
fn ability(boost: &Boost) -> Vec<Pair> {
    let (speed, follows_keys) = boost.along.map_or((0.0, true), |along| {
        let direction = if along.heading == Heading::Back {
            -1.0
        } else {
            1.0
        };
        (direction * along.speed, is_along(along.heading))
    });
    vec![
        ("AbilityDuration", format_number(0.0)),
        ("UpVelocity", format_number(boost.speed)),
        ("MainVelocity", format_number(speed)),
        ("MainVelocitySetToMovementKeys", follows_keys.to_string()),
        ("AIUseInAir", boost.in_air.to_string()),
        ("HealthRestore", format_number(boost.health)),
    ]
}

/// Says what the ability cannot do like the push up of a bot that tries its abilities like this.
fn losses(boost: &Boost, tries: Tries) -> impl Iterator<Item = &'static str> + use<> {
    let soon = tries.step + 2.0 * tries.wait + UNNOTICED;
    let to_side = boost.along.is_some_and(|along| is_side(along.heading));
    let reasons = [
        (boost.pause.min < boost.pause.max, SPREAD),
        (to_side, ONE_SIDE),
        (!boost.in_air && boost.delay.max > soon, LANDING),
    ];
    let reasons = reasons.into_iter().filter(|(is_lost, _)| *is_lost);
    reasons.map(|(_, reason)| reason)
}
