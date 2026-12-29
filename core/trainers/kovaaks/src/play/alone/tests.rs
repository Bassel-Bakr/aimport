//! Tests for scenarios in which only one bot is left.

use super::*;
use crate::read;

/// A scenario with a rotation of two targets, another target, and a helper that pushes others.
const TEXT: &str = "Name=Four\n\
    GameVersion=3.7.2.0\n\
    AddedBots=Turns.rot;Helper.bot;Other.bot\n\
    BotTeams=2;3;2\n\
    BotMaxLives=0;0;5\n\
    [Bot Rotation Profile]\nName=Turns\nProfileNames=One;Two\nProfileWeights=1.0;1.0\n\
    [Bot Profile]\nName=One\nDodgeProfileNames=Left\nCharacterProfile=Body\n\
    [Bot Profile]\nName=Two\nDodgeProfileNames=Left;Right\nDodgeProfileWeights=1.0;3.0\nCharacterProfile=Body\n\
    [Bot Profile]\nName=Other\nDodgeProfileNames=Left\nCharacterProfile=Body\n\
    [Bot Profile]\nName=Helper\nCharacterProfile=Body\n\
    [Map Data]\n{}";

/// Returns the values of a setting in some lines.
fn values<'a>(lines: &'a [Line], wanted: &str) -> Vec<&'a str> {
    let pairs = lines.iter().filter_map(|line| match line {
        Line::Pair { key, value } if key == wanted => Some(&**value),
        _ => None,
    });
    pairs.collect()
}

/// A bot of a rotation keeps its place with its team, and only its pattern and its helpers stay.
#[test]
fn only_a_bot_and_its_helpers_are_left() {
    let mut document = Document::parse(TEXT).expect("it is a scenario");
    let (mut scenario, ..) = read::look(&document, "Four");
    for kind in &mut scenario.bots.value.kinds {
        let bot = kind.profile.as_mut().expect("it is there");
        bot.value.is_helper = kind.name == "Helper";
    }
    let who = Alone {
        bot: "Two",
        pattern: "Right",
    };
    alone(&mut document, &scenario, who).expect("it is there");
    assert_eq!(values(&document.top, "AddedBots"), ["Two.bot;Helper.bot"]);
    assert_eq!(values(&document.top, "BotTeams"), ["2;3"]);
    assert_eq!(values(&document.top, "BotMaxLives"), ["0;0"]);
    let two = &document.sections[2].lines;
    assert_eq!(values(two, "DodgeProfileNames"), ["Right"]);
    assert_eq!(values(two, "DodgeProfileWeights"), ["1.0"]);
    let nobody = Alone {
        bot: "Nobody",
        pattern: "Right",
    };
    assert!(alone(&mut document, &scenario, nobody).is_none());
}
