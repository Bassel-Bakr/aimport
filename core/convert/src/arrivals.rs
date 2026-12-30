//! Finds the bots that get to the single distance that they keep, from a run of the source (docs/porting-followup.md, C-038).
//!
//! Walls, the time of a run and other bots can keep a bot from it. It then holds the same key all the time.

#[cfg(test)]
mod tests;

use crate::rebounds::Played;
use crate::trips::{watched, whole};
use contracts::scenario::Scenario;
use contracts::scenario::profiles::Pattern;
use contracts::scene::Scene;
use geometry::space::Point;

/// Marks each pattern whose bot gets to its single distance from the player.
pub(crate) fn settle(source: Played, scenario: &mut Scenario) {
    let kinds = &scenario.bots.value.kinds;
    let bots = kinds.iter().filter_map(|kind| kind.profile.as_ref());
    let mut patterns = bots.flat_map(|bot| &bot.value.patterns);
    if !patterns.any(|pattern| pattern.value.single_distance().is_some()) {
        return;
    }
    let player = scenario.player.as_ref();
    let eyes = player.map_or(0.0, |player| player.value.character.eye_height);
    let Some(scene) = watched(source, whole(scenario)) else {
        return;
    };
    for kind in &mut scenario.bots.value.kinds {
        let ways = ways(&scene, &kind.name, eyes);
        let patterns = kind
            .profile
            .iter_mut()
            .flat_map(|bot| &mut bot.value.patterns);
        for pattern in patterns.map(|pattern| &mut pattern.value) {
            pattern.arrives = arrives(pattern, &ways);
        }
    }
}

/// Tells whether a bot with a pattern was on both sides of its single distance from one moment to the next.
fn arrives(pattern: &Pattern, ways: &[Vec<f64>]) -> bool {
    let crosses = |distance: f64| {
        let mut pairs = ways.iter().flat_map(|way| way.windows(2));
        pairs.any(|pair| (pair[0] <= distance) != (pair[1] <= distance))
    };
    pattern.single_distance().is_some_and(crosses)
}

/// Returns how far the bots of a kind are from the player at each moment, from middle to middle, for each time that one is there. The eyes of the player are some way above his middle.
fn ways(scene: &Scene, name: &str, eyes: f64) -> Vec<Vec<f64>> {
    let number = scene.bots.iter().position(|bot| bot.name == name);
    let player = scene.player.as_chunks::<3>().0;
    let above = Point::new(0.0, 0.0, eyes);
    let away = |(index, moment): (usize, &[f32; 6])| {
        let is_one = number.is_some_and(|number| moment[0] == number as f32);
        let eyes = player.get(index).unwrap_or(&scene.eyes);
        let middle = Point::from([1, 2, 3].map(|axis| f64::from(moment[axis])));
        is_one.then(|| (middle - (Point::from(eyes.map(f64::from)) - above)).length())
    };
    let tracks = scene.tracks.iter().flat_map(|track| {
        let moments = track.as_chunks::<6>().0.iter().enumerate();
        let aways: Vec<_> = moments.map(away).collect();
        let lives = aways.split(Option::is_none);
        let lives = lives.map(|life| life.iter().copied().flatten().collect());
        lives.collect::<Vec<Vec<f64>>>()
    });
    tracks.collect()
}
