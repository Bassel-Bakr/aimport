//! Reads the spawn groups of bots (docs/porting-followup.md, C-062). If a bot with one dies, the game
//! waits until all living bots of the same group are dead. Then all of them come back together.

use crate::common::slots::slot_bots;
use crate::file::kinds::BOT;
use crate::file::names::split_names;
use crate::file::profiles::Profiles;
use contracts::scenario::Bots;
use support::settings::Settings;

/// Group of all bots of a new scenario that come back together. Any number but 0 is one.
const ALL: i32 = 1;

/// Reason for a bot that waits for some of the others, but not for all.
const ALONE: &str =
    "it comes back as soon as it is dead, not only when all bots of its spawn group are";

/// Reads the bots that each slot can have with their spawn groups.
pub(crate) fn read(profiles: &Profiles, top: &Settings) -> Vec<Vec<(String, i32)>> {
    let slots = split_names(top.text("AddedBots")).into_iter();
    let groups = slots.map(|slot| {
        let names = slot_bots(profiles, slot).into_iter();
        let names = names.map(|name| {
            let group = profiles.find(&BOT, &name, &[]).value.signed("SpawnGroup") as i32;
            (name, group)
        });
        names.collect()
    });
    groups.collect()
}

/// Returns the group of a bot in a new scenario, if it has one. All bots have the same one if they come back together.
pub(crate) fn record(together: bool, group: Option<i32>) -> Option<(&'static str, String)> {
    let group = if together { Some(ALL) } else { group };
    group.map(|group| ("SpawnGroup", group.to_string()))
}

/// Decides whether all bots come back together, from the spawn groups of the bots in each slot. If
/// only some of them wait for each other, those bots say so.
pub(crate) fn apply(bots: &mut Bots, slots: &[Vec<(String, i32)>]) {
    let all: Vec<i32> = slots.iter().flatten().map(|(_, group)| *group).collect();
    let has_one = all.iter().all(|group| *group != 0 && *group == all[0]);
    bots.together = slots.len() > 1 && has_one;
    if bots.together {
        return;
    }
    for kind in &mut bots.kinds {
        if !waits(&kind.name, slots) {
            continue;
        }
        if let Some(bot) = kind.profile.take() {
            kind.profile = Some(bot.caveat(ALONE));
        }
    }
}

/// Tells whether a bot has a spawn group that a bot in another slot has, too.
fn waits(name: &str, slots: &[Vec<(String, i32)>]) -> bool {
    let is_own = |(other, _): &&(String, i32)| other.eq_ignore_ascii_case(name);
    slots.iter().enumerate().any(|(index, slot)| {
        let own = slot.iter().find(is_own).map(|(_, group)| *group);
        let group = own.filter(|group| *group != 0);
        let has_group = |slot: &Vec<(String, i32)>| slot.iter().any(|it| Some(it.1) == group);
        let mut others = slots.iter().enumerate().filter(|(it, _)| *it != index);
        group.is_some() && others.any(|(_, slot)| has_group(slot))
    })
}
