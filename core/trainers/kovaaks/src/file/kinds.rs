//! The kinds of profile sections that are converted, with all keys of each
//! (docs/kovaaks-sce-format.md, appendix A).
//!
//! A key that older files lack has the value that most files give it. The tests
//! over the installed files show that no key is missing here.

#[cfg(test)]
mod tests;

use std::sync::LazyLock;

use crate::file::format::{Line, Section};
use support::settings::{Group, Numbers, Settings};

/// The settings that are not worth a reason for each profile.
pub(crate) const DETAILS: &str = "looks, sounds and some details of movement and weapons";

/// Reason for [`DETAILS`].
pub(crate) const UNCONVERTED: &str = "they are not converted yet";

/// Reason for the abilities of characters that are lost.
pub(crate) const ABILITIES: &str = "abilities are not converted yet";

/// A kind of profile sections.
pub(crate) struct Kind {
    /// Name of the sections, without the brackets.
    pub(crate) name: &'static str,
    /// Every known key. The last group often has looks, sounds and details of what other reasons
    /// name, or of what has no effect here. [`DETAILS`] reports them once for a whole scenario.
    groups: Vec<Group>,
    /// The keys that must have a number.
    numbers: Numbers,
}

impl Kind {
    /// Builds a kind from the file of its table. The game takes all numbers as they are written (0x1411a03e0).
    fn new(name: &'static str, table: &str) -> Self {
        let groups: Vec<Group> = constants::read(table);
        let numbers = groups.iter().flat_map(Group::numbers);
        let numbers = Numbers::any(numbers.collect::<Vec<_>>());
        Self {
            name,
            groups,
            numbers,
        }
    }

    /// Reads the settings of a section. Without one, all are at their defaults.
    pub(crate) fn read<'a>(&'static self, section: Option<&'a Section>) -> Settings<'a> {
        let lines = section.map_or(&[][..], |section| &section.lines);
        self.settings(pairs(lines))
    }

    /// Reads a section whose values are already those that the game takes from them. Without one, all are at their defaults.
    pub(crate) fn plain<'a>(&'static self, section: Option<&'a Section>) -> Settings<'a> {
        let lines = section.map_or(&[][..], |section| &section.lines);
        let pairs = pairs(lines).filter(|(key, _)| !is_numbered(key));
        Settings::new(pairs.collect(), &self.groups, &Numbers::new([]))
    }

    /// Returns a profile with these settings, which are already those that the game takes.
    pub(crate) fn with<'a>(&'static self, pairs: &'a [(String, String)]) -> Settings<'a> {
        let pairs = pairs
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()));
        Settings::new(pairs.collect(), &self.groups, &Numbers::new([]))
    }

    /// Takes the keys and values of a section.
    pub(crate) fn settings<'a>(
        &'static self,
        pairs: impl Iterator<Item = (&'a str, &'a str)>,
    ) -> Settings<'a> {
        let pairs = pairs.filter(|(key, _)| !is_numbered(key));
        Settings::new(pairs.collect(), &self.groups, &self.numbers)
    }
}

/// Returns the keys and values of a block.
pub(crate) fn pairs<'a>(lines: &'a [Line]) -> impl Iterator<Item = (&'a str, &'a str)> {
    lines.iter().filter_map(|line| match line {
        Line::Pair { key, value } => Some((key.as_ref(), value.as_ref())),
        Line::Other(_) => None,
    })
}

/// Tells whether a key is for one shot or bullet, such as `PSR12`. Another
/// setting says whether the weapon uses these keys.
fn is_numbered(key: &str) -> bool {
    let number = key.strip_prefix("PSR").or(key.strip_prefix("PBS"));
    number.is_some_and(|number| number.parse::<u32>().is_ok())
}

/// Bots.
pub(crate) static BOT: LazyLock<Kind> =
    LazyLock::new(|| Kind::new("Bot Profile", "kovaaks/settings/bot"));

/// Bots that take turns in one slot.
pub(crate) static ROTATION: LazyLock<Kind> =
    LazyLock::new(|| Kind::new("Bot Rotation Profile", "kovaaks/settings/rotation"));

/// Bodies of the player and the bots.
pub(crate) static CHARACTER: LazyLock<Kind> =
    LazyLock::new(|| Kind::new("Character Profile", "kovaaks/settings/character"));

/// Melee abilities, of which only the pushes matter.
pub(crate) static MELEE: LazyLock<Kind> =
    LazyLock::new(|| Kind::new("Melee Ability Profile", "kovaaks/settings/melee"));

/// Movement abilities, of which dashes, pushes up and those that take health are converted.
pub(crate) static DASH: LazyLock<Kind> =
    LazyLock::new(|| Kind::new("Movement Ability Profile", "kovaaks/settings/dash"));

/// Abilities that change the speed of a bot for a time.
pub(crate) static SPRINT: LazyLock<Kind> =
    LazyLock::new(|| Kind::new("Sprint Ability Profile", "kovaaks/settings/sprint"));

/// Abilities that shoot a weapon, of which only those count with which a bot kills itself.
pub(crate) static GUN: LazyLock<Kind> =
    LazyLock::new(|| Kind::new("Weapon Ability Profile", "kovaaks/settings/weapon_ability"));

/// Abilities that take a character back to where it was. Only the simulation knows them.
pub(crate) static RECALL: LazyLock<Kind> =
    LazyLock::new(|| Kind::new("Recall Ability Profile", "kovaaks/settings/recall"));

/// The ways in which bots aim. They only count for whether a bot shoots.
pub(crate) static AIM: LazyLock<Kind> =
    LazyLock::new(|| Kind::new("Aim Profile", "kovaaks/settings/aim"));

/// Movement of bots.
pub(crate) static DODGE: LazyLock<Kind> =
    LazyLock::new(|| Kind::new("Dodge Profile", "kovaaks/settings/dodge"));

/// Weapons.
pub(crate) static WEAPON: LazyLock<Kind> =
    LazyLock::new(|| Kind::new("Weapon Profile", "kovaaks/settings/weapon"));

/// All kinds.
static ALL: [&LazyLock<Kind>; 11] = [
    &BOT, &ROTATION, &CHARACTER, &MELEE, &DASH, &SPRINT, &GUN, &RECALL, &AIM, &DODGE, &WEAPON,
];

/// Reads the tables of all kinds.
pub(crate) fn load() {
    ALL.into_iter().for_each(|kind| {
        LazyLock::force(kind);
    });
}

/// Returns the kind of a section by its name.
pub(crate) fn named(name: &str) -> Option<&'static Kind> {
    ALL.into_iter()
        .map(|kind| &**kind)
        .find(|kind| kind.name == name)
}
