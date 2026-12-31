//! Tests for bots that always stay inside another one.

use super::*;
use crate::spawn::samples::kind;
use contracts::scenario::profiles::{Change, Draws, Half, Reaction, Start};

/// Returns a bot that gives no points and strafes first to the right and then to and fro, always for 2 s.
fn strafing() -> Sourced<Bot> {
    let mut bot = kind("A", 0.0).profile.expect("it has one");
    let time = Range::new(2.0, 2.0);
    bot.value.scores = false;
    bot.value.patterns = vec![Sourced::unsourced(Pattern {
        sideways: Some(Swing {
            there: time,
            back: time,
            ..Swing::default()
        }),
        first: First {
            sideways: Some(Start {
                half: Half::Back,
                returns: true,
            }),
            ..First::default()
        },
        ..Pattern::default()
    })];
    bot
}

/// Bots without any choice stay together, and those that stand still do too. A bite is lost, which its only caveat says.
#[test]
fn bots_without_a_choice_stay_together() {
    assert!(is_certain(&strafing()));
    let mut still = strafing();
    still.value.patterns.clear();
    still.value.pattern_time = Range::new(1.0, 5.0);
    assert!(is_certain(&still));
    let mut biting = strafing().caveat("lost");
    assert!(!is_certain(&biting));
    biting.value.bite = 1.0;
    assert!(is_certain(&biting));
}

/// Changes something about a bot and the only pattern that it has.
type Edit = fn(&mut Bot, &mut Pattern);

/// Every choice, and everything that only one of both may get, can take two bots away from each other.
#[test]
fn every_choice_parts_them() {
    let changes: [Edit; 13] = [
        |bot, _| bot.scores = true,
        |bot, _| bot.blocks = true,
        |bot, _| bot.waits = true,
        |bot, _| bot.character.knockback = 1.0,
        |bot, _| bot.pattern_time = Range::new(1.0, 2.0),
        |_, it| it.first.sideways = None,
        |_, it| it.time = Some(Range::new(1.0, 2.0)),
        |_, it| it.distance = Some(Range::new(100.0, 100.0)),
        |_, it| it.detour = Some(Range::new(1.0, 1.0)),
        |_, it| {
            it.sideways = it.sideways.map(|swing| Swing {
                pause: Range::new(0.0, 0.1),
                ..swing
            });
        },
        |_, it| it.forward = it.sideways,
        |_, it| {
            it.reaction = Some(Reaction {
                change: Change::Sideways,
                chance: 1.0,
                delay: Range::default(),
                cooldown: 1.0,
                damage: 0.0,
                memory: 0.0,
            });
        },
        |_, it| {
            it.draws[0] = Some(Draws {
                chances: [0.5; 2],
                turns: [1.0; 2],
                sure: [0.0; 2],
                times: [Range::new(1.0, 1.0); 2],
                rest: Range::default(),
            });
        },
    ];
    for (number, change) in changes.iter().enumerate() {
        let mut bot = strafing();
        let mut pattern = bot.value.patterns.remove(0);
        change(&mut bot.value, &mut pattern.value);
        bot.value.patterns.push(pattern);
        assert!(!is_certain(&bot), "{number}");
    }
    let mut lossy = strafing();
    let pattern = lossy.value.patterns.remove(0);
    lossy.value.patterns.push(pattern.caveat("lost"));
    assert!(!is_certain(&lossy));
    let mut several = strafing();
    let another = several.value.patterns[0].clone();
    several.value.patterns.push(another);
    assert!(!is_certain(&several));
}
