//! Writes the movement abilities of a bot: its dash, its push up and its stop.
//!
//! The bot tries all of them in the same even steps, and wants to by the same chance at each step,
//! drawn anew each step. An ability only works once it has got its charge back, which starts with its
//! last use. The least random times between two uses decide the chance, and the charge of each ability
//! keeps its mean time (docs/porting-followup.md, C-031 and C-049). A push at a beat that is alone sets the steps itself
//! (docs/game-logic.md).

use crate::KOVAAKS;
use crate::common::tries::{Timing, Tries};
use crate::dash::write as dashes;
use crate::file::sections::{Pair, Sections};
use crate::file::text::format_number;
use crate::flight::write as boosts;
use crate::reaction::freezes;
use contracts::report::Report;
use contracts::scenario::profiles::Bot;

/// Places in the list of abilities of a character.
const PLACES: usize = 4;

/// What follows the name of an ability in the list of a character.
const EXTENSION: &str = ".abilmov";

/// The settings of a bot for its abilities.
#[derive(Debug, Default)]
pub(crate) struct Settings {
    /// Those of its profile.
    pub(crate) bot: Vec<Pair>,
    /// Those of its character.
    pub(crate) character: Vec<Pair>,
}

/// Writes the abilities of a bot with this name, and returns the other settings for them.
pub(crate) fn write(
    bot: &Bot,
    name: &str,
    sections: &mut Sections,
    report: &mut Report,
) -> Settings {
    let others = [dashes::timing(bot), freezes::timing(bot)];
    let is_alone = others.iter().all(Option::is_none);
    let beat = boosts::beat(bot).filter(|_| is_alone);
    let timings = others.into_iter().chain([boosts::timing(bot)]);
    let tries = beat.or_else(|| tries(timings.flatten()));
    let names = [
        dashes::write(bot, name, tries, sections, report),
        boosts::write(bot, name, tries, sections, report),
        freezes::write(bot, name, tries, sections, report),
    ];
    let names = Vec::from_iter(names.into_iter().flatten().take(PLACES));
    if names.is_empty() {
        return Settings::default();
    }
    Settings {
        bot: tries.map_or(Vec::new(), |tries| try_settings(&tries)),
        character: vec![("AbilityProfileNames", list(&names))],
    }
}

/// Returns how a bot tries abilities that it uses this often, if it uses any by itself. A whole
/// number of steps fits into the shortest time between two uses.
fn tries(timings: impl Iterator<Item = Timing> + Clone) -> Option<Tries> {
    let shortest = timings
        .clone()
        .map(|it| it.pause.min)
        .min_by(f64::total_cmp)?;
    let count = (shortest / KOVAAKS.write_abilities.step).round().max(1.0);
    let spread = |timing: Timing| (timing.pause.max - timing.pause.min) / 2.0;
    Some(Tries {
        step: (shortest / count).max(KOVAAKS.common_ability.shortest_try),
        wait: timings.map(spread).min_by(f64::total_cmp)?,
    })
}

/// Returns the settings of a bot that tries its abilities like this.
fn try_settings(tries: &Tries) -> Vec<Pair> {
    let time = format_number(tries.step);
    vec![
        ("AbilityUseTimer", time.clone()),
        (
            "UseAbilityFrequency",
            format_number(tries.step / (tries.wait + tries.step)),
        ),
        ("UseAbilityFreqMinTime", time.clone()),
        ("UseAbilityFreqMaxTime", time),
    ]
}

/// Returns the list of abilities of a character, which has four places.
fn list(names: &[String]) -> String {
    let places = (0..PLACES).map(|place| {
        names
            .get(place)
            .map_or(String::new(), |name| format!("{name}{EXTENSION}"))
    });
    Vec::from_iter(places).join(";")
}
