//! Measures how far from the player bots are in their map, if walls ahead of them or behind them turn them around.
//!
//! The neutral scenario has no rule for such walls, so it gets what the rules of the game lead to
//! (docs/porting-followup.md, C-039).

use std::collections::BTreeMap;

use super::{Own, manner, owns};
use crate::file::files::{Files, Purpose};
use contracts::report::Report;
use contracts::scenario::map::Map;
use contracts::scenario::profiles::{Bot, Pattern, Trail};
use contracts::scenario::{BotKind, Scenario};
use contracts::trainer::FindFile;
use physics::obstacles::Obstacles;
use physics::pushing::Pushers;
use physics::walls::Room;
use simulation::judge::Judge;
use support::parallel::in_parallel;

/// Tells whether walls turn a bot around ahead or back with a pattern, and nothing else does.
fn is_walled(pattern: &Pattern) -> bool {
    let looks = pattern.walls.is_some_and(|walls| walls.ahead);
    looks && pattern.forward.is_some() && pattern.distance.is_none()
}

/// Returns the patterns of a bot that need a trail.
fn walled(bot: &Bot) -> impl Iterator<Item = &Pattern> {
    let patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    patterns.filter(|pattern| is_walled(pattern))
}

/// Tells whether a bot of a scenario needs a trail.
pub(crate) fn are_needed(scenario: &Scenario) -> bool {
    let kinds = scenario.bots.value.kinds.iter();
    let mut bots = kinds.filter_map(|kind| kind.profile.as_ref());
    bots.any(|bot| walled(&bot.value).next().is_some())
}

/// Gives the patterns of a scenario their trails, from the same scenario as it is played.
pub(crate) fn settle(scenario: &mut Scenario, played: &Scenario, find_file: FindFile) {
    let Some(map) = played.geometry.as_ref().map(|map| &map.value) else {
        return;
    };
    let stage = Stage {
        map,
        obstacles: Obstacles::of(map),
        kinds: &played.bots.value.kinds,
        owns: owns(
            played,
            None,
            &mut Files::new(find_file, &mut Report::default()).with(Purpose::Trial),
        ),
    };
    let trails = in_parallel(stage.kinds, |kind| stage.trails(kind));
    for (kind, mut trails) in scenario.bots.value.kinds.iter_mut().zip(trails) {
        let bots = kind.profile.iter_mut();
        for pattern in bots.flat_map(|bot| &mut bot.value.patterns) {
            let pattern = &mut pattern.value;
            pattern.trail = trails.remove(&pattern.name).filter(|_| is_walled(pattern));
        }
    }
}

/// A map with its bots.
struct Stage<'a> {
    /// The map.
    map: &'a Map,
    /// What stops bots in it.
    obstacles: Obstacles,
    /// The bots.
    kinds: &'a [BotKind],
    /// What only their files tell.
    owns: BTreeMap<String, Own>,
}

impl Stage<'_> {
    /// Returns the trails of a bot by the names of its patterns.
    fn trails(&self, kind: &BotKind) -> BTreeMap<String, Trail> {
        let Some(bot) = kind.profile.as_ref().map(|bot| &bot.value) else {
            return BTreeMap::new();
        };
        let patterns: Vec<_> = walled(bot).collect();
        if patterns.is_empty() {
            return BTreeMap::new();
        }
        let room = Room {
            map: self.map,
            obstacles: &self.obstacles,
            pushers: Pushers::of(&kind.name, self.kinds, self.map, &self.obstacles),
        };
        let judges = Judge::all(&kind.name, bot, &patterns, &room);
        let manners = |bot: &Bot, pattern: Option<&Pattern>| manner(&self.owns, bot, pattern);
        let trails = patterns.iter().zip(judges).filter_map(|(pattern, judge)| {
            let distances = judge.played_distances(&manners)?;
            Some((pattern.name.clone(), Trail(distances.into())))
        });
        trails.collect()
    }
}
