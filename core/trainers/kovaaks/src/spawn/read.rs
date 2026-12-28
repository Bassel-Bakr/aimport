//! Reads which bots are in the slots of a scenario, and in which order they appear.

use crate::common::slots::rotation;
use crate::file::names::{split_extension, split_names};
use crate::file::profiles::Profiles;
use contracts::scenario::{BotKind, Bots, Order, Sourced};
use support::settings::{MissingKey, Settings};

/// Reason for the bots of several rotations.
const ONE_ORDER: &str =
    "the bots of all slots follow each other in one order, which differs if some live longer";

/// Reason for a rotation without repeats beside other bots.
const REPEATS: &str = "a bot of the rotation may appear twice in a row here";

/// Reads the bots of all slots, without their profiles. The weight of a bot is its number of slots,
/// and the bots of a rotation share theirs. Each slot only has its own bots.
pub(crate) fn read(profiles: &Profiles, top: &Settings) -> Result<Sourced<Bots>, MissingKey> {
    let key = "AddedBots";
    let slots = split_names(top.text(key));
    let mut bots = top.sourced(Bots::default(), &[key]);
    let are_ordered = one_order(profiles, &slots).is_some();
    let rounds = one_round(profiles, &slots);
    for (place, slot) in slots.iter().enumerate() {
        let (name, extension) = split_extension(slot, &["bot", "rot"]);
        let is_rotation = extension.eq_ignore_ascii_case("rot");
        let rotation = is_rotation.then(|| rotation(profiles, name)).flatten();
        match rotation {
            Some(rotation) if rotation.value.order == Order::InTurn && slots.len() == 1 => {
                bots.value = rotation.value.clone();
                bots = bots.with(&rotation);
            }
            Some(rotation) => {
                let kinds = &rotation.value.kinds;
                let is_even = rotation.value.order == Order::Rounds;
                let even = 1.0 / kinds.len() as f64;
                for kind in kinds {
                    let weight = if is_even { even } else { kind.weight };
                    bots.value.add(&kind.name, weight, place);
                }
                bots = bots.with(&rotation);
                if is_even && rounds.is_none() {
                    bots = bots.caveat(REPEATS);
                }
                bots.value.order = Order::Random;
                if rotation.value.order == Order::InTurn && !are_ordered {
                    bots = bots.caveat("bots of a rotation appear at random, not in turn");
                }
            }
            None => bots.value.add(name, 1.0, place),
        }
        bots.value.count += 1;
    }
    if bots.value.kinds.is_empty() {
        return Err(MissingKey(key));
    }
    if let Some(kinds) = one_order(profiles, &slots) {
        bots.value.kinds = kinds;
        bots.value.order = Order::InTurn;
        bots = bots.caveat(ONE_ORDER);
    }
    if let Some(kinds) = rounds {
        bots.value.kinds = kinds;
        bots.value.order = Order::Rounds;
    }
    Ok(bots)
}

/// Returns the bots of a rotation without repeats that is in all slots. Each slot goes through all of them by
/// itself.
fn one_round(profiles: &Profiles, slots: &[&str]) -> Option<Vec<BotKind>> {
    let first = slots.first()?;
    let (name, extension) = split_extension(first, &["bot", "rot"]);
    let is_same = slots.iter().all(|slot| slot.eq_ignore_ascii_case(first));
    let is_rotation = is_same && extension.eq_ignore_ascii_case("rot");
    let found = is_rotation
        .then(|| rotation(profiles, name))
        .flatten()?
        .value;
    let kinds = found.kinds.into_iter().map(|kind| BotKind {
        places: vec![kind.weight; slots.len()],
        ..kind
    });
    (found.order == Order::Rounds).then(|| kinds.collect())
}

/// Returns the bots of several slots in the order in which they appear, as long as all of them live equally
/// long. This needs a rotation in each slot, and all of the same length without any chance.
fn one_order(profiles: &Profiles, slots: &[&str]) -> Option<Vec<BotKind>> {
    let turns = slots.iter().map(|slot| {
        let (name, extension) = split_extension(slot, &["bot", "rot"]);
        let is_rotation = extension.eq_ignore_ascii_case("rot");
        let found = is_rotation
            .then(|| rotation(profiles, name))
            .flatten()?
            .value;
        (found.order == Order::InTurn).then_some(found.kinds)
    });
    let turns: Vec<_> = turns.collect::<Option<_>>()?;
    let count = turns.first()?.len();
    let is_even = slots.len() > 1 && turns.iter().all(|kinds| kinds.len() == count);
    let order = (0..count).flat_map(|turn| turns.iter().map(move |kinds| kinds[turn].clone()));
    is_even.then(|| order.collect())
}
