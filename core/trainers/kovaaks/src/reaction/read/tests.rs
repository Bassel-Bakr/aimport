//! Tests for reactions.

use crate::Kovaaks;
use crate::file::kinds::DODGE;
use crate::reaction::read::{FOLLOWS, ONCE, RETURNS, change_by_hits, to_hits};
use crate::recorded::{Cells, Finding, Row, Table, compare_equal, drawn, shown};
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Bot, Change, Reaction};
use contracts::trainer::{Trainer, find_nothing};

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

/// Shortest time in seconds until a bot in the game reacts to a hit.
const SHORTEST_DELAY: f64 = 0.001;

/// A bot reacts to the hits of a row as often and as late as in the game.
#[test]
fn bots_react_to_hits() {
    Table::read("c014_hits").check(&[], 0, |row| {
        let toggles = [("ToggleLeftRight", "true"), ("ToggleForwardBack", "true")];
        let reaction = to_hits(&row.settings(&DODGE, &toggles));
        let expected: Vec<_> = row.text("steps").split(" | ").collect();
        match reaction {
            Some(reaction) => compare_equal(steps(reaction, row), expected.join(" | ")),
            None if expected.iter().any(|step| step.contains("react")) => {
                Finding::Different("it never reacts".to_owned())
            }
            None => Finding::Same,
        }
    });
}

/// A cooldown of 0 never ends in the game, so such a bot reacts once, which has a reason for the report.
#[test]
fn endless_cooldowns_are_reported() {
    for (cooldown, repeats) in [("0.0", false), ("0.5", true)] {
        let dodge = format!(
            "ToggleLeftRight=true\nDamageReactionChangesDirection=true\n\
             DamageReactionChanceToIgnore=0.0\nDamageReactionCooldown={cooldown}"
        );
        let bot = bot([500.0; 2], &dodge);
        assert_eq!(bot.value.patterns[0].value.reaction.is_some(), repeats);
        assert_eq!(has(&bot, ONCE), !repeats);
    }
}

/// Says what five hits in a row do to a bot with this reaction. Before the last one, the cooldown
/// ends if there is one.
fn steps(reaction: Reaction, row: &Row) -> String {
    let dice = row.dice();
    let delay = drawn(reaction.delay, dice[1]).max(SHORTEST_DELAY);
    let start = if dice[0] > 1.0 - reaction.chance {
        let cooldown = shown(reaction.cooldown);
        format!("cooldown {cooldown}, react in {} (sum 0)", shown(delay))
    } else {
        format!("cooldown {} (sum 0)", shown(reaction.cooldown))
    };
    let mut sum = 0.0;
    let mut is_cooling = false;
    let mut steps = Vec::new();
    for hit in 1..=5 {
        if hit == 5 && is_cooling {
            is_cooling = false;
            steps.push("cooldown over".to_owned());
        }
        if is_cooling {
            steps.push("nothing (sum 0)".to_owned());
            continue;
        }
        sum += row.number("damage of a hit");
        is_cooling = sum >= reaction.damage;
        steps.push(if is_cooling {
            sum = 0.0;
            start.clone()
        } else {
            let memory = shown(reaction.memory);
            format!("forget in {memory} (sum {})", shown(sum))
        });
    }
    steps.join(" | ")
}

/// Only one of the switches decides what a bot does after a hit.
#[test]
fn one_switch_decides_the_reaction() {
    Table::read("c014_reaction").check(&[], 0, |row| {
        let strafes = match row.text("TargetStrafeOverride") {
            "0" => "Ignore",
            "1" => "Mimic",
            "2" => "Oppose",
            _ => "Other",
        };
        let keys = [
            ("TargetStrafeOverride", strafes),
            ("ToggleLeftRight", "true"),
            ("ToggleForwardBack", "true"),
        ];
        let found = match change_by_hits(&row.settings(&DODGE, &keys)) {
            Some(Change::Sideways) => "turns left or right",
            Some(Change::Forward) => "turns ahead or back",
            Some(Change::Pattern) => "another profile",
            Some(Change::Unfollow) => "another profile without mimicking",
            None => "nothing",
        };
        let happens = row.text("what happens").split(',').next();
        compare_equal(found, happens.unwrap_or_default())
    });
}
