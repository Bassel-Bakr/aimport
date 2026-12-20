//! Writes the dash of a bot as a movement ability.
//!
//! The bot tries its ability in even steps. That only works once the ability has got its charge back,
//! which starts with the last use, and while the bot wants to. If the times between two dashes are
//! random, it decides about that at each step by a chance, so the mean time is right. A dash that hits
//! make is a reaction to damage at once, and the bot never tries it (docs/porting-followup.md, C-046).

use super::format_number;
use super::sections::{Pair, Sections, show};
use super::templates::DASH;
use crate::games::kovaaks::profiles::SHORTEST_TRY;
use crate::model::profiles::{Bot, Dash, Heading, Pattern};
use crate::report::Report;

/// Time in seconds between two tries of a bot, as most files have it.
const STEP: f64 = 0.1;

/// What follows the name of the only ability in the list of a character, which has four places.
const ONLY: &str = ".abilmov;;;";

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

/// The settings of a bot for its dash.
#[derive(Debug, Default)]
pub(super) struct Settings {
    /// Those of its profile.
    pub bot: Vec<Pair>,
    /// Those of its character.
    pub character: Vec<Pair>,
}

/// Writes the ability for the dash of a bot with this name, and returns the other settings for it.
pub(super) fn write(
    bot: &Bot,
    name: &str,
    sections: &mut Sections,
    report: &mut Report,
) -> Settings {
    let Some(dash) = &bot.dash else {
        return Settings::default();
    };
    if is_side(dash.value.heading) && !bot.has_direction() {
        report.add_value(dash, None, &[NO_SIDES]);
        return Settings::default();
    }
    let step = step(&dash.value);
    let speed = bot.character.movement.speed;
    let mut settings = ability(&dash.value, step, speed);
    if let Some(chance) = dash.value.hits {
        settings.extend(reaction(&dash.value, chance));
    }
    let name = sections.add(&DASH, name, settings);
    let reasons = Vec::from_iter(losses(&dash.value, bot));
    report.add_value(dash, Some(show(&DASH, &name)), &reasons);
    if dash.value.hits.is_some() {
        let only = format!("{name}{ONLY}");
        return Settings {
            bot: Vec::new(),
            character: vec![("AbilityProfileNames", only)],
        };
    }
    let wait = (dash.value.pause.max - dash.value.pause.min) / 2.0;
    let time = format_number(step);
    Settings {
        bot: vec![
            ("AbilityUseTimer", time.clone()),
            ("UseAbilityFrequency", format_number(step / (wait + step))),
            ("UseAbilityFreqMinTime", time.clone()),
            ("UseAbilityFreqMaxTime", time),
        ],
        character: vec![("AbilityProfileNames", format!("{name}{ONLY}"))],
    }
}

/// Returns the time between two tries, of which a whole number fits into the shortest time between two
/// dashes.
fn step(dash: &Dash) -> f64 {
    let count = (dash.pause.min / STEP).round().max(1.0);
    (dash.pause.min / count).max(SHORTEST_TRY)
}

/// Tells whether a dash always leads to the same side.
fn is_side(heading: Heading) -> bool {
    matches!(heading, Heading::Left | Heading::Right)
}

/// Tells whether a dash follows the keys of the bot and not its view.
fn is_along(heading: Heading) -> bool {
    heading == Heading::Moving || is_side(heading)
}

/// Returns the settings of the ability, for a bot with this speed. Its charge is back half a step
/// before the try that uses it, so that rounded times do not matter. After a dash along its movement,
/// the bot goes on with its own speed.
fn ability(dash: &Dash, step: f64, speed: f64) -> Vec<Pair> {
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
    let charge = (dash.pause.min - step / 2.0).max(0.0);
    let charges = f64::from(!dash.waits);
    vec![
        ("ChargesOnSpawn", format_number(charges)),
        ("ChargeTimer", format_number(charge)),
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
