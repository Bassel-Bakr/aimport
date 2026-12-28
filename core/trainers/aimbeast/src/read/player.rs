//! Reads the player from a `.char` file, with the weapon.

use crate::body::read::character;
use crate::file::files::Profile;
use crate::file::files::{Files, Losses};
use crate::file::presets::{CHARACTER_RECORDS, MOVEMENT_RECORDS};
use crate::file::schema::{CHARACTER, RECORDING};
use crate::movement::recordings;
use crate::weapon;
use crate::weapon::read::Stances;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Player, Possession};

/// Records of a character that the neutral scenario has no place for.
const CHARACTER_LOSSES: Losses = &[("the player's leaps are not converted yet", &["EnableLeap?"])];

/// Reason for a recording that cannot move the player.
const NO_STEPS: &str = "it has too few steps to move the player, or it cannot be read";

/// Reads the player with the weapon, as the files have them. The shots of one without a speed always have the
/// spread for moving (docs/porting-followup.md, C-003).
pub(crate) fn read(name: &str, stances: Stances, files: &mut Files) -> Sourced<Player> {
    let profile = files.load(&CHARACTER, &CHARACTER_RECORDS, name);
    let mut caveats = profile.losses(CHARACTER_LOSSES);
    if ["", "Crouch"].iter().any(|kind| {
        let [walking, aiming] = [format!("{kind}MovSpeed"), format!("ADS{kind}MovSpeed")];
        profile.number(&walking) != profile.number(&aiming)
    }) {
        caveats.push("the player does not slow down while aiming down sights yet");
    }
    let possession = possession(&profile, files);
    let stances = Stances {
        crouches: stances.crouches && possession.is_none(),
        ..stances
    };
    let mut weapon = weapon::read::read(&profile.text("Weapon"), stances, files);
    if profile.number("MovSpeed") == 0.0 {
        weapon.value.spread.standing = weapon.value.spread.moving;
    }
    let player = Player {
        character: character(name, &profile),
        weapons: vec![weapon],
        clear_view: None,
        possession,
    };
    profile.sourced(player, caveats)
}

/// Reads the recording that moves the player, if one does (docs/porting-followup.md, C-094).
fn possession(profile: &Profile, files: &mut Files) -> Option<Sourced<Possession>> {
    if !profile.flag("EnablePossession?") {
        return None;
    }
    let name = profile.text("PossessionMovProfile");
    let file = files.load(&RECORDING, &MOVEMENT_RECORDS, &name);
    let pattern = recordings::read(&file);
    let Some(recording) = pattern.value.recording else {
        files.report.add(&pattern.sources, None, &[NO_STEPS]);
        return None;
    };
    let possession = Possession {
        name,
        recording,
        turns: true,
    };
    Some(Sourced {
        value: possession,
        sources: pattern.sources,
        caveats: pattern.caveats,
    })
}
