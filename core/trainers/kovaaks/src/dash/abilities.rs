//! Writes the movement abilities of a bot: its dash, its push up and its stop.
//!
//! The bot tries all of them in the same even steps, and wants to by the same chance at each step,
//! drawn anew each step. An ability only works once it has got its charge back, which starts with its
//! last use. The least random times between two uses decide the chance, and the charge of each ability
//! keeps its mean time (docs/porting-followup.md, C-031 and C-049).

use crate::dash::write as dashes;
use crate::file::sections::Pair;
use crate::file::sections::Sections;
use crate::flight::write as boosts;
use crate::reaction::write as freezes;
use crate::read::profiles::SHORTEST_TRY;
use crate::write::format_number;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Range;
use contracts::report::Report;

/// Time in seconds between two tries of a bot, as most files have it.
const STEP: f64 = 0.1;

/// Places in the list of abilities of a character.
const PLACES: usize = 4;

/// What follows the name of an ability in the list of a character.
const EXTENSION: &str = ".abilmov";

/// The settings of a bot for its abilities.
#[derive(Debug, Default)]
pub(crate) struct Settings {
    /// Those of its profile.
    pub bot: Vec<Pair>,
    /// Those of its character.
    pub character: Vec<Pair>,
}

/// How often a bot uses an ability by itself.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Timing {
    /// Time from one use to the next.
    pub pause: Range,
    /// Whether the bot waits that long before its first use, each time that it appears.
    pub waits: bool,
}

/// How a bot tries its abilities.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tries {
    /// Time between two tries.
    pub step: f64,
    /// Mean time that the bot does not want to, once an ability is ready.
    pub wait: f64,
}

impl Tries {
    /// Returns the settings of an ability that the bot uses by itself this often. Its charge is back
    /// half a step before the try that uses it, so that rounded times do not matter.
    pub fn charge(&self, timing: Timing) -> Vec<Pair> {
        let charge = (timing.pause.mean() - self.wait - self.step / 2.0).max(0.0);
        vec![
            ("ChargesOnSpawn", format_number(f64::from(!timing.waits))),
            ("ChargeTimer", format_number(charge)),
        ]
    }
}

/// Writes the abilities of a bot with this name, and returns the other settings for them.
pub(crate) fn write(
    bot: &Bot,
    name: &str,
    sections: &mut Sections,
    report: &mut Report,
) -> Settings {
    let timings = [
        dashes::timing(bot),
        boosts::timing(bot),
        freezes::timing(bot),
    ];
    let tries = tries(timings.into_iter().flatten());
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
    let count = (shortest / STEP).round().max(1.0);
    let spread = |timing: Timing| (timing.pause.max - timing.pause.min) / 2.0;
    Some(Tries {
        step: (shortest / count).max(SHORTEST_TRY),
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
