//! Finds lists of bots in which each spawn point always has the same one (docs/spawning.md, part 5).
//!
//! With `BOT LIFETIME`, a point is closed as long as the bot lives that has appeared there. If a timer goes on through the list and there are at least as many bots as points, each open point gets a bot of its group again and again.

use crate::AIMBEAST;
use crate::play::events::events;
use crate::read::Source;
use crate::read::bots::Entry;
use crate::read::list::{BY_EVENTS, order};
use crate::read::map::ReadMap;
use crate::spawn::read::{closed_for, threshold};
use crate::spawn::write::mark;
use contracts::scenario::Order;
use contracts::scenario::map::Spawn;
use contracts::scenario::profiles::Player;
use geometry::maths::Maths;
use simulation::stage::events::{Cue, Feat};

impl Source<'_> {
    /// Tells whether spawn points are closed as long as their bots live, while a timer goes on through the list and the player stays in place, whether or not they can jump there.
    pub(super) fn keeps_places(&self, player: &Player) -> bool {
        let is_on = |key: &str| self.settings.flag(key);
        let all = [BY_EVENTS, "Enable Events?"];
        let stays = player.character.movement.speed == 0.0 || is_on("DisablePlayerMovement?");
        let others = ["RandomizeInitialPlayerSpawnPoint", "SpawnInOrderID?"];
        closed_for(&self.settings).is_some()
            && all.into_iter().all(is_on)
            && stays
            && !others.into_iter().any(is_on)
            && order(&self.settings) == Order::InTurn
            && threshold(&self.settings).is_none()
            && self.goes_on()
    }

    /// Tells whether a timer always goes on to the next bot of the list.
    fn goes_on(&self) -> bool {
        let events = events(self.scenario, &self.settings);
        let mut events = events.all.iter();
        events.any(|event| {
            matches!(event.cue, Cue::Timer(_))
                && event.chance >= 1.0
                && event.feats.contains(&Feat::Forward)
        })
    }

    /// Returns the bots of a list with their numbers of places as weights, if each place always has the same one. Those whose points are all in the player never appear.
    pub(super) fn slots(&self, entries: &[Entry], map: &ReadMap, count: i32) -> Option<Vec<Entry>> {
        let radius = self.settings.number("SpawnOverlapProtectionRadius");
        let apart = radius.unwrap_or_default() + mark();
        let player = map.player_spawns.first()?;
        let mut slots: Vec<Entry> = Vec::new();
        let mut open: Vec<Spawn> = Vec::new();
        for entry in entries {
            let known = slots.iter().find(|slot| slot.group == entry.group);
            if let Some(slot) = known {
                if !slot.name.eq_ignore_ascii_case(&entry.name) {
                    return None;
                }
                continue;
            }
            let points = map.points.iter().filter(|(_, group)| *group == entry.group);
            let points: Vec<_> = points.map(|(spawn, _)| *spawn).collect();
            let taken = points.iter().filter(|spawn| is_in(spawn, player)).count();
            if points.is_empty() || (taken > 0 && taken < points.len()) {
                return None;
            }
            if taken == 0 {
                slots.push(Entry {
                    weight: points.len() as f64,
                    ..entry.clone()
                });
                open.extend(points);
            }
        }
        let is_enough = usize::try_from(count).is_ok_and(|count| count >= open.len());
        (!open.is_empty() && is_enough && are_apart(&open, apart)).then_some(slots)
    }
}

/// Tells whether a spawn point is in the body of a player who appears at another one.
fn is_in(spawn: &Spawn, player: &Spawn) -> bool {
    let bodies = &AIMBEAST.common_bodies;
    let way = spawn.position - player.position;
    way.x.hypotenuse(way.y) < bodies.player_radius + mark()
        && way.z.abs() < bodies.half_player + mark()
}

/// Tells whether no two points are closer than a distance.
fn are_apart(points: &[Spawn], distance: f64) -> bool {
    let mut pairs = points.iter().enumerate();
    pairs.all(|(index, one)| {
        let mut others = points[index + 1..].iter();
        others.all(|other| (other.position - one.position).length() >= distance)
    })
}
