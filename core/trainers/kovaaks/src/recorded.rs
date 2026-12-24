//! What only the tables of KovaaKs have (docs/porting-followup.md, C-027): the random numbers of the
//! game, and the settings of a section.

use crate::Kovaaks;
use crate::file::format::{Line, Section};
use crate::file::kinds::Kind;
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Bot, Held, Range};
use contracts::trainer::{Trainer, find_nothing};
use support::settings::Settings;

pub(crate) use support::recorded::Finding;
pub(crate) use support::recorded::Known;
pub(crate) use support::recorded::Row;
pub(crate) use support::recorded::Table;
pub(crate) use support::recorded::compare;
pub(crate) use support::recorded::compare_equal;
pub(crate) use support::recorded::compare_within;
pub(crate) use support::recorded::drawn;
pub(crate) use support::recorded::shown;

/// Highest random number of the game.
const HIGHEST_DICE: f64 = 32767.0;

/// Reads what only these tables have from the cells of a row.
pub(crate) trait Cells {
    /// Returns the random numbers of a row, from 0 to 1.
    fn dice(&self) -> Vec<f64>;

    /// Returns the random numbers in one of the columns for them, from 0 to 1.
    fn dice_of(&self, column: &str) -> Vec<f64>;

    /// Returns the random number that draws the same time from a range if the lower one of its two
    /// settings always comes first, which a row may have the other way round.
    fn dice_between(&self, dice: f64, keys: [&str; 2]) -> f64;

    /// Builds a section with some settings, and one for each column with its name.
    fn section<'a>(&'a self, kind: &Kind, others: &[(&'a str, &'a str)]) -> Section<'a>;

    /// Reads the settings of such a section.
    fn settings<'a>(&'a self, kind: &'static Kind, others: &[(&'a str, &'a str)]) -> Settings<'a>;
}

impl Cells for Row<'_> {
    /// Returns the random numbers of a row, from 0 to 1.
    fn dice(&self) -> Vec<f64> {
        self.dice_of("dice")
    }

    /// Returns the random numbers in one of the columns for them, from 0 to 1.
    fn dice_of(&self, column: &str) -> Vec<f64> {
        let dice = self.numbers(column).into_iter();
        dice.map(|number| number / HIGHEST_DICE).collect()
    }

    /// Returns the random number that draws the same time from a range if the lower one of its two
    /// settings always comes first, which a row may have the other way round.
    fn dice_between(&self, dice: f64, [first, second]: [&str; 2]) -> f64 {
        if self.number(first) > self.number(second) {
            1.0 - dice
        } else {
            dice
        }
    }

    /// Builds a section with some settings, and one for each column with its name.
    fn section<'a>(&'a self, kind: &Kind, others: &[(&'a str, &'a str)]) -> Section<'a> {
        let lines = self.named_cells().chain(others.iter().copied());
        let lines = lines.map(|(key, value)| Line::Pair {
            key: key.into(),
            value: value.into(),
        });
        Section {
            name: kind.name.into(),
            lines: lines.collect(),
        }
    }

    /// Reads the settings of such a section.
    fn settings<'a>(&'a self, kind: &'static Kind, others: &[(&'a str, &'a str)]) -> Settings<'a> {
        kind.settings(self.named_cells().chain(others.iter().copied()))
    }
}

/// Compares when a bot holds a key with a cell such as `held 0.6`. The game draws the time with
/// the opposite of the random number for the chance, between two settings. Without any chance the
/// time does not matter.
pub(crate) fn compare_key(
    row: &Row,
    column: &str,
    times: [&str; 2],
    key: Option<(Range, Held)>,
) -> Finding {
    let dice = row.dice()[0];
    let state = match key {
        Some((interval, Held::ByChance(chance))) => {
            let state = if dice < chance { "held" } else { "up" };
            let time = drawn(interval, row.dice_between(1.0 - dice, times));
            format!("{state} {}", shown(time))
        }
        _ => "up".to_owned(),
    };
    let expected = row.text(column);
    if key.is_none() && expected.starts_with("up") {
        return Finding::Same;
    }
    compare_equal(state.as_str(), expected)
}

/// Reads a scenario with one bot that has the same character as the player.
pub(crate) fn scenario(top: &str, bot: &str, character: &str) -> Scenario {
    let text = format!(
        "PlayerProfile=Me\nAddedBots=A.bot\nMapName=Box.map\n{top}\n\
         [Bot Profile]\nName=A\nCharacterProfile=Me\n{bot}\n\
         [Character Profile]\nName=Me\n{character}\n[Map Data]\nreflex map version 8"
    );
    let found = Kovaaks.read(text.as_bytes(), "File", &find_nothing);
    found.expect("the scenario is valid").0
}

/// Returns the bot of such a scenario.
pub(crate) fn bot(scenario: &Scenario) -> &Bot {
    let bot = scenario.bots.value.kinds[0].profile.as_ref();
    &bot.expect("the bot is there").value
}
