//! Leaves only one bot in a scenario, with only one of its patterns, and those that push it. So nobody else decides what it does
//! (docs/porting-followup.md, C-084).

use crate::common::slots::slot_bots;
use crate::file::format::{Document, Line, Section};
use crate::file::header;
use crate::file::kinds::BOT;
use crate::file::profiles::Profiles;
use contracts::scenario::{BotKind, Scenario};
use contracts::trainer::Alone;

/// The lists of the scenario that have an entry for each place of a bot.
const LISTS: [&str; 3] = ["AddedBots", "BotTeams", "BotMaxLives"];

/// Leaves the others out of a scenario, or returns nothing if it has no such bot. The neutral scenario tells who pushes whom.
pub(crate) fn alone(document: &mut Document, scenario: &Scenario, who: Alone) -> Option<()> {
    let lists = {
        let profiles = Profiles::new(&document.sections);
        let top = header::read(document);
        let lists = LISTS.map(|key| Vec::from_iter(top.text(key).split(';').map(str::to_owned)));
        let slots = lists[0].iter().map(|slot| slot_bots(&profiles, slot));
        let slots: Vec<_> = slots.collect();
        let is_it = |names: &Vec<String>| names.iter().any(|name| is_same(name, who.bot));
        let own = slots.iter().position(is_it)?;
        let kinds = &scenario.bots.value.kinds;
        let helps = |names: &Vec<String>| names.iter().any(|name| pushes(kinds, name, who.bot));
        let others = (0..slots.len()).filter(|slot| *slot != own && helps(&slots[*slot]));
        let places: Vec<_> = [own].into_iter().chain(others).collect();
        lists.map(|list| {
            let of = |place: &usize| list.get(*place).cloned().unwrap_or_default();
            Vec::from_iter(places.iter().map(of))
        })
    };
    let [mut bots, teams, lives] = lists;
    *bots.first_mut()? = format!("{}.bot", who.bot);
    for (key, list) in LISTS.into_iter().zip([bots, teams, lives]) {
        if list.iter().any(|entry| !entry.is_empty()) {
            set(&mut document.top, key, list.join(";"));
        }
    }
    let is_bot = |section: &&mut Section| {
        section.name == BOT.name && is_same(&name(&section.lines).unwrap_or_default(), who.bot)
    };
    let section = document.sections.iter_mut().find(is_bot)?;
    set(
        &mut section.lines,
        "DodgeProfileNames",
        who.pattern.to_owned(),
    );
    set(&mut section.lines, "DodgeProfileWeights", "1.0".to_owned());
    Some(())
}

/// Tells whether two names are the same for the game.
fn is_same(one: &str, other: &str) -> bool {
    one.eq_ignore_ascii_case(other)
}

/// Tells whether a bot with a name pushes others, and is not the one that is left.
fn pushes(kinds: &[BotKind], name: &str, bot: &str) -> bool {
    let mut kinds = kinds.iter().filter(|kind| is_same(&kind.name, name));
    !is_same(name, bot)
        && kinds.any(|kind| {
            let profile = kind.profile.as_ref();
            profile.is_some_and(|it| it.value.is_helper || !it.value.pushes.is_empty())
        })
}

/// Returns the name of a section.
fn name(lines: &[Line]) -> Option<String> {
    lines.iter().find_map(|line| match line {
        Line::Pair { key, value } if is_same(key.trim(), "Name") => Some(value.trim().to_owned()),
        _ => None,
    })
}

/// Gives a setting a value, also if it is not there yet.
fn set(lines: &mut Vec<Line>, wanted: &'static str, text: String) {
    let mut pairs = lines.iter_mut().filter_map(|line| match line {
        Line::Pair { key, value } if is_same(key.trim(), wanted) => Some(value),
        _ => None,
    });
    if let Some(value) = pairs.next() {
        *value = text.into();
        return;
    }
    lines.insert(
        0,
        Line::Pair {
            key: wanted.into(),
            value: text.into(),
        },
    );
}

#[cfg(test)]
mod tests;
