//! Every record of a new bot, character, weapon and movement profile, in the
//! order of the newest known files (docs/aimbeast-sgo-format.md, sections 6 to
//! 8). The values turn every feature off or are what most files have, so a writer
//! only sets what it knows.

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

/// Reads the records of all kinds.
pub(crate) fn load() {
    let kinds = [
        &MOVEMENT_RECORDS,
        &CHARACTER_RECORDS,
        &WEAPON_RECORDS,
        &BOT_RECORDS,
    ];
    kinds.into_iter().for_each(|kind| {
        kind.load();
    });
}
