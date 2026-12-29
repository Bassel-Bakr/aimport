//! Tests for what is observed of the bots of a source.

use super::*;
use contracts::scenario::Sourced;
use contracts::scenario::map::{Map, Spawn};
use contracts::trainer::find_nothing;

/// A scenario with a bot that keeps a distance with two of its three patterns, and uses the last one most.
const TEXT: &str = "Name=Three\n\
    PlayerProfile=Hero\n\
    MapName=room.map\n\
    AddedBots=Bot.bot\n\
    Timelimit=60.0\n\
    [Bot Profile]\nName=Bot\nCharacterProfile=Body\nDodgeProfileNames=Near;Still;Far\nDodgeProfileWeights=1.0;1.0;2.0\n\
    [Character Profile]\nName=Hero\nMaxSpeed=0.0\n\
    [Character Profile]\nName=Body\nMaxSpeed=700.0\nAcceleration=9000.0\nFriction=4.0\n\
    [Dodge Profile]\nName=Near\nToggleForwardBack=true\nMinFBTimeChange=0.5\nMaxFBTimeChange=1.0\nMinTargetDistance=500.0\nMaxTargetDistance=900.0\n\
    [Dodge Profile]\nName=Still\nToggleLeftRight=false\nToggleForwardBack=false\nMinTargetDistance=0.0\nMaxTargetDistance=99999.0\n\
    [Dodge Profile]\nName=Far\nToggleForwardBack=true\nMinFBTimeChange=0.5\nMaxFBTimeChange=1.0\nMinTargetDistance=1500.0\nMaxTargetDistance=1900.0\n\
    [Map Data]\n{}";

/// Each pattern that is judged gets the short runs, and only the one that is used most the long ones. Without a known place of the player, there are none.
#[test]
fn only_the_main_pattern_needs_long_runs() {
    crate::load("");
    let game = crate::find("sce").expect("the game is known");
    let read = game.read(TEXT.as_bytes(), "Three", &find_nothing);
    let (mut scenario, _) = read.expect("it is a scenario");
    let map = |count: usize| {
        Some(Sourced::unsourced(Map {
            player_spawns: vec![Spawn::default(); count],
            ..Map::default()
        }))
    };
    scenario.geometry = map(1);
    let bot = scenario.bots.value.kinds[0].profile.as_ref();
    let patterns = &bot.expect("it is there").value.patterns;
    let judged: Vec<_> = patterns.iter().map(|it| is_judged(&it.value)).collect();
    let count = |number: usize, is_long: bool| {
        let runs = runs(&scenario);
        let own = runs.iter();
        own.filter(|run| run.who == [0, number] && run.is_long == is_long)
            .count()
    };
    let judge = &SIMULATION.judge;
    let [short, long] = [&judge.runs, &judge.long_runs].map(|runs| runs.clone().count());
    let expected: Vec<_> = judged
        .iter()
        .map(|it| if *it { short } else { 0 })
        .collect();
    assert!(judged[0] && judged[2], "both keep a distance");
    assert_eq!(
        Vec::from_iter((0..3).map(|number| count(number, false))),
        expected
    );
    assert_eq!([0, 1, 2].map(|number| count(number, true)), [0, 0, long]);
    scenario.geometry = map(2);
    assert!(runs(&scenario).is_empty());
}
