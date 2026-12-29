//! The places of the files that this crate reads, which are in `constants/archive.json` (docs/constants.md).

use constants::Numbers;
use serde::Deserialize;
use std::collections::BTreeMap;

/// All of them.
pub static ARCHIVE: Numbers<Places> = Numbers::new("archive");

/// Where KovaaKs has the models of its characters and the meshes of its maps.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Places {
    /// The archive, seen from the `steamapps` folder of a Steam library.
    pub file: String,
    /// How many bytes are read at once at least, because the parts that are read are often small and next to each other.
    pub window: usize,
    /// The folders in the archive that the game calls `/Game/` and `/Engine/`.
    pub content: [String; 2],
    /// The files with the lists of all models.
    pub packs: Vec<String>,
    /// The tables with the meshes of all brushes.
    pub brushes: Vec<String>,
    /// The tables with those of all props.
    pub props: Vec<String>,
    /// The number that a body has in a file if what belongs to it is missing.
    pub missing: f32,
    /// What an axis of a blend space has if its file does not say it (0x142a810e0).
    pub axis: Axis,
    /// The tables that say where weapons are in the hands of a model, by the classes of the models (`GetWeaponModelOffset`).
    pub tables: BTreeMap<String, String>,
    /// The meshes of weapons, by their names in these tables (`UpdateThirdPersonWeaponModel` of `BP_WeaponHandler`).
    pub meshes: BTreeMap<String, String>,
    /// The mesh of the weapon that a character has before the game has told it about one (`Pistol` of the Blueprint `FPSCharacter`).
    pub bare: String,
}

/// An axis of a blend space.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Axis {
    /// Its least and its largest value.
    pub ends: [f64; 2],
    /// The number of its parts.
    pub parts: i32,
}
