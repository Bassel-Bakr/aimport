//! Writes the shared model as a KovaaKs scenario, which has everything in one
//! file, and reports what each value became.
//!
//! The settings are those of a file from KovaaKs 3.9.10, in its order
//! (docs/kovaaks-sce-format.md, section 2). Settings that no rule sets keep
//! their defaults.

pub(crate) mod abilities;
pub(crate) mod profiles;

use crate::file::format::{Document, Map};
use crate::file::header::Header;
use crate::file::sections::Sections;
use crate::file::text::clean;
use crate::map::write as maps;
use crate::map::write::Frame;
use crate::movement::slopes::slope_loss;
use crate::path::write as paths;
use crate::score::write as scores;
use crate::session::write as sessions;
use crate::session::write::bot_lives;
use crate::spawn::write as slots;
use crate::write::profiles::{NAME_ONLY, NewBots};
use contracts::model::profiles::Player;
use contracts::model::{Scenario, Sourced, map};
use contracts::report::Report;

/// Writes the player with the weapons.
fn write_player(
    header: &mut Header,
    model: &Scenario,
    player: &Sourced<Player>,
    sections: &mut Sections,
) {
    let name = profiles::write_player(model, player, sections, header.report);
    let reasons: &[_] = if model.player.is_some() {
        &[]
    } else {
        &[NAME_ONLY]
    };
    header.set("PlayerCharacters", name.clone());
    header.convert(&model.character, "PlayerProfile", name, reasons);
}

/// Writes the bots, what is in each slot, and the settings for each slot.
fn write_bots(
    header: &mut Header,
    model: &Scenario,
    player: &Player,
    sections: &mut Sections,
) -> NewBots {
    let new = profiles::write_bots(model, player, sections, header.report);
    let bots = &model.bots;
    let mut slots = slots::fill(&bots.value, &new.names, sections);
    if bots.value.kinds.iter().any(|kind| kind.profile.is_none()) {
        slots.reasons.push(NAME_ONLY);
    }
    let count = slots.added.len();
    header.convert(bots, "AddedBots", slots.added.join(";"), &slots.reasons);
    header.set("BotCharacters", slots.all.join(";"));
    header.set("BotTeams", vec!["2"; count].join(";"));
    header.set("InvincibleBots", new.invincible.to_string());
    bot_lives(header, &model.bot_lives, count);
    new
}

/// Writes the name of the map and returns its content.
fn write_map(header: &mut Header, model: &Scenario, player: &Player, bots: &NewBots) -> String {
    let name = format!("{}.json", clean(&model.map.value));
    let mut reasons = Vec::new();
    let frame = Frame::of(&player.character);
    let empty = map::Map::default();
    let source = model.geometry.as_ref().map_or(&empty, |map| &map.value);
    let new = maps::write(source, frame, &bots.bodies, &mut reasons);
    reasons.extend(slope_loss(source, model));
    match &model.geometry {
        Some(geometry) => {
            header.convert(&model.map, "MapName", name, &[]);
            let target = format!("[Map Data] {}", new.summary);
            header.report.add_value(geometry, Some(target), &reasons);
            let groups = geometry.value.spawn_groups.iter();
            for path in groups.filter_map(|group| group.path.as_ref()) {
                let count = paths::waypoints(&path.value.points).len();
                let target = format!("[Map Data] {count} waypoints of a looping path");
                header.report.add_value(path, Some(target), &[]);
            }
        }
        None => {
            let reasons = [vec![NAME_ONLY], reasons].concat();
            header.convert(&model.map, "MapName", name, &reasons);
        }
    }
    new.text
}

/// Writes a scenario and reports what each value became.
pub(crate) fn write(model: &Scenario, report: &mut Report) -> Document<'static> {
    let mut header = Header::new(report);
    let mut sections = Sections::default();
    scores::write(&mut header, model, profiles::have_heads(model));
    sessions::write(&mut header, model);
    header.convert(&model.name, "Name", clean(&model.name.value), &[]);
    let player = profiles::player(model);
    write_player(&mut header, model, &player, &mut sections);
    let bots = write_bots(&mut header, model, &player.value, &mut sections);
    let map = write_map(&mut header, model, &player.value, &bots);
    Document {
        top: header.into_lines(),
        sections: sections.into_sections(),
        map: Map::Json(map.into()),
    }
}
