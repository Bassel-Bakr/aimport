//! Every record of a new bot, character, weapon and movement profile, in the
//! order of the newest known files (docs/aimbeast-sgo-format.md, sections 6 to
//! 8). The values turn every feature off or are what most files have, so a writer
//! only sets what it knows.
//!
//! The game itself takes something else for a record that a file lacks: the first value of the class of the file. That is only for playing a file (docs/app.md, "What a file says for a run").

#[cfg(test)]
mod tests;

use crate::file::schema::{BOT, Class, MOVEMENT, WEAPON};
use constants::Numbers;
use serde::Deserialize;

/// The first value of a record.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(untagged)]
pub(crate) enum Preset {
    /// True or false.
    Flag(bool),
    /// Whole number.
    Whole(i32),
    /// Decimal number. Its table always has a decimal point, such as `1.0`.
    Number(f32),
    /// Text.
    Text(&'static str),
    /// An empty list.
    NoStructs {
        /// Name of the list.
        name: &'static str,
        /// Name of its structs.
        struct_name: &'static str,
    },
}

/// Records with their first values, in the order of the files.
pub(crate) type Presets = Vec<(&'static str, Preset)>;

/// Records of a movement profile.
pub(crate) static MOVEMENT_RECORDS: Numbers<Presets> = Numbers::new("aimbeast/presets/movement");

/// Records of a character.
pub(crate) static CHARACTER_RECORDS: Numbers<Presets> = Numbers::new("aimbeast/presets/character");

/// Records of a weapon.
pub(crate) static WEAPON_RECORDS: Numbers<Presets> = Numbers::new("aimbeast/presets/weapon");

/// Records of a bot.
pub(crate) static BOT_RECORDS: Numbers<Presets> = Numbers::new("aimbeast/presets/bot");

/// First values of the class of a movement profile.
static MOVEMENT_FIRSTS: Numbers<Presets> = Numbers::new("aimbeast/firsts/movement");

/// First values of the class of a weapon.
static WEAPON_FIRSTS: Numbers<Presets> = Numbers::new("aimbeast/firsts/weapon");

/// First values of the class of a bot.
static BOT_FIRSTS: Numbers<Presets> = Numbers::new("aimbeast/firsts/bot");

/// Returns the first values of the class of a file, which the game takes for each record that a file lacks (`RamaSave_LoadStaticDataFromFile` in `AB_M_BOT` 730 makes an object of the
/// class, and sets what the file has). What is not in there is 0, false or empty. The classes of characters, recordings and maps have none that a run needs.
pub(crate) fn firsts(class: &'static Class) -> &'static [(&'static str, Preset)] {
    let known = [
        (BOT.extension, &BOT_FIRSTS),
        (MOVEMENT.extension, &MOVEMENT_FIRSTS),
        (WEAPON.extension, &WEAPON_FIRSTS),
    ];
    let own = known
        .into_iter()
        .find(|(extension, _)| *extension == class.extension);
    own.map_or(&[], |(_, firsts)| firsts)
}

/// The records of a bot that the game reads as it makes the body and looks for a place for it (`LoadBotModel` 950 to 2896 and `GameVersion` in `AB_M_BOT`). It copies all others at once into the
/// bot (`Load Bot Config`), but none of them if it does not know the kind of its movement profiles. How a human body looks is left out.
pub(crate) const MODEL: [&str; 34] = [
    "GameVersion",
    "BotType",
    "SpawnInAir?",
    "CapsuleRadiusMin",
    "CapsuleRadiusMax",
    "CapsuleHeightMin",
    "CapsuleHeightMax",
    "CapsuleHeadRadiusMin",
    "CapsuleHeadRadiusMax",
    "CapsuleHeadVerticalOffset",
    "CapsuleHideHead?",
    "CapsuleRandomDimensions?",
    "SphereRadiusMin",
    "SphereRadiusMax",
    "SphereRandomRadius?",
    "BoxWidthMin",
    "BoxWidthMax",
    "BoxHeightMin",
    "BoxHeightMax",
    "BoxLengthMin",
    "BoxLengthMax",
    "BoxRandomDimensions?",
    "HumanBodyScaleMin",
    "HumanBodyScaleMax",
    "HumanRandomDimensions?",
    "HeightFromGroundMin",
    "HeightFromGroundMax",
    "ForwardAngleMultiplier",
    "BackAngleMultiplier",
    "BlinkForwardAngleMultiplier",
    "BlinkBackAngleMultiplier",
    "KeepSpawnHeightFromGround?",
    "RandomHeightFromGround?",
    "MovementProfilesType",
];

/// What such a bot has instead of the records that the game does not copy. All others are 0, false or empty, such as its health, but its time goes as fast as that of any actor (0x142a40602).
pub(crate) const UNREAD: [(&str, Preset); 1] = [("TimeScale", Preset::Number(1.0))];

/// Reads the records of all kinds.
pub(crate) fn load() {
    let kinds = [
        &MOVEMENT_RECORDS,
        &CHARACTER_RECORDS,
        &WEAPON_RECORDS,
        &BOT_RECORDS,
        &MOVEMENT_FIRSTS,
        &WEAPON_FIRSTS,
        &BOT_FIRSTS,
    ];
    kinds.into_iter().for_each(|kind| {
        kind.load();
    });
}
