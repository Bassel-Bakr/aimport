//! How bots move, for comparing two versions of a scenario.

use super::*;
use crate::SIMULATION;
use geometry::maths::Maths;
use physics::PHYSICS;

/// Numbers from the lowest to the highest.
#[derive(Debug, Clone)]
pub struct Sorted(Vec<f64>);

impl Sorted {
    /// Sorts some numbers.
    fn new(mut all: Vec<f64>) -> Self {
        all.sort_by(f64::total_cmp);
        Self(all)
    }

    /// Returns the number below which there is some share of them.
    pub fn at(&self, share: f64) -> Option<f64> {
        self.0.get((self.0.len() as f64 * share) as usize).copied()
    }
}

/// How a bot moved in all of its runs.
#[derive(Debug, Clone)]
pub struct Habit {
    /// Its places along both axes and its heights above the start.
    pub places: [Sorted; 3],
    /// Its mean level speed.
    pub speed: f64,
    /// Share of the runs in which it got more than 1 m below its start.
    pub falls: f64,
}

/// Plays a bot with other chances for each set.
pub fn play(name: &str, bot: &Bot, map: &Map, obstacles: &Obstacles, set: u64) -> Option<Habit> {
    let player = map.player_spawns.first()?.position;
    let traveler = Traveler {
        character: &bot.character,
        patterns: if bot.waits { &[] } else { &bot.patterns },
        once: &bot.patterns_once,
        pattern_time: bot.pattern_time,
        starts: map.areas(name).to_vec(),
        player: [player.x, player.y],
        is_player: false,
        keeps_view: bot.keeps_view,
        map,
        obstacles,
    };
    if traveler.starts.is_empty() || !bot.moves_level() {
        return None;
    }
    let mut places = [const { Vec::new() }; 3];
    let [mut speed, mut falls, mut count] = [0.0_f64; 3];
    for seed in 0..SIMULATION.zones_habits.played {
        let mut run = Run::new(&traveler, seed + set * SIMULATION.zones_habits.played, None);
        let mut fate = Fate::default();
        let start = run.base;
        let mut lowest = start;
        for frame in 0..(SIMULATION.zones_habits.length / PHYSICS.clock.frame) as usize {
            let now = frame as f64 * PHYSICS.clock.frame;
            run.look();
            if run.suffer(now, &mut fate) {
                break;
            }
            run.decide(now);
            run.step(now);
            let middle = run.middle();
            lowest = lowest.min(middle.z);
            if frame % SIMULATION.zones_habits.every == 0 {
                let values = [middle.x, middle.y, middle.z - start];
                let places = places.iter_mut().zip(values);
                places.for_each(|(all, it)| all.push(it));
                speed += run.body.speed[0].hypotenuse(run.body.speed[1]);
                count += 1.0;
            }
        }
        falls += f64::from(start - lowest > 100.0) / SIMULATION.zones_habits.played as f64;
    }
    Some(Habit {
        places: places.map(Sorted::new),
        speed: speed / count.max(1.0),
        falls,
    })
}
