//! Reads the player from a `.char` file, with the weapon.

use crate::body::read::character;
use crate::file::files::Files;
use crate::file::files::Losses;
use crate::file::presets::CHARACTER_RECORDS;
use crate::file::schema::CHARACTER;
use crate::weapon;
use crate::weapon::read::Stances;
use contracts::model::Sourced;
use contracts::model::profiles::Player;

/// Records of a character that the model has no place for.
const CHARACTER_LOSSES: Losses = &[
    ("the player's leaps are not converted yet", &["EnableLeap?"]),
    (
        "the player cannot take over a bot anymore",
        &["EnablePossession?"],
    ),
];

/// Reads the player with the weapon, as the files have them.
pub(crate) fn read(name: &str, stances: Stances, files: &mut Files) -> Sourced<Player> {
    let profile = files.load(&CHARACTER, &CHARACTER_RECORDS, name);
    let mut caveats = profile.losses(CHARACTER_LOSSES);
    if ["", "Crouch"].iter().any(|kind| {
        let [walking, aiming] = [format!("{kind}MovSpeed"), format!("ADS{kind}MovSpeed")];
        profile.number(&walking) != profile.number(&aiming)
    }) {
        caveats.push("the player does not slow down while aiming down sights yet");
    }
    let weapon = profile.text("Weapon");
    let player = Player {
        character: character(name, &profile),
        weapons: vec![weapon::read::read(&weapon, stances, files)],
        clear_view: None,
    };
    profile.sourced(player, caveats)
}
