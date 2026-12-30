//! Writes the neutral scenario as a KovaaKs scenario, which has everything in one
//! file, and reports what each value became.
//!
//! The settings are those of a file from KovaaKs 3.9.10, in its order
//! (docs/kovaaks-sce-format.md, section 2). Settings that no rule sets keep
//! their defaults.

pub(crate) mod abilities;
pub(crate) mod bots;
pub(crate) mod map;
pub(crate) mod plain;
pub(crate) mod player;
pub(crate) mod rooms;

use crate::file::format::{Document, Map};
use crate::file::header::Header;
use crate::file::recordings::Recording;
use crate::file::sections::Sections;
use crate::file::text::clean;
use crate::score::{headshots, write as scores};
use crate::session::write as sessions;
use contracts::Options;
use contracts::choices::Choice;
use contracts::report::Report;
use contracts::scenario::Scenario;

/// Writes a scenario, with the recorded movement of its bots if it may, and reports what each value became.
pub(crate) fn write(
    scenario: &Scenario,
    options: Options,
    report: &mut Report,
) -> (Document<'static>, Vec<Recording>) {
    let mut header = Header::new(report);
    let mut sections = Sections::default();
    let characters = bots::characters(scenario);
    let mut player = plain::player(scenario);
    let split = headshots::split(&scenario.points, &mut player.value, &characters);
    scores::write(&mut header, scenario, &characters, split);
    sessions::write(&mut header, scenario);
    header.convert(&scenario.name, "Name", clean(&scenario.name.value), &[]);
    let mut recordings = Vec::new();
    player::write(
        &mut header,
        scenario,
        &player,
        &mut sections,
        &mut recordings,
    );
    let allowed = options
        .choices
        .has(Choice::Recordings)
        .then_some(&mut recordings);
    let effort = options.effort;
    let bots = bots::write(
        &mut header,
        scenario,
        &player.value,
        &mut sections,
        effort,
        allowed,
    );
    let map = map::write(&mut header, scenario, &player.value, &bots);
    let document = Document {
        top: header.into_lines(),
        sections: sections.into_sections(),
        map: Map::Json(map.into()),
    };
    (document, recordings)
}
