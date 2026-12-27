//! Leaves out the bots that never appear, because no spawn point is for them (docs/porting-followup.md, C-082).

#[cfg(test)]
mod tests;

use crate::common::slots::slot_bots;
use crate::common::teams::Teams;
use crate::file::format::{Document, Line};
use crate::file::header;
use crate::file::kinds::BOT;
use crate::file::profiles::Profiles;
use crate::map::read::Layout;
use support::settings::Key;

/// Settings with an entry for each slot of a bot.
const SLOTS: [&str; 3] = ["AddedBots", "BotTeams", "BotMaxLives"];

/// What the report says about them.
pub(crate) const ABSENT: &str = "bots without a spawn point never appear, so they are left out";

/// Returns a scenario without the slots whose bots never appear, or nothing if there are none, or no others.
pub(crate) fn leave_out<'a>(document: &Document<'a>, layout: &Layout) -> Option<Document<'a>> {
    let present = present(document, layout);
    if present.iter().all(|it| *it) || !present.contains(&true) {
        return None;
    }
    let mut document = document.clone();
    for line in &mut document.top {
        if let Line::Pair { key, value } = line
            && SLOTS.iter().any(|it| Key(it) == Key(key))
        {
            let slots = value.split(';').zip(present.iter().chain([&true]));
            let left = slots.filter_map(|(slot, is_there)| is_there.then_some(slot));
            *value = left.collect::<Vec<_>>().join(";").into();
        }
    }
    Some(document)
}

/// Tells for each slot whether one of its bots has a spawn point.
fn present(document: &Document, layout: &Layout) -> Vec<bool> {
    let top = header::read(document);
    let profiles = Profiles::new(&document.sections);
    let teams = top.text("BotTeams").split(';').chain(std::iter::repeat(""));
    let slots = top.text("AddedBots").split(';').zip(teams);
    let slots = slots.map(|(slot, team)| {
        let bots = slot_bots(&profiles, slot);
        slot.is_empty()
            || bots.iter().any(|name| {
                let bot = profiles.find(&BOT, name, &[]).value;
                layout.has_place(&top, Teams::of(team), bot.text("CharacterProfile"))
            })
    });
    slots.collect()
}
