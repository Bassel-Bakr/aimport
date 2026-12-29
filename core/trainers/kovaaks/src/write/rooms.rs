//! Plays bots as they are written, in the map that is written, to find what keeps them away from walls
//! (docs/porting-followup.md, C-039).

use crate::distance::walls::{Walled, trail};
use crate::movement::changes;
use crate::read::read;
use crate::write::write;
use contracts::report::Report;
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Bot, Pattern, Player};
use contracts::{Effort, Options};
use physics::obstacles::Obstacles;
use physics::pushing::Pushers;
use physics::walls::Room;
use simulation::judge::Judge;

/// Returns for each pattern of each kind of bots what walls ahead and behind do with it, if they do something and ends of a
/// distance can stand for them.
pub(crate) fn walled(scenario: &Scenario, effort: Effort) -> Vec<Vec<Option<Walled>>> {
    let stays = scenario.player.as_ref().is_some_and(|it| stays(&it.value));
    let mut patterns = scenario.bots.value.kinds.iter().flat_map(|kind| {
        let bots = kind.profile.iter();
        bots.flat_map(|bot| &bot.value.patterns)
    });
    let is_needed = patterns.any(|pattern| trail(&pattern.value).is_some());
    let written = (is_needed && stays && effort != Effort::Quick).then(|| again(scenario));
    let found = written
        .flatten()
        .and_then(|written| compare(scenario, &written));
    found.unwrap_or_default()
}

/// Returns for each pattern of each kind of bots a judge that plays it in its room, if it jumps while it moves from one end of its
/// distance to the other.
pub(crate) fn jumping(scenario: &Scenario) -> Vec<Vec<Option<Judge>>> {
    let kinds = &scenario.bots.value.kinds;
    let is_needed = kinds
        .iter()
        .filter_map(|kind| kind.profile.as_ref())
        .any(|bot| {
            let mut patterns = bot.value.patterns.iter();
            patterns.any(|pattern| jumps(&bot.value, &pattern.value))
        });
    let map = scenario.geometry.as_ref().filter(|_| is_needed);
    let Some(map) = map.map(|map| &map.value) else {
        return vec![Vec::new(); kinds.len()];
    };
    let obstacles = Obstacles::of(map);
    let bots = kinds.iter().map(|kind| {
        let Some(bot) = kind.profile.as_ref().map(|bot| &bot.value) else {
            return Vec::new();
        };
        let room = Room {
            map,
            obstacles: &obstacles,
            pushers: Pushers::of(&kind.name, kinds, map, &obstacles),
        };
        let judge = |pattern| Judge::all(&kind.name, bot, &[pattern], &room).pop();
        let patterns = bot.patterns.iter().map(|pattern| &pattern.value);
        let judges = patterns.map(|pattern| judge(pattern).filter(|_| jumps(bot, pattern)));
        judges.collect()
    });
    bots.collect()
}

/// Tells whether a bot leaves the ground again and again while it moves from one end of its distance to the other.
fn jumps(bot: &Bot, pattern: &Pattern) -> bool {
    let leaves = pattern.jumps.is_some() || bot.boost.is_some();
    leaves && pattern.crossing.is_some() && !bot.character.movement.floats()
}

/// Tells whether a player stays in place.
fn stays(player: &Player) -> bool {
    player.character.movement.speed <= 0.0 && player.possession.is_none()
}

/// Writes a scenario without any search, and reads it again. Each pattern is played by itself then, so it keeps the times of its ways, also
/// if a bot with several gets shorter ones.
fn again(scenario: &Scenario) -> Option<Scenario> {
    let options = Options::from(Effort::Quick);
    let mut scenario = scenario.clone();
    let bots = scenario.bots.value.kinds.iter_mut();
    for bot in bots.filter_map(|kind| kind.profile.as_mut()) {
        if changes::goes_on(&bot.value) {
            bot.value = changes::anew(&bot.value);
        }
    }
    let (document, _) = write(&scenario, options, &mut Report::default());
    let (written, _) = read(&document, &scenario.name.value).ok()?;
    Some(written)
}

/// Puts each pattern beside the one that was written for it. There is nothing if not all bots are there.
fn compare(scenario: &Scenario, written: &Scenario) -> Option<Vec<Vec<Option<Walled>>>> {
    let map = &written.geometry.as_ref()?.value;
    let obstacles = Obstacles::of(map);
    let [old, new] = [scenario, written].map(|it| &it.bots.value.kinds);
    let pairs = old.iter().zip(new).map(|(old, kind)| {
        let [old, new] = [old, kind].map(|kind| kind.profile.as_ref().map(|bot| &bot.value));
        let (Some(old), Some(new)) = (old, new) else {
            return Vec::new();
        };
        let room = Room {
            map,
            obstacles: &obstacles,
            pushers: Pushers::of(&kind.name, &written.bots.value.kinds, map, &obstacles),
        };
        patterns(&kind.name, old, new, &room)
    });
    (old.len() == new.len()).then(|| pairs.collect())
}

/// Puts each pattern of a bot beside the one that was written for it.
fn patterns(name: &str, old: &Bot, new: &Bot, room: &Room) -> Vec<Option<Walled>> {
    if old.patterns.len() != new.patterns.len() {
        return Vec::new();
    }
    let pairs = old.patterns.iter().zip(&new.patterns);
    let walled = pairs.map(|(pattern, written)| {
        let trail = trail(&pattern.value)?.clone();
        let judge = Judge::all(name, new, &[&written.value], room).pop()?;
        Walled::new(judge, &written.value, trail)
    });
    walled.collect()
}
