//! Compares several sprints with what the game does.

use super::*;
use crate::file::kinds::{BOT, SPRINT};

/// Returns how a bot uses two sprints, each with a duration and a time between two uses.
fn played(sprints: [[&str; 2]; 2]) -> Vec<Spell> {
    let abilities = sprints.each_ref().map(|[duration, pause]| {
        let ability = [
            ("AbilityDuration", *duration),
            ("ChargesOnSpawn", "1"),
            ("ChargeTimer", "0.05"),
            ("MaxCharges", "1"),
            ("DelayAfterUse", *pause),
            ("AIReuseTimer", *pause),
        ];
        SPRINT.settings(ability.into_iter())
    });
    let bot = [
        ("AbilityUseTimer", "0.01"),
        ("UseAbilityFrequency", "1"),
        ("UseAbilityFreqMinTime", "0.01"),
        ("UseAbilityFreqMaxTime", "0.01"),
    ];
    spells(&abilities.each_ref(), &BOT.settings(bot.into_iter()))
}

/// Of sprints at the same try, only the last one counts (0x141073850 in 3.9.16), and the end of any ends the one that goes on
/// (0x141040760).
#[test]
fn sprints_replace_each_other_like_in_the_game() {
    for (sprints, expected) in [
        ([["0.3", "0.6"], ["0.3", "0.6"]], [0.0, 0.3]),
        ([["0.1", "0.6"], ["0.3", "0.6"]], [0.0, 0.1]),
        ([["0.3", "0.6"], ["0.1", "0.6"]], [0.0, 0.1]),
    ] {
        for (spell, time) in played(sprints).into_iter().zip(expected) {
            assert!((spell.time - time).abs() < 1e-3, "{sprints:?}: {spell:?}");
            let share = time / 0.61;
            assert!((spell.share - share).abs() < 1e-2, "{sprints:?}: {spell:?}");
        }
    }
}
