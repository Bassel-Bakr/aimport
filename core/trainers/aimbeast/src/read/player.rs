//! Reads the player from a `.char` file, with the weapon.

use crate::AIMBEAST;
use crate::body::read::character;
use crate::common::engine::pull;
use crate::crouch::player::read as read_keys;
use crate::file::files::Profile;
use crate::file::files::{Files, Losses, Purpose};
use crate::file::presets::{CHARACTER_RECORDS, MOVEMENT_RECORDS};
use crate::file::schema::{CHARACTER, RECORDING};
use crate::movement::recordings;
use crate::weapon;
use crate::weapon::read::Stances;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Player, Possession, Recording, Whims};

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
    let mut character = character(name, &profile);
    if files.purpose == Purpose::Play {
        read_keys(&mut character.movement, &profile);
        character.movement.gravity = profile.signed("GravityScale") * pull();
    }
    let player = Player {
        character,
        weapons: vec![weapon],
        clear_view: None,
        possession,
        above: None,
        rocket: None,
        course: Vec::new(),
        mirrors: Vec::new(),
        touches: false,
        bite: 0.0,
    };
    profile.sourced(player, caveats)
}

/// Reads the recording that moves the player, if one does (docs/porting-followup.md, C-094). In the game, any file of a recording does that, whatever is in it, and
/// without a file the keys of the player work (`AB_C_Trainer` 48853 to 52330).
fn possession(profile: &Profile, files: &mut Files) -> Option<Sourced<Possession>> {
    if !profile.flag("EnablePossession?") {
        return None;
    }
    let name = profile.text("PossessionMovProfile");
    let file = files.load(&RECORDING, &MOVEMENT_RECORDS, &name);
    let pattern = recordings::read(&file);
    let plays = files.purpose == Purpose::Play && !file.is_plain();
    let recording = pattern.value.recording;
    let Some(recording) = recording.or_else(|| {
        plays.then(|| Recording {
            steps: Vec::new(),
            run: 0,
        })
    }) else {
        files.report.add(&pattern.sources, None, &[NO_STEPS]);
        return None;
    };
    let possession = Possession {
        name,
        recording,
        turns: true,
        stands: None,
        whims: plays.then(|| whims(profile, &file)),
    };
    Some(Sourced {
        value: possession,
        sources: pattern.sources,
        caveats: pattern.caveats,
    })
}

/// Reads what a recording does with a player in a scenario that is played (`AB_C_Trainer` 48973 to 51842).
fn whims(player: &Profile, recording: &Profile) -> Whims {
    let takes = recordings::takes(recording);
    let stops = player.number("GameVersion") as f32 >= AIMBEAST.zone_read.stopping_player as f32;
    Whims {
        steps: takes.usual.into_vec(),
        run: takes.run,
        frames: AIMBEAST.zone_read.led_frames,
        pause: AIMBEAST.play_gaits.recorded_timer,
        jumps: recording.number("JumpChance"),
        stops: if stops {
            recording.number("IdleChance")
        } else {
            0.0
        },
        time: recording.signed_range("IdleMinTime", "IdleMaxTime"),
        is_empty: takes.led.is_some(),
    }
}
