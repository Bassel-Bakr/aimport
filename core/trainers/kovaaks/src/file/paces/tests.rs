//! Tests for the size and the speed of all bots together (docs/porting-followup.md, C-124).

use super::*;

/// A scenario with a bot in a rotation, and with a player who has a gun like that of the bot.
const TEXT: &str = "PlayerProfile=Me\r\nAddedBots=Turns.rot\r\nTargetSizeBaseMultiplier=2.0\r\nTimeDilationBaseMultiplier=0.5\r\n\
[Bot Rotation Profile]\r\nName=Turns\r\nProfileNames=Runner.bot;\r\n\
[Bot Profile]\r\nName=Runner\r\nCharacterProfile=Small\r\nDodgeProfileNames=Strafe\r\nAbilityUseTimer=0.1\r\n\
[Character Profile]\r\nName=Me\r\nMaxSpeed=1000.0\r\nWeaponProfileNames=Gun;\r\n\
[Character Profile]\r\nName=small\r\nMaxSpeed=1000.0\r\nAcceleration=8000.0\r\nFriction=4.0\r\nMainBBRadius=10.0\r\nMainBBHeight=30.0\r\nMaxHealth=100.0\r\nSpawnOffsetMin=X=1.000 Y=0.000 Z=5.000\r\nSpawnOffsetMax=X=1.000 Y=0.000 Z=-30.000\r\nWeaponProfileNames=Gun;Own;\r\n\
[Weapon Profile]\r\nName=Gun\r\nTimeBetweenShots=0.1\r\n\
[Weapon Profile]\r\nName=Own\r\nTimeBetweenShots=0.1\r\n\
[Dodge Profile]\r\nName=Strafe\r\nMinLRTimeChange=0.25\r\n\
[Dodge Profile]\r\nName=Other\r\nMinLRTimeChange=0.25\r\n\
[Map Data]\r\n{\"MaxSpeed\": 5}";

/// Returns the text of a scenario with its factors in the settings of its bots, if it has any.
fn settle(text: &str, keeps_height: bool) -> Option<String> {
    let factors = factors(text.as_bytes(), keeps_height)?;
    let new = settled(text.as_bytes(), factors)?;
    Some(String::from_utf8(new).expect("it is a text"))
}

/// Only what belongs to bots alone changes: a gun that the player has too, a pattern that nobody uses and the map stay.
#[test]
fn bots_get_the_factors() {
    let expected = TEXT
        .replace("Multiplier=2.0", "Multiplier=1.0")
        .replace("Multiplier=0.5", "Multiplier=1.0")
        .replace("AbilityUseTimer=0.1", "AbilityUseTimer=0.200000000")
        .replace(
            "MaxSpeed=1000.0\r\nAcceleration=8000.0\r\nFriction=4.0",
            "MaxSpeed=500.000000000\r\nAcceleration=2000.000000000\r\nFriction=2.000000000",
        )
        .replace(
            "MainBBRadius=10.0\r\nMainBBHeight=30.0",
            "MainBBRadius=20.000000000\r\nMainBBHeight=60.000000000",
        )
        .replace("Z=5.000", "Z=-25")
        .replace("Z=-30.000", "Z=-60")
        .replace(
            "Name=Own\r\nTimeBetweenShots=0.1",
            "Name=Own\r\nTimeBetweenShots=0.200000000",
        )
        .replace(
            "Name=Strafe\r\nMinLRTimeChange=0.25",
            "Name=Strafe\r\nMinLRTimeChange=0.500000000",
        );
    assert_eq!(settle(TEXT, false), Some(expected.clone()));
    let upright = expected
        .replace("MainBBHeight=60.000000000", "MainBBHeight=30.0")
        .replace("Z=-25", "Z=5.000")
        .replace("Z=-60", "Z=-30.000");
    assert_eq!(settle(TEXT, true), Some(upright));
}

/// Nothing changes without factors, with ones that change during the run, or if the player is one of the bots.
#[test]
fn others_stay_as_they_are() {
    let plain = TEXT
        .replace("Multiplier=2.0", "Multiplier=1.0")
        .replace("Multiplier=0.5", "Multiplier=1.0");
    for text in [
        plain,
        TEXT.replace("AddedBots", "IsTargetSizeActive=true\r\nAddedBots"),
        TEXT.replace("AddedBots", "TimeDilationType=WorldDilation\r\nAddedBots"),
        TEXT.replace("PlayerProfile=Me", "PlayerProfile=Small"),
    ] {
        assert_eq!(settle(&text, false), None);
    }
}

/// The step up of an older file changes too, and one that has none gets it. A ball is as high as wide.
#[test]
fn bodies_of_older_files_appear_at_their_height() {
    let offsets =
        "SpawnOffsetMin=X=1.000 Y=0.000 Z=5.000\r\nSpawnOffsetMax=X=1.000 Y=0.000 Z=-30.000\r\n";
    let old = TEXT.replace(offsets, "VerticalSpawnOffset=4.0\r\n");
    let new = settle(&old, false).expect("it has factors");
    assert!(new.contains("VerticalSpawnOffset=-26\r\n"), "{new}");
    let none = TEXT
        .replace(offsets, "MainBBType=Spheroid\r\n")
        .replace("MainBBHeight=30.0", "MainBBHeight=0.0");
    let new = settle(&none, false).expect("it has factors");
    assert!(
        new.contains("WeaponProfileNames=Gun;Own;\r\nVerticalSpawnOffset=-20\r\n[Weapon Profile]"),
        "{new}"
    );
}
