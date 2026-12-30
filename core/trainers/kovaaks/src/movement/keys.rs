//! Turns two keys that a flying bot holds by chance, one for up and one for down, into a way up and a way down with a rest after each (docs/porting-followup.md, C-100).

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use contracts::scenario::profiles::{Held, Jumps, Range, Swing};
use physics::heights::dice::Dice;

/// A key in one of its intervals.
struct Key {
    /// When the bot holds it.
    jumps: Jumps,
    /// When the interval ends.
    end: f64,
    /// Whether the bot holds it now.
    is_held: bool,
}

impl Key {
    /// Begins the next interval, and draws whether the bot holds the key in it.
    fn go_on(&mut self, dice: &mut Dice) {
        self.end += dice.within(self.jumps.interval);
        self.is_held = matches!(self.jumps.held, Held::ByChance(chance) if dice.chance(chance));
    }
}

/// Returns how a bot moves up and down that holds two keys by chance, as if somebody had watched it for long: how long each way up and down lasts, and how long it rests between two of them, because it holds neither or both. There is nothing if it never moves
/// one of both ways.
pub(super) fn crossed([up, down]: [Jumps; 2]) -> Option<Swing> {
    let numbers = &KOVAAKS.movement_keys;
    let mut dice = Dice(numbers.seed);
    let mut keys = [up, down].map(|jumps| Key {
        jumps,
        end: 0.0,
        is_held: false,
    });
    keys.iter_mut().for_each(|key| key.go_on(&mut dice));
    let (mut now, mut since, mut way, mut rest) = (0.0, 0.0, 0, 0.0);
    let (mut ways, mut rests) = ([Vec::new(), Vec::new()], Vec::new());
    for _ in 0..numbers.draws {
        let next = i32::from(keys[0].is_held) - i32::from(keys[1].is_held);
        if next != way {
            match way {
                0 => rest = now - since,
                way => {
                    ways[usize::from(way < 0)].push(now - since);
                    rests.push(rest);
                    rest = 0.0;
                }
            }
            (way, since) = (next, now);
        }
        let first = usize::from(keys[1].end < keys[0].end);
        if keys[first].end <= now && keys[first].jumps.interval.max <= 0.0 {
            return None;
        }
        now = keys[first].end;
        keys[first].go_on(&mut dice);
    }
    let [there, back] = ways.map(|times| spread(&times));
    Some(Swing {
        there: there?,
        back: back?,
        pause: spread(&rests)?,
        ..Swing::default()
    })
}

/// Returns how a bot moves up and down that holds the key for up by chance and falls without it, as if somebody had watched it for long. It goes on in the same way while the chance says the same again.
pub(crate) fn alone(up: Jumps) -> Option<Swing> {
    let numbers = &KOVAAKS.movement_keys;
    let mut dice = Dice(numbers.seed);
    let mut key = Key {
        jumps: up,
        end: 0.0,
        is_held: false,
    };
    key.go_on(&mut dice);
    let mut ways = [Vec::new(), Vec::new()];
    let mut since = 0.0;
    for _ in 0..numbers.draws {
        let (now, was_held) = (key.end, key.is_held);
        key.go_on(&mut dice);
        if key.is_held != was_held {
            ways[usize::from(!was_held)].push(now - since);
            since = now;
        }
    }
    let [there, back] = ways.map(|times| spread(&times));
    Some(Swing {
        there: there.filter(|time| time.max > 0.0)?,
        back: back?,
        ..Swing::default()
    })
}

/// Returns the evenly drawn times that have the mean of some others and differ as much, but are never below 0.
fn spread(times: &[f64]) -> Option<Range> {
    let count = times.len() as f64;
    let mean = times.iter().sum::<f64>() / count;
    let squares = times.iter().map(|time| (time - mean) * (time - mean));
    let half = (3.0 * squares.sum::<f64>() / count).sqrt().min(mean);
    (count > 0.0).then(|| Range::new(mean - half, mean + half))
}
