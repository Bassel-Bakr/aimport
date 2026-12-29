//! Reads which bots are in the slots of a scenario, and in which order they appear.

use crate::KOVAAKS;
use crate::common::slots::rotation;
use crate::file::kinds::BOT;
use crate::file::names::{split_extension, split_names};
use crate::file::profiles::Profiles;
use contracts::scenario::{BotKind, Bots, Order, Sourced};
use support::settings::{MissingKey, Settings};

/// Reason for a rotation without repeats beside other bots.
const REPEATS: &str = "a bot of the rotation may appear twice in a row here";

/// Reads the bots of all slots, without their profiles. The weight of a bot is its number of slots,
/// and the bots of a rotation share theirs. Each slot only has its own bots.
pub(crate) fn read(profiles: &Profiles, top: &Settings) -> Result<Sourced<Bots>, MissingKey> {
    let key = "AddedBots";
    let slots = split_names(top.text(key));
    let mut bots = top.sourced(Bots::default(), &[key]);
    let order = one_order(profiles, top, &slots);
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
                if rotation.value.order == Order::InTurn && order.is_none() {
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
    if let Some((kinds, turns)) = order {
        bots.value.kinds = kinds;
        bots.value.turns = turns;
        bots.value.order = Order::InTurn;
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
/// long, each with its slot, and after how many turns each slot begins anew. This needs a rotation without any chance in each slot. One that ends before the others begins anew (0x14102ad60).
fn one_order(
    profiles: &Profiles,
    top: &Settings,
    slots: &[&str],
) -> Option<(Vec<BotKind>, Vec<usize>)> {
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
    let first = turns.first()?.len();
    let is_even = turns.iter().all(|kinds| kinds.len() == first);
    let count = if is_even {
        first
    } else {
        turns_together(&turns).min(turns_in_a_run(profiles, top, &turns))
    };
    let own = |place: usize| {
        (0..slots.len())
            .map(|other| f64::from(u8::from(other == place)))
            .collect()
    };
    let next = |place: usize, kind: &BotKind| BotKind {
        places: own(place),
        ..kind.clone()
    };
    let next = &next;
    let order = (0..count).flat_map(|turn| {
        turns
            .iter()
            .enumerate()
            .map(move |(place, kinds)| next(place, &kinds[turn % kinds.len()]))
    });
    let ends = turns.iter().map(|kinds| kinds.len().min(count));
    (slots.len() > 1).then(|| (order.collect(), ends.collect()))
}

/// Returns after how many turns some rotations end together, up to the most that a list may have.
fn turns_together(turns: &[Vec<BotKind>]) -> usize {
    let most = KOVAAKS.spawn_read.most_turns;
    let mut counts = 1..=most;
    let together = counts.find(|count| turns.iter().all(|kinds| count.is_multiple_of(kinds.len())));
    together.unwrap_or(most)
}

/// Returns how many bots of a slot can appear in a run at most, for the slot with the shortest waits. A time that kills make longer has no such end.
fn turns_in_a_run(profiles: &Profiles, top: &Settings, turns: &[Vec<BotKind>]) -> usize {
    let most = KOVAAKS.spawn_read.most_turns;
    let time = top.signed("Timelimit") / top.number("Timescale").unwrap_or(1.0);
    if top.signed("TimeRefilledByKill") > 0.0 || time.is_nan() || time <= 0.0 {
        return most;
    }
    let wait = |kind: &BotKind| {
        let bot = BOT.read(profiles.section(&BOT, &kind.name));
        profiles
            .character(bot.text("CharacterProfile"))
            .signed("MinRespawnDelay")
            .max(0.0)
    };
    let counts = turns.iter().map(|kinds| {
        let waits: Vec<_> = kinds.iter().map(wait).collect();
        let ends = (0..most).scan(0.0, |spent, turn| {
            *spent += waits[turn % waits.len()];
            Some(*spent)
        });
        ends.take_while(|spent| *spent <= time).count() + 1
    });
    counts.max().unwrap_or(most).min(most)
}
