//! Tests for the bots that never appear.

use super::ABSENT;
use crate::Kovaaks;
use contracts::scenario::Scenario;
use contracts::trainer::{Trainer, find_nothing};

/// Reads a scenario with two bots, where the one spawn point for bots is for one character.
fn read(character: &str) -> Scenario {
    let file = format!(
        "PlayerProfile=Me\nMapName=m.json\nAddedBots=a.bot;b.bot\nBotTeams=2;2\nBotMaxLives=3;4\n\
         [Bot Profile]\nName=a\nCharacterProfile=One\n\
         [Bot Profile]\nName=b\nCharacterProfile=Other\n\
         [Character Profile]\nName=Me\n[Character Profile]\nName=One\n\
         [Character Profile]\nName=Other\n[Map Data]\n\
         {{\"version\":\"1.0.0\",\"objects\":[{{\"type\":\"gameObject\",\"name\":\"SpawnPoint\",\"location\":\"0.0, 0.0, 0.0\",\
         \"rotation\":\"0.0, 0.0, 0.0\",\"scale\":\"0.2, 0.2, 0.2\",\"properties\":[\
         {{\"name\":\"TeamMask\",\"value\":2}},\
         {{\"name\":\"PermittedCharacterProfiles\",\"value\":\"{character}\"}}]}}]}}"
    );
    let found = Kovaaks.read(file.as_bytes(), "Test", &find_nothing);
    found.expect("the scenario is valid").0
}

/// A bot without a point never appears (docs/porting-followup.md, C-082), and the others keep their lives.
#[test]
fn bots_without_a_point_are_left_out() {
    let bots = read("Other").bots;
    let names: Vec<_> = bots.value.kinds.iter().map(|kind| &kind.name).collect();
    assert_eq!(names, ["b"]);
    assert!(bots.caveats.contains(&ABSENT));
}

/// Without a point for any bot, all stay, and so they do with one for all.
#[test]
fn some_bots_always_stay() {
    for characters in ["Nobody", "", "One;Other"] {
        let bots = read(characters).bots;
        assert_eq!(bots.value.kinds.len(), 2, "{characters}");
        assert!(!bots.caveats.contains(&ABSENT), "{characters}");
    }
}
