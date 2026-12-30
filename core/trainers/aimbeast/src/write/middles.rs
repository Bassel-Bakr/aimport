//! Lets bots begin in the middle of a way that they go to and fro (docs/porting-followup.md, C-051).
//!
//! The first way of such a bot is shorter than all later ones, and here all ways to one side last equally long. If the bot dies before it turns around for the second time, its first way gets
//! its own time, because no later one goes to that side. Otherwise the bot begins at the end of its whole way, and then it is always where it belongs.

#[cfg(test)]
mod tests;

use super::bots::life;
use contracts::scenario::Scenario;
use contracts::scenario::map::Area;
use contracts::scenario::profiles::{Bot, Half, Movement, Pattern, Start, Swing};
use geometry::space::Point;

/// Reason for a bot that begins elsewhere.
const AT_THE_END: &str = "it begins at the end of its way, and not in the middle of it, because all its ways to one side last equally long";

/// Returns a scenario without shorter first ways, or nothing if there are none.
pub(crate) fn settle(scenario: &Scenario) -> Option<Scenario> {
    let mut new = scenario.clone();
    let mut is_changed = false;
    for kind in &mut new.bots.value.kinds {
        let Some(bot) = &mut kind.profile else {
            continue;
        };
        let Some(first) = shorter(&bot.value) else {
            continue;
        };
        is_changed = true;
        let time = life(scenario, &bot.value).time;
        let [pattern] = &mut bot.value.patterns[..] else {
            continue;
        };
        let whole = whole(&pattern.value);
        if time > first + whole {
            let map = new.geometry.as_mut().map(|map| &mut map.value);
            let groups = map.into_iter().flat_map(|map| &mut map.spawn_groups);
            let own = groups.filter(|group| group.bots.contains(&kind.name));
            let movement = &bot.value.character.movement;
            for area in own.flat_map(|group| &mut group.areas) {
                *area = moved_back(area, &pattern.value, movement, whole - first);
            }
            pattern.caveats.push(AT_THE_END);
        }
        for (swing, start) in ways(&mut pattern.value) {
            let Some(swing) = swing else { continue };
            let Some(first) = swing.first.take().filter(|_| time <= first + whole) else {
                continue;
            };
            match start.map(|start| start.half) {
                Some(Half::Back) => swing.back = first,
                _ => swing.there = first,
            }
        }
    }
    is_changed.then_some(new)
}

/// Returns the movements of a pattern that a slope has, with their first directions.
fn ways(pattern: &mut Pattern) -> [(&mut Option<Swing>, Option<Start>); 2] {
    let first = pattern.first;
    [
        (&mut pattern.sideways, first.sideways),
        (&mut pattern.upward, first.upward),
    ]
}

/// Returns the time of the first way of a bot, if it goes to and fro between two places in even ways and that one is shorter.
fn shorter(bot: &Bot) -> Option<f64> {
    let [pattern] = &bot.patterns[..] else {
        return None;
    };
    let swing = pattern.value.sideways.or(pattern.value.upward)?;
    let is_even = swing.there == swing.back && swing.there.min == swing.there.max;
    let first = swing.first?;
    let is_shorter = first.max < swing.there.min && first.min > 0.0;
    (bot.keeps_view && is_even && is_shorter).then(|| first.mean())
}

/// Returns the time of a whole way.
fn whole(pattern: &Pattern) -> f64 {
    let swing = pattern.sideways.or(pattern.upward);
    swing.map_or(0.0, |swing| swing.there.mean())
}

/// Returns a place from which a bot needs some seconds more for its first way. It is as fast there as later.
fn moved_back(area: &Area, pattern: &Pattern, movement: &Movement, time: f64) -> Area {
    let [_, right, _] = area.rotation.axes();
    let sign = |start: Option<Start>| match start.map(|start| start.half) {
        Some(Half::Back) => -1.0,
        _ => 1.0,
    };
    let level = pattern.sideways.map_or(0.0, |_| {
        movement.speed * movement.directions.sideways * sign(pattern.first.sideways)
    });
    let up = pattern
        .upward
        .and(movement.flight)
        .map_or(0.0, |flight| flight.up_speed * sign(pattern.first.upward));
    let way = right * (level * time) + Point::new(0.0, 0.0, -up * time);
    Area {
        position: area.position + way,
        ..*area
    }
}
