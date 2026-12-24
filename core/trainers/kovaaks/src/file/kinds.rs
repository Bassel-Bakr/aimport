//! The kinds of profile sections that are converted, with all keys of each
//! (docs/kovaaks-sce-format.md, appendix A).
//!
//! A key that older files lack has the value that most files give it. The tests
//! over the installed files show that no key is missing here.

#[cfg(test)]
mod tests;

use crate::file::format::Line;
use crate::file::format::Section;
use support::settings::Group;
use support::settings::Numbers;
use support::settings::Settings;
use support::tables as tables;
use support::tables::Table;

/// Reason for the settings that are not worth a reason for each profile.
pub(crate) const DETAILS: &str =
    "looks, sounds and some details of movement and weapons are not converted yet";

/// Reason for the abilities of characters that are lost.
pub(crate) const ABILITIES: &str = "abilities are not converted yet";

/// Settings that may be negative. All other numbers must not be.
const SIGNED: [&str; 14] = [
    "HealthRegenPerSec",
    "MainBBHeadOffset",
    "SpawnXOffset",
    "SpawnYOffset",
    "VerticalSpawnOffset",
    "MinRecoilHoriz",
    "KnockbackFactor",
    "KnockbackFactorAir",
    "FlatKnockbackHorizontal",
    "FlatKnockbackHorizontalMin",
    "FlatKnockbackVertical",
    "FlatKnockbackVerticalMin",
    "MainVelocity",
    "UpVelocity",
];

/// A kind of profile sections.
pub(crate) struct Kind {
    /// Name of the sections, without the brackets.
    pub name: &'static str,
    /// Every known key. The last group often has looks, sounds and details of what other reasons
    /// name, or of what has no effect here. [`DETAILS`] reports them once for a whole scenario.
    groups: Vec<Group>,
    /// The keys that must have a number.
    numbers: Numbers,
}

impl Kind {
    /// Builds a kind with the content of its table.
    fn new(name: &'static str, table: &'static str) -> Self {
        let groups: Vec<Group> = tables::read(table);
        let numbers = groups.iter().flat_map(Group::numbers);
        let numbers = Numbers::new(numbers.map(|key| (key, lowest(key))));
        Self {
            name,
            groups,
            numbers,
        }
    }

    /// Reads the settings of a section. Without one, all are at their defaults.
    pub fn read<'a>(&'static self, section: Option<&'a Section>) -> Settings<'a> {
        let lines = section.map_or(&[][..], |section| &section.lines);
        self.settings(pairs(lines))
    }

    /// Takes the keys and values of a section.
    pub fn settings<'a>(
        &'static self,
        pairs: impl Iterator<Item = (&'a str, &'a str)>,
    ) -> Settings<'a> {
        let pairs = pairs.filter(|(key, _)| !is_numbered(key));
        Settings::new(pairs.collect(), &self.groups, &self.numbers)
    }
}

/// Returns the lowest usable value of a number.
fn lowest(key: &str) -> f64 {
    if SIGNED.contains(&key) {
        f64::from(f32::MIN)
    } else {
        0.0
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
pub(crate) static BOT: Table<Kind> =
    Table::new(|| Kind::new("Bot Profile", include_str!("../settings/bot.json")));

/// Bots that take turns in one slot.
pub(crate) static ROTATION: Table<Kind> = Table::new(|| {
    Kind::new(
        "Bot Rotation Profile",
        include_str!("../settings/rotation.json"),
    )
});

/// Bodies of the player and the bots.
pub(crate) static CHARACTER: Table<Kind> = Table::new(|| {
    Kind::new(
        "Character Profile",
        include_str!("../settings/character.json"),
    )
});

/// Melee abilities, of which only the pushes matter.
pub(crate) static MELEE: Table<Kind> = Table::new(|| {
    Kind::new(
        "Melee Ability Profile",
        include_str!("../settings/melee.json"),
    )
});

/// Movement abilities, of which dashes, pushes up and those that take health are converted.
pub(crate) static DASH: Table<Kind> = Table::new(|| {
    Kind::new(
        "Movement Ability Profile",
        include_str!("../settings/dash.json"),
    )
});

/// Abilities that change the speed of a bot for a time.
pub(crate) static SPRINT: Table<Kind> = Table::new(|| {
    Kind::new(
        "Sprint Ability Profile",
        include_str!("../settings/sprint.json"),
    )
});

/// Abilities that shoot a weapon, of which only those count with which a bot kills itself.
pub(crate) static GUN: Table<Kind> = Table::new(|| {
    Kind::new(
        "Weapon Ability Profile",
        include_str!("../settings/weapon_ability.json"),
    )
});

/// The ways in which bots aim. They only count for whether a bot shoots.
pub(crate) static AIM: Table<Kind> =
    Table::new(|| Kind::new("Aim Profile", include_str!("../settings/aim.json")));

/// Movement of bots.
pub(crate) static DODGE: Table<Kind> =
    Table::new(|| Kind::new("Dodge Profile", include_str!("../settings/dodge.json")));

/// Weapons.
pub(crate) static WEAPON: Table<Kind> =
    Table::new(|| Kind::new("Weapon Profile", include_str!("../settings/weapon.json")));
