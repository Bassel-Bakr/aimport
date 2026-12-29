//! Checks how bots appear that never die.

use super::*;
use crate::spawn::samples::kind;
use contracts::scenario::Sourced;

/// Builds a bot with a wait of 1 s that can die or not, and appears at some places with these weights.
fn bot(name: &str, places: &[f64], dies: bool) -> BotKind {
    let mut kind = kind(name, 0.0);
    let bot = &mut kind.profile.as_mut().expect("it has a profile").value;
    (bot.character.invincible, bot.respawn_delay) = (!dies, Range::new(1.0, 1.0));
    BotKind {
        weight: places.iter().sum(),
        places: places.to_vec(),
        ..kind
    }
}

/// Lines up some bots, and returns their names, their order and their waits.
fn line_up_all(kinds: Vec<BotKind>, count: i32) -> Option<(Vec<String>, Order, Vec<Range>)> {
    let bots = Bots {
        count,
        kinds,
        ..Bots::default()
    };
    let scenario = Scenario {
        bots: Sourced::unsourced(bots),
        ..Scenario::default()
    };
    let new = line_up(&scenario)?.bots.value;
    let waits = new
        .kinds
        .iter()
        .filter_map(|kind| Some(kind.profile.as_ref()?.value.respawn_delay));
    Some((
        new.kinds.iter().map(|kind| kind.name.clone()).collect(),
        new.order,
        waits.collect(),
    ))
}

/// Each place of the source has its bot from the start and keeps it. So the list has one entry for each place, in their order, and nobody waits.
#[test]
fn bots_that_never_die_appear_in_the_order_of_their_places() {
    let kinds = vec![
        bot("A", &[1.0, 0.0, 1.0], false),
        bot("B", &[0.0, 1.0], false),
    ];
    let names = ["A", "B", "A"].map(str::to_owned).to_vec();
    assert_eq!(
        line_up_all(kinds, 3),
        Some((names, Order::InTurn, vec![Range::default(); 3]))
    );
}

/// If one of them can die, or if there is only one, nothing changes.
#[test]
fn other_bots_stay_as_they_are() {
    let kinds = vec![bot("A", &[1.0], false), bot("B", &[0.0, 1.0], true)];
    assert_eq!(line_up_all(kinds, 2), None);
    assert_eq!(line_up_all(vec![bot("A", &[1.0], false)], 1), None);
}

/// If chance chooses between two bots at a place, it still does, but nobody waits.
#[test]
fn chance_stays_at_places_with_several_bots() {
    let kinds = vec![bot("A", &[0.5, 0.5], false), bot("B", &[0.5, 0.5], false)];
    let names = ["A", "B"].map(str::to_owned).to_vec();
    assert_eq!(
        line_up_all(kinds, 2),
        Some((names, Order::Fixed, vec![Range::default(); 2]))
    );
}
