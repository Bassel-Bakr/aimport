//! Puts the map of a new scenario together, with its zones and the paths of its bots.

use crate::file::header::Header;
use crate::file::text::clean;
use crate::map::write as maps;
use crate::map::write::Frame;
use crate::movement::slopes::slope_loss;
use crate::path::write as paths;
use crate::write::bots::NewBots;
use crate::write::plain::NAME_ONLY;
use contracts::model::profiles::Player;
use contracts::model::{Scenario, map};

/// Writes the name of the map and returns its content.
pub(crate) fn write(
    header: &mut Header,
    model: &Scenario,
    player: &Player,
    bots: &NewBots,
) -> String {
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
