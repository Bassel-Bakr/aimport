//! Tests for the settings of movement.

use super::*;
use crate::Kovaaks;
use contracts::Effort;
use contracts::scenario::Scenario;
use contracts::trainer::{Trainer, find_nothing};

/// Returns the settings of a pattern as text, and the reasons.
fn show_dodge(pattern: &Pattern) -> (Vec<String>, Vec<&'static str>) {
    let mut reasons = Vec::new();
    let pairs = dodge(pattern, &mut reasons).into_iter();
    let pairs = pairs.map(|(key, value)| format!("{key}={value}"));
    (pairs.collect(), reasons)
}

/// Directions with different times share the times of the longer one.
#[test]
fn directions_have_factors() {
    let (pairs, reasons) = show_dodge(&Pattern {
        sideways: Some(Swing {
            there: Range::new(0.1, 0.3),
            back: Range::new(0.4, 1.2),
            pause: Range::new(0.0, 0.5),
            ..Swing::default()
        }),
        distance: Some(Range::new(200.0, 900.0)),
        ..Pattern::default()
    });
    let expected = [
        "ToggleLeftRight=true",
        "ToggleForwardBack=false",
        "MinLRTimeChange=0.4",
        "MaxLRTimeChange=1.2",
        "LeftStrafeTimeMult=0.25",
        "RightStrafeTimeMult=1.0",
        "StrafeSwapMinPause=0.0",
        "StrafeSwapMaxPause=0.5",
        "MinTargetDistance=200.0",
        "MaxTargetDistance=900.0",
        "BlockedMovementPercent=0.0",
        "CounterStrafeOnCollision=false",
        "BlockedMovementReactionMin=0.0",
        "BlockedMovementReactionMax=0.0",
    ];
    assert_eq!(pairs, expected);
    assert_eq!(reasons, Vec::<&str>::new());
}

/// The first way ahead or back has no factor, so the time without one is its own, that of a known first direction, or that of
/// the longer one.
#[test]
fn first_ways_have_no_factor() {
    let ahead = Some(Start {
        half: Half::There,
        returns: true,
    });
    for (time, start, expected) in [
        (None, None, ["4.0", "0.5", "1.0"]),
        (None, ahead, ["2.0", "1.0", "2.0"]),
        (Some(1.0), ahead, ["1.0", "2.0", "4.0"]),
    ] {
        let mut pattern = Pattern {
            forward: Some(Swing {
                there: Range::new(2.0, 2.0),
                back: Range::new(4.0, 4.0),
                first: time.map(|time| Range::new(time, time)),
                ..Swing::default()
            }),
            ..Pattern::default()
        };
        pattern.first.forward = start;
        let (pairs, _) = show_dodge(&pattern);
        let keys = ["MaxFBTimeChange", "ForwardTimeMult", "BackTimeMult"];
        for (key, value) in keys.iter().zip(expected) {
            assert!(pairs.contains(&format!("{key}={value}")), "{key} {pairs:?}");
        }
    }
}

/// A bot reacts to its low speed or to a touch after its time. One that turns around before a wall
/// reacts to the touch at once.
#[test]
fn bots_turn_at_walls() {
    for (speed, gap, expected) in [
        (Some(0.4), 0.0, ["0.4", "false", "0.1", "0.2"]),
        (None, 0.0, ["0.0", "true", "0.1", "0.2"]),
        (None, 60.0, ["0.0", "true", "0.0", "0.0"]),
    ] {
        let walls = WallTurn {
            delay: Range::new(0.1, 0.2),
            speed,
            gap,
            ahead: false,
        };
        let values = at_walls(Some(walls)).into_iter().map(|(_, value)| value);
        assert_eq!(values.collect::<Vec<_>>(), expected);
    }
}

/// What KovaaKs cannot have is close to the source and has a reason.
#[test]
fn other_times_are_approximated() {
    let swing = Swing {
        there: Range::new(1.0, 1.0),
        back: Range::new(0.0, 4.0),
        pause: Range::new(0.1, 0.1),
        ..Swing::default()
    };
    let (pairs, reasons) = show_dodge(&Pattern {
        forward: Some(swing),
        upward: Some(swing),
        jumps: Some(Jumps {
            interval: Range::new(0.5, 0.75),
            held: Held::ByChance(0.25),
        }),
        ..Pattern::default()
    });
    for pair in [
        "MaxFBTimeChange=4.0",
        "ForwardTimeMult=0.5",
        "BackTimeMult=1.0",
        "AlterateJumpCrouchInput=true",
        "ToggleUpDownMinTime=0.5",
        "ToggleUpDownMaxTime=2.5",
        "UpDownSwapPauseMaxTime=0.1",
        "JumpFrequency=0.25",
        "MaxJumpTime=0.75",
    ] {
        assert!(pairs.contains(&pair.to_owned()), "{pair} {pairs:?}");
    }
    assert_eq!(reasons.len(), 3, "{reasons:?}");
}

/// The two keys of a flying bot are written with their chances, and not in turns.
#[test]
fn flights_by_chance_are_written() {
    let key = |chance, time| {
        Some(Jumps {
            interval: Range::new(time, time),
            held: Held::ByChance(chance),
        })
    };
    let (pairs, reasons) = show_dodge(&Pattern {
        upward: Some(Swing::default()),
        lifts: [key(0.5, 1.0), key(0.25, 2.0)],
        ..Pattern::default()
    });
    for pair in [
        "JumpFrequency=0.5",
        "MaxJumpTime=1.0",
        "CrouchInAirFrequency=0.25",
        "MaxCrouchTime=2.0",
    ] {
        assert!(pairs.contains(&pair.to_owned()), "{pair} {pairs:?}");
    }
    assert!(!pairs.contains(&"AlterateJumpCrouchInput=true".to_owned()));
    assert!(reasons.is_empty(), "{reasons:?}");
}

/// Reading and writing a file keeps how the speed of the player and of a bot
/// depends on the direction.
#[test]
fn speeds_by_direction_are_kept() {
    let speeds = "MaxSpeed=600\nStrafeSpeedMult=0.9\nBackSpeedMult=0.7\nForwardSpeedBias=0.8";
    let text = format!(
        "PlayerProfile=Me\nAddedBots=A.bot\nMapName=Box.map\n\
         [Character Profile]\nName=Me\n{speeds}\n\
         [Bot Profile]\nName=A\nCharacterProfile=Me\nDodgeProfileNames=Dodge\n\
         [Dodge Profile]\nName=Dodge\nToggleForwardBack=true\n\
         [Map Data]\nreflex map version 8"
    );
    let read = |file: &[u8]| {
        let found = Kovaaks.read(file, "File", &find_nothing);
        found.expect("the file is valid")
    };
    let (scenario, mut report) = read(text.as_bytes());
    let new = Kovaaks.write(&scenario, Effort::Quick.into(), &mut report);
    let new = new.expect("the scenario can be written").content;
    let text = String::from_utf8_lossy(&new);
    for line in speeds.lines() {
        assert_eq!(text.matches(&format!("\r\n{line}")).count(), 2, "{line}");
    }
    let movement = |scenario: &Scenario| {
        let player = scenario.player.as_ref().expect("the player is there");
        player.value.character.movement.clone()
    };
    assert_eq!(movement(&read(&new).0), movement(&scenario));
    let mut reasons = report.entries.iter().flat_map(|entry| &entry.reasons);
    assert!(!reasons.any(|reason| reason.contains("in every direction")));
}
