//! Puts the map of a new scenario together, with its zones and the paths of its bots.

use crate::file::header::Header;
use crate::file::text::clean;
use crate::map::write::{bot_spawn, complete, player_spawn, show, show_map, solids};
use crate::movement::slopes::slope_loss;
use crate::path::aiming::Aim;
use crate::path::write as paths;
use crate::write::bots::NewBots;
use crate::write::plain::NAME_ONLY;
use crate::zone::write as zones;
use crate::zone::write::Frame;
use contracts::scenario::Scenario;
use contracts::scenario::map::{Map, SpawnGroup};
use contracts::scenario::profiles::Player;

/// Most letters in the lists of characters of all spawn points together.
const MOST_LETTERS: usize = 20_000_000;

/// The bots of a new scenario, as far as a map must know them.
pub(crate) struct Body {
    /// Name of the bot in the source.
    pub(crate) bot: String,
    /// Name of its character in the new file.
    pub(crate) character: String,
    /// Its body.
    pub(crate) frame: Frame,
    /// How it arrives at waypoints.
    pub(crate) aim: Aim,
}

/// A map that is ready to be written.
pub(crate) struct NewMap {
    /// The JSON text.
    pub(crate) text: String,
    /// Says what is in it.
    pub(crate) summary: String,
}

/// Writes the name of the map and returns its content.
pub(crate) fn write(
    header: &mut Header,
    scenario: &Scenario,
    player: &Player,
    bots: &NewBots,
) -> String {
    let name = format!("{}.json", clean(&scenario.map.value));
    let mut reasons = Vec::new();
    let frame = Frame::of(&player.character);
    let empty = Map::default();
    let source = scenario.geometry.as_ref().map_or(&empty, |map| &map.value);
    let new = build(source, frame, &bots.bodies, &mut reasons);
    reasons.extend(slope_loss(source, scenario));
    match &scenario.geometry {
        Some(geometry) => {
            header.convert(&scenario.map, "MapName", name, &[]);
            let target = format!("[Map Data] {}", new.summary);
            header.report.add_value(geometry, Some(target), &reasons);
            let groups = geometry.value.spawn_groups.iter();
            for (group, path) in groups.filter_map(|group| Some((group, group.path.as_ref()?))) {
                let count = paths::waypoints(&path.value.points).len();
                let target = format!("[Map Data] {count} waypoints of a looping path");
                let loss = paths::loss(&path.value, aim(group, &bots.bodies));
                header.report.add_value(path, Some(target), loss.as_slice());
            }
        }
        None => {
            let reasons = [vec![NAME_ONLY], reasons].concat();
            header.convert(&scenario.map, "MapName", name, &reasons);
        }
    }
    new.text
}

/// Writes a map for some bots. It gets what it lacks: a ground, and places for
/// the player and for the bots.
pub(crate) fn build(
    map: &Map,
    player: Frame,
    bots: &[Body],
    reasons: &mut Vec<&'static str>,
) -> NewMap {
    let frames = std::iter::once(player).chain(bots.iter().map(|bot| bot.frame));
    let frames: Vec<_> = frames.collect();
    let half = frames.iter().map(|frame| frame.half).fold(0.0, f64::max);
    let map = complete(map, [player.half, half], reasons);
    let mut objects = solids(&map.solids, reasons);
    let brushes = objects.len();
    let spawns = map.player_spawns.iter();
    let spawns = spawns.map(|spawn| show(&player_spawn(spawn)));
    objects.extend(spawns);
    let zones = zones::write(&map.zones, &frames, reasons);
    objects.extend(zones.iter().map(show));
    let first = objects.len();
    bot_spawns(&map.spawn_groups, bots, &mut objects, reasons);
    NewMap {
        summary: format!(
            "{brushes} brushes, {} spawn points for bots{}",
            objects.len() - first,
            match zones::count(&zones) {
                0 => String::new(),
                count => format!(", {count} zones"),
            }
        ),
        text: show_map(&objects),
    }
}

/// Returns how the first bot of a spawn group arrives at waypoints.
fn aim(group: &SpawnGroup, bots: &[Body]) -> Option<Aim> {
    let mut bots = bots.iter();
    let body = bots.find(|body| group.bots.contains(&body.bot))?;
    Some(body.aim)
}

/// Adds the spawn points of the bots. If some bots use other ones, each point
/// names the characters that may appear there.
fn bot_spawns(
    groups: &[SpawnGroup],
    bots: &[Body],
    objects: &mut Vec<String>,
    reasons: &mut Vec<&'static str>,
) {
    let mut letters = 0;
    for (index, group) in groups.iter().enumerate() {
        let is_lost = |body: &&Body| !groups.iter().any(|group| group.bots.contains(&body.bot));
        let is_here =
            |body: &&Body| group.bots.contains(&body.bot) || (index == 0 && is_lost(body));
        let mut characters: Vec<&str> = Vec::new();
        for body in bots.iter().filter(is_here) {
            if !characters.contains(&body.character.as_str()) {
                characters.push(&body.character);
            }
        }
        if characters.is_empty() && !bots.is_empty() {
            continue;
        }
        let characters = if groups.len() == 1 {
            String::new()
        } else {
            characters.join(",")
        };
        if let Some(path) = &group.path {
            let aim = aim(group, bots);
            let found = paths::objects(&path.value, aim, index + 1, &characters);
            objects.extend(found.iter().map(show));
            continue;
        }
        for area in &group.areas {
            letters += characters.len();
            if letters > MOST_LETTERS {
                reasons.push("there are too many spawn points for different bots");
                return;
            }
            objects.push(show(&bot_spawn(area, &characters)));
        }
    }
}
