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

use crate::file::format::{Document, Map};
use crate::file::header::Header;
use crate::file::sections::Sections;
use crate::file::text::clean;
use crate::score::write as scores;
use crate::session::write as sessions;
use contracts::report::Report;
use contracts::scenario::Scenario;

/// Writes a scenario and reports what each value became.
pub(crate) fn write(scenario: &Scenario, report: &mut Report) -> Document<'static> {
    let mut header = Header::new(report);
    let mut sections = Sections::default();
    scores::write(&mut header, scenario, bots::have_heads(scenario));
    sessions::write(&mut header, scenario);
    header.convert(&scenario.name, "Name", clean(&scenario.name.value), &[]);
    let player = plain::player(scenario);
    player::write(&mut header, scenario, &player, &mut sections);
    let bots = bots::write(&mut header, scenario, &player.value, &mut sections);
    let map = map::write(&mut header, scenario, &player.value, &bots);
    Document {
        top: header.into_lines(),
        sections: sections.into_sections(),
        map: Map::Json(map.into()),
    }
}
