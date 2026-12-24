//! The profile sections of a new scenario, with every key in the order of the
//! game.
//!
//! The values are the most common ones of the installed files, except that
//! nothing changes how a bot moves or how a weapon shoots.

use crate::file::sections::Template;
use support::tables::Table;

/// How bots aim and shoot.
pub(crate) static AIM: Table<Template> =
    Table::new(|| Template::new("Aim Profile", include_str!("../write/templates/aim.json")));

/// A bot.
pub(crate) static BOT: Table<Template> =
    Table::new(|| Template::new("Bot Profile", include_str!("../write/templates/bot.json")));

/// Bots that take turns in one slot.
pub(crate) static ROTATION: Table<Template> = Table::new(|| {
    Template::new(
        "Bot Rotation Profile",
        include_str!("../write/templates/rotation.json"),
    )
});

/// A body.
pub(crate) static CHARACTER: Table<Template> = Table::new(|| {
    Template::new(
        "Character Profile",
        include_str!("../write/templates/character.json"),
    )
});

/// A movement pattern.
pub(crate) static DODGE: Table<Template> = Table::new(|| {
    Template::new(
        "Dodge Profile",
        include_str!("../write/templates/dodge.json"),
    )
});

/// A dash.
pub(crate) static DASH: Table<Template> = Table::new(|| {
    Template::new(
        "Movement Ability Profile",
        include_str!("../write/templates/dash.json"),
    )
});

/// A weapon.
pub(crate) static WEAPON: Table<Template> = Table::new(|| {
    Template::new(
        "Weapon Profile",
        include_str!("../write/templates/weapon.json"),
    )
});
