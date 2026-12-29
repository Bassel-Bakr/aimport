//! Where walls throw a player back whom a recording moves (docs/porting-followup.md, C-094).

#[cfg(test)]
mod tests;

use super::{Run, Traveler};
use crate::SIMULATION;
use contracts::scenario::Sourced;
use contracts::scenario::map::{Area, Map, Spawn};
use contracts::scenario::profiles::{Held, Jumps, Pattern, Player, Range};
use geometry::space::{Point, Rotation};
use physics::PHYSICS;
use physics::obstacles::Obstacles;

/// A moment in which a wall throws somebody back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rebound {
    /// Where the middle of the body is.
    pub place: Point,
    /// The direction out of the wall, on the level.
    pub out: Point,
    /// The speed after that.
    pub speed: Point,
}

/// Plays the runs of a player at a spawn point whom a recording moves, each with another view, because the keys of a recording lead where the player looks. Returns each time that a wall throws them back. There is none without a recording, or if walls only stop the player.
pub fn rebounds(player: &Player, spawn: &Spawn, map: &Map, obstacles: &Obstacles) -> Vec<Rebound> {
    let character = &player.character;
    let Some(possession) = &player.possession else {
        return Vec::new();
    };
    if !character.movement.bounces {
        return Vec::new();
    }
    let jumps = possession.value.stands.map(|stands| Jumps {
        interval: Range::new(stands, stands),
        held: Held::ByChance(1.0),
    });
    let patterns = [Sourced::unsourced(Pattern {
        weight: 1.0,
        recording: Some(possession.value.recording.clone()),
        jumps,
        ..Pattern::default()
    })];
    let runs = SIMULATION.zones.runs;
    let views = (0..runs).map(|run| {
        let turn = Rotation::from_degrees(0.0, 0.0, 360.0 * run as f64 / runs as f64);
        (run, turn.after(spawn.rotation))
    });
    let found = views.flat_map(|(run, rotation)| {
        let traveler = Traveler {
            patterns: &patterns,
            starts: vec![Area {
                position: spawn.position,
                rotation,
                ..Area::default()
            }],
            keeps_view: true,
            ..Traveler::of_player(character, spawn, map, obstacles)
        };
        Run::new(&traveler, run, None).rebounds()
    });
    found.collect()
}

impl Run<'_> {
    /// Plays it, and returns each time that a wall throws the character back.
    fn rebounds(&mut self) -> Vec<Rebound> {
        self.settle();
        let frames = (SIMULATION.zones.longest / PHYSICS.clock.frame) as usize;
        let mut found = Vec::new();
        for frame in 0..frames {
            let now = frame as f64 * PHYSICS.clock.frame;
            self.look();
            self.decide(now);
            self.step(now);
            found.extend(self.rebound());
        }
        found
    }

    /// Returns how a wall has thrown it back in its last frame, if one has. One that only stops it, as on the ground, does not count.
    fn rebound(&self) -> Option<Rebound> {
        let (wanted, speed) = (self.wanted(), self.speed());
        let change = Point::new(speed.x - wanted.x, speed.y - wanted.y, 0.0);
        let out = change.unit();
        let least = SIMULATION.zones_rebounds.least;
        (out.dot(change) > least && out.dot(speed) > least / 2.0).then(|| Rebound {
            place: self.middle(),
            out,
            speed,
        })
    }
}
