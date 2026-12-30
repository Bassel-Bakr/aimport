//! Tests for steps that change what the player has to press (docs/porting-followup.md, C-122).

use super::*;
use crate::find;
use contracts::scenario::Sourced;
use contracts::scenario::profiles::{Half, Player, Possession, Recording, Step};

/// Reads a scenario whose player walks, or whom a recording leads ahead.
fn scenario(is_led: bool) -> Scenario {
    let text = "Name=File\nPlayerProfile=Me\nMapName=Box\nAddedBots=Bot.bot\nBotTeams=2\nPlayerTeam=1\nTimelimit=60\n[Character Profile]\nName=Me\nMaxSpeed=500\nAcceleration=5000\n[Bot Profile]\nName=Bot\nCharacterProfile=Bot\n[Character Profile]\nName=Bot\nMaxHealth=100\n[Map Data]\nreflex map version 8";
    let game = find("sce").expect("it is known");
    let read = game.read(text.as_bytes(), "File", &|_| None);
    let (mut scenario, _) = read.expect("the scenario is valid");
    let ahead = Step {
        forward: Some(Half::There),
        sideways: None,
        time: 1.0,
    };
    let possession = Possession {
        name: "Tape".to_owned(),
        recording: Recording {
            steps: vec![ahead],
            run: 1,
        },
        turns: false,
        stands: None,
        whims: None,
    };
    let player = scenario.player.as_mut().expect("it has a player");
    player.value.possession = is_led.then(|| Sourced {
        value: possession,
        sources: Vec::new(),
        caveats: Vec::new(),
    });
    scenario
}

/// Changes the player of a scenario for a reason, and returns whether that stays, and what the report says about it.
fn changed(
    is_led: bool,
    reason: Option<&'static str>,
    change: impl Fn(&mut Player),
) -> (bool, Vec<&'static str>) {
    let mut new = scenario(is_led);
    let old = new.player.clone();
    keep(&mut new, &mut Report::default(), |scenario, _| {
        change(&mut scenario.player.as_mut().expect("it has a player").value);
        reason
    });
    let player = new.player.expect("it has a player");
    let old = old.expect("it has a player");
    let told = player.caveats[old.caveats.len()..].to_vec();
    (player.value != old.value, told)
}

/// A step that takes the recording away lets the player hold a key instead, so it needs a reason, and is taken back without one. So does one that lets nobody walk any more. The report says both. Other changes need none.
#[test]
fn other_keys_need_a_reason() {
    crate::load("");
    let free = |player: &mut Player| player.possession = None;
    let stopped = |player: &mut Player| player.character.movement.speed = 0.0;
    let slower = |player: &mut Player| player.character.movement.speed = 100.0;
    assert_eq!(changed(true, None, free), (false, vec![LEFT_OUT]));
    assert_eq!(changed(false, None, stopped), (false, vec![LEFT_OUT]));
    let reason = "the game has no recordings";
    assert_eq!(changed(true, Some(reason), free), (true, vec![reason]));
    for is_led in [true, false] {
        assert_eq!(changed(is_led, None, slower), (true, Vec::new()));
    }
}
