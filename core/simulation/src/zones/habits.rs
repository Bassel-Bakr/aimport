//! How bots move, for comparing two versions of a scenario.

use super::*;

/// Number of runs of each version.
const PLAYED: u64 = 24;

/// Length of a run in seconds.
const LENGTH: f64 = 15.0;

/// Number of frames between two places that count.
const EVERY: usize = 12;

/// How a bot moved in all of its runs.
#[derive(Debug, Clone)]
pub struct Habit {
    /// Its places along both axes and its heights above the start, each sorted.
    pub places: [Vec<f64>; 3],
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
    let mut habit = Habit {
        places: Default::default(),
        speed: 0.0,
        falls: 0.0,
    };
    let mut count: f64 = 0.0;
    for seed in 0..PLAYED {
        let mut run = Run::new(&traveler, seed + set * PLAYED);
        let mut fate = Fate::default();
        let start = run.base;
        let mut lowest = start;
        for frame in 0..(LENGTH / FRAME) as usize {
            let now = frame as f64 * FRAME;
            run.look();
            if run.suffer(now, &mut fate) {
                break;
            }
            run.decide(now);
            run.step(now);
            let middle = run.middle();
            lowest = lowest.min(middle.z);
            if frame % EVERY == 0 {
                let values = [middle.x, middle.y, middle.z - start];
                habit
                    .places
                    .iter_mut()
                    .zip(values)
                    .for_each(|(all, it)| all.push(it));
                habit.speed += run.body.speed[0].hypot(run.body.speed[1]);
                count += 1.0;
            }
        }
        habit.falls += f64::from(start - lowest > 100.0) / PLAYED as f64;
    }
    habit.speed /= count.max(1.0);
    habit
        .places
        .iter_mut()
        .for_each(|all| all.sort_by(f64::total_cmp));
    Some(habit)
}
