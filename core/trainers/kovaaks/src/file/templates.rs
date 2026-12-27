//! The profile sections of a new scenario, with every key in the order of the
//! game.
//!
//! The values are the most common ones of the installed files, except that
//! nothing changes how a bot moves or how a weapon shoots.

use std::sync::LazyLock;

use crate::file::sections::Template;

/// How bots aim and shoot.
pub(crate) static AIM: LazyLock<Template> =
    LazyLock::new(|| Template::new("Aim Profile", "kovaaks/templates/aim"));

/// A bot.
pub(crate) static BOT: LazyLock<Template> =
    LazyLock::new(|| Template::new("Bot Profile", "kovaaks/templates/bot"));

/// Bots that take turns in one slot.
pub(crate) static ROTATION: LazyLock<Template> =
    LazyLock::new(|| Template::new("Bot Rotation Profile", "kovaaks/templates/rotation"));

/// A body.
pub(crate) static CHARACTER: LazyLock<Template> =
    LazyLock::new(|| Template::new("Character Profile", "kovaaks/templates/character"));

/// A movement pattern.
pub(crate) static DODGE: LazyLock<Template> =
    LazyLock::new(|| Template::new("Dodge Profile", "kovaaks/templates/dodge"));

/// A dash.
pub(crate) static DASH: LazyLock<Template> =
    LazyLock::new(|| Template::new("Movement Ability Profile", "kovaaks/templates/dash"));

/// A weapon.
pub(crate) static WEAPON: LazyLock<Template> =
    LazyLock::new(|| Template::new("Weapon Profile", "kovaaks/templates/weapon"));

/// Reads the tables of all templates.
pub(crate) fn load() {
    let templates = [&AIM, &BOT, &ROTATION, &CHARACTER, &DODGE, &DASH, &WEAPON];
    templates.into_iter().for_each(|template| {
        LazyLock::force(template);
    });
}
