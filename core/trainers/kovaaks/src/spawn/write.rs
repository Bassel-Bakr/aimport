//! Decides which bot is in each slot of a new scenario.
//!
//! The same bot always comes back to a slot, unless the slot has a rotation.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use crate::file::sections::Sections;
use crate::file::templates::ROTATION;
use crate::file::text::format_number;
use contracts::scenario::{Bots, Order};

/// Name of the rotations.
const NAME: &str = "Bots";

/// Reason for several bots at the same time that come from one round.
const OWN_ROUNDS: &str = "each slot of KovaaKs goes through all bots by itself before one comes back, not all \
                          slots together";

/// The slots of a new scenario.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Slots {
    /// What is in each slot, with its extension.
    pub(crate) added: Vec<String>,
    /// Everything that the slots need: first all bots, then the rotations.
    pub(crate) all: Vec<String>,
    /// How the slots differ from the source.
    pub(crate) reasons: Vec<&'static str>,
}

/// Fills the slots with bots that have these names, and adds the rotations that
/// they need.
pub(crate) fn fill(bots: &Bots, names: &[String], sections: &mut Sections) -> Slots {
    let mut slots = Slots::default();
    if bots.count > KOVAAKS.spawn_write.most_slots {
        slots.reasons.push("AimPort writes at most 1000 bots");
    }
    let count = bots.count.clamp(0, KOVAAKS.spawn_write.most_slots) as usize;
    let differ = names.iter().any(|name| *name != names[0]);
    let (added, has_rotation) = match bots.order {
        Order::Random | Order::Rounds if differ => {
            if bots.order == Order::Rounds && count > 1 && shares_a_round(bots) {
                slots.reasons.push(OWN_ROUNDS);
            }
            (vec![random(bots, names, sections); count], true)
        }
        Order::InTurn if differ => (in_turn(names, count, sections, &mut slots.reasons), true),
        _ => (fixed(bots, names, count, &mut slots.reasons), false),
    };
    let files = names.iter().map(|name| format!("{name}.bot"));
    let files = files.filter(|file| has_rotation || added.contains(file));
    for file in files.chain(added.iter().cloned()) {
        if !slots.all.contains(&file) {
            slots.all.push(file);
        }
    }
    slots.added = added;
    slots
}

/// Tells whether the bots of all places come from the same round.
fn shares_a_round(bots: &Bots) -> bool {
    bots.kinds.iter().all(|kind| kind.places.is_empty())
}

/// Gives each bot some slots.
fn fixed(
    bots: &Bots,
    names: &[String],
    count: usize,
    reasons: &mut Vec<&'static str>,
) -> Vec<String> {
    let shares = share_slots(bots, count);
    if shares.contains(&0) {
        reasons.push("KovaaKs has one bot in each slot, so some bots have no place");
    }
    let slots = names.iter().zip(shares);
    let slots = slots.flat_map(|(name, share)| vec![format!("{name}.bot"); share]);
    slots.collect()
}

/// Divides the slots between the bots by weight. The bots with the largest
/// remainders get the slots that are left.
fn share_slots(bots: &Bots, slots: usize) -> Vec<usize> {
    let total: f64 = bots.kinds.iter().map(|kind| kind.weight).sum();
    let exact = |kind: usize| bots.kinds[kind].weight / total * slots as f64;
    let mut shares: Vec<_> = (0..bots.kinds.len())
        .map(|kind| exact(kind) as usize)
        .collect();
    let mut order: Vec<_> = (0..shares.len()).collect();
    order.sort_by(|a, b| exact(*b).fract().total_cmp(&exact(*a).fract()));
    let left = slots.saturating_sub(shares.iter().sum());
    for kind in order.into_iter().take(left) {
        shares[kind] += 1;
    }
    shares
}

/// Adds the rotation that picks any bot by its weight, or any that has not been in the round, and returns its
/// file.
fn random(bots: &Bots, names: &[String], sections: &mut Sections) -> String {
    let weights = bots.kinds.iter().map(|kind| format_number(kind.weight));
    add(names, &weights.collect::<Vec<_>>(), bots.order, sections)
}

/// Adds a rotation for each slot, which together go through all bots in their
/// order, and returns their files. If that takes too many entries, every slot
/// goes through all bots.
fn in_turn(
    names: &[String],
    count: usize,
    sections: &mut Sections,
    reasons: &mut Vec<&'static str>,
) -> Vec<String> {
    if count > 1 {
        let reason = "each slot goes through its own share of the bots, so their order changes if \
                      some live longer";
        reasons.push(reason);
    }
    let turns = names.len() / greatest_divisor(names.len(), count);
    let weights = vec![format_number(1.0); turns.max(names.len())];
    if count * turns > KOVAAKS.spawn_write.most_turns {
        let weights = &weights[..names.len()];
        return vec![add(names, weights, Order::InTurn, sections); count];
    }
    let slots = (0..count).map(|slot| {
        let entries = (0..turns).map(|turn| names[(slot + turn * count) % names.len()].clone());
        let entries: Vec<_> = entries.collect();
        add(&entries, &weights[..turns], Order::InTurn, sections)
    });
    slots.collect()
}

/// Adds a rotation and returns its file.
fn add(names: &[String], weights: &[String], order: Order, sections: &mut Sections) -> String {
    let changes = vec![
        ("ProfileNames", names.join(";")),
        ("ProfileWeights", weights.join(";")),
        ("Randomized", (order != Order::InTurn).to_string()),
        ("AllowRepeatEntries", (order != Order::Rounds).to_string()),
    ];
    format!("{}.rot", sections.add(&ROTATION, NAME, changes))
}

/// Returns the greatest number that divides both, or the one that is not 0.
fn greatest_divisor(one: usize, other: usize) -> usize {
    if other == 0 {
        one.max(1)
    } else {
        greatest_divisor(other, one % other)
    }
}
