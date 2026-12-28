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
    let sprints = abilities.each_ref().map(|ability| Sprint {
        ability,
        is_tried: true,
        stream: None,
    });
    spells(&sprints, &BOT.settings(bot.into_iter()))
}

/// Returns how a bot that never sprints by itself uses a sprint of 0.1 s that hits start, with some other settings, if each second brings a shot.
fn hurt(settings: &[(&str, &str)]) -> Spell {
    let ability = [
        ("AbilityDuration", "0.1"),
        ("ChargesOnSpawn", "1"),
        ("ChargeTimer", "0.05"),
        ("MaxCharges", "1"),
        ("AIDamageReaction", "true"),
        ("AIDamageReactionMinDelay", "0.2"),
        ("AIDamageReactionMaxDelay", "0.2"),
        ("AIDamageReactionResetTimer", "0"),
    ];
    let ability = SPRINT.settings(ability.into_iter().chain(settings.iter().copied()));
    let sprint = Sprint {
        ability: &ability,
        is_tried: false,
        stream: Some(Stream {
            damage: 10.0,
            interval: 1.0,
        }),
    };
    let bot = [("AbilityUseTimer", "0.01"), ("UseAbilityFrequency", "0")];
    spells(&[sprint], &BOT.settings(bot.into_iter()))[0]
}

/// Each reaction starts a sprint after its delay, if a charge is there and `DelayAfterUse` is over. The damage adds up to the threshold, and
/// a chance ignores it then (`FUN_141054270`, 0x141054c90 and `FUN_141054810` in 3.9.16). Of the shots, 60% hit. With a rest of `r` shots after
/// a sprint, there is one every `r + 1 / 0.6` seconds.
#[test]
fn hits_start_sprints_like_in_the_game() {
    let cases: [(&[(&str, &str)], f64); 4] = [
        (&[], 0.6),
        (&[("AIDamageReactionIgnoreChance", "0.5")], 0.3),
        (&[("AIDamageReactionThreshold", "20")], 0.3),
        (&[("DelayAfterUse", "2.5")], 1.0 / (2.0 + 1.0 / 0.6)),
    ];
    for (settings, count) in cases {
        let spell = hurt(settings);
        assert!((spell.time - 0.1).abs() < 1e-6, "{settings:?}: {spell:?}");
        let limit = 4.0 * (count / KOVAAKS.dash_sprints.played).sqrt();
        let found = spell.share / 0.1;
        assert!(
            (found - count).abs() < limit,
            "{settings:?}: {found}, {count}"
        );
    }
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
