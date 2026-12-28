//! Compares how often a bot uses an ability with what the game does.

use super::*;
use crate::file::kinds::{BOT, DASH};
use crate::recorded::{Cells, Finding, Table, compare_within};

/// Largest gap between the mean times, as a share, on top of the one between the game with 144 and with 480 frames per
/// second.
const GAP: f64 = 0.06;

/// Fewest uses whose mean time tells something.
const ENOUGH: f64 = 30.0;

/// A bot uses an ability by itself as often as in the game.
#[test]
fn bots_use_abilities_as_often_as_in_the_game() {
    Table::read("c031_tries").check(&[], 0, |row| {
        let pause = pause(&row.settings(&DASH, &[]), &row.settings(&BOT, &[]));
        if row.number("uses") < ENOUGH {
            return Finding::Same;
        }
        let mean = row.number("mean time between two uses");
        let own = row.number("the same with 144 frames per second") / mean - 1.0;
        compare_within(GAP + own.abs(), &[pause.mean() / mean], &[1.0])
    });
}

/// A bot with a target needs a free line for its abilities, whatever else they need (`FUN_1411da0c0` in 3.9.10), and only a time above 0
/// lets it decide anew (`FUN_1411daf70`). One that does not aim has no target.
#[test]
fn tries_need_a_free_line_and_a_time() {
    for (in_combat, no_aiming, frequency, time, expected) in [
        ("true", "false", "1", "0.5", vec![UNSEEN]),
        ("false", "false", "1", "0.5", vec![]),
        ("true", "true", "1", "0.5", vec![]),
        ("true", "false", "0.5", "0", vec![UNSEEN, UNDECIDED]),
        ("true", "true", "0.5", "0.5", vec![]),
    ] {
        let ability = [("AIUseInCombat", in_combat)];
        let bot = [
            ("NoAiming", no_aiming),
            ("UseAbilityFrequency", frequency),
            ("UseAbilityFreqMinTime", time),
            ("UseAbilityFreqMaxTime", time),
        ];
        let ability = DASH.settings(ability.into_iter());
        let bot = BOT.settings(bot.into_iter());
        let found = lost_tries(&ability, &bot).filter(|it| *it != NO_LIMITS);
        let found: Vec<_> = found.collect();
        assert_eq!(
            found, expected,
            "{in_combat} {no_aiming} {frequency} {time}"
        );
    }
}
