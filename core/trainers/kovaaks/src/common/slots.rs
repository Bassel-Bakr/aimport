//! Reads which bots a slot of a scenario can have: the one that it names, or those of its rotation.

use crate::file::kinds::ROTATION;
use crate::file::names::{split_extension, weighted};
use crate::file::profiles::Profiles;
use contracts::scenario::{BotKind, Bots, Order, Sourced};

/// Returns the names of the bots that can be in a slot.
pub(crate) fn slot_bots(profiles: &Profiles, slot: &str) -> Vec<String> {
    let (name, extension) = split_extension(slot, &["bot", "rot"]);
    let is_rotation = extension.eq_ignore_ascii_case("rot");
    match is_rotation.then(|| rotation(profiles, name)).flatten() {
        Some(rotation) => {
            let kinds = rotation.value.kinds.into_iter();
            kinds.map(|kind| kind.name).collect()
        }
        None => vec![name.to_owned()],
    }
}

/// Reads the bots of a rotation, with weights that add up to 1. They only
/// appear in turn if no weight matters.
pub(crate) fn rotation(profiles: &Profiles, name: &str) -> Option<Sourced<Bots>> {
    profiles.section(&ROTATION, name)?;
    let found = profiles.find(&ROTATION, name, &[]);
    let entries = weighted(&found.value, "ProfileNames", "ProfileWeights");
    let total: f64 = entries.iter().map(|(_, weight)| weight).sum();
    let first = entries.first()?.1;
    let is_even = entries.iter().all(|(_, weight)| *weight == first);
    let is_random = found.value.flag("Randomized");
    let kinds = entries.iter().map(|(name, weight)| BotKind {
        name: (*name).to_owned(),
        weight: weight / total,
        places: Vec::new(),
        profile: None,
    });
    let bots = Bots {
        kinds: kinds.collect(),
        order: if !is_random && is_even {
            Order::InTurn
        } else {
            Order::Random
        },
        ..Bots::default()
    };
    let first = entries.first()?.0;
    let has_others = entries.iter().any(|(name, _)| *name != first);
    let repeats = is_random && has_others && !found.value.flag("AllowRepeatEntries");
    let mut bots = found.map(|_| bots);
    if repeats {
        bots = bots.caveat("a bot of the rotation may appear twice in a row here");
    }
    Some(if is_random || is_even {
        bots
    } else {
        bots.caveat("bots of a rotation appear at random by their weight, not in turn")
    })
}
