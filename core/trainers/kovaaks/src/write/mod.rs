//! Writes the shared model as a KovaaKs scenario, which has everything in one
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
use contracts::model::Scenario;
use contracts::report::Report;

/// Writes a scenario and reports what each value became.
pub(crate) fn write(model: &Scenario, report: &mut Report) -> Document<'static> {
    let mut header = Header::new(report);
    let mut sections = Sections::default();
    scores::write(&mut header, model, bots::have_heads(model));
    sessions::write(&mut header, model);
    header.convert(&model.name, "Name", clean(&model.name.value), &[]);
    let player = plain::player(model);
    player::write(&mut header, model, &player, &mut sections);
    let bots = bots::write(&mut header, model, &player.value, &mut sections);
    let map = map::write(&mut header, model, &player.value, &bots);
    Document {
        top: header.into_lines(),
        sections: sections.into_sections(),
        map: Map::Json(map.into()),
    }
}
