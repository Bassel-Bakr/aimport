//! Tests for the slots.

use super::*;
use crate::file::format::Line;

/// Fills slots with bots that have one letter as their name. Returns what is
/// in the slots and the names in each rotation.
fn fill_slots(count: i32, weights: &[f64], order: Order) -> (Slots, Vec<String>) {
    let names = ["A", "B", "C", "D"].map(str::to_owned);
    let names = &names[..weights.len()];
    let mut bots = Bots {
        count,
        order,
        ..Bots::default()
    };
    for (name, weight) in names.iter().zip(weights) {
        bots.add(name, *weight, 0);
    }
    let mut sections = Sections::default();
    let slots = fill(&bots, names, &mut sections);
    let rotations = sections.into_sections().into_iter().flat_map(|section| {
        let lines = section.lines.into_iter();
        lines.filter_map(|line| match line {
            Line::Pair { key, value } if key == "ProfileNames" => Some(value.into_owned()),
            _ => None,
        })
    });
    (slots, rotations.collect())
}

/// Slots are shared by weight, and bots may end up without one.
#[test]
fn fixed_bots_share_the_slots() {
    let fixed = |count, weights: &[f64]| {
        let (slots, rotations) = fill_slots(count, weights, Order::Fixed);
        assert_eq!(rotations, Vec::<String>::new());
        let added = slots.added.concat().replace(".bot", "");
        (added, slots.all.len(), slots.reasons.len())
    };
    assert_eq!(fixed(3, &[1.0; 3]), ("ABC".to_owned(), 3, 0));
    assert_eq!(fixed(4, &[1.0, 2.0, 1.0]), ("ABBC".to_owned(), 3, 0));
    assert_eq!(fixed(5, &[1.0; 3]), ("AABBC".to_owned(), 3, 0));
    assert_eq!(fixed(2, &[1.0; 3]), ("AB".to_owned(), 2, 1));
}

/// Bots that appear at random share one rotation.
#[test]
fn random_bots_have_a_rotation() {
    let (slots, rotations) = fill_slots(2, &[1.0, 3.0], Order::Random);
    assert_eq!(slots.added, ["Bots.rot", "Bots.rot"]);
    assert_eq!(slots.all, ["A.bot", "B.bot", "Bots.rot"]);
    assert_eq!(rotations, ["A;B"]);
    let (slots, rotations) = fill_slots(2, &[1.0], Order::Random);
    assert_eq!(slots.added, ["A.bot", "A.bot"]);
    assert_eq!(rotations, Vec::<String>::new());
}

/// Bots that appear in turn are dealt to the slots, so that the first ones
/// appear together.
#[test]
fn bots_in_turn_are_dealt() {
    let (slots, rotations) = fill_slots(1, &[1.0; 3], Order::InTurn);
    assert_eq!(slots.reasons, Vec::<&str>::new());
    assert_eq!(rotations, ["A;B;C"]);
    let (slots, rotations) = fill_slots(2, &[1.0; 4], Order::InTurn);
    assert_eq!(slots.added, ["Bots.rot", "Bots (2).rot"]);
    assert_eq!(slots.reasons.len(), 1);
    assert_eq!(rotations, ["A;C", "B;D"]);
    let (_, rotations) = fill_slots(2, &[1.0; 3], Order::InTurn);
    assert_eq!(rotations, ["A;C;B", "B;A;C"]);
}

/// An absurd number of bots does not make an absurd file.
#[test]
fn slots_are_limited() {
    let (slots, rotations) = fill_slots(i32::MAX, &[1.0; 3], Order::InTurn);
    assert_eq!(slots.added.len(), 1000);
    assert_eq!(slots.reasons.len(), 2);
    assert_eq!(rotations.len(), 3);
}
