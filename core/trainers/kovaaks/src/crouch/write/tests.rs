//! Tests for what is written about the crouching of the player.

use super::*;
use crate::Kovaaks;
use contracts::Effort;
use contracts::report::Report;
use contracts::scenario::Scenario;
use contracts::trainer::{Trainer, find_nothing};

/// Reads a scenario whose player has some settings.
fn read(file: &[u8]) -> (Scenario, Report) {
    Kovaaks
        .read(file, "File", &find_nothing)
        .expect("the file is valid")
}

/// Returns what the crouch key and the jumps in the air of a player do.
fn keys(scenario: &Scenario) -> (CrouchKey, Option<f64>) {
    let movement = &scenario
        .player
        .as_ref()
        .expect("the player is there")
        .value
        .character
        .movement;
    (movement.crouch, movement.air_jumps.map(|air| air.turn))
}

/// A new file says what the crouch key of the player does in the air and to jumps, how low the player gets, and how much a jump in the air turns. Without a
/// setting, the player crouches in the air but does not jump out of it (0x140d08460).
#[test]
fn the_crouch_key_of_the_player_is_kept() {
    for settings in [
        "",
        "CanCrouchInAir=false\nCanJumpFromCrouch=true\n",
        "CanCrouchInAir=true\nIsFlyUpOnJumpAndCrouch=true\nCrouchHeightModifier=0.8\nCrouchAnimationSpeed=2\n",
        "AirJumpCount=2\nAirJumpVelocity=500\nAirJumpExtraControl=0.75\n",
    ] {
        let text = format!(
            "PlayerProfile=Me\nAddedBots=A.bot\nMapName=Box.map\n[Bot Profile]\nName=A\nCharacterProfile=Me\n\
             [Character Profile]\nName=Me\n{settings}[Map Data]\nreflex map version 8"
        );
        let (scenario, mut report) = read(text.as_bytes());
        let new = Kovaaks
            .write(&scenario, Effort::Quick.into(), &mut report)
            .expect("the scenario can be written");
        assert_eq!(keys(&read(&new.content).0), keys(&scenario), "{settings}");
        assert!(
            !report
                .entries
                .iter()
                .flat_map(|entry| &entry.reasons)
                .any(|reason| reason.contains(USUAL)),
            "{settings}"
        );
    }
}

/// If nobody says how low the player gets, the report does.
#[test]
fn an_unknown_height_is_reported() {
    let mut reasons = Vec::new();
    let pairs = player(&CrouchKey::default(), &mut reasons);
    assert_eq!(reasons, [USUAL]);
    let wanted = [
        ("CanCrouchInAir", "true"),
        ("CanJumpFromCrouch", "true"),
        ("IsFlyUpOnJumpAndCrouch", "false"),
    ];
    assert_eq!(pairs, wanted.map(|(key, value)| (key, value.to_owned())));
}
