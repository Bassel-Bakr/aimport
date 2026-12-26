//! Puts the characters of the player and the bots together.

use crate::body::read as bodies;
use crate::file::kinds::CHARACTER;
use crate::file::profiles::Profiles;
use crate::movement::{read as movements, rules};
use contracts::scenario::Sourced;
use contracts::scenario::profiles::Character;
use support::settings::Settings;

/// Reads the profile of a character.
pub(crate) fn find<'a>(
    profiles: &Profiles<'a>,
    name: &str,
    named_by: &[String],
) -> Sourced<Settings<'a>> {
    let mut found = profiles.find(&CHARACTER, name, named_by);
    rules::forget_unused(&mut found);
    found
}

/// Reads what the player and the bots have in common.
pub(crate) fn read(name: &str, profile: &Settings, invincible: bool) -> Character {
    bodies::character(name, profile, invincible, movements::read(profile))
}
