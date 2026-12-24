//! The profile sections of a new scenario, with every key in the order of the
//! game.
//!
//! The values are the most common ones of the installed files, except that
//! nothing changes how a bot moves or how a weapon shoots.

use super::sections::Template;
use support::tables::Table;

/// How bots aim and shoot.
pub(super) static AIM: Table<Template> =
    Table::new(|| Template::new("Aim Profile", include_str!("templates/aim.json")));

/// A bot.
pub(super) static BOT: Table<Template> =
    Table::new(|| Template::new("Bot Profile", include_str!("templates/bot.json")));

/// Bots that take turns in one slot.
pub(super) static ROTATION: Table<Template> = Table::new(|| {
    Template::new(
        "Bot Rotation Profile",
        include_str!("templates/rotation.json"),
    )
});

/// A body.
pub(super) static CHARACTER: Table<Template> = Table::new(|| {
    Template::new(
        "Character Profile",
        include_str!("templates/character.json"),
    )
});

/// A movement pattern.
pub(super) static DODGE: Table<Template> =
    Table::new(|| Template::new("Dodge Profile", include_str!("templates/dodge.json")));

/// A dash.
pub(super) static DASH: Table<Template> = Table::new(|| {
    Template::new(
        "Movement Ability Profile",
        include_str!("templates/dash.json"),
    )
});

/// A weapon.
pub(super) static WEAPON: Table<Template> =
    Table::new(|| Template::new("Weapon Profile", include_str!("templates/weapon.json")));
