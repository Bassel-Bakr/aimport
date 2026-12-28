//! Reads which bots a slot of a scenario can have: the one that it names, or those of its rotation.

use crate::file::kinds::ROTATION;
use crate::file::names::{split_extension, split_names, weighted};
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

/// Reads the bots of a rotation, with weights that add up to 1. If they appear in turn, their weights in the
/// file have no effect. At random, each one comes once before any of them comes back, unless entries may
/// repeat (docs/porting-followup.md, C-080).
pub(crate) fn rotation(profiles: &Profiles, name: &str) -> Option<Sourced<Bots>> {
    profiles.section(&ROTATION, name)?;
    let found = profiles.find(&ROTATION, name, &[]);
    let is_random = found.value.flag("Randomized");
    let entries = if is_random {
        weighted(&found.value, "ProfileNames", "ProfileWeights")
    } else {
        let names = split_names(found.value.text("ProfileNames")).into_iter();
        names.map(|name| (name, 1.0)).collect()
    };
    let total: f64 = entries.iter().map(|(_, weight)| weight).sum();
    let first = entries.first()?.0;
    let has_others = entries.iter().any(|(name, _)| *name != first);
    let order = if !is_random {
        Order::InTurn
    } else if has_others && !found.value.flag("AllowRepeatEntries") {
        Order::Rounds
    } else {
        Order::Random
    };
    let kinds = entries.iter().map(|(name, weight)| BotKind {
        name: (*name).to_owned(),
        weight: weight / total,
        places: Vec::new(),
        profile: None,
    });
    let bots = Bots {
        kinds: kinds.collect(),
        order,
        ..Bots::default()
    };
    Some(found.map(|_| bots))
}
