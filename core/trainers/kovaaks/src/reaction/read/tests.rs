//! Tests for reactions.

use crate::reaction::read::FOLLOWS;
use crate::reaction::read::RETURNS;
use crate::Kovaaks;
use contracts::model::Sourced;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Change;
use contracts::trainer::Trainer;
use contracts::trainer::find_nothing;

/// Reason for a bot that dies some time after it sees the player.
const DIES: &str = "it dies a time after it appears, not after it first sees the player";

/// Reads the bot of a scenario whose player and bot have these speeds, and whose only movement
/// profile has these settings.
fn bot(speeds: [f64; 2], dodge: &str) -> Sourced<Bot> {
    let [player, body] = speeds;
    let text = format!(
        "PlayerProfile=Me\nAddedBots=A.bot\nMapName=Box.map\n\
         [Bot Profile]\nName=A\nCharacterProfile=Body\nDodgeProfileNames=Dodge\n\
         DodgeProfileWeights=1\n[Character Profile]\nName=Me\nMaxSpeed={player}\n\
         [Character Profile]\nName=Body\nMaxSpeed={body}\nMaxHealth=50\n\
         [Dodge Profile]\nName=Dodge\n{dodge}\n[Map Data]\nreflex map version 8"
    );
    let found = Kovaaks.read(text.as_bytes(), "File", &find_nothing);
    let mut scenario = found.expect("the scenario is valid").0;
    scenario.bots.value.kinds[0]
        .profile
        .take()
        .expect("the bot is there")
}

/// Returns whether the movement profile of a bot has a reason.
fn has(bot: &Sourced<Bot>, reason: &str) -> bool {
    let mut patterns = bot.value.patterns.iter();
    patterns.any(|pattern| pattern.caveats.contains(&reason))
}

/// A bot that follows the player only loses that if both can move.
#[test]
fn only_strafes_can_be_followed() {
    for follows in ["Mimic", "Oppose"] {
        let dodge = format!("TargetStrafeOverride={follows}\nJumpFrequency=1");
        for (speeds, is_lost) in [
            ([500.0, 500.0], true),
            ([0.0, 500.0], false),
            ([500.0, 0.0], false),
        ] {
            assert_eq!(has(&bot(speeds, &dodge), FOLLOWS), is_lost, "{speeds:?}");
        }
    }
    assert!(!has(
        &bot([500.0; 2], "TargetStrafeOverride=Ignore"),
        FOLLOWS
    ));
}

/// A hit turns a bot around whose only movement profile follows the player.
#[test]
fn hits_turn_followers_around() {
    let dodge = "TargetStrafeOverride=Mimic\nDamageReactionChangesDirection=true";
    let reaction = bot([500.0; 2], dodge).value.patterns[0].value.reaction;
    let change = reaction.map(|reaction| reaction.change);
    assert_eq!(change, Some(Change::Sideways));
}

/// A bot that dies at the sight of the player has that time to live.
#[test]
fn sight_ends_a_life() {
    let times = "LOSReactKillBotTimerMin=0.6\nLOSReactKillBotTimerMax=1";
    let dies = bot([0.0, 500.0], &format!("LOSReactKillBot=true\n{times}"));
    let life = dies.value.character.life().expect("it dies");
    assert!((life - 0.8).abs() < 1e-9, "{life}");
    assert_eq!(dies.value.character.health, 50.0);
    assert!(has(&dies, DIES));
    let lives = bot([0.0, 500.0], times);
    assert_eq!(lives.value.character.life(), None);
    assert!(!has(&lives, DIES));
}

/// A way back to the spawn point is only lost if it lasts long enough to show.
#[test]
fn short_ways_back_are_no_loss() {
    for (duration, is_lost) in [("0.00001", false), ("1", true)] {
        let dodge = format!(
            "LOSReactType=ReturnToSpawn\nLOSReactDurationMin={duration}\n\
             LOSReactDurationMax={duration}"
        );
        let bot = bot([0.0, 500.0], &dodge);
        assert_eq!(has(&bot, RETURNS), is_lost, "{duration}");
    }
}
